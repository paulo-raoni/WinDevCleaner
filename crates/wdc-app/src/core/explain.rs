//! "Explain": why a path is here and what deleting it would free.

use std::sync::Arc;

use serde_json::Value;

use wdc_core::tools;

use super::notice::Who;
use super::{AppCore, View};

#[derive(Default)]
pub struct State {
    pub explanation: Option<Arc<wdc_core::explain::Explanation>>,
    /// The explanation whose details the person opened; another one starts closed.
    pub opened: Option<Arc<wdc_core::explain::Explanation>>,
}

impl AppCore {
    /// Explains a folder for the human ("What is this folder?", inside it on Space).
    pub(crate) fn start_explain(self: &Arc<Self>, path: String) {
        let me = self.clone();
        std::thread::Builder::new()
            .name("explain".into())
            .spawn(move || {
                let _background = wdc_core::background::ThreadBackground::enter();
                let e = tools::run_explain(&path, &me.data_dir);
                let mut s = me.shared.lock().unwrap();
                s.explain.explanation = Some(Arc::new(e));
                s.follow(View::Explain, Who::You);
                drop(s);
                me.ctx.request_repaint();
            })
            .ok();
    }

    /// The agent's `explain` call.
    pub(super) fn agent_explain(&self, args: &Value) -> Result<Value, String> {
        let path = tools::parse_explain_args(args)?;
        let _background = wdc_core::background::ThreadBackground::enter();
        let e = tools::run_explain(&path, &self.data_dir);
        let value = serde_json::to_value(&e).map_err(|e| e.to_string());
        let who = self.who_is_the_agent();
        {
            // The window shows the explanation the agent is reading.
            let mut s = self.shared.lock().unwrap();
            s.explain.explanation = Some(Arc::new(e));
            s.follow(View::Explain, who);
        }
        self.ctx.request_repaint();
        value
    }
}
