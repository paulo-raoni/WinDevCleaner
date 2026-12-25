//! What a request's card shows besides its plan, taken when the request opens: nothing on the
//! card changes because a scan or a draft finished while the person was reading.

use wdc_core::plan::{Draft, NotIncluded, Plan};
use wdc_core::quarantine::Entry;
use wdc_core::rules::canon;

use super::act::{acts_on, sum};
use super::Loaded;

/// The most parts of the ring that are named apart from "other".
const PARTS: usize = 5;

/// The last scan, when it holds every item of the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scanned {
    /// Bytes of each top folder without the plan's and the quarantine's, the largest first, the
    /// small ones joined in the last.
    pub parts: Vec<u64>,
    /// What was scanned, without the quarantine.
    pub bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    /// What the app's own draft left out, when that draft is this plan.
    pub left_out: Vec<NotIncluded>,
    pub scanned: Option<Scanned>,
}

/// A path for comparing: one separator, no trailing one, one case.
fn key(path: &str) -> String {
    canon(path).replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// Whether `path` is `folder` or lies inside it.
fn within(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

impl Snapshot {
    pub fn of(plan: &Plan, draft: Option<&Draft>, loaded: Option<&Loaded>, held: &[Entry]) -> Snapshot {
        let left_out = draft.filter(|d| d.plan.hash == plan.hash).map(|d| d.not_included.clone()).unwrap_or_default();
        Snapshot { left_out, scanned: loaded.and_then(|l| scanned(plan, l, held)) }
    }

    /// The last scan's parts with no plan taken out of them.
    pub fn of_scan(loaded: &Loaded, held: &[Entry]) -> Option<Scanned> {
        parts(&[], &roots(loaded), loaded, held)
    }
}

/// The scanned roots: their paths, ready to compare, and their nodes.
fn roots(loaded: &Loaded) -> Vec<(String, u32)> {
    loaded.report.roots.iter().filter_map(|r| r.node.map(|n| (key(&r.path), n))).collect()
}

fn scanned(plan: &Plan, loaded: &Loaded, held: &[Entry]) -> Option<Scanned> {
    let roots = roots(loaded);
    let items: Vec<(String, u64)> = plan.items.iter().map(|i| (key(&i.path), i.bytes_on_disk)).collect();
    if items.is_empty() || !items.iter().all(|(p, _)| roots.iter().any(|(r, _)| within(p, r))) {
        return None;
    }
    // What `apply` cannot act on stays where it is.
    let leaving: Vec<(String, u64)> =
        plan.items.iter().zip(&items).filter(|(i, _)| acts_on(&i.rule_id)).map(|(_, p)| p.clone()).collect();
    parts(&leaving, &roots, loaded, held)
}

/// The ring's parts: the top folders without what is `leaving` and what the quarantine holds.
fn parts(leaving: &[(String, u64)], roots: &[(String, u32)], loaded: &Loaded, held: &[Entry]) -> Option<Scanned> {
    if roots.is_empty() {
        return None;
    }
    let report = &loaded.report;
    // The top folders: the children of the one root, else the roots. What no folder holds is
    // the rest.
    let mut folders: Vec<(String, u64)> = match roots {
        [(path, node)] => loaded.children[*node as usize]
            .iter()
            .map(|&c| {
                let dir = &report.dirs[c as usize];
                (format!("{path}\\{}", key(&dir.name)), dir.bytes)
            })
            .collect(),
        _ => roots.iter().map(|(p, n)| (p.clone(), report.dirs[*n as usize].bytes)).collect(),
    };
    let whole = sum(roots.iter().map(|(_, n)| report.dirs[*n as usize].bytes));
    let mut rest = whole.saturating_sub(sum(folders.iter().map(|(_, b)| *b)));
    let mut bytes = whole;
    let quarantined: Vec<(String, u64)> = held
        .iter()
        .map(|e| (key(&e.stored), e.bytes_on_disk))
        .filter(|(p, _)| roots.iter().any(|(r, _)| within(p, r)))
        .collect();
    bytes = bytes.saturating_sub(sum(quarantined.iter().map(|(_, b)| *b)));
    for (path, size) in quarantined.iter().chain(leaving) {
        match folders.iter_mut().find(|(folder, _)| within(path, folder)) {
            Some((_, b)) => *b = b.saturating_sub(*size),
            None => rest = rest.saturating_sub(*size),
        }
    }
    let mut parts: Vec<u64> = folders.into_iter().map(|(_, b)| b).filter(|&b| b > 0).collect();
    parts.sort_unstable_by(|a, b| b.cmp(a));
    // A part under a thirtieth of the ring is not told apart.
    let small = bytes / 30;
    let keep = parts.iter().take(PARTS).take_while(|&&b| b >= small).count();
    rest = rest.saturating_add(sum(parts.drain(keep..)));
    if rest > 0 {
        parts.push(rest);
    }
    Some(Scanned { parts, bytes })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use wdc_core::plan::PlanItem;
    use wdc_core::rules::Class;
    use wdc_core::scan::{DirNode, RootReport, ScanReport, Totals, NO_PARENT};

    use super::*;

    fn loaded() -> Loaded {
        let dir = |name: &str, parent, bytes| DirNode { name: name.into(), parent, depth: 0, bytes, files: 1, own_bytes: 0, own_files: 0 };
        let dirs = vec![dir(r"C:\Users\demo", NO_PARENT, 1000), dir("AppData", 0, 600), dir("code", 0, 300), dir("tiny", 0, 10)];
        let report = ScanReport {
            started_unix_ms: 0,
            duration_ms: 0,
            roots: vec![RootReport { path: r"C:\Users\demo".into(), node: Some(0), bytes_on_disk: 1000, files: 4, is_link: false, error: None }],
            totals: Totals::default(),
            dirs,
            top_files: vec![],
            links: vec![],
            errors: vec![],
            excluded: vec![],
            cancelled: false,
            large_files: vec![],
        };
        let children = Arc::new(report.children_index());
        Loaded { report: Arc::new(report), children }
    }

    fn plan(path: &str, bytes: u64) -> Plan {
        let item = PlanItem {
            path: path.into(),
            file_id: "1".into(),
            is_dir: true,
            large_files: vec![],
            rule_id: "vscode-caches".into(),
            rule_title: String::new(),
            class: Class::RegenerableCache,
            bytes_on_disk: bytes,
            expected_freed_bytes: bytes,
            files: 1,
            measured_at: 0,
        };
        Plan::new(vec![item], 0)
    }

    fn held(stored: &str, bytes: u64) -> Entry {
        Entry {
            id: "1".into(),
            plan_hash: String::new(),
            original: String::new(),
            stored: stored.into(),
            file_id: String::new(),
            is_dir: true,
            rule_id: String::new(),
            class: Class::RegenerableCache,
            bytes_on_disk: bytes,
            expected_freed_bytes: bytes,
            moved_at: 0,
            explained: true,
        }
    }

    #[test]
    fn the_plan_and_the_quarantine_come_out_of_the_parts_that_hold_them() {
        let l = loaded();
        let p = plan(r"c:\users\DEMO\AppData\Local\pip", 100);
        let s = Snapshot::of(&p, None, Some(&l), &[held(r"C:\Users\demo\code\q\1", 50), held(r"D:\elsewhere", 999)]);
        // 600 - 100, 300 - 50, then "other": the 90 in the root and the small folder's 10.
        assert_eq!(s.scanned, Some(Scanned { parts: vec![500, 250, 100], bytes: 950 }));
        assert!(s.left_out.is_empty());
        // Subtractions stop at zero.
        let s = Snapshot::of(&plan(r"C:\Users\demo\code", 5000), None, Some(&l), &[]);
        assert_eq!(s.scanned.map(|s| s.parts), Some(vec![600, 100]));
    }

    #[test]
    fn a_scan_that_does_not_hold_every_item_is_not_used() {
        let l = loaded();
        assert_eq!(Snapshot::of(&plan(r"C:\Users\demolition\x", 1), None, Some(&l), &[]).scanned, None);
        // Every item, not one: two, of which one is outside.
        let mut items = plan(r"C:\Users\demo\code", 1).items;
        items.extend(plan(r"D:\elsewhere", 1).items);
        assert_eq!(Snapshot::of(&Plan::new(items, 0), None, Some(&l), &[]).scanned, None);
        assert_eq!(Snapshot::of(&plan(r"C:\Users\demo\code", 1), None, None, &[]).scanned, None);
    }

    #[test]
    fn what_was_left_out_is_claimed_only_for_the_draft_that_is_this_plan() {
        let p = plan(r"C:\a", 1);
        let left = NotIncluded { path: "demo".into(), rule_id: None, why_not: vec![] };
        let own = Draft { plan: p.clone(), not_included: vec![left.clone()] };
        let other = Draft { plan: plan(r"C:\b", 1), not_included: vec![left] };
        assert_eq!(Snapshot::of(&p, Some(&own), None, &[]).left_out.len(), 1);
        assert_eq!(Snapshot::of(&p, Some(&other), None, &[]).left_out.len(), 0);
    }
}
