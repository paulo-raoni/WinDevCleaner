//! "Plan": the drafted plan.

use std::sync::Arc;

use serde_json::Value;

use wdc_core::plan::Draft;
use wdc_core::tools;

use super::notice::Who;
use super::{AppCore, View};

#[derive(Default)]
pub struct State {
    pub draft: Option<Result<Arc<Draft>, String>>,
}

impl AppCore {
    /// Drafts a plan (by the person or an agent) and shows it.
    pub(crate) fn draft_plan(&self, opts: &wdc_core::plan::DraftOptions, who: Who) -> Result<Value, String> {
        let _background = wdc_core::background::ThreadBackground::enter();
        let result = tools::run_plan(opts, &self.data_dir);
        let value = result.as_ref().map(|(d, file)| tools::plan_json(d, file)).map_err(|e| e.clone());
        {
            let mut s = self.shared.lock().unwrap();
            s.plan.draft = Some(result.map(|(d, _)| Arc::new(d)));
            s.follow(View::Plan, who);
        }
        self.ctx.request_repaint();
        value
    }

    pub(crate) fn start_draft(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new()
            .name("plan".into())
            .spawn(move || {
                let _ = me.draft_plan(&wdc_core::plan::DraftOptions::default(), Who::You);
            })
            .ok();
    }

    /// The agent's `plan` call.
    pub(super) fn agent_plan(&self, args: &Value) -> Result<Value, String> {
        let opts = tools::parse_plan_args(args)?;
        self.draft_plan(&opts, self.who_is_the_agent())
    }
}
