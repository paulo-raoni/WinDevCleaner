//! The approval card, the person's answer, and the apply that follows it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use serde_json::Value;

use wdc_core::i18n::Msg;
use wdc_core::plan::Plan;
use wdc_core::presence::{self, Method, Proof};
use wdc_core::quarantine;
use wdc_core::tools;

use super::{now_secs, AppCore, View};

/// The person's answer on the approval card.
pub enum Decision {
    Approve(Proof),
    Reject,
}

/// A plan waiting for the person's approval (plan, sections 4.6 and 7).
pub struct Approval {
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
        {
            let mut d = self.decision.lock().unwrap();
            if d.is_some() {
                return Err("another approval is already waiting for the person".into());
            }
            *d = Some(tx);
        }
        let hello = presence::hello_available();
        {
            let mut s = self.shared.lock().unwrap();
            s.approval.approval = Some(Approval { plan, purge_now, agent, hello, busy: false, error: None });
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
        self.shared.lock().unwrap().approval.approval = None;
        self.ctx.request_repaint();
        Ok(answer)
    }

    /// The card's Approve button: Windows Hello when set up, else the click is the proof.
    pub(crate) fn approve(self: &Arc<Self>) {
        let (hello, message) = {
            let mut s = self.shared.lock().unwrap();
            let Some(a) = s.approval.approval.as_mut() else { return };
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
            self.send_decision(Decision::Approve(Proof::new(Method::AppApproval)));
            return;
        }
        let hwnd = presence::foreground_window();
        let me = self.clone();
        std::thread::Builder::new()
            .name("hello".into())
            .spawn(move || match presence::hello(hwnd, &message) {
                Ok(p) => me.send_decision(Decision::Approve(p)),
                Err(e) => {
                    let lang = me.lang();
                    if let Some(a) = me.shared.lock().unwrap().approval.approval.as_mut() {
                        a.busy = false;
                        a.error = Some(e.text(lang));
                    }
                    me.ctx.request_repaint();
                }
            })
            .ok();
    }

    pub(crate) fn reject(&self) {
        self.send_decision(Decision::Reject);
    }

    fn send_decision(&self, d: Decision) {
        if let Some(tx) = self.decision.lock().unwrap().as_ref() {
            let _ = tx.send(d);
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
