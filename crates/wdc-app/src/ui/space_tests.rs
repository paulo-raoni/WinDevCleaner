//! "Where is my space?": the ring, the list, the scan as it advances and moving in and out.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui::{self, pos2, vec2, Color32, Key};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::Entry;
use wdc_core::rules::Class;
use wdc_core::scan::{DirNode, Progress, RootReport, ScanReport, Totals, NO_PARENT};

use crate::core::space::{Disk, EntryKind, Item, Level, Reading, Show};
use crate::core::{Loaded, ScanBy, ScanProgress, View};
use crate::frame_tests::{scanning, start_scan};
use crate::platform::Settings;
use crate::testing::{hostile, own_folders, scanned_only, shows_and_never_obeys, until, Fixture, Widget, Window};
use crate::ui::kit::disk::{self, Key as Part};
use crate::ui::kit::Palette;

const GB: u64 = 1 << 30;
const SIZES: [(f32, f32); 5] = [(1120.0, 720.0), (900.0, 600.0), (640.0, 400.0), (427.0, 267.0), (320.0, 200.0)];
/// What a test that needs motion, or the screen's own colours, puts in place of the machine's
/// settings: a machine may have animations off, a software renderer or high contrast.
const MOVING: Settings = Settings { animations: true, contrast: None, software: false };

fn dir(name: &str, parent: u32, bytes: u64) -> DirNode {
    DirNode { name: name.into(), parent, depth: 0, bytes, files: 1, own_bytes: 0, own_files: 0 }
}

fn root(path: &str, node: Option<u32>) -> RootReport {
    RootReport { path: path.into(), node, bytes_on_disk: 0, files: 0, is_link: false, error: None }
}

fn report(roots: Vec<RootReport>, dirs: Vec<DirNode>) -> ScanReport {
    let total = dirs.iter().filter(|d| d.parent == NO_PARENT).map(|d| d.bytes).sum();
    ScanReport {
        started_unix_ms: 1_000_000,
        duration_ms: 1500,
        roots,
        totals: Totals { bytes_on_disk: total, dirs: dirs.len() as u64, ..Default::default() },
        dirs,
        top_files: vec![],
        links: vec![],
        errors: vec![],
        excluded: vec![],
        cancelled: false,
        large_files: vec![],
    }
}

fn loaded(report: ScanReport) -> Loaded {
    let children = Arc::new(report.children_index());
    Loaded { report: Arc::new(report), children, real: Default::default() }
}

/// A profile of 100 GB: AppData (Local and Roaming), four folders and two small ones.
fn demo() -> ScanReport {
    let dirs = vec![
        dir(r"C:\Users\demo", NO_PARENT, 100 * GB),
        dir("AppData", 0, 60 * GB),
        dir("Local", 1, 40 * GB),
        dir("Roaming", 1, 20 * GB),
        dir("demo-projects", 0, 20 * GB),
        dir("demo-media", 0, 10 * GB),
        dir("demo-cache", 0, 6 * GB),
        dir("demo-logs", 0, 3 * GB),
        dir("demo-notes", 0, GB / 2),
        dir("demo-tiny", 0, GB / 4),
    ];
    report(vec![root(r"C:\Users\demo", Some(0))], dirs)
}

fn load(f: &Fixture, report: ScanReport) {
    let mut s = f.core.shared.lock().unwrap();
    s.space.loaded = Some(loaded(report));
}

fn held(bytes: u64) -> Entry {
    Entry {
        id: "demo".into(),
        plan_hash: "demo".into(),
        original: r"C:\demo-gone".into(),
        stored: r"C:\demo-quarantine\demo\q\1".into(),
        file_id: "1".into(),
        is_dir: true,
        rule_id: "vscode-caches".into(),
        class: Class::RegenerableCache,
        bytes_on_disk: bytes,
        expected_freed_bytes: bytes,
        moved_at: 0,
        explained: true,
    }
}

/// `n` folders of a running scan, of which the first `done` are read: one of 1000 and the rest
/// of one byte each.
fn running_scan(f: &Fixture, n: usize, done: usize) {
    {
        let mut s = f.core.shared.lock().unwrap();
        s.space.scanning = Some(ScanProgress { by: ScanBy::Human, target: "demo".into(), progress: Progress::default() });
        let folders = (0..n).map(|i| (format!("demo-{i:02}"), format!(r"C:\Users\demo\demo-{i:02}"))).collect();
        s.space.reading = Some(Reading::new(folders, true));
    }
    let mut total = 0;
    progress(f, "demo-00", 0);
    for i in 1..=done {
        total += if i == 1 { GB } else { GB / 1000 };
        progress(f, &format!("demo-{i:02}"), total);
    }
}

fn open(f: &Fixture, width: f32, height: f32) -> Window {
    f.core.set_view(View::Space);
    // Only what a test puts there: the screen's own reading of the disk is done first.
    let mut window = Window::new(f, width, height);
    window.draw();
    window
}

/// The demonstration scan on screen, with a volume and nothing held; with motion and without high
/// contrast, whatever the machine says.
fn shown(name: &str, width: f32, height: f32) -> (Fixture, Window) {
    let f = Fixture::new(name);
    f.core.platform.replace(Some(MOVING));
    load(&f, demo());
    let mut window = open(&f, width, height);
    disk(&f);
    window.draw();
    (f, window)
}

fn disk(f: &Fixture) {
    let mut s = f.core.shared.lock().unwrap();
    s.space.disk = Some(Disk { volume: r"C:\".into(), free: Some(52 * GB) });
}

fn row(name: &str, bytes: u64, percent: &str) -> String {
    format!("{name}, {}, {percent}", fmt::bytes(Lang::En, bytes))
}

fn starting<'a>(window: &'a Window, start: &str) -> Vec<&'a Widget> {
    window.widgets.iter().filter(|w| w.text.starts_with(start)).collect()
}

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
        assert!(window.shows("demo-folder-with-a-very-long-name-"), "{:#?}", window.widgets);
        let wide: Vec<_> = window.widgets.iter().filter(|w| w.rect.right() > width + 0.5).collect();
        assert!(wide.is_empty(), "{width}: {wide:?}");
    }
}

#[test]
fn a_folder_name_from_outside_is_shown_and_never_obeyed() {
    let f = Fixture::new("space-hostile");
    let mut bad = root(&hostile("root"), None);
    bad.error = Some(hostile("error"));
    // Two folders that could be read, so that the top lists them by name.
    let dirs = vec![dir(&hostile("top"), NO_PARENT, 10), dir(&hostile("child"), 0, 10), dir("demo-other", NO_PARENT, 1)];
    load(&f, report(vec![root("demo", Some(0)), root("demo-other", Some(2)), bad], dirs));
    let mut window = open(&f, 1120.0, 720.0);
    window.click(Lang::En.t(Msg::AppSpaceAbout));
    window.draw();
    shows_and_never_obeys(&window, &["top", "root", "error"]);
    // The row, not the title that names the folder too.
    let top = starting(&window, "demo-top").into_iter().find(|w| w.role == egui::accesskit::Role::Button).expect("its row").text.clone();
    window.click(&top);
    window.draw();
    shows_and_never_obeys(&window, &["top", "child"]);
    // Where a running scan is.
    start_scan(&f);
    f.core.shared.lock().unwrap().space.scanning.as_mut().unwrap().progress.current = hostile("current");
    window.frame(Vec::new());
    window.frame(Vec::new());
    shows_and_never_obeys(&window, &["current"]);
}

/// The fills of the small squares, top to bottom, and the colours of the ring's parts.
fn chips(window: &Window) -> Vec<Color32> {
    let mut found: Vec<(f32, Color32)> = window
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Rect(r) if (r.rect.width() - 16.0).abs() < 0.5 && (r.rect.height() - 16.0).abs() < 0.5 => {
                Some((r.rect.top(), if r.fill == Color32::TRANSPARENT { r.stroke.color } else { r.fill }))
            }
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|c| c.1).collect()
}

fn filled(window: &Window, colour: Color32) -> usize {
    window.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Mesh(m) if m.vertices.iter().all(|v| v.color == colour))).count()
}

#[test]
fn every_entry_is_in_one_part_and_has_its_colour() {
    let (_f, window) = shown("space-colours", 1120.0, 720.0);
    let p = Palette::dark();
    // 5 parts of their own, then the two under a hundredth and the one that does not fit.
    let chips = chips(&window);
    assert_eq!(chips.len(), 6, "{chips:?}");
    assert_eq!(chips, p.segments.to_vec(), "rows are not in the parts' colours");
    for (i, colour) in p.segments.iter().enumerate() {
        let same = p.segments.iter().filter(|c| *c == colour).count();
        assert_eq!(filled(&window, *colour), same, "part {i} of the ring");
    }
    let names: Vec<_> = window.widgets.iter().filter(|w| w.text.ends_with(" of 6")).collect();
    assert_eq!(names.len(), 6, "{:#?}", window.widgets);
    assert!(names.iter().any(|w| w.text.starts_with("3 other items, ")), "{names:?}");
}

#[test]
fn every_title_says_what_the_figures_say() {
    let folder = |name: &str, bytes| Item { node: Some(0), name: name.into(), bytes, kind: EntryKind::Folder };
    let files = |bytes| Item { node: None, name: String::new(), bytes, kind: EntryKind::Files };
    let level = |entries: Vec<Item>| Level { bytes: entries.iter().map(|e| e.bytes).sum(), entries, doubled: false };
    let cases: [(Level, &str, &str); 10] = [
        (level(vec![folder("A", 51), folder("B", 49)]), "A takes more than half", "A ocupa mais da metade"),
        // Exactly half is not more than half: the two together are.
        (level(vec![folder("A", 50), folder("B", 30), folder("C", 20)]), "A and B take more than half", "A e B ocupam mais da metade"),
        (level(vec![folder("A", 30), folder("B", 20), folder("C", 25), folder("D", 25)]), "Your space is in several folders", "O espaço está em várias pastas"),
        (level(vec![files(51), folder("B", 49)]), "Loose files take more than half", "Arquivos soltos ocupam mais da metade"),
        (level(vec![files(40), folder("B", 30), folder("C", 30)]), "B and loose files take more than half", "B e arquivos soltos ocupam mais da metade"),
        (level(vec![folder("A", 40), files(30), folder("C", 30)]), "A and loose files take more than half", "A e arquivos soltos ocupam mais da metade"),
        (level(vec![folder("A", 7)]), "Everything read is in A", "Tudo o que foi lido está em A"),
        (level(vec![files(7)]), "Loose files take more than half", "Arquivos soltos ocupam mais da metade"),
        (level(vec![]), "Nothing was found to measure", "Nada foi encontrado para medir"),
        (Level { doubled: true, ..level(vec![folder("A", 1)]) }, "Folders inside one another were read", "Foram lidas pastas dentro de outras"),
    ];
    for (level, en, pt) in &cases {
        assert_eq!(super::title(Lang::En, level, false), *en);
        assert_eq!(super::title(Lang::PtBr, level, false), *pt);
        assert_eq!(super::title(Lang::En, level, true), "The scan stopped before the end");
        assert_eq!(super::title(Lang::PtBr, level, true), "A análise parou antes do fim");
    }
    assert_eq!(super::percent(1, 1000), "<1%");
    assert_eq!(super::percent(1000, 1000), "100%");
}

#[test]
fn what_was_not_read_is_said_without_a_click() {
    let f = Fixture::new("space-unread");
    let mut r = demo();
    let mut link = root(r"D:\demo-link", None);
    link.is_link = true;
    r.roots.push(link);
    r.excluded = vec![r"C:\Users\demo\Documents".into()];
    r.cancelled = true;
    load(&f, r.clone());
    let mut window = open(&f, 1120.0, 720.0);
    assert!(window.shows("The scan stopped before the end"));
    let size = fmt::bytes(Lang::En, 100 * GB);
    assert!(window.shows(&format!("{size} read until then. One folder could not be read.")), "{:#?}", window.widgets);
    r.cancelled = false;
    load(&f, r);
    window.draw();
    assert!(window.shows(&format!("{size} read, without your personal folders. One folder could not be read.")), "{:#?}", window.widgets);
    window.click(Lang::En.t(Msg::AppSpaceAbout));
    window.draw();
    assert!(window.shows(r"Documents") && window.shows("It is a link, and links are not followed."), "{:#?}", window.widgets);
}

fn progress(f: &Fixture, current: &str, bytes: u64) {
    f.core.scan_progress(&Progress { dirs: 1, files: 1, bytes_on_disk: bytes, current: format!(r"C:\Users\demo\{current}") });
}

#[test]
fn a_running_scan_shows_what_is_done_what_is_read_and_what_waits() {
    let f = Fixture::new("space-running");
    load(&f, demo());
    let names = ["demo-a", "demo-b", "demo-c", "demo-d", "demo-e", "demo-f"];
    {
        let mut s = f.core.shared.lock().unwrap();
        s.space.scanning = Some(ScanProgress { by: ScanBy::Human, target: "demo".into(), progress: Progress::default() });
        let folders = names.iter().map(|n| (n.to_string(), format!(r"C:\Users\demo\{n}"))).collect();
        s.space.reading = Some(Reading::new(folders, true));
    }
    progress(&f, "demo-a", 0);
    progress(&f, "demo-b", 4 * GB);
    progress(&f, "demo-c", 5 * GB);
    let mut window = open_running(&f);
    let lang = Lang::En;
    assert!(window.shows("2 of 6 folders. Nothing changes on your disk."), "{:#?}", window.widgets);
    for (name, bytes) in [("demo-a", 4 * GB), ("demo-b", GB)] {
        let said = lang.fmt(Msg::AppSpaceAboutSize, &[("name", name), ("size", &fmt::bytes(lang, bytes))]);
        assert!(window.find(&said).is_some(), "{said}: {:#?}", window.widgets);
    }
    assert!(window.find("demo-c, reading").is_some());
    // What waits is counted, and none of it is named.
    for name in ["demo-d", "demo-e", "demo-f"] {
        assert!(starting(&window, name).is_empty(), "{name}: {:#?}", window.widgets);
    }
    assert!(window.shows("3 still to read"), "{:#?}", window.widgets);
    let shares: Vec<_> = window.widgets.iter().filter(|w| w.text.contains('%')).collect();
    assert!(shares.is_empty() && !window.painted.iter().any(|p| p.text.contains('%')), "no share of a scan not ended: {shares:?}");
    assert!(!window.shows("AppData"), "an older result is not shown");
    assert!(window.find(Lang::En.t(Msg::AppSpaceSee)).is_none());
    // The finished scan replaces all of it.
    f.core.shared.lock().unwrap().space.scanning = None;
    window.draw();
    assert!(window.shows("AppData takes more than half") && !window.shows("demo-c, reading"), "{:#?}", window.widgets);
}

fn open_running(f: &Fixture) -> Window {
    f.core.set_view(View::Space);
    let mut window = Window::new(f, 1120.0, 720.0);
    for _ in 0..4 {
        window.frame(Vec::new());
    }
    window
}

fn heading(window: &Window, text: &str) -> bool {
    window.headings().iter().any(|h| h == text)
}

fn named(window: &Window, start: &str) -> String {
    starting(window, start).first().unwrap_or_else(|| panic!("no {start}: {:#?}", window.widgets)).text.clone()
}

fn title(window: &Window, text: &str) -> bool {
    window.find(text).is_some()
}

/// The node of the ring's part whose name starts so.
fn part(window: &Window, name: &str) -> Widget {
    let found = window.widgets.iter().find(|w| w.text.starts_with(name) && w.text.ends_with(" of 6"));
    found.unwrap_or_else(|| panic!("no part {name}: {:#?}", window.widgets)).clone()
}

#[test]
fn the_ring_is_one_tab_stop_moved_with_the_arrows_and_enter_opens() {
    let (_f, mut window) = shown("space-ring-keys", 1120.0, 720.0);
    let parts: Vec<egui::Id> = (0..6).map(|i| disk::part_id(super::ring_id(), i)).collect();
    let mut stops = Vec::new();
    for _ in 0..40 {
        window.key(Key::Tab);
        stops.extend(window.focused().filter(|id| parts.contains(id)));
        if !stops.is_empty() {
            break;
        }
    }
    assert_eq!(stops, [parts[0]], "Tab reaches the current part alone");
    window.key(Key::Tab);
    assert!(!window.focused().is_some_and(|id| parts.contains(&id)), "one stop, not six");
    let mut back = 0;
    while window.focused() != Some(parts[0]) && back < 60 {
        window.frame(vec![egui::Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::SHIFT }]);
        window.draw();
        back += 1;
    }
    window.key(Key::ArrowRight);
    assert_eq!(window.focused(), Some(parts[1]));
    window.key(Key::ArrowLeft);
    window.key(Key::ArrowUp);
    assert_eq!(window.focused(), Some(parts[5]), "it goes round");
    window.key(Key::ArrowDown);
    assert_eq!(window.focused(), Some(parts[0]));
    window.key(Key::Enter);
    assert!(heading(&window, "AppData"), "{:#?}", window.widgets);
    let back = window.widget(&Lang::En.fmt(Msg::AppSpaceBackTo, &[("name", "demo")])).rect;
    assert!(window.focused().is_some_and(|id| back.contains_rect(window.rect_of(id))), "the back button has the focus");
}

#[test]
fn a_part_answers_assistive_technology_and_the_pointer_but_the_hole_does_not() {
    let (_f, mut window) = shown("space-ring-pointer", 1120.0, 720.0);
    let app_data = format!("{}, 1 of 6", row("AppData", 60 * GB, "60%"));
    assert_eq!(part(&window, "AppData").text, app_data);
    // The middle of the ring, and then of the first part: a third of a turn from the top.
    let ring = window.widget(&Lang::En.fmt(Msg::AppSpaceRingName, &[("centre", &fmt::bytes(Lang::En, 52 * GB)), ("under", "free on C:")])).rect;
    window.click_at(ring.center());
    window.draw();
    assert!(!heading(&window, "AppData"), "the hole opens nothing");
    let r = disk::radii(ring.width());
    let radius = (r.inner + r.outer) / 2.0;
    let angle = 0.6 * std::f32::consts::PI;
    window.click_at(ring.center() + radius * vec2(angle.sin(), -angle.cos()));
    window.draw();
    assert!(heading(&window, "AppData"), "{:#?}", window.widgets);
    // The Click action of assistive technology on a part's node.
    window.key(Key::Escape);
    assert!(title(&window, "AppData takes more than half"));
    let request = egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node: disk::part_id(super::ring_id(), 1).accesskit_id(),
        data: None,
    };
    window.frame(vec![egui::Event::AccessKitActionRequest(request)]);
    window.draw();
    assert!(heading(&window, "demo-projects"), "{:#?}", window.widgets);
}

#[test]
fn the_quarantine_has_its_arc_and_its_name() {
    let (f, mut window) = shown("space-held", 1120.0, 720.0);
    let p = Palette::dark();
    assert_eq!(filled(&window, p.amber_fill), 0);
    f.core.shared.lock().unwrap().space.held = vec![held(5 * GB)];
    window.draw();
    assert_eq!(filled(&window, p.amber_fill), 1);
    assert!(window.find(&Lang::En.fmt(Msg::AppSpaceHeldName, &[("size", &fmt::bytes(Lang::En, 5 * GB))])).is_some(), "{:#?}", window.widgets);
    assert!(window.shows(&format!("In amber, the quarantine: {}", fmt::bytes(Lang::En, 5 * GB))), "{:#?}", window.widgets);
}

#[test]
fn the_rings_caption_never_parts_a_size_from_its_unit() {
    let lang = Lang::PtBr;
    let f = Fixture::new("space-amber-whole");
    *f.core.lang.lock().unwrap() = lang;
    load(&f, demo());
    let mut window = open(&f, 1120.0, 720.0);
    disk(&f);
    let mut parted = Vec::new();
    for bytes in [3 * GB + GB * 2 / 5, 33 * GB + GB * 2 / 5, 333 * GB + GB * 2 / 5] {
        f.core.shared.lock().unwrap().space.held = vec![held(bytes)];
        window.draw();
        let line = lang.fmt(Msg::AppSpaceAmber, &[("size", &fmt::bytes(lang, bytes))]);
        assert!(window.find(&line).is_some(), "{:#?}", window.widgets);
        parted.extend(window.parted_sizes());
    }
    assert!(parted.is_empty(), "{parted:?}");
}

#[test]
fn folders_open_and_close_and_the_focus_follows() {
    let (f, mut window) = shown("space-drill", 1120.0, 720.0);
    let app_data = row("AppData", 60 * GB, "60%");
    let at = window.widget(&app_data).rect.center();
    let folder = window.tab_to(at);
    window.key(Key::Enter);
    let back = window.widget(&Lang::En.fmt(Msg::AppSpaceBackTo, &[("name", "demo")])).rect;
    assert!(window.focused().is_some_and(|id| back.contains_rect(window.rect_of(id))), "the back button has the focus");
    assert!(heading(&window, "AppData"));
    // Where it is stands behind its fold.
    assert!(!window.shows(r"C:\Users\demo"));
    window.click("Where it is");
    window.draw();
    assert!(window.shows(r"C:\Users\demo"), "{:#?}", window.widgets);
    // One level more, and Back goes to the parent.
    window.click(&row("Local", 40 * GB, "67%"));
    window.draw();
    assert!(heading(&window, "Local"), "{:#?}", window.widgets);
    window.click(&Lang::En.fmt(Msg::AppSpaceBackTo, &[("name", "AppData")]));
    window.draw();
    assert!(heading(&window, "AppData"));
    // "Where it is" is closed again by a new scan, which shows its top.
    window.click("Where it is");
    window.draw();
    assert_eq!(window.widget("Where it is").expanded, Some(true));
    window.click(&row("Local", 40 * GB, "67%"));
    window.draw();
    assert_eq!(window.widget("Where it is").expanded, Some(false), "closed on the next folder");
    window.click(&Lang::En.fmt(Msg::AppSpaceBackTo, &[("name", "AppData")]));
    window.draw();
    // Back by the keyboard: the focus returns to the row left.
    let back = window.widget(&Lang::En.fmt(Msg::AppSpaceBackTo, &[("name", "demo")])).rect.center();
    window.tab_to(back);
    window.key(Key::Enter);
    assert_eq!(window.focused(), Some(folder), "{:#?}", window.widgets);
    // The agent looks at a folder; the view follows, and a new scan starts at the top.
    {
        let mut s = f.core.shared.lock().unwrap();
        s.space.focus = Some(2);
        s.space.focus_seq += 1;
    }
    window.draw();
    assert!(heading(&window, "Local"), "{:#?}", window.widgets);
    load(&f, demo());
    window.draw();
    assert!(title(&window, "AppData takes more than half"));
}

#[test]
fn what_is_this_folder_asks_about_its_path() {
    let (f, mut window) = shown("space-explain", 1120.0, 720.0);
    f.core.shared.lock().unwrap().space.show = Some(Show { at: Some(1), others: false, about: false });
    window.draw();
    window.click(Lang::En.t(Msg::AppSpaceWhat));
    until("the explanation", || f.core.shared.lock().unwrap().explain.explanation.is_some());
    let asked = f.core.shared.lock().unwrap().explain.explanation.clone().unwrap().path.clone();
    let report = demo();
    assert_eq!(asked.replace('\\', "/"), report.dir_path(1).replace('\\', "/"));
}

#[test]
fn a_rested_window_asks_for_no_frame() {
    let f = Fixture::new("space-still");
    // With motion: there is something to come to rest from.
    f.core.platform.replace(Some(MOVING));
    let mut window = open(&f, 1120.0, 720.0);
    assert_eq!(window.frames_until_still(), 1, "first run");
    load(&f, demo());
    window.draw();
    assert_eq!(window.frames_until_still(), 1, "at the top");
    window.click(&named(&window, "AppData, "));
    window.draw();
    assert_eq!(window.frames_until_still(), 1, "drilled");
    window.tab_to(window.widget(&row("Local", 40 * GB, "67%")).rect.center());
    window.draw();
    assert_eq!(window.frames_until_still(), 1, "a row with the focus");
}

#[test]
fn what_stands_one_under_another_is_aligned() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let (_f, window) = shown(&format!("space-align-{width}"), width, height);
        let painted = |text: &str| window.painted.iter().find(|p| p.text == text).unwrap_or_else(|| panic!("no {text}")).ink;
        let names = ["AppData", "demo-projects", "demo-media"].map(painted);
        let sizes = [60 * GB, 20 * GB, 10 * GB].map(|b| painted(&fmt::bytes(Lang::En, b)));
        for i in 1..3 {
            assert!((names[i].left() - names[0].left()).abs() <= 1.0, "{width}: {names:?}");
            assert!((sizes[i].right() - sizes[0].right()).abs() <= 1.0, "{width}: {sizes:?}");
        }
        let left = window.widget("AppData takes more than half").rect.left();
        let lead = named(&window, &format!("{} read", fmt::bytes(Lang::En, 100 * GB)));
        let button = window.widget(Lang::En.t(Msg::AppSpaceSee)).rect;
        assert!((window.widget(&lead).rect.left() - left).abs() <= 1.0 && (button.left() - left).abs() <= 1.0, "{width}");
        // The chip stands on the same edge.
        let chip = window.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.fill == Palette::dark().segments[0] && r.rect.width() <= 16.5 => Some(r.rect.left()),
            _ => None,
        });
        assert!((chip.expect("a chip") - left).abs() <= 1.0, "{width}: {chip:?} {left}");
    }
}

#[test]
fn every_size_keeps_the_screen_within_reach() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            for state in ["first", "scanning", "loaded", "drilled", "root-error"] {
                let said = format!("{width} {lang:?} {state}");
                let f = Fixture::new(&format!("space-size-{width}-{}-{state}", lang.tag()));
                *f.core.lang.lock().unwrap() = lang;
                let mut bad = root(r"D:\demo-folder-with-a-rather-long-name-that-goes-on-and-on", None);
                bad.error = Some("demonstration: access is denied".into());
                let mut r = demo();
                if state == "root-error" {
                    r.roots.push(bad);
                }
                match state {
                    "first" => {}
                    "scanning" => start_scan(&f),
                    _ => load(&f, r),
                }
                if state == "drilled" {
                    f.core.shared.lock().unwrap().space.show = Some(Show { at: Some(1), others: false, about: false });
                }
                f.core.set_view(View::Space);
                let mut window = Window::new(&f, width, height);
                for _ in 0..6 {
                    window.frame(Vec::new());
                }
                let beyond: Vec<_> = window.widgets.iter().filter(|w| w.rect.right() > width + 0.5 || w.rect.left() < -0.5).collect();
                assert!(beyond.is_empty(), "{said}: {beyond:?}");
                let cut: Vec<_> = window
                    .painted
                    .iter()
                    .filter(|p| p.ink.is_positive() && p.clip.intersects(p.ink) && p.ink.right() > p.clip.right().min(width) + 1.0)
                    .collect();
                assert!(cut.is_empty(), "{said}: {cut:?}");
                let button = match state {
                    "first" => Msg::AppScan,
                    "drilled" => Msg::AppSpaceWhat,
                    "scanning" => continue,
                    _ => Msg::AppSpaceSee,
                };
                // Reachable: on screen, at once or after scrolling to the end.
                for _ in 0..40 {
                    let at = pos2(width / 2.0, height / 2.0);
                    window.frame(vec![
                        egui::Event::PointerMoved(at),
                        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -200.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Default::default() },
                    ]);
                    window.frame(Vec::new());
                }
                let found = window.widget(lang.t(button)).rect;
                assert!(found.top() >= 0.0 && found.bottom() <= height + 0.5, "{said}: {found:?}");
            }
        }
    }
}

#[test]
fn high_contrast_outlines_what_colour_fills_and_uses_the_systems_colours() {
    let system = crate::platform::SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
        highlight_text: Color32::BLACK,
        hotlight: Color32::YELLOW,
        gray_text: Color32::GREEN,
    };
    let f = Fixture::new("space-contrast");
    f.core.platform.replace(Some(crate::platform::Settings { animations: false, contrast: Some(system), software: false }));
    load(&f, demo());
    let mut window = open(&f, 1120.0, 720.0);
    f.core.shared.lock().unwrap().space.held = vec![held(5 * GB)];
    window.draw();
    assert_eq!(chips(&window), vec![system.window_text; 6]);
    let outlined = |colour: Color32| {
        window.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Path(p) if matches!(p.stroke.color, egui::epaint::ColorMode::Solid(c) if c == colour))).count()
    };
    assert_eq!(outlined(system.highlight), 1, "the held arc");
    let bars = window.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.rect.height() == 8.0 && r.stroke.color == system.window_text && r.fill == Color32::TRANSPARENT)).count();
    assert_eq!(bars, 6);
    let own = [system.window, system.window_text, system.highlight, system.highlight_text, system.hotlight, Color32::TRANSPARENT];
    // Between the strip and the navigation.
    let content = egui::Rect::from_min_max(pos2(0.0, 50.0), pos2(1120.0, 640.0));
    for s in window.shapes.iter().filter(|s| content.contains_rect(s.shape.visual_bounding_rect())) {
        if let egui::Shape::Rect(r) = &s.shape {
            assert!(own.contains(&r.fill), "{r:?}");
        }
        if let egui::Shape::Mesh(m) = &s.shape {
            // Glyphs are meshes of the font's texture.
            if m.texture_id == egui::TextureId::default() && m.vertices.iter().all(|v| v.uv == egui::epaint::WHITE_UV) {
                assert!(m.vertices.iter().all(|v| own.contains(&v.color)), "{:?}", m.vertices[0]);
            }
        }
    }
}

#[test]
fn the_first_run_scans_and_the_plan_button_drafts_once() {
    let Some(own) = own_folders("space-buttons") else { return };
    let f = Fixture::at(own);
    let mut window = open(&f, 1120.0, 720.0);
    assert!(window.shows("See where your space is"));
    window.click(Lang::En.t(Msg::AppScan));
    until("the scan", || {
        let s = f.core.shared.lock().unwrap();
        s.space.loaded.is_some() && s.space.scanning.is_none()
    });
    scanned_only(&f);
    load(&f, demo());
    f.core.set_view(View::Space);
    window.draw();
    window.click(Lang::En.t(Msg::AppSpaceSee));
    assert!(f.core.shared.lock().unwrap().view == View::Plan);
    until("the draft", || {
        let s = f.core.shared.lock().unwrap();
        s.plan.drafting == 0 && s.plan.draft.is_some()
    });
    let first = f.core.shared.lock().unwrap().plan.draft.clone();
    f.core.set_view(View::Space);
    window.draw();
    window.click(Lang::En.t(Msg::AppSpaceSee));
    let s = f.core.shared.lock().unwrap();
    assert_eq!(s.plan.drafting, 0, "a draft is there already");
    assert!(matches!((&first, &s.plan.draft), (Some(Ok(a)), Some(Ok(b))) if Arc::ptr_eq(a, b)));
}

#[test]
fn opening_the_screen_asks_what_left_after_the_scan() {
    let f = Fixture::new("space-refresh");
    let mut r = demo();
    r.started_unix_ms = 1_000_000;
    load(&f, r);
    let mut gone = held(GB);
    gone.original = f.base.join("demo-gone").to_string_lossy().into_owned();
    gone.moved_at = 2_000;
    wdc_core::quarantine::record(&f.data, &[gone.clone()]).unwrap();
    // The person opens the screen from another one.
    f.core.set_view(View::Growth);
    let _window = open(&f, 1120.0, 720.0);
    let s = f.core.shared.lock().unwrap();
    assert_eq!((s.space.held.clone(), s.space.left.clone()), (vec![gone.clone()], vec![gone]));
}

/// The angle that the fills of the unread share cover, in turns.
fn unread_painted(window: &Window, track: Color32, ring: egui::Rect) -> f32 {
    let (c, radii) = (ring.center(), disk::radii(ring.width()));
    let mut turn = 0.0;
    for s in &window.shapes {
        let egui::Shape::Mesh(m) = &s.shape else { continue };
        let outer = |v: &egui::epaint::Vertex| (v.pos - c).length() > radii.inner - 2.0;
        if m.texture_id != egui::TextureId::default() || !m.vertices.iter().all(|v| v.color == track && outer(v)) {
            continue;
        }
        // The outer points are every other one.
        let angles: Vec<f32> = m.vertices.iter().step_by(2).map(|v| (v.pos.x - c.x).atan2(c.y - v.pos.y)).collect();
        turn += angles.windows(2).map(|w| (w[1] - w[0]).rem_euclid(std::f32::consts::TAU)).sum::<f32>() / std::f32::consts::TAU;
    }
    turn
}

#[test]
fn the_ring_of_a_running_scan_leaves_the_unread_share_empty() {
    let f = Fixture::new("space-unread-share");
    // Its colours are looked for.
    f.core.platform.replace(Some(MOVING));
    running_scan(&f, 60, 40);
    let window = open_running(&f);
    let ring = window.widgets.iter().find(|w| w.text.starts_with("Ring of the folders read")).expect("the ring").rect;
    let turn = unread_painted(&window, Palette::dark().track, ring);
    // The gap beside it is not painted.
    assert!((turn - 20.0 / 60.0).abs() < 0.01, "{turn}");
}

#[test]
fn small_read_folders_are_one_part_and_the_unread_share_is_right() {
    let turn = |v: u64, parts: &[(Part, u64)]| v as f64 / parts.iter().map(|p| p.1).sum::<u64>() as f64;
    let named: Vec<(Part, u64)> = [(Part::Part(1), 1000 * GB), (Part::Part(2), GB)].into();
    let parts = super::scan_parts(&named, 39 * GB, 40, 60);
    let keys: Vec<Part> = parts.iter().map(|p| p.0).collect();
    // The small one is joined into the others; what is unread comes last.
    assert_eq!(keys, [Part::Part(1), Part::Rest, Part::Unread]);
    assert_eq!(parts[1].1, 40 * GB);
    assert!((turn(parts[2].1, &parts) - 1.0 / 3.0).abs() < 0.01, "{parts:?}");
    // Alone and under the kit's least angle, the others are given it, and the share is right.
    let parts = super::scan_parts(&named[..1], GB / 1000, 2, 4);
    let least = f64::from(super::LEAST) / std::f64::consts::TAU;
    assert!(turn(parts[1].1, &parts) >= least - 1e-3, "{parts:?}");
    assert!((turn(parts[2].1, &parts) - 0.5).abs() < 0.01, "{parts:?}");
    assert_eq!(super::scan_parts(&[], 0, 0, 60), [(Part::Unread, 1)]);
    assert_eq!(super::scan_parts(&[], 0, 1, 60), [(Part::Unread, 1)]);
}

#[test]
fn a_running_scan_names_at_most_5_read_folders_and_counts_each_once() {
    let f = Fixture::new("space-five");
    running_scan(&f, 20, 0);
    // Eight folders of the same size.
    for i in 1..=8 {
        progress(&f, &format!("demo-{i:02}"), i * GB);
    }
    let window = open_running(&f);
    let read = window.widgets.iter().filter(|w| w.text.starts_with("demo-") && w.text.contains(", about ")).count();
    assert_eq!(read, 5, "{:#?}", window.widgets);
    // The other three are in one row with what they hold.
    assert_eq!(starting(&window, "Other folders and files, about ").len(), 1, "{:#?}", window.widgets);
    assert!(window.shows("11 still to read"), "{:#?}", window.widgets);
    // Two read, then three passed unseen: those are in the row of the others, and not counted
    // again.
    let f = Fixture::new("space-skipped");
    running_scan(&f, 20, 2);
    progress(&f, "demo-06", 3 * GB);
    let window = open_running(&f);
    assert!(window.shows("6 of 20 folders. "), "{:#?}", window.widgets);
    assert!(starting(&window, "Other folders and files, about ").len() == 1, "{:#?}", window.widgets);
    assert!(window.shows("13 still to read"), "{:#?}", window.widgets);
}

#[test]
fn a_running_scans_figures_stand_under_the_ring_and_the_path_only_without_an_order() {
    for (width, height, under_ring) in [(1120.0, 720.0, true), (640.0, 400.0, false)] {
        let f = Fixture::new(&format!("space-figures-{width}"));
        running_scan(&f, 10, 3);
        f.core.set_view(View::Space);
        let mut window = Window::new(&f, width, height);
        for _ in 0..4 {
            window.frame(Vec::new());
        }
        // The file count alone is drawn; its name is the whole sentence.
        assert!(window.painted.iter().any(|p| p.text == "1 file"), "{width}: {:#?}", window.painted);
        let figures = starting(&window, "Scanning in background mode")[0].rect;
        let title = window.widget("Scanning...").rect;
        assert_eq!(figures.right() < title.left(), under_ring, "{width}: {figures:?} {title:?}");
        assert!(!window.shows(r"Users"), "{:#?}", window.widgets);
        // The order not known: the path says where it is.
        f.core.shared.lock().unwrap().space.reading = Some(Reading::new(Vec::new(), false));
        window.frame(Vec::new());
        window.frame(Vec::new());
        // The progress was last in the fourth folder.
        assert!(window.shows("Reading demo-03") && !window.shows(r"Users"), "{:#?}", window.widgets);
        let count = starting(&window, "Scanning in background mode")[0].rect;
        let reading = window.widget("Reading demo-03").rect;
        assert_eq!((count.center().y - reading.center().y).abs() < 2.0, !under_ring, "{width}: {count:?} {reading:?}");
    }
}

/// Two roots outside the default scope: each with folders of its own.
fn two_readable() -> ScanReport {
    let dirs = vec![dir(r"C:\demo-one", NO_PARENT, 60 * GB), dir("demo-inner", 0, 60 * GB), dir(r"C:\demo-two", NO_PARENT, 40 * GB)];
    report(vec![root(r"C:\demo-one", Some(0)), root(r"C:\demo-two", Some(2))], dirs)
}

#[test]
fn a_new_scan_of_several_roots_opens_at_the_top() {
    let f = Fixture::new("space-roots");
    load(&f, demo());
    let mut window = open(&f, 1120.0, 720.0);
    load(&f, two_readable());
    {
        let mut s = f.core.shared.lock().unwrap();
        s.space.focus = Some(0);
        s.space.focus_seq += 1;
    }
    window.draw();
    // The frame after the new scan's first is where a focus would be followed.
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(window.shows(r"C:\demo-one takes more than half"), "{:#?}", window.widgets);
    assert!(starting(&window, "Back to ").is_empty());
}

#[test]
fn the_one_root_that_could_be_read_is_opened() {
    let f = Fixture::new("space-one-read");
    let mut r = demo();
    r.roots.insert(0, root(r"D:\demo-none", None));
    load(&f, r);
    let mut window = open(&f, 1120.0, 720.0);
    assert!(window.shows("AppData takes more than half"), "{:#?}", window.widgets);
    window.click(&row("AppData", 60 * GB, "60%"));
    window.draw();
    assert!(window.find(&Lang::En.fmt(Msg::AppSpaceBackTo, &[("name", "demo")])).is_some(), "{:#?}", window.widgets);
}

#[test]
fn the_first_runs_button_stands_under_its_words() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let f = Fixture::new(&format!("space-first-{width}"));
        // The colour of the words is checked.
        f.core.platform.replace(Some(MOVING));
        let window = open(&f, width, height);
        let lead = window.widget(Lang::En.t(Msg::AppSpaceFirstLead)).rect;
        let button = window.widget(Lang::En.t(Msg::AppScan)).rect;
        let faster = window.widget(Lang::En.t(Msg::AppScanFaster)).rect;
        assert!((button.top() - lead.bottom() - 20.0).abs() <= 1.0, "{width}: {lead:?} {button:?}");
        assert!((faster.center().y - button.center().y).abs() <= 1.0, "{width}: {faster:?} {button:?}");
        assert!(!window.shows(Lang::En.t(Msg::AppReadOnlyNote)), "{:#?}", window.widgets);
        let words = window.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == Lang::En.t(Msg::AppScanFaster) => {
                Some(t.override_text_color.unwrap_or(t.galley.job.sections[0].format.color))
            }
            _ => None,
        });
        assert_eq!(words, Some(Palette::dark().text_2), "{width}");
    }
}

#[test]
fn inside_a_folder_the_ring_names_no_folder_that_could_be_cut() {
    let (f, mut window) = shown("space-in-folder", 1120.0, 720.0);
    f.core.shared.lock().unwrap().space.show = Some(Show { at: Some(1), others: false, about: false });
    window.draw();
    let said = Lang::En.fmt(Msg::AppSpaceRingName, &[("centre", &fmt::bytes(Lang::En, 60 * GB)), ("under", "in this folder")]);
    assert!(window.find(&said).is_some(), "{:#?}", window.widgets);
}

/// A root of eight folders, the first with eight of its own.
fn many() -> ScanReport {
    let mut dirs = vec![dir(r"C:\Users\demo", NO_PARENT, 100 * GB), dir("demo-big", 0, 65 * GB)];
    dirs.extend((1..8).map(|i| dir(&format!("demo-top-{i}"), 0, (8 - i) * GB)));
    dirs.extend((0..8).map(|i| dir(&format!("demo-sub-{i}"), 1, (15 - i) * GB / 2)));
    report(vec![root(r"C:\Users\demo", Some(0))], dirs)
}

fn others_row(window: &Window) -> &Widget {
    window.widgets.iter().find(|w| w.text.contains(" other items, ")).unwrap_or_else(|| panic!("{:#?}", window.widgets))
}

#[test]
fn other_items_are_open_for_their_own_level_alone() {
    let f = Fixture::new("space-levels");
    load(&f, many());
    let mut window = open(&f, 1120.0, 2000.0);
    let others = others_row(&window).text.clone();
    window.click(&others);
    window.draw();
    assert!(!starting(&window, "demo-top-7, ").is_empty(), "{:#?}", window.widgets);
    // Into a folder: its own start closed.
    window.click(&named(&window, "demo-big, "));
    window.draw();
    assert!(starting(&window, "demo-sub-7, ").is_empty(), "closed on entering: {:#?}", window.widgets);
    let others = others_row(&window).text.clone();
    window.click(&others);
    window.draw();
    assert!(!starting(&window, "demo-sub-7, ").is_empty());
    window.click(&Lang::En.fmt(Msg::AppSpaceBackTo, &[("name", "demo")]));
    window.draw();
    assert!(!starting(&window, "demo-top-7, ").is_empty(), "restored on going back: {:#?}", window.widgets);
    window.click(&named(&window, "demo-big, "));
    window.draw();
    assert!(starting(&window, "demo-sub-7, ").is_empty(), "closed on entering again");
}

#[test]
fn going_back_to_a_row_among_the_other_items_opens_them() {
    let f = Fixture::new("space-back-other");
    load(&f, many());
    let mut window = open(&f, 1120.0, 2000.0);
    // The agent looks at a folder that is under "other items", which are closed.
    f.core.shared.lock().unwrap().space.show = Some(Show { at: Some(8), others: false, about: false });
    window.draw();
    window.key(Key::Escape);
    window.draw();
    let row = starting(&window, "demo-top-7, ");
    assert!(!row.is_empty(), "{:#?}", window.widgets);
    let rect = row[0].rect;
    let id = window.focused().expect("the focus is on a row");
    assert!(rect.contains_rect(window.rect_of(id)) || window.rect_of(id).contains_rect(rect));
}

#[test]
fn a_focus_that_no_row_takes_is_dropped() {
    let f = Fixture::new("space-no-row");
    let r = many();
    // The whole of a folder left after the scan: it has no row.
    let mut gone = held(100 * GB);
    gone.original = r.dir_path(8);
    gone.moved_at = 2_000;
    load(&f, r);
    f.core.shared.lock().unwrap().space.left = vec![gone];
    let mut window = open(&f, 1120.0, 720.0);
    f.core.shared.lock().unwrap().space.show = Some(Show { at: Some(8), others: false, about: false });
    window.draw();
    window.key(Key::Escape);
    window.draw();
    assert!(starting(&window, "demo-top-7, ").is_empty() && window.focused().is_none(), "{:#?}", window.widgets);
    // Later, when the row is there again, it does not take the focus.
    f.core.shared.lock().unwrap().space.left = Vec::new();
    window.draw();
    f.core.shared.lock().unwrap().space.show = Some(Show { at: None, others: true, about: false });
    window.draw();
    assert!(!starting(&window, "demo-top-7, ").is_empty(), "{:#?}", window.widgets);
    assert_eq!(window.focused(), None, "{:#?}", window.widgets);
}

#[test]
fn no_draft_starts_while_an_approved_act_runs() {
    let f = Fixture::new("space-acting");
    load(&f, demo());
    let plan = Arc::new(wdc_core::plan::Plan::new(vec![], 0));
    f.core.shared.lock().unwrap().approval.running.push(crate::core::approval::Running {
        id: 1,
        act: crate::core::act::Act::for_plan(&plan, false),
        since: std::time::Instant::now(),
        plan,
        purge_now: false,
        snapshot: Default::default(),
    });
    let mut window = open(&f, 1120.0, 720.0);
    window.click(Lang::En.t(Msg::AppSpaceSee));
    let s = f.core.shared.lock().unwrap();
    assert!(s.view == View::Plan);
    assert!(s.plan.drafting == 0 && s.plan.draft.is_none());
}

/// Each widget's name and whether a screen reader is told it is open.
fn expanded(f: &Fixture, window: &mut Window) -> Vec<(String, Option<bool>)> {
    let size = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
    let input = egui::RawInput { screen_rect: Some(size), ..Default::default() };
    let app = &mut window.app;
    let out = f.core.context().run_ui(input, |ui| app.draw(ui));
    let update = out.platform_output.accesskit_update.as_ref().expect("accesskit is on");
    let found = update.nodes.iter().filter_map(|(_, n)| Some((n.label()?.to_string(), n.is_expanded()))).collect();
    out.drop_without_applying_deltas();
    found
}

#[test]
fn a_row_that_opens_in_place_is_told_open_or_closed_and_a_folder_row_is_not() {
    let f = Fixture::new("space-expanded");
    load(&f, many());
    let mut window = open(&f, 1120.0, 2000.0);
    // The row, not the ring's part of the same name.
    let others = row("4 other items", 10 * GB, "10%");
    let opening = [others, Lang::En.t(Msg::AppSpaceAbout).to_string()];
    let folder = named(&window, "demo-big, ");
    let state = |found: &[(String, Option<bool>)], name: &str| {
        found.iter().find(|f| f.0 == name).unwrap_or_else(|| panic!("no {name}: {found:?}")).1
    };
    let found = expanded(&f, &mut window);
    for name in &opening {
        assert_eq!(state(&found, name), Some(false), "{name}");
    }
    assert_eq!(state(&found, &folder), None);
    for name in &opening {
        window.click(name);
        window.draw();
    }
    let found = expanded(&f, &mut window);
    for name in &opening {
        assert_eq!(state(&found, name), Some(true), "{name}");
    }
    assert_eq!(state(&found, &folder), None);
}

/// The colour of the chip of the row named `name`.
fn chip(window: &Window, name: &str) -> Color32 {
    let at = window.painted.iter().find(|p| p.text == name).unwrap_or_else(|| panic!("no {name}")).ink.center().y;
    let found = window.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Rect(r) if (r.rect.width() - 16.0).abs() < 0.5 && (r.rect.center().y - at).abs() < 8.0 => Some(r.fill),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no chip of {name}"))
}

/// The colours of the ring's parts, clockwise from the top.
fn arcs(window: &Window) -> Vec<Color32> {
    let ring = window.widgets.iter().find(|w| w.text.starts_with("Ring of the folders read")).expect("the ring").rect;
    let (c, radii) = (ring.center(), disk::radii(ring.width()));
    let segments = Palette::dark().segments;
    let mut found: Vec<(f32, Color32)> = window
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Mesh(m) if m.texture_id == egui::TextureId::default() => {
                let colour = m.vertices.first()?.color;
                let outer = m.vertices.iter().all(|v| (v.pos - c).length() > radii.inner - 2.0);
                let angle = |v: &egui::epaint::Vertex| (v.pos.x - c.x).atan2(c.y - v.pos.y).rem_euclid(std::f32::consts::TAU);
                (outer && segments.contains(&colour)).then(|| (m.vertices.iter().step_by(2).map(angle).sum::<f32>() / (m.vertices.len() / 2) as f32, colour))
            }
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|a| a.1).collect()
}

#[test]
fn a_folder_keeps_its_colour_from_the_scan_to_its_result() {
    let f = Fixture::new("space-one-colour");
    // Colours, and a ring that moves from one list to the next.
    f.core.platform.replace(Some(MOVING));
    let segments = Palette::dark().segments;
    {
        let mut s = f.core.shared.lock().unwrap();
        s.space.scanning = Some(ScanProgress { by: ScanBy::Human, target: "demo".into(), progress: Progress::default() });
        let folders = ["demo-a", "demo-b", "demo-c", "demo-d"].map(|n| (n.to_string(), format!(r"C:\Users\demo\{n}"))).to_vec();
        s.space.reading = Some(Reading::new(folders, true));
    }
    progress(&f, "demo-a", 0);
    f.core.set_view(View::Space);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    for (folder, total) in [("demo-b", 4), ("demo-c", 14), ("demo-d", 15)] {
        progress(&f, folder, total * GB);
        window.draw();
    }
    let kept = [("demo-a", segments[0]), ("demo-b", segments[1]), ("demo-c", segments[2])];
    // Largest first, in the list and clockwise in the ring.
    assert_eq!(chips(&window), [segments[1], segments[0], segments[2]]);
    assert_eq!(arcs(&window), chips(&window), "while scanning");
    for (name, colour) in kept {
        assert_eq!(chip(&window, name), colour, "{name} while scanning");
    }
    // The result, in another order.
    let dirs = vec![
        dir(r"C:\Users\demo", NO_PARENT, 27 * GB),
        dir("demo-a", 0, 4 * GB),
        dir("demo-b", 0, 3 * GB),
        dir("demo-c", 0, 20 * GB),
        dir("demo-inner", 3, 12 * GB),
        dir("demo-other", 3, 8 * GB),
    ];
    load(&f, report(vec![root(r"C:\Users\demo", Some(0))], dirs));
    f.core.shared.lock().unwrap().space.scanning = None;
    window.draw();
    let end = [segments[2], segments[0], segments[1]];
    assert_eq!(chips(&window), end);
    assert_eq!(arcs(&window), end, "at the end");
    // A folder's contents are coloured by order, and the top keeps its own on the way back.
    window.click(&named(&window, "demo-c, "));
    window.draw();
    assert_eq!(chips(&window), [segments[0], segments[1]]);
    assert_eq!(arcs(&window), chips(&window));
    window.click(&Lang::En.fmt(Msg::AppSpaceBackTo, &[("name", "demo")]));
    window.draw();
    assert_eq!(chips(&window), end);
    assert_eq!(arcs(&window), end, "back");
}

/// The lengths of the bars in their parts' own colours, top to bottom.
fn bars(window: &Window) -> Vec<f32> {
    let segments = Palette::dark().segments;
    let mut found: Vec<(f32, f32)> = window
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.rect.height() == 12.0 && segments.contains(&r.fill) => Some((r.rect.top(), r.rect.width())),
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|b| b.1).collect()
}

#[test]
fn rows_and_bars_come_in_once_and_not_at_the_end_of_a_watched_scan() {
    // A result nobody watched come: its bars grow, and again in a folder, but not on the way back.
    let f = Fixture::new("space-comes-in");
    f.core.platform.replace(Some(MOVING));
    let mut window = open(&f, 1120.0, 720.0);
    load(&f, demo());
    window.frame(Vec::new());
    let first = bars(&window);
    window.draw();
    let full = bars(&window);
    assert!(full.len() == 6 && first != full, "{first:?} {full:?}");
    window.click(&named(&window, "AppData, "));
    window.frame(Vec::new());
    let entering = bars(&window);
    window.draw();
    assert!(bars(&window).len() == 2 && entering != bars(&window), "{entering:?}");
    window.click(&Lang::En.fmt(Msg::AppSpaceBackTo, &[("name", "demo")]));
    window.frame(Vec::new());
    assert_eq!(bars(&window), full, "not replayed");
    // At the end of a scan that was on the screen, all is there in the first frame.
    let f = Fixture::new("space-no-blink");
    // With motion, or the bars would be there in the first frame whatever the screen did.
    f.core.platform.replace(Some(MOVING));
    running_scan(&f, 10, 3);
    let mut window = open(&f, 1120.0, 720.0);
    load(&f, demo());
    f.core.shared.lock().unwrap().space.scanning = None;
    window.frame(Vec::new());
    let first = bars(&window);
    window.draw();
    assert!(first.len() == 6 && first == bars(&window), "{first:?} {:?}", bars(&window));
    // With animations off, a result nobody watched come is all there in the first frame.
    let f = Fixture::new("space-comes-at-once");
    f.core.platform.replace(Some(Settings { animations: false, ..MOVING }));
    let mut window = open(&f, 1120.0, 720.0);
    load(&f, demo());
    window.frame(Vec::new());
    let first = bars(&window);
    window.draw();
    assert!(first.len() == 6 && first == bars(&window), "{first:?} {:?}", bars(&window));
}

#[test]
fn the_amber_line_stands_only_where_the_arc_is_drawn() {
    let amber = Palette::dark().amber_fill;
    let (f, mut window) = shown("space-amber", 1120.0, 720.0);
    f.core.shared.lock().unwrap().space.held = vec![held(5 * GB)];
    window.draw();
    assert!(window.shows("In amber") && filled(&window, amber) == 1);
    // In a folder.
    f.core.shared.lock().unwrap().space.show = Some(Show { at: Some(1), others: false, about: false });
    window.draw();
    assert!(!window.shows("In amber") && filled(&window, amber) == 0, "{:#?}", window.widgets);
    // With roots inside one another, which have no shares and no parts.
    let mut nested = demo();
    nested.dirs.push(dir(r"C:\Users\demo\AppData", NO_PARENT, GB));
    nested.roots.push(root(r"C:\Users\demo\AppData", Some(nested.dirs.len() as u32 - 1)));
    load(&f, nested);
    window.draw();
    assert!(window.shows("Folders inside one another were read"));
    assert!(!window.shows("In amber") && filled(&window, amber) == 0, "{:#?}", window.widgets);
}

#[test]
fn a_window_without_the_ring_says_its_figure_under_the_title() {
    let lang = Lang::En;
    let figure = fmt::bytes(lang, 60 * GB);
    let (f, mut window) = shown("space-no-ring", 320.0, 200.0);
    f.core.shared.lock().unwrap().space.show = Some(Show { at: Some(1), others: false, about: false });
    window.draw();
    let title = window.widget("AppData").rect;
    assert!(window.widget(&figure).rect.top() >= title.bottom(), "{:#?}", window.widgets);
    running_scan(&f, 10, 3);
    window.draw();
    let read = lang.fmt(Msg::AppSpaceSizeRead, &[("size", &fmt::bytes(lang, GB + GB / 500))]);
    assert!(window.find(&read).is_some(), "{:#?}", window.widgets);
    assert!(window.find("3 of 10 folders").is_some(), "the count alone: {:#?}", window.widgets);
    // With the ring, the figure is in its centre alone.
    let mut large = open(&f, 1120.0, 720.0);
    large.draw();
    assert!(large.find(&read).is_none(), "{:#?}", large.widgets);
}

#[test]
fn a_compact_ring_holds_its_figure_alone_and_the_words_stand_under_it() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("space-compact-ring-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        load(&f, demo());
        let mut window = open(&f, 640.0, 400.0);
        disk(&f);
        window.draw();
        let free = lang.fmt(Msg::AppSpaceFreeOn, &[("volume", "C:")]);
        let held_line = lang.fmt(Msg::AppSpaceQuarantine, &[("size", &fmt::bytes(lang, 5 * GB))]);
        let centre = fmt::bytes(lang, 52 * GB);
        let name = lang.fmt(Msg::AppSpaceRingName, &[("centre", &centre), ("under", &free)]);
        // The words are whole, under the ring and within its column of 190.
        let under_ring = |window: &Window, text: &str| {
            let ring = window.widget(&name).rect;
            let said = painted_at(window, text);
            assert!(said.top() >= ring.bottom() && said.bottom() <= 400.0, "{lang:?} {text}: {said:?} {ring:?}");
            assert!(said.center().x - ring.center().x < 1.0 && ring.center().x - said.center().x < 1.0, "{said:?} {ring:?}");
            assert!(said.width() <= 190.0 && !window.painted.iter().any(|p| p.text == text && p.elided), "{text}");
            said
        };
        // Nothing but the figure is painted on the ring.
        let ring = window.widget(&name).rect;
        let on_it: Vec<_> = window.painted.iter().filter(|p| ring.contains(p.ink.center()) && !p.text.is_empty()).collect();
        assert!(on_it.len() == 1 && on_it[0].text == centre, "{lang:?}: {on_it:#?}");
        let words = under_ring(&window, &free);
        assert!(painted_at(&window, &centre).bottom() < words.top());
        assert!(!window.painted.iter().any(|p| p.text == held_line), "no amber, no line: {:#?}", window.painted);
        f.core.shared.lock().unwrap().space.held = vec![held(5 * GB)];
        window.draw();
        assert!(under_ring(&window, &held_line).top() >= under_ring(&window, &free).bottom());
        // Without a volume the centre's figure is what was read, and the word stands under it.
        f.core.shared.lock().unwrap().space.disk = None;
        window.draw();
        assert!(window.painted.iter().any(|p| p.text == lang.t(Msg::AppSpaceReadWord)), "{:#?}", window.painted);
        // Drilled in, nothing.
        disk(&f);
        f.core.shared.lock().unwrap().space.show = Some(Show { at: Some(1), others: false, about: false });
        window.draw();
        window.draw();
        let in_folder = lang.t(Msg::AppSpaceInFolder);
        assert!(!window.painted.iter().any(|p| p.text == in_folder || p.text == free || p.text == held_line), "{:#?}", window.painted);
    }
}

fn painted_at(window: &Window, text: &str) -> egui::Rect {
    window.painted.iter().find(|p| p.text == text).unwrap_or_else(|| panic!("no {text}: {:#?}", window.painted)).ink
}

#[test]
fn counts_of_one_read_well_and_loose_files_are_named_so() {
    for (lang, file, ready, waiting, summary, loose, sentence) in [
        (Lang::En, "1 file", "0 of 1 folder. Nothing changes on your disk.", "1 still to read", "in 1 file and 1 folder (", "Loose files", "1 file, "),
        (Lang::PtBr, "1 arquivo", "0 de 1 pasta. Nada muda no disco.", "Falta 1", "em 1 arquivo e 1 pasta (", "Arquivos soltos", "1 arquivo, "),
    ] {
        let f = Fixture::new(&format!("space-one-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        running_scan(&f, 1, 0);
        let window = open_running(&f);
        assert!(window.painted.iter().any(|p| p.text == file), "{file}: {:#?}", window.painted);
        assert!(window.shows(ready) && window.shows(sentence), "{ready}: {:#?}", window.widgets);
        let f = Fixture::new(&format!("space-one-waiting-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        running_scan(&f, 2, 0);
        let window = open_running(&f);
        assert!(window.shows(waiting), "{waiting}: {:#?}", window.widgets);
        let f = Fixture::new(&format!("space-one-result-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        let mut one = report(vec![root(r"C:\Users\demo", Some(0))], vec![dir(r"C:\Users\demo", NO_PARENT, GB)]);
        one.totals.files = 1;
        load(&f, one);
        let mut window = open(&f, 1120.0, 900.0);
        // The row, not the ring's part of the same name, nor the title.
        assert!(window.find(&format!("{loose}, {}, 100%", fmt::bytes(lang, GB))).is_some(), "{loose}: {:#?}", window.widgets);
        window.click(lang.t(Msg::AppSpaceAbout));
        window.draw();
        assert!(window.shows(summary), "{summary}: {:#?}", window.widgets);
    }
    assert_eq!(Lang::En.t(Msg::AppSpaceOtherOne), "1 other item");
    assert_eq!(Lang::PtBr.t(Msg::AppSpaceOtherOne), "Mais 1 item");
}

#[test]
fn the_bars_are_drawn_for_every_row_or_for_none() {
    let dirs = vec![
        dir(r"C:\Users\demo", NO_PARENT, 100 * GB),
        dir("demo-folder-with-a-rather-long-name-of-its-own", 0, 70 * GB),
        dir("demo-a", 0, 30 * GB),
    ];
    for (width, height, count) in [(1120.0, 720.0, 2), (900.0, 600.0, 0)] {
        let f = Fixture::new(&format!("space-bar-rule-{width}"));
        // The bars are found by their parts' colours.
        f.core.platform.replace(Some(MOVING));
        load(&f, report(vec![root(r"C:\Users\demo", Some(0))], dirs.clone()));
        let window = open(&f, width, height);
        assert_eq!(bars(&window).len(), count, "{width}");
    }
}

#[test]
fn a_long_name_or_one_with_backticks_is_whole_in_the_title_and_in_the_row() {
    for name in ["demo `x` folder".to_string(), format!("demo-{}", "long-".repeat(39))] {
        for (width, height) in [(900.0, 600.0), (320.0, 200.0)] {
            let f = Fixture::new(&format!("space-name-{width}-{}", name.len()));
            let dirs = vec![dir(r"C:\Users\demo", NO_PARENT, 100 * GB), dir(&name, 0, 90 * GB), dir("demo-b", 0, 10 * GB)];
            load(&f, report(vec![root(r"C:\Users\demo", Some(0))], dirs));
            let mut window = open(&f, width, height);
            let said = format!("{name} takes more than half");
            assert!(window.headings().contains(&said), "{width}: {:?}", window.headings());
            // Drawn as it is, backticks and all.
            assert!(window.painted.iter().any(|p| p.text == said), "{width}: {:?}", window.painted);
            let elided = window.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == name && t.galley.elided));
            if name.len() > 100 {
                assert!(elided, "{width}: the row's name is cut with a sign");
                assert!(window.declared.contains(&(name.clone(), name.clone())), "{width}: {:?}", window.declared);
            }
            assert!(window.shows(&format!("{name}, ")), "{width}");
            f.core.shared.lock().unwrap().space.show = Some(Show { at: Some(1), others: false, about: false });
            window.draw();
            assert!(window.headings().contains(&name), "{width}: {:?}", window.headings());
            let beyond: Vec<_> = window.widgets.iter().filter(|w| w.rect.right() > width + 0.5).collect();
            assert!(beyond.is_empty(), "{width}: {beyond:?}");
        }
    }
}

#[test]
fn no_text_of_the_closed_screen_is_under_14_points() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            for state in ["first", "scanning", "loaded", "drilled"] {
                let f = Fixture::new(&format!("space-points-{width}-{}-{state}", lang.tag()));
                *f.core.lang.lock().unwrap() = lang;
                match state {
                    "first" => {}
                    "scanning" => running_scan(&f, 10, 3),
                    _ => load(&f, demo()),
                }
                let mut window = open(&f, width, height);
                disk(&f);
                f.core.shared.lock().unwrap().space.held = vec![held(5 * GB)];
                if state == "drilled" {
                    f.core.shared.lock().unwrap().space.show = Some(Show { at: Some(1), others: false, about: false });
                }
                window.draw();
                // Between the strip and the navigation.
                let top = window.widgets.iter().filter(|w| w.role == egui::accesskit::Role::Heading).map(|w| w.rect.top()).fold(f32::MAX, f32::min);
                let bottom = window.widget(lang.t(Msg::NavSpace)).rect.top();
                let mut seen = 0;
                for s in &window.shapes {
                    let egui::Shape::Text(t) = &s.shape else { continue };
                    if t.pos.y < top - 1.0 || t.pos.y > bottom || t.galley.job.text.is_empty() {
                        continue;
                    }
                    seen += 1;
                    let small = t.galley.job.sections.iter().any(|s| s.format.font_id.size < 14.0);
                    assert!(!small, "{width} {lang:?} {state}: {:?}", t.galley.job.text);
                }
                assert!(seen > 2, "{width} {lang:?} {state}: {seen}");
            }
        }
    }
}

#[test]
fn the_title_of_a_spread_scan_is_one_line() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("space-spread-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        let mut dirs = vec![dir(r"C:\Users\demo", NO_PARENT, 100 * GB)];
        dirs.extend(["demo-a", "demo-b", "demo-c", "demo-d"].map(|name| dir(name, 0, 25 * GB)));
        load(&f, report(vec![root(r"C:\Users\demo", Some(0))], dirs));
        let window = open(&f, 1120.0, 720.0);
        let said = lang.t(Msg::AppSpaceSpread);
        let lines = window.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == said => Some(t.galley.rows.len()),
            _ => None,
        });
        assert_eq!(lines, Some(1), "{said}: {:#?}", window.painted);
    }
}

#[test]
fn the_size_of_nested_roots_is_what_is_left_of_each() {
    let f = Fixture::new("space-nested-size");
    let dirs = vec![
        dir(r"C:\Users\demo", NO_PARENT, 100 * GB),
        dir("AppData", 0, 60 * GB),
        dir("demo-cache", 1, 25 * GB),
        dir(r"C:\Users\demo\AppData", NO_PARENT, 60 * GB),
        dir("demo-cache", 3, 25 * GB),
    ];
    load(&f, report(vec![root(r"C:\Users\demo", Some(0)), root(r"C:\Users\demo\AppData", Some(3))], dirs));
    let mut window = open(&f, 1120.0, 720.0);
    let mut moved = held(25 * GB);
    (moved.original, moved.moved_at) = (r"C:\Users\demo\AppData\demo-cache".into(), 2000);
    f.core.shared.lock().unwrap().space.left = vec![moved];
    window.draw();
    let said = format!("{} read", fmt::bytes(Lang::En, 110 * GB));
    // The line under the title alone: the ring's name ends in the same words.
    assert!(window.painted.iter().any(|p| p.text == said), "{said}: {:#?}", window.painted);
}

#[test]
fn a_new_scan_keeps_a_folders_colour_and_starts_its_ring_afresh() {
    let f = Fixture::new("space-afresh");
    // With motion, or a ring carried over would show nothing of the old one.
    f.core.platform.replace(Some(MOVING));
    let segments = Palette::dark().segments;
    let dirs = vec![
        dir(r"C:\Users\demo", NO_PARENT, 60 * GB),
        dir("demo-a", 0, 30 * GB),
        dir("demo-b", 0, 20 * GB),
        dir("demo-c", 0, 10 * GB),
    ];
    load(&f, report(vec![root(r"C:\Users\demo", Some(0))], dirs));
    let mut window = open(&f, 1120.0, 720.0);
    assert_eq!(chips(&window), [segments[0], segments[1], segments[2]]);
    // The first folder this scan finishes had the second place.
    {
        let mut s = f.core.shared.lock().unwrap();
        s.space.scanning = Some(ScanProgress { by: ScanBy::Human, target: "demo".into(), progress: Progress::default() });
        let folders = ["demo-b", "demo-a"].map(|n| (n.to_string(), format!(r"C:\Users\demo\{n}"))).to_vec();
        s.space.reading = Some(Reading::new(folders, true));
    }
    progress(&f, "demo-b", 0);
    progress(&f, "demo-a", 20 * GB);
    // The first frame: a ring carried over would still have the old parts on their way out.
    window.frame(Vec::new());
    assert_eq!(chip(&window, "demo-b"), segments[1]);
    assert_eq!(arcs(&window), [segments[1]]);
}

const HOME: &str = r"C:\Users\demo";

/// The result of a scan of `place` with these folders and their sizes in tenths of a GB.
fn result_of(place: &str, folders: &[(&str, u64)], cancelled: bool) -> ScanReport {
    let mut dirs = vec![dir(place, NO_PARENT, folders.iter().map(|f| f.1 * GB / 10).sum())];
    dirs.extend(folders.iter().map(|&(name, size)| dir(name, 0, size * GB / 10)));
    let mut out = report(vec![root(place, Some(0))], dirs);
    out.cancelled = cancelled;
    out
}

fn arrive(f: &Fixture, window: &mut Window, place: &str, folders: &[(&str, u64)], cancelled: bool) {
    load(f, result_of(place, folders, cancelled));
    let mut s = f.core.shared.lock().unwrap();
    s.space.scanning = None;
    s.space.reading = None;
    drop(s);
    window.draw();
}

/// A scan of `place` under way, its folders to finish in the order given.
struct Walk {
    place: &'static str,
    folders: Vec<(&'static str, u64)>,
    done: usize,
    total: u64,
}

impl Walk {
    fn start(f: &Fixture, window: &mut Window, place: &'static str, folders: &[(&'static str, u64)]) -> Walk {
        Walk::rooted(f, window, place, folders, &[place])
    }

    /// A scan of these roots, whose folders are listed under `place`.
    fn rooted(f: &Fixture, window: &mut Window, place: &'static str, folders: &[(&'static str, u64)], roots: &[&str]) -> Walk {
        let mut listed: Vec<_> = folders.iter().map(|&(n, _)| (n.to_string(), format!(r"{place}\{n}"))).collect();
        // The one being read when all the others are done.
        listed.push(("demo-last".into(), format!(r"{place}\demo-last")));
        {
            let mut s = f.core.shared.lock().unwrap();
            s.space.scanning = Some(ScanProgress { by: ScanBy::Human, target: "demo".into(), progress: Progress::default() });
            s.space.reading = Some(Reading::new(listed, true).rooted(roots));
        }
        let walk = Walk { place, folders: folders.to_vec(), done: 0, total: 0 };
        walk.report(f, window, folders[0].0);
        walk
    }

    fn report(&self, f: &Fixture, window: &mut Window, current: &str) {
        let current = format!(r"{}\{current}", self.place);
        f.core.scan_progress(&Progress { dirs: 1, files: 1, bytes_on_disk: self.total, current });
        window.draw();
    }

    /// One more folder is done.
    fn next(&mut self, f: &Fixture, window: &mut Window) {
        self.total += self.folders[self.done].1 * GB / 10;
        self.done += 1;
        let current = self.folders.get(self.done).map_or("demo-last", |f| f.0);
        self.report(f, window, current);
    }

    fn finish(&mut self, f: &Fixture, window: &mut Window) {
        while self.done < self.folders.len() {
            self.next(f, window);
        }
    }
}

/// Each of these folders has the place of the palette given.
#[track_caller]
fn coloured(window: &Window, expected: &[(&str, usize)]) {
    let segments = Palette::dark().segments;
    let found: Vec<_> = expected.iter().map(|&(name, _)| (name, segments.iter().position(|&c| c == chip(window, name)))).collect();
    assert_eq!(found, expected.iter().map(|&(name, place)| (name, Some(place))).collect::<Vec<_>>());
}

const THREE: [(&str, u64); 3] = [("demo-a", 300), ("demo-b", 200), ("demo-c", 100)];
/// [`THREE`] finished in the opposite order, and of other sizes.
const REVERSED: [(&str, u64); 3] = [("demo-c", 500), ("demo-b", 200), ("demo-a", 100)];
const KEPT: [(&str, usize); 3] = [("demo-a", 0), ("demo-b", 1), ("demo-c", 2)];

#[test]
fn folders_keep_their_colours_whatever_order_they_finish_in() {
    let f = Fixture::new("space-colour-order");
    let mut window = open(&f, 1120.0, 720.0);
    let mut walk = Walk::start(&f, &mut window, HOME, &THREE);
    walk.finish(&f, &mut window);
    arrive(&f, &mut window, HOME, &THREE, false);
    coloured(&window, &KEPT);
    let mut walk = Walk::start(&f, &mut window, HOME, &REVERSED);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-c", 2)]);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-c", 2), ("demo-b", 1)]);
    walk.finish(&f, &mut window);
    coloured(&window, &KEPT);
    arrive(&f, &mut window, HOME, &REVERSED, false);
    coloured(&window, &KEPT);
    // A result that no scan on this screen led to.
    arrive(&f, &mut window, HOME, &REVERSED, false);
    coloured(&window, &KEPT);
}

#[test]
fn a_new_folder_leaves_the_remembered_places_to_their_folders() {
    let f = Fixture::new("space-colour-new");
    let mut window = open(&f, 1120.0, 720.0);
    // Without others, and then with two that are too small for a part of their own.
    for (place, small) in [(HOME, &[][..]), (r"C:\demo-other", &[("demo-s", 1), ("demo-t", 1)][..])] {
        let before: Vec<_> = [("demo-a", 600), ("demo-b", 300)].into_iter().chain(small.iter().copied()).collect();
        arrive(&f, &mut window, place, &before, false);
        coloured(&window, &[("demo-a", 0), ("demo-b", 1)]);
        let after: Vec<_> = [("demo-n", 900), ("demo-b", 300), ("demo-a", 600)].into_iter().chain(small.iter().copied()).collect();
        let mut walk = Walk::start(&f, &mut window, place, &after);
        walk.next(&f, &mut window);
        coloured(&window, &[("demo-n", 2)]);
        walk.finish(&f, &mut window);
        coloured(&window, &[("demo-a", 0), ("demo-b", 1), ("demo-n", 2)]);
        arrive(&f, &mut window, place, &after, false);
        coloured(&window, &[("demo-a", 0), ("demo-b", 1), ("demo-n", 2)]);
    }
}

#[test]
fn a_new_folder_borrows_a_place_until_its_folder_arrives() {
    let f = Fixture::new("space-colour-full");
    let mut window = open(&f, 1120.0, 720.0);
    // Six folders with a part each, and no others.
    let six = [("demo-a", 60), ("demo-b", 50), ("demo-c", 40), ("demo-d", 30), ("demo-e", 20), ("demo-g", 10)];
    arrive(&f, &mut window, HOME, &six, false);
    coloured(&window, &[("demo-a", 0), ("demo-e", 4), ("demo-g", 5)]);
    // One of them is gone and a new one finishes first.
    let after = [("demo-n", 70), ("demo-a", 60), ("demo-b", 50), ("demo-c", 40), ("demo-d", 30), ("demo-e", 20)];
    let mut walk = Walk::start(&f, &mut window, HOME, &after);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-n", 0)]);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-a", 0), ("demo-n", 1)]);
    walk.finish(&f, &mut window);
    let end = [("demo-n", 5), ("demo-a", 0), ("demo-b", 1), ("demo-c", 2), ("demo-d", 3), ("demo-e", 4)];
    coloured(&window, &end);
    arrive(&f, &mut window, HOME, &after, false);
    coloured(&window, &end);
}

/// The last place is the others', when there are any.
#[test]
fn the_folder_of_the_last_place_gives_it_to_the_others_and_has_it_back() {
    let f = Fixture::new("space-colour-last");
    let mut window = open(&f, 1120.0, 720.0);
    let six = [("demo-a", 600), ("demo-b", 500), ("demo-c", 400), ("demo-d", 300), ("demo-e", 200), ("demo-g", 100)];
    arrive(&f, &mut window, HOME, &six, false);
    // demo-e is too small now, beside another: both are others, and demo-g has a part of its own.
    let spread = [("demo-g", 100), ("demo-a", 600), ("demo-b", 500), ("demo-c", 400), ("demo-d", 300), ("demo-e", 1), ("demo-s", 1)];
    let mut walk = Walk::start(&f, &mut window, HOME, &spread);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-g", 5)]);
    walk.finish(&f, &mut window);
    coloured(&window, &[("demo-a", 0), ("demo-b", 1), ("demo-c", 2), ("demo-d", 3), ("demo-g", 4)]);
    // No others again: each has its own.
    arrive(&f, &mut window, HOME, &six, false);
    coloured(&window, &[("demo-a", 0), ("demo-d", 3), ("demo-e", 4), ("demo-g", 5)]);
}

#[test]
fn a_stopped_scan_leaves_the_remembered_colours() {
    let f = Fixture::new("space-colour-stopped");
    let mut window = open(&f, 1120.0, 720.0);
    arrive(&f, &mut window, HOME, &THREE, false);
    let mut walk = Walk::start(&f, &mut window, HOME, &[("demo-n", 900), ("demo-a", 300)]);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-n", 3)]);
    arrive(&f, &mut window, HOME, &[("demo-n", 900)], true);
    coloured(&window, &[("demo-n", 3)]);
    let mut walk = Walk::start(&f, &mut window, HOME, &REVERSED);
    walk.finish(&f, &mut window);
    coloured(&window, &KEPT);
}

#[test]
fn the_colours_of_a_place_outlast_scans_of_a_few_others() {
    let places = [r"C:\demo-1", r"C:\demo-2", r"C:\demo-3", r"C:\demo-4", r"C:\demo-5"];
    // One other place, and then as many as push the first one out.
    for (others, kept) in [(1, true), (5, false)] {
        let f = Fixture::new(&format!("space-colour-places-{others}"));
        let mut window = open(&f, 1120.0, 720.0);
        arrive(&f, &mut window, HOME, &THREE, false);
        for place in &places[..others] {
            let mut walk = Walk::start(&f, &mut window, place, &REVERSED);
            walk.finish(&f, &mut window);
            arrive(&f, &mut window, place, &REVERSED, false);
        }
        let mut walk = Walk::start(&f, &mut window, HOME, &REVERSED);
        walk.finish(&f, &mut window);
        let as_new = [("demo-c", 0), ("demo-b", 1), ("demo-a", 2)];
        coloured(&window, if kept { &KEPT } else { &as_new });
    }
}

/// The result of a scan whose roots are these folders themselves.
fn roots_arrive(f: &Fixture, window: &mut Window, roots: &[(&str, u64)], cancelled: bool) {
    let nodes = roots.iter().enumerate().map(|(n, r)| root(r.0, Some(n as u32))).collect();
    let dirs = roots.iter().map(|&(path, size)| dir(path, NO_PARENT, size * GB / 10)).collect();
    let mut out = report(nodes, dirs);
    out.cancelled = cancelled;
    load(f, out);
    let mut s = f.core.shared.lock().unwrap();
    s.space.scanning = None;
    s.space.reading = None;
    drop(s);
    window.draw();
}

const DEMO_A: &str = r"C:\Users\demo\demo-a";
const DEMO_B: &str = r"C:\Users\demo\demo-b";
const DEMO_C: &str = r"C:\Users\demo\demo-c";

#[test]
fn a_stopped_scan_of_several_roots_keeps_the_colours_of_that_scan() {
    let f = Fixture::new("space-colour-stopped-roots");
    let mut window = open(&f, 1120.0, 720.0);
    roots_arrive(&f, &mut window, &[(DEMO_A, 100), (DEMO_B, 200), (DEMO_C, 300)], false);
    coloured(&window, &[(DEMO_C, 0), (DEMO_B, 1), (DEMO_A, 2)]);
    let mut walk = Walk::rooted(&f, &mut window, HOME, &[("demo-a", 100), ("demo-b", 50)], &[DEMO_A, DEMO_B, DEMO_C]);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-a", 2)]);
    // Stopped while the second is read: the third was not reached.
    roots_arrive(&f, &mut window, &[(DEMO_A, 100), (DEMO_B, 50)], true);
    coloured(&window, &[(DEMO_A, 2), (DEMO_B, 1)]);
}

#[test]
fn several_roots_are_not_taken_for_the_folder_that_holds_them() {
    let f = Fixture::new("space-colour-roots");
    let mut window = open(&f, 1120.0, 720.0);
    roots_arrive(&f, &mut window, &[(DEMO_A, 300), (DEMO_B, 200)], false);
    coloured(&window, &[(DEMO_A, 0), (DEMO_B, 1)]);
    // The folder that holds both, scanned later, gives demo-a another place.
    let home = [("demo-x", 500), ("demo-y", 300), ("demo-a", 100)];
    let mut walk = Walk::start(&f, &mut window, HOME, &home);
    walk.finish(&f, &mut window);
    arrive(&f, &mut window, HOME, &home, false);
    coloured(&window, &[("demo-a", 2)]);
    let mut walk = Walk::rooted(&f, &mut window, HOME, &[("demo-a", 300), ("demo-b", 200)], &[DEMO_A, DEMO_B]);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-a", 0)]);
    walk.finish(&f, &mut window);
    coloured(&window, &[("demo-a", 0), ("demo-b", 1)]);
    roots_arrive(&f, &mut window, &[(DEMO_A, 300), (DEMO_B, 200)], false);
    coloured(&window, &[(DEMO_A, 0), (DEMO_B, 1)]);
}

#[test]
fn a_folder_and_a_root_inside_it_are_not_taken_for_the_folder_alone() {
    let f = Fixture::new("space-colour-inside");
    let mut window = open(&f, 1120.0, 720.0);
    f.core.shared.lock().unwrap().space.default_scope = true;
    arrive(&f, &mut window, HOME, &[("demo-x", 300), ("demo-a", 200)], false);
    coloured(&window, &[("demo-a", 1)]);
    let inner = r"C:\Users\demo\demo-in";
    let folders = [("demo-a", 300), ("demo-b", 200), ("demo-in", 100)];
    let mut walk = Walk::rooted(&f, &mut window, HOME, &folders, &[HOME, inner]);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-a", 0)]);
    walk.finish(&f, &mut window);
    coloured(&window, &[("demo-a", 0), ("demo-b", 1)]);
    let mut dirs = vec![dir(HOME, NO_PARENT, 60 * GB), dir("demo-a", 0, 30 * GB), dir("demo-b", 0, 20 * GB), dir("demo-in", 0, 10 * GB)];
    dirs.push(dir(inner, NO_PARENT, 10 * GB));
    load(&f, report(vec![root(HOME, Some(0)), root(inner, Some(4))], dirs));
    f.core.shared.lock().unwrap().space.scanning = None;
    window.draw();
    coloured(&window, &[("demo-a", 0), ("demo-b", 1)]);
}

const ELSEWHERE_A: [(&str, u64); 3] = [("demo-a", 100), ("demo-b", 200), ("demo-c", 300)];

#[test]
fn a_scan_of_another_place_with_no_frame_between_has_its_own_colours() {
    let f = Fixture::new("space-colour-no-frame");
    let mut window = open(&f, 1120.0, 720.0);
    let other = r"C:\demo-other";
    arrive(&f, &mut window, other, &THREE, false);
    arrive(&f, &mut window, HOME, &ELSEWHERE_A, false);
    coloured(&window, &[("demo-c", 0), ("demo-a", 2)]);
    // No frame is drawn with neither scanning.
    Walk::start(&f, &mut window, HOME, &ELSEWHERE_A);
    let mut walk = Walk::start(&f, &mut window, other, &REVERSED);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-c", 2)]);
    walk.finish(&f, &mut window);
    coloured(&window, &KEPT);
    arrive(&f, &mut window, other, &REVERSED, false);
    coloured(&window, &KEPT);
}

#[test]
fn the_result_of_a_scan_not_watched_looks_its_own_colours_up() {
    let f = Fixture::new("space-colour-unseen");
    let mut window = open(&f, 1120.0, 720.0);
    let other = r"C:\demo-other";
    arrive(&f, &mut window, other, &THREE, false);
    arrive(&f, &mut window, HOME, &ELSEWHERE_A, false);
    let mut walk = Walk::start(&f, &mut window, HOME, &ELSEWHERE_A);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-a", 2)]);
    // Another scan, and its result, with no frame of it.
    f.core.shared.lock().unwrap().space.loaded_scan = 1;
    arrive(&f, &mut window, other, &REVERSED, false);
    coloured(&window, &KEPT);
}

#[test]
fn the_same_place_scanned_twice_with_no_frame_between_keeps_its_colours() {
    let f = Fixture::new("space-colour-twice");
    let mut window = open(&f, 1120.0, 720.0);
    arrive(&f, &mut window, HOME, &THREE, false);
    let mut walk = Walk::start(&f, &mut window, HOME, &THREE);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-a", 0)]);
    let mut walk = Walk::start(&f, &mut window, HOME, &REVERSED);
    walk.next(&f, &mut window);
    coloured(&window, &[("demo-c", 2)]);
    walk.finish(&f, &mut window);
    coloured(&window, &KEPT);
    arrive(&f, &mut window, HOME, &REVERSED, false);
    coloured(&window, &KEPT);
}

#[test]
fn the_joined_small_parts_keep_clear_of_remembered_places() {
    let f = Fixture::new("space-colour-joined");
    f.core.platform.replace(Some(MOVING));
    let segments = Palette::dark().segments;
    let mut window = open(&f, 1120.0, 720.0);
    // demo-a is remembered in the first place and demo-g in the last.
    let six = [("demo-a", 60), ("demo-b", 50), ("demo-c", 40), ("demo-d", 30), ("demo-e", 20), ("demo-g", 10)];
    arrive(&f, &mut window, HOME, &six, false);
    arrive(&f, &mut window, HOME, &[("demo-a", 60), ("demo-g", 10)], false);
    coloured(&window, &[("demo-a", 0), ("demo-g", 5)]);
    // Many wait, so what is small is under the ring's least angle.
    let mut names: Vec<String> = ["demo-a", "demo-s", "demo-g"].map(String::from).to_vec();
    names.extend((0..40).map(|i| format!("demo-w{i:02}")));
    {
        let mut s = f.core.shared.lock().unwrap();
        s.space.scanning = Some(ScanProgress { by: ScanBy::Human, target: "demo".into(), progress: Progress::default() });
        let listed = names.iter().map(|n| (n.clone(), format!(r"{HOME}\{n}"))).collect();
        s.space.reading = Some(Reading::new(listed, true));
    }
    for (current, total) in [("demo-a", 0), ("demo-s", 1000), ("demo-g", 1020)] {
        progress(&f, current, total * GB);
        window.draw();
    }
    assert_eq!(arcs(&window), [segments[0], segments[4]]);
    // The folder of the last place arrives, and the joined parts keep their colour.
    progress(&f, "demo-w00", 1520 * GB);
    window.draw();
    assert_eq!(arcs(&window), [segments[0], segments[5], segments[4]]);
}

#[test]
fn escape_closes_a_tip_of_the_navigation_before_it_goes_back() {
    let (_f, mut window) = shown("space-tip-escape", 1120.0, 720.0);
    let into = named(&window, "AppData, ");
    window.click(&into);
    window.draw();
    assert!(heading(&window, "AppData"), "{:#?}", window.widgets);
    let at = window.widget(Lang::En.t(Msg::NavGrowth)).rect.center();
    for _ in 0..5 {
        window.frame(vec![egui::Event::PointerMoved(at)]);
    }
    assert!(window.app.tip().is_some());
    window.key(Key::Escape);
    assert!(window.app.tip().is_none() && heading(&window, "AppData"), "{:#?}", window.widgets);
    window.key(Key::Escape);
    assert!(!heading(&window, "AppData"), "the next one goes back: {:#?}", window.widgets);
}
