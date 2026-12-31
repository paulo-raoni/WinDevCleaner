//! `wait_for_message` and `reply` through the real server, the real session code and the real
//! conversation. The cases are those of the slice: a message is never lost, never given to a
//! call that is gone and never given twice.

use wdc_core::talk::{From, Sent};

use super::*;

/// A client whose waits last long (by its own name).
const PATIENT: &str = "claude-code";
/// A client whose waits return soon.
const BRIEF: &str = "a brief client";

fn app_and_session(p: Protocol, name: &str) -> (Arc<FakeApp>, Release, Session) {
    let app = FakeApp::new(true);
    let release = Release(app.clone());
    let mut s = Session::start(p, &app, named(name));
    s.hello();
    // Attached, and the app knows the session.
    assert!(ran_in_app(&s.call(tools::QUARANTINE)));
    (app, release, s)
}

impl FakeApp {
    fn write(&self, text: &str) -> u64 {
        self.record.talk.lock().unwrap().write(text).unwrap()
    }

    fn states(&self) -> Vec<Sent> {
        self.record.talk.lock().unwrap().entries().iter().filter_map(|e| e.sent()).collect()
    }

    fn replies(&self) -> Vec<String> {
        let talk = self.record.talk.lock().unwrap();
        talk.entries().iter().filter(|e| matches!(e.from, From::Agent(_))).map(|e| e.text.clone()).collect()
    }

    fn asked(&self, what: &str) -> usize {
        self.record.asked.lock().unwrap().iter().filter(|a| *a == what).count()
    }
}

impl Session {
    fn send_tool(&mut self, tool: &str, args: Value) -> u64 {
        self.send("tools/call", json!({ "name": tool, "arguments": args }))
    }

    fn send_wait(&mut self) -> u64 {
        self.send_tool(tools::WAIT_FOR_MESSAGE, json!({}))
    }

    fn wait(&mut self) -> Value {
        let id = self.send_wait();
        self.response(id)
    }

    fn reply(&mut self, text: &str) -> Value {
        let id = self.send_tool(tools::REPLY, json!({ "text": text }));
        self.response(id)
    }

    /// Cancels a request, and returns once the server has read that.
    fn cancel(&mut self, request: u64) {
        let msg = json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": request } });
        self.tx.send(msg.to_string()).unwrap();
        let list = self.send("tools/list", json!({}));
        self.response(list);
    }

    /// The client is gone: the server's input ends.
    fn end_input(&mut self) {
        let (nobody, _) = tokio::sync::mpsc::unbounded_channel();
        self.tx = nobody;
        wait_for("the server to see the end of its input", || *self.shared.input_ended.borrow());
    }

    fn ended(self) -> Result<(), String> {
        self.ended.recv_timeout(DEADLINE).expect("the server ends")
    }

    /// The next wait of a client of this name (the current protocol only).
    fn now_called(&mut self, name: &str) {
        self.info = named(name);
    }
}

fn status(r: &Value) -> &str {
    r["structuredContent"]["status"].as_str().unwrap_or_default()
}

fn text(r: &Value) -> &str {
    r["structuredContent"]["text"].as_str().unwrap_or_default()
}

#[track_caller]
fn got(r: &Value, expected: &str) {
    assert_eq!((status(r), text(r)), ("message", expected), "{r}");
}

/// Nothing more is waiting for the agent.
fn nothing_more(s: &mut Session) {
    s.now_called(BRIEF);
    let r = s.wait();
    assert_eq!(status(&r), "nobody-yet", "{r}");
    s.now_called(PATIENT);
}

fn a_conversation(p: Protocol) {
    let (app, _release, mut s) = app_and_session(p, PATIENT);
    let entries = app.calls().len();
    let id = s.send_wait();
    wait_for("the wait to ask", || app.asked("ask") > 0);
    assert_eq!(app.calls().len(), entries, "a wait is no activity");
    app.write("  what is big?  ");
    let r = s.response(id);
    got(&r, "what is big?");
    let keys: Vec<&String> = r["structuredContent"].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["app", "note", "status", "text"], "{r}");
    let note = r["structuredContent"]["note"].as_str().unwrap();
    for part in ["typed it", "approves nothing", "`request_apply`", "`reply`", "`wait_for_message` again"] {
        assert!(note.replace("this in the WinDevCleaner app", "it").contains(part), "{part}: {note}");
    }
    let r = s.reply("the folder");
    assert_eq!((status(&r), mode(&r)), ("shown", "connected"), "{r}");
    assert_eq!(app.states(), [Sent::Answered]);
    assert_eq!(app.replies(), ["the folder"]);
    let r = s.send_tool(tools::WAIT_FOR_MESSAGE, json!({ "for": "1" }));
    let r = s.response(r);
    assert_eq!(r["isError"], true, "{r}");
    assert_eq!(s.close(), Ok(()));
}
both!(a_conversation, a_message_is_delivered_and_answered, a_message_is_delivered_and_answered_after_a_handshake);

#[test]
fn a_wait_returns_at_its_time_by_the_clients_name_not_its_title_and_says_so_to_the_app() {
    let app = FakeApp::new(true);
    let _release = Release(app.clone());
    let info = json!({ "name": BRIEF, "title": PATIENT, "version": "1" });
    let mut s = Session::start(Protocol::Current, &app, Some(info));
    s.hello();
    let began = Instant::now();
    let r = s.wait();
    assert_eq!(status(&r), "nobody-yet", "{r}");
    assert!(began.elapsed() < Duration::from_secs(10), "the title does not choose the time: {:?}", began.elapsed());
    assert!(r["structuredContent"]["message"].as_str().unwrap().contains("call `wait_for_message` again"), "{r}");
    wait_for("the app to hear of the return", || app.asked("end") == 1);
    assert!(app.calls().is_empty(), "no activity entry");
    assert_eq!(s.close(), Ok(()));
}

#[test]
fn a_wait_cancelled_before_the_ask_leaves_the_message_for_the_next() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, PATIENT);
    let held = app.record.hold_scan.lock().unwrap();
    let scan = s.send_call(tools::SCAN);
    wait_for("the scan to run", || app.calls().len() == 2);
    app.write("one");
    let wait = s.send_wait();
    s.cancel(wait);
    drop(held);
    s.response(scan);
    got(&s.wait(), "one");
    nothing_more(&mut s);
    assert_eq!(s.close(), Ok(()));
}

fn cancelled_during_the_ask(p: Protocol) {
    let (app, _release, mut s) = app_and_session(p, PATIENT);
    app.write("one");
    app.write("two");
    let held = app.record.hold_wait.lock().unwrap();
    let wait = s.send_wait();
    wait_for("the ask to reach the app", || app.asked("ask") == 1);
    s.cancel(wait);
    drop(held);
    got(&s.wait(), "one");
    got(&s.wait(), "two");
    assert_eq!(app.states(), [Sent::Given, Sent::Given]);
    assert_eq!(s.close(), Ok(()));
}
both!(cancelled_during_the_ask, a_wait_cancelled_during_the_ask, a_wait_cancelled_during_the_ask_after_a_handshake);

#[test]
fn a_wait_cancelled_between_the_apps_answer_and_its_return_puts_the_message_back() {
    let app = FakeApp::new(true);
    let _release = Release(app.clone());
    let (reached, at_answer) = mpsc::channel();
    let (go, released) = mpsc::channel::<()>();
    let gate = Mutex::new((reached, Some(released)));
    let hook = Arc::new(move || {
        let mut gate = gate.lock().unwrap();
        if let Some(released) = gate.1.take() {
            gate.0.send(()).unwrap();
            let _ = released.recv_timeout(DEADLINE);
        }
    });
    let mut s = Session::start_told(Protocol::Current, &app, named(PATIENT), hook);
    s.hello();
    assert!(ran_in_app(&s.call(tools::QUARANTINE)));
    app.write("one");
    let wait = s.send_wait();
    at_answer.recv_timeout(DEADLINE).expect("the app's answer");
    s.cancel(wait);
    go.send(()).unwrap();
    got(&s.wait(), "one");
    nothing_more(&mut s);
    assert!(!s.read.contains_key(&wait), "a cancelled wait is not answered");
    assert_eq!(s.close(), Ok(()));
}

fn cancelled_after_the_return(p: Protocol) {
    let (app, _release, mut s) = app_and_session(p, PATIENT);
    app.write("one");
    let wait = s.send_wait();
    got(&s.response(wait), "one");
    s.cancel(wait);
    if p == Protocol::Handshake {
        // Its waits last long: only the message ends the next one in time.
        let next = s.send_wait();
        let r = s.rx.recv_timeout(Duration::from_secs(10));
        guard_assert!("mcp-cancelled-back", r.is_ok(), "the message did not come again");
        let r = r.unwrap();
        assert_eq!(r["id"].as_u64(), Some(next));
        got(&r["result"], "one");
    } else {
        s.now_called(BRIEF);
        let mut again = s.wait();
        if status(&again) != "message" {
            again = s.wait();
        }
        guard_assert!("mcp-cancelled-back", text(&again) == "one", "a cancelled wait's message comes again: {again}");
    }
    assert_eq!(app.states(), [Sent::Given]);
    assert_eq!(s.close(), Ok(()));
}
both!(
    cancelled_after_the_return,
    a_wait_cancelled_after_its_return_puts_the_message_back,
    a_wait_cancelled_after_its_return_puts_the_message_back_after_a_handshake
);

#[test]
fn cancelling_another_request_leaves_the_message_given() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, PATIENT);
    app.write("one");
    let wait = s.send_wait();
    got(&s.response(wait), "one");
    let other = s.send("tools/list", json!({}));
    s.response(other);
    s.cancel(other);
    assert_eq!(app.states(), [Sent::Given]);
    // Not given again.
    nothing_more(&mut s);
    assert_eq!(app.states(), [Sent::Given]);
    assert_eq!(s.close(), Ok(()));
}

#[test]
fn a_reply_right_after_a_cancellation_finds_the_message_waiting_again() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, PATIENT);
    app.write("one");
    let wait = s.send_wait();
    got(&s.response(wait), "one");
    s.cancel(wait);
    assert_eq!(status(&s.reply("anyway")), "shown");
    assert_eq!(app.states(), [Sent::Waiting], "the reply answered nothing");
    got(&s.wait(), "one");
    nothing_more(&mut s);
    assert_eq!(s.close(), Ok(()));
}

fn input_ends_in_the_exchange(p: Protocol) {
    let (app, _release, mut s) = app_and_session(p, PATIENT);
    app.write("one");
    let held = app.record.hold_wait.lock().unwrap();
    s.send_wait();
    wait_for("the ask to reach the app", || app.asked("ask") == 1);
    s.end_input();
    drop(held);
    assert_eq!(s.ended(), Ok(()));
    wait_for("the app to see the session end", || app.record.talk.lock().unwrap().name().is_none());
    let states = app.states();
    guard_assert!(
        "mcp-input-ended",
        states == [Sent::NotDelivered],
        "a client that is gone is given nothing: {states:?}"
    );
}
both!(
    input_ends_in_the_exchange,
    input_that_ends_during_an_ask_gets_no_message,
    input_that_ends_during_an_ask_gets_no_message_after_a_handshake
);

fn input_ends_during_a_wait(p: Protocol) {
    let (app, _release, mut s) = app_and_session(p, PATIENT);
    s.send_wait();
    wait_for("the wait to ask", || app.asked("ask") > 0);
    let began = Instant::now();
    assert_eq!(s.close(), Ok(()));
    assert!(began.elapsed() < Duration::from_secs(4), "well under the drain of 5 s: {:?}", began.elapsed());
    wait_for("the app to see the session end", || app.record.talk.lock().unwrap().name().is_none());
}
both!(input_ends_during_a_wait, input_that_ends_ends_a_wait_at_once, input_that_ends_ends_a_wait_at_once_after_a_handshake);

#[test]
fn a_wait_that_returns_at_its_time_during_the_ask_puts_the_message_back() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, PATIENT);
    app.write("one");
    let held = app.record.hold_wait.lock().unwrap();
    s.now_called(BRIEF);
    let r = s.wait();
    assert_eq!(status(&r), "nobody-yet", "{r}");
    drop(held);
    s.now_called(PATIENT);
    got(&s.wait(), "one");
    nothing_more(&mut s);
    assert_eq!(s.close(), Ok(()));
}

fn replaced_during_the_ask(p: Protocol) {
    let (app, _release, mut s) = app_and_session(p, PATIENT);
    app.write("one");
    let held = app.record.hold_wait.lock().unwrap();
    let first = s.send_wait();
    wait_for("the ask to reach the app", || app.asked("ask") == 1);
    let second = s.send_wait();
    let r = s.response(first);
    assert_eq!(status(&r), "replaced", "{r}");
    let message = r["structuredContent"]["message"].as_str().unwrap();
    assert!(message.contains("do nothing") && !message.contains("call"), "{message}");
    drop(held);
    got(&s.response(second), "one");
    assert_eq!(app.states(), [Sent::Given]);
    assert_eq!(s.close(), Ok(()));
}
both!(replaced_during_the_ask, a_newer_wait_ends_the_older_one, a_newer_wait_ends_the_older_one_after_a_handshake);

#[test]
fn a_reply_and_the_next_wait_together_in_either_order() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, PATIENT);
    for reply_first in [true, false] {
        app.write("one");
        got(&s.wait(), "one");
        s.now_called(BRIEF);
        let (reply, wait) = if reply_first {
            let reply = s.send_tool(tools::REPLY, json!({ "text": "yes" }));
            (reply, s.send_wait())
        } else {
            let wait = s.send_wait();
            (s.send_tool(tools::REPLY, json!({ "text": "yes" })), wait)
        };
        assert_eq!(status(&s.response(reply)), "shown");
        let r = s.response(wait);
        assert_eq!(status(&r), "nobody-yet", "{r}");
        s.now_called(PATIENT);
        assert!(app.states().iter().all(|s| *s == Sent::Answered), "{:?}", app.states());
    }
    assert_eq!(s.close(), Ok(()));
}

#[test]
fn a_reply_needs_no_wait_waits_while_paused_and_is_refused_after_a_disconnection() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, PATIENT);
    assert_eq!(status(&s.reply("unasked")), "shown");
    assert_eq!(app.replies(), ["unasked"]);
    app.control.pause();
    let paused = s.send_tool(tools::REPLY, json!({ "text": "later" }));
    wait_for("the reply to reach the app", || app.calls().contains(&(tools::REPLY.to_string(), true)));
    assert_eq!(app.replies(), ["unasked"], "not shown while paused");
    app.control.resume();
    assert_eq!(status(&s.response(paused)), "shown");
    assert_eq!(app.replies(), ["unasked", "later"]);
    app.control.disconnect();
    let r = s.reply("gone");
    assert!(refused(&r), "{r}");
    assert_eq!(app.replies(), ["unasked", "later"]);
    let r = s.wait();
    assert!(refused(&r), "{r}");
    assert_eq!(s.close(), Ok(()));
}

#[test]
fn a_reply_that_is_too_long_never_reaches_the_app() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, PATIENT);
    let calls = app.calls().len();
    for long in ["x".repeat(4001), "x".repeat(10 * 1024 * 1024), "\u{202e}".repeat(600), "\n".repeat(4000)] {
        let r = s.reply(&long);
        assert_eq!(r["isError"], true, "{:.300}", r.to_string());
    }
    assert_eq!(app.calls().len(), calls, "refused before the pipe");
    assert!(app.replies().is_empty());
    assert_eq!(s.close(), Ok(()));
}

#[test]
fn a_closed_app_ends_a_wait_with_an_error_and_an_app_restarted_stays_blocked() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, PATIENT);
    let wait = s.send_wait();
    wait_for("the wait to ask", || app.asked("ask") > 0);
    app.close();
    let r = s.response(wait);
    assert!(refused(&r), "{r}");
    app.open.store(true, Ordering::SeqCst);
    let r = s.wait();
    assert!(refused(&r), "never headless, never attached again: {r}");
    assert_eq!(s.close(), Ok(()));
}

#[test]
fn a_second_agent_gets_no_message_of_the_first_until_the_person_sends_it_again() {
    let (app, _release, mut first) = app_and_session(Protocol::Current, PATIENT);
    let message = app.write("for the first");
    let mut second = Session::start(Protocol::Current, &app, named(PATIENT));
    second.hello();
    let r = second.wait();
    assert!(refused(&r), "{r}");
    assert_eq!(second.close(), Ok(()));
    assert_eq!(first.close(), Ok(()));
    wait_for("the first to leave", || app.record.talk.lock().unwrap().name().is_none());

    // The same name, and still not the same agent.
    first = Session::start(Protocol::Current, &app, named(PATIENT));
    first.hello();
    assert!(ran_in_app(&first.call(tools::QUARANTINE)));
    nothing_more(&mut first);
    assert_eq!(app.states(), [Sent::NotDelivered]);
    assert!(app.record.talk.lock().unwrap().send_again(message));
    got(&first.wait(), "for the first");
    assert_eq!(first.close(), Ok(()));
}

#[test]
fn an_old_app_is_asked_once_in_the_whole_process() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, PATIENT);
    app.record.old.store(true, Ordering::SeqCst);
    let r = s.wait();
    let said = r["content"][0]["text"].as_str().unwrap();
    assert!(r["isError"] == true && said.contains("update") && said.contains("do not call it again"), "{r}");
    for _ in 0..3 {
        let r = s.wait();
        assert_eq!(r["isError"], true, "{r}");
    }
    let asks = app.asked("ask");
    guard_assert!("mcp-old-app", asks == 1, "an old app is asked once: {asks}");
    assert_eq!(s.close(), Ok(()));
}

#[test]
fn a_long_call_and_a_wait_do_not_hold_each_other_up() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, PATIENT);
    let held = app.record.hold_scan.lock().unwrap();
    let scan = s.send_call(tools::SCAN);
    wait_for("the scan to run", || app.calls().len() == 2);
    // The wait returns on time while the scan has the backend.
    s.now_called(BRIEF);
    let r = s.wait();
    assert_eq!(status(&r), "nobody-yet", "{r}");
    assert!(!s.read.contains_key(&scan), "the scan is still running");
    drop(held);
    assert!(ran_in_app(&s.response(scan)));

    // Another call runs while a wait is open.
    s.now_called(PATIENT);
    let wait = s.send_wait();
    let asked = app.asked("ask");
    wait_for("the wait to ask", || app.asked("ask") > asked);
    assert!(ran_in_app(&s.call(tools::QUARANTINE)));
    assert!(!s.read.contains_key(&wait), "the wait is still open");
    app.write("one");
    got(&s.response(wait), "one");
    assert_eq!(s.close(), Ok(()));
}

#[test]
fn a_pause_during_a_wait_holds_the_message_and_the_wait_still_returns() {
    let (app, _release, mut s) = app_and_session(Protocol::Current, BRIEF);
    let wait = s.send_wait();
    wait_for("the wait to ask", || app.asked("ask") > 0);
    app.control.pause();
    app.write("one");
    let r = s.response(wait);
    assert_eq!(status(&r), "nobody-yet", "{r}");
    assert_eq!(app.states(), [Sent::Waiting]);
    app.control.resume();
    s.now_called(PATIENT);
    got(&s.wait(), "one");
    assert_eq!(s.close(), Ok(()));
}

#[test]
fn with_the_app_closed_a_wait_and_a_reply_say_so_at_once() {
    let app = FakeApp::new(false);
    let _release = Release(app.clone());
    let mut s = Session::start(Protocol::Current, &app, named(PATIENT));
    s.hello();
    let began = Instant::now();
    for r in [s.wait(), s.reply("hello")] {
        assert_eq!((status(&r), mode(&r)), ("app-closed", "headless"), "{r}");
        let message = r["structuredContent"]["message"].as_str().unwrap();
        assert!(message.contains("open it") && message.contains("do not keep calling"), "{message}");
    }
    assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
    assert_eq!(s.close(), Ok(()));
}
