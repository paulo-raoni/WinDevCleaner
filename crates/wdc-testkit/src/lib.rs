//! Test fixtures and measurement helpers for WinDevCleaner's Windows CI. Not shipped.
//!
//! Fixtures are built with Windows' own tools or calls (`mklink`, `icacls`, FSCTLs), and
//! expected values are read through APIs other than the scanner's directory enumeration, so a
//! test never checks the scanner against itself.

mod background;
mod bin_search;
#[cfg(windows)]
mod change;
#[cfg(windows)]
mod imp;
pub use background::{judge_background, BackgroundJudgement};
pub use bin_search::find_in_ancestors;
#[cfg(windows)]
pub use change::*;
#[cfg(windows)]
pub use imp::*;

/// A fresh, empty folder for one test: `<WDC_TEST_ROOT or %TEMP%>\wdc-tests\<name>-<pid>`.
pub fn fresh_dir(name: &str) -> std::path::PathBuf {
    let base = std::env::var_os("WDC_TEST_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("wdc-tests");
    let p = base.join(format!("{name}-{}", std::process::id()));
    if p.exists() {
        remove_tree(&p);
    }
    std::fs::create_dir_all(&p).expect("create test folder");
    p
}

/// Removes a test folder without following links inside it (std's remove_dir_all removes
/// junctions and symbolic links themselves, never their targets).
pub fn remove_tree(p: &std::path::Path) {
    let _ = std::fs::remove_dir_all(p);
}

/// A guarded assertion. Its failure message starts with `GUARD-CHECK failed`, which the guard
/// check (ci/guard-check.sh) looks for to confirm a test failed for the guarded reason, not
/// for an unrelated one. The label names the guard(s) the assertion depends on.
#[macro_export]
macro_rules! guard_assert {
    ($guard:literal, $cond:expr, $($arg:tt)+) => {
        if !$cond {
            panic!("GUARD-CHECK failed [{}]: {}", $guard, format!($($arg)+));
        }
    };
}

#[macro_export]
macro_rules! guard_assert_eq {
    ($guard:literal, $left:expr, $right:expr, $($arg:tt)+) => {
        {
            let (l, r) = (&$left, &$right);
            if l != r {
                panic!("GUARD-CHECK failed [{}]: {:?} != {:?}: {}", $guard, l, r, format!($($arg)+));
            }
        }
    };
}

/// A minimal MCP client over stdio, written from the protocol (JSON-RPC 2.0, one message per
/// line), independent of the server's SDK, so tests check the real wire format.
///
/// It starts in the protocol with an `initialize` handshake (`2025-06-18`). After
/// [`McpClient::use_current_protocol`] it speaks `2026-07-28`: no handshake, and every request
/// carries its `_meta`.
pub struct McpClient {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    stdout: std::io::BufReader<std::process::ChildStdout>,
    next_id: u64,
    /// `Some` in the current protocol; the inner value is `clientInfo`, which may be left out.
    current: Option<Option<serde_json::Value>>,
    /// Answers read while waiting for another id.
    answers: std::collections::HashMap<u64, serde_json::Value>,
}

/// The `_meta` keys every request of protocol `2026-07-28` carries.
const PROTOCOL_VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CLIENT_CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const CLIENT_INFO_KEY: &str = "io.modelcontextprotocol/clientInfo";

impl McpClient {
    /// Starts `wdc mcp` with extra environment variables.
    pub fn start(wdc: &std::path::Path, args: &[&str], env: &[(&str, &std::ffi::OsStr)]) -> McpClient {
        Self::spawn(wdc, args, env, std::process::Stdio::inherit())
    }

    /// Like [`McpClient::start`], keeping stderr for [`McpClient::close_with_stderr`].
    pub fn start_capturing_stderr(wdc: &std::path::Path, args: &[&str], env: &[(&str, &std::ffi::OsStr)]) -> McpClient {
        Self::spawn(wdc, args, env, std::process::Stdio::piped())
    }

    fn spawn(wdc: &std::path::Path, args: &[&str], env: &[(&str, &std::ffi::OsStr)], stderr: std::process::Stdio) -> McpClient {
        let mut cmd = std::process::Command::new(wdc);
        cmd.arg("mcp").args(args).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(stderr);
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().expect("start wdc mcp");
        let stdin = child.stdin.take().unwrap();
        let stdout = std::io::BufReader::new(child.stdout.take().unwrap());
        McpClient { child, stdin, stdout, next_id: 1, current: None, answers: Default::default() }
    }

    /// The process id of `wdc mcp`.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// From here on every request speaks protocol `2026-07-28`, naming the client by
    /// `client_info` (any JSON value) or not at all.
    pub fn use_current_protocol(&mut self, client_info: Option<serde_json::Value>) {
        self.current = Some(client_info);
    }

    /// From here on requests carry no `_meta`, as in the protocol with a handshake.
    pub fn use_handshake_protocol(&mut self) {
        self.current = None;
    }

    fn send(&mut self, v: &serde_json::Value) {
        use std::io::Write;
        writeln!(self.stdin, "{v}").expect("write to wdc mcp");
        self.stdin.flush().unwrap();
    }

    /// Sends a request without reading anything; returns its id for [`McpClient::response`].
    pub fn send_request(&mut self, method: &str, mut params: serde_json::Value) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        if let Some(info) = &self.current {
            let mut meta = serde_json::Map::new();
            meta.insert(PROTOCOL_VERSION_KEY.into(), "2026-07-28".into());
            meta.insert(CLIENT_CAPABILITIES_KEY.into(), serde_json::json!({}));
            if let Some(info) = info {
                meta.insert(CLIENT_INFO_KEY.into(), info.clone());
            }
            params["_meta"] = serde_json::Value::Object(meta);
        }
        self.send(&serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        id
    }

    /// Waits for the answer to request `id`: its `result`, or the JSON-RPC error.
    pub fn response(&mut self, id: u64) -> Result<serde_json::Value, serde_json::Value> {
        use std::io::BufRead;
        loop {
            if let Some(v) = self.answers.remove(&id) {
                return match v.get("error") {
                    Some(e) => Err(e.clone()),
                    None => Ok(v["result"].clone()),
                };
            }
            let mut line = String::new();
            let n = self.stdout.read_line(&mut line).expect("read from wdc mcp");
            assert!(n > 0, "wdc mcp closed stdout");
            let v: serde_json::Value = serde_json::from_str(&line).expect("JSON-RPC message");
            if let Some(other) = v.get("id").and_then(|i| i.as_u64()) {
                self.answers.insert(other, v);
            }
        }
    }

    /// Whether the answer to `id` has already been read, while waiting for another one.
    pub fn answered(&self, id: u64) -> bool {
        self.answers.contains_key(&id)
    }

    /// Sends a request and returns its `result` or its JSON-RPC error.
    pub fn try_request(&mut self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, serde_json::Value> {
        let id = self.send_request(method, params);
        self.response(id)
    }

    /// Sends a request and returns its `result` (panics on a JSON-RPC error).
    pub fn request(&mut self, method: &str, params: serde_json::Value) -> serde_json::Value {
        match self.try_request(method, params) {
            Ok(r) => r,
            Err(e) => panic!("{method} failed: {e}"),
        }
    }

    pub fn notify(&mut self, method: &str) {
        self.send(&serde_json::json!({ "jsonrpc": "2.0", "method": method }));
    }

    /// `initialize` + `notifications/initialized`, as a client named `name`.
    pub fn initialize(&mut self, name: &str) -> serde_json::Value {
        self.initialize_with(serde_json::json!({ "name": name, "version": "1.0.0" }))
    }

    /// `initialize` + `notifications/initialized` with any `clientInfo`.
    pub fn initialize_with(&mut self, client_info: serde_json::Value) -> serde_json::Value {
        let r = self.request(
            "initialize",
            serde_json::json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": client_info
            }),
        );
        self.notify("notifications/initialized");
        r
    }

    /// `server/discover` (current protocol).
    pub fn discover(&mut self) -> serde_json::Value {
        self.request("server/discover", serde_json::json!({}))
    }

    /// `tools/call`; returns the result object (with `isError` and `structuredContent`).
    pub fn call(&mut self, tool: &str, args: serde_json::Value) -> serde_json::Value {
        self.request("tools/call", serde_json::json!({ "name": tool, "arguments": args }))
    }

    /// Closes stdin and waits for the server to exit.
    pub fn close(mut self) -> Option<i32> {
        drop(self.stdin);
        self.child.wait().ok().and_then(|s| s.code())
    }

    /// [`McpClient::close`], with what the server wrote to stderr.
    pub fn close_with_stderr(mut self) -> (Option<i32>, String) {
        use std::io::Read;
        drop(self.stdin);
        let mut err = String::new();
        if let Some(mut s) = self.child.stderr.take() {
            s.read_to_string(&mut err).expect("read stderr");
        }
        (self.child.wait().ok().and_then(|s| s.code()), err)
    }
}
