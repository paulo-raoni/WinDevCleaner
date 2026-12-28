//! "Where is my space?": the tree of the scan, and the figures of a scan that runs.

use std::sync::Arc;

use wdc_core::activity::{Status, What};
use wdc_core::i18n::Lang;
use wdc_core::scan::{Progress, RootReport};
use wdc_core::tools;

use super::{Keep, State};
use crate::core::{AppCore, ScanBy, ScanProgress};
use crate::demo::{self, Tree, GIB, MIB};

pub fn states() -> Vec<State> {
    vec![
        State::new("no-scan", no_scan),
        State::new("loaded", loaded),
        State::new("loaded-small", loaded).size(640.0, 400.0),
        State::new("no-scan-small", no_scan).size(640.0, 400.0),
        State::new("scan-by-agent-small", scan_by_agent).size(640.0, 400.0),
        State::new("follows-agent", follows_agent),
        State::new("unreadable-root", unreadable_root),
        State::new("many-children", many_children),
        State::new("scan-by-person", scan_by_person),
        State::new("scan-by-agent", scan_by_agent),
    ]
}

fn no_scan(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    None
}

fn loaded(app: &Arc<AppCore>, _: Lang) -> Keep {
    app.shared.lock().unwrap().space.loaded = Some(demo::loaded());
    None
}

/// The view follows the agent to a folder several levels down, which has folders of its own.
/// Small folders follow it, so that centring it shows.
fn follows_agent(app: &Arc<AppCore>, _: Lang) -> Keep {
    let agent = demo::connect_agent(app);
    let mut tree = Tree::new();
    let local = tree.node("Local");
    for i in 0..30 {
        tree.add(&format!("demo-tool-{i:02}"), local, (900 - i) * MIB, 100);
    }
    let cache = tree.add("demo-cache", local, 300 * MIB, 4_000);
    for i in 0..30 {
        tree.add(&format!("demo-log-{i:02}"), local, (100 - i) * MIB, 10);
    }
    let inner = tree.add("demo-packages", cache, 250 * MIB, 3_000);
    let deep = tree.add("demo-downloads", inner, 200 * MIB, 2_000);
    tree.add("demo-archives", deep, 150 * MIB, 40);
    tree.add("demo-unpacked", deep, 50 * MIB, 1_960);
    let path = format!(r"{}\AppData\Local\demo-cache\demo-packages\demo-downloads", demo::HOME);
    app.log.push(demo::AGENT, What::Call { tool: tools::TREE.into(), target: path }, Status::Done);
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(tree.loaded(vec![]));
    s.space.focus = Some(deep);
    s.space.focus_seq = 1;
    drop(s);
    Some(agent)
}

fn unreadable_root(app: &Arc<AppCore>, _: Lang) -> Keep {
    let root = RootReport {
        path: r"D:\demo-projects".into(),
        node: None,
        bytes_on_disk: 0,
        files: 0,
        is_link: false,
        error: Some("demonstration: access is denied".into()),
    };
    app.shared.lock().unwrap().space.loaded = Some(Tree::new().loaded(vec![root]));
    None
}

/// A folder of 320 folders, focused on the last one shown, so the line that counts the rest is
/// in view. Folders after it leave room below, so that centring it shows.
fn many_children(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut tree = Tree::new();
    let projects = tree.node("demo-projects");
    let mut last_shown = 0;
    for i in 0..320u64 {
        let n = tree.add(&format!("demo-project-{i:03}"), projects, (400 - i) * MIB, 10);
        if i == 299 {
            last_shown = n;
        }
    }
    let home = tree.node(demo::HOME);
    for i in 0..20u64 {
        tree.add(&format!("demo-archive-{i:02}"), home, (100 - i) * MIB, 10);
    }
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(tree.loaded(vec![]));
    s.space.focus = Some(last_shown);
    s.space.focus_seq = 1;
    None
}

fn progress(by: ScanBy, current: &str) -> ScanProgress {
    ScanProgress {
        by,
        target: demo::HOME.into(),
        progress: Progress { dirs: 1_024, files: 123_456, bytes_on_disk: 9 * GIB, current: current.into() },
    }
}

/// No folder reported yet: the line shows what is being scanned.
fn scan_by_person(app: &Arc<AppCore>, lang: Lang) -> Keep {
    loaded(app, lang);
    app.shared.lock().unwrap().space.scanning = Some(progress(ScanBy::Human, ""));
    None
}

fn scan_by_agent(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let agent = demo::connect_agent(app);
    loaded(app, lang);
    app.log.push(demo::AGENT, What::Call { tool: tools::SCAN.into(), target: demo::HOME.into() }, Status::Running);
    let current = format!(r"{}\demo-projects", demo::HOME);
    app.shared.lock().unwrap().space.scanning = Some(progress(ScanBy::Agent(demo::AGENT.into()), &current));
    Some(agent)
}
