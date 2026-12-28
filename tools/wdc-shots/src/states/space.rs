//! "Where is my space?": the first run, the scan as it advances, the result and a folder opened.
//! All names and figures are demonstration data.

use std::sync::Arc;

use wdc_core::activity::{Status, What};
use wdc_core::i18n::Lang;
use wdc_core::quarantine::Entry;
use wdc_core::rules::Class;
use wdc_core::scan::{Progress, RootReport, NO_PARENT};
use wdc_core::tools;

use super::{Keep, State};
use crate::core::space::{Disk, Reading, Show};
use crate::core::{AppCore, Loaded, ScanBy, ScanProgress};
use crate::demo::{self, Tree, GIB, MIB, T0};

pub fn states() -> Vec<State> {
    let small = |name, fill| State::new(name, fill).size(640.0, 400.0);
    vec![
        State::new("no-scan", no_scan),
        small("no-scan-small", no_scan),
        State::new("loaded", loaded),
        small("loaded-small", loaded),
        State::new("loaded-150", loaded).scaled(1.5),
        State::new("loaded-200", loaded).scaled(2.0),
        State::new("drilled", drilled),
        small("drilled-small", drilled),
        State::new("others-open", others_open),
        State::new("no-one-folder", no_one_folder),
        State::new("stopped", stopped),
        State::new("linked-root", linked_root),
        State::new("nested-roots", nested_roots),
        State::new("scan-by-person", scan_by_person),
        small("scan-by-person-small", scan_by_person),
        State::new("scan-by-agent", scan_by_agent),
        small("scan-by-agent-small", scan_by_agent),
        State::new("follows-agent", follows_agent),
        State::new("unreadable-root", unreadable_root),
        State::new("several-roots", several_roots),
    ]
}

/// Puts a scan on the screen, with a demonstration volume's free space.
fn show(app: &Arc<AppCore>, loaded: Loaded) {
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(loaded);
    s.space.disk = Some(Disk { volume: r"C:\".into(), free: Some(52 * GIB + 614 * MIB) });
}

/// An item held since before the scan.
fn held() -> Entry {
    Entry {
        id: "demo-1".into(),
        plan_hash: "demo".into(),
        original: format!(r"{}\AppData\Local\demo-old-cache", demo::HOME),
        stored: format!(r"{}\AppData\Local\WinDevCleaner\quarantine\demo\q\1", demo::HOME),
        file_id: "0:0".into(),
        is_dir: true,
        rule_id: "vscode-caches".into(),
        class: Class::RegenerableCache,
        bytes_on_disk: 3 * GIB + 410 * MIB,
        expected_freed_bytes: 3 * GIB + 410 * MIB,
        moved_at: T0 - 86_400,
        explained: true,
    }
}

fn no_scan(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    app.shared.lock().unwrap().space.disk = Some(Disk { volume: r"C:\".into(), free: Some(52 * GIB + 614 * MIB) });
    None
}

fn loaded(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, demo::loaded());
    app.shared.lock().unwrap().space.held = vec![held()];
    None
}

fn drilled(app: &Arc<AppCore>, lang: Lang) -> Keep {
    loaded(app, lang);
    let app_data = Tree::new().node("AppData");
    app.shared.lock().unwrap().space.show = Some(Show { at: Some(app_data), others: false, about: false });
    None
}

/// Many folders, the small ones listed.
fn others_open(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, many_folders().loaded(vec![]));
    app.shared.lock().unwrap().space.show = Some(Show { at: None, others: true, about: false });
    None
}

/// What the folders hold, and some loose files, make the 61 GB of the home folder.
fn many_folders() -> Tree {
    let mut tree = Tree(Vec::new());
    let home = tree.add(demo::HOME, NO_PARENT, 61 * GIB, 412_345);
    for (name, gib) in [("AppData", 38), ("demo-projects", 14), (".cargo", 5), (".vscode", 2)] {
        tree.add(name, home, gib * GIB, 1_000);
    }
    for (i, name) in ["demo-cache", "demo-logs", "demo-notes"].iter().enumerate() {
        tree.add(name, home, (400 - 100 * i as u64) * MIB, 40);
    }
    tree
}

fn no_one_folder(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut tree = Tree(Vec::new());
    let home = tree.add(demo::HOME, NO_PARENT, 61 * GIB, 412_345);
    for (name, gib) in [("demo-projects", 14), ("AppData", 13), ("demo-media", 11), (".cargo", 9), ("demo-games", 8), (".vscode", 6)] {
        tree.add(name, home, gib * GIB, 1_000);
    }
    show(app, tree.loaded(vec![]));
    None
}

fn changed(app: &Arc<AppCore>, loaded: Loaded, change: impl FnOnce(&mut wdc_core::scan::ScanReport)) {
    let mut loaded = loaded;
    change(Arc::make_mut(&mut loaded.report));
    show(app, loaded);
}

fn stopped(app: &Arc<AppCore>, _: Lang) -> Keep {
    changed(app, demo::loaded(), |r| r.cancelled = true);
    None
}

fn root(path: &str, is_link: bool, error: Option<&str>) -> RootReport {
    RootReport { path: path.into(), node: None, bytes_on_disk: 0, files: 0, is_link, error: error.map(Into::into) }
}

fn linked_root(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, Tree::new().loaded(vec![root(r"D:\demo-link", true, None)]));
    None
}

fn unreadable_root(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, Tree::new().loaded(vec![root(r"D:\demo-projects", false, Some("demonstration: access is denied"))]));
    None
}

/// The demonstration tree with a second root, a folder of 9 GB.
fn two_roots(path: &str) -> Loaded {
    let mut tree = Tree::new();
    let node = tree.add(path, NO_PARENT, 9 * GIB, 2_000);
    tree.add("demo-shared", node, 8 * GIB, 1_500);
    let second = RootReport { node: Some(node), bytes_on_disk: 9 * GIB, files: 2_000, ..root(path, false, None) };
    let mut loaded = tree.loaded(vec![second]);
    let report = Arc::make_mut(&mut loaded.report);
    report.totals.bytes_on_disk = 70 * GIB;
    loaded.children = Arc::new(report.children_index());
    loaded
}

fn several_roots(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, two_roots(r"C:\ProgramData"));
    app.shared.lock().unwrap().space.default_scope = true;
    None
}

fn nested_roots(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, two_roots(&format!(r"{}\AppData\Local\demo-shared", demo::HOME)));
    None
}

/// The view follows the agent to a folder several levels down.
fn follows_agent(app: &Arc<AppCore>, _: Lang) -> Keep {
    let agent = demo::connect_agent(app);
    let mut tree = Tree::new();
    let local = tree.node("Local");
    let cache = tree.add("demo-cache", local, 9 * GIB, 4_000);
    let inner = tree.add("demo-packages", cache, 7 * GIB, 3_000);
    tree.add("demo-downloads", inner, 4 * GIB, 2_000);
    tree.add("demo-archives", inner, 2 * GIB, 40);
    tree.add("demo-unpacked", inner, 700 * MIB, 960);
    let path = format!(r"{}\AppData\Local\demo-cache\demo-packages", demo::HOME);
    app.log.push(demo::AGENT, What::Call { tool: tools::TREE.into(), target: path }, Status::Done);
    show(app, tree.loaded(vec![]));
    app.shared.lock().unwrap().space.show = Some(Show { at: Some(inner), others: false, about: false });
    Some(agent)
}

/// A scan under way: some folders done, one being read, the rest waiting.
fn running(app: &Arc<AppCore>, by: ScanBy) {
    let names = [
        "AppData", "demo-projects", ".cargo", ".vscode", "Saved Games", "demo-cache", "demo-logs", "demo-media", "demo-notes",
        "demo-tools", "demo-work",
    ];
    let folders = names.iter().map(|n| (n.to_string(), format!(r"{}\{n}", demo::HOME))).collect();
    let mut reading = Reading::new(folders, true);
    let mut last = Progress::default();
    for (name, gib) in [("AppData", 0), ("demo-projects", 38), (".cargo", 52), (".vscode", 57)] {
        last = Progress { dirs: 1_024, files: 123_456, bytes_on_disk: gib * GIB, current: format!(r"{}\{name}", demo::HOME) };
        reading.progress(&last);
    }
    let mut s = app.shared.lock().unwrap();
    s.space.reading = Some(reading);
    s.space.scanning = Some(ScanProgress { by, target: demo::HOME.into(), progress: last });
}

fn scan_by_person(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    running(app, ScanBy::Human);
    None
}

fn scan_by_agent(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let agent = demo::connect_agent(app);
    loaded(app, lang);
    app.log.push(demo::AGENT, What::Call { tool: tools::SCAN.into(), target: demo::HOME.into() }, Status::Running);
    running(app, ScanBy::Agent(demo::AGENT.into()));
    Some(agent)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shown total is the sum of the folders and the loose files: it is the scan's total only
    /// while the folders hold no more than the home folder.
    #[test]
    fn the_folders_of_the_many_folders_state_fit_in_their_home() {
        let tree = many_folders();
        let below: u64 = tree.0.iter().filter(|d| d.parent == 0).map(|d| d.bytes).sum();
        assert!(below <= tree.0[0].bytes, "{below} in {}", tree.0[0].bytes);
    }
}
