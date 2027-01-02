//! "What grew?": real sentences in both languages, one row a kind in its group, columns that line
//! up, and what a finished scan brings to the screen.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Rect, Shape};
use serde_json::json;
use wdc_core::diff::{Change, Diff, DiffError, DiffOptions, DirChange, FileChange, Side};
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::snapshot::{Snapshot, SnapshotDir};

use crate::core::growth::{date, listed, Clock, Listed};
use crate::core::View;
use crate::platform::{Settings, SystemColors};
use crate::testing::{hostile, own_folders, scanned_only, shows_and_never_obeys, until, Fixture, Window};
use crate::ui::kit::{Icon, Palette};

const MIB: i64 = 1 << 20;
const SIZES: [(f32, f32); 5] = [(1120.0, 720.0), (900.0, 600.0), (640.0, 400.0), (427.0, 267.0), (320.0, 200.0)];
/// What a test that needs motion, or the screen's own colours, puts in place of the machine's
/// settings: a machine may have animations off, a software renderer or high contrast.
const MOVING: Settings = Settings { animations: true, contrast: None, software: false };

/// A folder under the demonstration home that went from `old` to `new` MiB.
fn dir(name: &str, change: Change, old: i64, new: i64) -> DirChange {
    DirChange {
        path: format!(r"C:\Users\demo\{name}"),
        change,
        old_bytes: (old * MIB) as u64,
        new_bytes: (new * MIB) as u64,
        delta_bytes: (new - old) * MIB,
        old_files: 0,
        new_files: 0,
        rule: None,
        unknown: false,
    }
}

fn file(name: &str, change: Change, old: i64, new: i64) -> FileChange {
    let d = dir(name, change, old, new);
    FileChange { path: d.path, change, old_bytes: d.old_bytes, new_bytes: d.new_bytes, delta_bytes: d.delta_bytes }
}

fn diff(delta_bytes: i64, dirs: Vec<DirChange>, files: Vec<FileChange>, more: usize) -> Diff {
    let side = |created: &str| Side { snapshot: "demo".into(), created: created.into(), bytes_on_disk: 1, files: 1 };
    Diff {
        from: side("2030-01-01T03:04:05Z"),
        to: side("2030-01-02T03:04:05Z"),
        roots: vec![r"C:\Users\demo".into()],
        delta_bytes,
        dirs,
        files,
        more,
        min_bytes: MIB as u64,
    }
}

/// One of each kind of change.
fn four() -> Diff {
    let dirs = vec![
        dir("fresh", Change::New, 0, 400),
        dir("bigger", Change::Grown, 100, 300),
        dir("smaller", Change::Shrunk, 200, 100),
        dir("gone", Change::Removed, 50, 0),
    ];
    diff(450 * MIB, dirs, vec![], 0)
}

fn put(f: &Fixture, d: Diff) {
    let mut s = f.core.shared.lock().unwrap();
    s.growth.clock = Some(Clock { year: 2030, offset_minutes: 0 });
    s.growth.diff = Some(Ok(Arc::new(d)));
}

fn window(f: &Fixture, width: f32, height: f32) -> Window {
    f.core.set_view(View::Growth);
    let mut window = Window::new(f, width, height);
    window.draw();
    window
}

/// The comparison on screen, with motion and without high contrast, whatever the machine says.
fn shown(name: &str, d: Diff, width: f32, height: f32) -> (Fixture, Window) {
    let f = Fixture::new(name);
    f.core.platform.replace(Some(MOVING));
    put(&f, d);
    let window = window(&f, width, height);
    (f, window)
}

/// The accessible name of a row of a folder in the demonstration home.
fn row(name: &str, what: Msg, size: &str) -> String {
    row_in(Lang::En, name, "demo", what, size)
}

fn row_in(lang: Lang, name: &str, parent: &str, what: Msg, size: &str) -> String {
    let at = |msg| lang.fmt(msg, &[("parent", parent)]);
    match what {
        Msg::AppGrowthNew => format!("{name}, {}, {size}", at(Msg::AppGrowthNewIn)),
        Msg::AppGrowthRemoved => format!("{name}, {}, {size}", at(Msg::AppGrowthRemovedFrom)),
        what => format!("{name}, {}, {}, {size}", at(Msg::AppGrowthInParent), lang.t(what)),
    }
}

fn plus(mib: i64) -> String {
    fmt::signed(Lang::En, mib * MIB)
}

fn minus(mib: i64) -> String {
    fmt::signed(Lang::En, -mib * MIB)
}

fn painted(window: &Window, text: &str) -> Rect {
    window.painted.iter().find(|p| p.text == text).unwrap_or_else(|| panic!("no {text}: {:#?}", window.painted)).ink
}

/// The rows' names, top to bottom: what opens and says more than one thing.
fn rows(window: &Window) -> Vec<String> {
    let mut rows: Vec<_> =
        window.widgets.iter().filter(|w| w.role == egui::accesskit::Role::Button && w.expanded.is_some() && w.text.contains(", ")).collect();
    rows.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
    rows.iter().map(|w| w.text.split(',').next().unwrap().to_string()).collect()
}

/// The bars: of the rounded rectangles of a bar's height, a track and then its share on it.
fn bars(window: &Window) -> Vec<(Rect, Color32, Color32)> {
    let mut found: Vec<_> = window
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            // An outline stands inside its track in high contrast.
            Shape::Rect(r) if (7.9..12.1).contains(&r.rect.height()) && r.rect.width() > 1.0 && r.rect.width() < 160.5 => Some((r.rect, r.fill, r.stroke.color)),
            _ => None,
        })
        .collect::<Vec<_>>()
        .chunks(2)
        .map(|pair| pair[1])
        .collect();
    found.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
    found
}

/// The marks: whether each points up, top to bottom.
fn marks(window: &Window) -> Vec<bool> {
    let mut found: Vec<(f32, bool)> = window
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Path(p) if p.closed && p.points.len() == 3 => Some((p.points[0].y, p.points[0].y < p.points[1].y)),
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|m| m.1).collect()
}

#[test]
fn the_folders_left_out_are_counted_in_a_sentence_with_no_command_line_hint() {
    for lang in [Lang::En, Lang::PtBr] {
        for (more, sentence) in [(1, lang.t(Msg::AppGrowthMoreOne).to_string()), (7, lang.fmt(Msg::AppGrowthMore, &[("n", "7")]))] {
            let f = Fixture::new(&format!("growth-more-{more}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            put(&f, diff(MIB, four().dirs, vec![], more));
            let window = window(&f, 640.0, 400.0);
            assert!(window.shows(&sentence), "{:#?}", window.widgets);
            assert!(!window.shows("--") && !window.shows("wdc "));
        }
    }
    let (_f, window) = shown("growth-no-more", four(), 640.0, 400.0);
    assert!(!window.shows("not shown"));
}

#[test]
fn the_changes_are_in_columns_the_largest_first_and_the_date_is_told() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let (_f, mut window) = shown(&format!("growth-columns-{width}"), four(), width, height);
        assert!(window.find("Since 1 January, 03:04").is_some(), "{:#?}", window.widgets);
        assert_eq!(rows(&window)[0], "fresh");
        let shows = |w: &Window, text: &str| w.painted.iter().find(|p| p.text == text && p.clip.intersects(p.ink)).map(|p| p.ink);
        let (first, figure) = (painted(&window, "fresh").left(), painted(&window, &plus(400)).right());
        // In the smallest window the balloon's row takes from the list: the last row is scrolled to.
        for (n, (name, size)) in [("fresh", plus(400)), ("bigger", plus(200)), ("smaller", minus(100)), ("gone", minus(50))].into_iter().enumerate() {
            if shows(&window, name).is_none() {
                assert!(n > 0, "{width}: the first row is out of sight");
                scroll_down(&mut window);
            }
            let at = shows(&window, name).unwrap_or_else(|| panic!("{width}: no {name}: {:#?}", window.painted));
            assert!((at.left() - first).abs() <= 1.0, "{width} {name}: {at:?} {first}");
            let at = shows(&window, &size).unwrap_or_else(|| panic!("{width}: no {size}"));
            assert!((at.right() - figure).abs() <= 1.0, "{width} {name}: {at:?} {figure}");
        }
    }
}

#[test]
fn a_finished_scan_brings_the_comparison_and_the_system_items() {
    let f = Fixture::new("growth-scan");
    let folder = f.cache("scanned");
    let args = json!({ "roots": [folder.to_string_lossy()] });
    let cancel = AtomicBool::new(false);
    f.core.call_tool("scan", &args, &cancel).unwrap();
    assert!(matches!(f.core.shared.lock().unwrap().growth.diff, Some(Err(_))), "one scan has nothing to compare with");
    let mut first = window(&f, 640.0, 400.0);
    assert!(first.shows(Lang::En.t(Msg::AppGrowthTitleFirst)), "the engine's own words for it are known: {:#?}", first.widgets);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    f.core.shared.lock().unwrap().system.items = None;
    let summary = f.core.call_tool("scan", &args, &cancel).unwrap();
    {
        let s = f.core.shared.lock().unwrap();
        assert!(matches!(s.growth.diff, Some(Ok(_))));
        assert_eq!(s.system.items.is_some(), summary.get("system_items").is_some());
        assert!(s.space.loaded.is_some());
    }
    // The agent's scan showed where the space is.
    f.core.set_view(View::Growth);
    first.draw();
    assert!(first.shows(Lang::En.t(Msg::AppGrowthTitleSame)));
}

#[test]
fn a_path_from_outside_that_grew_is_shown_and_never_obeyed() {
    let mut d = four();
    d.dirs = vec![dir(&hostile("folder"), Change::New, 0, 4)];
    d.files = vec![file(&hostile("large"), Change::Grown, 1, 5)];
    let (_f, mut window) = shown("growth-hostile", d, 640.0, 400.0);
    window.click(Lang::En.t(Msg::AppGrowthFiles));
    window.draw();
    shows_and_never_obeys(&window, &["folder", "large"]);
    window.click(&row("demo-folder<U+202E>x", Msg::AppGrowthNew, &plus(4)));
    window.draw();
    shows_and_never_obeys(&window, &["folder"]);

    let f = Fixture::new("growth-hostile-error");
    f.core.shared.lock().unwrap().growth.diff = Some(Err(hostile("error")));
    let mut window = window_of(&f);
    assert!(window.shows(Lang::En.t(Msg::AppGrowthTitleError)));
    window.click(Lang::En.t(Msg::AppDetails));
    window.draw();
    shows_and_never_obeys(&window, &["error"]);
}

fn window_of(f: &Fixture) -> Window {
    window(f, 1120.0, 720.0)
}

#[test]
fn the_title_says_the_total_at_the_edges_of_the_smallest_change_shown() {
    let least = DiffOptions::default().min_bytes as i64;
    for lang in [Lang::En, Lang::PtBr] {
        let size = fmt::bytes(lang, least as u64);
        let cases = [
            (least, lang.fmt(Msg::AppGrowthTitleMore, &[("size", &size)])),
            (least - 1, lang.t(Msg::AppGrowthTitleSame).to_string()),
            (-(least - 1), lang.t(Msg::AppGrowthTitleSame).to_string()),
            (-least, lang.fmt(Msg::AppGrowthTitleLess, &[("size", &size)])),
        ];
        for (i, (delta, title)) in cases.into_iter().enumerate() {
            let f = Fixture::new(&format!("growth-title-{}-{i}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            // The comparison's own threshold does not move the title's.
            let mut d = diff(delta, vec![], vec![], 0);
            d.min_bytes = 8 * least as u64;
            put(&f, d);
            let window = window_of(&f);
            assert!(window.find(&title).is_some(), "{delta}: {:#?}", window.widgets);
            let nothing = lang.fmt(Msg::AppGrowthNothing, &[("min", &fmt::bytes(lang, 8 * least as u64))]);
            assert!(window.find(&nothing).is_some(), "{:#?}", window.widgets);
        }
    }
}

#[test]
fn without_a_comparison_the_title_says_why_and_the_button_scans() {
    let Some(own) = own_folders("growth-none-scan") else { return };
    let not_enough = DiffError::NotEnoughSnapshots.to_string();
    for (i, (diff, title)) in [
        (None, Msg::AppGrowthTitleScan),
        (Some(not_enough), Msg::AppGrowthTitleFirst),
        (Some("demonstration: cannot read".to_string()), Msg::AppGrowthTitleError),
    ]
    .into_iter()
    .enumerate()
    {
        let f = Fixture::new(&format!("growth-none-{i}"));
        f.core.shared.lock().unwrap().growth.diff = diff.clone().map(Err);
        let mut window = window_of(&f);
        assert!(window.find(Lang::En.t(title)).is_some(), "{:#?}", window.widgets);
        assert!(window.find(Lang::En.t(Msg::AppGrowthNone)).is_some());
        assert!(!window.widget(Lang::En.t(Msg::AppScan)).disabled);
        // The engine's own words wait behind a line that is closed at first.
        assert!(!window.shows("demonstration: cannot read"));
        let details = title == Msg::AppGrowthTitleError;
        assert_eq!(window.find(Lang::En.t(Msg::AppDetails)).is_some(), details);
        if details {
            window.click(Lang::En.t(Msg::AppDetails));
            window.draw();
            assert!(window.shows("demonstration: cannot read"), "{:#?}", window.widgets);
            // Another error starts closed.
            f.core.shared.lock().unwrap().growth.diff = Some(Err("demonstration: something else".into()));
            window.draw();
            assert!(!window.shows("demonstration: something else"));
            // A new scan closes it again.
            window.click(Lang::En.t(Msg::AppDetails));
            window.draw();
            assert!(window.shows("demonstration: something else"));
            f.core.shared.lock().unwrap().space.scanning = Some(crate::core::ScanProgress {
                by: crate::core::ScanBy::Human,
                target: "demo".into(),
                progress: Default::default(),
            });
            window.draw();
            assert!(!window.shows("demonstration: something else"), "{:#?}", window.widgets);
        }
    }
    let f = Fixture::at(own);
    let folder = f.cache("scanned");
    f.core.shared.lock().unwrap().space.scanning = Some(crate::core::ScanProgress {
        by: crate::core::ScanBy::Human,
        target: folder.to_string_lossy().into_owned(),
        progress: Default::default(),
    });
    let mut window = window_of(&f);
    assert!(window.widget(Lang::En.t(Msg::AppScan)).disabled, "while a scan runs");
    f.core.shared.lock().unwrap().space.scanning = None;
    window.draw();
    window.click(Lang::En.t(Msg::AppScan));
    until("the scan", || f.core.shared.lock().unwrap().space.loaded.is_some());
    scanned_only(&f);
}

#[test]
fn each_group_is_the_largest_first_and_shows_six_until_asked_for_the_rest() {
    let mut dirs: Vec<_> = (1..=9).map(|i| dir(&format!("up-{i}"), Change::Grown, 100, 200 - i * 10)).collect();
    dirs.extend([dir("down-small", Change::Shrunk, 100, 90), dir("down-large", Change::Removed, 80, 0)]);
    // As an agent could not: out of order within its group.
    dirs.reverse();
    let (_f, mut window) = shown("growth-groups", diff(MIB, dirs, vec![], 0), 1120.0, 900.0);
    let grew = painted(&window, Lang::En.t(Msg::AppGrowthUp));
    let shrank = painted(&window, Lang::En.t(Msg::AppGrowthDown));
    assert!(grew.top() < painted(&window, "up-1").top() && painted(&window, "up-6").top() < shrank.top());
    let first: Vec<_> = (1..=6).map(|i| format!("up-{i}")).chain(["down-large".into(), "down-small".into()]).collect();
    assert_eq!(rows(&window), first);
    assert_eq!(marks(&window), [true, true, true, true, true, true, false, false]);
    window.click("3 more");
    window.draw();
    let all: Vec<_> = (1..=9).map(|i| format!("up-{i}")).chain(["down-large".into(), "down-small".into()]).collect();
    assert_eq!(rows(&window), all);
    assert!(window.find("3 more").is_none());
    window.click(Lang::En.t(Msg::AppGrowthFewer));
    window.draw();
    assert_eq!(rows(&window), first);
    // With one group there is nothing to tell apart, and no heading.
    let (_f, window) = shown("growth-one-group", diff(-MIB, vec![dir("down", Change::Shrunk, 9, 1)], vec![], 0), 640.0, 400.0);
    assert!(window.find(Lang::En.t(Msg::AppGrowthUp)).is_none() && window.find(Lang::En.t(Msg::AppGrowthDown)).is_none());
    assert_eq!(rows(&window), ["down"]);
}

#[test]
fn the_large_files_are_closed_at_first_and_a_new_one_says_its_size_alone() {
    let files = vec![file(r"a\new.bin", Change::New, 0, 700), file(r"a\more.bin", Change::Grown, 10, 210)];
    let (_f, mut window) = shown("growth-files", diff(MIB, four().dirs, files, 0), 1120.0, 900.0);
    assert!(!window.shows("new.bin"));
    window.click(Lang::En.t(Msg::AppGrowthFiles));
    window.draw();
    let new = format!("new.bin, In a, {}, {}", Lang::En.t(Msg::AppGrowthNewFile), fmt::bytes(Lang::En, 700 * MIB as u64));
    assert!(window.find(&new).is_some(), "{:#?}", window.widgets);
    assert!(window.find(&row_in(Lang::En, "more.bin", "a", Msg::AppGrowthGrown, &plus(200))).is_some());
    // Four folders and the file that grew.
    assert_eq!(bars(&window).len(), 5);
    window.click(&new);
    window.draw();
    assert!(window.shows(r"C:\Users\demo\a\new.bin"));
    assert!(!window.shows("before") && window.find(Lang::En.t(Msg::AppSpaceWhat)).is_none());
}

#[test]
fn every_bar_is_measured_against_the_largest_change() {
    let (_f, window) = shown("growth-bars", four(), 1120.0, 720.0);
    let widths: Vec<f32> = bars(&window).iter().map(|b| b.0.width()).collect();
    assert_eq!(widths.len(), 4, "{widths:?}");
    for (width, share) in widths.iter().zip([1.0, 0.5, 0.25, 0.125]) {
        assert!((width - widths[0] * share).abs() < 1.0, "{widths:?}");
    }
    let p = Palette::dark();
    let fills: Vec<_> = bars(&window).iter().map(|b| (b.1, b.2)).collect();
    assert_eq!([fills[0].0, fills[1].0, fills[2].0], [p.blue, p.blue, p.teal]);
    assert_eq!(fills[3], (Color32::TRANSPARENT, p.teal), "what was removed is an outline");
}

#[test]
fn high_contrast_tells_the_four_apart_by_shape_and_word() {
    let system = SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
        highlight_text: Color32::BLACK,
        hotlight: Color32::YELLOW,
        gray_text: Color32::GREEN,
    };
    let f = Fixture::new("growth-contrast");
    f.core.platform.replace(Some(Settings { animations: false, contrast: Some(system), software: false }));
    put(&f, four());
    let window = window(&f, 1120.0, 720.0);
    assert_eq!(marks(&window), [true, true, false, false]);
    for said in [Msg::AppGrowthNewIn, Msg::AppGrowthRemovedFrom].map(|m| Lang::En.fmt(m, &[("parent", "demo")])) {
        assert!(window.painted.iter().any(|p| p.text == said), "{said}");
    }
    let filled: Vec<bool> = bars(&window).iter().map(|b| b.1 != Color32::TRANSPARENT).collect();
    assert_eq!(filled, [true, true, true, false]);
    let own = [system.window, system.window_text, system.highlight, system.highlight_text, system.hotlight, Color32::TRANSPARENT];
    for b in bars(&window) {
        assert!(own.contains(&b.1) && own.contains(&b.2), "{b:?}");
    }
}

#[test]
fn one_detail_is_open_at_a_time_by_mouse_and_keyboard_and_explains_the_whole_path() {
    let (f, mut window) = shown("growth-detail", four(), 1120.0, 900.0);
    let (fresh, gone) = (row("fresh", Msg::AppGrowthNew, &plus(400)), row("gone", Msg::AppGrowthRemoved, &minus(50)));
    let bigger = row("bigger", Msg::AppGrowthGrown, &plus(200));
    assert!(!window.shows(r"C:\Users\demo\"));
    window.click(&bigger);
    window.draw();
    let before = Lang::En.fmt(Msg::AppGrowthBeforeNow, &[("old", &fmt::bytes(Lang::En, 100 * MIB as u64)), ("new", &fmt::bytes(Lang::En, 300 * MIB as u64))]);
    assert!(window.find(r"C:\Users\demo\bigger").is_some() && window.find(&before).is_some(), "{:#?}", window.widgets);
    window.click(&gone);
    window.draw();
    assert!(window.find(r"C:\Users\demo\gone").is_some() && window.find(r"C:\Users\demo\bigger").is_none());
    assert!(window.find(Lang::En.t(Msg::AppSpaceWhat)).is_none(), "nothing is there to explain");
    let at = window.widget(&fresh).rect.center();
    window.tab_to(at);
    window.key(egui::Key::Enter);
    assert!(window.find(r"C:\Users\demo\fresh").is_some() && window.find(r"C:\Users\demo\gone").is_none());
    window.key(egui::Key::Enter);
    assert!(window.find(r"C:\Users\demo\fresh").is_none(), "again closes it");
    window.key(egui::Key::Enter);
    window.click(Lang::En.t(Msg::AppSpaceWhat));
    until("the explanation", || f.core.shared.lock().unwrap().explain.explanation.is_some());
    assert_eq!(f.core.shared.lock().unwrap().explain.explanation.as_ref().unwrap().path, r"C:\Users\demo\fresh");
}

/// The accessible name of the quarantine's row where it grew.
fn moved_row(mib: i64) -> String {
    let en = Lang::En;
    format!("{}, {}, {}, {}", en.t(Msg::AppGrowthQuarantine), en.t(Msg::AppGrowthMovedThere), en.t(Msg::AppGrowthGrown), plus(mib))
}

#[test]
fn the_apps_own_quarantine_is_not_growth() {
    let f = Fixture::new("growth-quarantine");
    let data = f.data.to_string_lossy().into_owned();
    let mine = |tail: &str, change, old, new| {
        let mut d = dir("x", change, old, new);
        d.path = format!(r"{data}\quarantine{tail}");
        d
    };
    let mut volume = dir("x", Change::New, 0, 30);
    volume.path = r"D:\.wdc-quarantine".into();
    let dirs = vec![
        mine("", Change::Grown, 100, 1100),
        mine(r"\q\0", Change::New, 0, 600),
        volume,
        dir("bigger", Change::Grown, 100, 300),
        dir("quarantine", Change::Grown, 0, 5),
    ];
    let mut d = diff(MIB, dirs, vec![file("kept.bin", Change::Grown, 1, 3)], 0);
    let mut inside = file("x", Change::New, 0, 600);
    inside.path = format!(r"{data}\quarantine\q\0\moved.bin");
    d.files.push(inside);
    let got: Listed = listed(&d, &f.data);
    let grew: Vec<_> = got.grew.iter().map(|i| (i.path().is_none(), i.delta / MIB)).collect();
    // One row: the folder that holds another of them counts it.
    assert_eq!(grew, [(true, 1030), (false, 200), (false, 5)]);
    assert_eq!(got.files.len(), 1);

    put(&f, d);
    let mut window = window(&f, 1120.0, 900.0);
    let joined = moved_row(1030);
    assert!(window.find(&row("bigger", Msg::AppGrowthGrown, &plus(200))).is_some(), "{:#?}", window.widgets);
    assert!(!window.painted.iter().any(|p| p.text.starts_with(Lang::En.t(Msg::AppGrowthNewAlone))));
    window.click(&joined);
    window.draw();
    assert!(window.find(Lang::En.t(Msg::AppSpaceWhat)).is_none() && window.shows("before"));
}

#[test]
fn a_rested_window_asks_for_no_frame() {
    let (_f, mut window) = shown("growth-rest", four(), 1120.0, 720.0);
    window.click(&row("fresh", Msg::AppGrowthNew, &plus(400)));
    window.draw();
    assert_eq!(window.frames_until_still(), 1);
}

#[test]
fn every_size_keeps_the_screen_within_reach() {
    let long = "demo-folder-with-a-rather-long-name-that-goes-on-and-on";
    let large = format!("{long}.bin");
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            for state in ["none", "error", "changes", "detail", "files"] {
                let said = format!("{width} {lang:?} {state}");
                let f = Fixture::new(&format!("growth-size-{width}-{}-{state}", lang.tag()));
                *f.core.lang.lock().unwrap() = lang;
                if state == "error" {
                    f.core.shared.lock().unwrap().growth.diff = Some(Err(format!("demonstration: {long}")));
                } else if state != "none" {
                    let dirs = vec![dir(long, Change::New, 0, 400), dir("demo-old", Change::Removed, 900, 0)];
                    put(&f, diff(MIB, dirs, vec![file(&large, Change::New, 0, 700)], 7));
                }
                if state == "detail" {
                    f.core.shared.lock().unwrap().growth.show = Some(format!(r"C:\Users\demo\{long}"));
                }
                if state == "files" {
                    f.core.shared.lock().unwrap().growth.show = Some(file(&large, Change::New, 0, 700).path);
                }
                let mut window = window(&f, width, height);
                let beyond: Vec<_> = window.widgets.iter().filter(|w| w.rect.right() > width + 0.5 || w.rect.left() < -0.5).collect();
                assert!(beyond.is_empty(), "{said}: {beyond:?}");
                let cut: Vec<_> = window
                    .painted
                    .iter()
                    .filter(|p| p.ink.is_positive() && p.clip.intersects(p.ink) && p.ink.right() > p.clip.right().min(width) + 1.0)
                    .collect();
                assert!(cut.is_empty(), "{said}: {cut:?}");
                let button = match state {
                    "none" => lang.t(Msg::AppScan),
                    "error" => lang.t(Msg::AppDetails),
                    "detail" => lang.t(Msg::AppSpaceWhat),
                    _ => lang.t(Msg::AppGrowthFiles),
                };
                // Reachable: on screen, at once or after scrolling.
                let reached = |window: &Window| window.find(button).is_some_and(|w| w.rect.top() >= 0.0 && w.rect.bottom() <= height + 0.5);
                let mut found = reached(&window);
                for delta in [2000.0, -30.0] {
                    for _ in 0..80 {
                        if found {
                            break;
                        }
                        window.frame(vec![
                            egui::Event::PointerMoved(pos2(width / 2.0, height / 2.0)),
                            egui::Event::MouseWheel {
                                unit: egui::MouseWheelUnit::Point,
                                delta: vec2(0.0, delta),
                                phase: egui::TouchPhase::Move,
                                source: egui::MouseWheelSource::Wheel,
                                modifiers: Default::default(),
                            },
                        ]);
                        window.draw();
                        found = reached(&window);
                    }
                }
                assert!(found, "{said}: {button}: {:#?}", window.widgets);
            }
        }
    }
}

/// A scan of `root` that found these folders, sizes in KiB.
fn snapshot(root: &str, folders: &[(&str, u64)]) -> Snapshot {
    let dirs = folders.iter().map(|(p, kib)| SnapshotDir { path: p.to_string(), bytes_on_disk: kib * 1024, files: 1 });
    Snapshot {
        format: 1,
        tool_version: "demo".into(),
        created: "2030-01-01T03:04:05Z".into(),
        created_unix_ms: 0,
        roots: vec![root.into()],
        bytes_on_disk: folders[0].1 * 1024,
        files: 1,
        dirs: dirs.collect(),
        top_files: vec![],
    }
}

/// The sizes in KiB of the folders of a user's tool: what holds the data folder, that folder, the
/// quarantine in it, two of its items, and another folder. 0 is a folder that is not there.
type Held = [u64; 6];

/// The comparison the engine makes of two such scans.
fn compared(f: &Fixture, old: Held, new: Held) -> Diff {
    let base = f.base.to_string_lossy().into_owned();
    let data = f.data.to_string_lossy().into_owned();
    let root = r"C:\demo-root".to_string();
    let paths = [
        base,
        data.clone(),
        format!(r"{data}\quarantine"),
        format!(r"{data}\quarantine\one"),
        format!(r"{data}\quarantine\two"),
        format!(r"{root}\other"),
    ];
    let scan = |sizes: Held| {
        let mut folders = vec![(root.as_str(), sizes[0] + sizes[5])];
        folders.extend(paths.iter().map(String::as_str).zip(sizes).filter(|f| f.1 > 0));
        snapshot(&root, &folders)
    };
    wdc_core::diff::diff("old", &scan(old), "new", &scan(new), DiffOptions::default())
}

const K: u64 = 1024;

/// What a group lists: the last part of each path, or "quarantine", and its change in KiB.
fn told(items: &[crate::core::growth::Item]) -> Vec<(String, i64)> {
    items
        .iter()
        .map(|i| {
            let name = i.path().map_or("quarantine", |p| p.rsplit(['\\', '/']).next().unwrap());
            (name.to_string(), i.delta / 1024)
        })
        .collect()
}

fn named(name: &str, kib: i64) -> (String, i64) {
    (name.to_string(), kib)
}

#[test]
fn an_item_moved_into_the_quarantine_does_not_say_it_held_nothing_before() {
    // The quarantine's own folder was there both times, so its row has both figures.
    let f = Fixture::new("growth-held");
    let d = compared(&f, [200 * K, 100 * K, 100 * K, 90 * K, 0, K], [208 * K, 108 * K, 108 * K, 90 * K, 0, K]);
    let got = listed(&d, &f.data);
    assert_eq!(told(&got.grew), [named("quarantine", 8 * 1024)]);
    assert!(got.grew[0].old > 0, "{:#?}", got.grew);
    put(&f, d);
    let mut window = window_of(&f);
    window.click(&moved_row(8));
    window.draw();
    let [old, new] = [100, 108].map(|m| fmt::bytes(Lang::En, m * MIB as u64));
    let before = Lang::En.fmt(Msg::AppGrowthBeforeNow, &[("old", &old), ("new", &new)]);
    assert!(window.find(&before).is_some(), "{:#?}", window.widgets);
}

/// The chevrons painted, pointing either way.
fn chevrons(window: &Window) -> usize {
    let marks = [Icon::ChevronRight, Icon::ChevronDown].map(|i| i.glyph().to_string());
    window.painted.iter().filter(|p| marks.contains(&p.text)).count()
}

#[test]
fn a_row_with_nothing_under_it_is_no_button_and_has_no_chevron() {
    // Known only from inside: the row has no figures of before and now.
    let f = Fixture::new("growth-held-shut");
    let d = compared(&f, [200 * K, 100 * K, 100 * K, 100 * K, 0, K], [208 * K, 108 * K, 108 * K, 100 * K, 8 * K, K]);
    put(&f, d);
    let mut window = window_of(&f);
    let row = window.widget(&moved_row(8)).clone();
    assert_eq!((row.role, row.expanded), (egui::accesskit::Role::Label, None));
    assert_eq!(chevrons(&window), 0, "{:#?}", window.painted);
    window.click_at(row.rect.center());
    window.draw();
    assert!(!window.shows("before"), "{:#?}", window.widgets);
    // A row with a folder under it has its chevron.
    let (_f, window) = shown("growth-shut-other", four(), 1120.0, 720.0);
    assert_eq!(chevrons(&window), 4, "{:#?}", window.painted);
}

#[test]
fn each_row_has_a_small_tile_with_its_mark_in_the_middle() {
    for (width, height, side) in [(1120.0, 720.0, 32.0), (640.0, 400.0, 28.0)] {
        let (_f, window) = shown(&format!("growth-tile-{width}"), four(), width, height);
        let p = Palette::dark();
        let tiles: Vec<Rect> = window
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == p.raised && r.rect.width() == r.rect.height() => Some(r.rect),
                _ => None,
            })
            .collect();
        assert!(!tiles.is_empty() && tiles.iter().all(|t| t.width() == side), "{width}: {tiles:?}");
        let marks: Vec<Rect> = window
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Path(p) if p.closed && p.points.len() == 3 => Some(Rect::from_points(&p.points)),
                _ => None,
            })
            .collect();
        for mark in marks {
            assert!(tiles.iter().any(|t| t.center().distance(mark.center()) < 0.6), "{mark:?} {tiles:?}");
        }
        let name = painted(&window, "fresh").left();
        assert!(name > tiles[0].right() && name - tiles[0].right() < 14.0, "{name} {tiles:?}");
    }
}

#[test]
fn no_folder_changed_is_said_only_where_nothing_is_listed() {
    let nothing = Lang::En.fmt(Msg::AppGrowthNothing, &[("min", &fmt::bytes(Lang::En, MIB as u64))]);
    let large = vec![file("large.bin", Change::New, 0, 700)];
    for (i, (files, more, said)) in [(vec![], 0, true), (large, 0, false), (vec![], 3, false)].into_iter().enumerate() {
        let (_f, window) = shown(&format!("growth-line-{i}"), diff(700 * MIB, vec![], files, more), 1120.0, 720.0);
        assert_eq!(window.find(&nothing).is_some(), said, "{i}: {:#?}", window.widgets);
        assert_eq!(window.find("Since 1 January, 03:04").is_some(), !said, "{i}: {:#?}", window.widgets);
    }
}

#[test]
fn a_folder_that_holds_the_quarantine_is_listed_without_what_the_quarantine_took() {
    // The data folder grew 10, of which 8 are the quarantine's; another folder grew 5.
    let f = Fixture::new("growth-parent");
    let d = compared(&f, [0, 100 * K, 100 * K, 100 * K, 0, K], [0, 110 * K, 108 * K, 100 * K, 8 * K, 6 * K]);
    let got = listed(&d, &f.data);
    assert_eq!(told(&got.grew), [named("quarantine", 8 * 1024), named("other", 5 * 1024), named("data", 2 * 1024)]);
    assert_eq!((got.grew[2].old, got.grew[2].new), (0, 0));
    assert_eq!(got.scale, (8 * MIB) as u64);
    put(&f, d);
    let window = window_of(&f);
    // The largest first, and the folder that held the quarantine with what remains of it.
    let base = f.base.file_name().unwrap().to_string_lossy().into_owned();
    // The quarantine's row has nothing to open: it is no button.
    assert_eq!(rows(&window), ["other", "data"]);
    assert!(window.widget(&moved_row(8)).rect.bottom() <= painted(&window, "other").top(), "{:#?}", window.widgets);
    assert!(window.find(&row_in(Lang::En, "data", &base, Msg::AppGrowthGrown, &plus(2))).is_some(), "{:#?}", window.widgets);

    // It grew 8.5: what remains is under the smallest change listed.
    let f = Fixture::new("growth-parent-under");
    let d = compared(&f, [200 * K, 100 * K, 50 * K, 50 * K, 0, K], [200 * K + 8704, 107 * K, 58 * K, 50 * K, 8 * K, K]);
    assert!(d.dirs.iter().any(|c| c.delta_bytes == 8704 * 1024), "the engine lists it: {:#?}", d.dirs);
    let got = listed(&d, &f.data);
    assert_eq!(told(&got.grew), [named("quarantine", 8 * 1024)]);
    assert!(got.shrank.is_empty(), "{:#?}", got.shrank);

    // It grew 4 while the quarantine in it took 8: the rest of it shrank.
    let f = Fixture::new("growth-parent-turned");
    let d = compared(&f, [200 * K, 100 * K, 50 * K, 50 * K, 0, K], [204 * K, 103 * K, 58 * K, 50 * K, 8 * K, K]);
    let got = listed(&d, &f.data);
    assert_eq!(told(&got.grew), [named("quarantine", 8 * 1024)]);
    let base = f.base.to_string_lossy().into_owned();
    let turned: Vec<_> = got.shrank.iter().map(|i| (i.path() == Some(base.as_str()), i.change, i.delta)).collect();
    assert_eq!(turned, [(true, Change::Shrunk, -4 * MIB)]);
}

#[test]
fn a_quarantine_that_shrank_is_one_row_of_what_shrank() {
    let f = Fixture::new("growth-purged");
    let d = compared(&f, [208 * K, 108 * K, 108 * K, 100 * K, 8 * K, K], [200 * K, 100 * K, 100 * K, 100 * K, 0, K]);
    let got = listed(&d, &f.data);
    assert!(got.grew.is_empty(), "{:#?}", got.grew);
    assert_eq!(told(&got.shrank), [named("quarantine", -8 * 1024)]);
    assert_eq!((got.shrank[0].old, got.shrank[0].new), (0, 0));
}

#[test]
fn a_folder_left_with_exactly_the_smallest_change_is_listed_and_one_byte_less_is_not() {
    let f = Fixture::new("growth-remainder");
    let data = f.data.to_string_lossy().into_owned();
    for (left, listed_too) in [(MIB, true), (MIB - 1, false)] {
        let mut quarantine = dir("x", Change::Grown, 100, 108);
        quarantine.path = format!(r"{data}\quarantine");
        let mut parent = dir("x", Change::Grown, 100, 108);
        parent.path = data.clone();
        parent.new_bytes += left as u64;
        parent.delta_bytes += left;
        let got = listed(&diff(0, vec![parent, quarantine], vec![], 0), &f.data);
        let folders: Vec<_> = got.grew.iter().filter(|i| i.path().is_some()).map(|i| i.delta).collect();
        assert_eq!(folders, if listed_too { vec![left] } else { vec![] }, "{left}");
    }
}

#[test]
fn joined_quarantine_folders_say_no_sizes_when_one_is_known_only_from_inside() {
    let f = Fixture::new("growth-joined-inside");
    let data = f.data.to_string_lossy().into_owned();
    let mut own = dir("x", Change::Grown, 100, 105);
    own.path = format!(r"{data}\quarantine");
    let mut inside = dir("x", Change::Grown, 10, 13);
    inside.path = r"E:\.wdc-quarantine\demo".into();
    let got = listed(&diff(0, vec![own, inside], vec![], 0), &f.data);
    let joined: Vec<_> = got.grew.iter().map(|i| (i.path().is_none(), i.delta, i.old, i.new)).collect();
    assert_eq!(joined, [(true, 8 * MIB, 0, 0)]);
}

#[test]
fn a_new_or_removed_folder_keeps_its_kind_and_each_quarantine_folder_is_taken_out_once() {
    let f = Fixture::new("growth-kinds");
    let data = f.data.to_string_lossy().into_owned();
    let at = |path: String, change, old, new| {
        let mut d = dir("x", change, old, new);
        d.path = path;
        d
    };
    for (change, old, new, inside, kept) in [
        (Change::New, 0, 1100, 1000, (Change::New, 100)),
        (Change::Removed, 1100, 0, -1000, (Change::Removed, -100)),
        (Change::Removed, 100, 0, -1000, (Change::Grown, 900)),
        (Change::New, 0, 100, 1000, (Change::Shrunk, -900)),
    ] {
        let q = |tail: &str, delta: i64| {
            let kind = if delta > 0 { Change::Grown } else { Change::Shrunk };
            at(format!(r"{data}\quarantine{tail}"), kind, (-delta).max(0), delta.max(0))
        };
        // The second is inside the first, which counts it.
        let dirs = vec![at(data.clone(), change, old, new), q("", inside), q(r"\one", inside / 2)];
        let got = listed(&diff(0, dirs, vec![], 0), &f.data);
        let folder: Vec<_> = got.grew.iter().chain(&got.shrank).filter(|i| i.path().is_some()).map(|i| (i.change, i.delta / MIB)).collect();
        assert_eq!(folder, [kept], "{change:?} {old} {new} {inside}");
    }
}

#[test]
fn a_folder_that_holds_another_listed_one_says_so_and_a_name_alike_does_not() {
    let at = |path: &str, change, old, new| {
        let mut d = dir("x", change, old, new);
        d.path = path.into();
        d
    };
    let dirs = vec![
        at(r"C:\dev", Change::Grown, 1, 90),
        at(r"C:\dev2", Change::Grown, 1, 80),
        at(r"C:\Work", Change::Grown, 1, 70),
        at(r"c:\work\sub", Change::Grown, 1, 60),
        at(r"C:\mixed", Change::Grown, 1, 50),
        at(r"C:\mixed\gone", Change::Removed, 40, 0),
    ];
    let f = Fixture::new("growth-nested");
    let holding = |d: &Diff| {
        let got = listed(d, &f.data);
        got.grew.iter().chain(&got.shrank).filter(|i| i.holds).map(|i| i.path().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(holding(&diff(MIB, dirs.clone(), vec![], 0)), [r"C:\Work"]);
    let mut drive = dirs.clone();
    drive.push(at(r"C:\", Change::Grown, 1, 100));
    assert_eq!(holding(&diff(MIB, drive, vec![], 0)), [r"C:\", r"C:\Work"]);
    // The quarantine's row is not another folder of the drive.
    let mut alone = vec![at(r"C:\", Change::Grown, 1, 100)];
    alone.push(at(r"D:\.wdc-quarantine", Change::Grown, 1, 9));
    assert_eq!(holding(&diff(MIB, alone, vec![], 0)), Vec::<String>::new());

    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("growth-nested-shown-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        put(&f, diff(MIB, dirs.clone(), vec![], 0));
        let mut window = window_of(&f);
        for (path, nested) in [(r"C:\Work", true), (r"C:\dev", false)] {
            f.core.shared.lock().unwrap().growth.show = Some(path.into());
            window.draw();
            window.draw();
            assert!(window.find(path).is_some(), "{:#?}", window.widgets);
            assert_eq!(window.find(lang.t(Msg::AppGrowthNested)).is_some(), nested, "{path}");
        }
    }
}

#[test]
fn a_row_says_the_folder_it_is_in() {
    let at = |path: &str, change, old, new| {
        let mut d = dir("x", change, old, new);
        d.path = path.into();
        d
    };
    let dirs = vec![
        at(r"C:\demo\pip\Cache", Change::Grown, 1, 90),
        at(r"C:\demo\yarn\Cache", Change::Grown, 1, 80),
        at(r"C:\dev", Change::New, 0, 70),
        at(r"C:\", Change::Grown, 1, 60),
        at(&format!(r"C:\{}\leaf", hostile("above")), Change::Grown, 1, 50),
    ];
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("growth-place-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        put(&f, diff(MIB, dirs.clone(), vec![], 0));
        let window = window_of(&f);
        let size = |mib: i64| fmt::signed(lang, mib * MIB);
        for label in [
            row_in(lang, "Cache", "pip", Msg::AppGrowthGrown, &size(89)),
            row_in(lang, "Cache", "yarn", Msg::AppGrowthGrown, &size(79)),
            row_in(lang, "dev", r"C:\", Msg::AppGrowthNew, &size(70)),
            format!("C:, {}, {}", lang.t(Msg::AppGrowthGrown), size(59)),
        ] {
            assert!(window.find(&label).is_some(), "{label}: {:#?}", window.widgets);
        }
        painted(&window, &lang.fmt(Msg::AppGrowthInParent, &[("parent", "pip")]));
        painted(&window, &lang.fmt(Msg::AppGrowthNewIn, &[("parent", r"C:\")]));
        shows_and_never_obeys(&window, &["above"]);
    }
}

#[test]
fn the_folder_a_row_is_in_never_cuts_its_name() {
    let long = "demo-parent-with-a-name-that-goes-on-and-on-and-on-and-on";
    let dirs = vec![dir(&format!(r"{long}\leaf"), Change::Grown, 1, 90), dir(r"above\demo-leaf-with-a-long-name", Change::Grown, 1, 80)];
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let (_f, window) = shown(&format!("growth-cut-{width}"), diff(MIB, dirs.clone(), vec![], 0), width, height);
        let find = |text: &str| window.painted.iter().find(|p| p.text == text).unwrap_or_else(|| panic!("no {text}: {:#?}", window.painted));
        for (name, parent) in [("leaf", long), ("demo-leaf-with-a-long-name", "above")] {
            let (name, parent) = (find(name), find(&Lang::En.fmt(Msg::AppGrowthInParent, &[("parent", parent)])));
            assert!(!name.elided, "{width}: {name:?}");
            assert!(parent.ink.top() >= name.ink.bottom() - 1.0, "{width}: {name:?} {parent:?}");
            if width >= 900.0 {
                assert!(name.ink.right() < bars(&window)[0].0.left(), "{width}: {name:?}");
            }
        }
    }
}

#[test]
fn a_name_too_long_for_its_column_ends_in_an_ellipsis_and_is_whole_in_the_rows_name() {
    let long = "demo-folder-".repeat(12);
    let (_f, window) = shown("growth-long", diff(MIB, vec![dir(&long, Change::Grown, 1, 90)], vec![], 0), 640.0, 400.0);
    let drawn = window.painted.iter().find(|p| p.text == long).expect("drawn");
    assert!(drawn.elided && window.reachable(drawn), "{drawn:?}");
    let size = window.painted.iter().find(|p| p.text == plus(89)).expect("the size");
    assert!(drawn.ink.right() < size.ink.left(), "{drawn:?} {size:?}");
}

/// Each widget's name and whether a screen reader is told it is open.
fn expanded(f: &Fixture, window: &mut Window) -> Vec<(String, Option<bool>)> {
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, window.size)), ..Default::default() };
    let app = &mut window.app;
    let out = f.core.context().run_ui(input, |ui| app.draw(ui));
    let update = out.platform_output.accesskit_update.as_ref().expect("accesskit is on");
    let found = update.nodes.iter().filter_map(|(_, n)| Some((n.label()?.to_string(), n.is_expanded()))).collect();
    out.drop_without_applying_deltas();
    found
}

#[test]
fn what_opens_is_told_open_or_closed() {
    let dirs: Vec<_> = (1..=7).map(|i| dir(&format!("up-{i}"), Change::Grown, 100, 200 - i * 10)).collect();
    let files = vec![file(r"a\more.bin", Change::Grown, 10, 210)];
    let (f, mut window) = shown("growth-expanded", diff(MIB, dirs, files, 0), 1120.0, 960.0);
    let first = row("up-1", Msg::AppGrowthGrown, &plus(90));
    let opening = [first.clone(), "1 more".to_string(), Lang::En.t(Msg::AppGrowthFiles).to_string()];
    let state = |found: &[(String, Option<bool>)], name: &str| found.iter().find(|f| f.0 == name).unwrap_or_else(|| panic!("no {name}: {found:?}")).1;
    let found = expanded(&f, &mut window);
    for name in &opening {
        assert_eq!(state(&found, name), Some(false), "{name}");
    }
    for name in &opening {
        window.click(name);
        window.draw();
    }
    let found = expanded(&f, &mut window);
    for name in [first.as_str(), Lang::En.t(Msg::AppGrowthFewer), Lang::En.t(Msg::AppGrowthFiles)] {
        assert_eq!(state(&found, name), Some(true), "{name}");
    }
}

/// Turns the wheel over the list until it stops.
fn scroll_down(window: &mut Window) {
    for _ in 0..10 {
        window.frame(vec![
            egui::Event::PointerMoved(pos2(window.size.x / 2.0, window.size.y / 2.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -2000.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Default::default(),
            },
        ]);
        window.draw();
    }
}

#[test]
fn a_new_comparison_starts_closed_and_at_the_top() {
    let nine = |name: &str| {
        let dirs = (1..=9).map(|i| dir(&format!("{name}-{i}"), Change::Grown, 100, 200 - i * 10)).collect();
        diff(MIB, dirs, vec![], 0)
    };
    let (f, mut window) = shown("growth-second", nine("old"), 640.0, 400.0);
    let top = window.widget(&row("old-1", Msg::AppGrowthGrown, &plus(90))).rect.top();
    scroll_down(&mut window);
    window.click("3 more");
    window.draw();
    scroll_down(&mut window);
    window.click(&row("old-9", Msg::AppGrowthGrown, &plus(10)));
    window.draw();
    scroll_down(&mut window);
    assert!(window.find(r"C:\Users\demo\old-9").is_some());
    assert!(window.widget(&row("old-1", Msg::AppGrowthGrown, &plus(90))).rect.top() < top - 50.0, "scrolled");

    put(&f, nine("new"));
    window.draw();
    let shown: Vec<_> = (1..=6).map(|i| format!("new-{i}")).collect();
    assert_eq!(rows(&window), shown);
    assert!(!window.shows(r"C:\Users\demo\"), "no detail is open: {:#?}", window.widgets);
    let first = window.widget(&row("new-1", Msg::AppGrowthGrown, &plus(90))).rect.top();
    assert!((first - top).abs() < 1.0, "{first} {top}");
}

#[test]
fn a_new_large_file_does_not_change_the_scale_of_the_bars() {
    let (_f, without) = shown("growth-scale-without", four(), 1120.0, 720.0);
    let mut d = four();
    d.files = vec![file("huge.bin", Change::New, 0, 100_000)];
    let (_f, with) = shown("growth-scale-with", d, 1120.0, 720.0);
    let widest = |window: &Window| bars(window)[0].0.width();
    assert!((widest(&with) - widest(&without)).abs() < 1.0, "{} {}", widest(&with), widest(&without));
}

#[test]
fn the_keyboard_brings_a_row_below_the_fold_and_its_detail_into_view() {
    let mut dirs: Vec<_> = (1..=6).map(|i| dir(&format!("up-{i}"), Change::Grown, 100, 200 - i * 10)).collect();
    dirs.extend((1..=6).map(|i| dir(&format!("down-{i}"), Change::Shrunk, 200 - i * 10, 100)));
    let (_f, mut window) = shown("growth-fold", diff(MIB, dirs, vec![], 0), 640.0, 400.0);
    let last = row("down-6", Msg::AppGrowthShrunk, &minus(40));
    assert!(window.widget(&last).rect.top() > 400.0, "below the fold at first");
    let id = egui::Id::unique(("growth-row", 1u8, 5usize));
    for _ in 0..40 {
        if window.focused() == Some(id) {
            break;
        }
        window.key(egui::Key::Tab);
    }
    assert_eq!(window.focused(), Some(id));
    let at = window.widget(&last).rect;
    assert!(at.top() >= 0.0 && at.bottom() <= 400.5, "{at:?}");
    window.key(egui::Key::Enter);
    window.draw();
    let button = window.widget(Lang::En.t(Msg::AppSpaceWhat)).rect;
    assert!(button.top() >= 0.0 && button.bottom() <= 400.5, "{button:?}");
}

#[test]
fn a_time_is_told_in_local_time_with_the_year_only_when_it_is_another() {
    let en = |utc: &str, offset, year| date(Lang::En, utc, offset, year);
    let pt = |utc: &str, offset, year| date(Lang::PtBr, utc, offset, year);
    assert_eq!(en("2026-12-26T14:03:59Z", 0, 2026), "26 December, 14:03");
    assert_eq!(pt("2026-12-26T14:03:59Z", 0, 2026), "26 de dezembro, 14:03");
    assert_eq!(en("2025-12-26T14:03:00Z", 0, 2026), "26 December 2025, 14:03");
    assert_eq!(pt("2025-12-26T14:03:00Z", 0, 2026), "26 de dezembro de 2025, 14:03");
    // The offset moves the day, the month and the year, both ways.
    assert_eq!(en("2026-03-10T23:30:00Z", 60, 2026), "11 March, 00:30");
    assert_eq!(en("2026-03-01T01:00:00Z", -180, 2026), "28 February, 22:00");
    assert_eq!(en("2028-03-01T01:00:00Z", -180, 2028), "29 February, 22:00");
    assert_eq!(en("2027-01-01T01:00:00Z", -180, 2027), "31 December 2026, 22:00");
    assert_eq!(en("2026-12-31T22:00:00Z", 330, 2027), "1 January, 03:30");
    assert_eq!(pt("2026-12-31T22:00:00Z", 330, 2027), "1º de janeiro, 03:30");
    assert_eq!(pt("2026-05-11T12:00:00Z", 0, 2026), "11 de maio, 12:00");
    for other in ["", "demo", "2026-13-01T00:00:00Z", "2026-12-26T14:03:00+01", "2026-12-26T24:00:00Z", "2026-1é-26T14:03:0Z"] {
        assert_eq!(en(other, 60, 2026), other);
    }
}

/// A change of a folder that a rule knows.
fn known(path: &str, rule: &str, change: Change, old: i64, new: i64) -> DirChange {
    let mut d = dir(path, change, old, new);
    d.rule = Some(rule.into());
    d
}

/// The rows of a group: the rule, its folders' last parts with their depths, and the size in MiB.
type Kinds = Vec<(Option<String>, Vec<(String, usize)>, i64)>;

fn kinds(items: &[crate::core::growth::Item]) -> Kinds {
    let last = |p: &str| p.rsplit('\\').next().unwrap().to_string();
    items.iter().map(|i| (i.rule.clone(), i.folders.iter().map(|f| (last(&f.path), f.depth)).collect(), i.delta / MIB)).collect()
}

fn of(rule: Option<&str>, folders: &[(&str, usize)], mib: i64) -> (Option<String>, Vec<(String, usize)>, i64) {
    (rule.map(Into::into), folders.iter().map(|(n, d)| (n.to_string(), *d)).collect(), mib)
}

#[test]
fn one_built_in_rule_and_one_direction_are_one_row_and_nothing_else_is_joined() {
    let f = Fixture::new("growth-rows");
    let dirs = vec![
        known("a", "vscode-caches", Change::Grown, 10, 30),
        known("b", "vscode-caches", Change::New, 0, 50),
        known("c", "vscode-caches", Change::Shrunk, 30, 25),
        known("d", "demo-local-rule", Change::Grown, 0, 9),
        known("e", "demo-local-rule", Change::Grown, 0, 8),
        dir("f", Change::Grown, 0, 40),
        dir("g", Change::Grown, 0, 7),
    ];
    let got = listed(&diff(0, dirs, vec![], 0), &f.data);
    // By the rows' own sizes: the joined one is the largest.
    assert_eq!(
        kinds(&got.grew),
        [
            of(Some("vscode-caches"), &[("b", 0), ("a", 0)], 70),
            of(None, &[("f", 0)], 40),
            of(None, &[("d", 0)], 9),
            of(None, &[("e", 0)], 8),
            of(None, &[("g", 0)], 7),
        ]
    );
    assert_eq!(got.grew[0].change, Change::Grown);
    assert_eq!(kinds(&got.shrank), [of(Some("vscode-caches"), &[("c", 0)], -5)]);
    assert_eq!(got.scale, (70 * MIB) as u64);
}

#[test]
fn a_folder_inside_another_of_its_row_is_counted_once_and_of_another_row_is_said() {
    let f = Fixture::new("growth-inside");
    let run = |dirs| listed(&diff(0, dirs, vec![], 0), &f.data);
    let held = |items: &[crate::core::growth::Item]| items.iter().map(|i| i.holds).collect::<Vec<_>>();
    // One rule: the outer one counts the inner ones, which stand under it.
    let one = run(vec![
        known(r"x\in\deep", "vscode-caches", Change::Grown, 0, 10),
        known("y", "vscode-caches", Change::Grown, 0, 60),
        known("x", "vscode-caches", Change::Grown, 0, 50),
        known(r"x\in", "vscode-caches", Change::Grown, 0, 20),
    ]);
    assert_eq!(kinds(&one.grew), [of(Some("vscode-caches"), &[("y", 0), ("x", 0), ("in", 1), ("deep", 2)], 110)]);
    assert_eq!(held(&one.grew), [false]);
    // Two rules: each row its own size, and the outer one says what it holds.
    let two = run(vec![known("x", "vscode-caches", Change::Grown, 0, 50), known(r"x\in", "pip-cache", Change::Grown, 0, 20)]);
    assert_eq!(kinds(&two.grew), [of(Some("vscode-caches"), &[("x", 0)], 50), of(Some("pip-cache"), &[("in", 0)], 20)]);
    assert_eq!(held(&two.grew), [true, false]);
    // It grew while what is inside it shrank: nothing of it is listed here.
    let turned = run(vec![known("x", "vscode-caches", Change::Grown, 0, 50), known(r"x\in", "vscode-caches", Change::Shrunk, 30, 10)]);
    assert_eq!(kinds(&turned.grew), [of(Some("vscode-caches"), &[("x", 0)], 50)]);
    assert_eq!(kinds(&turned.shrank), [of(Some("vscode-caches"), &[("in", 0)], -20)]);
    assert_eq!((held(&turned.grew), held(&turned.shrank)), (vec![false], vec![false]));
    // A row of several says so of another row's folder.
    let several = run(vec![
        known("x", "vscode-caches", Change::Grown, 0, 50),
        known("y", "vscode-caches", Change::Grown, 0, 40),
        dir(r"y\in", Change::Grown, 0, 5),
    ]);
    assert_eq!(held(&several.grew), [true, false]);
}

#[test]
fn a_row_of_a_rule_has_its_name_and_says_where_one_folder_is_or_how_many_there_are() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("growth-named-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        let dirs = vec![
            known(r"pip\Cache", "pip-cache", Change::Grown, 0, 900),
            known(r"demo\old-1", "playwright-browsers", Change::New, 0, 300),
            known(r"demo\old-2", "playwright-browsers", Change::New, 0, 200),
            known(r"demo\uv", "uv-cache", Change::New, 0, 100),
            known(r"demo\ext-1", "vscode-caches", Change::Removed, 90, 0),
            known(r"demo\ext-2", "vscode-caches", Change::Removed, 80, 0),
            known(r"demo\cur-1", "cursor-caches", Change::Removed, 40, 0),
            known(r"demo\cur-2", "cursor-caches", Change::Shrunk, 50, 20),
            known(r"demo\temp", "temp-old", Change::Removed, 10, 0),
        ];
        put(&f, diff(MIB, dirs, vec![], 0));
        let window = window(&f, 1120.0, 1000.0);
        let name = |rule| crate::ui::shared::item_words(lang, rule).unwrap().0;
        let n = |msg, n: &str| lang.fmt(msg, &[("n", n)]);
        let at = |msg, folder: &str, parent: &str| lang.fmt(msg, &[("folder", folder), ("parent", parent)]);
        let size = |mib: i64| fmt::signed(lang, mib * MIB);
        let playwright = crate::ui::list::several(lang, "playwright-browsers").unwrap();
        for label in [
            format!("{}, {}, {}, {}", name("pip-cache"), at(Msg::AppGrowthRuleIn, "Cache", "pip"), lang.t(Msg::AppGrowthGrown), size(900)),
            format!("{playwright}, {}, {}", n(Msg::AppGrowthNewFolders, "2"), size(500)),
            format!("{}, {}, {}", name("uv-cache"), at(Msg::AppGrowthRuleNewIn, "uv", "demo"), size(100)),
            format!("{}, {}, {}", name("vscode-caches"), n(Msg::AppGrowthRemovedFolders, "2"), size(-170)),
            format!("{}, {}, {}, {}", name("cursor-caches"), n(Msg::AppGrowthFolders, "2"), lang.t(Msg::AppGrowthShrunk), size(-70)),
            format!("{}, {}, {}", name("temp-old"), at(Msg::AppGrowthRuleRemovedFrom, "temp", "demo"), size(-10)),
        ] {
            assert!(window.find(&label).is_some(), "{label}: {:#?}", window.widgets);
        }
        // Outlined only where all of a row was removed.
        let outlined: Vec<bool> = bars(&window).iter().map(|b| b.1 == Color32::TRANSPARENT).collect();
        assert_eq!(outlined, [false, false, false, true, false, true]);
    }
}

#[test]
fn an_open_row_of_several_shows_each_folder_with_its_size_and_what_happened_to_it() {
    let dirs = vec![
        known("x", "vscode-caches", Change::Grown, 10, 60),
        known(r"x\in", "vscode-caches", Change::New, 0, 20),
        known("y", "vscode-caches", Change::New, 0, 40),
    ];
    let (f, mut window) = shown("growth-several", diff(MIB, dirs, vec![], 0), 1120.0, 900.0);
    assert!(!window.shows(r"C:\Users\demo\"));
    // Asked for by a path inside: the row that holds it opens.
    f.core.shared.lock().unwrap().growth.show = Some(r"C:\Users\demo\x\in".into());
    window.draw();
    window.draw();
    let top = |window: &Window, text: &str| window.widget(text).rect.top();
    let paths = [r"C:\Users\demo\x", r"C:\Users\demo\x\in", r"C:\Users\demo\y"];
    // The largest first, and what is inside one right under it.
    let tops = [top(&window, paths[0]), top(&window, paths[1]), top(&window, paths[2])];
    assert!(tops[0] < tops[1] && tops[1] < tops[2], "{tops:?}");
    let left = paths.map(|p| window.widget(p).rect.left());
    assert!(left[1] > left[0] + 8.0 && left[2] == left[0], "{left:?}");
    let inside = window.all(Lang::En.t(Msg::AppGrowthInside));
    assert!(inside.len() == 1 && inside[0].rect.top() > tops[1] && inside[0].rect.top() < tops[2], "{inside:?}");
    for said in [plus(50), plus(20), plus(40)] {
        assert!(window.find(&said).is_some(), "{said}: {:#?}", window.widgets);
    }
    assert_eq!(window.all(Lang::En.t(Msg::AppGrowthNew)).len(), 2);
    // None of them is the one to explain, and no two sizes are told of them.
    assert!(window.find(Lang::En.t(Msg::AppSpaceWhat)).is_none() && !window.shows("before"));
}

#[test]
fn the_folders_left_out_are_said_at_the_end() {
    let files = vec![file(r"a\more.bin", Change::Grown, 10, 210)];
    let (_f, window) = shown("growth-end", diff(MIB, four().dirs, files, 3), 1120.0, 900.0);
    let more = Lang::En.fmt(Msg::AppGrowthMore, &[("n", "3")]);
    assert!(window.widget(&more).rect.top() >= window.widget(Lang::En.t(Msg::AppGrowthFiles)).rect.bottom());
}

#[test]
fn a_small_window_has_no_bar_and_the_smallest_no_tile() {
    let tiles = |window: &Window| {
        window.shapes.iter().filter(|s| matches!(&s.shape, Shape::Rect(r) if r.rect.width() == r.rect.height() && r.rect.width() >= 28.0)).count()
    };
    for (width, height, with_tiles, with_bars) in [(1120.0, 1000.0, 4, 4), (640.0, 800.0, 4, 4), (640.0, 400.0, 1, 0), (427.0, 267.0, 0, 0)] {
        let (_f, window) = shown(&format!("growth-densities-{width}-{height}"), four(), width, height);
        let found = (tiles(&window), bars(&window).len());
        match (width, height) {
            (w, h) if w >= 900.0 && h >= 600.0 => assert_eq!(found, (with_tiles, with_bars)),
            (w, h) if w >= 480.0 && h >= 300.0 => assert!(found.0 >= 1 && found.1 == 0, "{width} {height}: {found:?}"),
            _ => assert_eq!(found, (0, 0), "{width} {height}"),
        }
    }
}

#[test]
fn rows_come_in_and_bars_grow_once_per_comparison_and_only_where_motion_is_allowed() {
    for (name, animations) in [("on", true), ("off", false)] {
        let f = Fixture::new(&format!("growth-motion-{name}"));
        f.core.platform.replace(Some(Settings { animations, contrast: None, software: false }));
        put(&f, four());
        f.core.set_view(View::Growth);
        let mut window = Window::new(&f, 1120.0, 720.0);
        let widest = |window: &Window| bars(window)[0].0.width();
        window.frame(Vec::new());
        window.frame(Vec::new());
        let first = widest(&window);
        window.draw();
        assert_eq!(first < widest(&window) - 1.0, animations, "{name}: {first} {}", widest(&window));
        assert_eq!(window.frames_until_still(), 1, "{name}");
        // A row opened later moves no bar.
        window.click(&row("fresh", Msg::AppGrowthNew, &plus(400)));
        assert!((widest(&window) - 160.0).abs() < 0.5, "{name}: {}", widest(&window));
        // Another comparison grows its own.
        put(&f, four());
        window.frame(Vec::new());
        window.frame(Vec::new());
        assert_eq!(widest(&window) < 159.0, animations, "{name}: {}", widest(&window));
    }
}

#[test]
fn two_rows_that_would_read_the_same_are_told_apart_by_a_longer_end_of_their_paths() {
    let at = |path: &str, change, old, new| {
        let mut d = dir("x", change, old, new);
        d.path = path.into();
        d
    };
    let dirs = vec![
        at(r"C:\demo\a\web\dist", Change::Grown, 1, 90),
        // Of the other group, and of another size.
        at(r"C:\demo\b\web\dist", Change::Shrunk, 60, 1),
        at(r"C:\web\out", Change::New, 0, 50),
        at(r"D:\web\out", Change::New, 0, 40),
        at(r"C:\demo\alone\web\log", Change::Grown, 1, 30),
    ];
    let twin = |path: &str| {
        let mut f = file("x", Change::New, 0, 20);
        f.path = path.into();
        f
    };
    let files = vec![twin(r"C:\demo\one\setup.bin"), twin(r"C:\demo\two\setup.bin"), twin(r"C:\demo\one\other.bin")];
    let f = Fixture::new("growth-twins");
    put(&f, diff(MIB, dirs, files, 0));
    let mut window = window(&f, 1120.0, 2000.0);
    window.click(Lang::En.t(Msg::AppGrowthFiles));
    window.draw();
    let within = |msg: Msg, parent: &str| Lang::En.fmt(msg, &[("parent", parent)]);
    for text in [
        within(Msg::AppGrowthInParent, r"a\web"),
        within(Msg::AppGrowthInParent, r"b\web"),
        within(Msg::AppGrowthNewIn, r"C:\web"),
        within(Msg::AppGrowthNewIn, r"D:\web"),
        r"one\setup.bin".to_string(),
        r"two\setup.bin".to_string(),
        // Without a twin, as before.
        within(Msg::AppGrowthInParent, "web"),
        "other.bin".to_string(),
    ] {
        painted(&window, &text);
    }
    let size = |mib: i64| fmt::signed(Lang::En, mib * MIB);
    let new = |name: &str| format!("{name}, {}, {}", Lang::En.t(Msg::AppGrowthNewFile), fmt::bytes(Lang::En, 20 * MIB as u64));
    for label in [
        row_in(Lang::En, "dist", r"a\web", Msg::AppGrowthGrown, &size(89)),
        row_in(Lang::En, "dist", r"b\web", Msg::AppGrowthShrunk, &size(-59)),
        row_in(Lang::En, "out", r"C:\web", Msg::AppGrowthNew, &size(50)),
        row_in(Lang::En, "out", r"D:\web", Msg::AppGrowthNew, &size(40)),
        row_in(Lang::En, "log", "web", Msg::AppGrowthGrown, &size(29)),
        new(r"one\setup.bin"),
        new(r"two\setup.bin"),
    ] {
        assert!(window.find(&label).is_some(), "{label}: {:#?}", window.widgets);
    }
}

#[test]
fn the_ring_of_an_open_row_does_not_meet_its_detail() {
    let mut wrong = Vec::new();
    for (width, height) in [(1120.0, 900.0), (640.0, 400.0), (320.0, 200.0)] {
        let (_f, mut window) = shown("growth-air", four(), width, height);
        let bigger = row("bigger", Msg::AppGrowthGrown, &plus(200));
        let id = window.tab_to_named(&bigger);
        window.key(egui::Key::Enter);
        window.draw();
        let head = window.rect_of(id);
        let focus = crate::ui::kit::Palette::dark().focus;
        let ring = window.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.stroke.width == 2.0 && r.stroke.color == focus => Some(r.rect),
            _ => None,
        });
        let ring = ring.unwrap_or_else(|| panic!("{width}: no ring"));
        let first = window.widgets.iter().filter(|w| w.role == eframe::egui::accesskit::Role::Label && w.rect.top() >= head.bottom() - 0.5);
        let first = first.min_by(|a, b| a.rect.top().total_cmp(&b.rect.top())).expect("a line of the detail");
        if ring.intersects(first.rect) {
            wrong.push(format!("{width}: ring {ring:?} meets {:?} {:?}", first.text, first.rect));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
