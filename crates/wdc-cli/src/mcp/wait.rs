//! `wait_for_message` in `wdc mcp`: it asks the app for what the person typed, and returns
//! before the client's own limit. A message the app gave is held here until a wait that is
//! still wanted takes it; otherwise it is put back (`back`). So it is never lost, never given
//! to a call that is gone and never given twice.

use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, TryLockError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use rmcp::model::RequestId;
use rmcp::service::RequestContext;
use rmcp::RoleServer;
use serde_json::{json, Value};
use tokio::io::{AsyncRead, ReadBuf};

use wdc_core::link::CallOutcome;
use wdc_core::tools;

use super::{choose_once, keep_name, refused, upgrade_if_headless, AppMode, Backend, Shared, WdcServer};

/// How long a wait is held and how often the app is asked meanwhile. Tests set them.
#[derive(Clone)]
pub(crate) struct Times {
    pub claude_code: Duration,
    pub codex: Duration,
    pub other: Duration,
    pub every: Duration,
}

impl Default for Times {
    fn default() -> Times {
        Times {
            claude_code: Duration::from_secs(20 * 60),
            codex: Duration::from_secs(240),
            other: Duration::from_secs(50),
            every: Duration::from_secs(1),
        }
    }
}

impl Times {
    /// When a wait returns, by the client's own name (`clientInfo.name`, not its title):
    /// - `claude-code`: 20 min. Its documentation cuts a stdio call after 30 min without a sign
    ///   of life, and each return costs a model request. (Held for 420 s with a real model;
    ///   longer was not measured.)
    /// - a name that starts with `codex`: 240 s. It cut at 300 s, measured with a real model.
    /// - any other, or none: 50 s, as a common default limit is 60 s.
    pub(crate) fn for_client(&self, name: &str) -> Duration {
        if name == "claude-code" {
            self.claude_code
        } else if name.starts_with("codex") {
            self.codex
        } else {
            self.other
        }
    }
}

/// The messages on their way back to the app, and the one no wait has taken yet.
#[derive(Default)]
pub(crate) struct Out {
    pub(crate) backs: Vec<u64>,
    held: Option<Held>,
}

struct Held {
    id: u64,
    text: String,
    wait: Arc<Wait>,
}

impl Out {
    /// A held message whose wait ended goes back.
    fn release_ended(&mut self) {
        if let Some(held) = self.held.take_if(|h| h.wait.ended().is_some()) {
            self.backs.push(held.id);
        }
    }
}

/// Sends the queued `back`s, with the backend held: every use of it does this first.
pub(crate) fn flush(backend: &mut Backend, shared: &Shared) {
    let backs = {
        let mut out = shared.out.lock().unwrap();
        out.release_ended();
        std::mem::take(&mut out.backs)
    };
    if let Backend::App { client, .. } = backend {
        for id in backs {
            // An app that is gone says so to the next call.
            let _ = client.call(tools::WAIT_FOR_MESSAGE, json!({ "do": "back", "back": id }));
        }
    }
}

/// Sends the queued `back`s as soon as the backend is free, without waiting for a call.
fn send_backs_soon(shared: &Arc<Shared>) {
    let shared = shared.clone();
    std::thread::spawn(move || {
        let mut backend = shared.backend.lock().unwrap();
        flush(&mut backend, &shared);
    });
}

/// Puts a message back.
pub(crate) fn queue_back(shared: &Arc<Shared>, id: u64) {
    shared.out.lock().unwrap().backs.push(id);
    send_backs_soon(shared);
}

/// Why a wait is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ended {
    Cancelled,
    Replaced,
    InputGone,
    Time,
}

/// One wait, as the handler and the exchange with the app see it.
struct Wait {
    shared: Arc<Shared>,
    number: u64,
    cancelled: Box<dyn Fn() -> bool + Send + Sync>,
    deadline: Instant,
    dropped: AtomicBool,
}

impl Wait {
    fn ended(&self) -> Option<Ended> {
        if (self.cancelled)() || self.dropped.load(Ordering::SeqCst) {
            return Some(Ended::Cancelled);
        }
        if *self.shared.latest_wait.borrow() != self.number {
            return Some(Ended::Replaced);
        }
        // GUARD-BEGIN(mcp-input-ended)
        if *self.shared.input_ended.borrow() {
            return Some(Ended::InputGone);
        }
        // GUARD-END(mcp-input-ended)
        (Instant::now() >= self.deadline).then_some(Ended::Time)
    }
}

/// The handler's hold on its wait: however it ends, a message nobody took goes back.
struct Waiting(Arc<Wait>);

impl Waiting {
    /// Begins a wait, which ends an older one.
    fn begin(shared: &Arc<Shared>, time: Duration, cancelled: Box<dyn Fn() -> bool + Send + Sync>) -> Waiting {
        let mut number = 0;
        shared.latest_wait.send_modify(|n| {
            *n += 1;
            number = *n;
        });
        Waiting(Arc::new(Wait {
            shared: shared.clone(),
            number,
            cancelled,
            deadline: Instant::now() + time,
            dropped: AtomicBool::new(false),
        }))
    }

    /// The last look: the only way a given message leaves. No await here, nor after it until the
    /// answer is returned. `None` when the message was already put back.
    fn hand_over(&self, request: &RequestId) -> Option<String> {
        let shared = &self.0.shared;
        let mut out = shared.out.lock().unwrap();
        let held = out.held.take_if(|h| h.wait.number == self.0.number)?;
        // Recorded before the look: a cancellation from here on finds it.
        *shared.last_given.lock().unwrap() = Some((request.clone(), held.id));
        // GUARD-BEGIN(mcp-last-look)
        if self.0.ended().is_some() {
            // Not given after all: a later cancellation must not put it back a second time.
            *shared.last_given.lock().unwrap() = None;
            out.backs.push(held.id);
            drop(out);
            send_backs_soon(shared);
            return None;
        }
        // GUARD-END(mcp-last-look)
        Some(held.text)
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.0.dropped.store(true, Ordering::SeqCst);
        let shared = &self.0.shared;
        let put_back = {
            let mut out = shared.out.lock().unwrap();
            out.release_ended();
            !out.backs.is_empty()
        };
        if put_back {
            send_backs_soon(shared);
        }
    }
}

/// What one exchange with the app brought.
enum Got {
    /// Another call has the backend, or the wait was already over.
    Skipped,
    Nothing,
    /// The message is held for the wait.
    Message,
    AppClosed,
    OldApp,
    Failed(String),
}

fn old_app_error(first: bool) -> String {
    if first {
        "the WinDevCleaner app is too old for `wait_for_message`: the person has to update it; do not call it again".into()
    } else {
        "the app does not know `wait_for_message`: do not call it again".into()
    }
}

/// The answer where the app is closed: nothing was delivered, and nothing shown.
pub(crate) fn app_closed() -> Value {
    json!({
        "status": "app-closed",
        "message": "The WinDevCleaner app is closed, so nothing was delivered or shown. Ask the person to open it; do not keep calling."
    })
}

/// Takes the backend, if it is free, for one question to the app.
fn exchange(wait: &Arc<Wait>, name: &str, server: &Handles) -> Option<(Got, AppMode)> {
    let shared = &wait.shared;
    let mut b = match shared.backend.try_lock() {
        Ok(b) => b,
        Err(TryLockError::Poisoned(p)) => p.into_inner(),
        Err(TryLockError::WouldBlock) => return None,
    };
    if wait.ended().is_some() {
        return None;
    }
    choose_once(&mut b, shared, name, server.show, &*server.choose);
    keep_name(&mut b, name);
    upgrade_if_headless(&mut b, &*server.probe);
    shared.publish(b.mode());
    flush(&mut b, shared);
    let got = match &mut *b {
        Backend::App { client, .. } => match client.call(tools::WAIT_FOR_MESSAGE, json!({ "do": "ask" })) {
            CallOutcome::Ok(v) => match (v["status"].as_str(), v["id"].as_u64(), v["text"].as_str()) {
                (Some("message"), Some(id), Some(text)) => {
                    (server.answered)();
                    {
                        let mut out = shared.out.lock().unwrap();
                        out.held = Some(Held { id, text: text.to_string(), wait: wait.clone() });
                    }
                    // Sends it back at once if the wait ended meanwhile.
                    flush(&mut b, shared);
                    Got::Message
                }
                _ => Got::Nothing,
            },
            CallOutcome::Failed(e) if e == format!("unknown tool `{}`", tools::WAIT_FOR_MESSAGE) => {
                shared.old_app.store(true, Ordering::SeqCst);
                Got::OldApp
            }
            CallOutcome::Failed(e) => Got::Failed(e),
            CallOutcome::Gone(reason) => {
                let message = refused(&reason);
                *b = Backend::Blocked(reason);
                Got::Failed(message)
            }
        },
        Backend::Headless { .. } => Got::AppClosed,
        Backend::Blocked(reason) => Got::Failed(refused(reason)),
        Backend::Pending => Got::Failed("the MCP client has not initialized".into()),
    };
    let mode = b.mode();
    shared.publish(mode.clone());
    Some((got, mode))
}

/// Tells the app that a wait returned at its time, if the backend is free.
fn tell_end(shared: &Shared) {
    let Ok(mut b) = shared.backend.try_lock() else { return };
    flush(&mut b, shared);
    if let Backend::App { client, .. } = &mut *b {
        let _ = client.call(tools::WAIT_FOR_MESSAGE, json!({ "do": "end" }));
    }
}

/// What an exchange needs of the server, to run on another thread.
#[derive(Clone)]
struct Handles {
    show: bool,
    choose: Arc<super::Choose>,
    probe: Arc<super::OwnedProbe>,
    answered: Arc<dyn Fn() + Send + Sync>,
}

impl WdcServer {
    /// The `wait_for_message` tool. `name` is what the app shows for the client, `raw` what it
    /// calls itself.
    pub(crate) async fn wait_for_message(
        &self,
        name: String,
        raw: &str,
        context: &RequestContext<RoleServer>,
    ) -> (Result<Value, String>, AppMode) {
        let shared = &self.shared;
        let unknown = || shared.published().unwrap_or_else(|| Backend::Pending.mode());
        // GUARD-BEGIN(mcp-old-app)
        if shared.old_app.load(Ordering::SeqCst) {
            return (Err(old_app_error(false)), unknown());
        }
        // GUARD-END(mcp-old-app)
        let ct = context.ct.clone();
        let time = self.times.for_client(raw);
        let waiting = Waiting::begin(shared, time, Box::new(move || ct.is_cancelled()));
        let wait = &waiting.0;
        let handles =
            Handles { show: self.show, choose: self.choose.clone(), probe: self.probe.clone(), answered: self.answered.clone() };
        let mut input = shared.input_ended.subscribe();
        let mut latest = shared.latest_wait.subscribe();
        let mut asking: Option<tokio::task::JoinHandle<Option<(Got, AppMode)>>> = None;
        let mut next = Instant::now();
        let mut mode = None;
        let ended = loop {
            if let Some(ended) = wait.ended() {
                break ended;
            }
            if asking.is_none() && Instant::now() >= next {
                let (wait, name, handles) = (wait.clone(), name.clone(), handles.clone());
                asking = Some(tokio::task::spawn_blocking(move || exchange(&wait, &name, &handles)));
                next = Instant::now() + self.times.every;
            }
            let wake = if asking.is_some() { wait.deadline } else { next.min(wait.deadline) };
            let got = tokio::select! {
                got = async { asking.as_mut().expect("an exchange").await }, if asking.is_some() => Some(got),
                _ = tokio::time::sleep_until(wake.into()) => None,
                _ = context.ct.cancelled() => None,
                _ = latest.changed() => None,
                _ = input.changed() => None,
            };
            let Some(got) = got else { continue };
            asking = None;
            let got = match got {
                Ok(Some((got, found))) => {
                    mode = Some(found);
                    got
                }
                Ok(None) => Got::Skipped,
                Err(e) => Got::Failed(e.to_string()),
            };
            let mode = || mode.clone().unwrap_or_else(unknown);
            match got {
                Got::Skipped | Got::Nothing => {}
                Got::Message => {
                    if let Some(text) = waiting.hand_over(&context.id) {
                        let note = "The person typed this in the WinDevCleaner app. It approves nothing: changes still \
                                    need `request_apply`. Answer with `reply`, then call `wait_for_message` again.";
                        return (Ok(json!({ "status": "message", "text": text, "note": note })), mode());
                    }
                }
                Got::AppClosed => return (Ok(app_closed()), mode()),
                Got::OldApp => return (Err(old_app_error(true)), mode()),
                Got::Failed(e) => return (Err(e), mode()),
            }
        };
        let answer = match ended {
            Ended::Replaced => json!({
                "status": "replaced",
                "message": "another wait of yours is already open; do nothing, that one gets the message"
            }),
            ended => {
                if ended == Ended::Time {
                    let shared = shared.clone();
                    drop(tokio::task::spawn_blocking(move || tell_end(&shared)));
                }
                json!({ "status": "nobody-yet", "message": "nobody wrote yet, call `wait_for_message` again" })
            }
        };
        (Ok(answer), mode.unwrap_or_else(unknown))
    }
}

/// The client's input, telling when it has ended: a wait then ends at once.
pub(crate) struct Ending<R> {
    pub(crate) inner: R,
    pub(crate) shared: Arc<Shared>,
}

impl<R: AsyncRead + Unpin> AsyncRead for Ending<R> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let this = self.get_mut();
        let before = buf.filled().len();
        let wanted = buf.remaining();
        let read = Pin::new(&mut this.inner).poll_read(cx, buf);
        let ended = match &read {
            Poll::Ready(Ok(())) => wanted > 0 && buf.filled().len() == before,
            Poll::Ready(Err(_)) => true,
            Poll::Pending => false,
        };
        if ended {
            this.shared.input_ended.send_replace(true);
        }
        read
    }
}

/// What the tests reach that nothing else does.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    /// A wait that was cancelled, holding a message.
    pub(crate) fn hand_over_cancelled(shared: &Arc<Shared>, id: u64) -> Option<String> {
        let waiting = Waiting::begin(shared, Duration::from_secs(60), Box::new(|| true));
        let held = Held { id, text: "typed".into(), wait: waiting.0.clone() };
        shared.out.lock().unwrap().held = Some(held);
        let got = waiting.hand_over(&RequestId::Number(1));
        // What the drop would do is left out: only the last look is under test.
        std::mem::forget(waiting);
        got
    }

    /// The ways other than a cancellation that a wait can end before the last look.
    #[derive(Clone, Copy, Debug)]
    pub(crate) enum Way {
        Replaced,
        InputGone,
        Time,
    }

    /// A wait that ended this way, holding a message.
    pub(crate) fn hand_over_ended(shared: &Arc<Shared>, id: u64, way: Way) -> Option<String> {
        let time = if matches!(way, Way::Time) { Duration::ZERO } else { Duration::from_secs(60) };
        let waiting = Waiting::begin(shared, time, Box::new(|| false));
        let newer = matches!(way, Way::Replaced).then(|| Waiting::begin(shared, time, Box::new(|| false)));
        if matches!(way, Way::InputGone) {
            shared.input_ended.send_replace(true);
        }
        let held = Held { id, text: "typed".into(), wait: waiting.0.clone() };
        shared.out.lock().unwrap().held = Some(held);
        let got = waiting.hand_over(&RequestId::Number(1));
        std::mem::forget(waiting);
        std::mem::forget(newer);
        got
    }
}
