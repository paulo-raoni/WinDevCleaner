//! The approval card, the person's answer, and the apply that follows it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use serde_json::Value;

use wdc_core::i18n::Msg;
use wdc_core::plan::Plan;
use wdc_core::presence::{self, Method, PresenceError, Proof};
use wdc_core::quarantine;
use wdc_core::tools;

use super::{now_secs, AppCore, Shared, View};

/// The person's answer on the approval card.
pub enum Decision {
    Approve(Proof),
    Reject,
}

/// A plan waiting for the person's approval (plan, sections 4.6 and 7).
pub struct Approval {
    /// Unique for the life of the process; an answer names the request it is for.
    pub id: u64,
    pub plan: Arc<Plan>,
    pub purge_now: bool,
    /// The agent that asked, or None when the person started it.
    pub agent: Option<String>,
    /// Windows Hello is set up: the card approves with it, else with the click itself.
    pub hello: bool,
    /// Windows Hello is asking now.
    pub busy: bool,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct State {
    pub approval: Option<Approval>,
    pub last_apply: Option<Arc<wdc_core::apply::ApplyReport>>,
}

/// How long an approval card waits for the person.
fn approval_timeout() -> Duration {
    let secs = std::env::var("WDC_APPROVAL_TIMEOUT_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(300u64);
    Duration::from_secs(secs.clamp(1, 3600))
}

impl AppCore {
    /// Shows the approval card and waits for the person, the timeout, or the agent leaving.
    /// None when nobody answered.
    fn ask_approval(&self, plan: Arc<Plan>, purge_now: bool, agent: Option<String>, cancel: Option<&AtomicBool>) -> Result<Option<Decision>, String> {
        let (tx, rx) = mpsc::channel();
        let id = self.next_approval.fetch_add(1, Ordering::SeqCst);
        {
            let mut d = self.decision.lock().unwrap();
            if d.is_some() {
                return Err("another approval is already waiting for the person".into());
            }
            *d = Some((id, tx));
        }
        let hello = presence::hello_available();
        {
            let mut s = self.shared.lock().unwrap();
            s.approval.approval = Some(Approval { id, plan, purge_now, agent, hello, busy: false, error: None });
            s.view = View::Plan;
        }
        self.ctx.request_repaint();
        let deadline = Instant::now() + approval_timeout();
        let answer = loop {
            if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) || Instant::now() >= deadline {
                break None;
            }
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(d) => break Some(d),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break None,
            }
        };
        *self.decision.lock().unwrap() = None;
        {
            // Another request may already have opened; its card stays.
            let mut s = self.shared.lock().unwrap();
            if s.approval.approval.as_ref().is_some_and(|a| a.id == id) {
                s.approval.approval = None;
            }
        }
        self.ctx.request_repaint();
        Ok(answer)
    }

    /// The open approval request with this id, or none when that request is no longer open.
    #[allow(unused_mut, unused_assignments, unused_variables)]
    fn open_approval(s: &mut Shared, id: u64) -> Option<&mut Approval> {
        let mut ok = true;
        // GUARD-BEGIN(approval-request)
        ok = s.approval.approval.as_ref().is_some_and(|a| a.id == id);
        // GUARD-END(approval-request)
        if ok {
            s.approval.approval.as_mut()
        } else {
            None
        }
    }

    /// The card's Approve button: Windows Hello when set up, else the click is the proof.
    pub(crate) fn approve(self: &Arc<Self>, id: u64) {
        let (hello, message) = {
            let mut s = self.shared.lock().unwrap();
            let Some(a) = Self::open_approval(&mut s, id) else { return };
            if a.busy {
                return;
            }
            a.error = None;
            a.busy = a.hello;
            let lang = *self.lang.lock().unwrap();
            let msg = lang.fmt(
                Msg::CliApplyWhat,
                &[("n", &a.plan.items.len().to_string()), ("size", &wdc_core::fmt::bytes(a.plan.bytes_on_disk())), ("hash", a.plan.short_hash())],
            );
            (a.hello, msg)
        };
        if !hello {
            self.send_decision(id, Decision::Approve(Proof::new(Method::AppApproval)));
            return;
        }
        let hwnd = presence::foreground_window();
        let me = self.clone();
        std::thread::Builder::new()
            .name("hello".into())
            .spawn(move || me.hello_answered(id, presence::hello(hwnd, &message)))
            .ok();
    }

    /// What Windows Hello answered for the request `id`.
    fn hello_answered(&self, id: u64, answer: Result<Proof, PresenceError>) {
        match answer {
            Ok(p) => self.send_decision(id, Decision::Approve(p)),
            Err(e) => {
                let lang = self.lang();
                if let Some(a) = Self::open_approval(&mut self.shared.lock().unwrap(), id) {
                    a.busy = false;
                    a.error = Some(e.text(lang));
                }
                self.ctx.request_repaint();
            }
        }
    }

    pub(crate) fn reject(&self, id: u64) {
        self.send_decision(id, Decision::Reject);
    }

    /// Hands the answer to the request `id`, only while that request is the open one.
    #[allow(unused_mut, unused_assignments, unused_variables)]
    fn send_decision(&self, id: u64, d: Decision) {
        if let Some((open, tx)) = self.decision.lock().unwrap().as_ref() {
            let mut ok = true;
            // GUARD-BEGIN(approval-answer)
            ok = *open == id;
            // GUARD-END(approval-answer)
            if ok {
                let _ = tx.send(d);
            }
        }
    }

    fn run_apply(&self, plan: &Plan, purge_now: bool, proof: &Proof) -> Result<Arc<wdc_core::apply::ApplyReport>, String> {
        let _background = wdc_core::background::ThreadBackground::enter();
        let opts = wdc_core::apply::ApplyOptions { purge_now, explained: true };
        let rules = wdc_core::rules::RuleSet::built_in();
        let ctx = wdc_core::rules::Context::system();
        let r = wdc_core::apply::apply(plan, &rules, &ctx, &self.data_dir, &opts, proof, now_secs())
            .map(Arc::new)
            .map_err(|r| r.0.text(self.lang()));
        {
            let mut s = self.shared.lock().unwrap();
            if let Ok(rep) = &r {
                s.approval.last_apply = Some(rep.clone());
            }
            s.quarantine.items = Some(Arc::new(quarantine::list(&self.data_dir)));
        }
        self.ctx.request_repaint();
        r
    }

    /// The person's "Move to quarantine" on the drafted plan: the same card, then apply.
    pub(crate) fn start_human_apply(self: &Arc<Self>, purge_now: bool) {
        let plan = match self.shared.lock().unwrap().plan.draft.as_ref() {
            Some(Ok(d)) => Arc::new(d.plan.clone()),
            _ => return,
        };
        let me = self.clone();
        std::thread::Builder::new()
            .name("apply".into())
            .spawn(move || {
                if let Ok(Some(Decision::Approve(proof))) = me.ask_approval(plan.clone(), purge_now, None, None) {
                    let _ = me.run_apply(&plan, purge_now, &proof);
                }
            })
            .ok();
    }

    /// The agent's `request_apply` call.
    pub(super) fn agent_request_apply(&self, args: &Value, cancel: &AtomicBool) -> Result<Value, String> {
        let (hash, purge_now) = tools::parse_request_apply_args(args)?;
        let plan = Plan::find_in(&self.data_dir, &hash)?;
        if let Some(r) = plan.refusal(now_secs()) {
            return Ok(serde_json::json!({ "status": "refused", "reason": r, "changed": false }));
        }
        let plan = Arc::new(plan);
        let client = self.control.state().client.unwrap_or_default();
        // The agent waits here while the person decides on the card.
        match self.ask_approval(plan.clone(), purge_now, Some(client), Some(cancel))? {
            Some(Decision::Approve(proof)) => {
                let report = self.run_apply(&plan, purge_now, &proof)?;
                Ok(serde_json::json!({
                    "status": "approved",
                    "changed": report.moved > 0,
                    "moved": report.moved,
                    "moved_bytes": report.moved_bytes,
                    "skipped": report.skipped,
                    "skipped_bytes": report.skipped_bytes,
                    "purged_bytes": report.purged_bytes,
                    "report": report.as_ref(),
                }))
            }
            Some(Decision::Reject) => Ok(serde_json::json!({ "status": "rejected", "changed": false })),
            None => Ok(serde_json::json!({ "status": "timed-out", "changed": false })),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::thread::JoinHandle;

    use eframe::egui;
    use wdc_core::i18n::Lang;
    use wdc_testkit::{fresh_dir, guard_assert, remove_tree};

    use super::*;

    /// How long a test waits for another thread before it gives up.
    const WAIT: Duration = Duration::from_secs(10);
    /// How long an answer that was sent has to reach its request.
    const DELIVERY: Duration = Duration::from_secs(2);

    /// A request waiting on its own thread, as `ask_approval` leaves it.
    struct Request {
        id: u64,
        cancel: Arc<AtomicBool>,
        thread: JoinHandle<Result<Option<Decision>, String>>,
    }

    impl Request {
        fn open(core: &Arc<AppCore>) -> Request {
            let cancel = Arc::new(AtomicBool::new(false));
            let (me, stop) = (core.clone(), cancel.clone());
            let thread = std::thread::spawn(move || me.ask_approval(Arc::new(Plan::new(Vec::new(), 0)), false, None, Some(&stop)));
            let deadline = Instant::now() + WAIT;
            loop {
                if let Some(id) = core.shared.lock().unwrap().approval.approval.as_ref().map(|a| a.id) {
                    return Request { id, cancel, thread };
                }
                if Instant::now() >= deadline || thread.is_finished() {
                    cancel.store(true, Ordering::SeqCst);
                    let _ = thread.join();
                    panic!("the approval request never opened");
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        /// Ends the request as an agent leaving does, and returns what it had received.
        fn end(self) -> Option<Decision> {
            self.cancel.store(true, Ordering::SeqCst);
            self.thread.join().expect("request thread").expect("request")
        }

        /// Gives an answer already sent the time to arrive, then ends the request.
        fn received(self) -> Option<Decision> {
            let deadline = Instant::now() + DELIVERY;
            while !self.thread.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            self.end()
        }
    }

    fn app(name: &str) -> (Arc<AppCore>, PathBuf) {
        let dir = fresh_dir(name);
        (Arc::new(AppCore::new(egui::Context::default(), dir.clone(), Lang::En)), dir)
    }

    fn proof() -> Proof {
        Proof::new(Method::WindowsHello)
    }

    #[test]
    fn a_late_answer_never_approves_another_request() {
        let (core, dir) = app("approval-answer");
        let a = Request::open(&core);
        let old = a.id;
        let unanswered = a.end();

        let b = Request::open(&core);
        let new = b.id;
        core.hello_answered(old, Ok(proof()));
        core.reject(old);
        let late = b.received();

        let c = Request::open(&core);
        core.hello_answered(c.id, Ok(proof()));
        let own = c.received();
        remove_tree(&dir);

        guard_assert!("approval-answer", late.is_none(), "an answer to an earlier request reached the open one");
        assert!(unanswered.is_none());
        assert_ne!(old, new);
        assert!(matches!(own, Some(Decision::Approve(_))), "an answer to the open request is received");
    }

    #[test]
    fn a_late_failure_or_click_never_touches_another_request() {
        let (core, dir) = app("approval-request");
        let a = Request::open(&core);
        let old = a.id;
        a.end();

        let b = Request::open(&core);
        let state = || core.shared.lock().unwrap().approval.approval.as_ref().map(|a| (a.busy, a.error.clone()));
        let set = |busy: bool, error: Option<String>| {
            if let Some(a) = core.shared.lock().unwrap().approval.approval.as_mut() {
                a.busy = busy;
                a.error = error;
            }
        };
        set(true, None);
        core.hello_answered(old, Err(PresenceError::Canceled));
        let after_failure = state();
        // A click clears the error of the request it is for, so one set here shows a touch.
        set(false, Some("kept".into()));
        core.approve(old);
        let after_click = state();
        let decision = b.received();
        remove_tree(&dir);

        guard_assert!("approval-request", after_failure == Some((true, None)), "a late failure changed the open request: {after_failure:?}");
        guard_assert!("approval-request", after_click == Some((false, Some("kept".into()))), "a late click changed the open request: {after_click:?}");
        assert!(decision.is_none());
    }
}
