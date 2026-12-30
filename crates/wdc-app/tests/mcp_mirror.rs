//! An MCP client drives a scan through `wdc mcp` while the app is open, and the scan is
//! mirrored in the app's activity log (plan, section 8, slice 1 row). Windows only, needs a
//! desktop session (the CI runner has one); run with `--ignored`. Most scenarios run twice: with
//! a client that opens with `initialize` and with one of protocol revision 2026-07-28.
#![cfg(windows)]

use std::ffi::OsStr;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use wdc_app::core::AppCore;
use wdc_core::i18n::Lang;
use wdc_core::link::pipe::{accept, create_instance};
use wdc_core::link::{serve_session, AgentHandler, LinkControl};
use wdc_core::talk::Phase;

use wdc_testkit::{facts_by_handle, fresh_dir, guard_assert, target_bin, wait_for_pipe, write_file, McpClient};

struct KillOnDrop(std::process::Child);
impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Protocol {
    Handshake,
    Current,
}

fn info(name: &str) -> serde_json::Value {
    serde_json::json!({ "name": name, "version": "1.0.0" })
}

/// Opens the session as a client that says `info`; returns the server's instructions.
fn greet(mcp: &mut McpClient, protocol: Protocol, info: serde_json::Value) -> String {
    let r = match protocol {
        Protocol::Handshake => mcp.initialize_with(info),
        Protocol::Current => {
            mcp.use_current_protocol(Some(info));
            mcp.discover()
        }
    };
    r["instructions"].as_str().unwrap().to_string()
}

fn start_app(env: &[(&str, &OsStr)], pipe: &str) -> KillOnDrop {
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_WinDevCleaner"));
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut app = KillOnDrop(cmd.spawn().expect("start the app"));
    assert!(wait_for_pipe(pipe, Duration::from_secs(60)), "the app did not open its agent pipe");
    assert!(app.0.try_wait().unwrap().is_none(), "the app exited early");
    app
}

fn activity(data: &std::path::Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(data.join("activity.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

#[test]
#[ignore]
fn an_mcp_client_drives_a_scan_and_the_app_mirrors_it_live() {
    mirror(Protocol::Handshake, "mirror", info("wdc-ci-client"), "wdc-ci-client");
}

#[test]
#[ignore]
fn a_current_client_drives_every_tool_and_the_app_mirrors_it_live() {
    let titled = serde_json::json!({ "name": "wdc-ci-client", "title": "WDC CI Client", "version": "1.0.0" });
    mirror(Protocol::Current, "mirror-current", titled, "WDC CI Client");
}

fn mirror(protocol: Protocol, tag: &str, client_info: serde_json::Value, shown: &str) {
    let fixture = fresh_dir(&format!("{tag}-fixture"));
    std::fs::create_dir_all(fixture.join("node_modules").join("big-package")).unwrap();
    let big = fixture.join("node_modules").join("big-package").join("bundle.js");
    write_file(&big, 3 * 1024 * 1024);
    let small = fixture.join("readme.txt");
    write_file(&small, 10_000);
    let expected = facts_by_handle(&big).allocation + facts_by_handle(&small).allocation;

    let data = fresh_dir(&format!("{tag}-data"));
    let suffix = format!("-{tag}-test-{}", std::process::id());
    let pipe = wdc_core::link::pipe::pipe_name_with_suffix(&suffix).unwrap();
    // A fake user with a VS Code cache, for the plan the agent drafts (slice 4).
    let profile = fresh_dir(&format!("{tag}-profile"));
    let roaming = profile.join("AppData").join("Roaming");
    let local = profile.join("AppData").join("Local");
    let temp = local.join("Temp");
    let cache = roaming.join("Code").join("CachedData");
    std::fs::create_dir_all(cache.join("v1")).unwrap();
    std::fs::create_dir_all(&temp).unwrap();
    write_file(&cache.join("v1").join("data.bin"), 2 * 1024 * 1024);
    let env: Vec<(&str, &OsStr)> = vec![
        ("WDC_DATA_DIR", data.as_os_str()),
        ("WDC_PIPE_SUFFIX", OsStr::new(&suffix)),
        ("WDC_LANG", OsStr::new("en")),
        ("USERPROFILE", profile.as_os_str()),
        ("APPDATA", roaming.as_os_str()),
        ("LOCALAPPDATA", local.as_os_str()),
        ("TEMP", temp.as_os_str()),
        // Nobody clicks in CI: the approval card gives up after 3 seconds.
        ("WDC_APPROVAL_TIMEOUT_SECS", OsStr::new("3")),
    ];

    let mut app_cmd = std::process::Command::new(env!("CARGO_BIN_EXE_WinDevCleaner"));
    for (k, v) in &env {
        app_cmd.env(k, v);
    }
    let mut app = KillOnDrop(app_cmd.spawn().expect("start the app"));
    let started = Instant::now();
    assert!(wait_for_pipe(&pipe, Duration::from_secs(60)), "the app did not open its agent pipe");
    println!("app listening after {:?}", started.elapsed());
    assert!(app.0.try_wait().unwrap().is_none(), "the app exited early");

    let mut mcp = McpClient::start(&target_bin("wdc"), &[], &env);
    greet(&mut mcp, protocol, client_info);
    let r = mcp.call("scan", serde_json::json!({ "roots": [fixture.to_string_lossy()] }));
    assert_ne!(r["isError"], true, "{r}");
    let bytes = r["structuredContent"]["totals"]["bytes_on_disk"].as_u64().unwrap();
    assert_eq!(bytes, expected);
    let r = mcp.call("tree", serde_json::json!({ "path": fixture.join("node_modules").to_string_lossy() }));
    assert_eq!(r["structuredContent"]["children"][0]["name"], "big-package", "{r}");

    // The fixture grows; the agent scans again and asks what grew (slice 2).
    let added = fixture.join("node_modules").join("new-package").join("dist").join("index.js");
    std::fs::create_dir_all(added.parent().unwrap()).unwrap();
    write_file(&added, 2 * 1024 * 1024);
    let r = mcp.call("scan", serde_json::json!({ "roots": [fixture.to_string_lossy()] }));
    assert_ne!(r["isError"], true, "{r}");
    let r = mcp.call("diff", serde_json::json!({}));
    assert_ne!(r["isError"], true, "{r}");
    let changes = r["structuredContent"]["dirs"].as_array().unwrap().clone();
    assert!(
        changes.iter().any(|c| c["change"] == "new" && c["path"].as_str().unwrap().ends_with("new-package")),
        "{changes:?}"
    );
    // Slice 3: the agent asks why a folder is here; the app shows the same explanation.
    let r = mcp.call("explain", serde_json::json!({ "path": fixture.join("node_modules").to_string_lossy() }));
    assert_ne!(r["isError"], true, "{r}");
    let explained = r["structuredContent"].clone();
    assert_eq!(explained["unknown"], true, "no rule knows a test folder: {explained}");
    let r = mcp.call("system_items", serde_json::json!({}));
    assert_ne!(r["isError"], true, "{r}");
    assert!(r["structuredContent"]["items"].as_array().unwrap().iter().any(|i| i["kind"] == "recycle_bin"));
    for tool in ["programs", "quarantine"] {
        let r = mcp.call(tool, serde_json::json!({}));
        assert_ne!(r["isError"], true, "{r}");
        assert_eq!(r["structuredContent"]["app"], "connected", "{r}");
    }

    // Slice 4: the agent drafts a plan and asks the person to approve it. The app shows the
    // approval card; nobody approves in CI, so it times out and nothing changes.
    let r = mcp.call("plan", serde_json::json!({ "paths": [cache.to_string_lossy()] }));
    assert_ne!(r["isError"], true, "{r}");
    assert_eq!(r["structuredContent"]["items"].as_array().unwrap().len(), 1, "{r}");
    let hash = r["structuredContent"]["hash"].as_str().unwrap().to_string();
    let r = mcp.call("request_apply", serde_json::json!({ "plan": hash }));
    assert_ne!(r["isError"], true, "{r}");
    assert_eq!(r["structuredContent"]["status"], "timed-out", "{r}");
    assert_eq!(r["structuredContent"]["changed"], false);
    assert!(cache.join("v1").join("data.bin").exists(), "nothing moved without the person");

    // The app's activity log shows the agent and each of its calls, with the same result.
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut log = activity(&data);
    while Instant::now() < deadline && log.iter().filter(|e| e["status"] == "done").count() < 10 {
        std::thread::sleep(Duration::from_millis(100));
        log = activity(&data);
    }
    println!("{}", serde_json::to_string_pretty(&log).unwrap());
    assert!(
        log.iter().any(|e| e["kind"] == "connected" && e["client"] == shown),
        "the app shows the agent connected"
    );
    let scan_done = log.iter().find(|e| e["kind"] == "call" && e["tool"] == "scan" && e["status"] == "done");
    guard_assert!("activity-mirror", scan_done.is_some(), "the agent's scan appears in the app's activity log");
    let scan_done = scan_done.unwrap();
    assert_eq!(scan_done["client"], shown);
    assert_eq!(scan_done["data"]["totals"]["bytes_on_disk"], bytes, "the app shows the same result");
    assert!(scan_done["target"].as_str().unwrap().contains(&format!("{tag}-fixture")));
    guard_assert!(
        "activity-mirror",
        log.iter().any(|e| e["kind"] == "call" && e["tool"] == "tree" && e["status"] == "done"),
        "the agent's drill-down appears too"
    );
    let diff_done = log.iter().find(|e| e["kind"] == "call" && e["tool"] == "diff" && e["status"] == "done");
    guard_assert!("activity-mirror", diff_done.is_some(), "the agent's diff appears in the app's activity log");
    assert_eq!(diff_done.unwrap()["data"]["changes"].as_u64().unwrap() as usize, changes.len(), "the app shows the same diff");
    let explain_done = log.iter().find(|e| e["kind"] == "call" && e["tool"] == "explain" && e["status"] == "done");
    guard_assert!("activity-mirror", explain_done.is_some(), "the agent's explain appears in the app's activity log");
    assert_eq!(explain_done.unwrap()["data"]["expected_freed_bytes"], explained["expected_freed_bytes"], "the app shows the same answer");
    guard_assert!(
        "activity-mirror",
        log.iter().any(|e| e["kind"] == "call" && e["tool"] == "system_items" && e["status"] == "done"),
        "the agent's system items call appears too"
    );
    let asked = log.iter().find(|e| e["kind"] == "call" && e["tool"] == "request_apply" && e["status"] == "done");
    assert!(asked.is_some(), "the request to apply appears in the app's activity log");
    assert_eq!(asked.unwrap()["data"]["status"], "timed-out");
    // The scan went through the app, not headless: it ran while the app was open and the
    // running entry came before the finished one.
    let running = log.iter().position(|e| e["kind"] == "call" && e["tool"] == "scan" && e["status"] == "running");
    assert!(running.is_some());

    assert_eq!(mcp.close(), Some(0));
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline && !activity(&data).iter().any(|e| e["kind"] == "disconnected") {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(activity(&data).iter().any(|e| e["kind"] == "disconnected"), "the app shows the agent left");
    assert!(app.0.try_wait().unwrap().is_none(), "the app is still running");
    drop(app);
    wdc_testkit::remove_tree(&fixture);
    wdc_testkit::remove_tree(&profile);
}

/// The client started while the app was closed; the person opens the app afterwards. The next
/// call goes through the app (mirrored in its activity log) and says so.
#[test]
#[ignore]
fn an_app_opened_after_the_client_started_gets_the_next_call() {
    opened_later(Protocol::Handshake, "late-app");
}

#[test]
#[ignore]
fn an_app_opened_after_a_current_client_started_gets_the_next_call() {
    opened_later(Protocol::Current, "late-app-current");
}

fn opened_later(protocol: Protocol, tag: &str) {
    let fixture = fresh_dir(&format!("{tag}-fixture"));
    write_file(&fixture.join("a.bin"), 1024 * 1024);
    let data = fresh_dir(&format!("{tag}-data"));
    let suffix = format!("-{tag}-test-{}", std::process::id());
    let pipe = wdc_core::link::pipe::pipe_name_with_suffix(&suffix).unwrap();
    let env: Vec<(&str, &OsStr)> = vec![
        ("WDC_DATA_DIR", data.as_os_str()),
        ("WDC_PIPE_SUFFIX", OsStr::new(&suffix)),
        ("WDC_LANG", OsStr::new("en")),
    ];

    // The agent's session starts with the app closed.
    let mut mcp = McpClient::start(&target_bin("wdc"), &[], &env);
    let instructions = greet(&mut mcp, protocol, info("wdc-late-client"));
    assert!(instructions.contains("not watching"), "{instructions}");
    let r = mcp.call("quarantine", serde_json::json!({}));
    assert_eq!(r["structuredContent"]["app"], "headless", "{r}");

    // The person opens the app.
    let mut app_cmd = std::process::Command::new(env!("CARGO_BIN_EXE_WinDevCleaner"));
    for (k, v) in &env {
        app_cmd.env(k, v);
    }
    let mut app = KillOnDrop(app_cmd.spawn().expect("start the app"));
    assert!(wait_for_pipe(&pipe, Duration::from_secs(60)), "the app did not open its agent pipe");
    assert!(app.0.try_wait().unwrap().is_none(), "the app exited early");

    // The next call reaches it.
    let r = mcp.call("scan", serde_json::json!({ "roots": [fixture.to_string_lossy()] }));
    assert_ne!(r["isError"], true, "{r}");
    guard_assert!("mcp-upgrade", r["structuredContent"]["app"] == "connected", "the call went through the app: {r}");
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut log = activity(&data);
    while Instant::now() < deadline
        && !log.iter().any(|e| e["kind"] == "call" && e["tool"] == "scan" && e["status"] == "done")
    {
        std::thread::sleep(Duration::from_millis(100));
        log = activity(&data);
    }
    guard_assert!(
        "mcp-upgrade",
        log.iter().any(|e| e["kind"] == "connected" && e["client"] == "wdc-late-client")
            && log.iter().any(|e| e["kind"] == "call" && e["tool"] == "scan" && e["status"] == "done"),
        "the app's activity log shows the agent and its scan: {log:?}"
    );
    // Once attached it stays attached; the headless scan is gone, so `tree` says to scan again.
    let r = mcp.call("tree", serde_json::json!({ "path": fixture.to_string_lossy() }));
    assert_eq!(r["structuredContent"]["app"], "connected", "{r}");
    assert_eq!(mcp.close(), Some(0));
    assert!(app.0.try_wait().unwrap().is_none(), "the app is still running");
    drop(app);
    wdc_testkit::remove_tree(&fixture);
}

/// An agent the person disconnected in the app gets errors from then on, and never a headless
/// result: its results say `blocked` with the reason.
///
/// Ignored like its siblings: it needs the `wdc` binary, which only the workflow's dedicated step
/// (`-- --ignored`) and `ci/guard-check.sh` (`--include-ignored`) build before running it.
#[test]
#[ignore]
fn a_disconnected_agent_gets_errors_and_never_headless_results() {
    disconnected(Protocol::Handshake, "disconnected");
}

#[test]
#[ignore]
fn a_disconnected_current_agent_gets_errors_and_never_headless_results() {
    disconnected(Protocol::Current, "disconnected-current");
}

/// The app's side of one session over the real pipe, with a handler that echoes.
struct EchoApp {
    control: Arc<LinkControl>,
    /// One message per call that reached the app: whether it arrived while paused.
    arrived: mpsc::Receiver<bool>,
    server: std::thread::JoinHandle<()>,
}

struct Echo(Mutex<mpsc::Sender<bool>>);
impl AgentHandler for Echo {
    fn connected(&self, _: &str) {}
    fn disconnected(&self, _: &str, _: &str) {}
    fn call_started(&self, _: &str, _: &str, _: &serde_json::Value, waiting: bool) -> u64 {
        let _ = self.0.lock().unwrap().send(waiting);
        1
    }
    fn call_resumed(&self, _: u64) {}
    fn call(&self, tool: &str, _: &serde_json::Value, _: &AtomicBool) -> Result<serde_json::Value, String> {
        Ok(serde_json::json!({ "tool": tool }))
    }
    fn call_finished(&self, _: u64, _: &Result<serde_json::Value, String>) {}
}

fn echo_app(pipe: &str) -> EchoApp {
    let instance = create_instance(pipe, true).expect("create pipe");
    let control = LinkControl::new();
    let served = control.clone();
    let (tx, arrived) = mpsc::channel();
    let server = std::thread::spawn(move || {
        let mut conn = accept(instance).expect("accept");
        serve_session(&mut conn, &served, &Echo(Mutex::new(tx)));
    });
    EchoApp { control, arrived, server }
}

fn disconnected(protocol: Protocol, tag: &str) {
    let data = fresh_dir(&format!("{tag}-data"));
    let suffix = format!("-{tag}-test-{}", std::process::id());
    let pipe = wdc_core::link::pipe::pipe_name_with_suffix(&suffix).unwrap();
    let EchoApp { control, arrived, server } = echo_app(&pipe);
    let env: Vec<(&str, &OsStr)> =
        vec![("WDC_DATA_DIR", data.as_os_str()), ("WDC_PIPE_SUFFIX", OsStr::new(&suffix))];
    let mut mcp = McpClient::start(&target_bin("wdc"), &[], &env);
    let instructions = greet(&mut mcp, protocol, info("wdc-disconnect-client"));
    assert!(instructions.contains("watches every call live"), "{instructions}");
    let r = mcp.call("quarantine", serde_json::json!({}));
    guard_assert!("mcp-app-field", r["structuredContent"]["app"] == "connected", "{r}");

    // Disconnected while the agent waits in a pause, with its call already in the app: the app
    // cannot close before `wdc` has sent it.
    assert_eq!(arrived.recv_timeout(Duration::from_secs(60)), Ok(false), "the first call reached the app");
    control.pause();
    let mut waiting =
        Some(mcp.send_request("tools/call", serde_json::json!({ "name": "quarantine", "arguments": {} })));
    assert_eq!(arrived.recv_timeout(Duration::from_secs(60)), Ok(true), "the call reached the app, waiting");
    control.disconnect();
    for _ in 0..3 {
        let r = match waiting.take() {
            Some(id) => mcp.response(id).expect("a result"),
            None => mcp.call("quarantine", serde_json::json!({})),
        };
        assert_eq!(r["isError"], true, "a disconnected agent gets an error: {r}");
        guard_assert!("mcp-app-field", r["structuredContent"]["app"] == "blocked", "{r}");
        assert!(r["structuredContent"]["app_reason"].as_str().unwrap().contains("disconnected"), "{r}");
        assert!(r["structuredContent"].get("held_bytes").is_none(), "no headless result: {r}");
    }
    assert_eq!(mcp.close(), Some(0));
    let _ = server.join();
    wdc_testkit::remove_tree(&data);
}

/// The person closes the app while the agent is attached: it is blocked, never headless.
fn app_closed(protocol: Protocol, tag: &str) {
    let data = fresh_dir(&format!("{tag}-data"));
    let suffix = format!("-{tag}-test-{}", std::process::id());
    let pipe = wdc_core::link::pipe::pipe_name_with_suffix(&suffix).unwrap();
    let env: Vec<(&str, &OsStr)> =
        vec![("WDC_DATA_DIR", data.as_os_str()), ("WDC_PIPE_SUFFIX", OsStr::new(&suffix))];
    let app = start_app(&env, &pipe);
    let mut mcp = McpClient::start(&target_bin("wdc"), &[], &env);
    greet(&mut mcp, protocol, info("wdc-closing-client"));
    let r = mcp.call("quarantine", serde_json::json!({}));
    assert_eq!(r["structuredContent"]["app"], "connected", "{r}");
    drop(app);
    for _ in 0..2 {
        let r = mcp.call("quarantine", serde_json::json!({}));
        assert_eq!(r["isError"], true, "{r}");
        assert_eq!(r["structuredContent"]["app"], "blocked", "{r}");
        assert!(r["structuredContent"].get("held_bytes").is_none(), "no headless result: {r}");
    }
    assert_eq!(mcp.close(), Some(0));
    wdc_testkit::remove_tree(&data);
}

#[test]
#[ignore]
fn an_app_closed_between_calls_leaves_the_agent_blocked() {
    app_closed(Protocol::Handshake, "closed");
}

#[test]
#[ignore]
fn an_app_closed_between_calls_leaves_a_current_agent_blocked() {
    app_closed(Protocol::Current, "closed-current");
}

/// Pause over the real pipe: the call waits, the server still answers, and resume lets it run.
#[test]
#[ignore]
fn a_paused_current_agents_call_waits_until_resumed() {
    let data = fresh_dir("paused-data");
    let suffix = format!("-paused-test-{}", std::process::id());
    let pipe = wdc_core::link::pipe::pipe_name_with_suffix(&suffix).unwrap();
    let EchoApp { control, arrived, server } = echo_app(&pipe);
    let env: Vec<(&str, &OsStr)> =
        vec![("WDC_DATA_DIR", data.as_os_str()), ("WDC_PIPE_SUFFIX", OsStr::new(&suffix))];
    let mut mcp = McpClient::start(&target_bin("wdc"), &[], &env);
    greet(&mut mcp, Protocol::Current, info("wdc-paused-client"));
    control.pause();
    // Resumes after a minute in any case, so that a server stuck on the call fails the test
    // instead of hanging it: the answers would then arrive in the wrong order.
    let watchdog = control.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        watchdog.resume();
    });
    let call = mcp.send_request("tools/call", serde_json::json!({ "name": "quarantine", "arguments": {} }));
    assert_eq!(arrived.recv_timeout(Duration::from_secs(60)), Ok(true), "the call reached the app, waiting");
    let found = mcp.discover();
    assert!(found["instructions"].as_str().unwrap().contains("watches every call live"), "{found}");
    assert!(!mcp.answered(call), "the paused call was not answered");
    control.resume();
    let r = mcp.response(call).expect("a result");
    assert_ne!(r["isError"], true, "{r}");
    assert_eq!(r["structuredContent"]["app"], "connected", "{r}");
    assert_eq!(mcp.close(), Some(0));
    let _ = server.join();
    wdc_testkit::remove_tree(&data);
}

/// While one agent is attached a second one is refused, and the first goes on.
fn second_agent(first: Protocol, second: Protocol, tag: &str) {
    let data = fresh_dir(&format!("{tag}-data"));
    let suffix = format!("-{tag}-test-{}", std::process::id());
    let pipe = wdc_core::link::pipe::pipe_name_with_suffix(&suffix).unwrap();
    let env: Vec<(&str, &OsStr)> =
        vec![("WDC_DATA_DIR", data.as_os_str()), ("WDC_PIPE_SUFFIX", OsStr::new(&suffix))];
    let app = start_app(&env, &pipe);
    let mut one = McpClient::start(&target_bin("wdc"), &[], &env);
    greet(&mut one, first, info("wdc-first-client"));
    let r = one.call("quarantine", serde_json::json!({}));
    assert_eq!(r["structuredContent"]["app"], "connected", "{r}");

    let mut two = McpClient::start(&target_bin("wdc"), &[], &env);
    let instructions = greet(&mut two, second, info("wdc-second-client"));
    assert!(instructions.contains("refused this agent"), "{instructions}");
    let r = two.call("quarantine", serde_json::json!({}));
    assert_eq!(r["isError"], true, "{r}");
    assert_eq!(r["structuredContent"]["app"], "blocked", "{r}");
    assert!(r["structuredContent"]["app_reason"].as_str().unwrap().contains("another agent"), "{r}");

    let r = one.call("quarantine", serde_json::json!({}));
    assert_eq!(r["structuredContent"]["app"], "connected", "the first agent goes on: {r}");
    assert_eq!(two.close(), Some(0));
    assert_eq!(one.close(), Some(0));
    drop(app);
    wdc_testkit::remove_tree(&data);
}

#[test]
#[ignore]
fn a_second_current_agent_is_refused_while_one_is_attached() {
    second_agent(Protocol::Handshake, Protocol::Current, "second-current");
}

#[test]
#[ignore]
fn a_second_agent_is_refused_while_a_current_one_is_attached() {
    second_agent(Protocol::Current, Protocol::Handshake, "second-handshake");
}

/// Ends `wdc mcp` with everything it started (the app of `--show`), by its process id only: other
/// tests run their own app beside this one. Must be dropped while `wdc` still runs.
struct KillTree(u32);
impl Drop for KillTree {
    fn drop(&mut self) {
        let _ = std::process::Command::new("taskkill").args(["/F", "/T", "/PID", &self.0.to_string()]).status();
    }
}

/// `--show` with a current client: `server/discover` opens the app and the first call runs in it.
#[test]
#[ignore]
fn show_opens_the_app_for_a_current_client() {
    show("show", true);
}

/// The same for a client whose first request is a call: the app starts while `wdc` may be
/// reading its standard input.
#[test]
#[ignore]
fn show_opens_the_app_for_a_current_client_that_calls_first() {
    show("show-call", false);
}

fn show(tag: &str, discover_first: bool) {
    let data = fresh_dir(&format!("{tag}-data"));
    let suffix = format!("-{tag}-test-{}", std::process::id());
    let pipe = wdc_core::link::pipe::pipe_name_with_suffix(&suffix).unwrap();
    // `wdc` waits only 15 s for the app: the first start on a fresh runner may take longer, so
    // it happens here, on a pipe of its own.
    let warm_suffix = format!("-{tag}-warm-test-{}", std::process::id());
    let warm_pipe = wdc_core::link::pipe::pipe_name_with_suffix(&warm_suffix).unwrap();
    let warm_env: Vec<(&str, &OsStr)> =
        vec![("WDC_DATA_DIR", data.as_os_str()), ("WDC_PIPE_SUFFIX", OsStr::new(&warm_suffix))];
    drop(start_app(&warm_env, &warm_pipe));

    let env: Vec<(&str, &OsStr)> =
        vec![("WDC_DATA_DIR", data.as_os_str()), ("WDC_PIPE_SUFFIX", OsStr::new(&suffix))];
    let mut mcp = McpClient::start(&target_bin("wdc"), &["--show"], &env);
    // Declared after the client, so it is dropped first, also on a failed assertion.
    let tree = KillTree(mcp.pid());
    mcp.use_current_protocol(Some(info("wdc-show-client")));
    if discover_first {
        let found = mcp.discover();
        let instructions = found["instructions"].as_str().unwrap();
        assert!(instructions.contains("watches every call live"), "`--show` did not attach to the app: {instructions}");
        assert!(wait_for_pipe(&pipe, Duration::from_secs(60)), "no app listens on the test's pipe");
    }
    let r = mcp.call("quarantine", serde_json::json!({}));
    assert_eq!(r["structuredContent"]["app"], "connected", "{r}");
    assert!(wait_for_pipe(&pipe, Duration::from_secs(60)), "no app listens on the test's pipe");
    drop(tree);
    drop(mcp);
    wdc_testkit::remove_tree(&data);
}

/// The conversation end to end: the real `wdc mcp`, the real pipe and an app in this process.
fn conversation(protocol: Protocol, tag: &str) {
    let data = fresh_dir(&format!("{tag}-data"));
    let suffix = format!("-{tag}-test-{}", std::process::id());
    let pipe = wdc_core::link::pipe::pipe_name_with_suffix(&suffix).unwrap();
    let instance = create_instance(&pipe, true).expect("create pipe");
    let core = Arc::new(AppCore::new(eframe::egui::Context::default(), data.clone(), Lang::En));
    let served = core.clone();
    let server = std::thread::spawn(move || {
        let mut conn = accept(instance).expect("accept");
        serve_session(&mut conn, &served.control, served.as_ref());
    });
    let env: Vec<(&str, &OsStr)> =
        vec![("WDC_DATA_DIR", data.as_os_str()), ("WDC_PIPE_SUFFIX", OsStr::new(&suffix))];
    let mut mcp = McpClient::start(&target_bin("wdc"), &[], &env);
    greet(&mut mcp, protocol, info("claude-code"));
    let wait = |mcp: &mut McpClient| {
        mcp.send_request("tools/call", serde_json::json!({ "name": "wait_for_message", "arguments": {} }))
    };
    let until_phase = |what: &str, done: &dyn Fn(Phase) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(core.conversation().phase) {
            assert!(Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let listening = || until_phase("the agent never listened", &|p| p == Phase::Listening);

    let first = wait(&mut mcp);
    listening();
    core.write_to_agent("what is big?").expect("a connected agent");
    let r = mcp.response(first).expect("a result");
    assert_eq!(r["structuredContent"]["status"], "message", "{r}");
    assert_eq!(r["structuredContent"]["text"], "what is big?", "{r}");
    let r = mcp.call("reply", serde_json::json!({ "text": "the caches" }));
    assert_eq!(r["structuredContent"]["status"], "shown", "{r}");
    let said: Vec<String> = core.conversation().entries.iter().map(|e| e.text.clone()).collect();
    assert_eq!(said, ["what is big?", "the caches"]);

    // The first wait's last ask still counts for a few seconds: once it no longer does, only the
    // second wait can make the agent listen again.
    until_phase("the first wait's asks never grew old", &|p| p != Phase::Listening);
    let second = wait(&mut mcp);
    listening();
    let r = mcp.call("quarantine", serde_json::json!({}));
    assert_ne!(r["isError"], true, "{r}");
    assert!(!mcp.answered(second), "the wait is still open");
    core.write_to_agent("thanks").expect("a connected agent");
    let r = mcp.response(second).expect("a result");
    assert_eq!(r["structuredContent"]["text"], "thanks", "{r}");
    assert_eq!(mcp.close(), Some(0));
    let _ = server.join();
    wdc_testkit::remove_tree(&data);
}

#[test]
#[ignore]
fn a_typed_message_reaches_the_agent_and_its_reply_reaches_the_app() {
    conversation(Protocol::Handshake, "talk");
}

#[test]
#[ignore]
fn a_typed_message_reaches_a_current_agent_and_its_reply_reaches_the_app() {
    conversation(Protocol::Current, "talk-current");
}
