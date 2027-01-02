//! The frame around every screen: the strip, the navigation, the notices, the theme, the motion
//! and the redraws.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, Key, Theme};
use wdc_core::activity::{Status, What};
use wdc_core::diff::{Change, Diff, DirChange, Side};
use wdc_core::programs::{Program, Report, Scope, View as RegistryView};
use wdc_core::quarantine::Entry;
use wdc_core::rules::Class;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::Draft;
use wdc_core::scan::{DirNode, Progress, RootReport, ScanReport, Totals, NO_PARENT};
use wdc_core::system::{Kind, Status as ItemStatus, SystemItem};

use crate::core::{Loaded, ScanBy, ScanProgress, View};
use crate::platform::Settings;
use crate::testing::{until, Agent, Fixture, Painted, Widget, Window, AGENT};
use crate::ui::owns_title;

const VIEWS: [(View, Msg, Msg); 8] = [
    (View::Space, Msg::NavSpace, Msg::AppWhereIsMySpace),
    (View::Growth, Msg::NavGrowth, Msg::AppTabGrowth),
    (View::Explain, Msg::NavExplain, Msg::AppTabExplain),
    (View::Plan, Msg::NavPlan, Msg::AppPlanNoneTitle),
    (View::Quarantine, Msg::NavQuarantine, Msg::AppTabQuarantine),
    (View::System, Msg::NavSystem, Msg::AppTabSystem),
    (View::Programs, Msg::NavPrograms, Msg::AppTabPrograms),
    (View::Agent, Msg::NavAgent, Msg::AppActivity),
];

/// No destination of the navigation: opened by the gear.
const SETTINGS: (View, Msg, Msg) = (View::Settings, Msg::SettingsTitle, Msg::SettingsTitle);

const SIZES: [(f32, f32); 2] = [(1120.0, 720.0), (640.0, 400.0)];

fn current(f: &Fixture) -> View {
    f.core.shared.lock().unwrap().view
}

fn whole(window: &Window) -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, window.size)
}

/// The navigation's destinations, left to right.
fn destinations(window: &Window) -> Vec<Widget> {
    let mut found: Vec<Widget> = window.widgets.iter().filter(|w| w.role == Role::Tab).cloned().collect();
    found.sort_by(|a, b| a.rect.left().total_cmp(&b.rect.left()));
    found
}

/// The one heading of what is on screen.
fn heading(window: &Window, said: &str) -> Widget {
    let found: Vec<&Widget> = window.widgets.iter().filter(|w| w.role == Role::Heading).collect();
    assert_eq!(found.len(), 1, "{said}: {found:?}");
    found[0].clone()
}

/// The page's title is the one heading: of a screen that does not own its title, and of the
/// plan, the one in `VIEWS`.
fn page_title(window: &Window, view: View, title: Msg, lang: Lang, said: &str) -> Widget {
    let found = heading(window, said);
    if view == View::Plan || !owns_title(view) {
        assert_eq!(found.text, lang.t(title), "{said}");
    } else {
        assert!(!found.text.is_empty(), "{said}");
    }
    found
}

fn last_call(f: &Fixture) -> String {
    let call = What::Call { tool: wdc_core::tools::PLAN.into(), target: String::new() };
    f.core.log.push(AGENT, call, Status::Done);
    let lang = f.core.lang();
    lang.fmt(Msg::AppLastCall, &[("call", lang.t(Msg::AppActPlan)), ("status", lang.t(Msg::AppStatusDone))])
}

/// Pause, Disconnect and, off a decision, the gear are inside the window, with their names.
fn controls_are_inside(window: &Window, lang: Lang, gear: bool, said: &str) {
    let drawn = window.all(lang.t(Msg::SettingsTitle)).iter().any(|w| w.role == Role::Button);
    assert_eq!(drawn, gear, "{said}: the gear");
    let mut names = vec![lang.t(Msg::AppPauseAgent), lang.t(Msg::AppDisconnectAgent)];
    names.extend(gear.then(|| lang.t(Msg::SettingsTitle)));
    for name in names {
        // The button of that name, not the heading Settings has by the gear's.
        let w = window.all(name).into_iter().find(|w| w.role == Role::Button).unwrap_or_else(|| panic!("{said}: no button {name}"));
        assert!(w.role == Role::Button && whole(window).contains_rect(w.rect), "{said} {name}: {w:?}");
    }
}

/// No text outside the page is cut; one that ends in an ellipsis is reachable whole.
fn nothing_of_the_frame_is_cut(window: &Window, content: egui::Rect, said: &str) {
    for p in window.painted.iter().filter(|p| !content.intersects(p.ink) && p.ink.is_positive()) {
        assert!(p.clip.expand(1.0).contains_rect(p.ink), "{said}: {p:?} is clipped");
        assert!(whole(window).expand(1.0).contains_rect(p.ink), "{said}: {p:?} leaves the window");
        if p.elided {
            assert!(window.reachable(p), "{said}: {p:?} is not reachable whole");
        }
    }
}

#[test]
fn every_screen_has_the_strip_and_the_navigation_whole_in_both_sizes_and_languages() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("frame-all-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let _agent = Agent::connect(&f);
            let call = last_call(&f);
            let mut window = Window::new(&f, width, height);
            for (view, _, title) in VIEWS.into_iter().chain([SETTINGS]) {
                let said = format!("{width} {lang:?} {view:?}");
                f.core.set_view(view);
                window.draw();
                controls_are_inside(&window, lang, true, &said);
                let second = window.widget(&call);
                assert!(whole(&window).contains_rect(second.rect), "{said}: {second:?}");

                let tabs = destinations(&window);
                let names: Vec<&str> = tabs.iter().map(|w| w.text.as_str()).collect();
                assert_eq!(names, VIEWS.map(|(_, name, _)| lang.t(name)), "{said}");
                for (tab, (to, name, _)) in tabs.iter().zip(VIEWS) {
                    assert_eq!(tab.selected, Some(to == view), "{said} {name:?}");
                    assert!(whole(&window).contains_rect(tab.rect), "{said}: {tab:?}");
                    // Its name is written whole, under the icon.
                    let written = window.painted.iter().find(|p| p.text == lang.t(name) && tab.rect.contains_rect(p.ink));
                    assert!(written.is_some_and(|p| !p.elided), "{said} {name:?}: {written:?}");
                }
                let title = page_title(&window, view, title, lang, &said);
                let content = egui::Rect::from_min_max(egui::pos2(0.0, title.rect.bottom()), egui::pos2(width, tabs[0].rect.top() - 4.0));
                nothing_of_the_frame_is_cut(&window, content, &said);
            }
        }
    }
}

#[test]
fn a_request_has_the_strip_whole_and_no_navigation() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("frame-request-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let mut agent = Agent::connect(&f);
            let plan = f.long_plan(1);
            agent.apply(&plan, false);
            f.open_id();
            let mut window = Window::new(&f, width, height);
            window.draw();
            let said = format!("{width} {lang:?} request");
            controls_are_inside(&window, lang, false, &said);
            assert!(destinations(&window).is_empty(), "{said}");
            heading(&window, &said);
            // By its status: a small window's rows of the request have a " · " of their own.
            let waits = lang.t(Msg::AppStatusWaitingForYou);
            let call = window.widgets.iter().find(|w| w.text.ends_with(&format!(" \u{b7} {waits}"))).expect("the last call");
            assert!(whole(&window).contains_rect(call.rect), "{said}: {call:?}");
            let strip = egui::Rect::from_min_max(egui::pos2(0.0, call.rect.bottom() + 4.0), egui::pos2(width, height));
            nothing_of_the_frame_is_cut(&window, strip, &said);
            f.core.disconnect_agent();
            assert!(agent.result().is_err());
        }
    }
}

#[test]
fn the_smallest_enlarged_window_keeps_every_control_of_the_frame() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("frame-tiny-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        let _agent = Agent::connect(&f);
        let mut window = Window::new(&f, 320.0, 200.0);
        for (view, _, title) in VIEWS.into_iter().chain([SETTINGS]) {
            f.core.set_view(view);
            window.draw();
            page_title(&window, view, title, lang, &format!("320 {lang:?} {view:?}"));
            controls_are_inside(&window, lang, true, &format!("320 {lang:?} {view:?}"));
            let tabs = destinations(&window);
            assert_eq!(tabs.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), VIEWS.map(|(_, name, _)| lang.t(name)));
            assert!(tabs.iter().all(|w| whole(&window).contains_rect(w.rect)), "{lang:?} {view:?}: {tabs:?}");
        }
    }
}

#[test]
fn the_keyboard_zoom_stops_where_the_window_would_be_under_320_by_200() {
    let f = Fixture::new("frame-zoom");
    let mut window = Window::new(&f, 336.0, 210.0);
    window.draw();
    let plus = egui::Event::Key { key: Key::Plus, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
    window.frame(vec![plus]);
    window.frame(Vec::new());
    let zoom = f.core.context().zoom_factor();
    assert!(zoom > 1.0 && zoom <= 1.0501, "{zoom}");
}

#[test]
fn the_plug_of_the_strip_is_level_with_the_middle_of_both_lines() {
    for (width, height) in SIZES {
        let f = Fixture::new(&format!("frame-plug-{width}"));
        let _agent = Agent::connect(&f);
        let call = last_call(&f);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let second = window.widget(&call).rect;
        let name = window.widgets.iter().find(|w| w.text.contains(AGENT) && w.rect.bottom() <= second.top() + 0.5).expect("the name").rect;
        let glyph = crate::ui::kit::Icon::Plug.glyph().to_string();
        let plug = window.painted.iter().find(|p| p.text == glyph && p.ink.top() < second.bottom() && p.ink.right() < name.left() + 1.0).expect("the plug");
        let middle = (name.top() + second.bottom()) / 2.0;
        assert!((plug.ink.center().y - middle).abs() <= 1.0, "{width}: {} {middle}", plug.ink.center().y);
    }
}

#[test]
fn the_navigation_is_walked_with_the_keyboard_alone() {
    for (width, height) in SIZES {
        let f = Fixture::new(&format!("frame-keys-{width}"));
        let mut window = Window::new(&f, width, height);
        window.draw();
        let tabs = destinations(&window);
        let in_the_navigation = |window: &Window, id: Option<egui::Id>| {
            let rect = window.rect_of(id.expect("a focus"));
            tabs.iter().position(|t| t.rect.contains(rect.center()))
        };
        // Tab enters at the screen in use.
        window.tab_to(tabs[0].rect.center());
        for n in (1..VIEWS.len()).chain([0]) {
            window.key(Key::ArrowRight);
            assert!(current(&f) == VIEWS[n].0, "{width}: Right to {n}");
            assert_eq!(in_the_navigation(&window, window.focused()), Some(n), "{width}: the focus follows");
            assert_eq!(destinations(&window)[n].selected, Some(true));
        }
        window.key(Key::ArrowLeft);
        assert!(current(&f) == View::Agent, "{width}: Left goes round");
        // Tab leaves it at once: the destinations after the one in use are not stops.
        window.key(Key::ArrowRight);
        let focus = window.focused().expect("a focus");
        assert!(current(&f) == View::Space && in_the_navigation(&window, Some(focus)) == Some(0), "{width}");
        window.key(Key::Tab);
        assert_ne!(window.focused(), Some(focus));
        assert_eq!(window.focused().and_then(|id| in_the_navigation(&window, Some(id))), None, "{width}: Tab leaves");
        assert!(current(&f) == View::Space);
    }
}

fn settings(animations: bool, software: bool) -> Option<Settings> {
    Some(Settings { animations, contrast: None, software })
}

fn title_top(window: &Window) -> f32 {
    heading(window, "growth").rect.top()
}

#[test]
fn a_screen_the_person_opens_rises_into_place_only_where_motion_is_allowed() {
    for (name, animations, software, moves) in [("on", true, false, true), ("reduced", false, false, false), ("software", true, true, false)] {
        let f = Fixture::new(&format!("frame-entrance-{name}"));
        f.core.platform.replace(settings(animations, software));
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        f.core.set_view(View::Growth);
        window.frame(Vec::new());
        // Readable from the first frame.
        assert!(window.shows(Lang::En.t(Msg::AppGrowthNone)), "{name}");
        let first = title_top(&window);
        window.draw();
        assert_eq!(first > title_top(&window) + 1.0, moves, "{name}: {first} {}", title_top(&window));
        assert_eq!(window.frame(Vec::new()), Duration::MAX, "{name}: it ends");
    }
}

#[test]
fn no_screen_with_nothing_open_asks_for_frames_once_it_is_still() {
    for (name, animations, software) in [("on", true, false), ("reduced", false, false), ("software", true, true)] {
        let f = Fixture::new(&format!("frame-still-{name}"));
        f.core.platform.replace(settings(animations, software));
        let _agent = Agent::connect(&f);
        last_call(&f);
        let mut window = Window::new(&f, 1120.0, 720.0);
        for (view, _, _) in VIEWS.into_iter().chain([SETTINGS]) {
            f.core.set_view(view);
            if view == View::Quarantine {
                // Its look for Windows Hello, on a thread of its own, asks for a frame when done.
                until("the look for Windows Hello", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
            }
            window.draw();
            for _ in 0..3 {
                assert_eq!(window.frame(Vec::new()), Duration::MAX, "{name} {view:?}");
            }
        }
    }
}

#[test]
fn the_theme_follows_windows_until_it_is_changed_here() {
    let f = Fixture::new("frame-theme");
    let mut window = Window::new(&f, 1120.0, 720.0);
    let (option, dark) = (Lang::En.t(Msg::SettingsThemeSystem), Lang::En.t(Msg::SettingsThemeDark));
    // By its role: the dock has a destination of the same name.
    let chosen = |window: &Window| window.all(option).into_iter().find(|w| w.role == Role::RadioButton).expect("the option").checked;
    f.core.open_settings();
    for system in [Theme::Light, Theme::Dark, Theme::Light] {
        window.system_theme = Some(system);
        window.draw();
        assert_eq!(f.core.context().theme(), system, "Windows asks for {system:?}");
        assert_eq!(chosen(&window), Some(true), "Windows asks for {system:?}");
    }
    // Changed here, to dark.
    window.click(dark);
    window.draw();
    for system in [Theme::Light, Theme::Dark, Theme::Light] {
        window.system_theme = Some(system);
        window.draw();
        assert_eq!(window.widget(dark).checked, Some(true), "still dark while Windows asks for {system:?}");
        assert_eq!(f.core.context().theme(), Theme::Dark, "{system:?}");
    }
}

#[test]
fn a_request_put_off_is_not_answered_and_its_rows_count_only_on_screen() {
    let f = Fixture::new("frame-later");
    f.core.set_view(View::Agent);
    let plan = f.long_plan(48);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, true);
    f.open_id();
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    let unseen = || f.card().expect("still open").seen.unseen();
    let at_first = unseen();
    window.click(Lang::En.t(Msg::AppDecideLater));
    window.draw();
    assert!(current(&f) == View::Agent);
    f.core.fake.advance(Duration::from_millis(500));
    for key in [Key::PageDown, Key::End, Key::Enter] {
        window.key(key);
    }
    assert_eq!(unseen(), at_first, "nothing is seen from another screen");
    assert!(f.card().is_some_and(|c| !c.busy) && f.messages().is_empty());
    assert!(window.shows("waits for your answer"));
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

pub(crate) fn scanning(files: u64) -> Progress {
    Progress { dirs: 1, files, bytes_on_disk: 2048, current: "demo".into() }
}

pub(crate) fn start_scan(f: &Fixture) {
    let sp = ScanProgress { by: ScanBy::Human, target: "demo".into(), progress: scanning(0) };
    f.core.shared.lock().unwrap().space.scanning = Some(sp);
}

#[test]
fn a_scan_is_named_on_every_screen_with_its_figures() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("frame-scan-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            start_scan(&f);
            f.core.scan_progress(&scanning(1234));
            let figures = lang.fmt(Msg::AppScanning, &[("files", &wdc_core::fmt::count(lang, 1234)), ("size", &wdc_core::fmt::bytes(lang, 2048))]);
            let said = format!("{figures} ({})", lang.t(Msg::AppHumanScan));
            let mut window = Window::new(&f, width, height);
            for (view, _, _) in VIEWS.into_iter().chain([SETTINGS]) {
                f.core.set_view(view);
                // Settled or not: the scan's own wait is pending.
                for _ in 0..4 {
                    window.frame(Vec::new());
                }
                let found = window.all(&said);
                assert_eq!(found.len(), 1, "{width} {lang:?} {view:?}: {:#?}", window.widgets);
                assert!(whole(&window).contains_rect(found[0].rect), "{width} {lang:?} {view:?}: {found:?}");
            }
        }
    }
}

/// Something long on every screen: what each draws when it has the most to say.
pub(crate) fn fill_every_screen(f: &Fixture) {
    let cache = f.cache("CachedData");
    f.core.call_tool("explain", &serde_json::json!({ "path": cache.to_string_lossy() }), &AtomicBool::new(false)).unwrap();
    let long = |n: usize| format!(r"C:\Users\demo\AppData\Local\demo-folder-with-a-rather-long-name-{n:02}");
    for n in 0..12 {
        f.core.log.push(AGENT, What::Call { tool: wdc_core::tools::TREE.into(), target: long(n) }, Status::Done);
    }
    let dir = |name: String, parent| DirNode { name, parent, depth: 0, bytes: 10, files: 1, own_bytes: 0, own_files: 0 };
    let dirs: Vec<DirNode> = std::iter::once(dir(long(0), NO_PARENT)).chain((1..30).map(|n| dir(long(n), 0))).collect();
    let root = RootReport { path: long(0), node: Some(0), bytes_on_disk: 10, files: 1, is_link: false, error: None };
    let report = ScanReport {
        started_unix_ms: 0,
        duration_ms: 0,
        roots: vec![root],
        totals: Totals::default(),
        dirs,
        top_files: vec![],
        links: vec![],
        errors: vec![],
        excluded: vec![],
        cancelled: false,
        large_files: vec![],
    };
    let side = Side { snapshot: "demo".into(), created: "2030-01-01T03:04:05Z".into(), bytes_on_disk: 1, files: 1 };
    let change = |n| DirChange {
        path: long(n),
        change: Change::Grown,
        old_bytes: 0,
        new_bytes: 0,
        delta_bytes: 1 << 30,
        old_files: 0,
        new_files: 0,
        rule: None,
        unknown: false,
    };
    let diff = Diff {
        from: side.clone(),
        to: side,
        roots: vec![long(0)],
        delta_bytes: 1 << 30,
        dirs: (0..30).map(change).collect(),
        files: vec![],
        more: 3,
        min_bytes: 1,
    };
    let items = (0..12)
        .map(|n| SystemItem {
            kind: Kind::CrashDumps,
            name: "demonstration".into(),
            path: Some(long(n)),
            bytes: Some(1 << 30),
            items: None,
            status: ItemStatus::Measured,
            managed_by: "demonstration".into(),
            note: None,
        })
        .collect();
    let program = |n| Program {
        key_name: long(n),
        scope: Scope::User,
        view: RegistryView::X64,
        name: format!("Demo program with a rather long name, number {n}"),
        publisher: Some("Demo publisher".into()),
        version: Some("1.0.0".into()),
        install_date: Some("2030-01-02".into()),
        reported_size_bytes: Some(1 << 30),
        install_location: None,
        uninstall_command: Some(format!(r#""{}\uninstall.exe" /S"#, long(n))),
        quiet_uninstall_command: None,
    };
    let programs = Report { programs: (0..6).map(program).collect(), ..Default::default() };
    let held = |n: usize| Entry {
        id: format!("demo-{n:02}"),
        plan_hash: "demo".into(),
        original: long(n),
        stored: long(n),
        file_id: n.to_string(),
        is_dir: true,
        rule_id: "vscode-caches".into(),
        class: Class::RegenerableCache,
        bytes_on_disk: 1_000_000,
        expected_freed_bytes: 1_000_000,
        moved_at: 0,
        explained: true,
    };
    wdc_core::quarantine::record(&f.data, &(0..12).map(held).collect::<Vec<_>>()).unwrap();
    {
        let mut s = f.core.shared.lock().unwrap();
        let children = Arc::new(report.children_index());
        s.space.loaded = Some(Loaded { report: Arc::new(report), children, real: Default::default() });
        s.growth.diff = Some(Ok(Arc::new(diff)));
        s.system.items = Some(Arc::new(items));
        s.programs.report = Some(Arc::new(programs));
        s.quarantine.hello = Some(true);
    }
    f.core.refresh_quarantine();
    until("the held list", || f.core.shared.lock().unwrap().quarantine.listing().items.len() == 12);
}

/// The handle of a vertical scroll bar beside what `clip` shows.
fn has_scroll_bar(window: &Window, clip: egui::Rect) -> bool {
    let width = crate::ui::kit::scroll_style().bar_width;
    window.shapes.iter().any(|s| match &s.shape {
        egui::Shape::Rect(r) => {
            (r.rect.width() - width).abs() < 0.5
                && r.rect.height() > width
                && (r.rect.center().x - clip.right()).abs() <= 16.0
                && clip.y_range().contains(r.rect.center().y)
        }
        _ => false,
    })
}

/// Nothing is past a side of the window, and what is above or below what shows has a scroll bar
/// beside it.
fn nothing_is_lost(window: &Window, said: &str) {
    let screen = whole(window);
    for p in window.painted.iter().filter(|p| p.ink.is_positive() && p.clip.intersects(p.ink)) {
        let (left, right) = (p.clip.left().max(0.0) - 1.0, p.clip.right().min(screen.right()) + 1.0);
        assert!(p.ink.left() >= left && p.ink.right() <= right, "{said}: cut at a side: {p:?}");
        // A list's own edge cuts a line by a point or two as it scrolls; so does a window's.
        let shows = p.clip.intersect(screen).expand(1.0);
        if !shows.contains_rect(p.ink) {
            assert!(has_scroll_bar(window, p.clip.intersect(screen)), "{said}: cut with no scroll bar: {p:?}");
        }
        if p.elided {
            assert!(window.reachable(p), "{said}: {p:?} is not reachable whole");
        }
    }
    for w in window.widgets.iter().filter(|w| !screen.expand(1.0).contains_rect(w.rect) && w.rect.is_positive()) {
        assert!(w.rect.left() >= -1.0 && w.rect.right() <= screen.right() + 1.0, "{said}: past a side: {w:?}");
        let beside = window.painted.iter().any(|p| p.clip.x_range().intersects(w.rect.x_range()) && has_scroll_bar(window, p.clip.intersect(screen)));
        assert!(beside, "{said}: outside the window with no scroll bar: {w:?}");
    }
}

#[test]
fn every_screen_of_an_enlarged_window_keeps_its_content_within_reach() {
    // 640x400 at 150% and at 200%.
    for (width, height) in [(427.0, 267.0), (320.0, 200.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("frame-content-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            f.hello(true);
            fill_every_screen(&f);
            let mut window = Window::new(&f, width, height);
            for (view, _, _) in VIEWS.into_iter().chain([SETTINGS]) {
                f.core.set_view(view);
                window.draw();
                nothing_is_lost(&window, &format!("{width} {lang:?} {view:?}"));
            }
            // The plan screen once more, with a draft on it.
            let draft = Draft { plan: f.mixed_plan(12), not_included: vec![] };
            f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
            f.core.set_view(View::Plan);
            window.draw();
            heading(&window, &format!("{width} {lang:?} drafted"));
            assert_eq!(window.rows().len(), 12, "{:#?}", window.widgets);
            nothing_is_lost(&window, &format!("{width} {lang:?} drafted"));
        }
    }
}

#[test]
fn the_strips_last_call_is_the_connected_agents() {
    let f = Fixture::new("frame-last-call");
    let _agent = Agent::connect(&f);
    f.core.log.push(AGENT, What::Call { tool: wdc_core::tools::TREE.into(), target: "demo-own".into() }, Status::Done);
    f.core.log.push("Another Agent", What::Call { tool: wdc_core::tools::TREE.into(), target: "demo-other".into() }, Status::Done);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert!(window.shows("demo-own") && !window.shows("demo-other"), "{:#?}", window.widgets);
}

#[test]
fn a_plan_being_drafted_or_that_failed_has_one_heading() {
    for (width, height) in SIZES {
        let f = Fixture::new(&format!("frame-plan-headings-{width}"));
        let mut window = Window::new(&f, width, height);
        f.core.set_view(View::Plan);
        f.core.shared.lock().unwrap().plan.drafting = 1;
        window.draw();
        assert_eq!(heading(&window, "drafting").text, Lang::En.t(Msg::AppPlanDrafting));
        {
            let mut s = f.core.shared.lock().unwrap();
            s.plan.drafting = 0;
            s.plan.draft = Some(Err("demonstration".into()));
        }
        window.draw();
        assert_eq!(heading(&window, "failed").text, Lang::En.t(Msg::AppPlanFailed));
    }
}

/// The confirmation's own title is the heading; with the red line under it, it keeps the list
/// clear of the strip's tooltips.
#[test]
fn no_tooltip_of_the_strips_buttons_reaches_a_confirmations_list() {
    for (width, height) in SIZES {
        let f = Fixture::new(&format!("frame-confirm-tip-{width}"));
        // With an agent the strip's buttons are on, and have their tooltips.
        let _agent = Agent::connect(&f);
        f.hello(true);
        fill_every_screen(&f);
        f.core.set_view(View::Quarantine);
        f.core.start_delete(true);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        let mut window = Window::new(&f, width, height);
        window.draw();
        let button = window.hover(Lang::En.t(Msg::AppPauseAgent));
        // It comes once the pointer rests.
        for _ in 0..10 {
            window.frame(Vec::new());
        }
        let tip = window.tooltip(&button);
        let list = window.app.confirm_visible();
        assert!(list.is_positive() && !tip.intersects(list), "{width}: {tip:?} over {list:?}");
        let found = heading(&window, "confirmation").text;
        assert!(found.starts_with("Delete ") && found.ends_with(" for good"), "{width}: {found}");
    }
}

/// What counts as seen does not change with the focus, whose ring lies over a row's edge.
#[test]
fn the_focus_ring_changes_nothing_of_what_counts_as_seen() {
    for (width, height) in SIZES {
        let f = Fixture::new(&format!("frame-ring-seen-{width}"));
        let mut agent = Agent::connect(&f);
        agent.apply(&f.mixed_plan(17), false);
        f.open_id();
        let mut window = Window::new(&f, width, height);
        window.draw();
        // The first row the list shows, and the last, which its foot cuts or nearly.
        for edge in [false, true] {
            let list = window.app.request_visible();
            let mut rows = window.rows();
            rows.retain(|w| w.rect.intersect(list).is_positive());
            let row = if edge { rows.last() } else { rows.first() }.expect("a row").rect.intersect(list);
            window.tab_to(row.center());
            window.draw();
            // With what the list's texts are cut to, which is what counts as shown.
            let seen = |window: &Window| {
                let list = window.app.request_visible();
                let cut = window.painted.iter().filter(|p| list.expand(1.0).contains_rect(p.clip)).map(|p| p.clip);
                (list, cut.reduce(egui::Rect::union), f.card().expect("open").seen.unseen())
            };
            let with = seen(&window);
            let focus = window.focused().expect("a focus");
            f.core.context().memory_mut(|m| m.surrender_focus(focus));
            window.draw();
            assert_eq!(seen(&window), with, "{width} {edge}");
        }
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }
    for (width, height) in SIZES {
        let f = Fixture::new(&format!("frame-ring-confirm-{width}"));
        f.hello(true);
        fill_every_screen(&f);
        f.core.set_view(View::Quarantine);
        f.core.start_delete(true);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        let mut window = Window::new(&f, width, height);
        window.draw();
        let unseen = |window: &Window| {
            let s = f.core.shared.lock().unwrap();
            (window.app.confirm_visible(), s.quarantine.confirm.as_ref().expect("open").card().unseen)
        };
        let cancel = window.widget(Lang::En.t(Msg::AppCancel)).rect;
        window.tab_to(cancel.center());
        window.draw();
        let with = unseen(&window);
        let focus = window.focused().expect("a focus");
        f.core.context().memory_mut(|m| m.surrender_focus(focus));
        window.draw();
        assert_eq!(unseen(&window), with, "{width}");
        let id = f.core.shared.lock().unwrap().quarantine.confirm.as_ref().expect("open").id;
        f.core.cancel_delete(id);
    }
}

#[test]
fn a_cut_text_is_reachable_by_its_name_or_by_the_whole_it_was_declared_for() {
    let f = Fixture::new("frame-shortened");
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    let at = egui::Rect::from_min_size(egui::pos2(10.0, 100.0), egui::vec2(80.0, 16.0));
    let cut = Painted { text: r"Explained pip\Cache".into(), ink: at, clip: at, elided: true };
    let widget = |text: &str, rect| Widget { text: text.into(), rect, disabled: false, role: Role::Button, selected: None, checked: None, expanded: None, description: None, value: None, presses: false, live: false };
    let (here, elsewhere) = (at.expand(4.0), at.translate(egui::vec2(0.0, 200.0)));
    let whole = r"Explained C:\Users\demo\pip\Cache";
    let declared = vec![(cut.text.clone(), whole.to_string())];
    let mut says = |names: Vec<Widget>, declared: &[(String, String)]| {
        window.widgets = names;
        window.declared = declared.to_vec();
        window.reachable(&cut)
    };
    assert!(says(vec![widget(&format!("Demo. {}", cut.text), elsewhere)], &[]), "a name holds it");
    assert!(says(vec![widget(&format!("{whole}, 1 GB"), here)], &declared), "declared");
    assert!(!says(vec![widget(whole, here)], &[]), "not declared");
    assert!(!says(vec![widget(whole, here)], &[("another short form".into(), whole.into())]), "another one declared");
    assert!(!says(vec![widget(r"Explained, C:\Users\demo\pip, Cache", here)], &declared), "only its pieces");
    assert!(!says(vec![widget(whole, elsewhere)], &declared), "the whole is elsewhere");
    let half = here.translate(egui::vec2(here.width() / 2.0, 0.0));
    assert!(!says(vec![widget(whole, half)], &declared), "half of the ink is outside it");
}

/// A declaration holds for the frame it was made in and no longer.
#[test]
fn a_short_form_is_declared_for_one_frame() {
    let ctx = egui::Context::default();
    let mut seen = Vec::new();
    for declare in [Some("short"), Some("another"), None] {
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            if let Some(short) = declare {
                crate::ui::kit::text::shortened(ui, short, "the whole");
            }
            seen.push(crate::ui::kit::text::declared(ui));
        });
        out.drop_without_applying_deltas();
    }
    let said = |short: &str| vec![(short.to_string(), "the whole".to_string())];
    assert_eq!(seen, [said("short"), said("another"), vec![]]);
}

/// A title cut at its rows, or drawn as a short form, is read whole where it stands.
#[test]
fn a_title_declares_its_short_form_itself() {
    use crate::ui::kit::text::{declared, title, TitleOptions};

    let f = Fixture::new("frame-title-short");
    let mut window = Window::new(&f, 640.0, 400.0);
    let ctx = egui::Context::default();
    ctx.set_fonts(crate::ui::kit::fonts::definitions());
    ctx.enable_accesskit();
    let long = "Explained `C:\\Users\\demo\\pip\\Cache` with all of what stands under it";
    let short = r"Explained pip\Cache";
    let full = r"Explained C:\Users\demo\pip\Cache";
    for (text, spoken, max_rows, width) in [(long, full, Some(1), 200.0), (short, full, Some(1), 600.0)] {
        let mut said = Vec::new();
        let mut id = egui::Id::unique("none");
        let mut ink = egui::Rect::NOTHING;
        for _ in 0..2 {
            let input = egui::RawInput { screen_rect: Some(whole(&window)), ..Default::default() };
            let out = ctx.run_ui(input, |ui| {
                ui.set_width(width);
                let options = TitleOptions { spoken: Some(spoken), max_rows, ..Default::default() };
                id = title(ui, crate::ui::kit::Density::Regular, text, options).id;
                said = declared(ui);
            });
            let update = out.platform_output.accesskit_update.as_ref().expect("accesskit");
            let node = &update.nodes.iter().find(|n| n.0 == id.accesskit_id()).expect("the node").1;
            let b = node.bounds().expect("bounds");
            let rect = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
            let name = node.label().expect("a name").to_string();
            window.widgets = vec![Widget { text: name, rect, disabled: false, role: Role::Heading, selected: None, checked: None, expanded: None, description: None, value: None, presses: false, live: false }];
            window.painted = out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    ink = t.visual_bounding_rect();
                    Some(Painted { text: t.galley.job.text.clone(), ink, clip: s.clip_rect, elided: t.galley.elided })
                }
                _ => None,
            }).collect();
            out.drop_without_applying_deltas();
        }
        window.declared = said;
        let drawn = window.painted[0].clone();
        assert_eq!(drawn.elided, width < 600.0, "{text}: {drawn:?}");
        assert!(!drawn.text.contains('`'), "{drawn:?}");
        assert!(window.reachable(&drawn), "{text}: {drawn:?} {:?}", window.declared);
    }
}

/// A confirmation has one heading at every size: its own title.
#[test]
fn a_confirmation_has_one_heading_at_every_size() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("frame-confirm-heading-{width}"));
        f.hello(true);
        fill_every_screen(&f);
        f.core.set_view(View::Quarantine);
        f.core.start_delete(true);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        let mut window = Window::new(&f, width, height);
        window.draw();
        let found = heading(&window, &format!("{width}")).text;
        assert!(found.starts_with("Delete ") && found.ends_with(" for good"), "{width}: {found}");
        let id = f.core.shared.lock().unwrap().quarantine.confirm.as_ref().expect("open").id;
        f.core.cancel_delete(id);
    }
}

#[test]
fn no_text_offers_to_be_invoked_every_button_does_and_text_is_still_selected() {
    let f = Fixture::new("frame-invoke");
    let _agent = Agent::connect(&f);
    last_call(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    let (mut texts, mut buttons, mut wrong) = (0, 0, Vec::new());
    for (view, _, _) in VIEWS.into_iter().chain([SETTINGS]) {
        f.core.set_view(view);
        window.draw();
        for w in &window.widgets {
            match w.role {
                Role::Label | Role::Heading => texts += 1,
                Role::Button => buttons += 1,
                _ => continue,
            }
            if w.presses != (w.role == Role::Button) {
                wrong.push(format!("{view:?}: {:?} {:?} presses: {}", w.role, w.text, w.presses));
            }
        }
    }
    assert!(texts > 20 && buttons > 20 && wrong.is_empty(), "{texts} texts, {buttons} buttons: {wrong:#?}");

    // The strip's name of the agent, dragged over and copied.
    let name = window.widgets.iter().find(|w| w.role == Role::Label && w.text.contains(AGENT)).expect("the name").rect;
    let from = egui::pos2(name.left() + 1.0, name.center().y);
    let to = egui::pos2(name.right() - 1.0, name.center().y);
    window.wait(1.0);
    window.pointer(from, true);
    window.frame(vec![egui::Event::PointerMoved(to)]);
    window.pointer(to, false);
    window.frame(vec![egui::Event::Copy]);
    let copied = window.copied.last().expect("something copied");
    assert!(copied.contains(AGENT), "{copied:?}");
}

#[test]
fn the_strip_says_the_connected_agents_last_call_and_none_once_it_has_gone() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("frame-gone-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let agent = Agent::connect(&f);
            let call = last_call(&f);
            let mut window = Window::new(&f, width, height);
            window.draw();
            assert!(window.shows(&call), "{:#?}", window.widgets);
            drop(agent);
            until("the agent to be gone", || f.core.control.state().client.is_none());
            window.draw();
            assert!(window.shows(lang.t(Msg::AppNoAgent)) && !window.shows(&call), "{width} {lang:?}: {:#?}", window.widgets);
        }
    }
}
