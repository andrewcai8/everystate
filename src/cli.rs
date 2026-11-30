//! Command-line driver (port of main.ts). Accepts TLC's flags and prints TLC-compatible output,
//! including `-tool` framing, `-dump`, the XMLExporter emulation and the `java` command-line shim.
use crate::cfg::parse_config;
use crate::checker::*;
use crate::eval::StateRef;
use crate::host::{timestamp, HostRef};
use crate::intern::*;
use crate::liveness::model_check;
use crate::model::*;
use crate::modules::{def_level, Loader, SourceResolver, Sym};
use crate::pprint::ppr;
use crate::stdlib::{build_stdlib, global_defs};
use crate::value::fmt;
use std::cell::RefCell;
use std::rc::Rc;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// ---- path helpers (pure string operations: no file-system access) ----
/// On Windows, backslashes are separators too; everything is handled with forward slashes, which
/// Windows file APIs accept.
fn norm(p: &str) -> String {
    if cfg!(windows) { p.replace('\\', "/") } else { p.to_string() }
}
/// A Windows drive prefix such as `C:` at the start of a path.
fn drive(p: &str) -> Option<&str> {
    let b = p.as_bytes();
    if cfg!(windows) && b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() { Some(&p[..2]) } else { None }
}
pub fn path_join(a: &str, b: &str) -> String {
    let (a, b) = (norm(a), norm(b));
    if b.starts_with('/') || drive(&b).is_some() || a.is_empty() {
        return b;
    }
    if a.ends_with('/') { format!("{}{}", a, b) } else { format!("{}/{}", a, b) }
}
pub fn path_resolve(cwd: &str, p: &str) -> String {
    let full = path_join(cwd, p);
    let (prefix, rest) = match drive(&full) {
        Some(d) => (d.to_string(), &full[2..]),
        None => (String::new(), &full[..]),
    };
    let mut parts: Vec<&str> = vec![];
    for seg in rest.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    format!("{}/{}", prefix, parts.join("/"))
}
fn last_sep(p: &str) -> Option<usize> {
    if cfg!(windows) { p.rfind(|c| c == '/' || c == '\\') } else { p.rfind('/') }
}
pub fn dirname(p: &str) -> String {
    match last_sep(p) {
        Some(0) => "/".to_string(),
        Some(i) => p[..i].to_string(),
        None => ".".to_string(),
    }
}
pub fn basename<'a>(p: &'a str, ext: &str) -> &'a str {
    let b = match last_sep(p) {
        Some(i) => &p[i + 1..],
        None => p,
    };
    if !ext.is_empty() && b.ends_with(ext) && b.len() > ext.len() { &b[..b.len() - ext.len()] } else { b }
}

fn commas(n: f64) -> String {
    let s = format!("{}", n.round() as i64);
    let (neg, digits) = match s.strip_prefix('-') {
        Some(d) => (true, d.to_string()),
        None => (false, s),
    };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if neg { format!("-{}", out) } else { out }
}

/// The value of a variable in TLC syntax; `null` for a variable the state leaves unassigned (only the
/// last state of a simulation trace that an action did not completely specify has such variables).
pub(crate) fn var_text(s: &StateRef, i: usize) -> String {
    if s.is_undef(i) { "null".to_string() } else { fmt(&s.get(i)) }
}
pub fn state_text(model: &Model, s: &StateRef) -> String {
    let vars = &model.vars;
    if vars.len() == 1 {
        return format!("{} = {}\n", vars[0].name, ppr(&var_text(s, 0)));
    }
    let mut out = String::new();
    for (i, v) in vars.iter().enumerate() {
        out += &format!("/\\ {} = {}\n", v.name, ppr(&var_text(s, i)));
    }
    out
}
pub fn action_label(a: Option<&Action>) -> String {
    match a {
        None => "<Initial predicate>".to_string(),
        Some(a) => format!("<{}{} line {}, col {} to line {}, col {} of module {}>", a.name, a.params, a.loc[0], a.loc[1], a.loc[2], a.loc[3], a.module),
    }
}

pub(crate) struct Reporter {
    pub(crate) tool: bool,
    pub(crate) host: HostRef,
    /// Simulation mode only: the label of the first state of a trace (TLC names the initial predicate
    /// there instead of printing `<Initial predicate>`).
    pub(crate) init_label: RefCell<Option<String>>,
}
impl Reporter {
    // cls: 0 none, 1 error, 2 bug, 3 warning, 4 state
    pub(crate) fn msg(&self, code: u32, cls: u32, text: &str) {
        if self.tool {
            self.host.print(&format!("@!@!@STARTMSG {}:{} @!@!@\n{}\n@!@!@ENDMSG {} @!@!@\n", code, cls, text, code));
        } else {
            let prefix = match cls {
                1 => "Error: ",
                3 => "Warning: ",
                4 => "State ",
                _ => "",
            };
            self.host.print(&format!("{}{}\n", prefix, text));
        }
    }
    fn plain(&self, text: &str) {
        self.host.print(&format!("{}\n", text));
    }
    pub(crate) fn now(&self) -> String {
        timestamp(self.host.now_ms())
    }
}

pub(crate) fn exit_code(status: &str) -> i32 {
    match status {
        "ok" => 0,
        "assumption" => 10,
        "deadlock" => 11,
        "invariant" | "invariant-init" => 12,
        "action-property" | "implied-init" | "liveness" => 13,
        "incomplete" => 75,
        _ => 255,
    }
}

fn arity1(a: &str) -> bool {
    matches!(
        a,
        "-workers" | "-fp" | "-lncheck" | "-metadir" | "-seed" | "-depth" | "-fpmem" | "-coverage" | "-checkpoint" | "-maxSetSize" | "-fpbits" | "-userFile" | "-recover" | "-aril"
            | "-dfid" | "-suppressMessages" | "-messagesAsErrors" | "-inv" | "-invlevel" | "-postCondition" | "-teSpecOutDir"
    )
}

fn json_str(s: &str, o: &mut String) {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '\x08' => o.push_str("\\b"),
            '\x0c' => o.push_str("\\f"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
}

/// The `-json` result line (also what the WebAssembly API returns).
pub fn result_json(model: &Model, res: &CheckResult, extended: bool) -> String {
    let counts = format!(",\"generated\":{},\"distinct\":{},\"queue\":{},\"depth\":{}", res.generated, res.distinct, res.queue, res.depth);
    result_json_with(model, res, extended, &counts)
}

/// `result_json` with the given text for the state counts (simulation mode reports its own).
pub fn result_json_with(model: &Model, res: &CheckResult, extended: bool, counts: &str) -> String {
    let mut o = String::with_capacity(256);
    o.push_str("{\"status\":");
    json_str(res.status, &mut o);
    if let Some(n) = &res.name {
        o.push_str(",\"name\":");
        json_str(n, &mut o);
    }
    if let Some(m) = &res.message {
        o.push_str(",\"message\":");
        json_str(m, &mut o);
    }
    o.push_str(counts);
    if let Some(l) = res.loop_to {
        o.push_str(&format!(",\"loopTo\":{}", l));
    }
    if extended {
        if res.status == "liveness" {
            o.push_str(",\"loopAction\":");
            match res.loop_action {
                Some(a) => json_str(&model.actions[a].name, &mut o),
                None => o.push_str("null"),
            }
        }
        if let Some(c) = res.code {
            o.push_str(&format!(",\"code\":{}", c));
        }
        o.push_str(",\"vars\":[");
        for (j, v) in model.vars.iter().enumerate() {
            if j > 0 {
                o.push(',');
            }
            json_str(&v.name.to_string(), &mut o);
        }
        o.push(']');
    }
    if let Some(tr) = &res.trace {
        o.push_str(",\"trace\":[");
        for (i, t) in tr.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            o.push_str("{\"action\":");
            match t.action {
                Some(a) => json_str(&model.actions[a].name, &mut o),
                None => o.push_str("null"),
            }
            o.push_str(",\"state\":{");
            for (j, v) in model.vars.iter().enumerate() {
                if j > 0 {
                    o.push(',');
                }
                json_str(&v.name.to_string(), &mut o);
                o.push(':');
                json_str(&var_text(&t.state, j), &mut o);
            }
            o.push_str("}}");
        }
        o.push(']');
    }
    o.push('}');
    o
}

pub fn setup_error_json(e: &Fail) -> (String, i32) {
    let (kind, msg) = match e {
        Fail::Tla(t) => (t.kind, t.msg.clone()),
        Fail::Check { message, .. } => ("error", message.clone()),
        Fail::Found => ("error", "internal error".to_string()),
    };
    let mut o = String::from("{\"status\":\"setup-error\",\"kind\":");
    json_str(kind, &mut o);
    o.push_str(",\"message\":");
    json_str(&msg, &mut o);
    o.push('}');
    (o, if kind == "config" { 151 } else { 150 })
}

struct CliEvents<'r> {
    rep: &'r Reporter,
    json: bool,
    /// nothing printed yet after the start of the search, and the start of the temporal checking printed
    first: bool,
    live: bool,
}
impl Events for CliEvents<'_> {
    fn init_done(&mut self, init_generated: u64, init_distinct: u64) {
        if self.json {
            return;
        }
        self.first = false;
        let rep = self.rep;
        rep.msg(2189, 0, "Computing initial states...");
        if init_generated == init_distinct {
            rep.msg(2190, 0, &format!("Finished computing initial states: {} distinct state{} generated at {}.", init_distinct, if init_distinct == 1 { "" } else { "s" }, rep.now()));
        } else {
            rep.msg(
                2191,
                0,
                &format!("Finished computing initial states: {} state{} generated, with {} of them distinct at {}.", init_generated, if init_generated == 1 { "" } else { "s" }, init_distinct, rep.now()),
            );
        }
    }
    fn progress(&mut self, depth: u32, generated: u64, distinct: u64, queue: u64) {
        if self.json {
            return;
        }
        let rep = self.rep;
        rep.msg(
            2200,
            0,
            &format!("Progress({}) at {}: {} states generated, {} distinct states found, {} states left on queue.", depth, rep.now(), commas(generated as f64), commas(distinct as f64), commas(queue as f64)),
        );
    }
    fn note(&mut self, text: &str) {
        if !self.json {
            self.rep.plain(text);
        }
    }
    fn liveness(&mut self, phase: &str, branches: usize, depth: u32, generated: u64, distinct: u64) {
        if self.json {
            return;
        }
        let rep = self.rep;
        match phase {
            "branches" => rep.msg(2212, 0, &format!("Implied-temporal checking--satisfiability problem has {} branches.", branches)),
            "start" => {
                self.live = true;
                if !rep.tool {
                    rep.msg(
                        2200,
                        0,
                        &format!("Progress({}) at {}: {} states generated, {} distinct states found, 0 states left on queue.", depth, rep.now(), commas(generated as f64), commas(distinct as f64)),
                    );
                }
                rep.msg(
                    2192,
                    0,
                    &format!(
                        "Checking {}temporal properties for the complete state space with {} total distinct states at ({})",
                        if branches > 1 { format!("{} branches of ", branches) } else { String::new() },
                        distinct as usize * branches,
                        rep.now()
                    ),
                );
            }
            _ => rep.msg(2267, 0, &format!("Finished checking temporal properties in 00s at {}", rep.now())),
        }
    }
}

const USAGE: &str = concat!("everystate ", env!("CARGO_PKG_VERSION"), " - a TLA+ model checker (TLC-compatible command line)\n\nUsage: everystate [options] SPEC[.tla]\n\n  -config FILE        configuration file (default: SPEC.cfg)\n  -deadlock           do not check for deadlock\n  -simulate [num=N][,file=PREFIX]   random simulation: generate N behaviors instead of all states\n                      (without num=N it runs until an error is found; with -json the default is 1000)\n  -depth N            simulation: maximal length of a behavior (default 100)\n  -seed N, -aril N    simulation: seed of the random choices (the same seed repeats the run)\n  -tool               machine-readable output (TLC's -tool message framing)\n  -dump [dot[,actionlabels]] FILE   write the reachable state graph\n  -json               print a single JSON result object instead of TLC-style output\n  -workers N|auto     search with N threads (auto: one per core); the verdict and counts are the same\n                      as with 1; the counterexample is the one the workers found, as with TLC and\n                      everystate 0.4.1 (their workers can find another one from one run to the next)\n  -frontier-mb N      memory for the states still to be expanded before they go to temporary files\n                      (default: a quarter of the available memory); the states expanded go to a\n                      temporary file, from which a counterexample is printed\n  -no-trace           print a violation's verdict and counts without the behaviour that leads to it\n                      (model checking); no state is written to disk to print one\n  -fp N, -lncheck S, -metadir DIR, ...   accepted for compatibility\n\n       everystate conform [options] -trace TRACE SPEC[.tla]\n\n  checks that a recorded run of the real system (JSON Lines) is a behaviour of the spec;\n  exit status 0 conforms, 20 does not conform (see: everystate conform -help)\n\nExit status: 0 success, 10 assumption, 11 deadlock, 12 safety, 13 liveness, 150 parse error, 151 config error.\n");

/// The number of cores, which is what `-workers auto` means.
fn cores() -> usize {
    #[cfg(not(target_arch = "wasm32"))]
    return std::thread::available_parallelism().map_or(1, |n| n.get());
    #[cfg(target_arch = "wasm32")]
    1
}

/// `-workers N` with N > 1. EVERYSTATE_PAR_MIN (smallest level searched in parallel; setting it also
/// starts the workers at once) and EVERYSTATE_PAR_CHUNK (states per unit of work) are test hooks.
#[cfg(not(target_arch = "wasm32"))]
fn par_config(workers: usize, root_name: &str, cfg_text: String, sources: Vec<(String, String)>) -> Option<ParConfig> {
    if workers < 2 {
        return None;
    }
    let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
    let min = num("EVERYSTATE_PAR_MIN");
    Some(ParConfig {
        workers,
        factory: crate::par::model_factory(root_name.to_string(), cfg_text, sources),
        min_frontier: min.unwrap_or(64).max(1),
        eager: min.is_some(),
        chunk: num("EVERYSTATE_PAR_CHUNK").unwrap_or(0),
    })
}
#[cfg(target_arch = "wasm32")]
fn par_config(_: usize, _: &str, _: String, _: Vec<(String, String)>) -> Option<ParConfig> {
    None
}

/// The hidden flags of the new search that prints the report of a violation (`exact_run`). The first
/// search execs this program with `-exact-report FILE`; that process (`exact_report`) holds nothing but
/// what FILE holds, the first search's own report without the behaviour, and runs the new search as its
/// child with `-exact-child EXPECT`. It prints the child's report only if the child ends by saying it
/// printed one for the result the first search found, and the first search's report otherwise.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
const REPORT_FLAG: &str = "-exact-report";
const CHILD_FLAG: &str = "-exact-child";

/// A hash of the configuration and the module sources read.
fn source_hash(cfg: &str, sources: &[(String, String)]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    cfg.hash(&mut h);
    sources.hash(&mut h);
    h.finish()
}

/// What a search found and how far its own output went: a new search's report is printed after the
/// first search's output only when the new search finds the same (`exact_report`).
#[derive(PartialEq, Debug, Default)]
struct Found {
    status: String,
    name: Option<String>,
    message: Option<String>,
    code: Option<u32>,
    counts: [u64; 4],
    /// the search printed the end of the initial states, and the start of the temporal checking
    init_shown: bool,
    live_shown: bool,
}
impl Found {
    fn of(res: &CheckResult, events: &CliEvents) -> Found {
        Found {
            status: res.status.to_string(),
            name: res.name.clone(),
            message: res.message.clone(),
            code: res.code,
            counts: [res.generated, res.distinct, res.queue, res.depth as u64],
            init_shown: !events.first,
            live_shown: events.live,
        }
    }
}

/// The argument of `-exact-child`: the first search's sources, start time and result, and the word
/// that ends the child's output.
#[derive(Debug, Default)]
struct Expect {
    hash: u64,
    t0: f64,
    nonce: u64,
    found: Found,
}
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn hex(s: Option<&str>) -> String {
    s.map_or_else(|| "~".to_string(), |s| s.bytes().map(|b| format!("{:02x}", b)).collect())
}
fn unhex(s: &str) -> Option<Option<String>> {
    if s == "~" {
        return Some(None);
    }
    let b: Option<Vec<u8>> = (0..s.len()).step_by(2).map(|i| s.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok())).collect();
    Some(Some(String::from_utf8(b?).ok()?))
}
impl Expect {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn encode(&self) -> String {
        let f = &self.found;
        format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{}",
            self.hash,
            self.t0,
            self.nonce,
            hex(Some(&f.status)),
            hex(f.name.as_deref()),
            hex(f.message.as_deref()),
            f.code.map_or("~".to_string(), |c| c.to_string()),
            f.counts[0],
            f.counts[1],
            f.counts[2],
            f.counts[3],
            f.init_shown as u8,
            f.live_shown as u8
        )
    }
    fn decode(s: &str) -> Option<Expect> {
        let p: Vec<&str> = s.split(',').collect();
        if p.len() != 13 {
            return None;
        }
        let n = |i: usize| p[i].parse::<u64>().ok();
        Some(Expect {
            hash: n(0)?,
            t0: p[1].parse().ok()?,
            nonce: n(2)?,
            found: Found {
                status: unhex(p[3])??,
                name: unhex(p[4])?,
                message: unhex(p[5])?,
                code: if p[6] == "~" { None } else { Some(p[6].parse().ok()?) },
                counts: [n(7)?, n(8)?, n(9)?, n(10)?],
                init_shown: p[11] == "1",
                live_shown: p[12] == "1",
            },
        })
    }
}
/// The last line of the child's output: it printed its report and exits with `code`, or it gives up.
fn trailer(nonce: u64, verdict: Result<i32, &str>) -> String {
    match verdict {
        Ok(code) => format!("\u{1}everystate {} ok {}\n", nonce, code),
        Err(why) => format!("\u{1}everystate {} giveup {}\n", nonce, why),
    }
}

/// How the java command line of this program starts, so that the program runs as the TLC command line
/// whatever name it was started by.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn shim_prefix(library_paths: &[String]) -> Vec<String> {
    let mut a = vec!["java".to_string()];
    if !library_paths.is_empty() {
        a.push(format!("-DTLA-Library={}", library_paths.join(if cfg!(windows) { ";" } else { ":" })));
    }
    a.push("tlc2.TLC".into());
    a
}
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn this_program() -> std::io::Result<std::path::PathBuf> {
    if std::path::Path::new("/proc/self/exe").exists() { Ok(std::path::PathBuf::from("/proc/self/exe")) } else { std::env::current_exe() }
}

/// Prints the report of a violation from a new run of this program, when the first search dropped
/// states on the way to it that the archive does not hold (`Checker::release`): the same specification
/// with one worker that keeps every state as a value, from the start, as everystate 0.4.1 did. A new
/// process's caches start empty and fill as the first search's did, so what it prints is what one worker
/// prints. The new run replaces this process (exec), so nothing of the first search's memory stays
/// beside it, and runs under
/// `exact_report`, which prints `fallback` (this search's report without the behaviour, and `code`)
/// unless the new run printed its report for the same result. Returns only if the new run could not be
/// started, and why.
#[cfg(not(target_arch = "wasm32"))]
fn exact_run(argv: &[String], library_paths: &[String], limit_s: f64, code: i32, expect: &Expect, fallback: String) -> String {
    use std::io::Write;
    let rest = exact_args(argv);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let (file, made) = {
            let dir = std::env::temp_dir();
            let mut made = Err(std::io::Error::other("no name"));
            let mut file = dir.clone();
            for k in 0..100u64 {
                file = dir.join(format!("everystate-report-{}-{}-{}", std::process::id(), expect.nonce, k));
                made = std::fs::OpenOptions::new().write(true).create_new(true).open(&file);
                if !matches!(&made, Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists) {
                    break;
                }
            }
            (file, made)
        };
        let wrote = made.and_then(|mut f| f.write_all(format!("{} {}\n{}\n{}", code, limit_s, expect.encode(), fallback).as_bytes()));
        if let Err(e) = wrote {
            let _ = std::fs::remove_file(&file);
            return format!("a new search could not be started ({})", e);
        }
        let mut args = shim_prefix(library_paths);
        args.push(REPORT_FLAG.into());
        args.push(file.display().to_string());
        args.extend(rest);
        let _ = std::io::stdout().flush();
        let why = match this_program() {
            Ok(exe) => std::process::Command::new(exe).args(&args).exec().to_string(),
            Err(e) => e.to_string(),
        };
        let _ = std::fs::remove_file(&file);
        format!("a new search could not be started ({})", why)
    }
    #[cfg(not(unix))]
    {
        let _ = std::io::stdout().flush();
        std::process::exit(exact_report_run(code, limit_s, expect, &fallback, &rest, library_paths))
    }
}
#[cfg(target_arch = "wasm32")]
fn exact_run(_: &[String], _: &[String], _: f64, _: i32, _: &Expect, _: String) -> String {
    "this build cannot start a new search".into()
}

/// The arguments of the new search: the first search's, but one worker, no memory budget and no dump.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn exact_args(argv: &[String]) -> Vec<String> {
    let mut args: Vec<String> = vec![];
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "-workers" | "-frontier-mb" | REPORT_FLAG | CHILD_FLAG => i += 1,
            "-dump" => {
                i += 1;
                if argv.get(i).is_some_and(|x| x == "dot" || x.starts_with("dot,")) {
                    i += 1;
                }
            }
            a => args.push(a.to_string()),
        }
        i += 1;
    }
    if crate::eval::CDOT.load(std::sync::atomic::Ordering::Relaxed) {
        args.insert(0, "-cdot".into());
    }
    args
}

/// `-exact-report FILE`: reads what the first search left in FILE and runs the new search under
/// `exact_report_run`.
#[cfg(not(target_arch = "wasm32"))]
fn exact_report(file: &str, rest: &[String], library_paths: &[String]) -> i32 {
    let text = std::fs::read_to_string(file).ok();
    let _ = std::fs::remove_file(file);
    let parsed = text.as_deref().and_then(|t| {
        let (head, t) = t.split_once('\n')?;
        let (expect, fallback) = t.split_once('\n')?;
        let (code, limit) = head.split_once(' ')?;
        Some((code.parse::<i32>().ok()?, limit.parse::<f64>().ok()?, Expect::decode(expect)?, fallback))
    });
    match parsed {
        Some((code, limit, expect, fallback)) => exact_report_run(code, limit, &expect, fallback, rest, library_paths),
        None => {
            eprintln!("everystate: a malformed {}.", REPORT_FLAG);
            1
        }
    }
}

/// Runs the new search as a child and prints its report, if it says it printed one, or else `fallback`
/// with a line on standard error saying why, and the first search's exit status `code`. The child's
/// report is held until the child has ended, so whatever stops it (a setup error, an error of this
/// program, a signal, its memory or time limit) leaves the first search's report as the output.
#[cfg(not(target_arch = "wasm32"))]
fn exact_report_run(code: i32, limit_s: f64, expect: &Expect, fallback: &str, rest: &[String], library_paths: &[String]) -> i32 {
    use std::io::{Read, Write};
    let give_up = |why: &str| -> i32 {
        eprintln!("everystate: the behavior is not printed: {}.", why);
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(fallback.as_bytes());
        let _ = out.flush();
        code
    };
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let deadline = now() + limit_s;
    // stop short of what the machine has, rather than be killed for it (EVERYSTATE_TRACE_MB: at that)
    let cap = std::env::var("EVERYSTATE_TRACE_MB").ok().and_then(|v| v.parse::<usize>().ok()).map(|mb| mb << 20).or_else(|| crate::queue::available().map(|free| free / 10 * 9));
    let mut args = shim_prefix(library_paths);
    args.push(CHILD_FLAG.into());
    args.push(expect.encode());
    args.extend(rest.iter().cloned());
    let spawned = this_program().and_then(|exe| std::process::Command::new(exe).args(&args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).spawn());
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => return give_up(&format!("a new search could not be started ({})", e)),
    };
    let rss = |pid: u32| -> Option<usize> {
        let t = std::fs::read_to_string(format!("/proc/{}/status", pid)).ok()?;
        Some(t.lines().find_map(|l| l.strip_prefix("VmRSS:"))?.trim().trim_end_matches("kB").trim().parse::<usize>().ok()? * 1024)
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let mut pipe = child.stdout.take();
    std::thread::spawn(move || {
        let mut buf = vec![];
        if let Some(p) = pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        let _ = tx.send(buf);
    });
    let mut stopped: Option<&str> = None;
    let out = loop {
        if stopped.is_none() {
            if now() >= deadline {
                stopped = Some("a new search to print it took too long");
            } else if cap.is_some_and(|c| rss(child.id()).is_some_and(|r| r > c)) {
                stopped = Some("a new search to print it needs more memory than is available");
            }
            if stopped.is_some() {
                let _ = child.kill();
            }
        }
        match rx.recv_timeout(std::time::Duration::from_millis(10)) {
            Ok(b) => break b,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break vec![],
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
    };
    let status = child.wait();
    if let Some(why) = stopped {
        return give_up(why);
    }
    // the child's last line says whether it printed its report
    let tag = format!("\u{1}everystate {} ", expect.nonce);
    let body_end = out.len().saturating_sub(1);
    let last = out[..body_end].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    let line = if out.ends_with(b"\n") { String::from_utf8_lossy(&out[last..body_end]).into_owned() } else { String::new() };
    let said = line.strip_prefix(&tag);
    let exited = status.as_ref().ok().and_then(|s| s.code());
    match said.map(|w| w.split_once(' ').unwrap_or((w, ""))) {
        Some(("ok", c)) if c.parse::<i32>().ok().is_some_and(|c| Some(c) == exited) => {
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(&out[..last]);
            let _ = o.flush();
            exited.unwrap_or(code)
        }
        Some(("giveup", why)) => give_up(why),
        _ => give_up(&match status {
            Err(e) => format!("a new search to print it failed ({})", e),
            Ok(s) => match s.code() {
                Some(c) => format!("a new search to print it failed (exit status {})", c),
                None => {
                    #[cfg(unix)]
                    let sig = std::os::unix::process::ExitStatusExt::signal(&s).map_or(String::new(), |n| format!(" {}", n));
                    #[cfg(not(unix))]
                    let sig = String::new();
                    format!("a new search to print it was stopped by signal{}", sig)
                }
            },
        }),
    }
}

struct Dump {
    file: String,
    dot: bool,
    opts: String,
}

/// Module sources: the spec's directory, then the library paths, then the bundled modules.
pub fn file_resolver(host: HostRef, dirs: Vec<String>, parsed: Rc<RefCell<Vec<String>>>) -> SourceResolver {
    Box::new(move |name: &str| {
        for d in &dirs {
            let p = path_join(d, &format!("{}.tla", name));
            if host.exists(&p) {
                if let Ok(bytes) = host.read_file(&p) {
                    parsed.borrow_mut().push(p);
                    return Some(String::from_utf8_lossy(&bytes).into_owned());
                }
            }
        }
        crate::bundled::BUNDLED.iter().find(|(n, _)| *n == name).map(|(_, s)| s.to_string())
    })
}

pub fn run_cli(argv: &[String], host: HostRef, library_paths: &[String]) -> i32 {
    // `everystate conform ...`: trace conformance (a lone `conform` is still the spec conform.tla)
    if argv.len() > 1 && argv[0] == "conform" {
        return crate::conform::run_cli(&argv[1..], host, library_paths);
    }
    if argv.first().map(|a| a == "pcal").unwrap_or(false) {
        // `everystate pcal [options] File`: the PlusCal translator
        return crate::pcal::trans::run(&argv[1..], host);
    }
    let mut spec: Option<String> = None;
    let mut config: Option<String> = None;
    let (mut deadlock, mut tool, mut json, mut no_trace) = (true, false, false, false);
    let mut dump: Option<Dump> = None;
    let mut workers: usize = 1;
    let mut sim = crate::simulate::SimArgs::default();
    // the new search of `exact_run`: what the first search found, which it must find again
    let mut exact: Option<Expect> = None;
    let mut i = 0;
    while i < argv.len() {
        let a = argv[i].as_str();
        match a {
            #[cfg(not(target_arch = "wasm32"))]
            REPORT_FLAG => {
                // the process the first search execs: it runs the new search and prints a report
                let mut rest = argv[..i].to_vec();
                rest.extend(argv.iter().skip(i + 2).cloned());
                return exact_report(argv.get(i + 1).map_or("", |f| f.as_str()), &rest, library_paths);
            }
            CHILD_FLAG => {
                i += 1;
                match argv.get(i).and_then(|e| Expect::decode(e)) {
                    Some(e) => exact = Some(e),
                    None => {
                        eprintln!("everystate: a malformed {}.", CHILD_FLAG);
                        return 1;
                    }
                }
            }
            "-workers" => {
                i += 1;
                workers = match argv.get(i).map(|s| s.as_str()) {
                    Some("auto") => cores(),
                    Some(n) => match n.parse::<usize>() {
                        Ok(n) if n >= 1 => n,
                        Ok(_) => {
                            host.print("Error: Error: at least one worker required.\n");
                            return 1;
                        }
                        Err(_) => {
                            host.print(&format!("Error: Error: worker number or 'auto' required. But encountered {}\n", n));
                            return 1;
                        }
                    },
                    None => {
                        host.print("Error: Error: expect an integer or 'auto' for -workers option.\n");
                        return 1;
                    }
                };
            }
            "-config" => {
                i += 1;
                config = argv.get(i).cloned();
            }
            #[cfg(not(target_arch = "wasm32"))]
            "-frontier-mb" => {
                i += 1;
                match argv.get(i).and_then(|n| n.parse::<usize>().ok()) {
                    Some(mb) => crate::queue::BUDGET.store(mb.saturating_mul(1 << 20), std::sync::atomic::Ordering::Relaxed),
                    None => {
                        host.print("Error: Error: expect a number of megabytes for -frontier-mb option.\n");
                        return 1;
                    }
                }
            }
            "-deadlock" => deadlock = false,
            "-no-trace" => no_trace = true,
            "-cdot" | "-Dtlc2.tool.impl.Tool.cdot=true" => crate::eval::CDOT.store(true, std::sync::atomic::Ordering::Relaxed),
            "-tool" => tool = true,
            "-json" => json = true,
            "-dump" => {
                i += 1;
                let x = argv.get(i).cloned().unwrap_or_default();
                if x == "dot" || x.starts_with("dot,") {
                    i += 1;
                    dump = Some(Dump { file: argv.get(i).cloned().unwrap_or_default(), dot: true, opts: x.to_lowercase() });
                } else {
                    dump = Some(Dump { file: x, dot: false, opts: String::new() });
                }
            }
            "-dumpTrace" | "-loadTrace" => i += 2,
            "-simulate" | "-generate" | "-depth" | "-seed" | "-aril" => {
                if let Err(e) = sim.parse(argv, &mut i) {
                    host.print(&format!("{}\n", e));
                    return 1;
                }
            }
            "-h" | "-help" | "--help" => {
                host.print(USAGE);
                host.print(crate::pcal::USAGE);
                return 0;
            }
            "-version" | "--version" => {
                host.print(&format!("everystate {}\n", VERSION));
                return 0;
            }
            _ if arity1(a) => i += 1,
            _ if a.starts_with('-') => {}
            _ => {
                if let Some(s) = &spec {
                    host.print(&format!("Error: more than one input files: {} and {}\n", s, a));
                    return 1;
                }
                spec = Some(a.to_string());
            }
        }
        i += 1;
    }
    let spec = match spec {
        Some(s) => s,
        None => {
            host.print(&format!("Error: Missing input TLA+ module.\n{}", USAGE));
            return 1;
        }
    };
    let spec_path = if spec.ends_with(".tla") { spec.clone() } else { format!("{}.tla", spec) };
    let cwd = host.cwd();
    let dir = dirname(&path_resolve(&cwd, &spec_path));
    let root_name = basename(&spec_path, ".tla").to_string();
    let mut cfg_path = config.clone().unwrap_or_else(|| format!("{}.cfg", root_name));
    if !cfg_path.ends_with(".cfg") && !host.exists(&cfg_path) && !host.exists(&path_join(&dir, &cfg_path)) {
        cfg_path.push_str(".cfg");
    }
    if !host.exists(&cfg_path) || config.is_none() {
        let in_dir = path_join(&dir, &cfg_path);
        if host.exists(&in_dir) {
            cfg_path = in_dir;
        }
    }
    if exact.is_some() {
        // every state held as a value, from the start, on one thread, as everystate 0.4.1 holds them
        KEEP_ALL.store(true, std::sync::atomic::Ordering::Relaxed);
        #[cfg(not(target_arch = "wasm32"))]
        crate::queue::BUDGET.store(crate::queue::UNLIMITED, std::sync::atomic::Ordering::Relaxed);
        workers = 1;
    }
    #[cfg(not(target_arch = "wasm32"))]
    crate::queue::NO_TRACE.store(no_trace, std::sync::atomic::Ordering::Relaxed);
    // the new search prints only its report: the first search printed the rest
    let out = host.clone();
    let gate = exact.as_ref().map(|_| Rc::new(crate::host::Gate { inner: host.clone(), open: std::cell::Cell::new(false) }));
    let host: HostRef = match &gate {
        Some(g) => g.clone(),
        None => host,
    };
    let rep = Reporter { tool, host: host.clone(), init_label: RefCell::new(None) };
    let t0 = exact.as_ref().map_or_else(|| host.now_ms(), |e| e.t0);
    let parsed: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(vec![]));
    let mut libs = vec![dir.clone()];
    libs.extend(library_paths.iter().cloned());
    let resolve = file_resolver(host.clone(), libs, parsed.clone());
    // -workers N: the worker threads build their own copy of the model from what is read here
    // (simulation runs on one thread, whatever the number of workers asked for)
    let sim = sim.options(json, host.now_ms());
    let workers = if cfg!(target_arch = "wasm32") || sim.is_some() { 1 } else { workers };
    crate::eval::WORKERS.store(workers, std::sync::atomic::Ordering::Relaxed);
    // what was read: the worker threads build their own copy of the model from it, and the new search of
    // `exact_run` checks that it reads the same
    let sources: Rc<RefCell<Vec<(String, String)>>> = Rc::new(RefCell::new(vec![]));
    let cfg_text: RefCell<String> = RefCell::new(String::new());
    let resolve: SourceResolver = {
        let sources = sources.clone();
        Box::new(move |name: &str| {
            let text = resolve(name);
            if let Some(t) = &text {
                sources.borrow_mut().push((name.to_string(), t.clone()));
            }
            text
        })
    };
    if !json {
        rep.msg(2262, 0, &format!("TLC2 Version 2.19 of 08 August 2024 (everystate {})", VERSION));
        match &sim {
            Some(o) => rep.msg(2188, 0, &format!("Running Random Simulation with seed {} with 1 worker on 1 cores with 0MB heap and 0MB offheap memory (everystate {}, Rust).", o.seed, VERSION)),
            None => rep.msg(
                2187,
                0,
                &format!(
                    "Running breadth-first search Model-Checking with fp 0 and seed 0 with {} with 0MB heap and 0MB offheap memory (everystate {}, Rust, HashFPSet, MemStateQueue).",
                    if workers > 1 { format!("{} workers on {} cores", workers, cores()) } else { "1 worker on 1 cores".to_string() },
                    VERSION
                ),
            ),
        }
    }
    let setup: R<Model> = (|| {
        if !host.exists(&cfg_path) {
            return err("config", format!("TLC encountered the following error reading the configuration file {}:\nFile not found.", cfg_path));
        }
        let text = String::from_utf8_lossy(&host.read_file(&cfg_path).unwrap_or_default()).into_owned();
        let cfg = parse_config(&text)?;
        *cfg_text.borrow_mut() = text;
        if !json && tool {
            rep.msg(2220, 0, "Starting SANY...");
        }
        let m = build_model(&root_name, resolve, &cfg, host.clone());
        if !json {
            // like SANY, say so when a PlusCal algorithm or its translation changed since it was translated
            let pcal = crate::pcal::trans::check_translations(&host, &parsed.borrow(), &root_name);
            for (i, p) in parsed.borrow().iter().enumerate() {
                rep.plain(&format!("Parsing file {}", p));
                host.print(&pcal.after_file[i]);
            }
            // (SANY gets as far as the warnings only if every module could be read and parsed)
            if !matches!(&m, Err(e) if matches!(&**e, Fail::Tla(t) if t.kind == "parse" || t.msg.starts_with("Cannot find source file"))) {
                host.print(&pcal.warnings);
            }
        }
        let m = m?;
        if !json {
            for name in &m.loader.load_order {
                rep.plain(&format!("Semantic processing of module {}", name));
            }
            if tool {
                rep.msg(2219, 0, "SANY finished.");
            }
        }
        Ok(m)
    })();
    // the new search ends by saying whether it printed its report (`exact_report_run`)
    let give_up = |why: &str| -> i32 {
        out.print(&trailer(exact.as_ref().map_or(0, |e| e.nonce), Err(why)));
        1
    };
    let changed = "the specification changed while it was checked";
    let model = match setup {
        Ok(m) => m,
        Err(_) if exact.is_some() => return give_up(changed),
        Err(e) => {
            if json {
                let (o, code) = setup_error_json(&e);
                host.print(&format!("{}\n", o));
                return code;
            }
            return match &*e {
                Fail::Tla(t) if t.kind == "config" => {
                    rep.msg(1000, 1, &t.msg);
                    finish(&rep, t0, json, 151)
                }
                Fail::Tla(t) => {
                    rep.plain(&t.msg);
                    rep.msg(3002, 1, "Parsing or semantic analysis failed.");
                    finish(&rep, t0, json, 150)
                }
                _ => {
                    rep.msg(1000, 1, "internal error during setup");
                    finish(&rep, t0, json, 255)
                }
            };
        }
    };
    if !json {
        rep.msg(2185, 0, &format!("Starting... ({})", rep.now()));
    }
    if let Some(o) = &sim {
        let code = crate::simulate::run_cli(&rep, &model, o, deadlock, json, t0);
        return if json { code } else { finish(&rep, t0, json, code) };
    }
    let read = source_hash(&cfg_text.borrow(), &sources.borrow());
    if exact.as_ref().is_some_and(|e| e.hash != read) {
        return give_up(changed);
    }
    let mut events = CliEvents { rep: &rep, json, first: true, live: false };
    let par = par_config(workers, &root_name, cfg_text.take(), sources.take());
    let (mut res, checker) = model_check(&model, CheckOptions { check_deadlock: deadlock && model.check_deadlock, record_graph: dump.is_some(), par }, &mut events);
    let first = events.first;
    if let Some(d) = &dump {
        if let Err(e) = write_dump(&model, &checker, d, &host) {
            rep.msg(1000, 1, &format!("Failed to write the state dump: {}", e));
        }
    }
    if let (Some(g), Some(e)) = (&gate, &exact) {
        // the new search's report follows the first search's output: only for what that search found
        if Found::of(&res, &events) != e.found {
            return give_up("a new search with one worker does not find the same violation");
        }
        g.open.set(true);
        let code = report_result(&rep, &model, &res, t0, json, first);
        out.print(&trailer(e.nonce, Ok(code)));
        return code;
    }
    // -no-trace: the verdict and the counts the search found, without the behaviour (an initial state the
    // verdict names is still printed within it)
    if no_trace && !trace_is_subject(&res) {
        res.trace = None;
        res.loop_to = None;
        res.trace_dropped = false;
    }
    // A behaviour is printed from the states the search found (held, or read back from the archive), as
    // 0.4.1 printed it with as many workers. Only one some of whose states were dropped is printed from a
    // new search, which prints what one worker prints.
    if res.trace_dropped {
        let held = res.trace.is_some();
        let why = if crate::intern::unrepeatable() {
            "the search ran a command, wrote a file or read the clock, which a second search would do again".to_string()
        } else {
            // what is printed if the new search cannot print the behaviour: this report without it, which
            // evaluates nothing of the specification (an ALIAS, a state's values)
            let trace = res.trace.take();
            let kept = Rc::new(crate::host::Capture { inner: host.clone(), text: RefCell::new(String::new()) });
            let krep = Reporter { tool, host: kept.clone(), init_label: RefCell::new(rep.init_label.borrow().clone()) };
            let code = report_result(&krep, &model, &res, t0, json, first);
            res.trace = trace;
            // EVERYSTATE_TRACE_TIMEOUT (seconds), else a generous bound on a search like the first one
            let limit = std::env::var("EVERYSTATE_TRACE_TIMEOUT").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(60.0 + 3.0 * (host.now_ms() - t0) / 1000.0 * workers as f64);
            let nonce = (host.now_ms() * 1000.0) as u64 ^ ((std::process::id() as u64) << 40);
            let expect = Expect { hash: read, t0, nonce, found: Found::of(&res, &events) };
            exact_run(argv, library_paths, limit, code, &expect, kept.text.take())
        };
        if !held {
            eprintln!("everystate: the behavior is not printed: {}.", why);
        }
    }
    report_result(&rep, &model, &res, t0, json, first)
}

/// Prints TLC's last line, with the time since `t0`; the exit status.
fn finish(rep: &Reporter, t0: f64, json: bool, code: i32) -> i32 {
    let pad = |n: i64| format!("{:02}", n);
    let ms = (rep.host.now_ms() - t0).max(0.0) as i64;
    let s = ms / 1000;
    let dur = if rep.tool {
        format!("{}ms", ms)
    } else if s < 60 {
        format!("{}s", pad(s))
    } else if s < 3600 {
        format!("{}min {}s", pad(s / 60), pad(s % 60))
    } else {
        format!("{}h {}min", pad(s / 3600), pad((s % 3600) / 60))
    };
    if !json {
        rep.msg(2186, 0, &format!("Finished in {} at ({})", dur, rep.now()));
    }
    code
}

/// Prints the result of a search, from the line after the search's own output; the exit status.
fn report_result(rep: &Reporter, model: &Model, res: &CheckResult, t0: f64, json: bool, first: bool) -> i32 {
    let host = &rep.host;
    if json {
        host.print(&format!("{}\n", result_json(model, res, false)));
        return exit_code(res.status);
    }
    if first {
        rep.msg(2189, 0, "Computing initial states...");
    }
    report(rep, model, res, t0);
    finish(
        rep,
        t0,
        json,
        if res.call_stack.is_some() {
            75
        } else if res.code == Some(2111) {
            76
        } else {
            exit_code(res.status)
        },
    )
}

/// ALIAS: the text TLC prints for a trace state when the configuration names an alias
/// (Tool.evalAlias and RecordValue.PrintTLCState).  `Ok(None)`: print the plain state.
/// `Err`: formatting threw, with the Java exception class and message.
fn alias_text(model: &Model, cur: &StateRef, nxt: &StateRef) -> Result<Option<String>, (String, String)> {
    let p = match &model.alias {
        Some(p) => p,
        None => return Ok(None),
    };
    let ev = crate::eval::ev();
    ev.set_state(cur, Some(nxt));
    ev.init_mode.set(false);
    ev.prime_depth.set(0);
    ev.call_depth.set(0);
    ev.n_assigned.set(0);
    let mut fields: Vec<(String, crate::value::Value)> = vec![];
    match ev.eval(p.e, &p.ctx) {
        Ok(crate::value::Value::Record(r)) => {
            // TLC prints the fields in the order of the record constructor, not sorted
            let mut order: Vec<StrId> = vec![];
            if let Some(Sym::Def(d)) = model.root.syms.get(name(&p.name)) {
                if let Some(b) = d.body.get() {
                    if let crate::ast::E::Rec(fs, _) = &b.e {
                        order = fs.iter().map(|f| f.0).collect();
                    }
                }
            }
            for id in order.iter().chain(r.names.iter()) {
                let k = str_of(*id).to_string();
                if fields.iter().any(|f| f.0 == k) {
                    continue;
                }
                if let Some(v) = r.get(*id) {
                    fields.push((k, v.clone()));
                }
            }
        }
        Ok(_) => return Ok(None),
        Err(e) => match *e {
            crate::intern::Fail::Tla(t) => {
                for (i, v) in model.vars.iter().enumerate() {
                    fields.push((v.name.to_string(), cur.get(i)));
                }
                fields.push(("_ALIASEvalError".into(), crate::value::Value::Str(str_id(&t.msg))));
            }
            _ => return Ok(None),
        },
    }
    let fi = fields.iter().position(|f| f.0 == "_format");
    let format = match fi {
        Some(i) => match &fields[i].1 {
            crate::value::Value::Str(s) => str_of(*s).to_string(),
            _ => return Err(("java.lang.ClassCastException".into(), "the _format field of an ALIAS must be a string".into())),
        },
        None => (if fields.len() == 1 { "%s = %s\n" } else { "/\\ %s = %s\n" }).to_string(),
    };
    let mut out = String::new();
    for (i, (k, v)) in fields.iter().enumerate() {
        if Some(i) == fi {
            continue;
        }
        match crate::community::java_format(&format, &[k.clone(), ppr(&fmt(v))]) {
            Ok(t) => out += &t,
            Err(_) => {
                // a conversion other than %s applied to a string argument
                let c: Vec<char> = format.chars().collect();
                let mut j = 0;
                while j < c.len() {
                    if c[j] == '%' {
                        j += 1;
                        while j < c.len() && !c[j].is_ascii_alphabetic() && c[j] != '%' {
                            j += 1;
                        }
                        if j < c.len() && !"sSn%".contains(c[j]) {
                            return Err(("java.util.IllegalFormatConversionException".into(), format!("{} != java.lang.String", c[j])));
                        }
                    }
                    j += 1;
                }
                return Err(("java.util.MissingFormatArgumentException".into(), format!("Format specifier in '{}'", format)));
            }
        }
    }
    Ok(Some(out))
}

/// Whether the trace of `res` is the state its verdict names, which `report` prints within the verdict
/// (an initial state that violates an invariant or a property, or whose evaluation failed), rather than
/// a behaviour after it.
fn trace_is_subject(res: &CheckResult) -> bool {
    match res.status {
        "invariant-init" | "implied-init" => true,
        "ok" | "assumption" | "invariant" | "action-property" | "deadlock" | "liveness" | "incomplete" => false,
        _ => res.code.is_none() && res.trace.as_ref().is_some_and(|t| t.len() == 1 && t[0].id == -1 && t[0].action.is_none()),
    }
}

fn print_trace(rep: &Reporter, model: &Model, res: &CheckResult) {
    if let Some(tr) = &res.trace {
        let init_label = rep.init_label.borrow();
        for (i, t) in tr.iter().enumerate() {
            let label = match (&*init_label, i) {
                (Some(l), 0) => l.clone(),
                _ => action_label(if i == 0 { None } else { t.action.map(|a| &model.actions[a]) }),
            };
            // the successor used for primed variables in an ALIAS: the next trace state, the state the
            // lasso returns to, or the state itself
            let nxt = match tr.get(i + 1) {
                Some(n) => &n.state,
                None => match res.loop_to {
                    Some(l) if l >= 0 && (l as usize) < tr.len() => &tr[l as usize].state,
                    _ => &t.state,
                },
            };
            let text = match alias_text(model, &t.state, nxt) {
                Ok(Some(x)) => x,
                Ok(None) => state_text(model, &t.state),
                Err((class, m)) => {
                    rep.msg(
                        1000,
                        1,
                        &format!("TLC threw an unexpected exception.\nThis was probably caused by an error in the spec or model.\nSee the User Output or TLC Console for clues to what happened.\nThe exception was a {}\n: {}", class, m),
                    );
                    return;
                }
            };
            rep.msg(2217, 4, &format!("{}: {}\n{}", i + 1, label, text));
        }
    }
}

fn exp1(p: f64) -> String {
    // Number.prototype.toExponential(1), with Java's exponent format
    if p == 0.0 {
        return "0.0".into();
    }
    let s = format!("{:.1e}", p);
    s.replace('e', "E")
}

pub(crate) fn report(rep: &Reporter, model: &Model, res: &CheckResult, t0: f64) {
    let progress_line = || {
        let mins = ((rep.host.now_ms() - t0) / 60000.0).max(1e-6);
        rep.msg(
            2200,
            0,
            &format!(
                "Progress({}) at {}: {} states generated ({} s/min), {} distinct states found ({} ds/min), {} states left on queue.",
                res.depth,
                rep.now(),
                commas(res.generated as f64),
                commas(res.generated as f64 / mins),
                commas(res.distinct as f64),
                commas(res.distinct as f64 / mins),
                commas(res.queue as f64)
            ),
        );
    };
    let summary = || {
        if rep.tool {
            progress_line();
        }
        rep.msg(2199, 0, &format!("{} states generated, {} distinct states found, {} states left on queue.", res.generated, res.distinct, res.queue));
        rep.msg(2194, 0, &format!("The depth of the complete state graph search is {}.", res.depth));
        if let Some(o) = &res.outdegree {
            if res.status == "ok" || rep.tool {
                rep.msg(
                    2268,
                    0,
                    &format!("The average outdegree of the complete state graph is {} (minimum is {}, the maximum {} and the 95th percentile is {}).", o.avg, o.min, o.max, o.p95),
                );
            }
        }
    };
    let first_state = || res.trace.as_ref().map(|t| state_text(model, &t[0].state)).unwrap_or_default();
    let name = res.name.as_deref().unwrap_or("undefined");
    match res.status {
        "ok" => {
            let p = res.distinct as f64 * ((res.generated as f64 - res.distinct as f64) / 18446744073709551616.0);
            rep.msg(
                2193,
                0,
                &format!(
                    "Model checking completed. No error has been found.\n  Estimates of the probability that TLC did not check all reachable states\n  because two distinct states had the same fingerprint:\n  calculated (optimistic):  val = {}",
                    exp1(p)
                ),
            );
            summary();
            return;
        }
        "assumption" => {
            rep.msg(2104, 1, res.message.as_deref().unwrap_or(""));
            return;
        }
        "invariant-init" => {
            rep.msg(2107, 1, &format!("Invariant {} is violated by the initial state:\n{}", name, first_state()));
            return;
        }
        "implied-init" => {
            rep.msg(2108, 1, &format!("Property {} is violated by the initial state:\n{}", name, first_state()));
            return;
        }
        "invariant" => rep.msg(2110, 1, &format!("Invariant {} is violated.", name)),
        "action-property" => rep.msg(2112, 1, &format!("Action property {} is violated.", name)),
        "deadlock" => rep.msg(2114, 1, "Deadlock reached."),
        "liveness" => {
            rep.msg(2116, 1, "Temporal properties were violated.\n");
            // (the report of a violation whose behaviour is not printed: the verdict and the counts)
            if let Some(tr) = &res.trace {
                rep.msg(2264, 1, "The following behavior constitutes a counter-example:\n");
                print_trace(rep, model, res);
                let la = action_label(res.loop_action.map(|a| &model.actions[a]));
                match res.loop_to {
                    Some(l) if l >= 0 => {
                        if rep.tool {
                            rep.msg(2122, 4, &format!("{}: Back to state: {}\n", l + 1, la));
                        } else {
                            rep.host.print(&format!("Back to state {}: {}\n\n", l + 1, la));
                        }
                    }
                    _ => rep.msg(2218, 4, &format!("{}: Stuttering", tr.len() + 1)),
                }
            }
            if rep.init_label.borrow().is_some() {
                return; // simulation prints its own statistics
            }
            rep.msg(2267, 0, &format!("Finished checking temporal properties in 00s at {}", rep.now()));
            if rep.tool {
                progress_line();
            }
            rep.msg(2199, 0, &format!("{} states generated, {} distinct states found, {} states left on queue.", res.generated, res.distinct, res.queue));
            return;
        }
        "incomplete" => rep.msg(2109, 1, &format!("{}\n", res.message.as_deref().unwrap_or(""))),
        _ => {
            let m = res.message.as_deref().unwrap_or("unknown error");
            if let Some(code) = res.code {
                rep.msg(code, 1, m);
            } else {
                if let Some(tr) = res.trace.as_ref().filter(|_| trace_is_subject(res)) {
                    rep.msg(2102, 1, &format!("{}\nWhile working on the initial state:\n{}", m, state_text(model, &tr[0].state)));
                    if res.print_summary {
                        summary();
                    }
                    return;
                }
                rep.msg(
                    1000,
                    1,
                    &format!("TLC threw an unexpected exception.\nThis was probably caused by an error in the spec or model.\nSee the User Output or TLC Console for clues to what happened.\nThe exception was a java.lang.RuntimeException\n: {}", m),
                );
            }
        }
    }
    if res.trace.as_ref().map_or(false, |t| !t.is_empty()) {
        rep.msg(2121, 1, "The behavior up to this point is:");
        print_trace(rep, model, res);
    }
    if let Some(cs) = &res.call_stack {
        rep.msg(2103, 1, &format!("The error occurred when TLC was evaluating the nested\nexpressions at the following positions:\n{}", cs));
    }
    if res.print_summary {
        summary();
    }
}

fn write_dump(model: &Model, checker: &Checker, dump: &Dump, host: &HostRef) -> Result<(), String> {
    let states: Vec<StateRef> = (0..checker.count()).map(|i| checker.state_at(i)).collect();
    if !dump.dot {
        let mut out = String::new();
        for (i, s) in states.iter().enumerate() {
            out += &format!("State {}:\n{}\n", i + 1, state_text(model, s));
        }
        let file = if dump.file.ends_with(".dump") { dump.file.clone() } else { format!("{}.dump", dump.file) };
        return host.write_file(&file, out.as_bytes());
    }
    let labels = dump.opts.contains("actionlabels");
    let esc = |s: &str| -> String { s.replace('\\', "\\\\").replace('"', "\\\"").trim().replace('\n', "\\n") };
    let mut ids: Vec<String> = Vec::with_capacity(states.len());
    for s in &states {
        ids.push((crate::tshash::fingerprint(checker, s).map_err(|_| "cannot fingerprint a state".to_string())?).to_string());
    }
    let mut lines: Vec<String> = vec!["strict digraph DiskGraph {".into(), "nodesep=0.35;".into(), "subgraph cluster_graph {".into(), "color=\"white\";".into()];
    // ranks: level -> state ids in insertion order
    let mut ranks: Vec<(u32, Vec<usize>)> = vec![];
    let mut rank = |i: usize, ranks: &mut Vec<(u32, Vec<usize>)>| {
        let l = checker.level_of(i);
        match ranks.iter_mut().find(|r| r.0 == l) {
            Some(r) => {
                if !r.1.contains(&i) {
                    r.1.push(i);
                }
            }
            None => ranks.push((l, vec![i])),
        }
    };
    let mut written = vec![false; states.len()];
    for &i in &checker.inits {
        let i = i as usize;
        lines.push(format!("{} [label=\"{}\",style = filled]", ids[i], esc(&state_text(model, &states[i]))));
        written[i] = true;
        rank(i, &mut ranks);
    }
    for s in 0..states.len() {
        let empty: Vec<u32> = vec![];
        let (su, sa) = (checker.succ.get(s).unwrap_or(&empty), checker.succ_act.get(s).unwrap_or(&empty));
        for j in 0..su.len() {
            let t = su[j] as usize;
            let a = &model.actions[sa[j] as usize];
            lines.push(format!("{} -> {} [label=\"{}\",color=\"black\",fontcolor=\"black\"];", ids[s], ids[t], if labels { esc(&a.name) } else { String::new() }));
            rank(s, &mut ranks);
            if !written[t] {
                written[t] = true;
                lines.push(format!("{} [label=\"{}\"];", ids[t], esc(&state_text(model, &states[t]))));
            }
        }
    }
    ranks.sort_by_key(|r| r.0);
    for (_, set) in &ranks {
        lines.push(format!("{{rank = same; {}}}", set.iter().map(|i| format!("{};", ids[*i])).collect::<String>()));
    }
    lines.push("}".into());
    lines.push("}".into());
    let file = if dump.file.ends_with(".dot") { dump.file.clone() } else { format!("{}.dot", dump.file) };
    host.write_file(&file, (lines.join("\n") + "\n").as_bytes())
}

/// Emulates `java ... tla2sany.xml.XMLExporter [-o] [-I dir] SPEC`: a minimal XML description of the
/// root module (variables, definitions and their levels), enough for tools that only need the symbol table.
pub fn run_xml_exporter(argv: &[String], host: HostRef, library_paths: &[String], quiet: bool) -> i32 {
    let mut spec: Option<String> = None;
    let mut libs: Vec<String> = vec![];
    let mut i = 0;
    while i < argv.len() {
        if argv[i] == "-I" {
            i += 1;
            if let Some(d) = argv.get(i) {
                libs.push(d.clone());
            }
        } else if !argv[i].starts_with('-') {
            spec = Some(argv[i].clone());
        }
        i += 1;
    }
    let out = |s: &str| {
        if !quiet {
            host.print(s);
        }
    };
    let spec = match spec {
        Some(s) => s,
        None => {
            out("Usage: XMLExporter [-o] [-I dir] SPEC\n");
            return 1;
        }
    };
    let spec_path = if spec.ends_with(".tla") { spec.clone() } else { format!("{}.tla", spec) };
    let dir = dirname(&path_resolve(&host.cwd(), &spec_path));
    let root_name = basename(&spec_path, ".tla").to_string();
    let mut dirs = vec![dir];
    dirs.extend(libs);
    dirs.extend(library_paths.iter().cloned());
    let resolve = file_resolver(host.clone(), dirs, Rc::new(RefCell::new(vec![])));
    let mut loader = Loader::new(resolve, build_stdlib());
    loader.globals = global_defs();
    match loader.load(name(&root_name), None) {
        Ok(root) => {
            let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            let mut uid = 1;
            let mut entries = String::new();
            let mut refs = String::new();
            for v in &root.vars {
                uid += 1;
                refs += &format!("<OpDeclNodeRef><UID>{}</UID></OpDeclNodeRef>", uid);
                entries += &format!("<entry><UID>{}</UID><OpDeclNode><uniquename>{}</uniquename><level>1</level><arity>0</arity><kind>3</kind></OpDeclNode></entry>", uid, esc(&v.name.to_string()));
            }
            for c in &root.consts {
                uid += 1;
                refs += &format!("<OpDeclNodeRef><UID>{}</UID></OpDeclNodeRef>", uid);
                entries += &format!("<entry><UID>{}</UID><OpDeclNode><uniquename>{}</uniquename><level>0</level><arity>{}</arity><kind>2</kind></OpDeclNode></entry>", uid, esc(&c.name.to_string()), c.arity);
            }
            for (nm, sym) in &root.syms.items {
                if let Sym::Def(d) = sym {
                    if d.builtin.get().is_some() {
                        continue;
                    }
                    uid += 1;
                    refs += &format!("<UserDefinedOpKindRef><UID>{}</UID></UserDefinedOpKindRef>", uid);
                    entries += &format!(
                        "<entry><UID>{}</UID><UserDefinedOpKind><uniquename>{}</uniquename><level>{}</level><arity>{}</arity></UserDefinedOpKind></entry>",
                        uid,
                        esc(&nm.to_string()),
                        def_level(d),
                        d.params.len()
                    );
                }
            }
            out(&format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<modules><RootModule>{}</RootModule><context><entry><UID>1</UID><ModuleNode><uniquename>{}</uniquename>{}</ModuleNode></entry>{}</context></modules>\n",
                esc(&root_name),
                esc(&root_name),
                refs,
                entries
            ));
            0
        }
        Err(e) => {
            let msg = match &*e {
                Fail::Tla(t) => t.msg.clone(),
                _ => "error".to_string(),
            };
            out(&format!("{}\n*** Errors: 1\n", msg));
            1
        }
    }
}

/// Emulates the `java` command line of the TLA+ tools, so that scripts which shell out to
/// `java -cp tla2tools.jar tlc2.TLC ...` can run on everystate unchanged.
pub fn run_java_shim(argv: &[String], host: HostRef) -> i32 {
    let mut libs: Vec<String> = vec![];
    let mut i = 0;
    while i < argv.len() {
        let a = &argv[i];
        if let Some(l) = a.strip_prefix("-DTLA-Library=") {
            libs.extend(l.split([':', ';']).filter(|x| !x.is_empty()).map(|x| x.to_string()));
        } else if a == "-Dtlc2.tool.impl.Tool.cdot=true" {
            crate::eval::CDOT.store(true, std::sync::atomic::Ordering::Relaxed);
        } else if a == "-cp" || a == "-classpath" || a == "-jar" {
            i += 1;
        } else if !a.starts_with('-') {
            break;
        }
        i += 1;
    }
    let main = argv.get(i).map(|s| s.as_str());
    let rest: &[String] = if i + 1 <= argv.len() { &argv[(i + 1).min(argv.len())..] } else { &[] };
    match main {
        Some("tlc2.TLC") => run_cli(rest, host, &libs),
        Some("tla2sany.xml.XMLExporter") => run_xml_exporter(rest, host, &libs, false),
        Some("tla2sany.SANY") => run_xml_exporter(rest, host, &libs, true),
        Some("pcal.trans") => crate::pcal::trans::run(rest, host),
        _ => {
            host.print(&format!("everystate java shim: unsupported main class {}\n", main.unwrap_or("(none)")));
            1
        }
    }
}
