//! "What grew?": the comparison with the previous scan.

use std::sync::Arc;

use serde_json::Value;

use wdc_core::tools;

use super::{AppCore, View};

#[derive(Default)]
pub struct State {
    /// The latest comparison with the previous scan of the same folders, or why there is none.
    pub diff: Option<Result<Arc<wdc_core::diff::Diff>, String>>,
}

impl State {
    /// Takes the comparison a finished scan brings.
    pub(super) fn scan_finished(&mut self, diff: Result<Arc<wdc_core::diff::Diff>, String>) {
        self.diff = Some(diff);
    }
}

impl AppCore {
    /// The agent's `diff` call.
    pub(super) fn agent_diff(&self, args: &Value) -> Result<Value, String> {
        let opts = tools::parse_diff_args(args)?;
        let result = tools::run_diff(&self.data_dir, opts).map(Arc::new);
        let value = result.as_ref().map(|d| serde_json::to_value(d.as_ref()).unwrap_or(Value::Null)).map_err(|e| e.clone());
        let who = self.who_is_the_agent();
        {
            // The window shows the comparison the agent is reading.
            let mut s = self.shared.lock().unwrap();
            s.growth.diff = Some(result);
            s.follow(View::Growth, who);
        }
        self.ctx.request_repaint();
        value
    }
}
