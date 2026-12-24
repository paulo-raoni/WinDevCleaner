//! Installed programs and the folders an uninstall left behind.

use std::sync::Arc;

use serde_json::Value;

use wdc_core::tools;

use super::{AppCore, View};

#[derive(Default)]
pub struct State {
    pub report: Option<Arc<wdc_core::programs::Report>>,
}

impl AppCore {
    /// Reads the installed programs for the human (the button of the programs view).
    pub(crate) fn start_programs(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new()
            .name("programs".into())
            .spawn(move || {
                let _background = wdc_core::background::ThreadBackground::enter();
                let (report, _) = tools::run_programs(&me.data_dir);
                me.shared.lock().unwrap().programs.report = Some(Arc::new(report));
                me.ctx.request_repaint();
            })
            .ok();
    }

    /// The agent's `programs` call.
    pub(super) fn agent_programs(&self) -> Result<Value, String> {
        let _background = wdc_core::background::ThreadBackground::enter();
        let (report, value) = tools::run_programs(&self.data_dir);
        let who = self.who_is_the_agent();
        {
            // The window shows the list the agent is reading.
            let mut s = self.shared.lock().unwrap();
            s.programs.report = Some(Arc::new(report));
            s.follow(View::Programs, who);
        }
        self.ctx.request_repaint();
        Ok(value)
    }
}
