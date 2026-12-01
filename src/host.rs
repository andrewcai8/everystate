//! Everything the checker needs from its environment. The core never touches the file system, the
//! clock or processes directly, so the same code runs natively and as WebAssembly.
use std::rc::Rc;

pub trait Host {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, String>;
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), String>;
    fn append_file(&self, path: &str, data: &[u8]) -> Result<(), String>;
    fn exists(&self, path: &str) -> bool;
    fn env(&self) -> Vec<(String, String)>;
    /// Runs a command; returns (exit value, stdout, stderr).
    fn exec(&self, command: &[String], env: Option<&[(String, String)]>) -> Result<(i32, String, String), String>;
    /// Writes text to standard output (no newline is added).
    fn print(&self, s: &str);
    /// Milliseconds since the Unix epoch.
    fn now_ms(&self) -> f64;
    /// Current working directory (absolute), used to resolve relative spec paths.
    fn cwd(&self) -> String {
        "/".to_string()
    }
}

/// A host without any capabilities (in-memory checking).
pub struct NullHost;
impl Host for NullHost {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, String> {
        Err(format!("{} (file access is not available in this environment)", path))
    }
    fn write_file(&self, path: &str, _: &[u8]) -> Result<(), String> {
        Err(format!("{} (file access is not available in this environment)", path))
    }
    fn append_file(&self, path: &str, _: &[u8]) -> Result<(), String> {
        Err(format!("{} (file access is not available in this environment)", path))
    }
    fn exists(&self, _: &str) -> bool {
        false
    }
    fn env(&self) -> Vec<(String, String)> {
        vec![]
    }
    fn exec(&self, _: &[String], _: Option<&[(String, String)]>) -> Result<(i32, String, String), String> {
        Err("process execution is not available in this environment".into())
    }
    fn print(&self, _: &str) {}
    fn now_ms(&self) -> f64 {
        0.0
    }
}

pub type HostRef = Rc<dyn Host>;

/// The host of every evaluator (`model::build_model`), from the specification's constants to the last
/// state printed: what the specification reads from files may change while the search runs (by its own
/// writes or anyone else's), and a file written, a command run or a line printed (Print, PrintT) is an
/// effect, so each makes what it evaluates depend on the order of exploration (see `intern::order_dependent`). An effect would also
/// happen again in a second run (`intern::unrepeatable`, which nothing clears). A worker thread's host
/// refuses every effect, and the sequential search then has it (see `par`), so only effects on the main
/// thread are noted.
pub struct Watched(pub HostRef);
fn note(effect: bool) {
    if !crate::intern::is_worker() {
        crate::intern::note_order_dependent();
        if effect {
            crate::intern::note_unrepeatable();
        }
    }
}
impl Host for Watched {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, String> {
        note(false);
        self.0.read_file(path)
    }
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), String> {
        note(true);
        self.0.write_file(path, data)
    }
    fn append_file(&self, path: &str, data: &[u8]) -> Result<(), String> {
        note(true);
        self.0.append_file(path, data)
    }
    fn exists(&self, path: &str) -> bool {
        note(false);
        self.0.exists(path)
    }
    fn env(&self) -> Vec<(String, String)> {
        self.0.env()
    }
    fn exec(&self, command: &[String], env: Option<&[(String, String)]>) -> Result<(i32, String, String), String> {
        note(true);
        self.0.exec(command, env)
    }
    fn print(&self, s: &str) {
        note(true);
        self.0.print(s)
    }
    fn now_ms(&self) -> f64 {
        self.0.now_ms()
    }
    fn cwd(&self) -> String {
        self.0.cwd()
    }
}

/// A host that prints nothing until it is opened: the new search of `cli::exact_run` prints only its
/// report, since the first search has printed the rest.
pub struct Gate {
    pub inner: HostRef,
    pub open: std::cell::Cell<bool>,
}
impl Host for Gate {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, String> {
        self.inner.read_file(path)
    }
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), String> {
        self.inner.write_file(path, data)
    }
    fn append_file(&self, path: &str, data: &[u8]) -> Result<(), String> {
        self.inner.append_file(path, data)
    }
    fn exists(&self, path: &str) -> bool {
        self.inner.exists(path)
    }
    fn env(&self) -> Vec<(String, String)> {
        self.inner.env()
    }
    fn exec(&self, command: &[String], env: Option<&[(String, String)]>) -> Result<(i32, String, String), String> {
        self.inner.exec(command, env)
    }
    fn print(&self, s: &str) {
        if self.open.get() {
            self.inner.print(s)
        }
    }
    fn now_ms(&self) -> f64 {
        self.inner.now_ms()
    }
    fn cwd(&self) -> String {
        self.inner.cwd()
    }
}

/// A host that keeps what is printed instead of printing it.
pub struct Capture {
    pub inner: HostRef,
    pub text: std::cell::RefCell<String>,
}
impl Host for Capture {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, String> {
        self.inner.read_file(path)
    }
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), String> {
        self.inner.write_file(path, data)
    }
    fn append_file(&self, path: &str, data: &[u8]) -> Result<(), String> {
        self.inner.append_file(path, data)
    }
    fn exists(&self, path: &str) -> bool {
        self.inner.exists(path)
    }
    fn env(&self) -> Vec<(String, String)> {
        self.inner.env()
    }
    fn exec(&self, command: &[String], env: Option<&[(String, String)]>) -> Result<(i32, String, String), String> {
        self.inner.exec(command, env)
    }
    fn print(&self, s: &str) {
        self.text.borrow_mut().push_str(s)
    }
    fn now_ms(&self) -> f64 {
        self.inner.now_ms()
    }
    fn cwd(&self) -> String {
        self.inner.cwd()
    }
}

/// "yyyy-MM-dd HH:mm:ss" (UTC) for a time in milliseconds since the epoch.
pub fn timestamp(ms: f64) -> String {
    let secs = (ms / 1000.0).floor() as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", y, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

#[cfg(not(target_arch = "wasm32"))]
pub struct NativeHost;
#[cfg(not(target_arch = "wasm32"))]
impl Host for NativeHost {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|e| format!("{} ({})", path, e))
    }
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), String> {
        if let Some(p) = std::path::Path::new(path).parent() {
            if !p.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(p);
            }
        }
        std::fs::write(path, data).map_err(|e| format!("{} ({})", path, e))
    }
    fn append_file(&self, path: &str, data: &[u8]) -> Result<(), String> {
        use std::io::Write;
        if let Some(p) = std::path::Path::new(path).parent() {
            if !p.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(p);
            }
        }
        std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| f.write_all(data)).map_err(|e| format!("{} ({})", path, e))
    }
    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }
    fn env(&self) -> Vec<(String, String)> {
        std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).collect()
    }
    fn exec(&self, command: &[String], env: Option<&[(String, String)]>) -> Result<(i32, String, String), String> {
        if command.is_empty() {
            return Err("empty command".into());
        }
        let mut c = std::process::Command::new(&command[0]);
        c.args(&command[1..]);
        if let Some(e) = env {
            for (k, v) in e {
                c.env(k, v);
            }
        }
        match c.output() {
            Ok(o) => Ok((o.status.code().unwrap_or(1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())),
            Err(e) => Err(e.to_string()),
        }
    }
    fn print(&self, s: &str) {
        use std::io::Write;
        let out = std::io::stdout();
        let mut l = out.lock();
        let _ = l.write_all(s.as_bytes());
    }
    fn cwd(&self) -> String {
        std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "/".into())
    }
    fn now_ms(&self) -> f64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // (one test: `intern::unrepeatable` is one flag for the whole process)
    #[test]
    fn an_effect_on_the_main_thread_makes_the_run_unrepeatable_and_a_workers_does_not() {
        let w = Watched(Rc::new(NullHost));
        std::thread::spawn(move || {
            crate::intern::set_worker(true);
            let w = Watched(Rc::new(NullHost));
            let _ = w.exec(&["true".to_string()], None);
            let _ = w.write_file("f", b"x");
            w.print("x\n");
        })
        .join()
        .unwrap();
        assert!(!crate::intern::unrepeatable(), "a worker's effect is the sequential search's to note");
        let _ = w.read_file("f");
        assert!(!crate::intern::unrepeatable(), "reading a file can be done again");
        assert!(crate::intern::order_dependent(), "what was read may change while the search runs");
        let _ = w.exec(&["true".to_string()], None);
        assert!(crate::intern::unrepeatable(), "a second run would run the command again");
        crate::intern::clear_unrepeatable();
        crate::intern::clear_order_dependent();
        w.print("x\n");
        assert!(crate::intern::unrepeatable(), "a second run would print the line again");
        assert!(crate::intern::order_dependent(), "what is printed comes in the order of exploration");
    }
}
