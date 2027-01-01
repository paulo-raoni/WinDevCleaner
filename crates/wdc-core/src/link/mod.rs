//! The link between `wdc mcp` and the open app (plan, section 4.6).
//!
//! `wdc mcp` connects to the app through a local named pipe that only the same Windows user
//! can open; every agent call then goes through the app, which shows it in its activity
//! panel. The human can pause the agent (its calls wait) or disconnect it (it gets an error,
//! and new agent connections are refused until the human allows them again).
//!
//! Wire format: one JSON object per line, in both directions.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

#[cfg(windows)]
pub mod pipe;

/// Message from `wdc mcp` to the app.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    Hello { client: String, client_version: String },
    Call { id: u64, tool: String, args: serde_json::Value },
    Bye,
}

/// Message from the app to `wdc mcp`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Welcome { app_version: String },
    Refused { reason: String },
    Result { id: u64, ok: bool, result: serde_json::Value, error: Option<String> },
    Disconnected { reason: String },
}

/// Reason given to an agent the human disconnected.
pub const DISCONNECTED_BY_HUMAN: &str = "disconnected by the user in the WinDevCleaner app";
/// Reason given when the human has refused new agent connections.
pub const REFUSED_BY_HUMAN: &str =
    "agent connections are turned off in the WinDevCleaner app (the user disconnected an agent)";
/// Reason given when another agent is already connected.
pub const REFUSED_BUSY: &str = "another agent is connected to the WinDevCleaner app";

/// A line-oriented, bidirectional connection.
pub trait LineConn {
    /// Waits up to `timeout` for one line. `Ok(None)` on timeout; an error when the peer
    /// is gone.
    fn poll_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>>;
    fn send_line(&mut self, line: &str) -> std::io::Result<()>;
}

impl<T: LineConn + ?Sized> LineConn for Box<T> {
    fn poll_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>> {
        (**self).poll_line(timeout)
    }
    fn send_line(&mut self, line: &str) -> std::io::Result<()> {
        (**self).send_line(line)
    }
}

/// What the human sees and controls about agents. Shared by the app's window and the link.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkState {
    /// Name of the connected agent, as its MCP client reports it.
    pub client: Option<String>,
    pub paused: bool,
    /// The human disconnected an agent; new connections are refused until allowed again.
    pub refusing: bool,
}

#[derive(Default)]
struct Inner {
    state: LinkState,
    disconnect: bool,
    session: u64,
}

/// Pause / disconnect controls, driven by the app's buttons.
#[derive(Default)]
pub struct LinkControl {
    inner: Mutex<Inner>,
    cancel: Arc<AtomicBool>,
}

impl LinkControl {
    pub fn new() -> Arc<LinkControl> {
        Arc::new(LinkControl::default())
    }

    pub fn state(&self) -> LinkState {
        self.inner.lock().unwrap().state.clone()
    }

    /// "Pause agent": the agent's next calls wait until resumed.
    pub fn pause(&self) {
        self.inner.lock().unwrap().state.paused = true;
    }

    /// "Resume agent".
    pub fn resume(&self) {
        self.inner.lock().unwrap().state.paused = false;
    }

    /// "Disconnect agent": the connected agent gets an error, a running call is cancelled,
    /// and new agent connections are refused until [`LinkControl::allow`].
    pub fn disconnect(&self) {
        let mut i = self.inner.lock().unwrap();
        i.state.refusing = true;
        i.state.paused = false;
        if i.state.client.is_some() {
            i.disconnect = true;
            self.cancel.store(true, Ordering::SeqCst);
        }
    }

    /// "Allow agent connections" after a disconnect.
    pub fn allow(&self) {
        self.inner.lock().unwrap().state.refusing = false;
    }

    /// Cancellation flag for the running call; set when the human disconnects the agent.
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    fn attach(&self, client: &str) -> Result<u64, &'static str> {
        let mut i = self.inner.lock().unwrap();
        if i.state.refusing {
            return Err(REFUSED_BY_HUMAN);
        }
        if i.state.client.is_some() {
            return Err(REFUSED_BUSY);
        }
        i.state.client = Some(client.to_string());
        i.state.paused = false;
        i.disconnect = false;
        i.session += 1;
        self.cancel.store(false, Ordering::SeqCst);
        Ok(i.session)
    }

    fn detach(&self, session: u64) {
        let mut i = self.inner.lock().unwrap();
        if i.session == session {
            i.state.client = None;
            i.state.paused = false;
            i.disconnect = false;
        }
    }

    fn disconnect_requested(&self) -> bool {
        self.inner.lock().unwrap().disconnect
    }

    fn paused(&self) -> bool {
        self.inner.lock().unwrap().state.paused
    }

    /// `paused` and `disconnect`, read together.
    fn gate(&self) -> (bool, bool) {
        let i = self.inner.lock().unwrap();
        (i.state.paused, i.disconnect)
    }
}

/// The app's side of a session: shows the agent's activity and runs its calls.
pub trait AgentHandler: Send + Sync {
    fn connected(&self, client: &str);
    fn disconnected(&self, client: &str, reason: &str);
    /// A call arrived; returns the activity entry id.
    fn call_started(&self, client: &str, tool: &str, args: &serde_json::Value, waiting: bool) -> u64;
    /// A call that was waiting for a paused agent now runs.
    fn call_resumed(&self, entry: u64);
    /// Runs the call. `cancel` is set if the human disconnects the agent meanwhile.
    fn call(&self, tool: &str, args: &serde_json::Value, cancel: &AtomicBool) -> Result<serde_json::Value, String>;
    fn call_finished(&self, entry: u64, result: &Result<serde_json::Value, String>);
    /// `wdc mcp` asks for a message on behalf of a waiting agent. It is no call of the agent:
    /// no activity entry, and it does not wait at the pause gate.
    fn wait_asked(&self, _args: &serde_json::Value) -> Result<serde_json::Value, String> {
        Err(format!("unknown tool `{}`", crate::tools::WAIT_FOR_MESSAGE))
    }
    /// The answer of the last [`AgentHandler::wait_asked`] did not reach the agent.
    fn wait_not_given(&self) {}
    /// The session's poll brought nothing.
    fn idle(&self) {}
}

fn send(conn: &mut dyn LineConn, msg: &ServerMsg) -> std::io::Result<()> {
    conn.send_line(&serde_json::to_string(msg).expect("message serializes"))
}

fn answer(id: u64, result: Result<serde_json::Value, String>) -> ServerMsg {
    match result {
        Ok(v) => ServerMsg::Result { id, ok: true, result: v, error: None },
        Err(e) => ServerMsg::Result { id, ok: false, result: serde_json::Value::Null, error: Some(e) },
    }
}

const CLOSED: &str = "the agent closed the connection";
const ENDED: &str = "the agent ended the session";
const INVALID: &str = "the agent sent an invalid message";

/// The most lines kept for later while a call waits at the pause gate.
const QUEUE_LIMIT: usize = 64;

/// How the wait of a paused agent's call ended.
enum Gate {
    Run,
    Disconnected,
    /// The session is over, for this reason; the call is not run.
    Over(&'static str),
}

/// Why the client is gone, if this poll says it is.
fn client_gone(polled: &std::io::Result<Option<String>>) -> Option<&'static str> {
    match polled {
        Err(_) => Some(CLOSED),
        Ok(Some(line)) if matches!(serde_json::from_str::<ClientMsg>(line), Ok(ClientMsg::Bye)) => Some(ENDED),
        Ok(_) => None,
    }
}

/// Holds a paused agent's call until the human resumes or disconnects, or the client leaves.
/// The connection is read meanwhile; other lines are queued, in order, for after the call.
fn wait_at_gate(conn: &mut dyn LineConn, control: &LinkControl, queued: &mut VecDeque<String>) -> Gate {
    loop {
        let (paused, disconnect) = control.gate();
        if disconnect {
            return Gate::Disconnected;
        }
        // One last short look after a resume: the client may have left just before it.
        let polled = conn.poll_line(Duration::from_millis(if paused { 100 } else { 1 }));
        // GUARD-BEGIN(pause-client-gone)
        if let Some(reason) = client_gone(&polled) {
            return Gate::Over(reason);
        }
        // GUARD-END(pause-client-gone)
        if let Ok(Some(line)) = polled {
            // GUARD-BEGIN(pause-queue-limit)
            if queued.len() == QUEUE_LIMIT {
                return Gate::Over(INVALID);
            }
            // GUARD-END(pause-queue-limit)
            queued.push_back(line);
            continue;
        }
        if !paused {
            // GUARD-BEGIN(pause-last-look)
            if control.disconnect_requested() {
                return Gate::Disconnected;
            }
            // GUARD-END(pause-last-look)
            return Gate::Run;
        }
    }
}

/// Serves one connected agent until it leaves or the human disconnects it.
pub fn serve_session(conn: &mut dyn LineConn, control: &LinkControl, handler: &dyn AgentHandler) {
    // The first line must be a hello, within a few seconds.
    let deadline = Instant::now() + Duration::from_secs(10);
    let client = loop {
        if Instant::now() > deadline {
            return;
        }
        match conn.poll_line(Duration::from_millis(200)) {
            Ok(Some(line)) => match serde_json::from_str::<ClientMsg>(&line) {
                Ok(ClientMsg::Hello { client, .. }) => {
                    let name: String = client.chars().filter(|c| !c.is_control()).take(80).collect();
                    break if name.trim().is_empty() { "unnamed MCP client".to_string() } else { name };
                }
                _ => return,
            },
            Ok(None) => continue,
            Err(_) => return,
        }
    };
    let session = match control.attach(&client) {
        Ok(s) => s,
        Err(reason) => {
            let _ = send(conn, &ServerMsg::Refused { reason: reason.to_string() });
            return;
        }
    };
    if send(conn, &ServerMsg::Welcome { app_version: crate::VERSION.to_string() }).is_err() {
        control.detach(session);
        return;
    }
    handler.connected(&client);

    // Lines read while a call waited at the pause gate.
    let mut queued: VecDeque<String> = VecDeque::new();
    let reason = loop {
        // GUARD-BEGIN(link-disconnect-first)
        if control.disconnect_requested() {
            let _ = send(conn, &ServerMsg::Disconnected { reason: DISCONNECTED_BY_HUMAN.to_string() });
            break DISCONNECTED_BY_HUMAN.to_string();
        }
        // GUARD-END(link-disconnect-first)
        let line = match queued.pop_front() {
            Some(l) => l,
            None => match conn.poll_line(Duration::from_millis(100)) {
                Ok(Some(l)) => l,
                Ok(None) => {
                    handler.idle();
                    continue;
                }
                Err(_) => break CLOSED.to_string(),
            },
        };
        match serde_json::from_str::<ClientMsg>(&line) {
            // A wait is answered at once: no activity entry, no repaint, no pause gate.
            // GUARD-BEGIN(talk-no-entry)
            Ok(ClientMsg::Call { id, tool, args }) if tool == crate::tools::WAIT_FOR_MESSAGE => {
                let mut result = handler.wait_asked(&args);
                if control.disconnect_requested() {
                    handler.wait_not_given();
                    result = Err(DISCONNECTED_BY_HUMAN.to_string());
                }
                if send(conn, &answer(id, result)).is_err() {
                    handler.wait_not_given();
                    break CLOSED.to_string();
                }
            }
            // GUARD-END(talk-no-entry)
            Ok(ClientMsg::Call { id, tool, args }) => {
                let paused = control.paused();
                let entry = handler.call_started(&client, &tool, &args, paused);
                // A paused agent's calls wait here until the human resumes or disconnects.
                // GUARD-BEGIN(pause-gate)
                if paused {
                    match wait_at_gate(conn, control, &mut queued) {
                        Gate::Run => handler.call_resumed(entry),
                        Gate::Disconnected => {
                            let err = Err(DISCONNECTED_BY_HUMAN.to_string());
                            handler.call_finished(entry, &err);
                            let _ = send(conn, &answer(id, err));
                            continue;
                        }
                        Gate::Over(reason) => {
                            handler.call_finished(entry, &Err(reason.to_string()));
                            break reason.to_string();
                        }
                    }
                }
                // GUARD-END(pause-gate)
                let cancel = control.cancel_flag();
                let mut result = handler.call(&tool, &args, &cancel);
                if control.disconnect_requested() {
                    result = Err(DISCONNECTED_BY_HUMAN.to_string());
                }
                handler.call_finished(entry, &result);
                if send(conn, &answer(id, result)).is_err() {
                    break CLOSED.to_string();
                }
            }
            Ok(ClientMsg::Bye) => break ENDED.to_string(),
            Ok(ClientMsg::Hello { .. }) | Err(_) => {
                break INVALID.to_string();
            }
        }
    };
    handler.disconnected(&client, &reason);
    control.detach(session);
}

/// The `wdc mcp` side: sends calls to the app and waits for results.
pub struct Client<C: LineConn> {
    conn: C,
    next_id: u64,
    gone: Option<String>,
}

/// How a call through the app ended.
#[derive(Debug, PartialEq)]
pub enum CallOutcome {
    Ok(serde_json::Value),
    Failed(String),
    /// The app disconnected this agent or went away; every later call fails the same way.
    Gone(String),
}

impl<C: LineConn> Client<C> {
    /// Says hello. `Err` carries the app's refusal reason or the I/O error.
    pub fn handshake(mut conn: C, client: &str) -> Result<Client<C>, String> {
        let hello = ClientMsg::Hello { client: client.to_string(), client_version: crate::VERSION.to_string() };
        conn.send_line(&serde_json::to_string(&hello).unwrap()).map_err(|e| e.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if Instant::now() > deadline {
                return Err("the WinDevCleaner app did not answer".into());
            }
            match conn.poll_line(Duration::from_millis(200)) {
                Ok(Some(line)) => {
                    return match serde_json::from_str::<ServerMsg>(&line) {
                        Ok(ServerMsg::Welcome { .. }) => Ok(Client { conn, next_id: 1, gone: None }),
                        Ok(ServerMsg::Refused { reason }) => Err(reason),
                        _ => Err("unexpected answer from the WinDevCleaner app".into()),
                    }
                }
                Ok(None) => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    /// Sends a call and waits for its result (a paused agent waits here).
    pub fn call(&mut self, tool: &str, args: serde_json::Value) -> CallOutcome {
        if let Some(r) = &self.gone {
            return CallOutcome::Gone(r.clone());
        }
        let id = self.next_id;
        self.next_id += 1;
        let msg = ClientMsg::Call { id, tool: tool.to_string(), args };
        if let Err(e) = self.conn.send_line(&serde_json::to_string(&msg).unwrap()) {
            return self.gone(format!("the WinDevCleaner app closed the connection ({e})"));
        }
        loop {
            match self.conn.poll_line(Duration::from_millis(500)) {
                Ok(Some(line)) => match serde_json::from_str::<ServerMsg>(&line) {
                    Ok(ServerMsg::Result { id: rid, ok, result, error }) if rid == id => {
                        if !ok && error.as_deref() == Some(DISCONNECTED_BY_HUMAN) {
                            return self.gone(DISCONNECTED_BY_HUMAN.to_string());
                        }
                        return if ok {
                            CallOutcome::Ok(result)
                        } else {
                            CallOutcome::Failed(error.unwrap_or_else(|| "failed".into()))
                        };
                    }
                    Ok(ServerMsg::Disconnected { reason }) => return self.gone(reason),
                    _ => continue,
                },
                Ok(None) => continue,
                Err(e) => return self.gone(format!("the WinDevCleaner app closed the connection ({e})")),
            }
        }
    }

    fn gone(&mut self, reason: String) -> CallOutcome {
        self.gone = Some(reason.clone());
        CallOutcome::Gone(reason)
    }

    pub fn bye(&mut self) {
        let _ = self.conn.send_line(&serde_json::to_string(&ClientMsg::Bye).unwrap());
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;

    /// A socket pair stands in for the named pipe in these platform-independent tests; the
    /// pipe itself is tested on Windows (tests/pipe.rs).
    struct Sock {
        reader: BufReader<UnixStream>,
        writer: UnixStream,
    }
    impl LineConn for Sock {
        fn poll_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>> {
            self.reader.get_ref().set_read_timeout(Some(timeout))?;
            let mut s = String::new();
            match self.reader.read_line(&mut s) {
                Ok(0) => Err(std::io::ErrorKind::UnexpectedEof.into()),
                Ok(_) => Ok(Some(s.trim_end().to_string())),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => Ok(None),
                Err(e) => Err(e),
            }
        }
        fn send_line(&mut self, line: &str) -> std::io::Result<()> {
            writeln!(self.writer, "{line}")
        }
    }
    fn pair() -> (Sock, Sock) {
        let (a, b) = UnixStream::pair().unwrap();
        (
            Sock { reader: BufReader::new(a.try_clone().unwrap()), writer: a },
            Sock { reader: BufReader::new(b.try_clone().unwrap()), writer: b },
        )
    }

    struct Echo {
        log: Mutex<Vec<String>>,
    }
    impl AgentHandler for Echo {
        fn connected(&self, client: &str) {
            self.log.lock().unwrap().push(format!("connected {client}"));
        }
        fn disconnected(&self, client: &str, reason: &str) {
            self.log.lock().unwrap().push(format!("disconnected {client}: {reason}"));
        }
        fn call_started(&self, _: &str, tool: &str, _: &serde_json::Value, waiting: bool) -> u64 {
            self.log.lock().unwrap().push(format!("start {tool} waiting={waiting}"));
            1
        }
        fn call_resumed(&self, _: u64) {
            self.log.lock().unwrap().push("resumed".into());
        }
        fn call(&self, tool: &str, args: &serde_json::Value, _: &AtomicBool) -> Result<serde_json::Value, String> {
            Ok(serde_json::json!({ "tool": tool, "args": args }))
        }
        fn call_finished(&self, _: u64, _: &Result<serde_json::Value, String>) {}
    }

    #[test]
    fn calls_round_trip_and_disconnect_refuses_new_agents() {
        let control = LinkControl::new();
        let handler = Arc::new(Echo { log: Mutex::new(vec![]) });
        let (mut server_side, client_side) = pair();
        let (c2, h2) = (control.clone(), handler.clone());
        let t = std::thread::spawn(move || serve_session(&mut server_side, &c2, h2.as_ref()));
        let mut client = Client::handshake(client_side, "Test Agent").unwrap();
        assert_eq!(control.state().client.as_deref(), Some("Test Agent"));
        match client.call("scan", serde_json::json!({"x": 1})) {
            CallOutcome::Ok(v) => assert_eq!(v["tool"], "scan"),
            other => panic!("{other:?}"),
        }
        control.disconnect();
        t.join().unwrap();
        assert!(matches!(client.call("scan", serde_json::json!({})), CallOutcome::Gone(_)));
        assert_eq!(control.state().client, None);

        // A new agent is refused until the human allows connections again.
        let (mut s2, c2side) = pair();
        let c3 = control.clone();
        let h3 = handler.clone();
        let t = std::thread::spawn(move || serve_session(&mut s2, &c3, h3.as_ref()));
        assert_eq!(Client::handshake(c2side, "Other").err().as_deref(), Some(REFUSED_BY_HUMAN));
        t.join().unwrap();
        control.allow();
        assert!(!control.state().refusing);
    }

    #[test]
    fn a_handler_without_waits_answers_as_an_old_app() {
        let control = LinkControl::new();
        let handler = Arc::new(Echo { log: Mutex::new(vec![]) });
        let (mut server_side, client_side) = pair();
        let (c2, h2) = (control.clone(), handler.clone());
        let t = std::thread::spawn(move || serve_session(&mut server_side, &c2, h2.as_ref()));
        let mut client = Client::handshake(client_side, "Test Agent").unwrap();
        let got = client.call(crate::tools::WAIT_FOR_MESSAGE, serde_json::json!({ "do": "ask" }));
        assert_eq!(got, CallOutcome::Failed("unknown tool `wait_for_message`".into()));
        client.bye();
        t.join().unwrap();
    }
}

/// The tests of a wait through the session: on every platform, over lines in memory.
#[cfg(test)]
mod wait_tests {
    use super::*;
    use std::sync::mpsc;

    struct Line {
        rx: mpsc::Receiver<String>,
        tx: mpsc::Sender<String>,
    }
    impl LineConn for Line {
        fn poll_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>> {
            match self.rx.recv_timeout(timeout) {
                Ok(line) => Ok(Some(line)),
                Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
                Err(mpsc::RecvTimeoutError::Disconnected) => Err(std::io::ErrorKind::UnexpectedEof.into()),
            }
        }
        fn send_line(&mut self, line: &str) -> std::io::Result<()> {
            self.tx.send(line.to_string()).map_err(|_| std::io::ErrorKind::BrokenPipe.into())
        }
    }
    fn pair() -> (Line, Line) {
        let ((to_server, from_client), (to_client, from_server)) = (mpsc::channel(), mpsc::channel());
        (Line { rx: from_client, tx: to_client }, Line { rx: from_server, tx: to_server })
    }

    /// Records what reached the app of waits and calls.
    #[derive(Default)]
    struct Waiting {
        log: Mutex<Vec<String>>,
        /// Disconnects while a wait is being answered.
        disconnect: Mutex<Option<Arc<LinkControl>>>,
    }
    impl Waiting {
        fn note(&self, s: String) {
            self.log.lock().unwrap().push(s);
        }
    }
    impl AgentHandler for Waiting {
        fn connected(&self, _: &str) {}
        fn disconnected(&self, _: &str, _: &str) {
            self.note("disconnected".into());
        }
        fn call_started(&self, _: &str, tool: &str, _: &serde_json::Value, _: bool) -> u64 {
            self.note(format!("start {tool}"));
            1
        }
        fn call_resumed(&self, _: u64) {}
        fn call(&self, _: &str, _: &serde_json::Value, _: &AtomicBool) -> Result<serde_json::Value, String> {
            Err("not a wait".into())
        }
        fn call_finished(&self, _: u64, _: &Result<serde_json::Value, String>) {}
        fn wait_asked(&self, args: &serde_json::Value) -> Result<serde_json::Value, String> {
            self.note(format!("asked {args}"));
            if let Some(control) = self.disconnect.lock().unwrap().as_ref() {
                control.disconnect();
            }
            Ok(serde_json::json!({ "status": "nothing" }))
        }
        fn wait_not_given(&self) {
            self.note("not given".into());
        }
    }

    #[test]
    fn a_wait_makes_no_entry_and_does_not_stop_at_the_pause() {
        let control = LinkControl::new();
        let handler = Arc::new(Waiting::default());
        let (mut server_side, client_side) = pair();
        let (c2, h2) = (control.clone(), handler.clone());
        let t = std::thread::spawn(move || serve_session(&mut server_side, &c2, h2.as_ref()));
        let mut client = Client::handshake(client_side, "Test Agent").unwrap();
        control.pause();
        // Resumes after a while in any case, so that a wait stuck at the gate does not hang.
        let watchdog = control.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(20));
            watchdog.resume();
        });
        let ask = serde_json::json!({ "do": "ask" });
        let got = client.call(crate::tools::WAIT_FOR_MESSAGE, ask);
        let log = handler.log.lock().unwrap().clone();
        wdc_testkit::guard_assert!(
            "talk-no-entry",
            !log.iter().any(|l| l.starts_with("start ")) && control.state().paused,
            "a wait makes no activity entry and does not wait at the pause: {log:?}"
        );
        assert_eq!(got, CallOutcome::Ok(serde_json::json!({ "status": "nothing" })));
        assert_eq!(log, [r#"asked {"do":"ask"}"#]);

        *handler.disconnect.lock().unwrap() = Some(control.clone());
        let got = client.call(crate::tools::WAIT_FOR_MESSAGE, serde_json::json!({ "do": "ask" }));
        assert!(matches!(got, CallOutcome::Gone(_)), "{got:?}");
        t.join().unwrap();
        let log = handler.log.lock().unwrap().clone();
        assert_eq!(log[2..], ["not given".to_string(), "disconnected".to_string()]);
    }
}

/// The tests of a paused session and its client, over lines in memory.
#[cfg(test)]
mod pause_tests {
    use super::*;
    use std::sync::mpsc;
    use wdc_testkit::guard_assert;

    const DEADLINE: Duration = Duration::from_secs(10);

    struct Line {
        rx: mpsc::Receiver<String>,
        tx: mpsc::Sender<String>,
        /// Told of each line the session reads.
        read: Option<mpsc::Sender<String>>,
    }
    impl LineConn for Line {
        fn poll_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>> {
            match self.rx.recv_timeout(timeout) {
                Ok(line) => {
                    if let Some(read) = &self.read {
                        let _ = read.send(line.clone());
                    }
                    Ok(Some(line))
                }
                Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
                Err(mpsc::RecvTimeoutError::Disconnected) => Err(std::io::ErrorKind::UnexpectedEof.into()),
            }
        }
        fn send_line(&mut self, line: &str) -> std::io::Result<()> {
            self.tx.send(line.to_string()).map_err(|_| std::io::ErrorKind::BrokenPipe.into())
        }
    }

    /// Records, in order, what reached the app.
    #[derive(Default)]
    struct App {
        log: Mutex<Vec<String>>,
    }
    impl App {
        fn note(&self, s: String) {
            self.log.lock().unwrap().push(s);
        }
        fn log(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }
        /// Whether anything ran or was resumed.
        fn ran(&self) -> bool {
            self.log().iter().any(|l| l == "resumed" || l.starts_with("run "))
        }
    }
    impl AgentHandler for App {
        fn connected(&self, _: &str) {}
        fn disconnected(&self, _: &str, reason: &str) {
            self.note(format!("disconnected: {reason}"));
        }
        fn call_started(&self, _: &str, tool: &str, _: &serde_json::Value, _: bool) -> u64 {
            self.note(format!("start {tool}"));
            1
        }
        fn call_resumed(&self, _: u64) {
            self.note("resumed".into());
        }
        fn call(&self, tool: &str, _: &serde_json::Value, _: &AtomicBool) -> Result<serde_json::Value, String> {
            self.note(format!("run {tool}"));
            Ok(serde_json::Value::Null)
        }
        fn call_finished(&self, _: u64, r: &Result<serde_json::Value, String>) {
            self.note(format!("finished ok={}", r.is_ok()));
        }
    }

    /// Lets a waiting call go when the test ends, also by a failed assertion.
    struct Release(Arc<LinkControl>);
    impl Drop for Release {
        fn drop(&mut self) {
            self.0.resume();
        }
    }

    /// A session on its own thread, and the client's end of its connection.
    struct Session {
        client: Line,
        over: mpsc::Receiver<()>,
        read: mpsc::Receiver<String>,
        thread: std::thread::JoinHandle<()>,
    }

    fn line(msg: ClientMsg) -> String {
        serde_json::to_string(&msg).unwrap()
    }

    fn call(id: u64, tool: &str) -> String {
        line(ClientMsg::Call { id, tool: tool.into(), args: serde_json::Value::Null })
    }

    fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
        let deadline = Instant::now() + DEADLINE;
        while !done() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A connected client whose call of `scan` waits at the pause gate.
    fn paused_call(control: &Arc<LinkControl>, app: &Arc<App>) -> Session {
        let ((to_server, from_client), (to_client, from_server)) = (mpsc::channel(), mpsc::channel());
        let (read_tx, read) = mpsc::channel();
        let mut served = Line { rx: from_client, tx: to_client, read: Some(read_tx) };
        let mut client = Line { rx: from_server, tx: to_server, read: None };
        let (over_tx, over) = mpsc::channel();
        let (c, a) = (control.clone(), app.clone());
        let thread = std::thread::spawn(move || {
            serve_session(&mut served, &c, a.as_ref());
            let _ = over_tx.send(());
        });
        client.send_line(&line(ClientMsg::Hello { client: "Test Agent".into(), client_version: "1".into() })).unwrap();
        assert!(client.poll_line(DEADLINE).unwrap().is_some(), "no welcome");
        control.pause();
        client.send_line(&call(1, "scan")).unwrap();
        wait_for("the call to reach the app", || app.log() == ["start scan"]);
        Session { client, over, read, thread }
    }

    #[test]
    fn a_paused_session_ends_when_its_client_leaves_and_another_can_attach() {
        let (control, app) = (LinkControl::new(), Arc::new(App::default()));
        let _release = Release(control.clone());
        let s = paused_call(&control, &app);
        drop(s.client);
        let over = s.over.recv_timeout(DEADLINE);
        guard_assert!("pause-client-gone", over.is_ok(), "the session of a client that left goes on: {:?}", app.log());
        s.thread.join().unwrap();
        assert_eq!(control.state(), LinkState::default());
        control.resume();
        assert_eq!(app.log(), ["start scan", "finished ok=false", "disconnected: the agent closed the connection"]);

        // A second client attaches and its call runs.
        let second = paused_call_after(&control, &app);
        assert_eq!(second, ["start tree", "run tree", "finished ok=true"]);
    }

    /// What the app records of a call by a client that attaches now.
    fn paused_call_after(control: &Arc<LinkControl>, app: &Arc<App>) -> Vec<String> {
        let before = app.log().len();
        let ((to_server, from_client), (to_client, from_server)) = (mpsc::channel(), mpsc::channel());
        let mut served = Line { rx: from_client, tx: to_client, read: None };
        let conn = Line { rx: from_server, tx: to_server, read: None };
        let (c, a) = (control.clone(), app.clone());
        let thread = std::thread::spawn(move || serve_session(&mut served, &c, a.as_ref()));
        let mut client = Client::handshake(conn, "Second").unwrap();
        assert_eq!(client.call("tree", serde_json::Value::Null), CallOutcome::Ok(serde_json::Value::Null));
        let got = app.log()[before..].to_vec();
        client.bye();
        thread.join().unwrap();
        got
    }

    /// The client leaves and the resume comes before the next poll, without any timing.
    #[test]
    fn a_resume_right_after_the_client_left_runs_nothing() {
        struct Leaving {
            polls: u32,
            control: Arc<LinkControl>,
        }
        impl LineConn for Leaving {
            fn poll_line(&mut self, _: Duration) -> std::io::Result<Option<String>> {
                self.polls += 1;
                match self.polls {
                    1 => Ok(Some(line(ClientMsg::Hello { client: "Gone".into(), client_version: "1".into() }))),
                    2 => {
                        self.control.pause();
                        Ok(Some(call(1, "scan")))
                    }
                    // Here the client leaves, and the person resumes.
                    3 => {
                        self.control.resume();
                        Ok(None)
                    }
                    _ => Err(std::io::ErrorKind::UnexpectedEof.into()),
                }
            }
            fn send_line(&mut self, _: &str) -> std::io::Result<()> {
                Ok(())
            }
        }
        let (control, app) = (LinkControl::new(), App::default());
        serve_session(&mut Leaving { polls: 0, control: control.clone() }, &control, &app);
        guard_assert!("pause-client-gone", !app.ran(), "the call of a client that left ran: {:?}", app.log());
        assert_eq!(app.log(), ["start scan", "finished ok=false", "disconnected: the agent closed the connection"]);
        assert_eq!(control.state(), LinkState::default());
    }

    #[test]
    fn a_waiting_call_runs_once_on_resume_and_a_line_sent_meanwhile_comes_after_it() {
        let (control, app) = (LinkControl::new(), Arc::new(App::default()));
        let _release = Release(control.clone());
        let mut s = paused_call(&control, &app);
        s.client.send_line(&call(2, "tree")).unwrap();
        s.client.send_line(&call(3, "diff")).unwrap();
        while s.read.recv_timeout(DEADLINE).expect("both calls are read at the gate") != call(3, "diff") {}
        assert_eq!(app.log(), ["start scan"]);
        control.resume();
        for id in [1, 2, 3] {
            let got = s.client.poll_line(DEADLINE).unwrap().expect("an answer");
            assert!(matches!(serde_json::from_str(&got), Ok(ServerMsg::Result { id: i, ok: true, .. }) if i == id), "{got}");
        }
        s.client.send_line(&line(ClientMsg::Bye)).unwrap();
        s.thread.join().unwrap();
        assert_eq!(
            app.log(),
            [
                "start scan",
                "resumed",
                "run scan",
                "finished ok=true",
                "start tree",
                "run tree",
                "finished ok=true",
                "start diff",
                "run diff",
                "finished ok=true",
                "disconnected: the agent ended the session"
            ]
        );
    }

    #[test]
    fn a_goodbye_during_a_pause_ends_the_session() {
        let (control, app) = (LinkControl::new(), Arc::new(App::default()));
        let _release = Release(control.clone());
        let mut s = paused_call(&control, &app);
        s.client.send_line(&line(ClientMsg::Bye)).unwrap();
        s.over.recv_timeout(DEADLINE).expect("the session ends");
        assert_eq!(app.log(), ["start scan", "finished ok=false", "disconnected: the agent ended the session"]);
    }

    #[test]
    fn too_many_lines_during_a_pause_end_the_session() {
        let (control, app) = (LinkControl::new(), Arc::new(App::default()));
        let _release = Release(control.clone());
        let mut s = paused_call(&control, &app);
        for _ in 0..=QUEUE_LIMIT {
            s.client.send_line(&call(2, "tree")).unwrap();
        }
        let over = s.over.recv_timeout(DEADLINE);
        guard_assert!("pause-queue-limit", over.is_ok(), "the session keeps any number of lines: {:?}", app.log());
        assert_eq!(app.log(), ["start scan", "finished ok=false", "disconnected: the agent sent an invalid message"]);
    }

    #[test]
    fn a_disconnect_with_lines_queued_runs_none_of_them() {
        let (control, app) = (LinkControl::new(), Arc::new(App::default()));
        let _release = Release(control.clone());
        let mut s = paused_call(&control, &app);
        s.client.send_line(&call(2, "tree")).unwrap();
        s.client.send_line(&call(3, "diff")).unwrap();
        while s.read.recv_timeout(DEADLINE).expect("both calls are read at the gate") != call(3, "diff") {}
        control.disconnect();
        // The waiting call's error, then what the session does next.
        s.client.poll_line(DEADLINE).unwrap().expect("an answer to the waiting call");
        let next = s.client.poll_line(DEADLINE).unwrap().expect("a second line");
        guard_assert!("link-disconnect-first", !app.ran(), "a queued call ran after a disconnect: {:?}", app.log());
        assert_eq!(
            serde_json::from_str::<ServerMsg>(&next).unwrap(),
            ServerMsg::Disconnected { reason: DISCONNECTED_BY_HUMAN.into() }
        );
        s.over.recv_timeout(DEADLINE).expect("the session ends");
        assert_eq!(app.log(), ["start scan".to_string(), "finished ok=false".into(), format!("disconnected: {DISCONNECTED_BY_HUMAN}")]);
    }

    /// A call that waits while the client stays; the person resumes, then disconnects during the
    /// last short look.
    struct Scripted {
        polls: u32,
        control: Arc<LinkControl>,
        /// The timeout of each poll made while the agent was paused.
        paused_timeouts: Vec<Duration>,
    }
    impl LineConn for Scripted {
        fn poll_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>> {
            self.polls += 1;
            if self.control.paused() {
                self.paused_timeouts.push(timeout);
            }
            match self.polls {
                1 => Ok(Some(line(ClientMsg::Hello { client: "Here".into(), client_version: "1".into() }))),
                2 => {
                    self.control.pause();
                    Ok(Some(call(1, "scan")))
                }
                3 => Ok(None),
                4 => Ok(Some(call(2, "tree"))),
                5 => {
                    self.control.resume();
                    Ok(None)
                }
                6 => {
                    self.control.disconnect();
                    Ok(None)
                }
                _ => Err(std::io::ErrorKind::UnexpectedEof.into()),
            }
        }
        fn send_line(&mut self, _: &str) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_disconnect_during_the_last_look_runs_nothing_and_a_paused_wait_does_not_spin() {
        let (control, app) = (LinkControl::new(), App::default());
        let mut conn = Scripted { polls: 0, control: control.clone(), paused_timeouts: vec![] };
        serve_session(&mut conn, &control, &app);
        guard_assert!("pause-last-look", !app.ran(), "the call of a disconnected agent ran: {:?}", app.log());
        assert_eq!(app.log(), ["start scan".to_string(), "finished ok=false".into(), format!("disconnected: {DISCONNECTED_BY_HUMAN}")]);
        let asked = conn.paused_timeouts;
        assert_eq!(asked.len(), 3, "{asked:?}");
        assert!(asked.iter().all(|t| *t >= Duration::from_millis(100)), "{asked:?}");
    }
}
