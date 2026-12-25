//! "What grew?": real sentences in both languages, columns that line up, and what a finished
//! scan brings to the screen.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde_json::json;
use wdc_core::diff::{Change, Diff, DirChange, FileChange, Side};
use wdc_core::i18n::{Lang, Msg};

use crate::core::View;
use crate::testing::{hostile, shows_and_never_obeys, Fixture, Window};

fn dir(name: &str, change: Change, delta_bytes: i64) -> DirChange {
    DirChange {
        path: format!(r"C:\Users\demo\{name}"),
        change,
        old_bytes: 0,
        new_bytes: 0,
        delta_bytes,
        old_files: 0,
        new_files: 0,
        rule: None,
        unknown: false,
    }
}

fn open(f: &Fixture, more: usize) -> Window {
    let side = |created: &str| Side { snapshot: "demo".into(), created: created.into(), bytes_on_disk: 1, files: 1 };
    let diff = Diff {
        from: side("2030-01-01T03:04:05Z"),
        to: side("2030-01-02T03:04:05Z"),
        roots: vec![r"C:\Users\demo".into()],
        delta_bytes: 1 << 30,
        dirs: vec![dir("first", Change::New, 3 << 30), dir("second-folder", Change::Removed, -4096)],
        files: vec![],
        more,
        min_bytes: 1 << 20,
    };
    {
        let mut s = f.core.shared.lock().unwrap();
        s.growth.diff = Some(Ok(Arc::new(diff)));
        s.view = View::Growth;
    }
    let mut window = Window::new(f, 640.0, 400.0);
    window.draw();
    window
}

#[test]
fn the_folders_left_out_are_counted_in_a_sentence_with_no_command_line_hint() {
    for lang in [Lang::En, Lang::PtBr] {
        for (more, sentence) in [(1, lang.t(Msg::AppGrowthMoreOne).to_string()), (7, lang.fmt(Msg::AppGrowthMore, &[("n", "7")]))] {
            let f = Fixture::new(&format!("growth-more-{more}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let window = open(&f, more);
            assert!(window.shows(&sentence), "{:#?}", window.widgets);
            assert!(!window.shows("--") && !window.shows("wdc "));
        }
    }
    let f = Fixture::new("growth-no-more");
    let window = open(&f, 0);
    assert!(!window.shows("not shown"));
}

#[test]
fn the_changes_are_in_columns() {
    let f = Fixture::new("growth-columns");
    let window = open(&f, 0);
    let (first, second) = (window.widget(r"C:\Users\demo\first"), window.widget(r"C:\Users\demo\second-folder"));
    assert_eq!(first.rect.left(), second.rect.left());
    let (more, less) = (window.widget("+3.00 GiB"), window.widget("-4.00 KiB"));
    assert!((more.rect.right() - less.rect.right()).abs() < 0.5, "{more:?} {less:?}");
    assert!(window.shows("2030-01-01 03:04 UTC"));
}

#[test]
fn a_finished_scan_brings_the_comparison_and_the_system_items() {
    let f = Fixture::new("growth-scan");
    let folder = f.cache("scanned");
    let args = json!({ "roots": [folder.to_string_lossy()] });
    let cancel = AtomicBool::new(false);
    f.core.call_tool("scan", &args, &cancel).unwrap();
    assert!(matches!(f.core.shared.lock().unwrap().growth.diff, Some(Err(_))), "one scan has nothing to compare with");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    f.core.shared.lock().unwrap().system.items = None;
    let summary = f.core.call_tool("scan", &args, &cancel).unwrap();
    let s = f.core.shared.lock().unwrap();
    assert!(matches!(s.growth.diff, Some(Ok(_))));
    assert_eq!(s.system.items.is_some(), summary.get("system_items").is_some());
    assert!(s.space.loaded.is_some());
}

#[test]
fn a_path_from_outside_that_grew_is_shown_and_never_obeyed() {
    let f = Fixture::new("growth-hostile");
    let mut window = open(&f, 0);
    {
        let mut s = f.core.shared.lock().unwrap();
        let mut diff = (**s.growth.diff.as_ref().unwrap().as_ref().unwrap()).clone();
        diff.dirs = vec![dir(&hostile("folder"), Change::New, 4096)];
        let large = dir(&hostile("large"), Change::Grown, 4096);
        diff.files = vec![FileChange { path: large.path, change: Change::Grown, old_bytes: 0, new_bytes: 0, delta_bytes: 4096 }];
        s.growth.diff = Some(Ok(Arc::new(diff)));
    }
    window.draw();
    shows_and_never_obeys(&window, &["folder", "large"]);
}
