//! System items: what Windows itself manages.

use std::sync::Arc;

use serde_json::Value;

use wdc_core::tools;

use super::{AppCore, View};

#[derive(Default)]
pub struct State {
    pub items: Option<Arc<Vec<wdc_core::system::SystemItem>>>,
}

impl State {
    /// Takes the system items in a finished scan's summary. A summary without them leaves the
    /// ones already read.
    pub(super) fn scan_finished(&mut self, summary: &Value) {
        let items = summary.get("system_items").and_then(|v| serde_json::from_value(v.clone()).ok());
        if let Some(items) = items {
            self.items = Some(Arc::new(items));
        }
    }
}

impl AppCore {
    /// Reads the system items for the human (the button of the system view).
    pub(crate) fn start_system_items(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new()
            .name("system-items".into())
            .spawn(move || {
                let _background = wdc_core::background::ThreadBackground::enter();
                let items = wdc_core::system::system_items();
                me.shared.lock().unwrap().system.items = Some(Arc::new(items));
                me.ctx.request_repaint();
            })
            .ok();
    }

    /// The agent's `system_items` call.
    pub(super) fn agent_system_items(&self) -> Result<Value, String> {
        let _background = wdc_core::background::ThreadBackground::enter();
        let items = wdc_core::system::system_items();
        let value = tools::system_items_value(&items);
        let who = self.who_is_the_agent();
        {
            let mut s = self.shared.lock().unwrap();
            s.system.items = Some(Arc::new(items));
            s.follow(View::System, who);
        }
        self.ctx.request_repaint();
        Ok(value)
    }
}
