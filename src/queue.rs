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

    /// A state from its serialized form.
    pub fn decode(&self, bytes: &[u8], nvars: usize) -> StateRef {
        self.de.borrow_mut().state(bytes, nvars)
    }
    /// A state from its serialized form, sharing with `prev` (whose serialized form is `pb`) the variables
    /// serialized the same; with the bytes of the values it decoded.
    pub fn decode_sharing(&self, bytes: &[u8], pb: &[u8], prev: &StateRef, nvars: usize) -> (StateRef, usize) {
        self.de.borrow_mut().state_sharing(bytes, pb, prev, nvars)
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
