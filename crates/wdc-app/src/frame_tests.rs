//! The frame around every screen: the strip, the navigation, the notices, the theme, the motion
//! and the redraws.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, Key, Theme};
use wdc_core::activity::{Status, What};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::scan::Progress;

use crate::core::{ScanBy, ScanProgress, View};
use crate::platform::Settings;
use crate::testing::{until, Agent, Fixture, Widget, Window, AGENT};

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

fn last_call(f: &Fixture) -> String {
    let call = What::Call { tool: wdc_core::tools::PLAN.into(), target: String::new() };
    f.core.log.push(AGENT, call, Status::Done);
    let lang = f.core.lang();
    lang.fmt(Msg::AppLastCall, &[("call", lang.t(Msg::AppActPlan)), ("status", lang.t(Msg::AppStatusDone))])
}

/// Pause, Disconnect, language and theme are inside the window, with their names.
fn controls_are_inside(window: &Window, lang: Lang, said: &str) {
    let in_use = if lang == Lang::En { "English" } else { "Português (Brasil)" };
    let language = lang.fmt(Msg::AppLanguageIs, &[("name", in_use)]);
    let theme = [Msg::AppThemeToDark, Msg::AppThemeToLight].map(|m| lang.t(m)).into_iter().find(|t| window.find(t).is_some());
    let theme = theme.unwrap_or_else(|| panic!("{said}: no theme control"));
    for name in [lang.t(Msg::AppPauseAgent), lang.t(Msg::AppDisconnectAgent), language.as_str(), theme] {
        let w = window.widget(name);
        assert!(w.role == Role::Button && whole(window).contains_rect(w.rect), "{said} {name}: {w:?}");
    }
}

/// No text outside the page is cut; one that ends in an ellipsis is reachable whole.
fn nothing_of_the_frame_is_cut(window: &Window, content: egui::Rect, said: &str) {
    for p in window.painted.iter().filter(|p| !content.intersects(p.ink) && p.ink.is_positive()) {
        assert!(p.clip.expand(1.0).contains_rect(p.ink), "{said}: {p:?} is clipped");
        assert!(whole(window).expand(1.0).contains_rect(p.ink), "{said}: {p:?} leaves the window");
        if p.elided {
            assert!(window.widgets.iter().any(|w| w.text.contains(&p.text)), "{said}: {p:?} is not reachable whole");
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
            for (view, _, title) in VIEWS {
                let said = format!("{width} {lang:?} {view:?}");
                f.core.set_view(view);
                window.draw();
                controls_are_inside(&window, lang, &said);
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
                let title = window.all(lang.t(title)).into_iter().find(|w| w.role != Role::Tab).expect("the page's title");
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
            controls_are_inside(&window, lang, &said);
            assert!(destinations(&window).is_empty(), "{said}");
            let call = window.widgets.iter().find(|w| w.text.contains(" · ")).expect("the last call");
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
        for (view, _, _) in VIEWS {
            f.core.set_view(view);
            window.draw();
            controls_are_inside(&window, lang, &format!("320 {lang:?} {view:?}"));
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
    window.all(Lang::En.t(Msg::AppTabGrowth)).into_iter().find(|w| w.role != Role::Tab).expect("the title").rect.top()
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
        for (view, _, _) in VIEWS {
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
    let (to_light, to_dark) = (Lang::En.t(Msg::AppThemeToLight), Lang::En.t(Msg::AppThemeToDark));
    for (system, offered) in [(Theme::Light, to_dark), (Theme::Dark, to_light), (Theme::Light, to_dark)] {
        window.system_theme = Some(system);
        window.draw();
        assert!(window.find(offered).is_some(), "Windows asks for {system:?}");
    }
    // Changed here, to dark.
    window.click(to_dark);
    window.draw();
    for system in [Theme::Light, Theme::Dark, Theme::Light] {
        window.system_theme = Some(system);
        window.draw();
        assert!(window.find(to_light).is_some(), "still dark while Windows asks for {system:?}");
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

fn scanning(files: u64) -> Progress {
    Progress { dirs: 1, files, bytes_on_disk: 2048, current: "demo".into() }
}

fn start_scan(f: &Fixture) {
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
            let figures = lang.fmt(Msg::AppScanning, &[("files", "1,234"), ("size", &wdc_core::fmt::bytes(2048))]);
            let said = format!("{figures} ({})", lang.t(Msg::AppHumanScan));
            let mut window = Window::new(&f, width, height);
            for (view, _, _) in VIEWS {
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
