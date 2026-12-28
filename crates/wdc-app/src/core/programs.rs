//! Installed programs and the folders an uninstall left behind.

use std::sync::{Arc, PoisonError};
use std::thread::JoinHandle;

use serde_json::Value;

use wdc_core::programs::{Report, Scope, View as RegistryView};
use wdc_core::tools;

use super::{AppCore, View};

#[derive(Default)]
pub struct State {
    pub report: Option<Arc<wdc_core::programs::Report>>,
    /// The row that is open on the screen.
    pub open: Option<Open>,
    /// The person's read is running.
    pub reading: bool,
}

/// A row of the programs screen, by what it is and never by where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Open {
    Program(Scope, RegistryView, String),
    /// The folders of one uninstalled program: its name and publisher.
    Leftover(String, Option<String>),
    Errors,
}

impl AppCore {
    /// Reads the installed programs for the human (the button of the programs view).
    pub(crate) fn start_programs(self: &Arc<Self>) {
        let data = self.data_dir.clone();
        self.read_programs(move || tools::run_programs(&data).0);
    }

    /// Runs `read` on a thread of its own, one at a time: none while one is running.
    pub(crate) fn read_programs(self: &Arc<Self>, read: impl FnOnce() -> Report + Send + 'static) -> Option<JoinHandle<()>> {
        {
            let mut s = self.shared.lock().unwrap();
            if s.programs.reading {
                return None;
            }
            s.programs.reading = true;
        }
        let done = Reading(self.clone());
        std::thread::Builder::new()
            .name("programs".into())
            .spawn(move || {
                let me = &done.0;
                let _background = wdc_core::background::ThreadBackground::enter();
                let report = read();
                me.shared.lock().unwrap().programs.report = Some(Arc::new(report));
            })
            .ok()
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

/// Says that the read is over, however its thread ends, also when it never started.
struct Reading(Arc<AppCore>);

impl Drop for Reading {
    fn drop(&mut self) {
        self.0.shared.lock().unwrap_or_else(PoisonError::into_inner).programs.reading = false;
        self.0.ctx.request_repaint();
    }
}
