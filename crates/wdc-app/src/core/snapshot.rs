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

/// What of `path` is below `folder`: nothing for the folder itself, none outside it.
fn below<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    path.strip_prefix(folder).filter(|rest| rest.is_empty() || rest.starts_with('\\'))
}

/// Whether `path` is `folder` or lies inside it.
fn within(path: &str, folder: &str) -> bool {
    below(path, folder).is_some()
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

/// A scanned folder: the names it goes by, ready to compare, each with where below the folder
/// it leads (nothing for the folder's own names), and its node.
struct Root {
    names: Vec<(String, String)>,
    node: u32,
}

impl Root {
    /// What of `path` is below this root, by any of its names.
    fn holds(&self, path: &str) -> Option<String> {
        self.names.iter().find_map(|(name, at)| below(path, name).map(|rest| format!("{at}{rest}")))
    }
}

/// The scanned roots, each by the name it was asked by and by its real one. A folder asked by
/// two names is one root. A root inside another is in that one's figures already: the outer one
/// stays, and the inner one's names lead into it.
fn roots(loaded: &Loaded) -> Vec<Root> {
    let mut roots: Vec<Root> = Vec::new();
    for (n, r) in loaded.report.roots.iter().enumerate() {
        let Some(node) = r.node else { continue };
        let real = loaded.real.get(n).and_then(Option::as_deref);
        let names: Vec<(String, String)> = std::iter::once(r.path.as_str()).chain(real).map(|n| (key(n), String::new())).collect();
        match roots.iter_mut().find(|known| names.iter().any(|n| known.names.contains(n))) {
            Some(known) => known.names.extend(names),
            None => roots.push(Root { names, node }),
        }
    }
    while let Some((inner, outer, at)) = nested(&roots) {
        let names = std::mem::take(&mut roots[inner].names);
        roots[outer].names.extend(names.into_iter().map(|(name, then)| (name, format!("{at}{then}"))));
        roots.remove(inner);
    }
    roots
}

/// A root that lies inside another by one of its own names: both, and where in the outer it is.
fn nested(roots: &[Root]) -> Option<(usize, usize, String)> {
    roots.iter().enumerate().find_map(|(i, inner)| {
        inner.names.iter().filter(|(_, at)| at.is_empty()).find_map(|(name, _)| {
            roots.iter().enumerate().filter(|&(o, _)| o != i).find_map(|(o, outer)| outer.holds(name).map(|at| (i, o, at)))
        })
    })
}

/// The root that holds `path`, by any of its names, and what of the path is below it.
fn place(path: &str, roots: &[Root]) -> Option<(usize, String)> {
    roots.iter().enumerate().find_map(|(n, r)| r.holds(path).map(|rest| (n, rest)))
}

fn scanned(plan: &Plan, loaded: &Loaded, held: &[Entry]) -> Option<Scanned> {
    let roots = roots(loaded);
    let places: Option<Vec<_>> = plan.items.iter().map(|i| place(&key(&i.path), &roots)).collect();
    let places = places.filter(|p| !p.is_empty())?;
    // What `apply` cannot act on stays where it is.
    let leaving: Vec<((usize, String), u64)> =
        plan.items.iter().zip(places).filter(|(i, _)| acts_on(&i.rule_id)).map(|(i, at)| (at, i.bytes_on_disk)).collect();
    parts(&leaving, &roots, loaded, held)
}

/// The ring's parts: the top folders without what is `leaving` and what the quarantine holds.
fn parts(leaving: &[((usize, String), u64)], roots: &[Root], loaded: &Loaded, held: &[Entry]) -> Option<Scanned> {
    if roots.is_empty() {
        return None;
    }
    let report = &loaded.report;
    // The top folders: the children of the one root, else the roots. What no folder holds is
    // the rest. Each is (its root, its path below the root, its bytes).
    let mut folders: Vec<(usize, String, u64)> = match roots {
        [root] => loaded.children[root.node as usize]
            .iter()
            .map(|&c| {
                let dir = &report.dirs[c as usize];
                (0, format!("\\{}", key(&dir.name)), dir.bytes)
            })
            .collect(),
        _ => roots.iter().enumerate().map(|(n, r)| (n, String::new(), report.dirs[r.node as usize].bytes)).collect(),
    };
    let whole = sum(roots.iter().map(|r| report.dirs[r.node as usize].bytes));
    let mut rest = whole.saturating_sub(sum(folders.iter().map(|f| f.2)));
    let mut bytes = whole;
    let quarantined: Vec<((usize, String), u64)> =
        held.iter().filter_map(|e| place(&key(&e.stored), roots).map(|at| (at, e.bytes_on_disk))).collect();
    bytes = bytes.saturating_sub(sum(quarantined.iter().map(|(_, b)| *b)));
    for ((root, path), size) in quarantined.iter().chain(leaving) {
        match folders.iter_mut().find(|(of, folder, _)| of == root && within(path, folder)) {
            Some((_, _, b)) => *b = b.saturating_sub(*size),
            None => rest = rest.saturating_sub(*size),
        }
    }
    let mut parts: Vec<u64> = folders.into_iter().map(|(_, _, b)| b).filter(|&b| b > 0).collect();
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
        Loaded { report: Arc::new(report), children, real: Default::default() }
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
    fn a_path_lies_in_a_root_by_its_given_name_and_by_its_real_one() {
        let mut l = loaded();
        l.real = Arc::new(vec![Some(r"D:\people\demonstration".into())]);
        // The plan by the real name, the quarantine one entry by each.
        let p = plan(r"d:\People\demonstration\AppData\Local\pip", 100);
        let held = [held(r"C:\Users\demo\code\q\1", 20), held(r"D:\people\demonstration\code\q\2", 30)];
        let s = Snapshot::of(&p, None, Some(&l), &held);
        assert_eq!(s.scanned, Some(Scanned { parts: vec![500, 250, 100], bytes: 950 }));
        // By the given name as before.
        let s = Snapshot::of(&plan(r"C:\Users\demo\code", 100), None, Some(&l), &[]);
        assert_eq!(s.scanned, Some(Scanned { parts: vec![600, 200, 100], bytes: 1000 }));
        assert_eq!(Snapshot::of(&plan(r"D:\people\other", 1), None, Some(&l), &[]).scanned, None);
    }

    #[test]
    fn two_roots_that_are_one_folder_are_counted_once() {
        let mut l = loaded();
        let mut report = (*l.report).clone();
        report.roots.push(RootReport { path: r"C:\Users\DEMO~1".into(), ..report.roots[0].clone() });
        l.report = Arc::new(report);
        l.real = Arc::new(vec![Some(r"C:\Users\demo".into()), Some(r"C:\Users\demo".into())]);
        let s = Snapshot::of(&plan(r"C:\Users\DEMO~1\code", 100), None, Some(&l), &[]);
        assert_eq!(s.scanned, Some(Scanned { parts: vec![600, 200, 100], bytes: 1000 }));
    }

    /// The scan of `loaded` with one more root, a folder of 500 bytes, before or after it.
    fn and_root(mut l: Loaded, path: &str, real: Option<&str>, first: bool) -> Loaded {
        let mut report = (*l.report).clone();
        let node = report.dirs.len() as u32;
        report.dirs.push(DirNode { name: path.into(), parent: NO_PARENT, depth: 0, bytes: 500, files: 1, own_bytes: 500, own_files: 1 });
        let root = RootReport { path: path.into(), node: Some(node), bytes_on_disk: 500, ..report.roots[0].clone() };
        let at = if first { 0 } else { report.roots.len() };
        report.roots.insert(at, root);
        let mut reals = vec![None; report.roots.len()];
        reals[at] = real.map(str::to_string);
        l.real = Arc::new(reals);
        l.children = Arc::new(report.children_index());
        l.report = Arc::new(report);
        l
    }

    #[test]
    fn what_leaves_a_root_comes_out_of_that_roots_part() {
        let l = and_root(loaded(), r"D:\demo", None, false);
        let s = Snapshot::of(&plan(r"D:\demo\cache", 100), None, Some(&l), &[]);
        assert_eq!(s.scanned, Some(Scanned { parts: vec![1000, 400], bytes: 1500 }));
    }

    #[test]
    fn a_root_inside_another_is_not_counted_again() {
        // Inside by the name it was asked by, and by its real one alone.
        for (asked, real) in [(r"C:\Users\demo\code", None), (r"E:\alias", Some(r"C:\Users\demo\code"))] {
            for inner_first in [false, true] {
                let l = and_root(loaded(), asked, real, inner_first);
                // What is named through the inner root leaves the folder of the outer that holds it.
                for path in [format!(r"{asked}\q"), r"C:\Users\demo\code\q".to_string()] {
                    let s = Snapshot::of(&plan(&path, 100), None, Some(&l), &[]);
                    assert_eq!(s.scanned, Some(Scanned { parts: vec![600, 200, 100], bytes: 1000 }), "{inner_first} {path}");
                }
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_scan_through_a_link_holds_what_is_named_by_the_real_path() {
        let f = crate::testing::Fixture::new("snapshot-link");
        let cache = f.cache("CachedData");
        let plan = f.plan(&[&cache]);
        // And one outside the plan, so that the ring has a part of its own.
        f.cache("CachedExtensions");
        // The scan is asked through a link to the folder above the user's.
        std::os::unix::fs::symlink(&f.base, f.base.join("alias")).unwrap();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let asked = f.base.join("alias").join("u");
        f.core.call_tool("scan", &serde_json::json!({ "roots": [asked.to_string_lossy()] }), &cancel).unwrap();
        let loaded = f.core.shared.lock().unwrap().space.loaded.clone().expect("the scan is loaded");
        let scanned = Snapshot::of(&plan, None, Some(&loaded), &[]).scanned;
        assert!(scanned.is_some_and(|s| !s.parts.is_empty()), "the ring is lost: {:?}", loaded.report.roots[0].path);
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
