//! The scan and the tree of where the space is.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

use wdc_core::scan::{Progress, ScanReport};
use wdc_core::tools;

use super::notice::Who;
use super::{AppCore, View};

/// Threads of a scan started with the "Scan faster" switch.
const FASTER_JOBS: usize = wdc_core::scan::MAX_JOBS;

/// The least time between two redraws that a scan's progress asks for: with the frame egui
/// takes off the wait, at most 4 a second.
const PROGRESS_REDRAW: Duration = Duration::from_millis(270);

/// Who started the scan in progress.
#[derive(Clone, Debug, PartialEq)]
pub enum ScanBy {
    Human,
    Agent(String),
}

#[derive(Clone, Debug)]
pub struct ScanProgress {
    pub by: ScanBy,
    pub target: String,
    pub progress: Progress,
}

/// The latest scan and the index the tree view needs.
#[derive(Clone)]
pub struct Loaded {
    pub report: Arc<ScanReport>,
    pub children: Arc<Vec<Vec<u32>>>,
    /// The real path of each of the report's roots, in their order, where it was found: a root
    /// is named as it was asked, which may be a short name or go through a link.
    pub real: Arc<Vec<Option<String>>>,
}

/// The real, long path of a scanned root, without the verbatim prefix Windows gives it. None
/// when it cannot be found, and then the root has the given name alone.
fn real_path(given: &str) -> Option<String> {
    let real = std::fs::canonicalize(wdc_core::rules::native(&whole(given))).ok()?;
    Some(plain(&real.to_string_lossy()))
}

/// A drive written alone, with its separator: `C:` is to Windows the folder last current on
/// that drive. A precaution: a report's root is absolute already.
fn whole(given: &str) -> String {
    if given.ends_with(':') {
        format!("{given}\\")
    } else {
        given.to_string()
    }
}

/// `\\?\C:\dir` as `C:\dir`, and `\\?\UNC\server\share` as `\\server\share`.
fn plain(path: &str) -> String {
    match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_string(),
    }
}

#[derive(Default)]
pub struct State {
    pub loaded: Option<Loaded>,
    pub scanning: Option<ScanProgress>,
    /// Folder the view should show, and a counter so the view knows it changed. When an agent
    /// looks at a folder, the view follows it.
    pub focus: Option<u32>,
    pub focus_seq: u64,
}

impl AppCore {
    /// Runs a scan on the calling thread, in background mode for this thread only, and shows
    /// its result in the window.
    pub(crate) fn scan(&self, by: ScanBy, args: &tools::ScanArgs, cancel: Option<&AtomicBool>) -> Value {
        let _one_at_a_time = self.scan_lock.lock().unwrap();
        let _background = wdc_core::background::ThreadBackground::enter();
        {
            let mut s = self.shared.lock().unwrap();
            s.space.scanning = Some(ScanProgress { by: by.clone(), target: args.target.clone(), progress: Progress::default() });
        }
        self.ctx.request_repaint();
        let mut on_progress = |p: &Progress| self.scan_progress(p);
        let (report, summary) = tools::run_scan(args, &self.data_dir, Some(&mut on_progress), cancel);
        let children = report.children_index();
        // Here, on the scan's own thread and with nothing locked: it asks the disk.
        let real = report.roots.iter().map(|r| real_path(&r.path)).collect();
        // What grew since the previous scan of the same folders, ready in the growth view.
        let diff = tools::run_diff(&self.data_dir, wdc_core::diff::DiffOptions::default()).map(Arc::new);
        {
            let mut s = self.shared.lock().unwrap();
            s.space.scanning = None;
            let who = match &by {
                ScanBy::Human => Who::You,
                ScanBy::Agent(client) => Who::Agent(client.clone()),
            };
            s.follow(View::Space, who);
            s.growth.scan_finished(diff);
            s.system.scan_finished(&summary);
            s.space.focus = report.roots.iter().find_map(|r| r.node);
            s.space.focus_seq += 1;
            s.space.loaded = Some(Loaded { report: Arc::new(report), children: Arc::new(children), real: Arc::new(real) });
        }
        self.ctx.request_repaint();
        summary
    }

    /// Keeps the figures of the running scan, and asks for the redraw that shows the latest
    /// ones: a later report before it asks for nothing more.
    pub(crate) fn scan_progress(&self, progress: &Progress) {
        if let Some(sp) = self.shared.lock().unwrap().space.scanning.as_mut() {
            sp.progress = progress.clone();
        }
        self.ctx.request_repaint_after(PROGRESS_REDRAW);
    }

    /// Starts a scan of the default read scope for the human (the Scan button). With `faster`
    /// (the "Scan faster" switch) the scan walks with [`FASTER_JOBS`] threads, each in
    /// background mode, and returns the same report.
    pub(crate) fn start_human_scan(self: &Arc<Self>, faster: bool) {
        if self.shared.lock().unwrap().space.scanning.is_some() {
            return;
        }
        let me = self.clone();
        std::thread::Builder::new()
            .name("scan".into())
            .spawn(move || {
                if let Ok(mut args) = tools::parse_scan_args(&Value::Null) {
                    if faster {
                        args.options.jobs = FASTER_JOBS;
                    }
                    me.scan(ScanBy::Human, &args, None);
                }
            })
            .ok();
    }

    /// The agent's `scan` call.
    pub(super) fn agent_scan(&self, args: &Value, cancel: &AtomicBool) -> Result<Value, String> {
        let parsed = tools::parse_scan_args(args)?;
        let client = self.control.state().client.unwrap_or_default();
        Ok(self.scan(ScanBy::Agent(client), &parsed, Some(cancel)))
    }

    /// The agent's `tree` call.
    pub(super) fn agent_tree(&self, args: &Value) -> Result<Value, String> {
        let (path, limit) = tools::parse_tree_args(args)?;
        let who = self.who_is_the_agent();
        let mut s = self.shared.lock().unwrap();
        let result = {
            let report = s.space.loaded.as_ref().map(|l| l.report.clone());
            tools::run_tree(report.as_deref(), &path, limit)
        };
        if result.is_ok() && s.held() {
            // The person is deciding: the tree stays where it is, and they are told.
            s.follow(View::Space, who);
        } else if result.is_ok() {
            // The view follows the agent to the folder it is looking at.
            let node = s.space.loaded.as_ref().and_then(|l| l.report.find_dir(&path));
            s.space.focus = node;
            s.space.focus_seq += 1;
        }
        drop(s);
        self.ctx.request_repaint();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drive_alone_is_asked_of_the_disk_as_its_root() {
        assert_eq!(whole("C:"), r"C:\");
        assert_eq!(whole(r"C:\Users"), r"C:\Users");
    }

    #[test]
    fn a_real_path_is_written_without_the_verbatim_prefix() {
        assert_eq!(plain(r"\\?\C:\Users\demo"), r"C:\Users\demo");
        assert_eq!(plain(r"\\?\UNC\server\share\demo"), r"\\server\share\demo");
        assert_eq!(plain("/home/demo"), "/home/demo");
        assert_eq!(real_path("/demo/no/such/folder"), None);
    }
}
