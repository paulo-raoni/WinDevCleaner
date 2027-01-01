//! Orchestrates the budget check and writes the report.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};
use wdc_testkit::{measure, Measurement};

use crate::compare::{self, AppRun, Verdict};
use crate::fixture::{self, Expected, Fixture};
use crate::parallel;

const MIB: u64 = 1024 * 1024;

/// Budgets of plan section 6.4.
const WARM_MS: f64 = 2_000.0;
const COLD_MS: f64 = 15_000.0;
const PRIVATE_BYTES: u64 = 40 * MIB;
const STARTUP_MS: f64 = 50.0;
const WDC_EXE_BYTES: u64 = 15 * MIB;
const APP_MEMORY_BYTES: u64 = 80 * MIB;
/// "About 0%": at most 0.5% of one core while idle.
const APP_IDLE_CPU_PERCENT: f64 = 0.5;

struct Args {
    wdc: PathBuf,
    app: PathBuf,
    vhd: PathBuf,
    letter: char,
    out: PathBuf,
    build_seconds: Option<f64>,
    /// An earlier version's app, to compare the CPU used during a scan with.
    app_before: Option<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut a = std::env::args().skip(1);
    let (mut wdc, mut app, mut vhd, mut letter, mut out, mut build) = (None, None, None, 'W', None, None);
    let mut app_before = None;
    while let Some(k) = a.next() {
        let v = a.next().ok_or(format!("{k} needs a value"))?;
        match k.as_str() {
            "--wdc" => wdc = Some(PathBuf::from(v)),
            "--app" => app = Some(PathBuf::from(v)),
            "--vhd" => vhd = Some(PathBuf::from(v)),
            "--letter" => letter = v.chars().next().ok_or("bad letter")?,
            "--out" => out = Some(PathBuf::from(v)),
            "--build-seconds" => build = v.parse().ok(),
            "--app-before" => app_before = Some(PathBuf::from(v)),
            _ => return Err(format!("unknown option {k}")),
        }
    }
    Ok(Args {
        wdc: wdc.ok_or("--wdc is required")?,
        app: app.ok_or("--app is required")?,
        vhd: vhd.ok_or("--vhd is required")?,
        letter,
        out: out.ok_or("--out is required")?,
        build_seconds: build,
        app_before,
    })
}

fn diskpart(script: &str) -> Result<String, String> {
    let file = std::env::temp_dir().join(format!("wdc-diskpart-{}.txt", std::process::id()));
    std::fs::write(&file, script).map_err(|e| e.to_string())?;
    let out = Command::new("diskpart").arg("/s").arg(&file).output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        Ok(text)
    } else {
        Err(text)
    }
}

fn create_vhd(vhd: &Path, letter: char) -> Result<(), String> {
    if vhd.exists() {
        let _ = diskpart(&format!("select vdisk file=\"{}\"\ndetach vdisk noerr\n", vhd.display()));
        std::fs::remove_file(vhd).map_err(|e| e.to_string())?;
    }
    diskpart(&format!(
        "create vdisk file=\"{}\" maximum=4096 type=expandable\nselect vdisk file=\"{}\"\nattach vdisk\n\
         create partition primary\nformat fs=ntfs quick label=WDCBENCH\nassign letter={letter}\n",
        vhd.display(),
        vhd.display()
    ))?;
    wait_for_volume(letter, true)
}

fn wait_for_volume(letter: char, present: bool) -> Result<(), String> {
    let root = PathBuf::from(format!("{letter}:\\"));
    for _ in 0..100 {
        if root.exists() == present {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(format!("volume {letter}: did not {}", if present { "appear" } else { "go away" }))
}

/// Detach and re-attach: the volume is dismounted, so its file system cache is gone.
fn cold_cycle(vhd: &Path, letter: char) -> Result<(), String> {
    diskpart(&format!("select vdisk file=\"{}\"\ndetach vdisk\n", vhd.display()))?;
    wait_for_volume(letter, false)?;
    diskpart(&format!("select vdisk file=\"{}\"\nattach vdisk\n", vhd.display()))?;
    if wait_for_volume(letter, true).is_ok() {
        return Ok(());
    }
    // The mount manager did not give the letter back: assign it to the VHDX's partition.
    let script = format!(
        "$p = Get-DiskImage -ImagePath '{}' | Get-Disk | Get-Partition | Where-Object {{ $_.Type -ne 'Reserved' }} | Select-Object -First 1; \
         Set-Partition -InputObject $p -NewDriveLetter {letter}",
        vhd.display()
    );
    let out = Command::new("powershell").args(["-NoProfile", "-Command", &script]).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    wait_for_volume(letter, true)
}

#[derive(Serialize)]
struct Run {
    kind: &'static str,
    measurement: Measurement,
    totals: Value,
    self_reported: Value,
    matches_expected: bool,
    mismatches: Vec<String>,
}

fn compare(totals: &Value, e: &Expected) -> Vec<String> {
    let want = serde_json::to_value(e).unwrap();
    let mut out = Vec::new();
    for (k, v) in want.as_object().unwrap() {
        if totals.get(k) != Some(v) {
            out.push(format!("{k}: scanner {} expected {v}", totals.get(k).cloned().unwrap_or(Value::Null)));
        }
    }
    out
}

fn scan_once(args: &Args, root: &Path, data: &Path, kind: &'static str, e: &Expected) -> Run {
    scan_once_jobs(args, root, data, kind, e, 1)
}

/// One scan by the real `wdc.exe`, with `--jobs` workers, checked against the fixture's totals.
fn scan_once_jobs(args: &Args, root: &Path, data: &Path, kind: &'static str, e: &Expected, jobs: usize) -> Run {
    let mut cmd = Command::new(&args.wdc);
    cmd.arg("scan")
        .arg(root)
        .args(["--json", "--top", "50", "--jobs"])
        .arg(jobs.to_string())
        .env("WDC_DATA_DIR", data);
    let m = measure(&mut cmd);
    let v: Value = serde_json::from_str(&m.stdout).unwrap_or(Value::Null);
    let totals = v["totals"].clone();
    let mismatches = compare(&totals, e);
    Run { kind, matches_expected: mismatches.is_empty() && m.exit_code == Some(0), mismatches, totals, self_reported: v["process"].clone(), measurement: m }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() {
        return f64::NAN;
    }
    v[v.len() / 2]
}

#[derive(Serialize, Default)]
struct AppBudget {
    started: bool,
    error: Option<String>,
    seconds_to_listen: f64,
    idle_cpu_percent_of_one_core: f64,
    idle_working_set_bytes: u64,
    idle_private_working_set_bytes: u64,
    idle_private_bytes: u64,
    after_scan_working_set_bytes: u64,
    after_scan_private_working_set_bytes: u64,
    after_scan_private_bytes: u64,
    peak_working_set_bytes: u64,
    peak_private_bytes: u64,
    after_scan_idle_cpu_percent_of_one_core: f64,
    scan_bytes_on_disk: Option<u64>,
}

/// The app and the real `wdc mcp`, over 10 s with the agent inside `wait_for_message`.
#[derive(Serialize, Default)]
struct Waiting {
    error: Option<String>,
    app_cpu_percent_of_one_core: f64,
    app_private_working_set_bytes: u64,
    app_private_bytes: u64,
    mcp_cpu_percent_of_one_core: f64,
}

fn idle_cpu(h: windows_sys::Win32::Foundation::HANDLE, seconds: u64) -> f64 {
    let c0 = wdc_testkit::cpu_ms(h);
    std::thread::sleep(Duration::from_secs(seconds));
    let c1 = wdc_testkit::cpu_ms(h);
    (c1 - c0) / (seconds as f64 * 1000.0) * 100.0
}

/// The app, started on its own fresh data folder and agent pipe. Stopped when dropped, so it
/// is stopped on an error too.
struct App {
    child: std::process::Child,
    pipe: String,
    /// What `wdc mcp` needs to find this app and nothing else.
    suffix: String,
    seconds_to_listen: f64,
}

impl App {
    fn start(exe: &Path) -> Result<App, String> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static STARTED: AtomicUsize = AtomicUsize::new(0);
        let n = STARTED.fetch_add(1, Ordering::SeqCst);
        let data = wdc_testkit::fresh_dir(&format!("bench-app-data-{n}"));
        let suffix = format!("-bench-{}-{n}", std::process::id());
        let pipe = wdc_core::link::pipe::pipe_name_with_suffix(&suffix).map_err(|e| e.to_string())?;
        let started = Instant::now();
        let child = Command::new(exe)
            .env("WDC_DATA_DIR", &data)
            .env("WDC_PIPE_SUFFIX", &suffix)
            .env("WDC_LANG", "en")
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut app = App { child, pipe, suffix, seconds_to_listen: 0.0 };
        if !wdc_testkit::wait_for_pipe(&app.pipe, Duration::from_secs(60)) {
            return Err(format!("no agent pipe; exit status {:?}", app.child.try_wait()));
        }
        app.seconds_to_listen = started.elapsed().as_secs_f64();
        Ok(app)
    }

    fn handle(&self) -> windows_sys::Win32::Foundation::HANDLE {
        use std::os::windows::io::AsRawHandle;
        self.child.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE
    }

    /// Scans `root` through the agent link, as an agent would. Returns the size on disk the
    /// answer reports and the wall ms of the call.
    fn scan(&self, root: &Path) -> Result<(Option<u64>, f64), String> {
        use wdc_core::link::{pipe, CallOutcome, Client};
        match pipe::connect(&self.pipe) {
            Ok(pipe::Connect::Connected(conn)) => {
                let mut c = Client::handshake(conn, "wdc-bench")?;
                let started = Instant::now();
                let outcome = c.call("scan", json!({ "roots": [root.to_string_lossy()] }));
                let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
                c.bye();
                match outcome {
                    CallOutcome::Ok(v) => Ok((v["totals"]["bytes_on_disk"].as_u64(), wall_ms)),
                    CallOutcome::Failed(e) => Err(format!("scan failed: {e}")),
                    CallOutcome::Gone(e) => Err(format!("scan failed: {e}")),
                }
            }
            Ok(pipe::Connect::NotRunning) => Err("pipe vanished".into()),
            Err(e) => Err(e.to_string()),
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One run of the CPU comparison: start, 5 s, scan, 1 s for the last frame, stop.
fn cpu_run(exe: &Path, root: &Path) -> AppRun {
    let mut run = AppRun::default();
    let mut app = match App::start(exe) {
        Ok(app) => app,
        Err(e) => {
            run.error = Some(e);
            return run;
        }
    };
    std::thread::sleep(Duration::from_secs(5));
    let before = wdc_testkit::cpu_ms(app.handle());
    match app.scan(root) {
        Ok((bytes, wall_ms)) => {
            run.bytes_on_disk = bytes;
            run.wall_ms = Some(wall_ms);
        }
        Err(e) => run.error = Some(e),
    }
    std::thread::sleep(Duration::from_secs(1));
    let after = wdc_testkit::cpu_ms(app.handle());
    if before > 0.0 && after >= before {
        run.cpu_ms = Some(after - before);
    }
    if !matches!(app.child.try_wait(), Ok(None)) {
        run.error.get_or_insert_with(|| "the app exited during the run".into());
    }
    run
}

#[derive(Serialize)]
struct CpuComparison {
    /// The runs of each version, in the order each version ran them.
    now: Vec<AppRun>,
    before: Vec<AppRun>,
    /// Failures of the unmeasured warm-up runs.
    warm_up_errors: Vec<String>,
    verdict: Verdict,
}

/// `compare::RUNS` pairs of runs, alternating which version goes first, after one unmeasured
/// run of each to warm the cache.
fn cpu_comparison(args: &Args, before_exe: &Path, root: &Path, expected_bytes: u64) -> CpuComparison {
    let mut warm_up_errors = Vec::new();
    for (version, exe) in [("1.0.0", before_exe), ("this version", args.app.as_path())] {
        if let Some(e) = cpu_run(exe, root).error {
            eprintln!("warm-up run of {}: {e}", exe.display());
            warm_up_errors.push(format!("{version}: {e}"));
        }
    }
    let (mut now, mut before) = (Vec::new(), Vec::new());
    for pair in 0..compare::RUNS {
        if pair % 2 == 0 {
            now.push(cpu_run(&args.app, root));
            before.push(cpu_run(before_exe, root));
        } else {
            before.push(cpu_run(before_exe, root));
            now.push(cpu_run(&args.app, root));
        }
    }
    let verdict = compare::judge(&now, &before, expected_bytes);
    CpuComparison { now, before, warm_up_errors, verdict }
}

fn app_budget(args: &Args, root: &Path) -> AppBudget {
    let mut b = AppBudget::default();
    let app = match App::start(&args.app) {
        Ok(app) => app,
        Err(e) => {
            b.error = Some(e);
            return b;
        }
    };
    b.started = true;
    b.seconds_to_listen = app.seconds_to_listen;
    let h = app.handle();
    std::thread::sleep(Duration::from_secs(5));
    b.idle_cpu_percent_of_one_core = idle_cpu(h, 10);
    let (ws, _, private, _) = wdc_testkit::memory(h);
    b.idle_working_set_bytes = ws;
    b.idle_private_working_set_bytes = wdc_testkit::private_working_set(h);
    b.idle_private_bytes = private;

    // Load the 200k-file tree into the window through the agent link, as an agent would.
    match app.scan(root) {
        Ok((bytes, _)) => b.scan_bytes_on_disk = bytes,
        Err(e) => b.error = Some(e),
    }
    std::thread::sleep(Duration::from_secs(3));
    let (ws, _, private, _) = wdc_testkit::memory(h);
    b.after_scan_working_set_bytes = ws;
    b.after_scan_private_working_set_bytes = wdc_testkit::private_working_set(h);
    b.after_scan_private_bytes = private;
    b.after_scan_idle_cpu_percent_of_one_core = idle_cpu(h, 10);
    let (_, peak_ws, _, peak_private) = wdc_testkit::memory(h);
    b.peak_working_set_bytes = peak_ws;
    b.peak_private_bytes = peak_private;
    b
}

/// A real `wdc mcp` on its standard input and output. Stopped when dropped.
struct Mcp {
    child: std::process::Child,
    lines: std::sync::mpsc::Receiver<String>,
}

impl Mcp {
    fn start(wdc: &Path, suffix: &str) -> Result<Mcp, String> {
        use std::io::BufRead;
        use std::process::Stdio;
        let mut child = Command::new(wdc)
            .arg("mcp")
            .env("WDC_DATA_DIR", wdc_testkit::fresh_dir("bench-mcp-data"))
            .env("WDC_PIPE_SUFFIX", suffix)
            .env("WDC_LANG", "en")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let out = child.stdout.take().ok_or("no standard output")?;
        let (tx, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Mcp { child, lines })
    }

    fn send(&mut self, message: Value) -> Result<(), String> {
        use std::io::Write;
        let stdin = self.child.stdin.as_mut().ok_or("no standard input")?;
        writeln!(stdin, "{message}").and_then(|()| stdin.flush()).map_err(|e| e.to_string())
    }

    /// The handshake, and the call that waits for the person.
    fn wait_for_message(&mut self) -> Result<(), String> {
        let info = json!({ "name": "wdc-bench", "version": "1" });
        let params = json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": info });
        self.send(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": params }))?;
        let answer = self.lines.recv_timeout(Duration::from_secs(60)).map_err(|e| format!("no answer to initialize: {e}"))?;
        if !answer.contains("this session is attached to it") {
            return Err(format!("not attached to the app: {answer}"));
        }
        self.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
        let call = json!({ "name": "wait_for_message", "arguments": {} });
        self.send(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": call }))
    }

    fn handle(&self) -> windows_sys::Win32::Foundation::HANDLE {
        use std::os::windows::io::AsRawHandle;
        self.child.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn waiting_budget(args: &Args) -> Waiting {
    let mut w = Waiting::default();
    let mut measure = || -> Result<(), String> {
        let app = App::start(&args.app)?;
        std::thread::sleep(Duration::from_secs(5));
        let mut mcp = Mcp::start(&args.wdc, &app.suffix)?;
        mcp.wait_for_message()?;
        // The call reaches the app, and what it changes there is drawn.
        std::thread::sleep(Duration::from_secs(3));
        let (app_before, mcp_before) = (wdc_testkit::cpu_ms(app.handle()), wdc_testkit::cpu_ms(mcp.handle()));
        std::thread::sleep(Duration::from_secs(10));
        let percent = |before: f64, after: f64| (after - before) / 10_000.0 * 100.0;
        w.app_cpu_percent_of_one_core = percent(app_before, wdc_testkit::cpu_ms(app.handle()));
        w.mcp_cpu_percent_of_one_core = percent(mcp_before, wdc_testkit::cpu_ms(mcp.handle()));
        w.app_private_working_set_bytes = wdc_testkit::private_working_set(app.handle());
        w.app_private_bytes = wdc_testkit::memory(app.handle()).2;
        // A measure of anything else than a wait would prove nothing.
        if let Ok(answer) = mcp.lines.try_recv() {
            return Err(format!("the wait returned during the measure: {answer}"));
        }
        if !matches!(mcp.child.try_wait(), Ok(None)) {
            return Err("`wdc mcp` exited during the measure".into());
        }
        Ok(())
    };
    w.error = measure().err();
    w
}

/// Result of the parallel-walk measurement (plan 6.3). Informational: only a totals mismatch
/// fails the bench.
#[derive(Serialize, Default)]
struct ParallelWalk {
    /// Why nothing was measured, if so.
    error: Option<String>,
    /// Wall ms of each cold run, in the order they ran (1, 4, 1, 4, 1, 4 workers).
    order: Vec<usize>,
    times_ms_all: Vec<f64>,
    times_ms_1_worker: Vec<f64>,
    times_ms_4_workers: Vec<f64>,
    median_ms_1_worker: f64,
    median_ms_4_workers: f64,
    ratio: f64,
    files: u64,
    dirs: u64,
    bytes: u64,
    errors: u64,
    totals_equal: bool,
    logical_processors: usize,
}

/// 3 cold runs with 1 worker and 3 with 4, interleaved, each after a detach and re-attach.
fn parallel_walk(args: &Args, root: &Path, hold: &dyn Fn() -> Box<dyn std::any::Any>) -> ParallelWalk {
    let mut p = ParallelWalk {
        logical_processors: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0),
        ..Default::default()
    };
    let mut first: Option<parallel::Totals> = None;
    for workers in [1usize, 4, 1, 4, 1, 4] {
        if let Err(e) = cold_cycle(&args.vhd, args.letter) {
            p.error = Some(format!("cold cycle failed: {e}"));
            return p;
        }
        let _held = hold();
        let r = match parallel::walk(root, workers) {
            Ok(r) => r,
            Err(e) => {
                p.error = Some(format!("walk with {workers} workers failed: {e}"));
                return p;
            }
        };
        let ms = r.elapsed.as_secs_f64() * 1000.0;
        p.order.push(workers);
        p.times_ms_all.push(ms);
        if workers == 1 {
            p.times_ms_1_worker.push(ms);
        } else {
            p.times_ms_4_workers.push(ms);
        }
        match &first {
            None => {
                first = Some(r.totals);
                p.files = r.totals.files;
                p.dirs = r.totals.dirs;
                p.bytes = r.totals.bytes;
                p.errors = r.totals.errors;
                p.totals_equal = true;
            }
            Some(f) => {
                if !f.same_counts(&r.totals) {
                    p.totals_equal = false;
                    p.error = Some(format!(
                        "totals differ: first run {f:?}, run with {workers} workers {:?}",
                        r.totals
                    ));
                    return p;
                }
            }
        }
    }
    p.median_ms_1_worker = median(p.times_ms_1_worker.clone());
    p.median_ms_4_workers = median(p.times_ms_4_workers.clone());
    p.ratio = p.median_ms_1_worker / p.median_ms_4_workers;
    p
}

/// Cold scans by the real `wdc.exe`: `--jobs 1` and `--jobs 4`, interleaved (plan 6.3). The
/// decision to ship `--jobs` is made (owner, 2026-11-11); this reports what it gives.
#[derive(Serialize, Default)]
struct JobsCold {
    /// Why nothing (or not everything) was measured, if so.
    error: Option<String>,
    /// Workers of each run, in the order they ran.
    order: Vec<usize>,
    times_ms_1: Vec<f64>,
    times_ms_4: Vec<f64>,
    median_ms_1: f64,
    median_ms_4: f64,
    ratio: f64,
    /// Peak private bytes of the `--jobs 4` runs, for information (the 40 MiB budget is of `--jobs 1`).
    peak_private_bytes_4: u64,
    /// Every run, with its totals and whether they equal the fixture's.
    runs: Vec<Run>,
}

/// 3 cold runs with `--jobs 1` and 3 with `--jobs 4`, interleaved, each after a detach and re-attach.
fn jobs_cold(args: &Args, root: &Path, data: &Path, e: &Expected, hold: &dyn Fn() -> Box<dyn std::any::Any>) -> JobsCold {
    let mut j = JobsCold::default();
    for jobs in [1usize, 4, 1, 4, 1, 4] {
        if let Err(err) = cold_cycle(&args.vhd, args.letter) {
            j.error = Some(format!("cold cycle failed: {err}"));
            break;
        }
        let _held = hold();
        let run = scan_once_jobs(args, root, data, if jobs == 1 { "cold-jobs-1" } else { "cold-jobs-4" }, e, jobs);
        j.order.push(jobs);
        let ms = run.measurement.wall_ms;
        if jobs == 1 {
            j.times_ms_1.push(ms);
        } else {
            j.times_ms_4.push(ms);
            j.peak_private_bytes_4 = j.peak_private_bytes_4.max(run.measurement.peak_private_bytes);
        }
        j.runs.push(run);
    }
    j.median_ms_1 = median(j.times_ms_1.clone());
    j.median_ms_4 = median(j.times_ms_4.clone());
    j.ratio = j.median_ms_1 / j.median_ms_4;
    j
}

#[derive(Serialize)]
struct Check {
    name: String,
    budget: String,
    measured: String,
    pass: bool,
}

fn check(checks: &mut Vec<Check>, name: &str, budget: String, measured: String, pass: bool) {
    checks.push(Check { name: name.into(), budget, measured, pass });
}

pub fn main() -> i32 {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("wdc-bench: {e}");
            return 2;
        }
    };
    std::fs::create_dir_all(&args.out).unwrap();
    let letter = args.letter;
    if let Err(e) = create_vhd(&args.vhd, letter) {
        eprintln!("could not create the VHDX: {e}");
        return 2;
    }
    let base = PathBuf::from(format!("{letter}:\\"));
    eprintln!("generating the fixture on {}", base.display());
    let (fixture, locked_path, cloud_root): (Fixture, PathBuf, PathBuf) = fixture::generate(&base);
    eprintln!("fixture: {:?}", fixture.expected);
    let root = PathBuf::from(&fixture.root);
    let data = wdc_testkit::fresh_dir("bench-data");

    let hold = |cloud_ok: bool| {
        let lock = wdc_testkit::hold_exclusive(&locked_path);
        let conn = if cloud_ok { crate::cloud::connect(&cloud_root).ok() } else { None };
        (lock, conn)
    };
    let cloud_ok = fixture.cloud.is_ok();

    let mut runs: Vec<Run> = Vec::new();
    {
        let _held = hold(cloud_ok);
        // One scan to warm the cache, then 5 warm runs.
        let _ = scan_once(&args, &root, &data, "warm-up", &fixture.expected);
        for _ in 0..5 {
            runs.push(scan_once(&args, &root, &data, "warm", &fixture.expected));
        }
    }
    let mut cold_error = None;
    for _ in 0..3 {
        if let Err(e) = cold_cycle(&args.vhd, letter) {
            cold_error = Some(e);
            break;
        }
        let _held = hold(cloud_ok);
        runs.push(scan_once(&args, &root, &data, "cold", &fixture.expected));
    }
    let parallel = if cold_error.is_none() {
        parallel_walk(&args, &root, &|| Box::new(hold(cloud_ok)))
    } else {
        ParallelWalk { error: Some("not measured: the cold cycle failed above".into()), ..Default::default() }
    };
    let jobs_cold = if cold_error.is_none() {
        jobs_cold(&args, &root, &data, &fixture.expected, &|| Box::new(hold(cloud_ok)))
    } else {
        JobsCold { error: Some("not measured: the cold cycle failed above".into()), ..Default::default() }
    };
    let fetches = crate::cloud::FETCH_DATA_CALLS.load(std::sync::atomic::Ordering::SeqCst);

    // Start-up: `wdc --version`, 21 runs.
    let starts: Vec<Measurement> = (0..21).map(|_| measure(Command::new(&args.wdc).arg("--version"))).collect();
    let startup: Vec<f64> = starts.iter().map(|m| m.wall_ms).collect();
    let startup_ms = median(startup.clone());
    // What a start alone costs in I/O operations, for the judgement of background mode below.
    let start_operations = median(starts.iter().map(|m| m.io_operations() as f64).collect()) as u64;
    let wdc_size = std::fs::metadata(&args.wdc).map(|m| m.len()).unwrap_or(0);
    let app_size = std::fs::metadata(&args.app).map(|m| m.len()).unwrap_or(0);

    let app = app_budget(&args, &root);
    let waiting = waiting_budget(&args);
    let cpu = args.app_before.as_deref().map(|b| cpu_comparison(&args, b, &root, fixture.expected.bytes_on_disk));

    // Evaluate.
    let warm: Vec<&Run> = runs.iter().filter(|r| r.kind == "warm").collect();
    let cold: Vec<&Run> = runs.iter().filter(|r| r.kind == "cold").collect();
    let warm_ms = median(warm.iter().map(|r| r.measurement.wall_ms).collect());
    let cold_ms = median(cold.iter().map(|r| r.measurement.wall_ms).collect());
    let peak_private = runs.iter().map(|r| r.measurement.peak_private_bytes).max().unwrap_or(0);
    let mut checks = Vec::new();
    let all_match = runs.iter().all(|r| r.matches_expected);
    check(
        &mut checks,
        "results equal the generator's expected values (every run)",
        serde_json::to_string(&fixture.expected).unwrap(),
        if all_match {
            "all runs equal".into()
        } else {
            runs.iter().flat_map(|r| r.mismatches.clone()).collect::<Vec<_>>().join("; ")
        },
        all_match,
    );
    check(&mut checks, "warm scan, median of 5", format!("<= {WARM_MS} ms"), format!("{warm_ms:.0} ms"), warm_ms <= WARM_MS);
    check(
        &mut checks,
        "cold scan, median of 3 (VHDX detached and re-attached)",
        format!("<= {COLD_MS} ms"),
        match &cold_error {
            Some(e) => format!("not measured: {e}"),
            None => format!("{cold_ms:.0} ms"),
        },
        cold_error.is_none() && cold_ms <= COLD_MS,
    );
    check(
        &mut checks,
        "peak private memory, any run",
        format!("<= {} MiB", PRIVATE_BYTES / MIB),
        format!("{:.1} MiB", peak_private as f64 / MIB as f64),
        peak_private <= PRIVATE_BYTES,
    );
    let background: Vec<_> = runs.iter().map(|r| r.measurement.background(start_operations)).collect();
    let bg_ok = !background.is_empty() && background.iter().all(|b| b.failure.is_none());
    let bg_failure = background.iter().find_map(|b| b.failure.clone());
    // The run that came closest to the limit, so that the report shows the margin.
    let latest = background.iter().max_by_key(|b| b.last_not_background);
    check(
        &mut checks,
        "background mode (I/O priority sampled from outside)",
        "very low (0) once entered, entered within the I/O of a start plus 1% of the run's".into(),
        match latest {
            Some(b) => format!(
                "{}; {start_operations} operations to start; the latest to enter was last seen outside it at {} of {} operations",
                bg_failure.unwrap_or_else(|| "as required in every run".into()),
                b.last_not_background.map_or_else(|| "none".into(), |n| n.to_string()),
                b.total
            ),
            None => "no run".into(),
        },
        bg_ok,
    );
    check(&mut checks, "start-up (`wdc --version`, median of 21)", format!("<= {STARTUP_MS} ms"), format!("{startup_ms:.1} ms"), startup_ms <= STARTUP_MS);
    check(&mut checks, "wdc.exe size", format!("<= {} MiB", WDC_EXE_BYTES / MIB), format!("{:.2} MiB", wdc_size as f64 / MIB as f64), wdc_size <= WDC_EXE_BYTES);
    match &fixture.cloud {
        Ok(_) => check(&mut checks, "cloud placeholders: data-fetch callbacks", "0".into(), fetches.to_string(), fetches == 0),
        Err(e) => check(&mut checks, "cloud placeholders (untested: no sync root)", "n/a".into(), e.clone(), true),
    }
    if app.started {
        // The budget is read as Task Manager's "Memory" column (private working set), the
        // owner's decision of 2026-11-08: on the runner the window is drawn by Windows' software
        // renderer (no GPU), whose own allocations inflate private bytes; those are reported
        // alongside for comparison.
        let mem = app.idle_private_working_set_bytes.max(app.after_scan_private_working_set_bytes);
        check(
            &mut checks,
            "app idle CPU (10 s, before and after loading the 200k tree)",
            format!("<= {APP_IDLE_CPU_PERCENT}% of one core"),
            format!("{:.2}% / {:.2}%", app.idle_cpu_percent_of_one_core, app.after_scan_idle_cpu_percent_of_one_core),
            app.idle_cpu_percent_of_one_core <= APP_IDLE_CPU_PERCENT && app.after_scan_idle_cpu_percent_of_one_core <= APP_IDLE_CPU_PERCENT,
        );
        check(
            &mut checks,
            "app memory while open (private working set, as Task Manager shows it; idle and with the 200k tree)",
            format!("<= {} MiB", APP_MEMORY_BYTES / MIB),
            format!(
                "{:.1} / {:.1} MiB (for comparison: working set {:.1} / {:.1} MiB, private bytes {:.1} / {:.1} MiB)",
                app.idle_private_working_set_bytes as f64 / MIB as f64,
                app.after_scan_private_working_set_bytes as f64 / MIB as f64,
                app.idle_working_set_bytes as f64 / MIB as f64,
                app.after_scan_working_set_bytes as f64 / MIB as f64,
                app.idle_private_bytes as f64 / MIB as f64,
                app.after_scan_private_bytes as f64 / MIB as f64
            ),
            mem <= APP_MEMORY_BYTES,
        );
        check(
            &mut checks,
            "app scan through the agent link equals the expected size",
            fixture.expected.bytes_on_disk.to_string(),
            format!("{:?}", app.scan_bytes_on_disk),
            app.scan_bytes_on_disk == Some(fixture.expected.bytes_on_disk),
        );
    } else {
        check(&mut checks, "app started", "yes".into(), app.error.clone().unwrap_or_default(), false);
    }
    check(
        &mut checks,
        "app with an agent waiting for a message (10 s): idle CPU and private working set",
        format!("<= {APP_IDLE_CPU_PERCENT}% of one core, <= {} MiB", APP_MEMORY_BYTES / MIB),
        match &waiting.error {
            Some(e) => format!("not measured: {e}"),
            None => format!(
                "{:.2}%, {:.1} MiB (private bytes {:.1} MiB)",
                waiting.app_cpu_percent_of_one_core,
                waiting.app_private_working_set_bytes as f64 / MIB as f64,
                waiting.app_private_bytes as f64 / MIB as f64
            ),
        },
        waiting.error.is_none()
            && waiting.app_cpu_percent_of_one_core <= APP_IDLE_CPU_PERCENT
            && waiting.app_private_working_set_bytes <= APP_MEMORY_BYTES,
    );
    check(
        &mut checks,
        "`wdc mcp` CPU while its agent waits for a message (10 s)",
        format!("<= {APP_IDLE_CPU_PERCENT}% of one core"),
        match &waiting.error {
            Some(e) => format!("not measured: {e}"),
            None => format!("{:.2}%", waiting.mcp_cpu_percent_of_one_core),
        },
        waiting.error.is_none() && waiting.mcp_cpu_percent_of_one_core <= APP_IDLE_CPU_PERCENT,
    );
    if let Some(c) = &cpu {
        check(
            &mut checks,
            "app CPU during a scan, median of 5: this version against 1.0.0",
            match &c.verdict.figures {
                Some(f) => format!("<= {:.0} ms (1.0.0's median; noise of its middle three runs: {:.0} ms, not added)", f.median_before_ms, f.spread_before_ms),
                None => "<= 1.0.0's median".into(),
            },
            match &c.verdict.figures {
                Some(f) => format!("{:.0} ms", f.median_now_ms),
                None => format!("not compared: {}", c.verdict.problems.join("; ")),
            },
            c.verdict.pass,
        );
    }
    // The parallel walk is informational: only totals that differ between runs fail the bench
    // (a faster walk that counts differently proves nothing). A walk that could not run for
    // another reason (a failed cold cycle) is reported in its section and in the cold check above.
    let parallel_mismatch = parallel.error.is_some() && !parallel.totals_equal && !parallel.order.is_empty();
    if parallel_mismatch {
        check(
            &mut checks,
            "parallel walk: totals equal in every run (files, directories, bytes)",
            "equal".into(),
            parallel.error.clone().unwrap_or_default(),
            false,
        );
    }
    // `wdc scan --jobs 4` must count what `--jobs 1` counts: the fixture's expected totals, in every run.
    let jobs4: Vec<&Run> = jobs_cold.runs.iter().filter(|r| r.kind == "cold-jobs-4").collect();
    let jobs4_ok = jobs_cold.error.is_none() && jobs4.len() == 3 && jobs4.iter().all(|r| r.matches_expected);
    check(
        &mut checks,
        "`wdc scan --jobs 4` (3 cold runs) equals the generator's expected values",
        serde_json::to_string(&fixture.expected).unwrap(),
        if jobs4_ok {
            "all runs equal".into()
        } else if let Some(e) = &jobs_cold.error {
            format!("not measured: {e}")
        } else {
            jobs4.iter().flat_map(|r| r.mismatches.clone()).collect::<Vec<_>>().join("; ")
        },
        jobs4_ok,
    );
    let pass = checks.iter().all(|c| c.pass);

    let report = json!({
        "pass": pass,
        "checks": checks,
        "fixture": fixture,
        "cloud_fetch_data_callbacks": fetches,
        "runs": runs,
        "startup_ms_all": startup,
        "wdc_exe_bytes": wdc_size,
        "app_exe_bytes": app_size,
        "build_seconds": args.build_seconds,
        "app": app,
        "agent_waiting": waiting,
        "app_cpu_during_scan": cpu,
        "parallel_walk": parallel,
        "scan_jobs_cold": jobs_cold,
        "not_measured": [
            "--jobs 2 (only 1 and 4 are measured)",
            "behaviour without admin rights: the runner is elevated (plan 6.4)"
        ],
    });
    std::fs::write(args.out.join("budget.json"), serde_json::to_vec_pretty(&report).unwrap()).unwrap();

    let mut md = String::from("## Budget check (plan, section 6.4)\n\n| Check | Budget | Measured | Result |\n|---|---|---|---|\n");
    for c in &report["checks"].as_array().unwrap().clone() {
        md.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            c["name"].as_str().unwrap(),
            c["budget"].as_str().unwrap().replace('|', "\\|"),
            c["measured"].as_str().unwrap().replace('|', "\\|"),
            if c["pass"].as_bool().unwrap() { "pass" } else { "**FAIL**" }
        ));
    }
    md.push_str("\n| Run | Wall ms | CPU ms (user+kernel) | Peak private MiB | Peak working set MiB | Read ops | Read MiB |\n|---|---|---|---|---|---|---|\n");
    for r in &runs {
        let m = &r.measurement;
        md.push_str(&format!(
            "| {} | {:.0} | {:.0} | {:.1} | {:.1} | {} | {:.1} |\n",
            r.kind,
            m.wall_ms,
            m.user_ms + m.kernel_ms,
            m.peak_private_bytes as f64 / MIB as f64,
            m.peak_working_set_bytes as f64 / MIB as f64,
            m.read_operations,
            m.read_bytes as f64 / MIB as f64
        ));
    }
    md.push_str(&format!(
        "\nFixture: {} files, {} folders, {:.1} MiB on disk, generated in {:.0} s. Stale link: directory entry {} bytes, file {} bytes. Longest path {} characters.\n",
        fixture.expected.files,
        fixture.expected.dirs,
        fixture.expected.bytes_on_disk as f64 / MIB as f64,
        fixture.generation_seconds,
        fixture.stale_entry_bytes,
        fixture.stale_true_bytes,
        fixture.long_path_chars
    ));
    md.push_str(&format!(
        "\nExecutables: wdc.exe {:.2} MiB, WinDevCleaner.exe {:.2} MiB. Release build: {}.\n",
        wdc_size as f64 / MIB as f64,
        app_size as f64 / MIB as f64,
        args.build_seconds.map(|s| format!("{s:.0} s")).unwrap_or_else(|| "not given".into())
    ));
    if let Some(c) = &cpu {
        md.push_str(&format!(
            "\n## App CPU during a scan: this version against 1.0.0\n\n{}\n\n\
             | Version | Run | CPU ms | Scan wall ms | Bytes on disk returned | Error |\n|---|---|---|---|---|---|\n",
            compare::RULE
        ));
        let ms = |v: Option<f64>| v.map(|v| format!("{v:.0}")).unwrap_or_else(|| "-".into());
        for (version, runs) in [("this version", &c.now), ("1.0.0", &c.before)] {
            for (i, r) in runs.iter().enumerate() {
                md.push_str(&format!(
                    "| {version} | {} | {} | {} | {} | {} |\n",
                    i + 1,
                    ms(r.cpu_ms),
                    ms(r.wall_ms),
                    r.bytes_on_disk.map(|b| b.to_string()).unwrap_or_else(|| "-".into()),
                    r.error.as_deref().unwrap_or("").replace('|', "\\|")
                ));
            }
        }
        match &c.verdict.figures {
            Some(f) => md.push_str(&format!(
                "\nMedian CPU: this version {:.0} ms, 1.0.0 {:.0} ms. Noise: 1.0.0's middle three runs differ by {:.0} ms (not added).\n",
                f.median_now_ms, f.median_before_ms, f.spread_before_ms
            )),
            None => md.push_str("\nNo comparison: see the failed check.\n"),
        }
        for e in &c.warm_up_errors {
            md.push_str(&format!("\nWarm-up run failed (not measured), {e}\n"));
        }
    }
    md.push_str("\n## Parallel walk (plan 6.3)\n\n");
    match &parallel.error {
        Some(e) if parallel.median_ms_1_worker == 0.0 => md.push_str(&format!("Not measured: {e}\n")),
        _ => {
            let fmt = |v: &[f64]| v.iter().map(|t| format!("{t:.0}")).collect::<Vec<_>>().join(", ");
            md.push_str(&format!(
                "Cold runs (VHDX detached and re-attached before each), interleaved 1, 4, 1, 4, 1, 4 workers; same calls as the scanner, none of its per-file work.\n\n\
                 | Workers | Run times (ms, in order) | Median (ms) |\n|---|---|---|\n| 1 | {} | {:.0} |\n| 4 | {} | {:.0} |\n\n\
                 All six times in run order (ms): {}.\n\nRatio median(1) / median(4): {:.2}.\n\n\
                 Totals (equal in every run): {} files, {} folders, {} bytes on disk ({} folders not listable).\n\n\
                 Logical processors of the runner: {}.\n",
                fmt(&parallel.times_ms_1_worker),
                parallel.median_ms_1_worker,
                fmt(&parallel.times_ms_4_workers),
                parallel.median_ms_4_workers,
                fmt(&parallel.times_ms_all),
                parallel.ratio,
                parallel.files,
                parallel.dirs,
                parallel.bytes,
                parallel.errors,
                parallel.logical_processors
            ));
        }
    }
    md.push_str("\n### The real `wdc.exe scan --jobs 1` and `--jobs 4`, cold\n\n");
    match &jobs_cold.error {
        Some(e) if jobs_cold.runs.is_empty() => md.push_str(&format!("Not measured: {e}\n")),
        _ => {
            let fmt = |v: &[f64]| v.iter().map(|t| format!("{t:.0}")).collect::<Vec<_>>().join(", ");
            md.push_str(&format!(
                "The whole scan (every per-file step), run by the product's own executable on the fixture, interleaved 1, 4, 1, 4, 1, 4 jobs, \
                 each after the VHDX was detached and re-attached.\n\n\
                 | Jobs | Run times (ms, in order) | Median (ms) |\n|---|---|---|\n| 1 | {} | {:.0} |\n| 4 | {} | {:.0} |\n\n\
                 Ratio median(1) / median(4): {:.2}. Peak private memory of the `--jobs 4` runs: {:.1} MiB (the budget of {} MiB is of `--jobs 1`).\n\n\
                 Totals of the `--jobs 4` runs equal the fixture's expected totals: {}.\n",
                fmt(&jobs_cold.times_ms_1),
                jobs_cold.median_ms_1,
                fmt(&jobs_cold.times_ms_4),
                jobs_cold.median_ms_4,
                jobs_cold.ratio,
                jobs_cold.peak_private_bytes_4 as f64 / MIB as f64,
                PRIVATE_BYTES / MIB,
                if jobs4_ok { "yes" } else { "NO" }
            ));
            if let Some(e) = &jobs_cold.error {
                md.push_str(&format!("\nIncomplete: {e}\n"));
            }
        }
    }
    md.push_str("\nNot measured: `--jobs 2`; behaviour without admin (the runner is elevated).\n");
    std::fs::write(args.out.join("budget.md"), &md).unwrap();
    println!("{md}");

    // Leave the runner clean: the sync root and the VHDX.
    if cloud_ok {
        crate::cloud::unregister(&cloud_root);
    }
    let _ = diskpart(&format!("select vdisk file=\"{}\"\ndetach vdisk noerr\n", args.vhd.display()));
    if pass {
        0
    } else {
        1
    }
}
