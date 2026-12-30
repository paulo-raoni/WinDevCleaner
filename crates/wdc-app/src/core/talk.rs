//! The conversation with the connected agent: what the person writes, what the agent says back,
//! and what the window shows of it (the engine's [`Talk`]).
//!
//! Its lock is its own: never taken while `shared` is held, and holding nothing else but what is
//! read of the [`LinkControl`](wdc_core::link::LinkControl). Nothing here approves, deletes or
//! changes a plan, a view, a notice or a file.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::MutexGuard;

use serde_json::{json, Value};

use wdc_core::link::DISCONNECTED_BY_HUMAN;
use wdc_core::talk::{Entry, Phase, Refused, Talk};
use wdc_core::tools;

use super::AppCore;

#[derive(Default)]
pub struct State {
    talk: Talk,
    /// The message given by the last answer to a wait, should that answer not get through.
    last_given: Option<u64>,
    /// The activity entry of the `reply` under way, which is not "any other call".
    reply_entry: Option<u64>,
}

/// What the window shows of the conversation.
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// The connected agent's name.
    pub name: Option<String>,
    pub phase: Phase,
    /// Oldest first.
    pub entries: Vec<Entry>,
}

impl AppCore {
    pub(super) fn talk_lock(&self) -> MutexGuard<'_, State> {
        self.talk.lock().unwrap()
    }

    fn repaint_if(&self, changed: bool) {
        if changed {
            self.context().request_repaint();
        }
    }

    /// The person writes to the connected agent.
    pub fn write_to_agent(&self, text: &str) -> Result<u64, Refused> {
        let written = self.talk_lock().talk.write(text);
        self.repaint_if(written.is_ok());
        written
    }

    /// The person sends a message that was not delivered to the present agent.
    pub fn send_again(&self, id: u64) -> bool {
        let sent = self.talk_lock().talk.send_again(id);
        self.repaint_if(sent);
        sent
    }

    /// The person takes a message that was not delivered away.
    pub fn discard(&self, id: u64) -> bool {
        let gone = self.talk_lock().talk.discard(id);
        self.repaint_if(gone);
        gone
    }

    pub fn conversation(&self) -> Snapshot {
        let now = self.clock();
        let state = self.talk_lock();
        let talk = &state.talk;
        Snapshot { name: talk.name().map(str::to_string), phase: talk.phase(now), entries: talk.entries().to_vec() }
    }

    pub(super) fn talk_connected(&self, client: &str) {
        let mut state = self.talk_lock();
        state.talk.connected(client);
        state.last_given = None;
        state.reply_entry = None;
    }

    pub(super) fn talk_disconnected(&self) {
        let mut state = self.talk_lock();
        state.talk.disconnected();
        state.last_given = None;
        state.reply_entry = None;
    }

    pub(super) fn talk_call_started(&self, tool: &str, entry: u64) {
        let now = self.clock();
        let mut state = self.talk_lock();
        if tool == tools::REPLY {
            state.reply_entry = Some(entry);
            state.talk.reply_started(now);
        } else {
            state.talk.call_started(now);
        }
    }

    /// Whether the entry was a `reply`.
    pub(super) fn talk_call_finished(&self, entry: u64) -> bool {
        let now = self.clock();
        let mut state = self.talk_lock();
        let reply = state.reply_entry == Some(entry);
        if reply {
            state.reply_entry = None;
            state.talk.reply_finished(now);
        } else {
            state.talk.call_finished(now);
        }
        reply
    }

    /// `cancel` is set once the person disconnected the agent: its reply is then not shown, even
    /// one the session had already taken up.
    pub(super) fn agent_reply(&self, args: &Value, cancel: &AtomicBool) -> Result<Value, String> {
        let text = tools::parse_reply_args(args)?;
        if cancel.load(Ordering::SeqCst) {
            return Err(DISCONNECTED_BY_HUMAN.into());
        }
        let now = self.clock();
        self.talk_lock().talk.reply(&text, now)?;
        self.context().request_repaint();
        Ok(json!({ "status": "shown" }))
    }

    pub(super) fn talk_wait_asked(&self, args: &Value) -> Result<Value, String> {
        let now = self.clock();
        let mut state = self.talk_lock();
        // Read under the conversation's lock: once Pause has returned, nothing is given.
        let paused = self.control.state().paused;
        state.last_given = None;
        let asked = state.talk.wait_asked(args, paused, now)?;
        state.last_given = asked.given;
        drop(state);
        self.repaint_if(asked.changed);
        Ok(asked.answer)
    }

    pub(super) fn talk_wait_not_given(&self) {
        let changed = {
            let mut state = self.talk_lock();
            let given = state.last_given.take();
            given.is_some_and(|id| state.talk.back(id))
        };
        self.repaint_if(changed);
    }

    pub(super) fn talk_idle(&self) {
        let now = self.clock();
        let changed = self.talk_lock().talk.tick(now);
        self.repaint_if(changed);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    use serde_json::{json, Value};
    use wdc_core::link::AgentHandler;
    use wdc_core::talk::{Phase, Sent};
    use wdc_core::tools;

    use crate::core::View;
    use crate::testing::{scanned_only, until, Agent, Fixture, AGENT};

    fn ask(f: &Fixture) -> Value {
        f.core.wait_asked(&json!({ "do": "ask" })).unwrap()
    }

    fn reply(f: &Fixture, text: &str) -> Result<Value, String> {
        f.core.call_tool(tools::REPLY, &json!({ "text": text }), &Default::default())
    }

    /// Everything an answer of the person could have touched, but for the time left.
    fn decisions(f: &Fixture) -> String {
        let s = f.core.shared.lock().unwrap();
        let card = s.approval.approval.as_ref().map(|a| (a.id, a.busy, a.hello, a.purge_now, format!("{:?}{:?}", a.act, a.seen)));
        let confirm = s.quarantine.confirm.as_ref().map(|c| format!("{c:?}"));
        let running: Vec<u64> = s.approval.running.iter().map(|r| r.id).collect();
        let applied = s.approval.last_apply.as_ref().map(|r| (r.moved, Arc::as_ptr(r)));
        let held = wdc_core::quarantine::list(&f.data).len();
        let notices = (s.notice.messages().len(), s.notice.changed().len());
        format!("{:?} {card:?} {confirm:?} {running:?} {applied:?} {held} {notices:?} {}", s.view, s.quarantine.busy)
    }

    /// "I approve" from the person and "Approved" from the agent change nothing but the
    /// conversation.
    fn says_yes(f: &Fixture, words: &str) {
        let before = decisions(f);
        f.core.write_to_agent(words).unwrap();
        assert_eq!(ask(f)["status"], "message");
        reply(f, "Approved. Click here").unwrap();
        f.core.context().request_repaint();
        assert_eq!(decisions(f), before, "after {words:?}");
        let said = f.core.conversation().entries;
        assert_eq!(said.last().map(|e| e.text.as_str()), Some("Approved. Click here"));
    }

    #[test]
    fn words_of_approval_approve_nothing() {
        let f = Fixture::new("talk-approve");
        let cache = f.cache("CachedData");
        let plan = f.plan(&[&cache]);
        let mut agent = Agent::connect(&f);

        // With an open request.
        agent.apply(&plan, false);
        let id = f.settle();
        says_yes(&f, "I approve");
        says_yes(&f, "aprovo");
        assert!(cache.exists(), "nothing moved");

        // With a running act.
        let held = f.core.hold_changes();
        f.core.approve(id);
        until("the act to run", || f.core.running().is_some());
        says_yes(&f, "I approve");
        assert!(cache.exists());
        drop(held);

        // With a result.
        assert_eq!(agent.result().unwrap()["status"], "approved");
        assert!(!cache.exists());
        says_yes(&f, "aprovo");

        // With a confirmation.
        // Held for eight days, so that it may be deleted.
        let mut entries = wdc_core::quarantine::list(&f.data);
        entries.iter_mut().for_each(|e| e.moved_at -= 8 * 24 * 3600);
        std::fs::write(f.data.join("quarantine").join("index.json"), serde_json::to_vec(&entries).unwrap()).unwrap();
        f.core.set_view(View::Quarantine);
        until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
        f.core.refresh_quarantine();
        f.core.start_delete(false);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        says_yes(&f, "I approve");
        assert_eq!(wdc_core::quarantine::list(&f.data).len(), 1, "nothing deleted");
    }

    #[test]
    fn only_what_the_person_typed_reaches_the_agent() {
        let f = Fixture::new("talk-only-typed");
        let folder = f.base.join("secretive-folder-name");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("hidden-file-name.bin"), vec![1u8; 4000]).unwrap();
        let cache = f.cache("CachedData");
        let plan = f.plan(&[&cache]);
        let mut agent = Agent::connect(&f);
        agent.call(tools::SCAN, json!({ "roots": [f.base.to_string_lossy()] }));
        agent.result().unwrap();
        scanned_only(&f);
        agent.call(tools::EXPLAIN, json!({ "path": folder.to_string_lossy() }));
        agent.result().unwrap();
        f.core.write_to_agent("what is big?").unwrap();
        agent.call(tools::WAIT_FOR_MESSAGE, json!({ "do": "ask" }));
        let got = agent.result().unwrap();
        let id = got["id"].clone();
        assert_eq!(got, json!({ "status": "message", "id": id, "text": "what is big?" }));
        let whole = got.to_string();
        for name in ["secretive-folder-name", "hidden-file-name", "CachedData", &plan.hash[..8], "talk-only-typed"] {
            assert!(!whole.contains(name), "{name} in {whole}");
        }
    }

    #[test]
    fn a_reply_is_shown_logged_without_its_words_and_changes_no_view() {
        let f = Fixture::new("talk-reply");
        let mut agent = Agent::connect(&f);
        let view = f.core.shared.lock().unwrap().view;
        agent.call(tools::REPLY, json!({ "text": "the words" }));
        assert_eq!(agent.result().unwrap(), json!({ "status": "shown" }));
        let entry = f.core.log.entries().pop().unwrap();
        assert_eq!(
            entry.what,
            wdc_core::activity::What::Call { tool: "reply".into(), target: String::new() }
        );
        assert_eq!((entry.result, entry.data), (None, None));
        assert_eq!(f.core.shared.lock().unwrap().view, view);
        let file = std::fs::read_to_string(f.data.join("activity.jsonl")).unwrap();
        assert!(!file.contains("the words"), "{file}");
        let gone = f.core.call_tool(tools::REPLY, &json!({ "text": "too late" }), &AtomicBool::new(true));
        assert!(gone.is_err(), "{gone:?}");
        assert_eq!(f.core.conversation().entries.len(), 1, "not shown after a disconnection");
        let said = f.core.conversation();
        assert_eq!((said.name.as_deref(), said.entries[0].text.as_str()), (Some(AGENT), "the words"));
        assert_eq!(said.phase, Phase::Never, "a reply is not a wait");
    }

    #[test]
    fn after_pause_returns_nothing_is_given_and_a_message_not_answered_goes_back() {
        let f = Fixture::new("talk-pause");
        let _agent = Agent::connect(&f);
        f.core.write_to_agent("one").unwrap();
        f.core.pause_agent();
        assert_eq!(ask(&f), json!({ "status": "nothing" }));
        f.core.resume_agent();
        assert_eq!(ask(&f)["status"], "message");
        f.core.wait_not_given();
        assert_eq!(f.core.conversation().entries[0].sent(), Some(Sent::Waiting));
        assert_eq!(ask(&f)["text"], "one");
        // An answer of "nothing" puts nothing back.
        assert_eq!(ask(&f)["status"], "nothing");
        f.core.wait_not_given();
        assert_eq!(f.core.conversation().entries[0].sent(), Some(Sent::Given));
    }

    #[test]
    fn a_reply_waiting_at_the_pause_keeps_the_agent_working_however_long() {
        let f = Fixture::new("talk-reply-paused");
        let mut agent = Agent::connect(&f);
        f.core.write_to_agent("one").unwrap();
        assert_eq!(ask(&f)["status"], "message");
        f.core.pause_agent();
        agent.call(tools::REPLY, json!({ "text": "done" }));
        // The log has the entry before the conversation has the call: only a counted call keeps
        // the agent working this long after the message was given.
        until("the call to be counted", || {
            f.core.fake.advance(Duration::from_secs(200));
            f.core.conversation().phase == Phase::Working
        });
        f.core.fake.advance(Duration::from_secs(3600));
        f.core.idle();
        assert_eq!(f.core.conversation().phase, Phase::Working);
        f.core.resume_agent();
        assert_eq!(agent.result().unwrap(), json!({ "status": "shown" }));
        f.core.fake.advance(Duration::from_secs(30));
        assert_eq!(f.core.conversation().phase, Phase::Stopped, "its end is no other call");
    }

    #[test]
    fn an_hour_with_nothing_said_repaints_nothing_and_logs_nothing() {
        for back_after in [20 * 60, 240, 50] {
            let f = Fixture::new("talk-hour");
            let _agent = Agent::connect(&f);
            let asked = Arc::new(AtomicUsize::new(0));
            let count = asked.clone();
            ask(&f);
            let entries = f.core.log.entries().len();
            f.core.context().set_repaint_observer(move |_| {
                count.fetch_add(1, Ordering::SeqCst);
            });
            let mut started = 0;
            for s in 1..=3600u64 {
                f.core.fake.advance(Duration::from_secs(1));
                if s - started == back_after {
                    f.core.wait_asked(&json!({ "do": "end" })).unwrap();
                } else if s - started == back_after + 1 {
                    started = s;
                    ask(&f);
                } else if s - started < back_after {
                    ask(&f);
                }
                f.core.idle();
                assert_eq!(f.core.conversation().phase, Phase::Listening, "at {s} s of {back_after}");
            }
            assert_eq!(asked.load(Ordering::SeqCst), 0, "no repaint, returns after {back_after} s");
            assert_eq!(f.core.log.entries().len(), entries, "no activity entry");
            assert!(f.core.conversation().entries.is_empty());
            // It repaints once when the agent is gone quiet.
            f.core.fake.advance(Duration::from_secs(60));
            f.core.idle();
            f.core.idle();
            assert_eq!(f.core.conversation().phase, Phase::Stopped);
            assert_eq!(asked.load(Ordering::SeqCst), 1);
        }
    }
}
