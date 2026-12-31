//! `wdc mcp` with a client of protocol revision 2026-07-28, which sends no `initialize`, beside
//! the older handshake. Headless and platform-independent.

use std::ffi::OsStr;
use std::path::Path;

use serde_json::{json, Value};
use wdc_testkit::{fresh_dir, guard_assert, McpClient};

fn wdc() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_wdc"))
}

/// A headless server with its own data folder, on a pipe name no app answers.
fn start(name: &str) -> McpClient {
    let data = fresh_dir(&format!("mcp-current-{name}"));
    let suffix = format!("-current-{name}-test-{}", std::process::id());
    McpClient::start(wdc(), &[], &[("WDC_DATA_DIR", data.as_os_str()), ("WDC_PIPE_SUFFIX", OsStr::new(&suffix))])
}

fn info(name: &str) -> Option<Value> {
    Some(json!({ "name": name, "version": "1.0.0" }))
}

#[test]
fn a_current_client_may_call_without_discovering_first() {
    let mut c = start("first-call");
    c.use_current_protocol(info("first-call-client"));
    let r = c.call("quarantine", json!({}));
    guard_assert!(
        "mcp-first-request",
        r["isError"] != true && r["structuredContent"]["app"] == "headless",
        "the first request of the session is a call: {r}"
    );
    assert_eq!(c.close(), Some(0));
}

#[derive(Clone, Copy, PartialEq)]
enum Protocol {
    Current,
    Handshake,
}

/// Opens the session: nothing but the metadata of each request, or `initialize`.
fn greet(c: &mut McpClient, p: Protocol, name: &str) {
    match p {
        Protocol::Current => c.use_current_protocol(info(name)),
        Protocol::Handshake => {
            c.initialize(name);
        }
    }
}

const TOOLS: [&str; 11] =
    ["scan", "tree", "diff", "explain", "system_items", "programs", "plan", "quarantine", "request_apply", "wait_for_message", "reply"];

/// Calls all eleven tools on a fake user's folders; returns each tool's result keys.
fn every_tool(p: Protocol, name: &str) -> Vec<(String, Vec<String>)> {
    let base = fresh_dir(&format!("mcp-current-{name}"));
    let profile = base.join("u");
    let roaming = profile.join("AppData").join("Roaming");
    let local = profile.join("AppData").join("Local");
    let cache = roaming.join("Code").join("CachedData");
    std::fs::create_dir_all(cache.join("x")).unwrap();
    std::fs::create_dir_all(local.join("Temp")).unwrap();
    std::fs::write(cache.join("x").join("blob.bin"), vec![1u8; 2 * 1024 * 1024]).unwrap();
    let data = base.join("data");
    let suffix = format!("-current-{name}-test-{}", std::process::id());
    let mut c = McpClient::start(
        wdc(),
        &[],
        &[
            ("WDC_DATA_DIR", data.as_os_str()),
            ("WDC_PIPE_SUFFIX", OsStr::new(&suffix)),
            ("USERPROFILE", profile.as_os_str()),
            ("APPDATA", roaming.as_os_str()),
            ("LOCALAPPDATA", local.as_os_str()),
            ("TEMP", local.join("Temp").as_os_str()),
        ],
    );
    greet(&mut c, p, name);
    let mut keys: Vec<(String, Vec<String>)> = Vec::new();
    let mut call = |c: &mut McpClient, tool: &str, args: Value| {
        let r = c.call(tool, args);
        assert_ne!(r["isError"], true, "{tool}: {r}");
        let s = r["structuredContent"].clone();
        assert_eq!(s["app"], "headless", "{tool}: {r}");
        keys.retain(|(t, _)| t != tool);
        keys.push((tool.to_string(), s.as_object().unwrap().keys().cloned().collect()));
        s
    };
    let roots = json!({ "roots": [profile.to_string_lossy()] });
    call(&mut c, "scan", roots.clone());
    call(&mut c, "tree", json!({ "path": profile.to_string_lossy() }));
    std::fs::create_dir_all(profile.join("grown")).unwrap();
    std::fs::write(profile.join("grown").join("new.bin"), vec![2u8; 3 * 1024 * 1024]).unwrap();
    call(&mut c, "scan", roots);
    let diff = call(&mut c, "diff", json!({}));
    assert!(diff.to_string().contains("grown"), "{diff}");
    call(&mut c, "explain", json!({ "path": cache.to_string_lossy() }));
    call(&mut c, "system_items", json!({}));
    call(&mut c, "programs", json!({}));
    let plan = call(&mut c, "plan", json!({ "paths": [cache.to_string_lossy()] }));
    assert_eq!(plan["items"].as_array().unwrap().len(), 1, "{plan}");
    call(&mut c, "quarantine", json!({}));
    let asked = call(&mut c, "request_apply", json!({ "plan": plan["hash"] }));
    assert_eq!((&asked["status"], &asked["changed"]), (&json!("needs-human"), &json!(false)), "{asked}");
    assert!(cache.join("x").join("blob.bin").exists(), "nothing moved");
    for (tool, args) in [("wait_for_message", json!({})), ("reply", json!({ "text": "hello" }))] {
        let r = call(&mut c, tool, args);
        assert_eq!(r["status"], "app-closed", "{r}");
    }
    let called: Vec<&str> = keys.iter().map(|(t, _)| t.as_str()).collect();
    assert!(TOOLS.iter().all(|t| called.contains(t)) && called.len() == TOOLS.len(), "{called:?}");
    assert_eq!(c.close(), Some(0));
    wdc_testkit::remove_tree(&base);
    keys.sort();
    keys
}

#[test]
fn a_current_client_discovers_and_lists_the_same_tools() {
    let mut old = start("list-old");
    old.initialize("list-client");
    let expected = old.request("tools/list", json!({}))["tools"].clone();
    assert_eq!(old.close(), Some(0));

    let mut c = start("list-current");
    c.use_current_protocol(info("list-client"));
    let found = c.discover();
    let versions = found["supportedVersions"].as_array().unwrap();
    for v in ["2026-07-28", "2025-06-18"] {
        assert!(versions.contains(&json!(v)), "{found}");
    }
    assert!(found["instructions"].as_str().unwrap().contains("not watching"), "{found}");
    let tools = c.request("tools/list", json!({}))["tools"].clone();
    let names: Vec<_> = tools.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, TOOLS);
    assert_eq!(tools, expected, "the same names, descriptions and schemas");
    assert_eq!(c.close(), Some(0));
}

#[test]
fn every_tool_answers_a_current_client() {
    every_tool(Protocol::Current, "all-current");
}

#[test]
fn every_tool_answers_after_a_handshake() {
    every_tool(Protocol::Handshake, "all-handshake");
}

#[test]
fn both_protocols_answer_with_the_same_keys() {
    assert_eq!(every_tool(Protocol::Current, "keys-current"), every_tool(Protocol::Handshake, "keys-handshake"));
}

/// The scan of one call serves the next: the backend is not chosen again.
#[test]
fn a_current_clients_scan_is_kept_for_its_next_call() {
    let tree = fresh_dir("mcp-current-kept-tree");
    std::fs::create_dir_all(tree.join("cache")).unwrap();
    std::fs::write(tree.join("cache").join("blob.bin"), vec![1u8; 1024 * 1024]).unwrap();
    let mut c = start("kept");
    c.use_current_protocol(info("kept-client"));
    let r = c.call("scan", json!({ "roots": [tree.to_string_lossy()] }));
    assert_ne!(r["isError"], true, "{r}");
    let r = c.call("tree", json!({ "path": tree.to_string_lossy() }));
    guard_assert!("mcp-chosen-once", r["isError"] != true, "`tree` answers from that scan: {r}");
    assert_eq!(r["structuredContent"]["children"][0]["name"], "cache", "{r}");
    assert_eq!(c.close(), Some(0));
    wdc_testkit::remove_tree(&tree);
}

fn eight_first_calls(p: Protocol, name: &str) {
    let mut c = start(name);
    greet(&mut c, p, name);
    let ids: Vec<u64> =
        (0..8).map(|_| c.send_request("tools/call", json!({ "name": "quarantine", "arguments": {} }))).collect();
    for id in ids {
        let r = c.response(id).expect("a result");
        assert_ne!(r["isError"], true, "{r}");
        assert_eq!(r["structuredContent"]["app"], "headless", "{r}");
    }
    assert_eq!(c.close(), Some(0));
}

#[test]
fn eight_first_calls_of_a_current_client_all_answer() {
    eight_first_calls(Protocol::Current, "eight-current");
}

#[test]
fn eight_first_calls_after_a_handshake_all_answer() {
    eight_first_calls(Protocol::Handshake, "eight-handshake");
}

fn odd_names() -> Vec<Value> {
    vec![
        json!({ "name": "", "version": "1" }),
        json!({ "name": "named", "title": "  ", "version": "1" }),
        json!({ "name": "x".repeat(100_000), "version": "1" }),
        json!({ "name": "a\u{7}\"b'\n\r\u{202e}c", "version": "1" }),
    ]
}

fn assert_call_works(c: &mut McpClient) {
    let r = c.call("quarantine", json!({}));
    assert_ne!(r["isError"], true, "{r}");
    assert_eq!(r["structuredContent"]["app"], "headless", "{r}");
}

#[test]
fn any_client_info_of_a_current_client_works() {
    let mut infos: Vec<Option<Value>> = odd_names().into_iter().map(Some).collect();
    infos.push(None);
    infos.push(Some(json!({ "name": "no version" })));
    for (i, info) in infos.into_iter().enumerate() {
        let mut c = start(&format!("name-current-{i}"));
        c.use_current_protocol(info);
        c.discover();
        assert_call_works(&mut c);
        assert_eq!(c.close(), Some(0));
    }
}

#[test]
fn any_client_info_of_a_handshake_works() {
    for (i, info) in odd_names().into_iter().enumerate() {
        let mut c = start(&format!("name-handshake-{i}"));
        c.initialize_with(info);
        assert_call_works(&mut c);
        assert_eq!(c.close(), Some(0));
    }
}

/// What a client does when the answer to `server/discover` took too long for it.
#[test]
fn a_handshake_after_discover_on_the_same_process_works() {
    let mut c = start("fallback");
    c.use_current_protocol(info("fallback-client"));
    c.discover();
    c.use_handshake_protocol();
    let init = c.initialize("fallback-client");
    assert_eq!(init["protocolVersion"], "2025-06-18", "{init}");
    assert!(init["instructions"].as_str().unwrap().contains("not watching"), "{init}");
    assert_call_works(&mut c);
    assert_call_works(&mut c);
    assert_eq!(c.close(), Some(0));
}

#[test]
fn a_client_that_only_discovers_and_leaves_ends_cleanly() {
    let data = fresh_dir("mcp-current-leaves");
    let suffix = format!("-current-leaves-test-{}", std::process::id());
    let mut c = McpClient::start_capturing_stderr(
        wdc(),
        &[],
        &[("WDC_DATA_DIR", data.as_os_str()), ("WDC_PIPE_SUFFIX", OsStr::new(&suffix))],
    );
    c.use_current_protocol(info("leaving-client"));
    c.discover();
    let (code, stderr) = c.close_with_stderr();
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
}

/// Without a request that needs the backend there was no session to serve.
#[test]
fn a_client_that_asks_nothing_and_leaves_ends_as_an_error() {
    for (name, ping) in [("silent", false), ("ping-only", true)] {
        let data = fresh_dir(&format!("mcp-current-{name}"));
        let suffix = format!("-current-{name}-test-{}", std::process::id());
        let mut c = McpClient::start_capturing_stderr(
            wdc(),
            &[],
            &[("WDC_DATA_DIR", data.as_os_str()), ("WDC_PIPE_SUFFIX", OsStr::new(&suffix))],
        );
        if ping {
            c.request("ping", json!({}));
        }
        let (code, stderr) = c.close_with_stderr();
        assert_eq!(code, Some(2), "{name}: {stderr}");
        assert!(stderr.starts_with("wdc mcp: "), "{name}: {stderr}");
    }
}

#[test]
fn a_current_request_without_its_metadata_is_refused_and_the_next_one_works() {
    let mut c = start("no-meta");
    let meta = json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28" });
    for params in [json!({ "name": "quarantine" }), json!({ "name": "quarantine", "_meta": meta })] {
        let e = c.try_request("tools/call", params).expect_err("refused");
        assert_eq!(e["code"], -32602, "{e}");
    }
    c.use_current_protocol(info("no-meta-client"));
    assert_call_works(&mut c);
    assert_eq!(c.close(), Some(0));
}
