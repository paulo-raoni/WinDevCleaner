//! "What grew?": the comparison with the previous scan.

use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use wdc_core::diff::{Change, Diff, DiffError};
use wdc_core::quarantine::is_inside_quarantine;
use wdc_core::rules::canon;
use wdc_core::tools;

use super::{AppCore, View};

#[derive(Default)]
pub struct State {
    /// The latest comparison with the previous scan of the same folders, or why there is none.
    pub diff: Option<Result<Arc<wdc_core::diff::Diff>, String>>,
    /// The path of a folder whose row the screen should show open, taken once: for when
    /// something other than a click on it decides.
    pub show: Option<String>,
}

/// One change as the screen lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// None for the row that joins what changed in the tool's own quarantine.
    pub path: Option<String>,
    /// A large file; of one that is `New` only its size now is known.
    pub file: bool,
    pub change: Change,
    pub delta: i64,
    pub old: u64,
    pub new: u64,
}

/// A comparison as the screen lists it: each group the largest first.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub grew: Vec<Item>,
    pub shrank: Vec<Item>,
    /// The large files that are new among the largest, or larger.
    pub files: Vec<Item>,
    /// The largest change on the screen: what every bar is measured against.
    pub scale: u64,
}

/// The comparison told the two scans are missing, not that something failed.
pub fn not_enough(error: &str) -> bool {
    error == DiffError::NotEnoughSnapshots.to_string()
}

/// A quarantine folder, or anything under one.
fn in_quarantine(path: &str, data_dir: &Path) -> bool {
    // A name under the path stands for the quarantine's own folder, which is not "inside" it.
    is_inside_quarantine(path, data_dir) || is_inside_quarantine(&format!(r"{}\x", canon(path)), data_dir)
}

/// What the screen lists of a comparison. The tool's own quarantine is not growth: its changes
/// are joined in one item, and its files are left out. It asks the disk for the real path of the
/// quarantine, so it is made once per comparison and not for every frame.
pub fn listed(diff: &Diff, data_dir: &Path) -> Listed {
    let mut out = Listed::default();
    let mut quarantined = Vec::new();
    for c in &diff.dirs {
        let item = Item { path: Some(c.path.clone()), file: false, change: c.change, delta: c.delta_bytes, old: c.old_bytes, new: c.new_bytes };
        if in_quarantine(&c.path, data_dir) {
            quarantined.push(item);
        } else if matches!(c.change, Change::New | Change::Grown) {
            out.grew.push(item);
        } else {
            out.shrank.push(item);
        }
    }
    // A folder listed with one that holds it is counted by that one.
    let keys: Vec<String> = quarantined.iter().map(|i| canon(i.path.as_deref().unwrap_or_default()).to_lowercase()).collect();
    let tops = quarantined.iter().zip(&keys).filter(|(_, k)| !keys.iter().any(|p| k.starts_with(&format!(r"{p}\"))));
    let mut all = Item { path: None, file: false, change: Change::Grown, delta: 0, old: 0, new: 0 };
    for (item, _) in tops {
        all.delta = all.delta.saturating_add(item.delta);
        all.old = all.old.saturating_add(item.old);
        all.new = all.new.saturating_add(item.new);
    }
    if all.delta > 0 {
        out.grew.push(all);
    } else if all.delta < 0 {
        all.change = Change::Shrunk;
        out.shrank.push(all);
    }
    for group in [&mut out.grew, &mut out.shrank] {
        group.sort_by_key(|i| std::cmp::Reverse(i.delta.unsigned_abs()));
    }
    out.files = diff
        .files
        .iter()
        .filter(|f| !in_quarantine(&f.path, data_dir))
        .map(|f| Item { path: Some(f.path.clone()), file: true, change: f.change, delta: f.delta_bytes, old: f.old_bytes, new: f.new_bytes })
        .collect();
    let barred = out.files.iter().filter(|f| f.change != Change::New);
    out.scale = out.grew.iter().chain(&out.shrank).chain(barred).map(|i| i.delta.unsigned_abs()).max().unwrap_or(0);
    out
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
