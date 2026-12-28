//! "Plan": the drafted plan.

use std::sync::Arc;

use serde_json::Value;

use wdc_core::apply::ApplyReport;
use wdc_core::plan::Draft;
use wdc_core::tools;

use super::notice::Who;
use super::{AppCore, View};

#[derive(Default)]
pub struct State {
    pub draft: Option<Result<Arc<Draft>, String>>,
    /// How many drafts are being made now.
    pub drafting: u32,
    /// The result that was on screen when the latest draft was made: that draft is newer.
    pub after: Option<Arc<ApplyReport>>,
}

impl AppCore {
    /// Drafts a plan (by the person or an agent) and shows it.
    pub(crate) fn draft_plan(&self, opts: &wdc_core::plan::DraftOptions, who: Who) -> Result<Value, String> {
        self.shared.lock().unwrap().plan.drafting += 1;
        self.ctx.request_repaint();
        self.run_draft(opts, who)
    }

    /// Makes a draft already counted in `drafting`.
    fn run_draft(&self, opts: &wdc_core::plan::DraftOptions, who: Who) -> Result<Value, String> {
        let _background = wdc_core::background::ThreadBackground::enter();
        let result = tools::run_plan(opts, &self.data_dir);
        let value = result.as_ref().map(|(d, file)| tools::plan_json(d, file)).map_err(|e| e.clone());
        {
            let mut s = self.shared.lock().unwrap();
            s.plan.drafting -= 1;
            s.plan.draft = Some(result.map(|(d, _)| Arc::new(d)));
            s.plan.after = s.approval.last_apply.clone();
            s.follow(View::Plan, who);
        }
        self.ctx.request_repaint();
        value
    }

    /// The person drafts: the last result goes, and while a draft is being made no other starts.
    pub(crate) fn start_draft(self: &Arc<Self>) {
        {
            let mut s = self.shared.lock().unwrap();
            if s.plan.drafting > 0 {
                return;
            }
            s.plan.drafting += 1;
            s.approval.last_apply = None;
        }
        self.ctx.request_repaint();
        let me = self.clone();
        let started = std::thread::Builder::new().name("plan".into()).spawn(move || {
            let _ = me.run_draft(&wdc_core::plan::DraftOptions::default(), Who::You);
        });
        if let Err(e) = started {
            let mut s = self.shared.lock().unwrap();
            s.plan.drafting -= 1;
            s.plan.draft = Some(Err(e.to_string()));
        }
    }

    /// The agent's `plan` call.
    pub(super) fn agent_plan(&self, args: &Value) -> Result<Value, String> {
        let opts = tools::parse_plan_args(args)?;
        self.draft_plan(&opts, self.who_is_the_agent())
    }
}
