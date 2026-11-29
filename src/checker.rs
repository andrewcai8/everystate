//! Explicit-state breadth-first model checker (port of checker.ts).
use crate::ast::{E, N};
use crate::eval::*;
use crate::intern::*;
use crate::model::*;
use crate::value::*;
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Clone)]
pub struct TraceStep {
    pub state: StateRef,
    pub action: Option<usize>,
    pub id: i64,
}
#[derive(Clone, Copy)]
pub struct Outdegree {
    pub min: u32,
    pub avg: u32,
    pub p95: u32,
    pub max: u32,
}
pub struct CheckResult {
    pub status: &'static str,
    pub name: Option<String>,
    pub message: Option<String>,
    pub trace: Option<Vec<TraceStep>>,
    /// liveness: index (0-based) of the state the lasso returns to; -1 = stuttering
    pub loop_to: Option<i64>,
    pub loop_action: Option<usize>,
    pub live_branches: usize,
    /// TLC-style list of nested expression positions for evaluation errors
    pub call_stack: Option<String>,
    /// TLC message code for `message`, when it is not a generic error
    pub code: Option<u32>,
    pub generated: u64,
    pub distinct: u64,
    pub queue: u64,
    pub depth: u32,
    pub init_generated: u64,
    pub init_distinct: u64,
    pub print_summary: bool,
    pub outdegree: Option<Outdegree>,
}

/// Progress notifications (the CLI prints TLC's progress messages from these).
pub trait Events {
    fn init_done(&mut self, _init_generated: u64, _init_distinct: u64) {}
    fn progress(&mut self, _depth: u32, _generated: u64, _distinct: u64, _queue: u64) {}
    /// phase: "branches" | "start" | "end"
    fn liveness(&mut self, _phase: &str, _branches: usize, _depth: u32, _generated: u64, _distinct: u64) {}
    /// A remark about the run itself (the parallel search going back to one worker).
    fn note(&mut self, _text: &str) {}
}
pub struct NoEvents;
impl Events for NoEvents {}

pub struct CheckOptions {
    pub check_deadlock: bool,
    pub record_graph: bool,
    /// parallel breadth-first search (`-workers N`, N > 1); None = one worker
    pub par: Option<ParConfig>,
}

/// How to run the search on several threads. Every worker thread builds its own copy of the model
/// (`factory`), because the evaluator, the syntax tree and all values are single-threaded.
#[derive(Clone)]
pub struct ParConfig {
    pub workers: usize,
    pub factory: std::sync::Arc<dyn Fn() -> R<Model> + Send + Sync>,
    /// a level is searched in parallel when it has at least this many states
    pub min_frontier: usize,
    /// ... and, unless `eager`, the search has been running for a moment (starting the workers costs
    /// about as much as checking a small model)
    pub eager: bool,
    /// states per unit of work handed to a worker; 0 = chosen per level
    pub chunk: usize,
}

/// Open-addressing hash set (linear probing) of 64-bit fingerprints mapping to state ids.
pub struct FpSet {
    keys: Vec<u64>, // 0 = empty
    ids: Vec<u32>,
    size: usize,
    mask: usize,
}
impl FpSet {
    pub fn new() -> FpSet {
        FpSet::with_capacity(1 << 16)
    }
    /// `cap` must be a power of two.
    pub fn with_capacity(cap: usize) -> FpSet {
        FpSet { keys: vec![0; cap], ids: vec![0; cap], size: 0, mask: cap - 1 }
    }
    pub fn len(&self) -> usize {
        self.size
    }
    /// The id stored for `fp`, without inserting.
    #[inline]
    pub fn get(&self, fp: u64) -> Option<u32> {
        let fp = if fp == 0 { 0x9E37_79B9_7F4A_7C15 } else { fp };
        let mut i = (fp as usize) & self.mask;
        loop {
            let k = self.keys[i];
            if k == 0 {
                return None;
            }
            if k == fp {
                return Some(self.ids[i]);
            }
            i = (i + 1) & self.mask;
        }
    }
    /// Returns the existing id, or None after inserting `id`. The table is at most three quarters full,
    /// so a search always meets an empty slot.
    #[inline]
    pub fn put(&mut self, fp: u64, id: u32) -> Option<u32> {
        if (self.size + 1) * 4 > self.keys.len() * 3 {
            self.grow();
        }
        let fp = if fp == 0 { 0x9E37_79B9_7F4A_7C15 } else { fp };
        let mut i = (fp as usize) & self.mask;
        loop {
            let k = self.keys[i];
            if k == 0 {
                self.keys[i] = fp;
                self.ids[i] = id;
                self.size += 1;
                return None;
            }
            if k == fp {
                return Some(self.ids[i]);
            }
            i = (i + 1) & self.mask;
        }
    }
    /// Whether `fp` is in the set.
    #[inline]
    pub fn contains(&self, fp: u64) -> bool {
        let fp = if fp == 0 { 0x9E37_79B9_7F4A_7C15 } else { fp };
        let mut i = (fp as usize) & self.mask;
        loop {
            let k = self.keys[i];
            if k == 0 {
                return false;
            }
            if k == fp {
                return true;
            }
            i = (i + 1) & self.mask;
        }
    }
    fn grow(&mut self) {
        let cap = self.keys.len() * 2;
        let ok = std::mem::replace(&mut self.keys, vec![0; cap]);
        let oi = std::mem::replace(&mut self.ids, vec![0; cap]);
        self.mask = cap - 1;
        for (j, &k) in ok.iter().enumerate() {
            if k == 0 {
                continue;
            }
            let mut i = (k as usize) & self.mask;
            while self.keys[i] != 0 {
                i = (i + 1) & self.mask;
            }
            self.keys[i] = k;
            self.ids[i] = oi[j];
        }
    }
}

// ---- state fingerprints ----
// A state's fingerprint is `fp_finish` of the sum (mod 2^64) of one term per variable; a term mixes the
// variable's index with the word of its value (`value_word`: content-based, cached inside composite values).
// Being a sum, the fingerprint of a successor is its parent's with the terms of the changed variables
// replaced, so unchanged variables cost one pointer comparison each.
#[inline]
fn mix64(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
#[inline]
fn var_term(i: usize, word: u64) -> u64 {
    mix64(word ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15))
}
#[inline]
fn fp_finish(sum: u64) -> u64 {
    mix64(sum ^ 0x243F_6A88_85A3_08D3)
}
fn fp_sum(vals: &[Value]) -> R<u64> {
    let mut sum = 0u64;
    for (i, v) in vals.iter().enumerate() {
        sum = sum.wrapping_add(var_term(i, value_word(v)?));
    }
    Ok(sum)
}
/// The two values are certainly equal: the same scalar or the same shared composite.
#[inline]
fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Model(x), Value::Model(y)) => x == y,
        (Value::Tuple(x), Value::Tuple(y)) => Rc::ptr_eq(x, y),
        (Value::Record(x), Value::Record(y)) => Rc::ptr_eq(x, y),
        (Value::Fcn(x), Value::Fcn(y)) => Rc::ptr_eq(x, y),
        (Value::Set(x), Value::Set(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// The fingerprint terms of the variables of a state whose successors are being fingerprinted.
#[derive(Default)]
pub(crate) struct ParentTerms {
    term: Vec<u64>,
    sum: u64,
}

/// Where `successors_with` puts the successors it finds.
trait Sink {
    fn emit(&mut self, vals: &[Value], action: u32);
    fn mark(&self) -> usize;
    /// Forgets the successors emitted since `mark`.
    fn truncate(&mut self, mark: usize);
}
struct StateSink<'a> {
    out: &'a mut Vec<StateRef>,
    act: &'a mut Vec<u32>,
}
impl Sink for StateSink<'_> {
    fn emit(&mut self, vals: &[Value], action: u32) {
        self.out.push(StateData::new(vals.to_vec()));
        self.act.push(action);
    }
    fn mark(&self) -> usize {
        self.act.len()
    }
    fn truncate(&mut self, mark: usize) {
        self.out.truncate(mark);
        self.act.truncate(mark);
    }
}
struct RowSink<'a> {
    out: &'a mut Vec<Value>,
    act: &'a mut Vec<u32>,
    n: usize,
}
impl Sink for RowSink<'_> {
    fn emit(&mut self, vals: &[Value], action: u32) {
        self.out.extend_from_slice(vals);
        self.act.push(action);
    }
    fn mark(&self) -> usize {
        self.act.len()
    }
    fn truncate(&mut self, mark: usize) {
        self.out.truncate(mark * self.n);
        self.act.truncate(mark);
    }
}

/// Applies a model-value permutation; None when the value is unchanged.
/// `m` is a dense table indexed by string id (identity where the entry equals the index or is missing).
pub fn permute(v: &Value, m: &[u32]) -> R<Option<Value>> {
    fn all(vs: &[Value], m: &[u32]) -> R<Option<Vec<Value>>> {
        let mut out: Option<Vec<Value>> = None;
        for (i, x) in vs.iter().enumerate() {
            if let Some(y) = permute(x, m)? {
                let o = out.get_or_insert_with(|| vs.to_vec());
                o[i] = y;
            }
        }
        Ok(out)
    }
    Ok(match v {
        Value::Model(x) => match m.get(x.0 as usize) {
            Some(y) if *y != x.0 => Some(Value::Model(StrId(*y))),
            _ => None,
        },
        Value::Tuple(t) => all(t, m)?.map(|e| Value::Tuple(TupleV::rc(e))),
        Value::Record(r) => all(&r.vals, m)?.map(|vals| Value::Record(Rc::new(RecordV::new(r.names.clone(), vals)))),
        Value::Fcn(f) => {
            let d = all(&f.dom, m)?;
            let vs = all(&f.vals, m)?;
            match (d, vs) {
                (None, None) => None,
                (None, Some(vals)) => Some(Value::Fcn(Rc::new(FcnV::new(f.dom.clone(), vals)))),
                (Some(d), vs) => {
                    let vals = vs.unwrap_or_else(|| f.vals.clone());
                    Some(make_fcn_from_pairs(d.into_iter().zip(vals).collect())?)
                }
            }
        }
        Value::Set(s) => match &s.k {
            SetK::Interval(..) => None,
            _ => match all(s.elems()?, m)? {
                None => None,
                Some(e) => Some(mk_set(e)?),
            },
        },
        _ => None,
    })
}

/// What an evaluation changes in the evaluator besides the states: TLCSet's registers (and
/// TLCSet("exit", TRUE), which stops the search), TLCCache's values and the random generator.
#[derive(Clone)]
struct EvContext {
    registers: std::collections::HashMap<RegKey, Value>,
    tlc_cache: std::collections::HashMap<(usize, String), Value>,
    rng: u64,
    stop_requested: bool,
}
impl EvContext {
    fn save(ev: &Evaluator) -> EvContext {
        EvContext { registers: ev.registers.borrow().clone(), tlc_cache: ev.tlc_cache.borrow().clone(), rng: ev.rng.get(), stop_requested: ev.stats.stop_requested.get() }
    }
    fn restore(self, ev: &Evaluator) {
        *ev.registers.borrow_mut() = self.registers;
        *ev.tlc_cache.borrow_mut() = self.tlc_cache;
        ev.rng.set(self.rng);
        ev.stats.stop_requested.set(self.stop_requested);
    }
}

pub struct Checker<'a> {
    pub model: &'a Model,
    pub ev: &'static Evaluator,
    pub opts: CheckOptions,
    /// The full states held, ids `base ..` (see `state_at`): every state while the graph is recorded or
    /// once `keep` is set, else only those not yet expanded. A trace rebuilds the others from the parent
    /// links (`trace_to`).
    pub states: VecDeque<StateRef>,
    pub base: usize,
    /// Every state is kept: the graph is recorded, or the search evaluated an operator whose result depends
    /// on the order of exploration, so that a state might not be rebuilt by evaluating its steps again.
    pub(crate) keep: bool,
    /// The fingerprint of how all the variables of each state are represented (`rep_fingerprint`), kept
    /// when the fingerprint set tells states apart by their VIEW or symmetry orbit only and states may be
    /// dropped: a rebuilt state must be the one the search found, not another with the same view (see
    /// `is_state`). 0 = none (the state is kept, see `note_full`). Otherwise empty: the fingerprint
    /// already covers every variable.
    pub(crate) full: Vec<u64>,
    /// The search stops once it has found this many states (see `rerun`).
    stop_at: usize,
    /// The evaluator's context when the search started, after ASSUME: a rebuild takes the search's steps
    /// again in it (see `trace_to`).
    start: Option<EvContext>,
    pub parent: Vec<u32>,
    /// The first id of each level: ids grow with the level in a breadth-first search (see `level_of`).
    pub level_start: Vec<usize>,
    pub act: Vec<i32>,
    /// recorded graph: successor ids / actions per state (if record_graph)
    pub succ: Vec<Vec<u32>>,
    pub succ_act: Vec<Vec<u32>>,
    /// actual successor states per edge (only with VIEW/SYMMETRY + liveness)
    pub succ_state: Option<Vec<Vec<StateRef>>>,
    pub inits: Vec<u32>,
    pub(crate) fps: FpSet,
    pub generated: u64,
    pub init_generated: u64,
    pub init_distinct: u64,
    pub head: usize,
    pub depth: u32,
    nvars: usize,
    /// the symmetry permutations as dense tables indexed by string id
    perms: Vec<Vec<u32>>,
    /// memo of `permute` for compound values: (value hash, permutation index) -> (value, its image)
    perm_memo: std::cell::RefCell<std::collections::HashMap<(u64, u32), (Value, Option<Value>)>>,
    /// how many expanded states found a number of new states, by that number
    pub(crate) outdeg: Vec<u64>,
    pub(crate) cur_level: u32,
    /// Also the placeholder in `states` for a state held in serialized form only (see `state_at`).
    pub(crate) empty: StateRef,
    /// Index of the first state of the next level while the search may still go parallel; usize::MAX otherwise.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) level_end: usize,
    pub(crate) last_progress: f64,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) t_start: f64,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) par: Option<Box<crate::par::Par>>,
    /// The held states that are kept in serialized form (`empty` in `states`).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) queue: crate::queue::Queue,
    /// The sequential search holds the states it finds serialized, not as values (see `hold`).
    #[cfg(not(target_arch = "wasm32"))]
    serialize: bool,
    /// about what a state held as a value costs, in bytes
    #[cfg(not(target_arch = "wasm32"))]
    value_bytes: usize,
    /// Successors are kept as rows of a reusable buffer and a state is allocated only when its fingerprint
    /// is new. Possible when nothing but the fingerprint set looks at a generated state: no CONSTRAINT,
    /// ACTION_CONSTRAINT, VIEW, SYMMETRY, action property or recorded graph. EVERYSTATE_ENGINE=classic
    /// switches it off (every successor is then allocated before it is looked up).
    flat: bool,
    /// EVERYSTATE_EVAL=compiled: the compiled actions and invariants (see compile.rs)
    plans: Option<crate::compile::Plans>,
    /// live heap bytes when the search started (feature `memstats`)
    #[cfg(feature = "memstats")]
    pub(crate) mem_base: usize,
}

pub const NO_PARENT: u32 = u32::MAX;

/// EVERYSTATE_ENGINE=classic selects the code paths as they were before the data-layout work (for
/// differential testing: both settings must give identical results).
pub fn classic_engine() -> bool {
    matches!(std::env::var("EVERYSTATE_ENGINE").as_deref(), Ok("classic"))
}

impl<'a> Checker<'a> {
    pub fn new(model: &'a Model, opts: CheckOptions) -> Checker<'a> {
        let ev = model.ev;
        let opts_record = opts.record_graph;
        ev.steps.enabled.set(std::env::var_os("EVERYSTATE_CACHE_STATS").is_some_and(|v| !v.is_empty() && v != "0"));
        ev.stats.active.set(true);
        ev.stats.check_deadlock.set(opts.check_deadlock);
        {
            // TLCGet("spec"): the structure of TLC's record, without coverage statistics (built on demand)
            type Item = (String, Loc, String);
            let root = model.root_name.clone();
            let preds = |ps: &[Pred]| -> Vec<Item> { ps.iter().map(|p| (p.name.clone(), p.e.loc, p.e.module_str().unwrap_or_else(|| root.clone()))).collect() };
            let cats: Vec<Vec<Item>> = vec![
                preds(&model.inits),
                model.actions.iter().map(|a| (a.name.clone(), a.loc, a.module.clone())).collect(),
                preds(&model.invariants),
                preds(&model.implied_inits),
                preds(&model.implied_actions),
                preds(&model.live_props),
                preds(&model.fairness),
                preds(&model.constraints),
                preds(&model.action_constraints),
                model.vars.iter().map(|v| (v.name.to_string(), [0; 4], v.module.to_string())).collect(),
            ];
            *ev.spec_info.borrow_mut() = Some(Box::new(move || {
                use crate::stdlib::js_names;
                let mut sets = vec![];
                for c in &cats {
                    let mut items = vec![];
                    for (nm, loc, module) in c {
                        let inner = make_record(
                            &js_names(&["beginLine", "beginColumn", "endLine", "endColumn", "module"]),
                            vec![Value::Int(loc[0] as i64), Value::Int(loc[1] as i64), Value::Int(loc[2] as i64), Value::Int(loc[3] as i64), Value::Str(str_id(module))],
                        );
                        items.push(make_record(&js_names(&["name", "location"]), vec![Value::Str(str_id(nm)), inner]));
                    }
                    sets.push(mk_set(items)?);
                }
                Ok(make_record(&js_names(&["inits", "actions", "invariants", "impliedinits", "impliedactions", "impliedtemporals", "temporals", "constraints", "actionconstraints", "variables"]), sets))
            }));
        }
        Checker {
            model,
            ev,
            opts,
            states: VecDeque::new(),
            base: 0,
            keep: opts_record,
            full: vec![],
            stop_at: usize::MAX,
            start: None,
            parent: vec![],
            level_start: vec![],
            act: vec![],
            succ: vec![],
            succ_act: vec![],
            succ_state: None,
            inits: vec![],
            fps: FpSet::new(),
            generated: 0,
            init_generated: 0,
            init_distinct: 0,
            head: 0,
            depth: 0,
            nvars: model.vars.len(),
            perm_memo: Default::default(),
            perms: model.symmetry.as_ref().map_or(vec![], |sym| {
                sym.iter()
                    .map(|p| {
                        let n = p.keys().map(|k| k.0 as usize + 1).max().unwrap_or(0);
                        let mut t: Vec<u32> = (0..n as u32).collect();
                        for (a, b) in p {
                            t[a.0 as usize] = b.0;
                        }
                        t
                    })
                    .collect()
            }),
            outdeg: vec![],
            cur_level: 0,
            empty: StateData::blank(0),
            plans: if crate::compile::enabled() { Some(crate::compile::compile(model)) } else { None },
            flat: !classic_engine()
                && !opts_record
                && model.constraints.is_empty()
                && model.action_constraints.is_empty()
                && model.implied_actions.is_empty()
                && model.view.is_none()
                && model.symmetry.is_none(),
            level_end: usize::MAX,
            last_progress: 0.0,
            t_start: 0.0,
            #[cfg(not(target_arch = "wasm32"))]
            par: None,
            #[cfg(not(target_arch = "wasm32"))]
            queue: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            serialize: false,
            #[cfg(not(target_arch = "wasm32"))]
            value_bytes: 0,
            #[cfg(feature = "memstats")]
            mem_base: 0,
        }
    }

    /// EVERYSTATE_MEM_STATS (feature `memstats`): where the live heap bytes are, in total and per state.
    /// `rest` is what no structure below accounts for: the states held as values, the step caches and
    /// the workers' own memory.
    #[cfg(feature = "memstats")]
    pub(crate) fn mem_report(&self, tag: &str) {
        if std::env::var_os("EVERYSTATE_MEM_STATS").is_none() {
            return;
        }
        let mb = |b: usize| b as f64 / 1048576.0;
        let n = self.count().max(1);
        let fps = self.fps.keys.capacity() * 8 + self.fps.ids.capacity() * 4;
        let vecs = (self.states.capacity() + self.full.capacity()) * 8 + (self.parent.capacity() + self.act.capacity() + self.inits.capacity()) * 4;
        let graph = (self.succ.capacity() + self.succ_act.capacity()) * 24 + self.succ.iter().map(|v| v.capacity() * 4).sum::<usize>() + self.succ_act.iter().map(|v| v.capacity() * 4).sum::<usize>() + self.succ_state.as_ref().map_or(0, |ss| ss.capacity() * 24 + ss.iter().map(|v| v.capacity() * 8).sum::<usize>());
        #[cfg(not(target_arch = "wasm32"))]
        let store = self.queue.bytes();
        #[cfg(target_arch = "wasm32")]
        let store = 0;
        let live = crate::memstats::live();
        let rest = live as isize - self.mem_base as isize - (fps + vecs + graph + store) as isize;
        eprintln!(
            "mem {} lvl={} states={} queue={} live={:.1}MB peak={:.1}MB base={:.1}MB fps={:.1}MB vecs={:.1}MB graph={:.1}MB store={:.1}MB rest={:.1}MB | per state: live={:.0}B fps={:.1}B vecs={:.1}B graph={:.1}B store={:.1}B rest={:.0}B",
            tag,
            self.cur_level,
            self.count(),
            self.count() - self.head.min(self.count()),
            mb(live),
            mb(crate::memstats::peak()),
            mb(self.mem_base),
            mb(fps),
            mb(vecs),
            mb(graph),
            mb(store),
            rest as f64 / 1048576.0,
            (live - self.mem_base.min(live)) as f64 / n as f64,
            fps as f64 / n as f64,
            vecs as f64 / n as f64,
            graph as f64 / n as f64,
            store as f64 / n as f64,
            rest as f64 / n as f64,
        );
    }

    /// The number of distinct states found.
    #[inline]
    pub fn count(&self) -> usize {
        self.base + self.states.len()
    }

    /// State `i`, which must be held (`i >= base`). A state held in serialized form (`queue`) is rebuilt.
    pub fn state_at(&self, i: usize) -> StateRef {
        let s = &self.states[i - self.base];
        #[cfg(not(target_arch = "wasm32"))]
        if Rc::ptr_eq(s, &self.empty) {
            return self.queue.get(i, self.nvars);
        }
        s.clone()
    }

    pub(crate) fn sync_stats(&self) {
        let st = &self.ev.stats;
        st.level.set(self.cur_level as i64);
        st.distinct.set(self.count() as i64);
        st.generated.set(self.generated as i64);
        st.queue.set(self.count() as i64 - self.head as i64);
        st.diameter.set(self.depth as i64);
    }
    pub(crate) fn set_level(&mut self, l: u32) {
        self.cur_level = l;
        self.ev.stats.level.set(l as i64);
    }

    /// `permute` with a memo: the same variable values (a set of messages, say) recur in many states, and
    /// permuting and re-sorting them once per permutation is what symmetry reduction costs.
    fn permute_memo(&self, v: &Value, p: &[u32], pi: u32) -> R<Option<Value>> {
        if !matches!(v, Value::Tuple(_) | Value::Record(_) | Value::Fcn(_) | Value::Set(_)) {
            return permute(v, p);
        }
        let mut h = Hasher::new();
        h.value(v)?;
        let key = (h.finish(), pi);
        if let Some((orig, img)) = self.perm_memo.borrow().get(&key) {
            // the hash only finds the entry; equality decides
            if matches!(val_eq(orig, v), Ok(true)) {
                return Ok(img.clone());
            }
        }
        let img = permute(v, p)?;
        let mut memo = self.perm_memo.borrow_mut();
        // bounded: the images are extra copies of state values
        if memo.len() >= 1 << 17 {
            memo.clear();
        }
        memo.insert(key, (v.clone(), img.clone()));
        Ok(img)
    }

    /// The values that identify a state: the VIEW value, or all variables, of the symmetry-canonical state.
    pub fn fingerprint_input(&self, s: &StateRef) -> R<Vec<Value>> {
        let m = self.model;
        let mut canon: Option<Vec<Value>> = None;
        if m.symmetry.is_some() {
            let base = s.snapshot(self.nvars);
            // Variables are compared cheapest first (by shallow size, which no permutation changes, so the
            // order is the same for every state of an orbit): most permutations are decided on a small
            // function and the big sets are never permuted. With a VIEW the declared order is kept.
            let mut order: Vec<usize> = (0..base.len()).collect();
            if m.view.is_none() {
                let weight = |v: &Value| -> usize {
                    match v {
                        Value::Tuple(t) => t.len(),
                        Value::Record(r) => r.vals.len(),
                        Value::Fcn(f) => f.dom.len(),
                        Value::Set(s) => match &s.k {
                            SetK::Enum(e) => e.len(),
                            _ => usize::MAX,
                        },
                        _ => 0,
                    }
                };
                order.sort_by_key(|&i| weight(&base[i]));
            }
            let mut u: Vec<Value> = Vec::new();
            for (pi, p) in self.perms.iter().enumerate() {
                // Lexicographic comparison with the best candidate so far, variable by variable: most
                // permutations lose early and the rest of the state is never permuted.
                u.clear();
                u.extend(base.iter().cloned());
                let mut wins = false;
                let mut lost = false;
                for &i in &order {
                    if let Some(x) = self.permute_memo(&base[i], p, pi as u32)? {
                        u[i] = x;
                    }
                    if !wins {
                        match compare(&u[i], &canon.as_ref().unwrap_or(&base)[i])? {
                            Ordering::Greater => {
                                lost = true;
                                break;
                            }
                            Ordering::Less => wins = true,
                            Ordering::Equal => {}
                        }
                    }
                }
                if wins && !lost {
                    canon = Some(std::mem::take(&mut u));
                }
            }
        }
        if let Some(view) = &m.view {
            let t = match canon {
                Some(c) => StateData::new(c),
                None => s.clone(),
            };
            self.ev.set_state(&t, None);
            self.ev.init_mode.set(false);
            return Ok(vec![self.ev.eval(view.e, &view.ctx)?]);
        }
        Ok(match canon {
            Some(c) => c,
            None => s.snapshot(self.nvars),
        })
    }

    pub fn fingerprint(&self, s: &StateRef) -> R<u64> {
        if self.model.symmetry.is_none() && self.model.view.is_none() {
            return self.full_fingerprint(s);
        }
        Ok(fp_finish(fp_sum(&self.fingerprint_input(s)?)?))
    }
    /// The fingerprint of all the variables of `s`: `fingerprint` with no VIEW and no SYMMETRY.
    #[inline]
    pub(crate) fn full_fingerprint(&self, s: &StateRef) -> R<u64> {
        Ok(fp_finish(s.with(|vals| fp_sum(&vals[..self.nvars]))?))
    }
    /// The fingerprint of how all the variables of `s` are represented (`rep_word`), or None when one
    /// holds a set filter or an operator. Two states with equal values can print differently (`1..3` and
    /// `{1, 2, 3}`) and so take different steps (ToString), so a rebuilt state must be represented as the
    /// search's state was, not only be equal to it. It evaluates nothing: under a VIEW or SYMMETRY the
    /// search does not look at every variable, and enumerating a lazy set here would run its filter in
    /// another context than the search's own enumeration of it, if it ever comes, or build a set the
    /// search never needs. And it reads no cache that evaluating fills, so the search, a worker, the
    /// rebuild and a state read back from the queue all give the same one.
    pub(crate) fn rep_fingerprint(&self, s: &StateRef) -> Option<u64> {
        s.with(|vals| {
            let mut sum = 0u64;
            for (i, v) in vals[..self.nvars].iter().enumerate() {
                sum = sum.wrapping_add(var_term(i, rep_word(v)?));
            }
            Some(fp_finish(sum))
        })
    }
    /// Whether each state keeps its full fingerprint (`full`).
    pub(crate) fn tracks_full(&self) -> bool {
        !self.opts.record_graph && (self.model.view.is_some() || self.model.symmetry.is_some())
    }
    /// Records the full fingerprint of the state just given the next id. 0 when it has none (it holds a
    /// set filter, or something that is not a value): then it and every later state are kept, as they
    /// are once anything sets `keep`, and no later state needs one.
    pub(crate) fn note_full(&mut self, full: u64) {
        if self.keep {
            return;
        }
        self.keep = full == 0;
        self.full.push(full);
    }
    fn note_full_of(&mut self, s: &StateRef) {
        if self.tracks_full() && !self.keep {
            let full = self.rep_fingerprint(s).unwrap_or(0);
            self.note_full(full);
        }
    }

    /// Successors can be kept as rows and looked up before a state is built for them (see `flat`).
    pub(crate) fn is_flat(&self) -> bool {
        self.flat
    }
    /// The terms of `s`, for `row_fingerprint`. (The state was fingerprinted when it was found: the words
    /// of its values are cached.)
    pub(crate) fn parent_terms(&self, s: &StateRef, pt: &mut ParentTerms) -> R<()> {
        let nv = self.nvars;
        pt.term.resize(nv, 0);
        pt.sum = 0;
        s.with(|pv| {
            for k in 0..nv {
                pt.term[k] = var_term(k, value_word(&pv[k])?);
                pt.sum = pt.sum.wrapping_add(pt.term[k]);
            }
            Ok(())
        })
    }
    /// The fingerprint of a successor of `s` given as a row of variables (no VIEW, no SYMMETRY): the
    /// fingerprint of `s` with the terms of the changed variables replaced. Equal to `fingerprint` of the
    /// state with these variables.
    #[inline]
    pub(crate) fn row_fingerprint(&self, s: &StateRef, pt: &ParentTerms, row: &[Value]) -> R<u64> {
        s.with(|pv| {
            let mut sum = pt.sum;
            for k in 0..self.nvars {
                if !same_value(&row[k], &pv[k]) {
                    sum = sum.wrapping_sub(pt.term[k]).wrapping_add(var_term(k, value_word(&row[k])?));
                }
            }
            Ok(fp_finish(sum))
        })
    }

    pub fn result(&self, status: &'static str) -> CheckResult {
        CheckResult {
            status,
            name: None,
            message: None,
            trace: None,
            loop_to: None,
            loop_action: None,
            live_branches: 0,
            call_stack: None,
            code: None,
            generated: self.generated,
            distinct: self.count() as u64,
            queue: (self.count() - self.head.min(self.count())) as u64,
            depth: self.depth,
            init_generated: self.init_generated,
            init_distinct: self.init_distinct,
            print_summary: true,
            outdegree: self.outdegree(),
        }
    }
    pub fn error(&self, message: String, trace: Option<Vec<TraceStep>>) -> CheckResult {
        let mut r = self.result("error");
        r.message = Some(message);
        r.trace = trace;
        r
    }

    /// The level of state `i` (1 for an initial state).
    #[inline]
    pub fn level_of(&self, i: usize) -> u32 {
        self.level_start.partition_point(|&s| s <= i) as u32
    }
    /// Notes that the next state found is at level `l`.
    #[inline]
    pub(crate) fn note_level(&mut self, l: u32) {
        if l as usize > self.level_start.len() {
            self.level_start.push(self.count());
        }
    }
    /// Notes that an expanded state found `fresh` new states.
    #[inline]
    pub(crate) fn note_outdegree(&mut self, fresh: u32) {
        let d = fresh as usize;
        if d >= self.outdeg.len() {
            self.outdeg.resize(d + 1, 0);
        }
        self.outdeg[d] += 1;
    }

    fn outdegree(&self) -> Option<Outdegree> {
        let n: u64 = self.outdeg.iter().sum();
        if n == 0 {
            return None;
        }
        let sum: u64 = self.outdeg.iter().enumerate().map(|(d, c)| d as u64 * c).sum();
        let avg = (sum as f64 / n as f64 + 0.5).floor() as u32;
        // the degree at a position of the sorted list of degrees
        let at = |p: u64| -> u32 {
            let mut seen = 0;
            for (d, c) in self.outdeg.iter().enumerate() {
                seen += c;
                if seen > p {
                    return d as u32;
                }
            }
            unreachable!()
        };
        let p = ((n as f64 * 0.95).ceil() as u64).saturating_sub(1).min(n - 1);
        Some(Outdegree { min: at(0), avg, p95: at(p), max: at(n - 1) })
    }

    /// The shortest behaviour to state `id`: the states along its parent links. A state that is no longer
    /// held is found again as TLC does, by taking the search's steps again from the initial state
    /// (`replay`), or else by searching again (`rerun`). Both take each step in the context the search took
    /// it in (the level, and the registers, TLCCache values, random generator and stop request as they
    /// were when the search started, after ASSUME), check that each state is the one the search found
    /// (`is_state`), and print, write or run nothing. Everything they change is put back.
    /// None only when neither gives the states back, which no known specification does: the verdict then
    /// stands without its behaviour.
    pub fn trace_to(&self, id: usize) -> Option<Vec<TraceStep>> {
        let mut ids = vec![];
        let mut i = id as u32;
        while i != NO_PARENT {
            ids.push(i as usize);
            i = self.parent[i as usize];
        }
        ids.reverse();
        let states = if ids[0] >= self.base {
            ids.iter().map(|&i| self.state_at(i)).collect()
        } else {
            let ev = self.ev;
            let st = &ev.stats;
            let host = ev.host.borrow().clone();
            let saved = (st.level.get(), st.distinct.get(), st.generated.get(), st.queue.get(), st.diameter.get(), ev.extra_generated.get(), crate::intern::order_dependent());
            let now = EvContext::save(ev);
            *ev.host.borrow_mut() = Rc::new(crate::host::Muted(host.clone()));
            // Each way starts from the context the search started in: what a failed replay set (a register,
            // TLCSet("exit", TRUE)) must not reach the rerun.
            let from_start = || {
                if let Some(start) = &self.start {
                    start.clone().restore(ev);
                }
                ev.extra_generated.set(0);
            };
            // EVERYSTATE_REBUILD=rerun: no replay (differential testing of the two ways)
            let replayed = if std::env::var_os("EVERYSTATE_REBUILD").is_some_and(|v| v == "rerun") {
                None
            } else {
                from_start();
                self.replay(&ids)
            };
            let states = replayed.or_else(|| {
                from_start();
                self.rerun(&ids)
            });
            *ev.host.borrow_mut() = host;
            now.restore(ev);
            st.level.set(saved.0);
            st.distinct.set(saved.1);
            st.generated.set(saved.2);
            st.queue.set(saved.3);
            st.diameter.set(saved.4);
            ev.extra_generated.set(saved.5);
            if saved.6 {
                crate::intern::note_order_dependent();
            } else {
                crate::intern::clear_order_dependent();
            }
            match states {
                Some(states) => states,
                None => {
                    eprintln!("everystate: internal error: the behavior to state {} could not be rebuilt, so it is not printed", id + 1);
                    return None;
                }
            }
        };
        Some(ids.iter().zip(states).map(|(&i, state)| TraceStep { state, action: usize::try_from(self.act[i]).ok(), id: i as i64 }).collect())
    }
    /// The states `ids`, a behaviour from an initial state, by taking the search's steps again: a state
    /// that is not held is the first initial state, or successor of the state before it, in the order the
    /// search met them, that is in the model and is the state the search found. None when one is not found.
    fn replay(&self, ids: &[usize]) -> Option<Vec<StateRef>> {
        let mut out: Vec<StateRef> = Vec::with_capacity(ids.len());
        for (k, &id) in ids.iter().enumerate() {
            if id >= self.base {
                out.push(self.state_at(id));
                continue;
            }
            let found = match out.last() {
                None => self.search_init().ok()?.into_iter().find(|t| matches!(self.init_in_model(t), Ok(true)) && self.is_state(id, t)),
                Some(s) => {
                    let lvl = self.level_of(ids[k - 1]);
                    self.ev.stats.level.set(lvl as i64);
                    let (mut succs, mut acts) = (vec![], vec![]);
                    self.successors(s, &mut succs, &mut acts).ok()?;
                    succs.into_iter().find(|t| matches!(self.in_model(s, t, lvl), Ok(true)) && self.is_state(id, t))
                }
            };
            out.push(found?);
        }
        Some(out)
    }
    /// The states `ids` from a new search that keeps every state and stops once it has found the last of
    /// them that is not held. A state is dropped only once it has been expanded and the search has not yet
    /// evaluated anything whose result depends on the order of exploration (see `release`), ASSUME
    /// included, so up to there this search takes the same steps and gives the same ids. It starts after
    /// ASSUME, which the search evaluated once already, in the context the search started in (`trace_to`
    /// set it). None when it does not give them back.
    fn rerun(&self, ids: &[usize]) -> Option<Vec<StateRef>> {
        let last = ids.iter().copied().filter(|&i| i < self.base).max()?;
        let mut ck = Checker::new(self.model, CheckOptions { check_deadlock: self.opts.check_deadlock, record_graph: false, par: None });
        ck.keep = true;
        ck.stop_at = last + 1;
        ck.start = self.start.clone();
        ck.t_start = self.ev.host.borrow().now_ms();
        ck.explore(&mut NoEvents);
        ids.iter()
            .map(|&i| {
                if i >= self.base {
                    return Some(self.state_at(i));
                }
                let s = (i < ck.count()).then(|| ck.state_at(i))?;
                self.is_state(i, &s).then_some(s)
            })
            .collect()
    }
    /// Whether `t` is state `id` as the search found it: its fingerprint, taken at the state's level as the
    /// search took it, has that id, and so does its full fingerprint when the fingerprint set tells states
    /// apart by VIEW or symmetry only.
    fn is_state(&self, id: usize, t: &StateRef) -> bool {
        self.ev.stats.level.set(self.level_of(id) as i64);
        matches!(self.fingerprint(t), Ok(fp) if self.fps.get(fp) == Some(id as u32))
            && (!self.tracks_full() || self.full.get(id).is_some_and(|&f| f != 0 && self.rep_fingerprint(t) == Some(f)))
    }

    /// Whether initial state `s` is in the model: the constraints, at level 1. The level stays 1, at which
    /// the search takes the state's fingerprint.
    pub(crate) fn init_in_model(&self, s: &StateRef) -> R<bool> {
        self.ev.stats.level.set(1);
        for c in &self.model.constraints {
            if !self.eval_pred(c, s, None)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// Whether successor `t` of `s`, a state at level `lvl`, is in the model: the constraints at the
    /// successor's level, then the action constraints at the parent's. The level is then the successor's,
    /// at which the search takes its fingerprint and checks the invariants.
    pub(crate) fn in_model(&self, s: &StateRef, t: &StateRef, lvl: u32) -> R<bool> {
        let level = &self.ev.stats.level;
        level.set(lvl as i64 + 1);
        for c in &self.model.constraints {
            if !self.eval_pred(c, t, None)? {
                return Ok(false);
            }
        }
        level.set(lvl as i64);
        for c in &self.model.action_constraints {
            if !self.eval_pred(c, s, Some(t))? {
                level.set(lvl as i64 + 1);
                return Ok(false);
            }
        }
        level.set(lvl as i64 + 1);
        Ok(true)
    }

    /// Holds a new state until it is expanded: as a value, or serialized in the queue once the states held
    /// would take more than the queue's memory budget as values. What a value costs is estimated from the
    /// serialized size of one state in 1024.
    fn hold(&mut self, t: &StateRef) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let id = self.count();
            if self.serialize || id % 1024 == 0 {
                let mut buf = vec![];
                if crate::par::ser_state(t, self.nvars, &mut buf) {
                    if self.serialize {
                        self.queue.push(id, &buf);
                        self.states.push_back(self.empty.clone());
                        return;
                    }
                    let one = 48 + 16 * self.nvars + buf.len();
                    self.value_bytes = if self.value_bytes == 0 { one } else { (self.value_bytes * 7 + one) / 8 };
                    self.serialize = self.states.len().saturating_mul(self.value_bytes) > self.queue.budget();
                }
            }
        }
        self.states.push_back(t.clone());
    }

    /// Forgets the states that have been expanded, unless they are all kept (`keep`); the first time the
    /// search turns out to depend on the order of exploration, every state from here on is kept.
    pub(crate) fn release(&mut self) {
        if self.keep {
            return;
        }
        if crate::intern::order_dependent() {
            self.keep = true;
            return;
        }
        while self.base < self.head {
            self.states.pop_front();
            self.base += 1;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.queue.release(self.base);
    }
    fn trace_plus(&self, sid: usize, t: &StateRef, a: usize, id: i64) -> Option<Vec<TraceStep>> {
        let mut tr = self.trace_to(sid)?;
        tr.push(TraceStep { state: t.clone(), action: Some(a), id });
        Some(tr)
    }

    pub fn eval_pred(&self, p: &Pred, s: &StateRef, t: Option<&StateRef>) -> R<bool> {
        self.eval_pred_at(p.e, &p.ctx, s, t)
    }
    pub fn eval_pred_at(&self, e: N, ctx: &C, s: &StateRef, t: Option<&StateRef>) -> R<bool> {
        let ev = self.ev;
        ev.set_state(s, t);
        ev.init_mode.set(false);
        ev.prime_depth.set(0);
        ev.call_depth.set(0);
        ev.n_assigned.set(0);
        ev.eval_bool(e, ctx)
    }

    /// Re-run a failing evaluation while recording the chain of nested expressions being evaluated.
    pub fn nested_expressions(&self, p: &Pred, s: &StateRef, t: Option<&StateRef>) -> String {
        let ev = self.ev;
        ev.trace_stack.borrow_mut().clear();
        ev.set_tracing(true);
        let _ = self.eval_pred(p, s, t);
        ev.set_tracing(false);
        let stack = std::mem::take(&mut *ev.trace_stack.borrow_mut());
        let mut lines: Vec<String> = vec![];
        let mut last: Option<N> = None;
        for n in stack {
            if std::ptr::eq(n, p.e) || last.map_or(false, |l| std::ptr::eq(l, n)) || n.loc[0] == 0 || matches!(n.e, E::Num(_) | E::Str(..)) {
                continue;
            }
            last = Some(n);
            lines.push(format!(
                "{}. Line {}, column {} to line {}, column {} in {}",
                lines.len(),
                n.loc[0],
                n.loc[1],
                n.loc[2],
                n.loc[3],
                n.module_str().unwrap_or_else(|| self.model.root_name.clone())
            ));
        }
        if lines.is_empty() { "    The error call stack is empty.\n".to_string() } else { lines.join("\n") + "\n" }
    }

    pub fn check_assumptions(&self) -> Option<CheckResult> {
        let ev = self.ev;
        for a in &self.model.root.assumes {
            if a.axiom {
                continue; // TLC does not evaluate AXIOMs
            }
            ev.set_state(&self.empty, None);
            ev.init_mode.set(false);
            let at = loc_str(&a.e.loc, &a.module.to_string());
            if std::env::var_os("EVERYSTATE_DEBUG_ASSUMES").is_some() {
                // debugging aid: report every failing assumption instead of stopping at the first
                if std::env::var("EVERYSTATE_DEBUG_ASSUMES").map_or(false, |v| v == "2") {
                    eprintln!("CHECK {}", at);
                }
                match ev.eval(a.e, &None) {
                    Ok(Value::Bool(true)) => {}
                    Ok(v) => eprintln!("ASSUME {}: {}", at, if matches!(v, Value::Bool(false)) { "FALSE" } else { "not boolean" }),
                    Err(e) => eprintln!("ASSUME {}: {}", at, self.describe_err(&e, false).replace('\n', " | ")),
                }
                continue;
            }
            match ev.eval(a.e, &None) {
                Err(e) => {
                    let mut r = match *e {
                        Fail::Tla(t) => self.error(format!("Evaluating assumption {} failed.\n{}", at, t.msg), None),
                        _ => self.error(format!("Evaluating assumption {} failed.", at), None),
                    };
                    r.code = Some(2105);
                    r.print_summary = false;
                    return Some(r);
                }
                Ok(Value::Bool(true)) => {}
                Ok(Value::Bool(false)) => {
                    let mut r = self.result("assumption");
                    r.message = Some(format!("Assumption {} is false.", at));
                    r.print_summary = false;
                    return Some(r);
                }
                Ok(_) => {
                    let mut r = self.error(format!("The assumption {} was not a boolean.", at), None);
                    r.print_summary = false;
                    return Some(r);
                }
            }
        }
        None
    }

    pub fn describe_err(&self, e: &Fail, with_loc: bool) -> String {
        match e {
            Fail::Tla(t) => {
                if t.kind == "stack" {
                    return "Stack overflow while evaluating the specification (recursion too deep). Re-run with a larger stack.".into();
                }
                let mut m = t.msg.clone();
                if with_loc {
                    if let Some(l) = t.loc {
                        if l[0] > 0 {
                            m += &format!("\n(evaluating the expression at line {}, col {} to line {}, col {} of module {})", l[0], l[1], l[2], l[3], t.module.as_deref().unwrap_or("?"));
                        }
                    }
                }
                m
            }
            Fail::Found => "internal error: unexpected control flow".into(),
            Fail::Check { message, .. } => message.clone(),
        }
    }

    pub fn missing(&self, s: &StateData) -> Vec<String> {
        let mut v: Vec<String> = self.model.vars.iter().enumerate().filter(|(j, _)| s.is_undef(*j)).map(|(_, d)| d.name.to_string()).collect();
        v.sort();
        v
    }

    /// All states satisfying the initial predicate, in enumeration order (duplicates included).
    pub fn enumerate_init(&self) -> R<Vec<StateRef>> {
        let ev = self.ev;
        let nv = self.nvars;
        let mut found: Vec<StateRef> = vec![];
        let buf = StateData::blank(nv);
        ev.set_state(&buf, None);
        ev.init_mode.set(true);
        ev.prime_depth.set(0);
        ev.call_depth.set(0);
        ev.n_assigned.set(0);
        fn go(ck: &Checker, preds: &[Pred], i: usize, buf: &StateRef, found: &mut Vec<StateRef>) -> R<()> {
            if i == preds.len() {
                for k in 0..ck.nvars {
                    if buf.is_undef(k) {
                        let missing = ck.missing(buf);
                        let many = missing.len() > 1;
                        return Err(Box::new(Fail::Check {
                            status: "init-error",
                            message: format!(
                                "current state is not a legal state\nWhile working on the initial state:\nThe variable{} {} {} not assigned a value by the initial predicate.",
                                if many { "s" } else { "" },
                                missing.join(", "),
                                if many { "are" } else { "is" }
                            ),
                        }));
                    }
                }
                found.push(StateData::new(buf.snapshot(ck.nvars)));
                return Ok(());
            }
            ck.ev.enumerate(preds[i].e, &preds[i].ctx, &mut || go(ck, preds, i + 1, buf, found))
        }
        let r = go(self, &self.model.inits, 0, &buf, &mut found);
        ev.init_mode.set(false);
        r.map(|_| found)
    }

    /// As `enumerate_init`, with a failure already turned into a result; no initial predicate gives no states.
    pub fn init_states(&self) -> Result<Vec<StateRef>, CheckResult> {
        if self.model.inits.is_empty() {
            return Ok(vec![]);
        }
        self.enumerate_init().map_err(|e| match *e {
            Fail::Check { status, message } => {
                let mut r = self.result(status);
                r.message = Some(message);
                r
            }
            ref other => self.error(self.describe_err(other, true), None),
        })
    }

    /// The initial states as the search enumerates them: before any state has a level (TLCGet("level")
    /// is 0).
    fn search_init(&self) -> R<Vec<StateRef>> {
        self.ev.stats.level.set(0);
        self.enumerate_init()
    }

    // Enumerate initial states.
    fn compute_init(&mut self, #[allow(unused_variables)] events: &mut dyn Events) -> Option<CheckResult> {
        let m = self.model;
        if m.inits.is_empty() {
            return None;
        }
        let found = match self.search_init() {
            Ok(f) => f,
            Err(e) => {
                return Some(match *e {
                    Fail::Check { status, message } => {
                        let mut r = self.result(status);
                        r.message = Some(message);
                        r
                    }
                    ref other => self.error(self.describe_err(other, true), None),
                })
            }
        };
        self.set_level(1);
        // the workers may take the initial states up to one the sequential code has to look at
        #[cfg(not(target_arch = "wasm32"))]
        let found = {
            let done = crate::par::init(self, &found, events);
            self.sync_stats();
            found.into_iter().skip(done)
        };
        for s in found {
            self.generated += 1;
            self.init_generated += 1;
            let mut unseen = true;
            let mut id: i64 = -1;
            let step: R<()> = (|| {
                if self.init_in_model(&s)? {
                    let fp = self.fingerprint(&s)?;
                    let nid = self.count();
                    id = nid as i64;
                    unseen = self.fps.put(fp, nid as u32).is_none();
                    if unseen {
                        self.note_level(1);
                        self.hold(&s);
                        self.note_full_of(&s);
                        self.parent.push(NO_PARENT);
                        self.act.push(-1);
                        self.inits.push(nid as u32);
                        if self.opts.record_graph {
                            self.succ.push(vec![]);
                            self.succ_act.push(vec![]);
                            if let Some(ss) = &mut self.succ_state {
                                ss.push(vec![]);
                            }
                        }
                        self.depth = self.depth.max(1);
                        self.init_distinct += 1;
                    }
                }
                Ok(())
            })();
            self.sync_stats();
            let one = |id: i64| Some(vec![TraceStep { state: s.clone(), action: None, id }]);
            if let Err(e) = step {
                return Some(self.error(self.describe_err(&e, true), one(-1)));
            }
            if unseen {
                for inv in &m.invariants {
                    match self.eval_pred(inv, &s, None) {
                        Err(e) => {
                            let mut r = self.error(format!("Evaluating invariant {} failed.\n{}", inv.name, self.describe_err(&e, true)), one(-1));
                            r.code = Some(2111);
                            return Some(r);
                        }
                        Ok(false) => {
                            let mut r = self.result("invariant-init");
                            r.name = Some(inv.name.clone());
                            r.trace = one(id);
                            r.print_summary = false;
                            return Some(r);
                        }
                        Ok(true) => {}
                    }
                }
                for p in &m.implied_inits {
                    match self.eval_pred(p, &s, None) {
                        Err(e) => {
                            return Some(self.error(format!("Evaluating property {} failed.\n{}", p.name, self.describe_err(&e, true)), one(-1)));
                        }
                        Ok(false) => {
                            let mut r = self.result("implied-init");
                            r.name = Some(p.name.clone());
                            r.trace = one(id);
                            r.print_summary = false;
                            return Some(r);
                        }
                        Ok(true) => {}
                    }
                }
            }
        }
        None
    }

    // Successors of one state, as (state, action index) pairs in action order.
    pub fn successors(&self, s: &StateRef, out: &mut Vec<StateRef>, out_act: &mut Vec<u32>) -> R<()> {
        self.successors_with(s, &mut StateSink { out, act: out_act })
    }
    /// As `successors`, without allocating a state per successor: the variables of each successor are
    /// appended to `out` (`nvars` values per successor).
    pub(crate) fn successors_flat(&self, s: &StateRef, out: &mut Vec<Value>, out_act: &mut Vec<u32>) -> R<()> {
        self.successors_with(s, &mut RowSink { out, act: out_act, n: self.nvars })
    }
    fn successors_with(&self, s: &StateRef, sink: &mut dyn Sink) -> R<()> {
        if let Some(plans) = &self.plans {
            plans.tick();
        }
        let ev = self.ev;
        let m = self.model;
        let n = self.nvars;
        let actions = &m.actions;
        let mut nxt = StateData::blank(n);
        for (ai, a) in actions.iter().enumerate() {
            // The buffer is all-unassigned again after an enumeration; reuse it unless a lazy value kept a
            // reference to it (ours plus the evaluator's make two).
            if Rc::strong_count(&nxt) > 2 {
                nxt = StateData::blank(n);
            }
            ev.set_state(s, Some(&nxt));
            ev.init_mode.set(false);
            ev.prime_depth.set(0);
            ev.call_depth.set(0);
            ev.n_assigned.set(0);
            if let (Some(plans), false) = (&self.plans, ev.steps.enabled.get()) {
                let mark = sink.mark();
                let attempt = plans.run_action(ev, ai, s, &nxt, n, &mut || {
                    if !nxt.all_defined(n) {
                        // (the tree-walker, run again below, words the error)
                        return Err(Box::new(Fail::Check { status: "incomplete", message: String::new() }));
                    }
                    nxt.with(|v| sink.emit(&v[..n], ai as u32));
                    Ok(())
                });
                match attempt {
                    Some(Ok(())) => continue,
                    Some(Err(_)) => {
                        // The compiled attempt failed: forget what it produced and let the tree-walker
                        // evaluate the action from the start (it decides whether, and how, this is an error).
                        sink.truncate(mark);
                        nxt = StateData::blank(n);
                        ev.set_state(s, Some(&nxt));
                        ev.init_mode.set(false);
                        ev.prime_depth.set(0);
                        ev.call_depth.set(0);
                        ev.n_assigned.set(0);
                    }
                    None => {}
                }
            }
            let nxt = &nxt;
            let mut found = || {
                if !nxt.all_defined(n) {
                    let missing = self.missing(nxt);
                    let which = if actions.len() == 1 { "the next-state action".to_string() } else { format!("action {} of the next-state relation", a.name) };
                    return Err(Box::new(Fail::Check {
                        status: "incomplete",
                        message: format!(
                            "Successor state is not completely specified by {}. The following variable{} not defined: {}.",
                            which,
                            if missing.len() > 1 { "s are" } else { " is" },
                            missing.join(", ")
                        ),
                    }));
                }
                nxt.with(|v| sink.emit(&v[..n], ai as u32));
                Ok(())
            };
            if ev.steps.enabled.get() {
                ev.enumerate_units(ai, a.e, &a.ctx, &mut found)?;
            } else {
                ev.enumerate(a.e, &a.ctx, &mut found)?;
            }
        }
        Ok(())
    }

    /// An invariant in a state: compiled code when there is some and it succeeds, else the tree-walker.
    pub(crate) fn eval_invariant(&self, i: usize, s: &StateRef) -> R<bool> {
        if let Some(plans) = &self.plans {
            let ev = self.ev;
            ev.set_state(s, None);
            ev.init_mode.set(false);
            ev.prime_depth.set(0);
            ev.call_depth.set(0);
            ev.n_assigned.set(0);
            if let Some(b) = plans.run_invariant(ev, i, s, self.nvars) {
                return Ok(b);
            }
        }
        self.eval_pred(&self.model.invariants[i], s, None)
    }

    pub fn run(&mut self, events: &mut dyn Events) -> CheckResult {
        let host = self.ev.host.borrow().clone();
        *self.ev.host.borrow_mut() = Rc::new(crate::host::Watched(host.clone()));
        let r = self.search(events);
        *self.ev.host.borrow_mut() = host;
        #[cfg(feature = "memstats")]
        self.mem_report("search-end");
        #[cfg(not(target_arch = "wasm32"))]
        crate::par::finish(self);
        #[cfg(feature = "memstats")]
        self.mem_report("after-finish");
        if self.ev.steps.enabled.get() {
            let m = self.model;
            let report = self.ev.steps.report(&|ai| format!("{}{}", m.actions[ai].name, m.actions[ai].params));
            eprint!("{}", report);
        }
        if let (Some(p), true) = (&self.plans, std::env::var_os("EVERYSTATE_EVAL_STATS").is_some()) {
            eprint!("{}", p.report());
        }
        r
    }

    fn search(&mut self, events: &mut dyn Events) -> CheckResult {
        self.t_start = self.ev.host.borrow().now_ms();
        #[cfg(feature = "memstats")]
        {
            self.mem_base = crate::memstats::live();
        }
        // From here on, evaluating anything whose result depends on the order of exploration or on the
        // outside world keeps every state (see `release`). ASSUME too: a register it sets, a file it writes
        // or a command it runs is part of what the steps after it see.
        crate::intern::clear_order_dependent();
        if let Some(r) = self.check_assumptions() {
            return r;
        }
        self.start = Some(EvContext::save(self.ev));
        self.explore(events)
    }

    /// The search after ASSUME; also the new search of `rerun`, which does not evaluate ASSUME again.
    fn explore(&mut self, events: &mut dyn Events) -> CheckResult {
        let m = self.model;
        #[cfg(not(target_arch = "wasm32"))]
        crate::par::prepare(self);
        if let Some(r) = self.compute_init(events) {
            return r;
        }
        events.init_done(self.init_generated, self.init_distinct);
        let mut succs: Vec<StateRef> = vec![];
        let mut succ_act: Vec<u32> = vec![];
        let flat = self.flat;
        let nv = self.nvars;
        // flat mode: the variables of all successors of the current state, and the fingerprint terms of
        // the current state's variables
        let mut rows: Vec<Value> = vec![];
        let mut pterms = ParentTerms::default();
        let record = self.opts.record_graph;
        let ev = self.ev;
        self.last_progress = ev.host.borrow().now_ms();
        if m.inits.is_empty() {
            return self.result("ok");
        }
        if m.actions.is_empty() {
            let mut r = self.error("No next state actions defined to generate successor states from.".into(), None);
            r.code = Some(2115);
            r.print_summary = false;
            return r;
        }
        #[cfg(feature = "memstats")]
        let mut last_lvl = 0u32;
        while self.head < self.count() && self.count() < self.stop_at && !ev.stats.stop_requested.get() {
            self.release();
            let sid = self.head;
            #[cfg(feature = "memstats")]
            if self.level_of(sid) != last_lvl {
                last_lvl = self.level_of(sid);
                self.mem_report("level");
            }
            #[cfg(not(target_arch = "wasm32"))]
            if sid == self.level_end {
                // a level starts here: it is searched by the workers when that pays
                self.level_end = self.count();
                if crate::par::level(self, events) {
                    continue;
                }
            }
            self.head += 1;
            let s = self.state_at(sid);
            let lvl = self.level_of(sid);
            self.cur_level = lvl;
            self.sync_stats();
            succs.clear();
            succ_act.clear();
            rows.clear();
            let generated = if flat { self.successors_flat(&s, &mut rows, &mut succ_act) } else { self.successors(&s, &mut succs, &mut succ_act) };
            if let Err(e) = generated {
                return match *e {
                    Fail::Check { status, message } => {
                        let mut r = self.result(status);
                        r.message = Some(message);
                        r.trace = self.trace_to(sid);
                        r.queue = (self.count() - self.head) as u64;
                        r
                    }
                    ref other => self.error(self.describe_err(other, true), self.trace_to(sid)),
                };
            }
            let extra = ev.extra_generated.replace(0);
            self.generated += extra;
            let mut fresh = 0u32;
            if flat && !succ_act.is_empty() {
                if let Err(e) = self.parent_terms(&s, &mut pterms) {
                    return self.error(self.describe_err(&e, true), self.trace_to(sid));
                }
            }
            for i in 0..succ_act.len() {
                let ai = succ_act[i] as usize;
                self.generated += 1;
                ev.stats.generated.set(self.generated as i64);
                let mut known_fp: Option<u64> = None;
                let t = if flat {
                    let row = &rows[i * nv..(i + 1) * nv];
                    match self.row_fingerprint(&s, &pterms, row) {
                        // seen before: nothing else looks at this successor, so no state is built for it
                        Ok(fp) if self.fps.contains(fp) => continue,
                        Ok(fp) => known_fp = Some(fp),
                        Err(_) => {} // reported below, as when every successor is a state
                    }
                    StateData::new(row.to_vec())
                } else {
                    succs[i].clone()
                };
                let mut in_model = true;
                let mut unseen = true;
                let mut id: i64 = -1;
                let step: R<()> = (|| {
                    in_model = self.in_model(&s, &t, lvl)?;
                    if in_model {
                        let fp = match known_fp {
                            Some(fp) => fp,
                            None => self.fingerprint(&t)?,
                        };
                        let nid = self.count();
                        match self.fps.put(fp, nid as u32) {
                            None => {
                                id = nid as i64;
                                self.note_level(lvl + 1);
                                self.hold(&t);
                                self.note_full_of(&t);
                                self.parent.push(sid as u32);
                                self.act.push(ai as i32);
                                if record {
                                    self.succ.push(vec![]);
                                    self.succ_act.push(vec![]);
                                    if let Some(ss) = &mut self.succ_state {
                                        ss.push(vec![]);
                                    }
                                }
                                if lvl + 1 > self.depth {
                                    self.depth = lvl + 1;
                                    ev.stats.diameter.set(self.depth as i64);
                                }
                                fresh += 1;
                                ev.stats.distinct.set(self.count() as i64);
                                ev.stats.queue.set(self.count() as i64 - self.head as i64);
                            }
                            Some(ex) => {
                                unseen = false;
                                id = ex as i64;
                            }
                        }
                        if record {
                            self.succ[sid].push(id as u32);
                            self.succ_act[sid].push(ai as u32);
                            if let Some(ss) = &mut self.succ_state {
                                ss[sid].push(t.clone());
                            }
                        }
                    }
                    Ok(())
                })();
                if let Err(e) = step {
                    return self.error(self.describe_err(&e, true), self.trace_plus(sid, &t, ai, -1));
                }
                if unseen {
                    for (ii, inv) in m.invariants.iter().enumerate() {
                        match self.eval_invariant(ii, &t) {
                            Err(e) => {
                                let mut r = self.error(format!("Evaluating invariant {} failed.\n{}", inv.name, self.describe_err(&e, false)), self.trace_plus(sid, &t, ai, id));
                                r.code = Some(2111);
                                if !in_model {
                                    r.call_stack = Some(self.nested_expressions(inv, &t, None));
                                }
                                if in_model {
                                    r.queue = r.queue.saturating_sub(1); // the new state has not been enqueued yet
                                }
                                return r;
                            }
                            Ok(false) => {
                                let mut r = self.result("invariant");
                                r.name = Some(inv.name.clone());
                                r.trace = self.trace_plus(sid, &t, ai, id);
                                if in_model {
                                    r.queue = r.queue.saturating_sub(1);
                                }
                                return r;
                            }
                            Ok(true) => {}
                        }
                    }
                }
                self.set_level(lvl);
                for p in &m.implied_actions {
                    match self.eval_pred(p, &s, Some(&t)) {
                        Err(e) => {
                            return self.error(format!("Evaluating action property {} failed.\n{}", p.name, self.describe_err(&e, true)), self.trace_plus(sid, &t, ai, id));
                        }
                        Ok(false) => {
                            let mut r = self.result("action-property");
                            r.name = Some(p.name.clone());
                            r.trace = self.trace_plus(sid, &t, ai, id);
                            if in_model && unseen {
                                r.queue = r.queue.saturating_sub(1);
                            }
                            return r;
                        }
                        Ok(true) => {}
                    }
                }
            }
            self.note_outdegree(fresh);
            if succ_act.is_empty() && self.opts.check_deadlock {
                let mut r = self.result("deadlock");
                r.trace = self.trace_to(sid);
                return r;
            }
            if sid & 1023 == 0 {
                let now = ev.host.borrow().now_ms();
                if now - self.last_progress > 60000.0 {
                    self.last_progress = now;
                    events.progress(self.depth, self.generated, self.count() as u64, (self.count() - self.head) as u64);
                }
            }
        }
        self.sync_stats();
        self.result("ok")
    }
}
