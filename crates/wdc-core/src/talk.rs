//! The conversation between the person, typing in the app, and the connected agent (plan,
//! section 11.4, slice 19): pure state, with the time given by the caller. It lives in memory
//! only; nothing of it is written to disk. Nothing here approves, deletes or changes anything.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// The most characters of a message of the person or of a reply.
pub const MOST_TEXT: usize = 4000;
/// The most messages of the person that are waiting, given or not delivered, together.
pub const MOST_PENDING: usize = 20;
/// The most replies after the person's last message.
pub const MOST_REPLIES: usize = 20;
/// The most entries kept, and the most characters in them.
pub const MOST_ENTRIES: usize = 100;
pub const MOST_CHARS: usize = 100_000;

/// Asks that go on this long after a message was given, with no reply, end the wait for one.
const NO_ANSWER_AFTER: Duration = Duration::from_secs(10);
/// How long a given message with no ask since keeps the agent working, from the last sign.
const BUSY_FOR: Duration = Duration::from_secs(120);
const ASKED_WITHIN: Duration = Duration::from_secs(5);
const ENDED_WITHIN: Duration = Duration::from_secs(15);
const CALL_WITHIN: Duration = Duration::from_secs(120);
const REPLY_WITHIN: Duration = Duration::from_secs(30);

/// Where a message of the person stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Waiting,
    Given,
    Answered,
    NoAnswer,
    NotDelivered,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum From {
    You(Sent),
    /// A reply, with the name of the agent that wrote it.
    Agent(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub text: String,
    pub from: From,
    /// The session it belongs to.
    session: u64,
    /// The first ask after it was given.
    first_ask: Option<Instant>,
}

impl Entry {
    pub fn sent(&self) -> Option<Sent> {
        match self.from {
            From::You(s) => Some(s),
            From::Agent(_) => None,
        }
    }

    /// A message of the person that is not finished: it is never dropped to make room.
    fn pending(&self) -> bool {
        matches!(self.sent(), Some(Sent::Waiting | Sent::Given | Sent::NotDelivered))
    }

    fn set(&mut self, sent: Sent) {
        self.from = From::You(sent);
    }
}

/// What the agent is doing, as far as its calls tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// The session never waited for a message.
    #[default]
    Never,
    Working,
    Listening,
    Stopped,
}

/// Why the person's message was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Empty,
    TooLong,
    NoSession,
    /// [`MOST_PENDING`] messages are waiting, given or not delivered.
    Full,
}

/// What a `wait_for_message` of `wdc mcp` got from the app.
#[derive(Debug)]
pub struct Asked {
    pub answer: Value,
    /// The message given by this ask.
    pub given: Option<u64>,
    /// Whether the window has something new to show.
    pub changed: bool,
}

/// The conversation of one app.
#[derive(Default)]
pub struct Talk {
    entries: Vec<Entry>,
    last_id: u64,
    /// The connected agent's name.
    name: Option<String>,
    session: u64,
    /// The present session waited at least once.
    waited: bool,
    last_ask: Option<Instant>,
    last_end: Option<Instant>,
    calls: usize,
    last_call: Option<Instant>,
    last_reply: Option<Instant>,
    /// The last sign of a given message that no ask followed.
    busy_since: Option<Instant>,
    replies: usize,
    shown: Phase,
}

impl Talk {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// A session begins.
    pub fn connected(&mut self, name: &str) {
        self.end_session();
        self.session += 1;
        self.name = Some(name.to_string());
        self.waited = false;
        self.last_ask = None;
        self.last_end = None;
        self.calls = 0;
        self.last_call = None;
        self.last_reply = None;
        self.busy_since = None;
        self.replies = 0;
        self.shown = Phase::Never;
    }

    /// The session ends.
    pub fn disconnected(&mut self) {
        self.end_session();
        self.name = None;
        self.waited = false;
        self.calls = 0;
        self.busy_since = None;
        self.shown = Phase::Never;
    }

    fn end_session(&mut self) {
        for e in &mut self.entries {
            // GUARD-BEGIN(talk-held)
            if e.sent() == Some(Sent::Waiting) {
                e.set(Sent::NotDelivered);
            }
            // GUARD-END(talk-held)
            if e.sent() == Some(Sent::Given) {
                e.set(Sent::NoAnswer);
            }
        }
        self.trim();
    }

    /// The person writes to the agent.
    pub fn write(&mut self, text: &str) -> Result<u64, Refused> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Refused::Empty);
        }
        if text.chars().count() > MOST_TEXT {
            return Err(Refused::TooLong);
        }
        if self.name.is_none() {
            return Err(Refused::NoSession);
        }
        if self.entries.iter().filter(|e| e.pending()).count() >= MOST_PENDING {
            return Err(Refused::Full);
        }
        self.replies = 0;
        Ok(self.push(text.to_string(), From::You(Sent::Waiting)))
    }

    /// The person sends a message that was not delivered to the present agent.
    pub fn send_again(&mut self, id: u64) -> bool {
        if self.name.is_none() {
            return false;
        }
        let session = self.session;
        let Some(e) = self.entries.iter_mut().find(|e| e.id == id && e.sent() == Some(Sent::NotDelivered)) else {
            return false;
        };
        e.set(Sent::Waiting);
        e.session = session;
        e.first_ask = None;
        self.replies = 0;
        true
    }

    /// The person takes a message that was not delivered away.
    pub fn discard(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| !(e.id == id && e.sent() == Some(Sent::NotDelivered)));
        self.entries.len() != before
    }

    /// The first wait of a session takes the finished entries of earlier ones away.
    fn first_wait(&mut self) {
        if self.waited {
            return;
        }
        self.waited = true;
        let session = self.session;
        self.entries.retain(|e| e.session == session || e.pending());
    }

    /// The agent listens: gives the oldest message that waits, unless paused.
    pub fn ask(&mut self, paused: bool, now: Instant) -> Option<(u64, String)> {
        self.name.as_ref()?;
        self.first_wait();
        self.last_ask = Some(now);
        self.busy_since = None;
        for e in &mut self.entries {
            if e.sent() != Some(Sent::Given) {
                continue;
            }
            match e.first_ask {
                None => e.first_ask = Some(now),
                Some(first) if now.saturating_duration_since(first) >= NO_ANSWER_AFTER => e.set(Sent::NoAnswer),
                Some(_) => {}
            }
        }
        let given = self.give(paused);
        if given.is_some() {
            self.busy_since = Some(now);
        }
        self.shown = self.phase(now);
        given
    }

    fn give(&mut self, paused: bool) -> Option<(u64, String)> {
        // GUARD-BEGIN(talk-paused)
        if paused {
            return None;
        }
        // GUARD-END(talk-paused)
        let found = self.entries.iter_mut().find(|e| {
            // GUARD-BEGIN(talk-given-once)
            if e.sent() == Some(Sent::Given) {
                return false;
            }
            // GUARD-END(talk-given-once)
            matches!(e.sent(), Some(Sent::Waiting | Sent::Given))
        })?;
        found.set(Sent::Given);
        found.first_ask = None;
        Some((found.id, found.text.clone()))
    }

    /// A message that was given reached nobody: it waits again, in its own place.
    pub fn back(&mut self, id: u64) -> bool {
        let session = self.session;
        let unanswered = |e: &&mut Entry| {
            e.id == id && e.session == session && matches!(e.sent(), Some(Sent::Given | Sent::NoAnswer))
        };
        if self.name.is_none() {
            return false;
        }
        let Some(e) = self.entries.iter_mut().find(unanswered) else { return false };
        e.set(Sent::Waiting);
        e.first_ask = None;
        self.busy_since = None;
        true
    }

    /// A wait returned at its time with nothing.
    pub fn end(&mut self, now: Instant) {
        if self.name.is_none() {
            return;
        }
        self.first_wait();
        self.last_end = Some(now);
        self.shown = self.phase(now);
    }

    /// The agent's reply. It answers the oldest given message, if there is one.
    pub fn reply(&mut self, text: &str, now: Instant) -> Result<(), String> {
        let Some(name) = self.name.clone() else { return Err("no agent is connected".into()) };
        // GUARD-BEGIN(reply-flood)
        if self.replies >= MOST_REPLIES {
            return Err(format!(
                "{MOST_REPLIES} replies since the person's last message: wait for the person (call `wait_for_message`)"
            ));
        }
        // GUARD-END(reply-flood)
        self.replies += 1;
        if let Some(e) = self.entries.iter_mut().find(|e| e.sent() == Some(Sent::Given)) {
            e.set(Sent::Answered);
        }
        if !self.entries.iter().any(|e| e.sent() == Some(Sent::Given)) {
            self.busy_since = None;
        }
        self.push(text.to_string(), From::Agent(name));
        self.last_reply = Some(now);
        self.shown = self.phase(now);
        Ok(())
    }

    /// A `reply` begins: it is under way, at the pause gate too, so the agent is working. It is
    /// not "any other call": its end leaves no sign of its own, so what follows is what the reply
    /// itself left.
    pub fn reply_started(&mut self, now: Instant) {
        // GUARD-BEGIN(talk-replying)
        self.calls += 1;
        // GUARD-END(talk-replying)
        self.shown = self.phase(now);
    }

    /// A `reply` ends, shown or refused.
    pub fn reply_finished(&mut self, now: Instant) {
        self.calls = self.calls.saturating_sub(1);
        self.shown = self.phase(now);
    }

    /// Any other call of the agent begins.
    pub fn call_started(&mut self, now: Instant) {
        self.calls += 1;
        if let Some(since) = &mut self.busy_since {
            *since = now;
        }
        self.shown = self.phase(now);
    }

    /// Any other call of the agent ends.
    pub fn call_finished(&mut self, now: Instant) {
        self.calls = self.calls.saturating_sub(1);
        self.last_call = Some(now);
        if let Some(since) = &mut self.busy_since {
            *since = now;
        }
        self.shown = self.phase(now);
    }

    pub fn phase(&self, now: Instant) -> Phase {
        let within = |t: Option<Instant>, d: Duration| t.is_some_and(|t| now.saturating_duration_since(t) < d);
        if !self.waited {
            Phase::Never
        } else if self.calls > 0 || within(self.busy_since, BUSY_FOR) {
            Phase::Working
        } else if within(self.last_ask, ASKED_WITHIN) || within(self.last_end, ENDED_WITHIN) {
            Phase::Listening
        } else if within(self.last_call, CALL_WITHIN) || within(self.last_reply, REPLY_WITHIN) {
            Phase::Working
        } else {
            Phase::Stopped
        }
    }

    /// Whether the phase changed since the last tick or event.
    pub fn tick(&mut self, now: Instant) -> bool {
        let phase = self.phase(now);
        let changed = phase != self.shown;
        self.shown = phase;
        changed
    }

    /// What `wdc mcp` asks on behalf of a waiting agent: `{"do": "ask"|"end"|"back", "back": id}`.
    pub fn wait_asked(&mut self, args: &Value, paused: bool, now: Instant) -> Result<Asked, String> {
        let todo = args.get("do").and_then(Value::as_str);
        if !matches!(todo, Some("ask" | "end" | "back")) {
            return Err("`do` must be `ask`, `end` or `back`".into());
        }
        // The one that is put back goes first, so that this same ask can give it again.
        let mut changed = args.get("back").and_then(Value::as_u64).is_some_and(|id| self.back(id));
        let before = self.shown;
        // An ask can also end the wait for an answer, with the phase as it was.
        let unanswered = self.no_answers();
        let mut given = None;
        let mut answer = json!({ "status": "nothing" });
        match todo {
            Some("ask") => {
                if let Some((id, text)) = self.ask(paused, now) {
                    given = Some(id);
                    answer = json!({ "status": "message", "id": id, "text": text });
                }
            }
            Some("end") => self.end(now),
            _ => {}
        }
        changed |= given.is_some() || self.shown != before || self.no_answers() != unanswered;
        Ok(Asked { answer, given, changed })
    }

    fn no_answers(&self) -> usize {
        self.entries.iter().filter(|e| e.sent() == Some(Sent::NoAnswer)).count()
    }

    fn push(&mut self, text: String, from: From) -> u64 {
        self.last_id += 1;
        self.entries.push(Entry { id: self.last_id, text, from, session: self.session, first_ask: None });
        self.trim();
        self.last_id
    }

    /// Drops the oldest finished entries until the conversation fits.
    fn trim(&mut self) {
        let mut chars: usize = self.entries.iter().map(|e| e.text.chars().count()).sum();
        while self.entries.len() > MOST_ENTRIES || chars > MOST_CHARS {
            let Some(at) = self.entries.iter().position(|e| !e.pending()) else { break };
            chars -= self.entries.remove(at).text.chars().count();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wdc_testkit::guard_assert;

    fn at(base: Instant, secs: u64) -> Instant {
        base + Duration::from_secs(secs)
    }

    fn session(name: &str) -> (Talk, Instant) {
        let mut t = Talk::default();
        t.connected(name);
        (t, Instant::now())
    }

    fn states(t: &Talk) -> Vec<Sent> {
        t.entries().iter().filter_map(Entry::sent).collect()
    }

    #[test]
    fn messages_are_given_in_order_and_each_only_once() {
        let (mut t, n) = session("a");
        let one = t.write(" one ").unwrap();
        let two = t.write("two").unwrap();
        assert_eq!(t.ask(false, n), Some((one, "one".into())));
        let next = t.ask(false, at(n, 1));
        guard_assert!("talk-given-once", next == Some((two, "two".into())), "a given message is not given again: {next:?}");
        assert_eq!(t.ask(false, at(n, 2)), None);
        assert_eq!(states(&t), [Sent::Given, Sent::Given]);
    }

    #[test]
    fn nothing_is_given_while_paused() {
        let (mut t, n) = session("a");
        t.write("one").unwrap();
        let given = t.ask(true, n);
        guard_assert!("talk-paused", given.is_none(), "nothing is given while paused: {given:?}");
        assert_eq!(states(&t), [Sent::Waiting]);
        assert_eq!(t.phase(n), Phase::Listening);
        assert!(t.ask(false, at(n, 1)).is_some(), "delivered after resume");
    }

    #[test]
    fn a_message_of_an_ended_session_is_held_until_the_person_sends_it_again() {
        let (mut t, n) = session("a");
        let given = t.write("given").unwrap();
        t.ask(false, n);
        let waiting = t.write("waiting").unwrap();
        t.disconnected();
        assert_eq!(t.write("nobody"), Err(Refused::NoSession));
        t.connected("a");
        let got = t.ask(false, at(n, 1));
        guard_assert!("talk-held", got.is_none(), "a message of an ended session is never given by itself: {got:?}");
        assert_eq!(states(&t), [Sent::NotDelivered], "the answered or unanswered ones went at the first wait");
        assert!(!t.send_again(given), "a given one is not sent again");
        assert!(t.send_again(waiting));
        assert_eq!(t.ask(false, at(n, 2)), Some((waiting, "waiting".into())));
        assert!(!t.discard(waiting), "only a not delivered one is discarded");
        t.disconnected();
        assert_eq!(states(&t), [Sent::NoAnswer]);
    }

    #[test]
    fn the_entries_of_an_ended_session_stay_until_a_new_one_waits() {
        let (mut t, n) = session("a");
        t.write("q").unwrap();
        t.ask(false, n);
        t.reply("r", n).unwrap();
        t.write("late").unwrap();
        t.disconnected();
        assert_eq!(t.entries().len(), 3);
        t.connected("b");
        assert_eq!(t.entries().len(), 3, "nothing goes before a wait");
        t.end(n);
        let left: Vec<&str> = t.entries().iter().map(|e| e.text.as_str()).collect();
        assert_eq!(left, ["late"]);
        let late = t.entries()[0].id;
        assert!(t.discard(late));
        assert!(t.entries().is_empty());
    }

    #[test]
    fn a_reply_answers_the_oldest_given_message_and_asks_alone_prove_nothing() {
        let (mut t, n) = session("a");
        t.write("one").unwrap();
        t.ask(false, n);
        // The next wait and the reply, in either order.
        t.ask(false, at(n, 1));
        t.ask(false, at(n, 10));
        assert_eq!(states(&t), [Sent::Given], "9 s of asks prove nothing yet");
        t.reply("yes", at(n, 10)).unwrap();
        assert_eq!(states(&t), [Sent::Answered]);
        assert_eq!(t.entries()[1].from, From::Agent("a".into()));

        t.write("two").unwrap();
        let two = t.ask(false, at(n, 20)).unwrap().0;
        t.ask(false, at(n, 21));
        t.ask(false, at(n, 31));
        assert_eq!(states(&t), [Sent::Answered, Sent::NoAnswer]);
        t.reply("late", at(n, 32)).unwrap();
        assert_eq!(states(&t), [Sent::Answered, Sent::NoAnswer], "a reply with no given message is just shown");
        assert!(t.back(two), "no reply to it, so it can still be put back");
        assert_eq!(t.ask(false, at(n, 33)), Some((two, "two".into())));
    }

    #[test]
    fn back_only_touches_an_unanswered_message_of_this_session() {
        let (mut t, n) = session("a");
        let one = t.write("one").unwrap();
        t.ask(false, n);
        t.reply("r", n).unwrap();
        assert!(!t.back(one), "answered");
        assert!(!t.back(999), "unknown");
        let two = t.write("two").unwrap();
        t.ask(false, n);
        t.disconnected();
        t.connected("a");
        assert!(!t.back(two), "of an earlier session");
        assert_eq!(states(&t), [Sent::Answered, Sent::NoAnswer]);
    }

    #[test]
    fn a_message_is_refused_when_empty_too_long_unconnected_or_too_many() {
        let mut t = Talk::default();
        assert_eq!(t.write("x"), Err(Refused::NoSession));
        t.connected("a");
        assert_eq!(t.write("  \n "), Err(Refused::Empty));
        assert_eq!(t.write(&"é".repeat(MOST_TEXT + 1)), Err(Refused::TooLong));
        for _ in 0..5 {
            t.write(&"é".repeat(MOST_TEXT)).unwrap();
        }
        t.disconnected();
        t.connected("a");
        for _ in 5..MOST_PENDING {
            t.write("q").unwrap();
        }
        t.ask(false, Instant::now());
        assert_eq!(t.write("more"), Err(Refused::Full), "waiting, given and not delivered count together");
    }

    #[test]
    fn a_thousand_replies_show_twenty_and_the_persons_messages_stay() {
        let (mut t, n) = session("a");
        for i in 0..MOST_PENDING {
            t.write(&format!("{i:<4000}|")[..MOST_TEXT]).unwrap();
        }
        let long = "r".repeat(MOST_TEXT);
        let shown = (0..1000).filter(|_| t.reply(&long, n).is_ok()).count();
        guard_assert!("reply-flood", shown == MOST_REPLIES, "{shown} replies were taken");
        assert_eq!(states(&t).iter().filter(|s| **s == Sent::Waiting).count(), MOST_PENDING);
        let chars: usize = t.entries().iter().map(|e| e.text.chars().count()).sum();
        assert!(t.entries().len() <= MOST_ENTRIES && chars <= MOST_CHARS, "{} entries, {chars}", t.entries().len());
        t.disconnected();
        t.connected("a");
        assert_eq!(t.entries().iter().filter(|e| e.sent() == Some(Sent::NotDelivered)).count(), MOST_PENDING);

        // Many short ones: bounded by the count too.
        let mut t = Talk::default();
        t.connected("a");
        for _ in 0..50 {
            let id = t.write("q").unwrap();
            t.ask(false, n);
            for _ in 0..5 {
                t.reply("a", n).unwrap();
            }
            assert!(!t.back(id));
        }
        assert_eq!(t.entries().len(), MOST_ENTRIES);
    }

    #[test]
    fn the_phase_follows_asks_returns_calls_and_replies() {
        let (mut t, n) = session("a");
        t.call_started(n);
        assert_eq!(t.phase(n), Phase::Never, "it never waited");
        t.call_finished(n);
        t.ask(false, at(n, 200));
        assert_eq!(t.phase(at(n, 204)), Phase::Listening);
        assert_eq!(t.phase(at(n, 205)), Phase::Stopped);
        assert!(t.tick(at(n, 205)) && !t.tick(at(n, 206)), "told once");
        t.end(at(n, 300));
        assert_eq!(t.phase(at(n, 314)), Phase::Listening);
        assert_eq!(t.phase(at(n, 315)), Phase::Stopped);
        t.call_started(at(n, 400));
        t.call_finished(at(n, 401));
        assert_eq!(t.phase(at(n, 520)), Phase::Working);
        assert_eq!(t.phase(at(n, 521)), Phase::Stopped);
        t.reply("r", at(n, 600)).unwrap();
        assert_eq!(t.phase(at(n, 629)), Phase::Working);
        assert_eq!(t.phase(at(n, 630)), Phase::Stopped);
    }

    #[test]
    fn a_reply_under_way_is_working_however_long_and_its_end_is_not_another_call() {
        let (mut t, n) = session("a");
        t.write("q").unwrap();
        t.ask(false, n);
        t.reply_started(at(n, 100));
        let far = at(n, 5000);
        let phase = t.phase(far);
        guard_assert!("talk-replying", phase == Phase::Working, "a reply at the pause is under way: {phase:?}");
        // A shown one counts for its 30 s and no longer.
        t.reply("r", far).unwrap();
        t.reply_finished(far);
        assert_eq!(t.phase(at(n, 5029)), Phase::Working);
        assert_eq!(t.phase(at(n, 5030)), Phase::Stopped);
        // A refused one adds nothing.
        t.reply_started(at(n, 6000));
        t.reply_finished(at(n, 6001));
        assert_eq!(t.phase(at(n, 6001)), Phase::Stopped);
        // The end of a session leaves none counted.
        t.reply_started(at(n, 7000));
        t.disconnected();
        t.connected("a");
        t.ask(false, at(n, 7001));
        assert_eq!(t.phase(at(n, 7006)), Phase::Stopped);
    }

    #[test]
    fn a_given_message_keeps_the_agent_working_until_an_ask_or_two_minutes_without_a_sign() {
        let (mut t, n) = session("a");
        t.write("q").unwrap();
        t.ask(false, n);
        assert_eq!(t.phase(at(n, 119)), Phase::Working);
        assert_eq!(t.phase(at(n, 120)), Phase::Stopped);
        t.call_started(at(n, 100));
        t.call_finished(at(n, 110));
        assert_eq!(t.phase(at(n, 229)), Phase::Working, "from the last sign");
        t.ask(false, at(n, 230));
        assert_eq!(t.phase(at(n, 236)), Phase::Stopped, "an ask ends it");
    }

    #[test]
    fn an_ask_that_ends_the_wait_for_an_answer_says_the_window_changed() {
        let (mut t, n) = session("a");
        t.write("q").unwrap();
        let ask = |t: &mut Talk, s| t.wait_asked(&json!({ "do": "ask" }), false, at(n, s)).unwrap();
        assert!(ask(&mut t, 0).changed, "given");
        ask(&mut t, 1);
        let before = t.phase(at(n, 1));
        let last = ask(&mut t, 11);
        assert_eq!(states(&t), [Sent::NoAnswer]);
        assert_eq!(t.phase(at(n, 11)), before, "the phase alone would not tell");
        assert!(last.changed);
        assert!(!ask(&mut t, 12).changed, "and once");
    }

    #[test]
    fn sending_again_starts_the_reply_limit_again() {
        let (mut t, n) = session("a");
        let id = t.write("q").unwrap();
        t.disconnected();
        t.connected("a");
        for _ in 0..MOST_REPLIES {
            t.reply("r", n).unwrap();
        }
        assert!(t.reply("r", n).is_err());
        assert!(t.send_again(id));
        assert!(t.reply("r", n).is_ok());
    }

    #[test]
    fn a_long_call_is_working_all_along() {
        let (mut t, n) = session("a");
        t.ask(false, n);
        t.call_started(at(n, 1));
        for s in (1..=601).step_by(1) {
            t.tick(at(n, s));
            assert_eq!(t.phase(at(n, s)), Phase::Working, "at {s} s");
        }
        t.call_finished(at(n, 601));
        assert_eq!(t.phase(at(n, 720)), Phase::Working);
        assert_eq!(t.phase(at(n, 721)), Phase::Stopped);
        t.ask(false, at(n, 800));
        assert_eq!(t.phase(at(n, 800)), Phase::Listening);
    }

    #[test]
    fn an_hour_with_nothing_said_changes_nothing_at_any_clients_times() {
        for back_after in [20 * 60, 240, 50] {
            let (mut t, n) = session("a");
            t.ask(false, n);
            let mut started = 0;
            for s in 1..=3600u64 {
                let now = at(n, s);
                if s - started == back_after {
                    t.end(now);
                } else if s - started == back_after + 1 {
                    started = s;
                    t.ask(false, now);
                } else if s - started < back_after {
                    t.ask(false, now);
                }
                assert_eq!(t.phase(now), Phase::Listening, "at {s} s of {back_after}");
                assert!(!t.tick(now), "at {s} s of {back_after}");
            }
            assert!(t.entries().is_empty());
        }
    }
}
