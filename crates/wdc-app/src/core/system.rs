//! System items: what Windows itself manages.

use std::sync::{Arc, PoisonError};
use std::thread::JoinHandle;

use serde_json::Value;

use wdc_core::tools;

use super::{AppCore, View};

#[derive(Default)]
pub struct State {
    pub items: Option<Arc<Vec<wdc_core::system::SystemItem>>>,
    /// The kind whose row is open on the screen. The paging and the swap file are one row, and
    /// its kind is [`wdc_core::system::Kind::PageFile`].
    pub open: Option<wdc_core::system::Kind>,
    /// The person's read is running.
    pub reading: bool,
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
        self.read_system_items(wdc_core::system::system_items);
    }

    /// Runs `read` on a thread of its own, one at a time: none while one is running.
    pub(crate) fn read_system_items(
        self: &Arc<Self>,
        read: impl FnOnce() -> Vec<wdc_core::system::SystemItem> + Send + 'static,
    ) -> Option<JoinHandle<()>> {
        {
            let mut s = self.shared.lock().unwrap();
            if s.system.reading {
                return None;
            }
            s.system.reading = true;
        }
        let done = Reading(self.clone());
        std::thread::Builder::new()
            .name("system-items".into())
            .spawn(move || {
                let me = &done.0;
                let _background = wdc_core::background::ThreadBackground::enter();
                let items = read();
                me.shared.lock().unwrap().system.items = Some(Arc::new(items));
            })
            .ok()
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

/// Says that the read is over, however its thread ends, also when it never started.
struct Reading(Arc<AppCore>);

impl Drop for Reading {
    fn drop(&mut self) {
        self.0.shared.lock().unwrap_or_else(PoisonError::into_inner).system.reading = false;
        self.0.ctx.request_repaint();
    }
}
