//! The app's state, shared by the window and the agent link. The window only reads it; scans
//! (by the human or by an agent) run on worker threads in background mode.
//!
//! One file per subject: its part of [`Shared`], what the person starts and what the agent's
//! tool call does.

pub mod act;
pub mod agent;
pub mod approval;
pub mod explain;
pub mod growth;
pub mod notice;
mod person;
pub mod plan;
pub mod programs;
pub mod quarantine;
pub mod seen;
pub mod space;
pub mod system;

pub(crate) use agent::start_agent_link;
pub use approval::{Approval, Decision};
pub use seen::Seen;
pub use space::{Loaded, ScanBy, ScanProgress};

use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use eframe::egui;

use wdc_core::activity;
use wdc_core::i18n::Lang;
use wdc_core::link::LinkControl;

/// Which view the window shows. It follows the agent: its scan shows the tree, its `diff` the
/// growth view, its `system_items` the system view, its `programs` the programs view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Space,
    Growth,
    System,
    Programs,
    Explain,
    Plan,
    Quarantine,
}

#[derive(Default)]
pub struct Shared {
    pub view: View,
    pub link_error: Option<String>,
    pub space: space::State,
    pub growth: growth::State,
    pub explain: explain::State,
    pub plan: plan::State,
    pub approval: approval::State,
    pub quarantine: quarantine::State,
    pub system: system::State,
    pub programs: programs::State,
    pub agent: agent::State,
    pub notice: notice::State,
}

pub struct AppCore {
    ctx: egui::Context,
    data_dir: PathBuf,
    pub(crate) lang: Mutex<Lang>,
    pub shared: Mutex<Shared>,
    pub log: activity::Log,
    pub control: Arc<LinkControl>,
    /// One scan at a time, whoever starts it.
    scan_lock: Mutex<()>,
    /// One change to the quarantine at a time: apply, restore and purge. Taken only once the
    /// proof exists, and always before `shared`.
    changes: Mutex<()>,
    /// One taskbar request at a time, so that the last one sent is the latest state. Taken
    /// before `shared`, and by nobody who holds it.
    attention: Mutex<()>,
    /// The id of the next approval request or confirmation.
    next_approval: AtomicU64,
    #[cfg(test)]
    pub(crate) fake: person::Fake,
}

fn now_secs() -> u64 {
    wdc_core::time::now_unix_ms() / 1000
}

impl AppCore {
    pub fn new(ctx: egui::Context, data_dir: PathBuf, lang: Lang) -> AppCore {
        AppCore {
            ctx,
            log: activity::Log::new(&data_dir),
            data_dir,
            lang: Mutex::new(lang),
            shared: Mutex::new(Shared::default()),
            control: LinkControl::new(),
            scan_lock: Mutex::new(()),
            changes: Mutex::new(()),
            attention: Mutex::new(()),
            next_approval: AtomicU64::new(1),
            #[cfg(test)]
            fake: Default::default(),
        }
    }

    /// An agent's tool call, without a session.
    #[cfg(test)]
    pub(crate) fn call_tool(
        &self,
        tool: &str,
        args: &serde_json::Value,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<serde_json::Value, String> {
        wdc_core::link::AgentHandler::call(self, tool, args, cancel)
    }

    #[cfg(test)]
    pub(crate) fn context(&self) -> egui::Context {
        self.ctx.clone()
    }

    /// Takes the change lock. It guards no data of its own, so a change that panicked leaves it
    /// as good as before. The released program ends on a panic, so this holds for builds that
    /// unwind.
    fn change_lock(&self) -> MutexGuard<'_, ()> {
        self.changes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds the change lock, as an apply, restore or purge under way does.
    #[cfg(test)]
    pub(crate) fn hold_changes(&self) -> MutexGuard<'_, ()> {
        self.change_lock()
    }

    pub(crate) fn lang(&self) -> Lang {
        *self.lang.lock().unwrap()
    }

    /// The person opens a screen.
    pub fn set_view(self: &Arc<Self>, v: View) {
        self.shared.lock().unwrap().open_screen(v);
        if v == View::Quarantine {
            self.start_learning_hello();
        }
        self.ctx.request_repaint();
    }
}
