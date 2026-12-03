//! Runtime values. Functions are kept in canonical form: domain 1..n => Tuple, non-empty all-string
//! domain => Record, anything else => Fcn. Sets are an explicit sorted vector or a symbolic set.
use crate::ast::N;
use crate::eval::{ev, Closure, Ctx, DefRef, Lazy, LazyFcn, StateRef};
use crate::intern::*;
use std::cell::{Cell, OnceCell};
use std::cmp::Ordering;
use std::rc::Rc;

#[derive(Clone)]
pub enum Value {
    Undef,
    Bool(bool),
    Int(i64),
    Str(StrId),
    Model(StrId),
    Tuple(Rc<TupleV>),
    Record(Rc<RecordV>),
    Fcn(Rc<FcnV>),
    Set(Rc<SetV>),
    Closure(Rc<Closure>),
    DefRef(Rc<DefRef>),
    LazyFcn(Rc<LazyFcn>),
    Thunk(Rc<Lazy>),
}

/// A sequence / tuple. `h` caches the fingerprint hash of the value (0 = not computed yet); `canon`
/// marks a value interned by `hashcons` (0 = not interned; see `hashcons::Canon`).
pub struct TupleV {
    pub e: Vec<Value>,
    pub h: Cell<u64>,
    pub canon: Cell<u64>,
}
impl TupleV {
    #[inline]
    pub fn rc(e: Vec<Value>) -> Rc<TupleV> {
        Rc::new(TupleV { e, h: Cell::new(0), canon: Cell::new(0) })
    }
}
impl std::ops::Deref for TupleV {
    type Target = Vec<Value>;
    #[inline]
    fn deref(&self) -> &Vec<Value> {
        &self.e
    }
}

pub struct RecordV {
    pub names: Rc<Vec<StrId>>, // sorted by string id
    pub vals: Vec<Value>,
    pub h: Cell<u64>,
    pub canon: Cell<u64>,
}
impl RecordV {
    #[inline]
    pub fn new(names: Rc<Vec<StrId>>, vals: Vec<Value>) -> RecordV {
        RecordV { names, vals, h: Cell::new(0), canon: Cell::new(0) }
    }
    #[inline]
    pub fn get(&self, name: StrId) -> Option<&Value> {
        self.names.iter().position(|n| *n == name).map(|i| &self.vals[i])
    }
}
pub struct FcnV {
    pub dom: Rc<Vec<Value>>, // sorted, deduplicated
    pub vals: Vec<Value>,
    pub h: Cell<u64>,
    pub canon: Cell<u64>,
}
impl FcnV {
    #[inline]
    pub fn new(dom: Rc<Vec<Value>>, vals: Vec<Value>) -> FcnV {
        FcnV { dom, vals, h: Cell::new(0), canon: Cell::new(0) }
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Inf {
    Nat,
    Int,
    Real,
    String,
}

pub struct FilterSet {
    pub s: Rc<SetV>,
    pub node: N, // the SetFilter node
    pub ctx: Option<Rc<Ctx>>,
    pub cur: StateRef,
    pub nxt: Option<StateRef>,
    /// an enumeration or a membership test of this set failed: a behaviour or a message prints it as written
    /// rather than evaluate its predicate again
    pub failed: Cell<bool>,
}

pub enum SetK {
    Enum(Vec<Value>),
    Interval(i64, i64),
    Subset(Rc<SetV>),
    FcnSet(Rc<SetV>, Rc<SetV>),
    RecSet(Rc<Vec<StrId>>, Vec<Rc<SetV>>),
    Cross(Vec<Rc<SetV>>),
    Seq(Rc<SetV>),
    Inf(Inf),
    Any,
    KSubset(i64, Rc<SetV>),
    // TLC's lazy SetCup / SetCap / SetDiff / SetPred values
    Cup(Rc<SetV>, Rc<SetV>),
    Cap(Rc<SetV>, Rc<SetV>),
    Diff(Rc<SetV>, Rc<SetV>),
    Union(Vec<Rc<SetV>>),
    Filter(Box<FilterSet>),
}

pub struct SetV {
    pub k: SetK,
    cache: OnceCell<Vec<Value>>,
    shape: OnceCell<FcnShape>,
    h: Cell<u64>,
    pub canon: Cell<u64>,
    /// A lazy union or UNION that TLC has converted and cached (`convertAndCache`, which its fingerPrint,
    /// size and permute call), so that enumerating it gives its distinct elements: SetCupValue.elements()
    /// is `if (this.cupSet == null || this.cupSet == SetEnumValue.DummyEnum) return new Enumerator(); return
    /// this.cupSet.elements();`, and UnionValue.elements() the same with `realSet`. The cache alone does not
    /// say so: this build also caches a set it enumerates, where TLC's enumerator gives every element of
    /// each side, duplicates too (`mark_converted`).
    converted: Cell<bool>,
}

thread_local! {
    static EMPTY_TUPLE: Value = Value::Tuple(TupleV::rc(Vec::new()));
    static EMPTY_SET: Rc<SetV> = Rc::new(SetV::new(SetK::Enum(Vec::new())));
}
pub fn empty_tuple() -> Value {
    EMPTY_TUPLE.with(|v| v.clone())
}
pub fn empty_set() -> Rc<SetV> {
    EMPTY_SET.with(|v| v.clone())
}

impl SetV {
    pub fn new(k: SetK) -> SetV {
        SetV { k, cache: OnceCell::new(), shape: OnceCell::new(), h: Cell::new(0), canon: Cell::new(0), converted: Cell::new(false) }
    }
    /// Whether TLC has converted this lazy union or UNION (`converted`).
    pub fn is_converted(&self) -> bool {
        self.converted.get()
    }
    /// A lazy union or UNION read back (`codec`) as converted, as it was when it was written.
    pub fn converted_from_codec(self) -> SetV {
        self.converted.set(matches!(self.k, SetK::Cup(..) | SetK::Union(_)));
        self
    }
    pub fn of(elems: Vec<Value>) -> Value {
        Value::Set(Rc::new(SetV::new(SetK::Enum(elems))))
    }
    /// The canonical shape of functions whose domain is this set (cached: it is shared by all such functions).
    pub fn fcn_shape(&self) -> R<&FcnShape> {
        if let Some(s) = self.shape.get() {
            return Ok(s);
        }
        let sh = FcnShape::of(self.elems()?);
        let _ = self.shape.set(sh);
        Ok(self.shape.get().unwrap())
    }
    #[inline]
    pub fn reducible(&self) -> bool {
        matches!(self.k, SetK::Enum(_) | SetK::Interval(..))
    }
    /// Is the set finite? An enumerable set is, and so is the set of k-subsets of a finite set, which
    /// is kept as it is and never enumerated.
    pub fn finite(&self) -> bool {
        match &self.k {
            SetK::KSubset(_, b) => self.enumerable() || b.finite(),
            _ => self.enumerable(),
        }
    }
    pub fn enumerable(&self) -> bool {
        match &self.k {
            SetK::Enum(_) | SetK::Interval(..) => true,
            SetK::Subset(b) => b.enumerable(),
            SetK::FcnSet(d, r) => d.enumerable() && r.enumerable(),
            SetK::RecSet(_, s) | SetK::Cross(s) => s.iter().all(|x| x.enumerable()),
            SetK::Seq(_) | SetK::Inf(_) | SetK::Any => false,
            SetK::KSubset(k, _) => *k == 0, // kSubset(0, S) = {{}} whatever S is
            SetK::Cup(a, b) => a.enumerable() && b.enumerable(),
            SetK::Cap(a, b) => a.enumerable() || b.enumerable(),
            SetK::Diff(a, _) => a.enumerable(),
            SetK::Union(ss) => ss.iter().all(|x| x.enumerable()),
            SetK::Filter(f) => f.s.enumerable(),
        }
    }
    pub fn size(&self) -> R<i64> {
        Ok(match &self.k {
            SetK::Enum(e) => e.len() as i64,
            SetK::Interval(lo, hi) => (hi - lo + 1).max(0),
            SetK::Subset(b) => {
                let n = b.size()?;
                if n >= 62 { i64::MAX } else { 1i64 << n }
            }
            SetK::FcnSet(d, r) => {
                let (r, d) = (r.size()?, d.size()?);
                r.checked_pow(d.min(u32::MAX as i64) as u32).unwrap_or(i64::MAX)
            }
            SetK::RecSet(_, s) | SetK::Cross(s) => {
                let mut n: i64 = 1;
                for x in s {
                    n = n.saturating_mul(x.size()?);
                }
                n
            }
            SetK::KSubset(k, b) if *k > 0 && b.enumerable() => {
                // n choose k, through the short side of Pascal's triangle
                let n = b.size()? as i128;
                let k = (*k as i128).min(n - *k as i128);
                if k < 0 {
                    return Ok(0);
                }
                let mut c: i128 = 1;
                for i in 0..k {
                    c = c * (n - i) / (i + 1);
                    if c > i64::MAX as i128 {
                        return Ok(i64::MAX);
                    }
                }
                c as i64
            }
            _ => self.elems()?.len() as i64,
        })
    }
    pub fn contains(&self, v: &Value) -> R<bool> {
        match &self.k {
            SetK::Enum(e) => Ok(bsearch(e, v)?.is_some()),
            SetK::Interval(lo, hi) => match v {
                Value::Int(i) => Ok(i >= lo && i <= hi),
                Value::Model(m) if hi >= lo => model_member(*m, self),
                _ => {
                    if hi < lo {
                        Ok(false)
                    } else {
                        eval_err(format!("Attempted to check if the value:\n{}\nis in the integer interval {}", fmt(v), fmt_set(self)))
                    }
                }
            },
            SetK::Subset(base) => {
                // (TLC's SubsetValue.member: what it cannot enumerate, a set or not, is an error)
                let s = match v {
                    Value::Set(s) if s.enumerable() => s,
                    _ => return eval_err(format!("Attempted to check if the non-enumerable value\n{}\nis element of\n{}", fmt(v), fmt_set(self))),
                };
                for x in s.elems()? {
                    if !base.contains(x)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            SetK::FcnSet(dom, rng) => {
                // the common shape, a function whose domain is literally the set's (scalars in the same
                // order), without building the domain as a set
                let same_dom = match (v, &dom.k) {
                    (Value::Fcn(f), SetK::Enum(e)) => f.dom.len() == e.len() && f.dom.iter().zip(e.iter()).all(|(x, y)| scalar_cmp(x, y) == Some(Ordering::Equal)),
                    (Value::Tuple(t), SetK::Interval(1, hi)) => t.len() as i64 == *hi,
                    _ => false,
                };
                if same_dom {
                    for x in fcn_values(v)? {
                        if !rng.contains(x)? {
                            return Ok(false);
                        }
                    }
                    return Ok(true);
                }
                let d = match domain_of(v) {
                    None => {
                        return match v {
                            Value::Model(m) => model_member(*m, self),
                            Value::Set(_) | Value::Int(_) | Value::Bool(_) | Value::Str(_) | Value::Undef => {
                                eval_err(format!("Attempted to check if \n{}\nwhich is not a TLC function value, is in the set of functions:\n{}", fmt(v), fmt_set(self)))
                            }
                            _ => Ok(false),
                        };
                    }
                    Some(d) => d,
                };
                if !set_eq(&d, dom)? {
                    return Ok(false);
                }
                for x in fcn_values(v)? {
                    if !rng.contains(x)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            // As TLC's SetOfRcdsValue, SetOfTuplesValue and Seq: a value is taken as a record or a tuple if
            // TLC converts it to one (`as_tuple`; the empty tuple is also the empty record), an untyped model
            // value is in none, and any other value is an error (a difference tests its sides, so these fail
            // where TLC's do).
            SetK::RecSet(names, sets) => {
                let r = match v {
                    Value::Record(r) => r,
                    Value::Tuple(t) if t.is_empty() => return Ok(false),
                    Value::Model(m) => return model_member(*m, self),
                    // TLC fails on anything it cannot convert to a record, a function over Nat or STRING included
                    _ => return eval_err(format!("Attempted to check if non-record\n{}\nis in the set of records:\n{}", fmt(v), fmt_set(self))),
                };
                if r.names.len() != names.len() {
                    return Ok(false);
                }
                for i in 0..names.len() {
                    if r.names[i] != names[i] || !sets[i].contains(&r.vals[i])? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            SetK::Cross(sets) => {
                let t = match as_tuple(v) {
                    Some(t) => t,
                    None => {
                        return match v {
                            Value::Model(m) => model_member(*m, self),
                            // a function whose domain holds only numbers is a function, not a tuple
                            Value::Fcn(f) if f.dom.iter().all(|d| matches!(d, Value::Int(_))) => Ok(false),
                            // TLC fails on any other value, a function over Nat or STRING included
                            _ => eval_err(format!("Attempted to check if non-tuple\n{}\nis in the set of tuples:\n{}", fmt(v), fmt_set(self))),
                        };
                    }
                };
                if t.len() != sets.len() {
                    return Ok(false);
                }
                for i in 0..sets.len() {
                    if !sets[i].contains(&t[i])? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            SetK::Seq(base) => {
                let t = match as_tuple(v) {
                    Some(t) => t,
                    None => {
                        return match v {
                            Value::Model(m) => model_member(*m, self),
                            _ => eval_err(format!("Attempted to check if the value:\n{}\nis an element of {}.", fmt(v), fmt_set(self))),
                        };
                    }
                };
                for x in t.iter() {
                    if !base.contains(x)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            SetK::Inf(kind) => {
                let ok = match (kind, v) {
                    (Inf::Nat, Value::Int(i)) => *i >= 0,
                    (Inf::Int, Value::Int(_)) | (Inf::Real, Value::Int(_)) | (Inf::String, Value::Str(_)) => true,
                    (_, Value::Model(m)) => return model_member(*m, self),
                    _ => return eval_err(format!("Attempted to check if the value:\n{}\nis in {}.", fmt(v), fmt_set(self))),
                };
                Ok(ok)
            }
            SetK::Any => Ok(true),
            SetK::KSubset(k, base) => {
                let s = match v {
                    Value::Set(s) => s,
                    _ => return eval_err(format!("Attempted to check if the non-set value:\n{}\nis in {}", fmt(v), fmt_set(self))),
                };
                if !s.enumerable() {
                    return Ok(false);
                }
                let e = s.elems()?;
                if e.len() as i64 != *k {
                    return Ok(false);
                }
                for x in e {
                    if !base.contains(x)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            // A difference, union, intersection or UNION tests its parts in TLC's order however often its
            // elements were computed (SetDiffValue, SetCupValue, SetCapValue and UnionValue.member), so a type
            // error there is reported whether or not anything enumerated the set, in memory and read back
            // from the queue alike. (An intersection or union with an explicit side was reduced when it was
            // built, as TLC reduces it: `eval::set_cap`, `eval::set_union`.)
            SetK::Diff(a, b) => Ok(a.contains(v)? && !b.contains(v)?),
            SetK::Cup(a, b) => Ok(a.contains(v)? || b.contains(v)?),
            SetK::Cap(a, b) => Ok(a.contains(v)? && b.contains(v)?),
            SetK::Union(ss) => {
                for x in ss {
                    if x.contains(v)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            // a filter answers from its elements once they are known, as TLC's does once converted
            SetK::Filter(f) => match self.cache.get() {
                Some(c) => Ok(bsearch(c, v)?.is_some()),
                None => {
                    let r = f.s.contains(v).and_then(|b| Ok(b && ev().filter_test(f, v)?));
                    f.failed.set(f.failed.get() || r.is_err());
                    r
                }
            },
        }
    }

    /// Normalized (sorted, duplicate-free) elements; fails if the set is not enumerable.
    pub fn elems(&self) -> R<&[Value]> {
        if let SetK::Enum(e) = &self.k {
            return Ok(e);
        }
        if let Some(c) = self.cache.get() {
            return Ok(c);
        }
        let v = self.compute(None)?;
        let _ = self.cache.set(v);
        Ok(self.cache.get().unwrap())
    }

    /// How many elements join the enumerated set TLC 1.7.4 builds when it enumerates this set into one, its
    /// elements then in the cache: TLC builds it a `ValueVec` at a time (`toSetEnum` of a set of tuples,
    /// records or functions, a filter, a lazy union, intersection or difference, or UNION), and
    /// `ValueVec.ensureCapacity` throws "Attempted to construct a set with too many elements (>1000000)." once
    /// the vector is full at `SET_BOUND`, so the element after the `limit`th fails here, having evaluated what
    /// TLC's enumeration evaluates up to it, in its order, and nothing after it. A lazy union counts each side's
    /// elements in turn and UNION each set's (`SetCupValue` and `UnionValue` add every element their enumerator
    /// gives, duplicates too), with what is left of `limit`; one TLC has converted gives its distinct elements
    /// (`converted`).
    fn build_count(&self, limit: usize) -> R<usize> {
        let n = match &self.k {
            SetK::Enum(e) => e.len(),
            // (TLC's enumerator of an interval gives its numbers, with nothing to evaluate)
            SetK::Interval(lo, hi) => usize::try_from((*hi as i128 - *lo as i128 + 1).max(0)).unwrap_or(usize::MAX),
            // (`cupSet.elements()`, `realSet.elements()`: read back from a state with nothing to evaluate, as
            // only sets with no filter in them are written)
            SetK::Cup(..) | SetK::Union(_) if self.converted.get() => self.elems()?.len(),
            SetK::Cup(a, b) => {
                // SetCupValue.Enumerator: the left side's elements, then the right side's
                if !(a.enumerable() && b.enumerable()) {
                    return self.not_enum();
                }
                let na = a.build_count(limit)?;
                let n = na + b.build_count(limit - na)?;
                self.elems()?;
                n
            }
            SetK::Union(ss) => {
                // UnionValue.Enumerator: each set's elements in turn
                if !self.enumerable() {
                    return self.not_enum();
                }
                let mut n = 0;
                for x in ss {
                    n += x.build_count(limit - n)?;
                }
                self.elems()?;
                n
            }
            // (an intersection or difference walking an unconverted union is built again: its cache, from an
            // enumeration, holds each element once, where TLC's enumerator gives a shared one twice, `walked`)
            _ => match self.cache.get() {
                Some(c) if !walks_duplicates(self) => c.len(),
                _ => {
                    let v = self.compute(Some(limit))?;
                    let n = v.len();
                    let _ = self.cache.set(v);
                    n
                }
            },
        };
        if n > limit {
            return too_many();
        }
        Ok(n)
    }

    /// The elements when they are known without computing them (an explicit set, or one enumerated already).
    pub fn known_elems(&self) -> Option<&[Value]> {
        match &self.k {
            SetK::Enum(e) => Some(e),
            _ => self.cache.get().map(|c| &c[..]),
        }
    }

    /// The elements, as TLC's enumerator gives them. With a `limit` (`build_count`), as TLC builds them into an
    /// enumerated set: the element after the `limit`th fails (`too_many`) as soon as it is made, before anything
    /// TLC evaluates after it, and upstream's bound on an enumeration of 50,000,000 elements gives way to TLC's.
    fn compute(&self, limit: Option<usize>) -> R<Vec<Value>> {
        // (`full` before an element is added: TLC's `ValueVec.addElement` throws there)
        let full = |out: &Vec<Value>| if limit == Some(out.len()) { too_many() } else { Ok(()) };
        // (no more room than the elements that can join)
        let room = |total: f64| limit.map_or(total, |l| total.min(l as f64 + 1.0)) as usize;
        match &self.k {
            SetK::Enum(_) => unreachable!(),
            SetK::Interval(lo, hi) => Ok((*lo..=*hi).map(Value::Int).collect()),
            SetK::Subset(base) => {
                // (TLC's SubsetValue.elementsNormalized: the base's count first, then its elements unless it has
                // none, so SUBSET of an empty set of functions builds none of them)
                if tlc_size(base)? == 0 {
                    return Ok(vec![Value::Set(empty_set())]);
                }
                // (`set.toSetEnum()`: the base is built as an enumerated set)
                let b = converted_elems(base)?;
                let n = b.len();
                // (2^n subsets, each made with nothing to evaluate)
                if limit.is_some_and(|l| n >= 63 || 1u64 << n > l as u64) {
                    return too_many();
                }
                if n > 26 {
                    return eval_err(format!("Attempted to enumerate SUBSET of a set with {} elements; this is too large.", n));
                }
                let mut out: Vec<Value> = Vec::with_capacity(1usize << n);
                // by size, then lexicographic: this is the normalized set order
                let mut idx: Vec<usize> = Vec::new();
                fn rec(b: &[Value], n: usize, start: usize, k: usize, idx: &mut Vec<usize>, out: &mut Vec<Value>) {
                    if k == 0 {
                        out.push(SetV::of(idx.iter().map(|&i| b[i].clone()).collect()));
                        return;
                    }
                    let mut i = start;
                    while i + k <= n {
                        idx.push(i);
                        rec(b, n, i + 1, k - 1, idx, out);
                        idx.pop();
                        i += 1;
                    }
                }
                for k in 0..=n {
                    rec(b, n, 0, k, &mut idx, &mut out);
                }
                Ok(out)
            }
            SetK::FcnSet(dom, rng) => {
                // (TLC's SetOfFcnsValue enumerator: the domain first, built as an enumerated set
                // (`domain.toSetEnum()`), then, for each of its elements, the range; on an empty domain the range is
                // only required to be enumerable)
                let d = converted_elems(dom)?;
                if d.is_empty() {
                    range_enumerable(rng)?;
                    return Ok(vec![empty_tuple()]);
                }
                let r = part(rng, limit)?;
                let n = d.len();
                if r.is_empty() {
                    return Ok(vec![]);
                }
                let total = (r.len() as f64).powi(n as i32);
                // (upstream's bound on what is built: TLC iterates such a set without building it)
                if limit.is_none() && total > 5e7 {
                    return eval_err(format!("Attempted to enumerate a set of functions with {} elements; this is too large.", total));
                }
                let mut out = Vec::with_capacity(room(total));
                let mut idx = vec![0usize; n];
                let shape = dom.fcn_shape()?;
                loop {
                    let f = shape.make(idx.iter().map(|&i| r[i].clone()).collect());
                    full(&out)?;
                    out.push(f);
                    let mut k = n as isize - 1;
                    while k >= 0 {
                        idx[k as usize] += 1;
                        if idx[k as usize] == r.len() {
                            idx[k as usize] = 0;
                            k -= 1;
                        } else {
                            break;
                        }
                    }
                    if k < 0 {
                        break;
                    }
                }
                Ok(out) // odometer order over normalized components is already the normalized order
            }
            SetK::RecSet(names, sets) => {
                // (TLC's enumerator of a product takes each factor's first element in turn and stops at one that
                // has none, before it enumerates the rest)
                if !self.has_first()? {
                    return Ok(Vec::new());
                }
                let mut es = Vec::with_capacity(sets.len());
                for s in sets {
                    es.push(part(s, limit)?);
                }
                // (upstream's bound on what is built: TLC iterates such a set without building it)
                let total: f64 = es.iter().map(|e| e.len() as f64).product();
                if limit.is_none() && total > 5e7 {
                    return eval_err(format!("Attempted to enumerate a set of records with {} elements; this is too large.", total));
                }
                let mut out = Vec::with_capacity(room(total));
                if es.iter().any(|e| e.is_empty()) {
                    return Ok(out);
                }
                let n = es.len();
                let mut idx = vec![0usize; n];
                loop {
                    let r = Value::Record(Rc::new(RecordV::new(names.clone(), idx.iter().enumerate().map(|(k, &i)| es[k][i].clone()).collect())));
                    full(&out)?;
                    out.push(r);
                    let mut k = n as isize - 1;
                    while k >= 0 {
                        idx[k as usize] += 1;
                        if idx[k as usize] == es[k as usize].len() {
                            idx[k as usize] = 0;
                            k -= 1;
                        } else {
                            break;
                        }
                    }
                    if k < 0 {
                        break;
                    }
                }
                Ok(out) // odometer order over normalized components is already the normalized order
            }
            SetK::Cross(sets) => {
                // (TLC's enumerator of a product takes each factor's first element in turn and stops at one that
                // has none, before it enumerates the rest)
                if !self.has_first()? {
                    return Ok(Vec::new());
                }
                let mut es = Vec::with_capacity(sets.len());
                for s in sets {
                    es.push(part(s, limit)?);
                }
                // (upstream's bound on what is built: TLC iterates such a set without building it)
                let total: f64 = es.iter().map(|e| e.len() as f64).product();
                if limit.is_none() && total > 5e7 {
                    return eval_err(format!("Attempted to enumerate a Cartesian product with {} elements; this is too large.", total));
                }
                let mut out = Vec::with_capacity(room(total));
                if es.iter().any(|e| e.is_empty()) {
                    return Ok(out);
                }
                let n = es.len();
                let mut idx = vec![0usize; n];
                loop {
                    let t = Value::Tuple(TupleV::rc(idx.iter().enumerate().map(|(k, &i)| es[k][i].clone()).collect()));
                    full(&out)?;
                    out.push(t);
                    let mut k = n as isize - 1;
                    while k >= 0 {
                        idx[k as usize] += 1;
                        if idx[k as usize] == es[k as usize].len() {
                            idx[k as usize] = 0;
                            k -= 1;
                        } else {
                            break;
                        }
                    }
                    if k < 0 {
                        break;
                    }
                }
                Ok(out)
            }
            SetK::Seq(base) => eval_err(format!("Attempted to enumerate the non-enumerable set Seq({}).", fmt_set(base))),
            SetK::Inf(_) => eval_err(format!("Attempted to enumerate the non-enumerable set {}.", fmt_set(self))),
            SetK::KSubset(0, _) => Ok(vec![Value::Set(empty_set())]),
            SetK::Any | SetK::KSubset(..) => eval_err(format!("Attempted to enumerate a non-enumerable set ({}).", fmt_set(self))),
            SetK::Cup(a, b) => {
                if !(a.enumerable() && b.enumerable()) {
                    return self.not_enum();
                }
                let mut out = a.elems()?.to_vec();
                out.extend_from_slice(b.elems()?);
                sort_dedup(out)
            }
            SetK::Cap(a, b) => {
                let (x, y) = if a.enumerable() {
                    (a, b)
                } else if b.enumerable() {
                    (b, a)
                } else {
                    return self.not_enum();
                };
                let mut out = Vec::new();
                for e in walked(x, limit)?.iter() {
                    if y.contains(e)? {
                        full(&out)?;
                        out.push(e.clone());
                    }
                }
                sort_dedup(out)
            }
            SetK::Diff(a, b) => {
                if !a.enumerable() {
                    return self.not_enum();
                }
                let mut out = Vec::new();
                for e in walked(a, limit)?.iter() {
                    if !b.contains(e)? {
                        full(&out)?;
                        out.push(e.clone());
                    }
                }
                sort_dedup(out)
            }
            SetK::Union(ss) => {
                if !self.enumerable() {
                    return self.not_enum();
                }
                let mut out = Vec::new();
                for x in ss {
                    out.extend_from_slice(x.elems()?);
                }
                sort_dedup(out)
            }
            SetK::Filter(f) => {
                if !f.s.enumerable() {
                    return self.not_enum();
                }
                let r = ev().filter_elems(f, limit).and_then(sort_dedup);
                f.failed.set(f.failed.get() || r.is_err());
                r
            }
        }
    }
    /// Whether the set has an element, found as TLC's enumerator finds its first one (`elements().nextElement()`):
    /// what TLC evaluates there is evaluated, in its order. A set whose first element TLC finds otherwise is
    /// enumerated whole, which evaluates all TLC does there and more.
    fn has_first(&self) -> R<bool> {
        if let Some(e) = self.known_elems() {
            return Ok(!e.is_empty());
        }
        match &self.k {
            SetK::Interval(lo, hi) => Ok(lo <= hi),
            // the base's count, then its elements (built as an enumerated set) unless it has none; the first
            // subset is {}
            SetK::Subset(b) => {
                if tlc_size(b)? > 0 {
                    converted_elems(b)?;
                }
                Ok(true)
            }
            SetK::Cross(ss) | SetK::RecSet(_, ss) => {
                for x in ss {
                    if !x.has_first()? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            // the domain's elements (built as an enumerated set), then the range's first element if the domain has
            // one
            SetK::FcnSet(d, r) if converted_elems(d)?.is_empty() => range_enumerable(r).map(|_| true),
            SetK::FcnSet(_, r) => r.has_first(),
            _ => Ok(!self.elems()?.is_empty()),
        }
    }
    fn not_enum<X>(&self) -> R<X> {
        eval_err(format!("Attempted to enumerate a non-enumerable set ({}).", self.desc()))
    }
    fn desc(&self) -> String {
        match &self.k {
            SetK::Cup(a, b) => format!("{} \\cup {}", fmt_set(a), fmt_set(b)),
            SetK::Cap(a, b) => format!("{} \\cap {}", fmt_set(a), fmt_set(b)),
            SetK::Diff(a, b) => format!("{} \\ {}", fmt_set(a), fmt_set(b)),
            SetK::Filter(f) => format!("{{x \\in {} : ...}}", fmt_set(&f.s)),
            SetK::Union(_) => "UNION ...".to_string(),
            _ => fmt_set(self),
        }
    }
}

/// The elements of a factor of a set of tuples or records, or of the range of a set of functions, as `compute`
/// builds the set: with a `limit` (TLC building it into an enumerated set), bounded too. TLC's enumerator walks
/// each factor (`this.enums[i] = ((Enumerable)sets[i]).elements()`) and the range (`((Enumerable)range).elements()`)
/// without building it, giving every element it gives, and every factor has an element by then (`has_first`;
/// a set of functions with an empty domain has returned), so the set holds at least as many elements as any
/// factor, or the range: one past `limit` fails (`build_count`) before it is built whole, as TLC fails
/// building the set. Without a limit (an enumeration, which TLC does without building), as it was.
fn part(s: &SetV, limit: Option<usize>) -> R<&[Value]> {
    if let Some(l) = limit {
        s.build_count(l)?;
    }
    s.elems()
}

/// The elements an intersection or difference walks on its enumerated side (`compute`): building it (a `limit`, TLC's
/// toSetEnum), as that side's enumerator gives them, duplicates too (SetCapValue's and SetDiffValue's enumerators walk
/// `((Enumerable)set1).elements()`, and an unconverted lazy union gives a shared element twice, `enumerated`), so each
/// kept one is added each time, as TLC adds it; enumerating it (no limit), its elements.
fn walks_duplicates(s: &SetV) -> bool {
    let unconverted = |x: &SetV| matches!(x.k, SetK::Cup(..) | SetK::Union(_)) && !x.converted.get();
    match &s.k {
        SetK::Cap(a, b) => unconverted(if a.enumerable() { a } else { b }),
        SetK::Diff(a, _) => unconverted(a),
        _ => false,
    }
}
fn walked(s: &SetV, limit: Option<usize>) -> R<std::borrow::Cow<'_, [Value]>> {
    Ok(match (&s.k, limit) {
        (SetK::Cup(..) | SetK::Union(_), Some(_)) if !s.converted.get() => std::borrow::Cow::Owned(enumerated(s)?),
        _ => std::borrow::Cow::Borrowed(s.elems()?),
    })
}

/// What TLC's enumerator of [D -> R] asks of the range when the domain is empty: no element, only that TLC holds
/// it as an enumerable kind of set (`instanceof Enumerable`), which every kind is but Nat, Int, Real, STRING, Seq
/// and Any. (kSubset is held lazy only where it cannot be enumerated, and refused here.)
fn range_enumerable(r: &SetV) -> R<()> {
    match &r.k {
        SetK::Inf(_) | SetK::Seq(_) | SetK::Any | SetK::KSubset(..) if !r.enumerable() => {
            eval_err(format!("Attempted to enumerate a set of the form [D -> R], but the range R:\n{}\ncannot be enumerated.", fmt_set(r)))
        }
        _ => Ok(()),
    }
}

// ---- kinds, comparison, equality ----
fn kind_name(v: &Value) -> &'static str {
    match v {
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Str(_) => "string",
        Value::Model(_) => "model value",
        Value::Tuple(_) => "tuple",
        Value::Record(_) => "record",
        Value::Fcn(_) => "function",
        Value::Set(_) => "set",
        _ => "operator",
    }
}
#[cold]
fn cmp_fail<X>(a: &Value, b: &Value) -> R<X> {
    eval_err(format!("Attempted to compare the {} {} with the {} {}", kind_name(a), fmt(a), kind_name(b), fmt(b)))
}
#[cold]
fn eq_fail<X>(a: &Value, b: &Value) -> R<X> {
    eval_err(format!("Attempted to check equality of the {} {} with the {} {}", kind_name(a), fmt(a), kind_name(b), fmt(b)))
}


fn model_cmp(m: StrId, o: &Value) -> R<Ordering> {
    if let Value::Model(x) = o {
        if m != *x && any_typed() {
            if let (Some(t1), Some(t2)) = (model_type(m), model_type(*x)) {
                if t1 != t2 {
                    return eval_err(format!("Attempted to compare the differently-typed model values {} and {}", str_of(m), str_of(*x)));
                }
            }
        }
        return Ok(m.0.cmp(&x.0));
    }
    if any_typed() && model_type(m).is_some() {
        return eval_err(format!("Attempted to compare the typed model value {} with the non-model value\n{}", str_of(m), fmt(o)));
    }
    Ok(Ordering::Less) // an untyped model value is smaller than every non-model value
}

/// A model value is in no set but `Any`; TLC fails the check for a typed one (ModelValue.modelValueMember).
fn model_member(m: StrId, s: &SetV) -> R<bool> {
    if model_type(m).is_some() {
        return eval_err(format!("Attempted to check if the typed model value {} is an element of\n{}", str_of(m), fmt_set(s)));
    }
    Ok(false)
}

/// TLC keeps a function over consecutive integers as an interval and fails when it meets a non-integer in the
/// other domain, so an integer beside a non-integer at one position of two domains is an error here too.
fn int_beside_other(x: &Value, y: &Value) -> bool {
    matches!(x, Value::Int(_)) != matches!(y, Value::Int(_))
}

/// TLC's Nat and Int compare with themselves and with each other (Nat first); STRING and Real only with
/// themselves.
fn inf_cmp(i: Inf, j: Inf) -> Option<Ordering> {
    match (i, j) {
        _ if i == j => Some(Ordering::Equal),
        (Inf::Nat, Inf::Int) => Some(Ordering::Less),
        (Inf::Int, Inf::Nat) => Some(Ordering::Greater),
        _ => None,
    }
}

/// Total order used for set normalization. Mirrors TLC's compareTo.
pub fn compare(a: &Value, b: &Value) -> R<Ordering> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Ok(x.cmp(y)),
        (Value::Str(x), Value::Str(y)) => Ok(x.0.cmp(&y.0)),
        (Value::Bool(x), Value::Bool(y)) => Ok(x.cmp(y)),
        (Value::Model(m), _) => model_cmp(*m, b),
        (_, Value::Model(m)) => Ok(model_cmp(*m, a)?.reverse()),
        (Value::Int(_), _) | (Value::Str(_), _) | (Value::Bool(_), _) => cmp_fail(a, b),
        (Value::Set(x), Value::Set(y)) => {
            if let (SetK::Inf(i), SetK::Inf(j)) = (&x.k, &y.k) {
                return inf_cmp(*i, *j).map_or_else(|| cmp_fail(a, b), Ok);
            }
            if matches!(x.k, SetK::Inf(_)) || matches!(y.k, SetK::Inf(_)) {
                let (u, o) = if matches!(x.k, SetK::Inf(_)) { (x, y) } else { (y, x) };
                return eval_err(format!("Attempted to compare overridden value {} with non-overridden value:\n{}", fmt_set(u), fmt_set(o)));
            }
            if Rc::ptr_eq(x, y) && same_answers(x) {
                return Ok(Ordering::Equal);
            }
            // TLC (KSubsetValue.compareTo): k-subsets of the same infinite base are ordered by k
            if let (SetK::KSubset(k1, b1), SetK::KSubset(k2, b2)) = (&x.k, &y.k) {
                if let (SetK::Inf(i), SetK::Inf(j)) = (&b1.k, &b2.k) {
                    if i == j && k1 != k2 {
                        return Ok(k1.cmp(k2));
                    }
                }
            }
            let (x, y) = (converted_elems(x)?, converted_elems(y)?);
            if x.len() != y.len() {
                return Ok(x.len().cmp(&y.len()));
            }
            for i in 0..x.len() {
                let c = compare(&x[i], &y[i])?;
                if c != Ordering::Equal {
                    return Ok(c);
                }
            }
            Ok(Ordering::Equal)
        }
        (Value::Set(_), _) => cmp_fail(a, b),
        (Value::Tuple(x), Value::Tuple(y)) => {
            if Rc::ptr_eq(x, y) {
                return Ok(Ordering::Equal);
            }
            if x.len() != y.len() {
                return Ok(x.len().cmp(&y.len()));
            }
            for i in 0..x.len() {
                let c = match scalar_cmp(&x[i], &y[i]) {
                    Some(c) => c,
                    None => compare(&x[i], &y[i])?,
                };
                if c != Ordering::Equal {
                    return Ok(c);
                }
            }
            Ok(Ordering::Equal)
        }
        (Value::Record(x), Value::Record(y)) => {
            if Rc::ptr_eq(x, y) {
                return Ok(Ordering::Equal);
            }
            let n = x.names.len();
            if n != y.names.len() {
                return Ok(n.cmp(&y.names.len()));
            }
            // field by field, the name and then its value, as TLC does
            let same = Rc::ptr_eq(&x.names, &y.names);
            for i in 0..n {
                if !same && x.names[i] != y.names[i] {
                    return Ok(x.names[i].0.cmp(&y.names[i].0));
                }
                let c = match scalar_cmp(&x.vals[i], &y.vals[i]) {
                    Some(c) => c,
                    None => compare(&x.vals[i], &y.vals[i])?,
                };
                if c != Ordering::Equal {
                    return Ok(c);
                }
            }
            Ok(Ordering::Equal)
        }
        (Value::Tuple(_) | Value::Record(_) | Value::Fcn(_), Value::Tuple(_) | Value::Record(_) | Value::Fcn(_)) => fcn_cmp(a, b),
        _ => cmp_fail(a, b),
    }
}

fn fcn_cmp(a: &Value, b: &Value) -> R<Ordering> {
    let (da, db) = (domain_elems(a)?, domain_elems(b)?);
    // TLC's RecordValue.compareTo takes only a record or the empty function, and which of two values TLC
    // calls it on depends on where they sit in a set, so a record beside any other nonempty function fails
    if !da.is_empty() && !db.is_empty() && matches!(a, Value::Record(_)) != matches!(b, Value::Record(_)) {
        return cmp_fail(a, b);
    }
    if da.len() != db.len() {
        return Ok(da.len().cmp(&db.len()));
    }
    let (va, vb) = (fcn_values(a)?, fcn_values(b)?);
    for i in 0..da.len() {
        if int_beside_other(&da[i], &db[i]) {
            return cmp_fail(a, b);
        }
        let c = compare(&da[i], &db[i])?;
        if c != Ordering::Equal {
            return Ok(c);
        }
        let c = compare(&va[i], &vb[i])?;
        if c != Ordering::Equal {
            return Ok(c);
        }
    }
    Ok(Ordering::Equal)
}

fn model_eq(m: StrId, o: &Value) -> R<bool> {
    if let Value::Model(x) = o {
        if m == *x {
            return Ok(true);
        }
        if let (Some(t1), Some(t2)) = (model_type(m), model_type(*x)) {
            if t1 != t2 {
                return eval_err(format!("Attempted to check equality of the differently-typed model values {} and {}", str_of(m), str_of(*x)));
            }
        }
        return Ok(false);
    }
    if model_type(m).is_some() {
        return eval_err(format!("Attempted to check equality of typed model value {} and non-model value\n{}", str_of(m), fmt(o)));
    }
    Ok(false)
}

pub fn val_eq(a: &Value, b: &Value) -> R<bool> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Ok(x == y),
        (Value::Str(x), Value::Str(y)) => Ok(x == y),
        (Value::Bool(x), Value::Bool(y)) => Ok(x == y),
        (Value::Model(m), _) => model_eq(*m, b),
        (_, Value::Model(m)) => model_eq(*m, a),
        (Value::Int(_) | Value::Str(_) | Value::Bool(_) | Value::Undef, _) => eq_fail(a, b),
        (_, Value::Int(_) | Value::Str(_) | Value::Bool(_) | Value::Undef) => eq_fail(a, b),
        (Value::Set(x), Value::Set(y)) => set_eq(x, y),
        (Value::Set(_), _) => eq_fail(a, b),
        (Value::Tuple(x), Value::Tuple(y)) => {
            if Rc::ptr_eq(x, y) {
                return Ok(true);
            }
            if x.len() != y.len() {
                return Ok(false);
            }
            for i in 0..x.len() {
                if !val_eq(&x[i], &y[i])? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (Value::Record(x), Value::Record(y)) => {
            if Rc::ptr_eq(x, y) {
                return Ok(true);
            }
            let n = x.names.len();
            if n != y.names.len() {
                return Ok(false);
            }
            // field by field, the name and then its value, as TLC does
            let same = Rc::ptr_eq(&x.names, &y.names);
            for i in 0..n {
                if !same && x.names[i] != y.names[i] {
                    return Ok(false);
                }
                if !val_eq(&x.vals[i], &y.vals[i])? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (Value::Fcn(x), Value::Fcn(y)) => {
            if Rc::ptr_eq(x, y) {
                return Ok(true);
            }
            let n = x.dom.len();
            if n != y.dom.len() {
                return Ok(false);
            }
            // point by point, the domain element and then its value, as TLC does
            let same = Rc::ptr_eq(&x.dom, &y.dom);
            for i in 0..n {
                if !same {
                    if int_beside_other(&x.dom[i], &y.dom[i]) {
                        return eq_fail(a, b);
                    }
                    if !val_eq(&x.dom[i], &y.dom[i])? {
                        return Ok(false);
                    }
                }
                if !val_eq(&x.vals[i], &y.vals[i])? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        // Two nonempty functions of different shapes (tuple, record, other function) are unequal, but TLC's
        // RecordValue.equals takes only a record or the empty function, and the others compare the domains
        // point by point when the sizes agree, failing on an integer beside a non-integer.
        (Value::Tuple(_) | Value::Record(_) | Value::Fcn(_), Value::Tuple(_) | Value::Record(_) | Value::Fcn(_)) => {
            let (da, db) = (domain_elems(a)?, domain_elems(b)?);
            if da.is_empty() || db.is_empty() {
                return Ok(da.len() == db.len());
            }
            if matches!(a, Value::Record(_)) {
                return eq_fail(a, b);
            }
            if da.len() != db.len() {
                return Ok(false);
            }
            let (va, vb) = (fcn_values(a)?, fcn_values(b)?);
            for i in 0..da.len() {
                if int_beside_other(&da[i], &db[i]) {
                    return eq_fail(a, b);
                }
                if !val_eq(&da[i], &db[i])? || !val_eq(&va[i], &vb[i])? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (Value::Closure(x), Value::Closure(y)) if Rc::ptr_eq(x, y) => Ok(true),
        (Value::DefRef(x), Value::DefRef(y)) if Rc::ptr_eq(x, y) => Ok(true),
        (Value::LazyFcn(x), Value::LazyFcn(y)) if Rc::ptr_eq(x, y) => Ok(true),
        _ => eq_fail(a, b),
    }
}

/// Whether TLC compares a set with itself without building or enumerating it (an explicit set, an interval, Nat
/// and the like, Seq(S), Any), so that the same value here can answer at once; the other kinds it compares as it
/// compares any two of their kind (`SetOfRcdsValue.equals`, `SetCupValue.compareTo`: `this.convertAndCache()`),
/// with no test of identity, so that `LET S == [a : Nat] IN S = S` fails, as do a union past `SET_BOUND` compared
/// with itself and `{S, S}` of a product past it.
fn same_answers(s: &SetV) -> bool {
    matches!(s.k, SetK::Enum(_) | SetK::Interval(..) | SetK::Inf(_) | SetK::Seq(_) | SetK::Any)
}

pub fn set_eq(a: &Rc<SetV>, b: &Rc<SetV>) -> R<bool> {
    if Rc::ptr_eq(a, b) && same_answers(a) {
        return Ok(true);
    }
    if let (SetK::Interval(l1, h1), SetK::Interval(l2, h2)) = (&a.k, &b.k) {
        let (s1, s2) = ((h1 - l1 + 1).max(0), (h2 - l2 + 1).max(0));
        return Ok(s1 == s2 && (s1 == 0 || l1 == l2));
    }
    // SUBSET A = SUBSET B exactly when A = B: no need to build either (they may be too large to)
    if let (SetK::Subset(x), SetK::Subset(y)) = (&a.k, &b.k) {
        return set_eq(x, y);
    }
    // Two sets of the same kind, as TLC 1.7.4 compares them, building neither:
    //   SetOfTuplesValue.equals: `boolean isEmpty1 = this.isEmpty(); if (isEmpty1) return tvs.isEmpty();
    //     if (tvs.isEmpty()) return isEmpty1; if (this.sets.length != tvs.sets.length) return false;` then
    //     `if (!this.sets[i].equals(tvs.sets[i])) return false;` for each factor in turn;
    //   SetOfRcdsValue.equals: the same, then `if (!this.names[i].equals(rcds.names[i]) ||
    //     !this.values[i].equals(rcds.values[i])) return false;` for each field in turn;
    //   SetOfFcnsValue.equals: `return (this.domain.equals(fcns.domain) && this.range.equals(fcns.range));`,
    //     with no emptiness test, so [{} -> {1}] # [{} -> {2}] in TLC.
    // (`isEmpty` is `elements().nextElement() == null`: each factor's first element in turn, `has_first`.)
    match (&a.k, &b.k) {
        (SetK::Cross(p), SetK::Cross(q)) => {
            if !a.has_first()? {
                return Ok(!b.has_first()?);
            }
            if !b.has_first()? || p.len() != q.len() {
                return Ok(false);
            }
            for (x, y) in p.iter().zip(q.iter()) {
                if !set_eq(x, y)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        (SetK::RecSet(n1, p), SetK::RecSet(n2, q)) => {
            if !a.has_first()? {
                return Ok(!b.has_first()?);
            }
            if !b.has_first()? || n1.len() != n2.len() {
                return Ok(false);
            }
            for i in 0..n1.len() {
                if n1[i] != n2[i] || !set_eq(&p[i], &q[i])? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        (SetK::FcnSet(d1, r1), SetK::FcnSet(d2, r2)) => return Ok(set_eq(d1, d2)? && set_eq(r1, r2)?),
        _ => {}
    }
    let (ea, eb) = (a.enumerable(), b.enumerable());
    if !ea || !eb {
        if let (SetK::Inf(x), SetK::Inf(y)) = (&a.k, &b.k) {
            return match inf_cmp(*x, *y) {
                Some(c) => Ok(c == Ordering::Equal),
                None => eval_err(format!("Attempted to check equality of {} with {}", fmt_set(a), fmt_set(b))),
            };
        }
        // TLC (KSubsetValue.equals): two non-empty k-subset values are equal iff k and the base sets are
        if let (SetK::KSubset(k1, b1), SetK::KSubset(k2, b2)) = (&a.k, &b.k) {
            if *k1 > 0 && *k2 > 0 {
                return Ok(k1 == k2 && set_eq(b1, b2)?);
            }
        }
        if ea != eb {
            // TLC enumerates both sides, so `{1} = Nat` fails
            return eval_err(format!("Attempted to check equality of the finite set {} with the non-enumerable set {}", fmt_set(if ea { a } else { b }), fmt_set(if ea { b } else { a })));
        }
        return eval_err("Attempted to check equality of two non-enumerable sets.".into());
    }
    // otherwise TLC builds the left side (`convertAndCache`), then the right (SetEnumValue.equals:
    // `((Value)obj).toSetEnum()`)
    let (x, y) = (converted_elems(a)?, converted_elems(b)?);
    if x.len() != y.len() {
        return Ok(false);
    }
    for i in 0..x.len() {
        if !val_eq(&x[i], &y[i])? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `compare` for two scalars of the same kind, without a call; None for everything else.
#[inline(always)]
pub fn scalar_cmp(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        (Value::Str(x), Value::Str(y)) => Some(x.0.cmp(&y.0)),
        (Value::Bool(x), Value::Bool(y)) => Some(x.cmp(y)),
        (Value::Model(x), Value::Model(y)) if !any_typed() => Some(x.0.cmp(&y.0)),
        _ => None,
    }
}

pub fn bsearch(arr: &[Value], v: &Value) -> R<Option<usize>> {
    let (mut lo, mut hi) = (0isize, arr.len() as isize - 1);
    while lo <= hi {
        let mid = (lo + hi) >> 1;
        let c = match scalar_cmp(&arr[mid as usize], v) {
            Some(c) => c,
            None => compare(&arr[mid as usize], v)?,
        };
        match c {
            Ordering::Equal => return Ok(Some(mid as usize)),
            Ordering::Less => lo = mid + 1,
            Ordering::Greater => hi = mid - 1,
        }
    }
    Ok(None)
}

/// Stable sort with a fallible comparator: the first comparison error is reported.
pub fn try_sort_by<T>(a: &mut [T], mut f: impl FnMut(&T, &T) -> R<Ordering>) -> R<()> {
    let mut error: Option<Box<Fail>> = None;
    a.sort_by(|x, y| {
        if error.is_some() {
            return Ordering::Equal;
        }
        match f(x, y) {
            Ok(o) => o,
            Err(e) => {
                error = Some(e);
                Ordering::Equal
            }
        }
    });
    match error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

pub fn sort_dedup(mut a: Vec<Value>) -> R<Vec<Value>> {
    if a.len() < 2 {
        return Ok(a);
    }
    let mut sorted = true;
    for i in 1..a.len() {
        if compare(&a[i - 1], &a[i])? != Ordering::Less {
            sorted = false;
            break;
        }
    }
    if sorted {
        return Ok(a);
    }
    try_sort_by(&mut a, compare)?;
    let mut out: Vec<Value> = Vec::with_capacity(a.len());
    for v in a {
        if let Some(last) = out.last() {
            if compare(last, &v)? == Ordering::Equal {
                continue;
            }
        }
        out.push(v);
    }
    Ok(out)
}
/// The set of `elems` (whoever builds them bounds them as TLC does: see `SET_BOUND`).
pub fn mk_set(elems: Vec<Value>) -> R<Value> {
    Ok(SetV::of(sort_dedup(elems)?))
}

/// TLC's bound on a set it builds (TLCGlobals.setBound). TLC 1.7.4 builds an enumerated set a `ValueVec` at a
/// time, and `ValueVec.addElement` grows it through `ensureCapacity`, which throws once the vector is full at the
/// bound: `if (elementData.length >= TLCGlobals.setBound) throw new WrongInvocationException("Attempted to
/// construct a set with too many elements (>" + TLCGlobals.setBound + ").")`. So building a set fails at the
/// element after the 1,000,000th that joins it, wherever TLC builds one that way, and nowhere else: a set
/// comprehension (`{e : x \in S}` adds every value, duplicates too), a filter of an explicit set, `\cup`, `\cap`
/// and `\` of an explicit set, UNION of explicit sets (each element once), and `toSetEnum` of a set of tuples,
/// records or functions, a filter, a lazy union (each side's elements, duplicates too), intersection or
/// difference, or UNION (every element of every set), which TLC calls to fingerprint, compare (`equals`,
/// `compareTo`) or count (`size`) such a set, and on the domain of a set of functions and the base of SUBSET it
/// enumerates (`converted_elems`). An interval and SUBSET S are built into an array of their size (`new
/// Value[size()]`, `new ValueVec(this.size())`), which never grows, and an enumeration (`\E`, CHOOSE, a
/// comprehension's domain) builds nothing.
pub const SET_BOUND: usize = 1_000_000;
const TOO_MANY: &str = "Attempted to construct a set with too many elements (>1000000).";
/// TLC's error past `SET_BOUND`.
#[cold]
pub fn too_many<T>() -> R<T> {
    eval_err(TOO_MANY.into())
}
/// Whether an error's message is that one.
pub fn is_too_many(msg: &str) -> bool {
    msg.contains(TOO_MANY)
}
/// The elements of `s` where TLC turns it into an enumerated set (`toSetEnum`) to fingerprint, compare or count
/// it: a set of tuples, records or functions, a filter, or a lazy union, intersection, difference or UNION is
/// built as TLC builds it, failing at the element after `SET_BOUND` (`SetV::build_count`). Any other set is taken
/// as it is (an explicit set is built already; TLC builds an interval or SUBSET S into an array of its size).
pub fn converted_elems(s: &SetV) -> R<&[Value]> {
    if bounded(s) {
        s.build_count(SET_BOUND)?;
    }
    s.elems()
}
/// Whether TLC builds the set a `ValueVec` at a time to convert it, so that `SET_BOUND` applies.
fn bounded(s: &SetV) -> bool {
    matches!(s.k, SetK::FcnSet(..) | SetK::RecSet(..) | SetK::Cross(_) | SetK::Filter(_) | SetK::Cup(..) | SetK::Cap(..) | SetK::Diff(..) | SetK::Union(_))
}

thread_local! {
    /// Set while values are hashed where TLC does not fingerprint them (`unconverted`).
    static UNCONVERTED: Cell<bool> = const { Cell::new(false) };
}
/// `converted_elems` where TLC converts the set and keeps what it built (`convertAndCache`): to fingerprint it
/// (`value_word`) or count it (`tlc_size`). A lazy union or UNION is then converted (`SetV::converted`).
/// TLC's other conversions keep nothing (`toSetEnum()`: the domain of a set of functions, the base of SUBSET,
/// a print), and neither do its comparisons here, where only the left side is kept (SetCupValue.equals:
/// `this.convertAndCache(); return this.cupSet.equals(obj);`, which converts `obj` with `toSetEnum()`): a set
/// taken as unconverted is counted with its duplicates, which fails where TLC may not, never the other way.
fn convert_and_cache(s: &SetV) -> R<&[Value]> {
    let e = converted_elems(s)?;
    if matches!(s.k, SetK::Cup(..) | SetK::Union(_)) && !UNCONVERTED.with(|c| c.get()) {
        s.converted.set(true);
    }
    Ok(e)
}
/// `f`, hashing values where TLC does not fingerprint them (a recursive function's memo, the index a simulation
/// keeps of its states): a lazy union or UNION it hashes is not taken as converted.
pub fn unconverted<T>(f: impl FnOnce() -> T) -> T {
    let was = UNCONVERTED.with(|c| c.replace(true));
    let r = f();
    UNCONVERTED.with(|c| c.set(was));
    r
}
/// The elements TLC's enumerator of `s` gives (`elements()`), duplicates too: a lazy union or UNION TLC has not
/// converted gives each side's or set's elements in turn (SetCupValue.Enumerator, UnionValue.Enumerator: `this.enum1`
/// then `this.enum2`, each set's `elements()` in turn), so a set two sides share comes twice; any other set its
/// elements. UNION of such a set enumerates it so (UnionValue.Enumerator: `this.Enum = ((Enumerable)set).elements()`),
/// and adds every element of each set it meets, again for a set it meets again.
pub fn enumerated(s: &SetV) -> R<Vec<Value>> {
    match &s.k {
        SetK::Cup(a, b) if !s.converted.get() => {
            if !(a.enumerable() && b.enumerable()) {
                return s.not_enum();
            }
            let mut v = enumerated(a)?;
            v.extend(enumerated(b)?);
            Ok(v)
        }
        SetK::Union(ss) if !s.converted.get() => {
            if !s.enumerable() {
                return s.not_enum();
            }
            let mut v = Vec::new();
            for x in ss {
                v.extend(enumerated(x)?);
            }
            Ok(v)
        }
        _ => Ok(s.elems()?.to_vec()),
    }
}

// ---- functions ----
/// The canonical shape of a function with a given (sorted, duplicate-free) domain.
pub enum FcnShape {
    Empty,
    Tuple,
    Record(Rc<Vec<StrId>>),
    Fcn(Rc<Vec<Value>>),
}
impl FcnShape {
    pub fn of(dom: &[Value]) -> FcnShape {
        let n = dom.len();
        if n == 0 {
            return FcnShape::Empty;
        }
        match &dom[0] {
            Value::Int(1) => {
                if dom.iter().enumerate().all(|(i, d)| matches!(d, Value::Int(x) if *x == i as i64 + 1)) {
                    return FcnShape::Tuple;
                }
            }
            Value::Str(_) => {
                if dom.iter().all(|d| matches!(d, Value::Str(_))) {
                    return FcnShape::Record(Rc::new(dom.iter().map(|d| if let Value::Str(s) = d { *s } else { unreachable!() }).collect()));
                }
            }
            _ => {}
        }
        FcnShape::Fcn(Rc::new(dom.to_vec()))
    }
    /// As `of`, taking the domain: a function that is neither a tuple nor a record keeps the vector.
    pub fn of_owned(dom: Vec<Value>) -> FcnShape {
        match dom.first() {
            None => FcnShape::Empty,
            Some(Value::Int(1)) | Some(Value::Str(_)) => match FcnShape::of(&dom) {
                FcnShape::Fcn(_) => FcnShape::Fcn(Rc::new(dom)),
                sh => sh,
            },
            _ => FcnShape::Fcn(Rc::new(dom)),
        }
    }
    pub fn make(&self, vals: Vec<Value>) -> Value {
        match self {
            FcnShape::Empty => empty_tuple(),
            FcnShape::Tuple => Value::Tuple(TupleV::rc(vals)),
            FcnShape::Record(names) => Value::Record(Rc::new(RecordV::new(names.clone(), vals))),
            FcnShape::Fcn(dom) => Value::Fcn(Rc::new(FcnV::new(dom.clone(), vals))),
        }
    }
}
/// Build a function from a sorted, deduplicated domain and parallel values, in canonical form.
pub fn make_fcn(dom: &[Value], vals: Vec<Value>) -> Value {
    FcnShape::of(dom).make(vals)
}
/// As `make_fcn`, for a domain the caller no longer needs.
pub fn make_fcn_owned(dom: Vec<Value>, vals: Vec<Value>) -> Value {
    FcnShape::of_owned(dom).make(vals)
}
/// Build from unsorted pairs (the first of equal keys wins).
pub fn make_fcn_from_pairs(mut pairs: Vec<(Value, Value)>) -> R<Value> {
    // already strictly increasing (the usual case: pairs derived from a sorted domain): nothing to sort
    let mut sorted = true;
    for i in 1..pairs.len() {
        let c = match scalar_cmp(&pairs[i - 1].0, &pairs[i].0) {
            Some(c) => c,
            None => compare(&pairs[i - 1].0, &pairs[i].0).unwrap_or(Ordering::Equal), // a failure is reported by the sort
        };
        if c != Ordering::Less {
            sorted = false;
            break;
        }
    }
    if sorted {
        let (dom, vals): (Vec<Value>, Vec<Value>) = pairs.into_iter().unzip();
        return Ok(make_fcn_owned(dom, vals));
    }
    try_sort_by(&mut pairs, |x, y| compare(&x.0, &y.0))?;
    let mut dom: Vec<Value> = Vec::with_capacity(pairs.len());
    let mut vals: Vec<Value> = Vec::with_capacity(pairs.len());
    for (d, v) in pairs {
        if let Some(last) = dom.last() {
            if compare(last, &d)? == Ordering::Equal {
                continue;
            }
        }
        dom.push(d);
        vals.push(v);
    }
    Ok(make_fcn(&dom, vals))
}
pub fn make_record(names: &[StrId], vals: Vec<Value>) -> Value {
    let mut idx: Vec<usize> = (0..names.len()).collect();
    idx.sort_by_key(|&i| names[i].0);
    let mut slots: Vec<Option<Value>> = vals.into_iter().map(Some).collect();
    Value::Record(Rc::new(RecordV::new(Rc::new(idx.iter().map(|&i| names[i]).collect()), idx.iter().map(|&i| slots[i].take().unwrap()).collect())))
}
pub fn is_fcn(v: &Value) -> bool {
    matches!(v, Value::Tuple(_) | Value::Record(_) | Value::Fcn(_))
}
pub fn domain_elems(f: &Value) -> R<std::borrow::Cow<'_, [Value]>> {
    use std::borrow::Cow;
    match f {
        Value::Tuple(t) => Ok(Cow::Owned((1..=t.len() as i64).map(Value::Int).collect())),
        Value::Record(r) => Ok(Cow::Owned(r.names.iter().map(|n| Value::Str(*n)).collect())),
        Value::Fcn(f) => Ok(Cow::Borrowed(&f.dom[..])),
        _ => eval_err(format!("Attempted to compute the domain of the non-function value:\n{}", fmt(f))),
    }
}
/// The value as a tuple, where TLC converts it to one for a membership test (`toTuple`): a tuple, or a
/// string as the tuple of its characters. (A function whose domain is 1..n is a tuple already, and the
/// empty record the empty tuple.)
fn as_tuple(v: &Value) -> Option<std::borrow::Cow<'_, [Value]>> {
    match v {
        Value::Tuple(t) => Some(std::borrow::Cow::Borrowed(&t.e[..])),
        Value::Str(s) => Some(std::borrow::Cow::Owned(str_of(*s).chars().map(|c| Value::Str(str_id(&c.to_string()))).collect())),
        _ => None,
    }
}

pub fn domain_of(f: &Value) -> Option<Rc<SetV>> {
    match f {
        Value::Tuple(t) => Some(Rc::new(SetV::new(SetK::Interval(1, t.len() as i64)))),
        Value::Record(r) => Some(Rc::new(SetV::new(SetK::Enum(r.names.iter().map(|n| Value::Str(*n)).collect())))),
        Value::Fcn(f) => Some(Rc::new(SetV::new(SetK::Enum(f.dom.to_vec())))),
        _ => None,
    }
}
pub fn fcn_values(f: &Value) -> R<&[Value]> {
    match f {
        Value::Tuple(t) => Ok(t),
        Value::Record(r) => Ok(&r.vals),
        Value::Fcn(f) => Ok(&f.vals),
        _ => eval_err(format!("Attempted to apply a function operation to the non-function value:\n{}", fmt(f))),
    }
}

// ---- hashing ----
/// 64-bit fingerprint hasher (folded-multiply mixing). Equal values (as decided by `val_eq`) hash equally
/// because every value is hashed in its canonical form.
pub struct Hasher {
    h: u64,
}
const K1: u64 = 0x9E37_79B9_7F4A_7C15;
const K2: u64 = 0xD6E8_FEB8_6659_FD93;
impl Hasher {
    pub fn new() -> Hasher {
        Hasher { h: 0x243F_6A88_85A3_08D3 }
    }
    #[inline]
    pub fn add(&mut self, x: u64) {
        let m = ((self.h ^ x) as u128).wrapping_mul(K2 as u128);
        self.h = ((m as u64) ^ ((m >> 64) as u64)).wrapping_add(K1);
    }
    /// Composite values are hashed once: the result is cached in the value and mixed into the enclosing
    /// hash as a single word (unchanged parts of a state are shared between states, so most of a state is
    /// never re-hashed).
    #[inline]
    pub fn value(&mut self, v: &Value) -> R<()> {
        let w = value_word(v)?;
        self.add(w);
        Ok(())
    }
    #[inline]
    pub fn finish(&self) -> u64 {
        let mut h = self.h;
        h ^= h >> 32;
        h = h.wrapping_mul(0xD6E8_FEB8_6659_FD93);
        h ^= h >> 32;
        h = h.wrapping_mul(0xD6E8_FEB8_6659_FD93);
        h ^= h >> 32;
        h
    }
}
// The words of composite values are sums (mod 2^64) of one term per element, so that the word of a
// value changed in a few places is the old word with those terms replaced (`stepcache::delta_word`):
// - a function (tuple, record or function, whichever its domain makes it: the word does not depend on
//   which) is `fn_tag(n)` plus `entry_term(word of k, word of f[k])` for each k in its domain;
// - a set is `set_tag(n)` plus `elem_term(word of e)` for each element e.
#[inline]
fn mix_word(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
#[inline]
pub fn fn_tag(n: usize) -> u64 {
    mix_word(0x0F17_C710_0000_0008 ^ ((n as u64) << 8))
}
#[inline]
pub fn set_tag(n: usize) -> u64 {
    mix_word(0x05E7_5E75_0000_0007 ^ ((n as u64) << 8))
}
/// The folded 128-bit product of `a` and `b` (as wyhash mixes two words): one multiplication.
#[inline]
fn mum(a: u64, b: u64) -> u64 {
    let m = (a as u128).wrapping_mul(b as u128);
    (m as u64) ^ ((m >> 64) as u64)
}
#[inline]
pub fn entry_term(wk: u64, wv: u64) -> u64 {
    mum(wk ^ 0xA076_1D64_78BD_642F, wv ^ 0xE703_7ED1_A0B4_28DB)
}
#[inline]
pub fn elem_term(we: u64) -> u64 {
    mum(we ^ 0x8EBC_6AF0_9C88_C6E3, 0x5899_65CC_7537_4CC3)
}
/// The words of an integer and a string (as `value_word` has them).
#[inline]
pub fn int_word(i: i64) -> u64 {
    1 ^ ((i as u64) << 4)
}
#[inline]
pub fn str_word(s: StrId) -> u64 {
    str_hash(s).rotate_left(5) ^ 4
}
/// The 64-bit word that stands for a value in a hash: a tagged scalar, or the (cached) word of a
/// composite (see `fn_tag`). It depends only on the content of the value.
#[inline]
pub fn value_word(v: &Value) -> R<u64> {
    Ok(match v {
        Value::Int(i) => int_word(*i),
        Value::Bool(b) => {
            if *b {
                3
            } else {
                2
            }
        }
        Value::Str(s) => str_word(*s),
        Value::Model(m) => str_hash(*m).rotate_left(11) ^ 9,
        Value::Tuple(t) => {
            let c = t.h.get();
            if c != 0 {
                c
            } else {
                composite_word(v)?
            }
        }
        Value::Record(r) => {
            let c = r.h.get();
            if c != 0 {
                c
            } else {
                composite_word(v)?
            }
        }
        Value::Fcn(f) => {
            let c = f.h.get();
            if c != 0 {
                c
            } else {
                composite_word(v)?
            }
        }
        _ => composite_word(v)?,
    })
}
/// The longest interval whose word `word_ahead` computes: an interval's word streams its elements, so a
/// longer one is hashed only in its turn, as 0.4.1 hashes it.
const AHEAD_INTERVAL: i64 = 1 << 16;
/// `value_word(v)` where computing it evaluates nothing, so that it can be computed ahead of its turn (a
/// successor fingerprinted before the successors ahead of it are checked); None where it would enumerate
/// a lazy set whose elements are not computed yet (which can run a filter's predicate, a TLCGet, a TLCSet
/// or a command, fail, or take long), stream an interval of more than `AHEAD_INTERVAL` numbers, or meet an
/// operator or a lazy function (an error `value_word` reports in its turn). The words it computes are
/// `value_word`'s, cached as `value_word` caches them; a value it gives up on keeps no word.
pub fn word_ahead(v: &Value) -> Option<u64> {
    match v {
        Value::Int(_) | Value::Bool(_) | Value::Str(_) | Value::Model(_) => value_word(v).ok(),
        Value::Tuple(t) => cached_or(&t.h, || {
            let mut w = fn_tag(t.len());
            for (i, x) in t.iter().enumerate() {
                w = w.wrapping_add(entry_term(int_word(i as i64 + 1), word_ahead(x)?));
            }
            Some(w)
        }),
        Value::Record(r) => cached_or(&r.h, || {
            let mut w = fn_tag(r.names.len());
            for i in 0..r.names.len() {
                w = w.wrapping_add(entry_term(str_word(r.names[i]), word_ahead(&r.vals[i])?));
            }
            Some(w)
        }),
        Value::Fcn(f) => cached_or(&f.h, || {
            let mut w = fn_tag(f.dom.len());
            for i in 0..f.dom.len() {
                w = w.wrapping_add(entry_term(word_ahead(&f.dom[i])?, word_ahead(&f.vals[i])?));
            }
            Some(w)
        }),
        Value::Set(s) => cached_or(&s.h, || match &s.k {
            SetK::Interval(lo, hi) if hi.saturating_sub(*lo) >= AHEAD_INTERVAL => None,
            SetK::Interval(..) => value_word(v).ok(),
            _ => {
                let e = s.known_elems()?;
                // (a lazy set's elements cached by an enumeration are not what TLC builds to fingerprint it:
                // a union or UNION it has not converted is built with its duplicates, and any of these past
                // `SET_BOUND` fails, which `value_word` reports in its turn)
                if !matches!(s.k, SetK::Enum(_)) && (bounded(s) && e.len() > SET_BOUND || matches!(s.k, SetK::Cup(..) | SetK::Union(_)) && !s.converted.get() || walks_duplicates(s)) {
                    return None;
                }
                let mut w = set_tag(e.len());
                for x in e {
                    w = w.wrapping_add(elem_term(word_ahead(x)?));
                }
                Some(w)
            }
        }),
        Value::Undef | Value::Closure(_) | Value::DefRef(_) | Value::LazyFcn(_) | Value::Thunk(_) => None,
    }
}
/// A composite's cached word, or the one `f` computes, then cached.
#[inline]
fn cached_or(h: &Cell<u64>, f: impl FnOnce() -> Option<u64>) -> Option<u64> {
    match h.get() {
        0 => {
            let w = f()?;
            h.set(w);
            Some(w)
        }
        c => Some(c),
    }
}
#[inline(never)]
fn composite_word(v: &Value) -> R<u64> {
    let mut hh = Hasher::new();
    hh.composite(v)?;
    Ok(hh.h)
}
impl Hasher {
    /// Hashes a composite value once (the result is cached in the value) and leaves its word in `self.h`.
    fn composite(&mut self, v: &Value) -> R<()> {
        self.h = 0;
        match v {
            Value::Tuple(t) => {
                let mut c = t.h.get();
                if c == 0 {
                    let mut w = fn_tag(t.len());
                    for (i, x) in t.iter().enumerate() {
                        w = w.wrapping_add(entry_term(int_word(i as i64 + 1), value_word(x)?));
                    }
                    c = w;
                    t.h.set(c);
                }
                self.h = c;
            }
            Value::Record(r) => {
                let mut c = r.h.get();
                if c == 0 {
                    let mut w = fn_tag(r.names.len());
                    for i in 0..r.names.len() {
                        w = w.wrapping_add(entry_term(str_word(r.names[i]), value_word(&r.vals[i])?));
                    }
                    c = w;
                    r.h.set(c);
                }
                self.h = c;
            }
            Value::Set(s) => {
                let mut c = s.h.get();
                if c == 0 {
                    let mut w;
                    if let SetK::Interval(lo, hi) = &s.k {
                        // the same as the enumerated set, without materializing it
                        let n = (hi - lo + 1).max(0);
                        w = set_tag(n as usize);
                        for i in *lo..=*hi {
                            w = w.wrapping_add(elem_term(int_word(i)));
                        }
                    } else {
                        // (SetCupValue.fingerPrint and the like: `this.convertAndCache(); return
                        // this.cupSet.fingerPrint(fp);`)
                        let e = convert_and_cache(s)?;
                        w = set_tag(e.len());
                        for x in e {
                            w = w.wrapping_add(elem_term(value_word(x)?));
                        }
                    }
                    c = w;
                    s.h.set(c);
                }
                self.h = c;
            }
            Value::Fcn(f) => {
                let mut c = f.h.get();
                if c == 0 {
                    let mut w = fn_tag(f.dom.len());
                    for i in 0..f.dom.len() {
                        w = w.wrapping_add(entry_term(value_word(&f.dom[i])?, value_word(&f.vals[i])?));
                    }
                    c = w;
                    f.h.set(c);
                }
                self.h = c;
            }
            _ => return eval_err("Attempted to fingerprint a non-value (operator or lazy function).".into()),
        }
        Ok(())
    }
}

// ---- printing (TLC format) ----
fn fmt_str(s: &str, o: &mut String) {
    o.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            '\x0c' => o.push_str("\\f"),
            c => o.push(c),
        }
    }
    o.push('"');
}
/// TLC's test for a field name (FcnRcdValue.isName): letters, digits and `_` with at least one letter, and
/// not the start of a fairness operator. A function whose keys are all such strings prints as a record.
fn is_ident(s: &str) -> bool {
    s.chars().all(|c| c.is_alphanumeric() || c == '_')
        && s.chars().any(|c| c.is_alphabetic())
        && !(s.chars().count() > 3 && (s.starts_with("WF_") || s.starts_with("SF_")))
}

/// What a print does where TLC's print fails (TLC's `swallow`): a set it cannot count or enumerate, or an error
/// in evaluating a part of one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pr {
    /// ToString, Print and PrintT: the print fails with the first error and evaluates nothing after it.
    Strict,
    /// A behaviour, -json, an ALIAS, a dot graph or a message: the set prints as it is written, as TLC swallows
    /// the error there, and a set filter that failed is not evaluated again.
    Shown,
}
/// The value as ToString, Print and PrintT print it, or the first error where TLC's print fails there.
pub fn fmt_checked(v: &Value) -> R<String> {
    let mut o = String::new();
    w_value(v, &mut o, Pr::Strict)?;
    Ok(o)
}
/// The value as a behaviour or a message prints it.
pub fn fmt(v: &Value) -> String {
    let mut o = String::new();
    fmt_into(v, &mut o);
    o
}
pub fn fmt_set(s: &SetV) -> String {
    let mut o = String::new();
    let _ = w_set(s, &mut o, Pr::Shown); // (a print that is shown fails nowhere)
    o
}
pub fn fmt_into(v: &Value, o: &mut String) {
    let _ = w_value(v, o, Pr::Shown); // (a print that is shown fails nowhere)
}
fn w_join(items: &[Value], sep: &str, o: &mut String, p: Pr) -> R<()> {
    for (i, x) in items.iter().enumerate() {
        if i > 0 {
            o.push_str(sep);
        }
        w_value(x, o, p)?;
    }
    Ok(())
}
fn w_elems(e: &[Value], o: &mut String, p: Pr) -> R<()> {
    o.push('{');
    w_join(e, ", ", o, p)?;
    o.push('}');
    Ok(())
}
/// What a print does with an error: a strict one fails with it, a shown one goes on (with the set as written).
fn met(e: Box<Fail>, p: Pr) -> R<()> {
    match p {
        Pr::Strict => Err(e),
        Pr::Shown => Ok(()),
    }
}
/// TLC prints SUBSET S as its elements when S has fewer than 7, and a set of functions, records or tuples of
/// fewer than 2000 elements as its elements (SubsetValue, SetOfFcnsValue, SetOfRcdsValue and
/// SetOfTuplesValue.toString); a larger one as it is written.
const PRINT_SUBSET_BASE: i64 = 7;
const PRINT_ENUM_BOUND: i64 = 2000;
/// TLC counts in an int.
const TLC_INT_MAX: i64 = i32::MAX as i64;
/// The largest domain of the functions a print writes out. TLC builds the domain to print a set of functions
/// as its elements, and runs out of memory there on SUBSET (1..25) (33,554,432 sets) with 2 GB; past this
/// bound the set prints as written, and ToString, Print and PrintT fail.
const PRINT_DOMAIN_BOUND: i64 = 1_000_000;
/// How many elements TLC counts in `s` (its Value.size(), which a print, Cardinality and SUBSET's enumerator
/// ask): from its parts' counts, in the order they are written, never by enumerating SUBSET, a product or a set
/// of functions (a union, intersection, difference, UNION or filter is enumerated, as TLC's is, so a filter
/// among the parts is evaluated where TLC evaluates it). An error where TLC's fails: a part it cannot count,
/// worded as TLC's, or a count past an int (TLC's overflow).
pub fn tlc_size(s: &SetV) -> R<i64> {
    match &s.k {
        SetK::Enum(e) => Ok(e.len() as i64),
        // TLC's IntervalValue.size(): an interval whose count is past an int fails, whatever asks.
        SetK::Interval(lo, hi) if hi < lo => Ok(0),
        SetK::Interval(lo, hi) => match (*hi as i128) - (*lo as i128) + 1 {
            n if n > TLC_INT_MAX as i128 => Err(eval_fail(format!(
                "Size of interval value exceeds the maximum representable size (32bits): {lo}..{hi}."
            ))),
            n => Ok(n as i64),
        },
        SetK::Subset(b) => match tlc_size(b)? {
            n if n >= 31 => Err(overflow(s)),
            n => Ok(1 << n),
        },
        SetK::RecSet(_, ss) | SetK::Cross(ss) => {
            let mut n: i64 = 1;
            for x in ss {
                n *= tlc_size(x)?;
                if n > TLC_INT_MAX {
                    return Err(overflow(s));
                }
            }
            Ok(n)
        }
        SetK::FcnSet(d, r) => {
            let (d, r) = (tlc_size(d)?, tlc_size(r)?);
            fcn_count(d, r).ok_or_else(|| overflow(s))
        }
        // (the size() of SetPredValue, SetCupValue, SetCapValue, SetDiffValue and UnionValue builds the set:
        // `this.convertAndCache(); return this.cupSet.size();`)
        SetK::Filter(_) | SetK::Cup(..) | SetK::Cap(..) | SetK::Diff(..) | SetK::Union(_) if s.enumerable() => Ok(convert_and_cache(s)?.len() as i64),
        _ if s.enumerable() => s.size(),
        _ => Err(not_enumerable(s)),
    }
}
/// The number of functions from a domain of `d` elements into a range of `r`, if TLC can count it in an int.
fn fcn_count(d: i64, r: i64) -> Option<i64> {
    match (d, r) {
        (0, _) => Some(1),
        (_, 0) | (_, 1) => Some(r),
        _ => r.checked_pow(u32::try_from(d).ok()?).filter(|n| *n <= TLC_INT_MAX),
    }
}
/// What TLC compares with its bound before printing `s` as its elements (for SUBSET S, the count of S): None
/// where the count of a product or a set of functions passes an int, which TLC prints as written (its toString
/// stops multiplying there, so the factors after it are not counted).
fn print_count(s: &SetV) -> R<Option<i64>> {
    match &s.k {
        SetK::Subset(b) => tlc_size(b).map(Some),
        SetK::RecSet(_, ss) | SetK::Cross(ss) => {
            let mut n: i64 = 1;
            for x in ss {
                n *= tlc_size(x)?;
                if n > TLC_INT_MAX {
                    return Ok(None);
                }
            }
            Ok(Some(n))
        }
        SetK::FcnSet(d, r) => {
            let (d, r) = (tlc_size(d)?, tlc_size(r)?);
            Ok(fcn_count(d, r))
        }
        _ => tlc_size(s).map(Some),
    }
}
/// The count of the first domain past PRINT_DOMAIN_BOUND among the sets of functions that printing `s` as its
/// elements builds, in the order its enumeration builds them (TLC's, `SetV::compute`): SUBSET of an empty set
/// builds nothing of it, a product stops at its first empty factor, and a set of functions builds its domain,
/// then its range only if the domain has an element.
fn wide_domain(s: &SetV) -> R<Option<i64>> {
    match &s.k {
        SetK::Subset(b) if tlc_size(b)? == 0 => Ok(None),
        SetK::Subset(b) => wide_domain(b),
        SetK::RecSet(_, ss) | SetK::Cross(ss) => {
            for x in ss {
                if let Some(n) = wide_domain(x)? {
                    return Ok(Some(n));
                }
                if tlc_size(x)? == 0 {
                    return Ok(None);
                }
            }
            Ok(None)
        }
        SetK::FcnSet(d, r) => {
            let n = tlc_size(d)?;
            if n > PRINT_DOMAIN_BOUND {
                return Ok(Some(n));
            }
            if let Some(w) = wide_domain(d)? {
                return Ok(Some(w));
            }
            match n {
                0 => Ok(None),
                _ => wide_domain(r),
            }
        }
        _ => Ok(None),
    }
}
/// The set as it is written, for a message about it.
fn written(s: &SetV) -> String {
    let mut o = String::new();
    let _ = w_written(s, &mut o, Pr::Shown); // (a print that is shown fails nowhere)
    o
}
fn eval_fail(msg: String) -> Box<Fail> {
    Box::new(Fail::Tla(TlaError { msg, loc: None, module: None, kind: "eval" }))
}
/// TLC's error where it counts a set past an int.
fn overflow(s: &SetV) -> Box<Fail> {
    eval_fail(format!("Overflow when computing the number of elements in:\n{}", written(s)))
}
/// TLC's error where printing a set has to enumerate a part it cannot.
fn not_enumerable(s: &SetV) -> Box<Fail> {
    let msg = match &s.k {
        SetK::Filter(f) => format!("Attempted to enumerate {{ x \\in S : p(x) }} when S:\n{}\nis not enumerable", fmt_set(&f.s)),
        SetK::Cup(a, b) => format!("Attempted to enumerate S \\cup T when S:\n{}\nand T:\n{}\nare not both enumerable", fmt_set(a), fmt_set(b)),
        SetK::Cap(a, b) => format!("Attempted to enumerate S \\cap T when neither S:\n{}\nnor T:\n{}", fmt_set(a), fmt_set(b)),
        SetK::Diff(a, _) => format!("Attempted to enumerate S \\ T when S:\n{}\nis not enumerable.", fmt_set(a)),
        SetK::Union(ss) => match ss.iter().find(|x| !x.enumerable()) {
            Some(x) => return not_enumerable(x),
            None => format!("Attempted to enumerate {}", s.desc()),
        },
        SetK::KSubset(_, b) if b.enumerable() => "Attempted to construct a set with too many elements (>1000000).".to_string(),
        SetK::KSubset(_, b) => return not_enumerable(b),
        _ => format!("Attempted to compute the number of elements in the overridden value {}.", fmt_set(s)),
    };
    eval_fail(msg)
}
/// Whether a set filter in `s` failed when it was enumerated or tested (`FilterSet::failed`), so that printing
/// `s` as TLC does, from its count and its elements, would evaluate that filter again. A behaviour or a message
/// prints such a set as it is written, and evaluates nothing of it twice.
fn holds_failed(s: &SetV) -> bool {
    match &s.k {
        // (counted from their parts' counts whatever is known of their elements)
        SetK::Subset(b) | SetK::Seq(b) | SetK::KSubset(_, b) => holds_failed(b),
        SetK::FcnSet(d, r) => holds_failed(d) || holds_failed(r),
        SetK::RecSet(_, ss) | SetK::Cross(ss) => ss.iter().any(|x| holds_failed(x)),
        // (counted and printed from their elements once these are known)
        _ if s.known_elems().is_some() => false,
        SetK::Cup(a, b) | SetK::Cap(a, b) | SetK::Diff(a, b) => holds_failed(a) || holds_failed(b),
        SetK::Union(ss) => ss.iter().any(|x| holds_failed(x)),
        SetK::Filter(f) => f.failed.get() || holds_failed(&f.s),
        SetK::Enum(_) | SetK::Interval(..) | SetK::Inf(_) | SetK::Any => false,
    }
}
fn w_set(s: &SetV, o: &mut String, p: Pr) -> R<()> {
    if p == Pr::Shown && holds_failed(s) {
        return w_written(s, o, p);
    }
    match &s.k {
        SetK::Enum(e) => w_elems(e, o, p),
        // (TLC prints an empty interval as the empty set)
        SetK::Interval(lo, hi) if hi < lo => {
            o.push_str("{}");
            Ok(())
        }
        SetK::Interval(lo, hi) => {
            o.push_str(&format!("{}..{}", lo, hi));
            Ok(())
        }
        SetK::Subset(_) | SetK::FcnSet(..) | SetK::RecSet(..) | SetK::Cross(_) => {
            let bound = if matches!(s.k, SetK::Subset(_)) { PRINT_SUBSET_BASE } else { PRINT_ENUM_BOUND };
            match print_count(s) {
                Ok(Some(n)) if n < bound => return w_counted(s, n, o, p),
                Ok(_) => {}
                Err(e) => met(e, p)?,
            }
            w_written(s, o, p)
        }
        // kept lazy only where it cannot be enumerated (FiniteSetsExt's kSubset, as TLC 1.7.4 runs the module's
        // definition, a filter of SUBSET S, which TLC cannot enumerate there either)
        SetK::KSubset(k, _) if *k != 0 => {
            met(not_enumerable(s), p)?;
            w_written(s, o, p)
        }
        _ => w_written(s, o, p),
    }
}
/// A set TLC prints as its elements, of which its count is `n` (for SUBSET S, the count of S). What needs no
/// enumeration is printed without one: an empty set, SUBSET of one, the functions on an empty domain.
fn w_counted(s: &SetV, n: i64, o: &mut String, p: Pr) -> R<()> {
    // (TLC prints such a set from `this.toSetEnum()`, whose enumerator of [D -> R] first builds the domain,
    // `domain.toSetEnum()`, whatever the range: a domain it builds a ValueVec at a time fails past `SET_BOUND` there,
    // even with no functions. One it builds into an array of its size, SUBSET S or an interval, has no bound, and
    // printing [SUBSET (1..25) -> {}] runs TLC out of memory where this build prints {} without building it.)
    if let SetK::FcnSet(d, _) = &s.k {
        if let Err(e) = if bounded(d) { converted_elems(d).map(|_| ()) } else { Ok(()) } {
            met(e, p)?;
            return w_written(s, o, p);
        }
    }
    match &s.k {
        SetK::Subset(_) if n == 0 => {
            o.push_str("{{}}");
            return Ok(());
        }
        _ if n == 0 => {
            o.push_str("{}");
            return Ok(());
        }
        SetK::FcnSet(d, _) if tlc_size(d)? == 0 => {
            o.push('{');
            w_value(&empty_tuple(), o, p)?;
            o.push('}');
            return Ok(());
        }
        _ => {}
    }
    if let Some(d) = wide_domain(s)? {
        let e = eval_fail(format!("Attempted to print {} as its elements, which have a domain of {} elements; this is too large.", written(s), d));
        met(e, p)?;
        return w_written(s, o, p);
    }
    match s.elems() {
        Ok(e) => w_elems(e, o, p),
        Err(e) => {
            met(e, p)?;
            w_written(s, o, p)
        }
    }
}
/// A set as it is written: what TLC prints for a lazy set it does not enumerate.
fn w_written(s: &SetV, o: &mut String, p: Pr) -> R<()> {
    match &s.k {
        SetK::Enum(_) | SetK::Interval(..) => return w_set(s, o, p),
        SetK::Subset(b) => {
            o.push_str("SUBSET ");
            w_set(b, o, p)?;
        }
        SetK::FcnSet(d, r) => {
            o.push('[');
            w_set(d, o, p)?;
            o.push_str(" -> ");
            w_set(r, o, p)?;
            o.push(']');
        }
        SetK::RecSet(names, sets) => {
            o.push('[');
            for i in 0..names.len() {
                if i > 0 {
                    o.push_str(", ");
                }
                o.push_str(&str_of(names[i]));
                o.push_str(": ");
                w_set(&sets[i], o, p)?;
            }
            o.push(']');
        }
        SetK::Cross(sets) => {
            o.push('(');
            for (i, x) in sets.iter().enumerate() {
                if i > 0 {
                    o.push_str(" \\X ");
                }
                w_set(x, o, p)?;
            }
            o.push(')');
        }
        SetK::Seq(b) => {
            o.push_str("Seq(");
            w_set(b, o, p)?;
            o.push(')');
        }
        SetK::Inf(k) => o.push_str(match k {
            Inf::Nat => "Nat",
            Inf::Int => "Int",
            Inf::Real => "Real",
            Inf::String => "STRING",
        }),
        SetK::Any => o.push_str("Any"),
        SetK::KSubset(0, _) => o.push_str("{{}}"),
        SetK::KSubset(k, b) => {
            o.push_str(&format!("kSubset({}, ", k));
            w_set(b, o, p)?;
            o.push(')');
        }
        _ => {
            // a union, intersection, difference, UNION or filter: its elements, as TLC prints it (`Value val =
            // this.toSetEnum(); return val.toString(...)`, built as TLC builds it), or where TLC cannot enumerate or
            // build it, a failure (shown, one holding a filter that failed is not evaluated again)
            if !(p == Pr::Shown && holds_failed(s)) {
                if s.enumerable() {
                    match converted_elems(s) {
                        Ok(e) => return w_elems(e, o, p),
                        Err(e) => met(e, p)?,
                    }
                } else {
                    met(not_enumerable(s), p)?;
                }
            }
            o.push_str(&s.desc());
        }
    }
    Ok(())
}
fn w_value(v: &Value, o: &mut String, p: Pr) -> R<()> {
    match v {
        Value::Undef => o.push_str("<undefined>"),
        Value::Int(i) => o.push_str(&i.to_string()),
        Value::Bool(b) => o.push_str(if *b { "TRUE" } else { "FALSE" }),
        Value::Str(s) => fmt_str(&str_of(*s), o),
        Value::Model(m) => o.push_str(&str_of(*m)),
        Value::Tuple(t) => {
            o.push_str("<<");
            w_join(t, ", ", o, p)?;
            o.push_str(">>");
        }
        Value::Record(r) => {
            // [a |-> 1] only when every key is a name; otherwise ("72" :> 1 @@ ...), as TLC prints it
            let names: Vec<_> = r.names.iter().map(|n| str_of(*n)).collect();
            let rec = names.iter().all(|n| is_ident(n));
            o.push(if rec { '[' } else { '(' });
            for (i, n) in names.iter().enumerate() {
                if i > 0 {
                    o.push_str(if rec { ", " } else { " @@ " });
                }
                if rec {
                    o.push_str(n);
                } else {
                    fmt_str(n, o);
                }
                o.push_str(if rec { " |-> " } else { " :> " });
                w_value(&r.vals[i], o, p)?;
            }
            o.push(if rec { ']' } else { ')' });
        }
        Value::Fcn(f) => {
            o.push('(');
            for i in 0..f.dom.len() {
                if i > 0 {
                    o.push_str(" @@ ");
                }
                w_value(&f.dom[i], o, p)?;
                o.push_str(" :> ");
                w_value(&f.vals[i], o, p)?;
            }
            o.push(')');
        }
        Value::Set(s) => w_set(s, o, p)?,
        Value::Closure(c) => o.push_str(&format!("<operator {}>", c.name)),
        Value::DefRef(d) => o.push_str(&format!("<operator {}>", d.def.name)),
        Value::LazyFcn(_) => o.push_str("<lazy function>"),
        Value::Thunk(_) => o.push_str("<operator>"),
    }
    Ok(())
}
