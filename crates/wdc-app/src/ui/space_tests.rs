//! "Where is my space?": the scan as it advances and the rows of its tree.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use wdc_core::scan::{DirNode, RootReport, ScanReport, Totals, NO_PARENT};

use crate::core::{Loaded, View};
use crate::frame_tests::{scanning, start_scan};
use crate::testing::{hostile, shows_and_never_obeys, Fixture, Window};

#[test]
fn a_scan_asks_for_at_most_4_redraws_a_second_and_shows_the_last_figures() {
    let f = Fixture::new("frame-redraws");
    start_scan(&f);
    f.core.set_view(View::Space);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let reporting = Arc::new(AtomicBool::new(false));
    let delays = Arc::new(Mutex::new(Vec::new()));
    let (on, seen) = (reporting.clone(), delays.clone());
    f.core.context().set_request_repaint_callback(move |info| {
        if on.load(Ordering::SeqCst) {
            seen.lock().unwrap().push(info.delay);
        }
    });
    for n in 1..=200 {
        reporting.store(true, Ordering::SeqCst);
        f.core.scan_progress(&scanning(n));
        reporting.store(false, Ordering::SeqCst);
        if n % 40 == 0 {
            window.frame(Vec::new());
        }
    }
    let delays = delays.lock().unwrap().clone();
    assert!(!delays.is_empty() && delays.len() <= 6, "{delays:?}");
    assert!(delays.iter().all(|d| *d >= Duration::from_millis(250)), "{delays:?}");
    window.frame(Vec::new());
    assert!(window.widgets.iter().any(|w| w.text.contains("200 files")), "{:#?}", window.widgets);
}

/// The page is never wider than the window, so that its scroll bar stays on screen.
#[test]
fn a_long_row_of_the_tree_does_not_widen_the_space_screen() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("frame-tree-{width}"));
        let deep = f.base.join("u").join("demo-folder-with-a-very-long-name-".repeat(4));
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("demo.bin"), [7u8; 5000]).unwrap();
        let cancel = AtomicBool::new(false);
        let root = f.base.join("u").to_string_lossy().into_owned();
        f.core.call_tool("scan", &serde_json::json!({ "roots": [root] }), &cancel).unwrap();
        let mut window = Window::new(&f, width, height);
        window.draw();
        let wide: Vec<_> = window.widgets.iter().filter(|w| w.rect.right() > width + 0.5).collect();
        assert!(wide.is_empty(), "{width}: {wide:?}");
    }
}

#[test]
fn a_folder_name_from_outside_is_shown_and_never_obeyed() {
    let f = Fixture::new("space-hostile");
    let dir = |name: String, parent| DirNode { name, parent, depth: 0, bytes: 10, files: 1, own_bytes: 0, own_files: 0 };
    let root = |path: String, node, error| RootReport { path, node, bytes_on_disk: 10, files: 1, is_link: false, error };
    let report = ScanReport {
        started_unix_ms: 0,
        duration_ms: 0,
        roots: vec![root("demo".into(), Some(0), None), root(hostile("root"), None, Some(hostile("error")))],
        totals: Totals::default(),
        dirs: vec![dir(hostile("top"), NO_PARENT), dir(hostile("child"), 0)],
        top_files: vec![],
        links: vec![],
        errors: vec![],
        excluded: vec![],
        cancelled: false,
        large_files: vec![],
    };
    let children = Arc::new(report.children_index());
    f.core.shared.lock().unwrap().space.loaded = Some(Loaded { report: Arc::new(report), children, real: Default::default() });
    f.core.set_view(View::Space);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    shows_and_never_obeys(&window, &["top", "child", "root", "error"]);
    // Where a running scan is.
    start_scan(&f);
    f.core.shared.lock().unwrap().space.scanning.as_mut().unwrap().progress.current = hostile("current");
    window.frame(Vec::new());
    window.frame(Vec::new());
    shows_and_never_obeys(&window, &["current"]);
}
