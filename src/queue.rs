//! The states the checker holds in serialized form (see `Checker::states`): those the parallel search
//! found, and those the sequential search serialized once its frontier passed the memory budget. They are
//! held in batches of consecutive ids. Past the budget the newest batches go to temporary files and are
//! read back when the search reaches them; a file is deleted once all its batches are released, so the
//! disk holds about as much as the frontier does.
use crate::eval::StateRef;
use crate::par::De;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// `-frontier-mb N`: the memory budget of the serialized states in bytes (usize::MAX = not set).
pub static BUDGET: AtomicUsize = AtomicUsize::new(usize::MAX);
/// A budget no search reaches: every state is held as a value (see `cli::exact_run`).
pub const UNLIMITED: usize = usize::MAX - 1;

/// A quarter of the memory available to this process (the smaller of what the system has available
/// and what its cgroup still allows), unless `-frontier-mb` says otherwise.
fn budget() -> usize {
    static DEFAULT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    match BUDGET.load(Ordering::Relaxed) {
        usize::MAX => *DEFAULT.get_or_init(|| available().map_or(4 << 30, |b| b / 4)),
        b => b,
    }
}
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
/// disk holds no bytes; `disk` says where they are (segment, offset).
pub struct Batch {
    pub(crate) base: usize,
    pub(crate) offs: Vec<usize>,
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
    fn end(&self) -> usize {
        self.base + self.len()
    }
    fn size(&self) -> usize {
        self.offs[self.len()]
    }
    /// State `base + i` (the batch is in memory).
    pub(crate) fn get(&self, i: usize) -> &[u8] {
        &self.bytes[self.offs[i]..self.offs[i + 1]]
    }
    pub(crate) fn push(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
        self.offs.push(self.bytes.len());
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
        let budget = budget();
        Queue { batches: VecDeque::new(), open: Batch::new(0), mem: 0, budget, chunk: (budget / 16).clamp(4 << 10, 16 << 20), segs: vec![], de: RefCell::default(), spilled: 0 }
    }

    /// A state from its serialized form.
    pub fn decode(&self, bytes: &[u8], nvars: usize) -> StateRef {
        self.de.borrow_mut().state(bytes, nvars)
    }
    /// Bytes of serialized states it may hold in memory.
    pub fn budget(&self) -> usize {
        self.budget
    }
    /// A batch is closed when it holds this many bytes.
    pub fn chunk(&self) -> usize {
        self.chunk
    }
    /// Bytes held in memory.
    pub fn bytes(&self) -> usize {
        self.mem + self.open.bytes.len()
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

    fn close(&mut self) {
        if self.open.len() == 0 {
            return;
        }
        let b = std::mem::replace(&mut self.open, Batch::new(0));
        self.mem += b.size();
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

    /// State `i`, which must be held.
    pub fn get(&self, i: usize, nvars: usize) -> StateRef {
        if self.open.len() > 0 && i >= self.open.base {
            return self.de.borrow_mut().state(self.open.get(i - self.open.base), nvars);
        }
        let b = self.batch(i);
        let j = i - b.base;
        match b.disk {
            None => self.de.borrow_mut().state(b.get(j), nvars),
            Some(at) => self.de.borrow_mut().state(&self.read(at, b.offs[j], b.offs[j + 1]), nvars),
        }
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

    /// Forgets the states before `base`, batch by batch.
    pub fn release(&mut self, base: usize) {
        while self.batches.front().is_some_and(|b| b.end() <= base) {
            let b = self.batches.pop_front().unwrap();
            match b.disk {
                None => self.mem -= b.size(),
                Some((si, _)) => {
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
