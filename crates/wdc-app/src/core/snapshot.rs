//! What a request's card shows besides its plan, taken when the request opens: nothing on the
//! card changes because a scan or a draft finished while the person was reading.

use wdc_core::plan::{Draft, NotIncluded, Plan};
use wdc_core::quarantine::Entry;
use wdc_core::rules::canon;

use super::act::{acts_on, sum};
use super::Loaded;

/// The most parts of the ring that are named apart from "other".
const PARTS: usize = 5;

/// The last scan, when it holds every item of the plan and its figures can be told (see `roots`).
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
    /// What the quarantine held.
    pub held: u64,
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
        let bytes = sum(held.iter().map(|e| e.bytes_on_disk));
        Snapshot { left_out, scanned: loaded.and_then(|l| scanned(plan, l, held)), held: bytes }
    }

    /// The last scan's parts with no plan taken out of them.
    pub fn of_scan(loaded: &Loaded, held: &[Entry]) -> Option<Scanned> {
        parts(&[], &roots(loaded)?, loaded, held)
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

/// A scanned folder as it was asked: every name it goes by, the one that says where it is (the
/// real one, else the asked one) and its node.
struct Folder {
    names: Vec<String>,
    real: String,
    node: u32,
}

/// The folders the scan did not enter, each by the name it was listed under, which goes through
/// its root as that was asked, and by its real one.
fn not_entered(loaded: &Loaded) -> Vec<String> {
    let mut out = Vec::new();
    for listed in loaded.report.excluded.iter().map(|e| key(e)) {
        for (n, r) in loaded.report.roots.iter().enumerate() {
            let Some(real) = loaded.real.get(n).and_then(Option::as_deref) else { continue };
            if let Some(rest) = below(&listed, &key(&r.path)) {
                out.push(format!("{}{rest}", key(real)));
            }
        }
        out.push(listed);
    }
    out
}

/// The scanned roots, each by the name it was asked by and by its real one. A folder asked by
/// two names is one root, with the first one's node. A root inside another is in that one's
/// figures, and its names lead into it, only where the outer one was scanned first and entered
/// the folder where the inner one really is. In any other nesting, by any name of either, no
/// root's node says what the two hold together: none, and no ring is drawn from the scan.
fn roots(loaded: &Loaded) -> Option<Vec<Root>> {
    let mut folders: Vec<Folder> = Vec::new();
    for (n, r) in loaded.report.roots.iter().enumerate() {
        let Some(node) = r.node else { continue };
        let real = loaded.real.get(n).and_then(Option::as_deref);
        let names: Vec<String> = std::iter::once(r.path.as_str()).chain(real).map(key).collect();
        match folders.iter_mut().find(|known| names.iter().any(|n| known.names.contains(n))) {
            Some(known) => known.names.extend(names),
            None => folders.push(Folder { real: key(real.unwrap_or(&r.path)), names, node }),
        }
    }
    let skipped = not_entered(loaded);
    let nested = |inner: &Folder, outer: &Folder| inner.names.iter().any(|n| outer.names.iter().any(|o| within(n, o)));
    // Each folder that lies in others: the outermost of them.
    let mut tops: Vec<Option<usize>> = Vec::new();
    for (i, inner) in folders.iter().enumerate() {
        let mut top: Option<usize> = None;
        for (o, outer) in folders.iter().enumerate().filter(|&(o, outer)| o != i && nested(inner, outer)) {
            let inside = |e: &String| below(e, &outer.real).is_some_and(|rest| !rest.is_empty()) && within(&inner.real, e);
            if o > i || !within(&inner.real, &outer.real) || skipped.iter().any(inside) {
                return None;
            }
            if top.is_none_or(|t| outer.real.len() < folders[t].real.len()) {
                top = Some(o);
            }
        }
        tops.push(top);
    }
    let mut roots = Vec::new();
    for (i, folder) in folders.iter().enumerate().filter(|&(i, _)| tops[i].is_none()) {
        let mut names: Vec<(String, String)> = folder.names.iter().map(|n| (n.clone(), String::new())).collect();
        for (inner, _) in folders.iter().zip(&tops).filter(|(_, top)| **top == Some(i)) {
            let at = below(&inner.real, &folder.real)?;
            names.extend(inner.names.iter().map(|n| (n.clone(), at.to_string())));
        }
        roots.push(Root { names, node: folder.node });
    }
    Some(roots)
}

/// The root that holds `path`, by any of its names, and what of the path is below it.
fn place(path: &str, roots: &[Root]) -> Option<(usize, String)> {
    roots.iter().enumerate().find_map(|(n, r)| r.holds(path).map(|rest| (n, rest)))
}

fn scanned(plan: &Plan, loaded: &Loaded, held: &[Entry]) -> Option<Scanned> {
    let roots = roots(loaded)?;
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
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use wdc_core::plan::PlanItem;
    use wdc_core::rules::Class;
    use wdc_core::scan::{DirNode, RootReport, ScanReport, Totals, NO_PARENT};

    use super::*;
    use crate::core::ScanBy;
    use crate::testing::Fixture;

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
                // What is named through the inner root leaves the folder of the outer that holds
                // it. An inner root scanned first has files the outer's figures lack: no ring.
                let kept = (!inner_first).then(|| Scanned { parts: vec![600, 200, 100], bytes: 1000 });
                for path in [format!(r"{asked}\q"), r"C:\Users\demo\code\q".to_string()] {
                    let s = Snapshot::of(&plan(&path, 100), None, Some(&l), &[]);
                    assert_eq!(s.scanned, kept, "{inner_first} {path}");
                }
                assert_eq!(Snapshot::of_scan(&l, &[]).is_none(), inner_first);
            }
        }
    }

    const MB: usize = 1 << 20;

    fn file(folder: &Path, name: &str, len: usize) {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join(name), vec![7u8; len]).unwrap();
    }

    /// A real scan by the app of `roots`, in that order, without entering `excluded`.
    fn scan_of(f: &Fixture, roots: &[&Path], excluded: &[&Path]) -> Loaded {
        let roots: Vec<_> = roots.iter().map(|r| r.to_string_lossy().into_owned()).collect();
        let mut args = wdc_core::tools::parse_scan_args(&serde_json::json!({ "roots": roots })).unwrap();
        args.options.excluded = excluded.iter().map(|e| e.to_path_buf()).collect();
        f.core.scan(ScanBy::Human, &args, None);
        f.core.shared.lock().unwrap().space.loaded.clone().expect("the scan is loaded")
    }

    /// The bytes of the scan's ring, alone and around a plan of an item in `item`.
    fn ring(l: &Loaded, item: &Path) -> Option<u64> {
        let alone = Snapshot::of_scan(l, &[]);
        let around = Snapshot::of(&plan(&item.join("q").to_string_lossy(), 1), None, Some(l), &[]).scanned;
        assert_eq!(alone.is_some(), around.is_some(), "{alone:?} {around:?}");
        assert_eq!(alone.as_ref().map(|s| s.bytes), around.as_ref().map(|s| s.bytes));
        alone.map(|s| s.bytes)
    }

    /// A folder with a large file in a folder inside it and a small one beside that, and another
    /// folder apart. Returns the three and what each of the two apart holds, scanned alone.
    fn two_folders(f: &Fixture) -> ([PathBuf; 3], u64, u64) {
        let outer = f.base.join("u").join("outer");
        let inner = outer.join("inner");
        let other = f.base.join("u").join("other");
        file(&inner, "large.bin", 3 * MB);
        file(&outer, "beside.bin", 100_000);
        file(&other, "apart.bin", 200_000);
        let alone = |folder: &PathBuf| ring(&scan_of(f, &[folder], &[]), folder).expect("a ring");
        let (all, apart) = (alone(&outer), alone(&other));
        assert!(all >= 3 * MB as u64 + 100_000 && apart >= 200_000, "{all} {apart}");
        ([outer, inner, other], all, apart)
    }

    #[test]
    fn a_nested_root_keeps_the_ring_only_when_the_outer_one_was_scanned_first() {
        let f = Fixture::new("snapshot-nested");
        let ([outer, inner, _], all, _) = two_folders(&f);
        assert_eq!(ring(&scan_of(&f, &[&outer, &inner], &[]), &inner), Some(all));
        let l = scan_of(&f, &[&inner, &outer], &[]);
        // The engine counted the large file under the inner root: the outer node lacks it.
        let node = l.report.roots[1].bytes_on_disk;
        assert!(node < all, "{node} {all}");
        assert_eq!(ring(&l, &inner), None, "the outer node has {node} of {all}");
    }

    #[test]
    fn three_roots_with_one_pair_nested_and_a_folder_asked_twice_and_two_apart() {
        let f = Fixture::new("snapshot-three");
        let ([outer, inner, other], all, apart) = two_folders(&f);
        assert_eq!(ring(&scan_of(&f, &[&outer, &other, &inner], &[]), &inner), Some(all + apart));
        assert_eq!(ring(&scan_of(&f, &[&inner, &other, &outer], &[]), &inner), None);
        assert_eq!(ring(&scan_of(&f, &[&outer, &outer], &[]), &inner), Some(all));
        assert_eq!(ring(&scan_of(&f, &[&outer, &other], &[]), &inner), Some(all + apart));
        assert_eq!(ring(&scan_of(&f, &[&other, &outer], &[]), &inner), Some(all + apart));
    }

    #[test]
    fn a_root_inside_a_folder_that_was_not_entered_gives_no_ring() {
        let f = Fixture::new("snapshot-excluded");
        let ([outer, inner, _], ..) = two_folders(&f);
        let deeper = inner.join("deeper");
        file(&deeper, "more.bin", 5000);
        // The root is the folder left out, or lies in it.
        for root in [&inner, &deeper] {
            let l = scan_of(&f, &[&outer, root], &[&inner]);
            assert_eq!(l.report.excluded.len(), 1, "{:?}", l.report.excluded);
            assert_eq!(ring(&l, root), None);
        }
        // A folder left out beside the inner root takes nothing from it.
        let beside = outer.join("skipped");
        file(&beside, "x.bin", 5000);
        assert!(ring(&scan_of(&f, &[&outer, &inner], &[&beside]), &inner).is_some());
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_not_entered_is_known_by_its_real_name_too() {
        let f = Fixture::new("snapshot-excluded-link");
        let ([_, inner, _], ..) = two_folders(&f);
        std::os::unix::fs::symlink(f.base.join("u"), f.base.join("alias")).unwrap();
        // The outer root is asked through a link, so the folder left out is listed through it.
        let outer = f.base.join("alias").join("outer");
        let l = scan_of(&f, &[&outer, &inner], &[&outer.join("inner")]);
        assert_eq!(l.report.excluded.len(), 1, "{:?}", l.report.excluded);
        assert_eq!(ring(&l, &inner), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_out_of_the_outer_root_gives_no_ring() {
        let f = Fixture::new("snapshot-link-out");
        let ([outer, inner, other], ..) = two_folders(&f);
        file(&other.join("sub"), "far.bin", 2 * MB);
        std::os::unix::fs::symlink(&other, outer.join("link")).unwrap();
        // The walker did not follow the link: the outer figures lack what is below it.
        let below_link = outer.join("link").join("sub");
        assert_eq!(ring(&scan_of(&f, &[&outer, &below_link], &[]), &inner), None);
        assert_eq!(ring(&scan_of(&f, &[&below_link, &outer], &[]), &inner), None);
    }

    #[cfg(unix)]
    #[test]
    fn an_inner_root_asked_through_a_link_from_elsewhere_keeps_the_ring() {
        let f = Fixture::new("snapshot-link-in");
        let ([outer, inner, _], all, _) = two_folders(&f);
        std::os::unix::fs::symlink(&outer, f.base.join("short")).unwrap();
        let asked = f.base.join("short").join("inner");
        let l = scan_of(&f, &[&outer, &asked], &[]);
        assert_eq!(ring(&l, &asked), Some(all));
        assert_eq!(ring(&l, &inner), Some(all));
        assert_eq!(ring(&scan_of(&f, &[&asked, &outer], &[]), &inner), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_scan_through_a_link_holds_what_is_named_by_the_real_path() {
        let f = Fixture::new("snapshot-link");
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
