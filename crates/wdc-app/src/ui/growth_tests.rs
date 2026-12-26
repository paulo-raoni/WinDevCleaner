//! "What grew?": real sentences in both languages, the groups and their rows, columns that line
//! up, and what a finished scan brings to the screen.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Rect, Shape};
use serde_json::json;
use wdc_core::diff::{Change, Diff, DiffError, DiffOptions, DirChange, FileChange, Side};
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use crate::core::growth::{listed, Listed};
use crate::core::View;
use crate::platform::{Settings, SystemColors};
use crate::testing::{hostile, shows_and_never_obeys, until, Fixture, Window};
use crate::ui::kit::Palette;

const MIB: i64 = 1 << 20;
const SIZES: [(f32, f32); 5] = [(1120.0, 720.0), (900.0, 600.0), (640.0, 400.0), (427.0, 267.0), (320.0, 200.0)];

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
    s.growth.diff = Some(Ok(Arc::new(d)));
}

fn window(f: &Fixture, width: f32, height: f32) -> Window {
    f.core.set_view(View::Growth);
    let mut window = Window::new(f, width, height);
    window.draw();
    window
}

fn shown(name: &str, d: Diff, width: f32, height: f32) -> (Fixture, Window) {
    let f = Fixture::new(name);
    put(&f, d);
    let window = window(&f, width, height);
    (f, window)
}

/// A row's accessible name.
fn row(name: &str, what: Msg, size: &str) -> String {
    format!("{name}, {}, {size}", Lang::En.t(what))
}

fn plus(mib: i64) -> String {
    format!("+{}", fmt::bytes((mib * MIB) as u64))
}

fn minus(mib: i64) -> String {
    format!("\u{2212}{}", fmt::bytes((mib * MIB) as u64))
}

fn painted(window: &Window, text: &str) -> Rect {
    window.painted.iter().find(|p| p.text == text).unwrap_or_else(|| panic!("no {text}: {:#?}", window.painted)).ink
}

/// The rows' names, top to bottom.
fn rows(window: &Window) -> Vec<String> {
    let mut rows: Vec<_> = window.widgets.iter().filter(|w| w.role == egui::accesskit::Role::Button && w.text.matches(", ").count() == 2).collect();
    rows.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
    rows.iter().map(|w| w.text.split(',').next().unwrap().to_string()).collect()
}

/// The bars: every rounded rectangle 12 high, filled or outlined, that is not a track.
fn bars(window: &Window) -> Vec<(Rect, Color32, Color32)> {
    let mut found: Vec<_> = window
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Rect(r) if (r.rect.height() - 12.0).abs() < 0.1 => Some((r.rect, r.fill, r.stroke.color)),
            _ => None,
        })
        .filter(|b| b.1 != Palette::dark().track && b.1 != Color32::BLACK)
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
fn the_changes_are_in_columns_and_the_date_is_told() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let (_f, window) = shown(&format!("growth-columns-{width}"), four(), width, height);
        let names = ["fresh", "bigger", "smaller", "gone"].map(|n| painted(&window, n).left());
        let sizes = [plus(400), plus(200), minus(100), minus(50)].map(|s| painted(&window, &s).right());
        for i in 1..4 {
            assert!((names[i] - names[0]).abs() <= 1.0, "{names:?}");
            assert!((sizes[i] - sizes[0]).abs() <= 1.0, "{sizes:?}");
        }
        assert!(window.shows("2030-01-01 03:04 UTC"));
        assert!(window.shows("fresh grew the most."));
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
    let window = window_of(&f);
    assert!(window.shows(Lang::En.t(Msg::AppGrowthTitleError)));
    shows_and_never_obeys(&window, &["error"]);
}

fn window_of(f: &Fixture) -> Window {
    window(f, 1120.0, 720.0)
}

#[test]
fn the_title_says_the_total_at_the_edges_of_the_smallest_change_shown() {
    let least = DiffOptions::default().min_bytes as i64;
    for lang in [Lang::En, Lang::PtBr] {
        let size = fmt::bytes(least as u64);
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
            let nothing = lang.fmt(Msg::AppGrowthNothing, &[("min", &fmt::bytes(8 * least as u64))]);
            assert!(window.find(&nothing).is_some(), "{:#?}", window.widgets);
        }
    }
}

#[test]
fn without_a_comparison_the_title_says_why_and_the_button_scans() {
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
        let window = window_of(&f);
        assert!(window.find(Lang::En.t(title)).is_some(), "{:#?}", window.widgets);
        assert!(window.find(Lang::En.t(Msg::AppGrowthNone)).is_some());
        assert_eq!(window.shows("demonstration: cannot read"), title == Msg::AppGrowthTitleError);
        assert!(!window.widget(Lang::En.t(Msg::AppScan)).disabled);
    }
    let f = Fixture::new("growth-none-scan");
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
    window.click("3 more");
    window.draw();
    assert_eq!(rows(&window), first);
    // A group with nothing is not headed.
    let (_f, window) = shown("growth-one-group", diff(-MIB, vec![dir("down", Change::Shrunk, 9, 1)], vec![], 0), 640.0, 400.0);
    assert!(window.find(Lang::En.t(Msg::AppGrowthUp)).is_none() && window.find(Lang::En.t(Msg::AppGrowthDown)).is_some());
}

#[test]
fn the_large_files_are_closed_at_first_and_a_new_one_says_its_size_alone() {
    let files = vec![file(r"a\new.bin", Change::New, 0, 700), file(r"a\more.bin", Change::Grown, 10, 210)];
    let (_f, mut window) = shown("growth-files", diff(MIB, four().dirs, files, 0), 1120.0, 900.0);
    assert!(!window.shows("new.bin"));
    window.click(Lang::En.t(Msg::AppGrowthFiles));
    window.draw();
    let new = row("new.bin", Msg::AppGrowthNewFile, &fmt::bytes(700 * MIB as u64));
    assert!(window.find(&new).is_some(), "{:#?}", window.widgets);
    assert!(window.find(&row("more.bin", Msg::AppGrowthGrown, &plus(200))).is_some());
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
    for tag in [Msg::AppGrowthNew, Msg::AppGrowthRemoved] {
        assert!(window.painted.iter().any(|p| p.text == Lang::En.t(tag)), "{tag:?}");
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
    let before = Lang::En.fmt(Msg::AppGrowthBeforeNow, &[("old", &fmt::bytes(100 * MIB as u64)), ("new", &fmt::bytes(300 * MIB as u64))]);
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
    let grew: Vec<_> = got.grew.iter().map(|i| (i.path.is_none(), i.delta / MIB)).collect();
    // One row: the folder that holds another of them counts it.
    assert_eq!(grew, [(true, 1030), (false, 200), (false, 5)]);
    assert_eq!(got.files.len(), 1);

    put(&f, d);
    let mut window = window(&f, 1120.0, 900.0);
    let joined = row(Lang::En.t(Msg::AppGrowthQuarantine), Msg::AppGrowthGrown, &plus(1030));
    assert!(window.shows("bigger grew the most."), "{:#?}", window.widgets);
    assert!(!window.painted.iter().any(|p| p.text == Lang::En.t(Msg::AppGrowthNew)));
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
            for state in ["none", "changes", "detail", "files"] {
                let said = format!("{width} {lang:?} {state}");
                let f = Fixture::new(&format!("growth-size-{width}-{}-{state}", lang.tag()));
                *f.core.lang.lock().unwrap() = lang;
                if state != "none" {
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
