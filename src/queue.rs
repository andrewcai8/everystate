//! The states the checker holds until they are expanded (see `Checker::states`), in serialized form: the
//! sequential search's once those it holds as values would pass the memory budget, and every state of the
//! search on value ids as its row of ids (`checker::IdStore`). They are held in batches of consecutive
//! ids. Past the budget the newest batches go to temporary files and are read back when the search
//! reaches them; a file is deleted once all its batches are released, so the disk holds about as much as
//! the frontier does.
use crate::codec::De;
use crate::eval::StateRef;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

/// `-frontier-mb N`: the memory budget of the serialized states in bytes (usize::MAX = not set).
pub static BUDGET: AtomicUsize = AtomicUsize::new(usize::MAX);
/// `-no-trace`: no behaviour is printed, so no state is archived to print one.
pub static NO_TRACE: AtomicBool = AtomicBool::new(false);
/// A budget no search reaches: every state is held as a value (see `cli::exact_run`).
pub const UNLIMITED: usize = usize::MAX - 1;

/// A quarter of the memory available to this process (the smaller of what the system has available
/// and what its cgroup still allows), unless `-frontier-mb` says otherwise.
pub(crate) fn budget() -> usize {
    if cfg!(target_arch = "wasm32") {
        // (no temporary files: everything is held as it is)
        return UNLIMITED;
    }
    static DEFAULT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    match BUDGET.load(Ordering::Relaxed) {
        usize::MAX => *DEFAULT.get_or_init(|| available().map_or(4 << 30, |b| b / 4)),
        b => b,
    }
}
/// The memory available to this process: what the system has available, within what its cgroup still
/// allows.
pub(crate) fn available() -> Option<usize> {
    let read = |p: &str| std::fs::read_to_string(p).ok();
    let num = |s: Option<String>| s.and_then(|t| t.trim().parse::<usize>().ok());
    let meminfo = read("/proc/meminfo")?;
    let kb = meminfo.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?.trim().trim_end_matches("kB").trim().parse::<usize>().ok()?;
    let mut avail = kb * 1024;
    if let Some(max) = num(read("/sys/fs/cgroup/memory.max")) {
        avail = avail.min(max.saturating_sub(num(read("/sys/fs/cgroup/memory.current")).unwrap_or(0)));
    }
    Some(avail)
}

/// Consecutive states in serialized form: state `base + i` is `bytes[offs[i]..offs[i + 1]]`. A batch on
/// disk holds no bytes; `disk` says where they are (segment, offset). (A batch holds at most a few times
/// its queue's chunk, so its offsets fit in 32 bits.)
pub struct Batch {
    pub(crate) base: usize,
    pub(crate) offs: Vec<u32>,
    pub(crate) bytes: Vec<u8>,
    disk: Option<(usize, u64)>,
}
impl Batch {
    pub(crate) fn new(base: usize) -> Batch {
        Batch { base, offs: vec![0], bytes: Vec::new(), disk: None }
    }
    pub(crate) fn len(&self) -> usize {
        self.offs.len() - 1
    }
    pub(crate) fn end(&self) -> usize {
        self.base + self.len()
    }
    fn size(&self) -> usize {
        self.offs[self.len()] as usize
    }
    /// The bytes of state `base + i` in `bytes` (the batch's, or read back from disk).
    #[inline]
    fn span(&self, i: usize) -> std::ops::Range<usize> {
        self.offs[i] as usize..self.offs[i + 1] as usize
    }
    /// State `base + i` (the batch is in memory).
    pub(crate) fn get(&self, i: usize) -> &[u8] {
        &self.bytes[self.span(i)]
    }
    pub(crate) fn push(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
        self.offs.push(self.bytes.len() as u32);
    }
}

/// A temporary file of spilled batches; `live` of them are still held.
struct Segment {
    file: File,
    len: u64,
    live: usize,
    #[cfg(not(unix))]
    path: std::path::PathBuf,
}
#[cfg(not(unix))]
impl Drop for Segment {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
/// A file takes batches up to this size; it is deleted once none of them is held.
const SEGMENT: u64 = 256 << 20;

fn disk_failed(e: std::io::Error) -> ! {
    panic!("the frontier could not be spilled to {}: {}", std::env::temp_dir().display(), e)
}

pub struct Queue {
    /// closed batches, by ascending id
    batches: VecDeque<Arc<Batch>>,
    /// the batch being filled: its ids come after those of `batches`
    open: Batch,
    /// bytes of the closed batches held in memory
    mem: usize,
    budget: usize,
    /// a batch is closed when it holds this many bytes
    chunk: usize,
    segs: Vec<Option<Segment>>,
    de: RefCell<De>,
    /// the last spilled batch read back whole (its first id and bytes), when states are read in order (as
    /// the search reads them, one read for a batch) rather than here and there (as liveness reads them)
    read_back: RefCell<Option<(usize, Vec<u8>)>>,
    /// the last state read with `get`
    last: std::cell::Cell<usize>,
    /// bytes written to disk so far
    pub spilled: u64,
}

impl Default for Queue {
    fn default() -> Queue {
        Queue::new()
    }
}

impl Queue {
    pub fn new() -> Queue {
        Queue::with_budget(budget())
    }
    /// A queue that holds `budget` bytes in memory before it writes batches to disk.
    pub fn with_budget(budget: usize) -> Queue {
        Queue { batches: VecDeque::new(), open: Batch::new(0), mem: 0, budget, chunk: (budget / 16).clamp(4 << 10, 16 << 20), segs: vec![], de: RefCell::new(De::bounded(16 << 20)), read_back: RefCell::default(), last: std::cell::Cell::new(usize::MAX), spilled: 0 }
    }

    /// `f` with the decoder of serialized values.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn with_de<T>(&self, f: impl FnOnce(&mut De) -> T) -> T {
        f(&mut self.de.borrow_mut())
    }
    /// A state from its serialized form.
    pub fn decode(&self, bytes: &[u8], nvars: usize) -> StateRef {
        self.de.borrow_mut().state(bytes, nvars)
    }
    /// A state from its serialized form, sharing with `prev` (whose serialized form is `pb`) the variables
    /// serialized the same; with the bytes of the values it decoded.
    pub fn decode_sharing(&self, bytes: &[u8], pb: &[u8], prev: &StateRef, nvars: usize) -> (StateRef, usize) {
        self.de.borrow_mut().state_sharing(bytes, pb, prev, nvars)
    }
    /// A state from its encoding as a successor of `prev` (`Archive::push_shared`).
    pub fn decode_delta(&self, bytes: &[u8], prev: &StateRef, nvars: usize) -> StateRef {
        self.de.borrow_mut().state_delta(bytes, prev, nvars)
    }
    /// A batch is closed once it holds this many bytes.
    pub fn chunk(&self) -> usize {
        self.chunk
    }
    /// Bytes of serialized states it may hold in memory.
    pub fn budget(&self) -> usize {
        self.budget
    }
    /// Bytes held in memory.
    pub fn bytes(&self) -> usize {
        self.mem + self.open.bytes.len() + self.open.offs.len() * 4
    }
    /// Whether it holds no state.
    pub fn is_empty(&self) -> bool {
        self.batches.is_empty() && self.open.len() == 0
    }

    /// Adds state `id`, which comes after every state held.
    pub fn push(&mut self, id: usize, bytes: &[u8]) {
        if self.open.len() > 0 && self.open.end() != id {
            self.close();
        }
        if self.open.len() == 0 {
            self.open.base = id;
        }
        self.open.push(bytes);
        if self.open.bytes.len() >= self.chunk {
            self.close();
        }
    }
    /// Adds state `id`, which comes after every state held, as what `fill` appends to the batch's bytes.
    pub fn push_with(&mut self, id: usize, fill: impl FnOnce(&mut Vec<u8>)) {
        if self.open.len() > 0 && self.open.end() != id {
            self.close();
        }
        if self.open.len() == 0 {
            self.open.base = id;
        }
        fill(&mut self.open.bytes);
        self.open.offs.push(self.open.bytes.len() as u32);
        if self.open.bytes.len() >= self.chunk {
            self.close();
        }
    }

    fn close(&mut self) {
        if self.open.len() == 0 {
            return;
        }
        let mut b = std::mem::replace(&mut self.open, Batch::new(0));
        // (what a growing vector reserved beyond its bytes would be held as long as the batch)
        b.bytes.shrink_to_fit();
        b.offs.shrink_to_fit();
        self.mem += b.size() + b.offs.len() * 4;
        self.batches.push_back(Arc::new(b));
        // Over the budget, the batch just closed goes to disk: it is needed last, and the memory held is
        // what it was before, within the budget. The only batch held stays (it is needed next).
        if self.mem > self.budget && self.batches.len() > 1 {
            self.spill(self.batches.len() - 1);
        }
    }

    fn spill(&mut self, k: usize) {
        let b = &self.batches[k];
        let size = b.size();
        if self.segs.last().is_none_or(|s| s.as_ref().is_none_or(|s| s.len >= SEGMENT)) {
            // a full file none of whose batches is held any more goes now
            if let Some(last) = self.segs.last_mut() {
                if last.as_ref().is_some_and(|s| s.live == 0) {
                    *last = None;
                }
            }
            self.segs.push(Some(Self::segment()));
        }
        let si = self.segs.len() - 1;
        let seg = self.segs[si].as_mut().unwrap();
        let at = seg.len;
        (&seg.file).seek(SeekFrom::Start(at)).and_then(|_| (&seg.file).write_all(&b.bytes[..size])).unwrap_or_else(|e| disk_failed(e));
        seg.len += size as u64;
        seg.live += 1;
        self.spilled += size as u64;
        self.mem -= size;
        let offs = b.offs.clone();
        self.batches[k] = Arc::new(Batch { base: b.base, offs, bytes: vec![], disk: Some((si, at)) });
    }

    fn segment() -> Segment {
        static N: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!("everystate-{}-{}.queue", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let file = std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&path).unwrap_or_else(|e| disk_failed(e));
        // the file goes away with the process, however it ends
        #[cfg(unix)]
        let _ = std::fs::remove_file(&path);
        Segment {
            file,
            len: 0,
            live: 0,
            #[cfg(not(unix))]
            path,
        }
    }

    fn read(&self, (si, at): (usize, u64), from: usize, to: usize) -> Vec<u8> {
        let seg = self.segs[si].as_ref().expect("a spilled batch whose file is gone");
        let mut buf = vec![0u8; to - from];
        (&seg.file).seek(SeekFrom::Start(at + from as u64)).and_then(|_| (&seg.file).read_exact(&mut buf)).unwrap_or_else(|e| disk_failed(e));
        buf
    }

    /// The closed batch that holds state `i`.
    fn batch(&self, i: usize) -> &Arc<Batch> {
        let k = self.batches.partition_point(|b| b.base <= i);
        let b = &self.batches[k.checked_sub(1).expect("a state that is not held")];
        assert!(i < b.end(), "a state that is not held");
        b
    }

    /// `f` of the bytes of state `i`, which must be held. A spilled batch is read back whole when its
    /// states are read in order (as the search reads them), else only the state's bytes.
    pub fn with<T>(&self, i: usize, f: impl FnOnce(&[u8]) -> T) -> T {
        let in_order = self.last.replace(i).wrapping_add(1) == i;
        if self.open.len() > 0 && i >= self.open.base {
            return f(self.open.get(i - self.open.base));
        }
        let b = self.batch(i);
        let j = i - b.base;
        match b.disk {
            None => f(b.get(j)),
            Some(at) => {
                let mut rb = self.read_back.borrow_mut();
                if rb.as_ref().is_none_or(|(base, _)| *base != b.base) {
                    if !in_order {
                        drop(rb);
                        let r = b.span(j);
                        return f(&self.read(at, r.start, r.end));
                    }
                    *rb = Some((b.base, self.read(at, 0, b.size())));
                }
                let bytes = &rb.as_ref().unwrap().1;
                f(&bytes[b.span(j)])
            }
        }
    }

    /// State `i`, which must be held serialized.
    pub fn get(&self, i: usize, nvars: usize) -> StateRef {
        self.with(i, |b| self.de.borrow_mut().state(b, nvars))
    }

    /// The serialized form of state `i`, which must be held.
    pub fn bytes_of(&self, i: usize) -> Vec<u8> {
        self.with(i, |b| b.to_vec())
    }

    /// A batch in memory that holds state `i` and the states after it up to `end` or the end of the
    /// batch; with the positions of `i` and of that end in it.
    pub fn slice(&mut self, i: usize, end: usize) -> (Arc<Batch>, usize, usize) {
        if self.open.len() > 0 && i >= self.open.base {
            self.close();
        }
        let b = self.batch(i).clone();
        let (lo, hi) = (i - b.base, end.min(b.end()) - b.base);
        match b.disk {
            None => (b, lo, hi),
            Some(at) => (Arc::new(Batch { base: b.base, offs: b.offs.clone(), bytes: self.read(at, 0, b.size()), disk: None }), lo, hi),
        }
    }

    /// Calls `f` with the bytes of every state held, in order, to change them in place (keeping their
    /// length); a spilled batch is read back, changed and written again where it was.
    pub fn rewrite(&mut self, mut f: impl FnMut(&mut [u8])) {
        *self.read_back.get_mut() = None;
        for k in 0..self.batches.len() {
            let b = self.batches[k].clone();
            match b.disk {
                None => {
                    drop(b);
                    let b = Arc::get_mut(&mut self.batches[k]).expect("a batch of the queue that someone else holds");
                    for i in 0..b.len() {
                        let r = b.span(i);
                        f(&mut b.bytes[r]);
                    }
                }
                Some((si, at)) => {
                    let mut bytes = self.read((si, at), 0, b.size());
                    for i in 0..b.len() {
                        f(&mut bytes[b.span(i)]);
                    }
                    let seg = self.segs[si].as_ref().expect("a spilled batch whose file is gone");
                    (&seg.file).seek(SeekFrom::Start(at)).and_then(|_| (&seg.file).write_all(&bytes)).unwrap_or_else(|e| disk_failed(e));
                }
            }
        }
        let open = &mut self.open;
        for i in 0..open.len() {
            let r = open.span(i);
            f(&mut open.bytes[r]);
        }
    }

    /// Forgets the states before `base`, batch by batch.
    pub fn release(&mut self, base: usize) {
        while self.batches.front().is_some_and(|b| b.end() <= base) {
            let b = self.batches.pop_front().unwrap();
            let rb = self.read_back.get_mut();
            if rb.as_ref().is_some_and(|(x, _)| *x == b.base) {
                *rb = None;
            }
            match b.disk {
                None => self.mem -= b.size() + b.offs.len() * 4,
                Some((si, _)) => {
                    // (a spilled batch's offsets stayed in memory)
                    self.mem -= b.offs.len() * 4;
                    let seg = self.segs[si].as_mut().unwrap();
                    seg.live -= 1;
                    if seg.live == 0 && si + 1 < self.segs.len() {
                        self.segs[si] = None;
                    }
                }
            }
        }
        if self.batches.is_empty() && self.open.len() > 0 && self.open.end() <= base {
            self.open = Batch::new(0);
        }
    }
}

/// The most bytes the archive writes: none with `-no-trace`, else `EVERYSTATE_ARCHIVE_MB` (0: no
/// archive), else a quarter of the memory available.
fn archive_budget() -> u64 {
    if NO_TRACE.load(Ordering::Relaxed) {
        return 0;
    }
    match std::env::var("EVERYSTATE_ARCHIVE_MB").ok().and_then(|v| v.trim().parse::<u64>().ok()) {
        Some(mb) => mb.saturating_mul(1 << 20),
        // the states, serialized, take a tenth or less of what the new search that the archive saves
        // would hold as values (see `Checker::release`)
        None => available().map_or(4 << 30, |b| b / 4) as u64,
    }
}

/// An archive batch is written once it holds this many bytes.
const ARCHIVE_CHUNK: usize = 1 << 20;
/// The first byte of an archived state: its whole encoding follows (`codec::ser_state`) ...
pub const FULL: u8 = 0;
/// ... or only the variables it does not share with its parent (`Archive::push_shared`) ...
pub const DELTA: u8 = 1;
/// ... or, where it cannot be serialized (it holds a lazy set with a predicate), its number among the states
/// the archive keeps as they are (`Archive::kept`).
pub const HELD: u8 = 2;

/// Every state found from id 0 on, serialized, in a temporary file, so that a behaviour to a state the
/// search no longer holds is printed from the state the search found (`Checker::trace_to`) rather than
/// by a new search. A batch of consecutive states is written as its count (u32), the end of each state
/// in it (u32 each, from 0), then their bytes; in memory each batch costs its first id and where it
/// starts. A state that cannot be serialized is kept as it is, in memory (`HELD`). Past its budget
/// (`EVERYSTATE_ARCHIVE_MB`, by default a quarter of the memory available, since the file is in memory
/// where TMPDIR is a tmpfs), or when the file cannot be written, the archive is given up and its file
/// deleted.
#[derive(Default)]
pub struct Archive {
    file: Option<File>,
    /// first id and file offset of each batch written, by ascending id
    index: Vec<(usize, u64)>,
    /// the batch being filled: ids `open.base ..`
    open: Option<Batch>,
    /// bytes written
    len: u64,
    budget: u64,
    /// the archive was given up: it holds nothing
    off: bool,
    /// it takes no more states (every state from here on is kept), but holds those it took
    frozen: bool,
    /// the states it took that cannot be serialized, as they are (`HELD`)
    kept: Vec<StateRef>,
}

impl Archive {
    /// Whether it takes states (it is started, not given up and not frozen).
    pub fn on(&self) -> bool {
        self.open.is_some() && !self.frozen
    }
    /// It takes no more states, and holds those it took.
    pub fn freeze(&mut self) {
        self.frozen = true;
    }
    /// Starts it, at state 0. False when it is off (`EVERYSTATE_ARCHIVE_MB=0`).
    pub fn start(&mut self) -> bool {
        if self.off || self.open.is_some() {
            return self.open.is_some();
        }
        self.budget = archive_budget();
        if self.budget == 0 {
            self.off = true;
            return false;
        }
        self.open = Some(Batch::new(0));
        true
    }
    /// The next id it takes.
    pub fn end(&self) -> usize {
        self.open.as_ref().map_or(0, |b| b.end())
    }
    /// Whether it holds state `i`.
    pub fn holds(&self, i: usize) -> bool {
        i < self.end()
    }
    /// Gives it up: it holds nothing, now and from now on, and its file is gone.
    pub fn give_up(&mut self) {
        self.off = true;
        self.open = None;
        self.file = None;
        self.index = Vec::new();
        self.kept = Vec::new();
    }
    /// Adds state `id`, the next one, in serialized form.
    pub fn push(&mut self, id: usize, bytes: &[u8]) {
        if self.frozen {
            return;
        }
        let Some(open) = &mut self.open else { return };
        debug_assert_eq!(open.end(), id, "the archive takes the states in order");
        open.bytes.push(FULL);
        open.push(bytes);
        if open.bytes.len() >= ARCHIVE_CHUNK {
            self.flush();
        }
    }
    /// Adds state `id`, the next one, as a value; kept as it is if it cannot be serialized.
    pub fn push_state(&mut self, id: usize, s: &StateRef, nvars: usize) {
        if self.frozen {
            return;
        }
        let Some(open) = &mut self.open else { return };
        debug_assert_eq!(open.end(), id, "the archive takes the states in order");
        let at = open.bytes.len();
        open.bytes.push(FULL);
        if !crate::codec::ser_state(s, nvars, &mut open.bytes) {
            open.bytes.truncate(at);
            Self::keep(open, &mut self.kept, s);
        }
        open.offs.push(open.bytes.len() as u32);
        if open.bytes.len() >= ARCHIVE_CHUNK {
            self.flush();
        }
    }
    /// Adds state `id`, the next one, a successor of the state before it on its behaviour: `shared` has bit
    /// k set when variable k is its parent's (by identity: the step left it untouched, `codec::same_rc`), and
    /// only the other variables are serialized; kept as it is if one cannot be.
    pub fn push_shared(&mut self, id: usize, t: &StateRef, shared: u64, nvars: usize) {
        if self.frozen {
            return;
        }
        let Some(open) = &mut self.open else { return };
        debug_assert_eq!(open.end(), id, "the archive takes the states in order");
        let at = open.bytes.len();
        open.bytes.push(DELTA);
        for byte in 0..nvars.div_ceil(8) {
            open.bytes.push((shared >> (8 * byte)) as u8);
        }
        let mut tmp = vec![];
        let ok = t.with(|tv| (0..nvars).all(|k| shared >> k & 1 == 1 || crate::codec::ser_var(&tv[k], &mut open.bytes, &mut tmp)));
        if !ok {
            open.bytes.truncate(at);
            Self::keep(open, &mut self.kept, t);
        }
        open.offs.push(open.bytes.len() as u32);
        if open.bytes.len() >= ARCHIVE_CHUNK {
            self.flush();
        }
    }
    /// Adds state `id`, the next one, as `push_shared` writes it, from the encodings (`codec::ser_var`) of the
    /// variables it does not share with its parent, which `vars` appends in order.
    pub fn push_delta(&mut self, id: usize, shared: u64, nvars: usize, vars: impl FnOnce(&mut Vec<u8>)) {
        if self.frozen {
            return;
        }
        let Some(open) = &mut self.open else { return };
        debug_assert_eq!(open.end(), id, "the archive takes the states in order");
        open.bytes.push(DELTA);
        for byte in 0..nvars.div_ceil(8) {
            open.bytes.push((shared >> (8 * byte)) as u8);
        }
        vars(&mut open.bytes);
        open.offs.push(open.bytes.len() as u32);
        if open.bytes.len() >= ARCHIVE_CHUNK {
            self.flush();
        }
    }
    /// Writes a `HELD` record for `s`, which it keeps as it is.
    fn keep(open: &mut Batch, kept: &mut Vec<StateRef>, s: &StateRef) {
        open.bytes.push(HELD);
        open.bytes.extend_from_slice(&(kept.len() as u32).to_le_bytes());
        kept.push(s.clone());
    }
    /// The state a `HELD` record (less its kind) names.
    pub fn kept(&self, rec: &[u8]) -> Option<StateRef> {
        let k = u32::from_le_bytes(rec.get(..4)?.try_into().ok()?);
        self.kept.get(k as usize).cloned()
    }
    /// Writes the open batch.
    fn flush(&mut self) {
        let Some(open) = &self.open else { return };
        let n = open.len();
        if n == 0 {
            return;
        }
        let (base, end) = (open.base, open.end());
        let mut out = Vec::with_capacity(4 * (n + 2) + open.bytes.len());
        out.extend_from_slice(&(n as u32).to_le_bytes());
        for &o in &open.offs {
            out.extend_from_slice(&o.to_le_bytes());
        }
        out.extend_from_slice(&open.bytes);
        if self.len + out.len() as u64 > self.budget {
            return self.give_up();
        }
        if self.file.is_none() {
            match Self::create() {
                Some(f) => self.file = Some(f),
                None => return self.give_up(),
            }
        }
        if self.file.as_ref().unwrap().seek_write_all(self.len, &out).is_err() {
            return self.give_up();
        }
        self.index.push((base, self.len));
        self.len += out.len() as u64;
        self.open = Some(Batch::new(end));
    }
    /// A new temporary file, already unlinked so that it goes away with the process however it ends
    /// (elsewhere than on Unix there is no archive).
    fn create() -> Option<File> {
        if !cfg!(unix) {
            return None;
        }
        static N: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!("everystate-{}-{}.archive", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let f = std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&path).ok()?;
        std::fs::remove_file(&path).ok()?;
        Some(f)
    }
    /// The serialized form of state `i`, which it holds; None if the file cannot be read.
    pub fn get(&self, i: usize) -> Option<Vec<u8>> {
        let open = self.open.as_ref()?;
        if i >= open.base {
            return Some(open.get(i - open.base).to_vec());
        }
        let k = self.index.partition_point(|b| b.0 <= i).checked_sub(1)?;
        let (base, at) = self.index[k];
        let n = self.index.get(k + 1).map_or(open.base, |b| b.0) - base;
        let j = i - base;
        let f = self.file.as_ref()?;
        let mut ends = [0u8; 8];
        f.seek_read_exact(at + 4 + 4 * j as u64, &mut ends).ok()?;
        let lo = u32::from_le_bytes(ends[..4].try_into().unwrap()) as u64;
        let hi = u32::from_le_bytes(ends[4..].try_into().unwrap()) as u64;
        let mut buf = vec![0u8; (hi - lo) as usize];
        f.seek_read_exact(at + 4 + 4 * (n as u64 + 1) + lo, &mut buf).ok()?;
        Some(buf)
    }
    /// Bytes written to its file.
    pub fn written(&self) -> u64 {
        self.len
    }
}

/// Positional reads and writes of a file (the archive's single thread is the only one using it).
trait SeekIo {
    fn seek_write_all(&self, at: u64, b: &[u8]) -> std::io::Result<()>;
    fn seek_read_exact(&self, at: u64, b: &mut [u8]) -> std::io::Result<()>;
}
impl SeekIo for File {
    fn seek_write_all(&self, at: u64, b: &[u8]) -> std::io::Result<()> {
        let mut f = self;
        f.seek(SeekFrom::Start(at))?;
        f.write_all(b)
    }
    fn seek_read_exact(&self, at: u64, b: &mut [u8]) -> std::io::Result<()> {
        let mut f = self;
        f.seek(SeekFrom::Start(at))?;
        f.read_exact(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(i: usize) -> Vec<u8> {
        (0..4 + i % 5).map(|k| (i * 7 + k) as u8).collect()
    }

    #[test]
    fn batches_past_the_budget_spill_and_come_back_in_order_and_out_of_order() {
        let mut q = Queue::with_budget(0);
        for i in 0..5000 {
            q.push(i, &state(i));
        }
        assert!(q.spilled > 0, "nothing spilled at a budget of 0");
        for i in 0..5000 {
            assert_eq!(q.bytes_of(i), state(i));
        }
        for i in (0..5000).rev().step_by(37) {
            assert_eq!(q.with(i, |b| b.to_vec()), state(i));
        }
        // a rewrite changes every state held, spilled or not, in place
        q.rewrite(|b| b.iter_mut().for_each(|x| *x = x.wrapping_add(1)));
        for i in 0..5000 {
            assert_eq!(q.bytes_of(i), state(i).iter().map(|x| x.wrapping_add(1)).collect::<Vec<_>>());
        }
        q.release(4000);
        for i in 4000..5000 {
            assert_eq!(q.bytes_of(i)[0], state(i)[0].wrapping_add(1));
        }
        q.release(5000);
        assert!(q.is_empty());
    }

    #[test]
    fn the_archive_holds_every_state_pushed_whole_or_as_its_bytes() {
        let mut a = Archive::default();
        if !a.start() {
            return; // EVERYSTATE_ARCHIVE_MB=0 or -no-trace in this process
        }
        for i in 0..3000 {
            a.push(i, &state(i));
        }
        for i in (0..3000).step_by(13) {
            let b = a.get(i).unwrap();
            assert_eq!(b[0], FULL);
            assert_eq!(&b[1..], &state(i)[..]);
        }
        assert!(a.holds(2999) && !a.holds(3000));
        a.give_up();
        assert!(!a.holds(0));
    }
}
