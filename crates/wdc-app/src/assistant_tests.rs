//! The assistant: how it opens and closes, where it stands, that it is never on a decision and
//! that nothing under it counts as seen.

use std::time::Duration;

use eframe::egui::{self, accesskit::Role, pos2, vec2, Event, Key, Modifiers, Pos2, Rect};
use wdc_core::i18n::{Lang, Msg};
use wdc_testkit::guard_assert;

use crate::core::notice::{Asked, Who, Why};
use crate::core::View;
use crate::platform::{Settings, SystemColors};
use crate::testing::*;
use crate::ui::{uncovered, Layout};

const NEVER: Duration = Duration::MAX;

fn machine(f: &Fixture, animations: bool, contrast: Option<SystemColors>) {
    f.core.platform.replace(Some(Settings { animations, contrast, software: false }));
}

/// A fixture on a machine that moves nothing.
fn fixture(name: &str, lang: Lang) -> Fixture {
    let f = Fixture::new(name);
    *f.core.lang.lock().unwrap() = lang;
    machine(&f, false, None);
    f
}

fn open(f: &Fixture, width: f32, height: f32) -> Window {
    let mut window = Window::new(f, width, height);
    window.draw();
    window
}

fn press(window: &mut Window, key: Key, repeat: bool) -> Duration {
    let event = |pressed| Event::Key { key, physical_key: None, pressed, repeat, modifiers: Modifiers::NONE };
    window.frame(vec![event(true)]);
    window.frame(vec![event(false)]);
    window.frame(Vec::new())
}

fn f1(window: &mut Window) {
    press(window, Key::F1, false);
    window.draw();
}

fn panel(window: &Window) -> Option<Rect> {
    match window.app.assistant() {
        Layout::Closed => None,
        Layout::Beside(r) | Layout::Over(r) | Layout::Fill(r) | Layout::Docked(r) => Some(r),
    }
}

fn en(msg: Msg) -> &'static str {
    Lang::En.t(msg)
}

/// The widget of this name, of the panel or the tile.
fn named(window: &Window, name: &str) -> Widget {
    window.find(name).unwrap_or_else(|| panic!("no {name}: {:#?}", window.widgets)).clone()
}

fn click(window: &mut Window, name: &str) {
    let at = named(window, name).rect.center();
    // Past the double click of whatever was clicked before.
    window.wait(1.0);
    window.click_at(at);
    window.draw();
}

fn focus_is_on(window: &Window, name: &str) -> bool {
    let at = named(window, name).rect;
    window.focused().is_some_and(|id| window.rect_of(id).center().distance(at.center()) < 1.0)
}

fn drag(window: &mut Window, from: Pos2, to: Pos2) {
    window.wait(1.0);
    window.pointer(from, true);
    window.frame(vec![Event::PointerMoved(from.lerp(to, 0.5))]);
    window.frame(vec![Event::PointerMoved(to)]);
    window.pointer(to, false);
    window.draw();
}

/// A point of the panel's bar that no button covers.
fn bar(window: &Window) -> Pos2 {
    let title = |w: &&Widget| w.role == Role::Label && (w.text == en(Msg::AssistTitle) || w.text == Lang::PtBr.t(Msg::AssistTitle));
    window.widgets.iter().find(title).expect("the bar's title").rect.center()
}

#[test]
fn the_tile_and_f1_open_and_close_it_and_the_focus_goes_in_and_back() {
    let f = fixture("assist-open", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    assert_eq!(window.app.assistant(), Layout::Closed);
    assert_eq!(named(&window, en(Msg::AssistOpen)).expanded, Some(false));
    click(&mut window, en(Msg::AssistOpen));
    assert!(matches!(window.app.assistant(), Layout::Beside(_)), "{:?}", window.app.assistant());
    assert_eq!(named(&window, en(Msg::AssistOpen)).expanded, Some(true));
    assert!(focus_is_on(&window, en(Msg::AssistQScan)), "the first control of its body");
    click(&mut window, en(Msg::AssistClose));
    assert_eq!(window.app.assistant(), Layout::Closed);
    assert!(focus_is_on(&window, en(Msg::AssistOpen)), "the panel had the focus: the tile gets it");

    f1(&mut window);
    assert!(panel(&window).is_some() && focus_is_on(&window, en(Msg::AssistQScan)));
    f1(&mut window);
    assert_eq!(window.app.assistant(), Layout::Closed);
    assert!(focus_is_on(&window, en(Msg::AssistOpen)));

    // Held down, once.
    let event = |pressed, repeat| Event::Key { key: Key::F1, physical_key: None, pressed, repeat, modifiers: Modifiers::NONE };
    window.frame(vec![event(true, false)]);
    for _ in 0..5 {
        window.frame(vec![event(true, true)]);
    }
    window.frame(vec![event(false, false)]);
    window.draw();
    assert!(panel(&window).is_some(), "once for a press, however long it is held");

    // Closed while the focus is elsewhere, it stays there.
    let tab = window.tab_to_named(Lang::En.t(Msg::SettingsTitle));
    f1(&mut window);
    assert_eq!(window.app.assistant(), Layout::Closed);
    assert_eq!(window.focused(), Some(tab));
}

#[test]
fn escape_closes_a_tip_then_the_menu_then_the_panel_then_what_it_did_before() {
    let f = fixture("assist-escape", Lang::En);
    f.core.open_settings();
    let mut window = open(&f, 1120.0, 720.0);
    let settings = |f: &Fixture| f.core.shared.lock().unwrap().view == View::Settings;
    f1(&mut window);
    // A tip comes up over the tile while the focus is in the panel.
    let tile = named(&window, en(Msg::AssistOpen)).rect.center();
    for _ in 0..6 {
        window.frame(vec![Event::PointerMoved(tile)]);
    }
    assert!(window.app.tip().is_some(), "the tile's tip");
    press(&mut window, Key::Escape, false);
    assert!(window.app.tip().is_none() && panel(&window).is_some() && settings(&f), "the tip alone");

    click(&mut window, en(Msg::AssistMove));
    assert!(window.find(en(Msg::AssistCentre)).is_some());
    press(&mut window, Key::Escape, false);
    window.draw();
    assert!(window.find(en(Msg::AssistCentre)).is_none() && panel(&window).is_some() && settings(&f), "the menu alone");
    assert!(focus_is_on(&window, en(Msg::AssistMove)), "back on the grip");

    let event = |pressed, repeat| Event::Key { key: Key::Escape, physical_key: None, pressed, repeat, modifiers: Modifiers::NONE };
    window.frame(vec![event(true, false)]);
    for _ in 0..4 {
        window.frame(vec![event(true, true)]);
    }
    window.frame(vec![event(false, false)]);
    window.draw();
    assert_eq!(window.app.assistant(), Layout::Closed);
    assert!(settings(&f), "held, it does no more than close the panel");
    assert!(focus_is_on(&window, en(Msg::AssistOpen)), "egui drops the focus first: it is given to the tile");
    press(&mut window, Key::Escape, false);
    assert!(!settings(&f), "then what Escape did before");
}

#[test]
fn escape_with_the_focus_elsewhere_leaves_it_open() {
    let f = fixture("assist-escape-out", Lang::En);
    f.core.open_settings();
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    window.tab_to_named(en(Msg::SettingsBack));
    press(&mut window, Key::Escape, false);
    assert!(panel(&window).is_some());
    assert_ne!(f.core.shared.lock().unwrap().view, View::Settings);
}

#[test]
fn it_is_moved_by_drag_by_the_menu_and_by_the_keys_and_stays_whole_inside() {
    let f = fixture("assist-move", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    let home = panel(&window).unwrap();
    assert_eq!((home.width(), home.height()), (340.0, 440.0));
    let nav = named(&window, "Space").rect.top();
    assert!(home.right() > 1100.0 && home.bottom() < nav && nav - home.bottom() < 24.0, "{home:?} {nav}");

    let from = bar(&window);
    drag(&mut window, from, from - vec2(200.0, 100.0));
    let moved = panel(&window).unwrap();
    assert!(matches!(window.app.assistant(), Layout::Over(_)));
    assert!((moved.min - (home.min - vec2(200.0, 100.0))).length() < 1.0, "{moved:?} {home:?}");
    // Far past every edge: whole inside, under the strip and above the navigation.
    let strip = named(&window, en(Msg::SettingsTitle)).rect.bottom();
    let from = bar(&window);
    drag(&mut window, from, pos2(-500.0, -500.0));
    let at = panel(&window).unwrap();
    assert!(at.left() >= 0.0 && at.top() >= strip && at.width() == 340.0, "{at:?} {strip}");
    let from = bar(&window);
    drag(&mut window, from, pos2(5000.0, 5000.0));
    let at = panel(&window).unwrap();
    assert!(at.right() <= 1120.0 && at.bottom() <= nav, "{at:?} {nav}");

    for (item, x) in [(Msg::AssistLeft, 12.0), (Msg::AssistCentre, 560.0 - 170.0)] {
        click(&mut window, en(Msg::AssistMove));
        click(&mut window, en(item));
        let at = panel(&window).unwrap();
        assert!((at.left() - x).abs() < 1.0 && at.bottom() <= nav, "{item:?}: {at:?}");
    }
    click(&mut window, en(Msg::AssistMove));
    click(&mut window, en(Msg::AssistRight));
    assert_eq!(window.app.assistant(), Layout::Beside(home));

    window.tab_to_named(en(Msg::AssistMove));
    press(&mut window, Key::ArrowLeft, false);
    press(&mut window, Key::ArrowUp, false);
    assert_eq!(panel(&window).unwrap().min, home.min - vec2(24.0, 24.0));
    assert!(focus_is_on(&window, en(Msg::AssistMove)), "the arrows are the grip's");
    press(&mut window, Key::ArrowRight, false);
    press(&mut window, Key::ArrowDown, false);
    assert_eq!(panel(&window).unwrap().min, home.min);
    press(&mut window, Key::Home, false);
    assert_eq!(window.app.assistant(), Layout::Beside(home));

    // The window shrinks: still whole inside.
    let from = bar(&window);
    drag(&mut window, from, from - vec2(60.0, 60.0));
    window.size = vec2(700.0, 420.0);
    window.draw();
    let at = panel(&window).unwrap();
    assert!(Rect::from_min_size(Pos2::ZERO, window.size).contains_rect(at), "{at:?}");
    assert!(at.bottom() <= named(&window, "Space").rect.top());

    // Opened again, it starts at its place.
    f1(&mut window);
    f1(&mut window);
    assert!(matches!(window.app.assistant(), Layout::Beside(_)));
}

#[test]
fn a_notice_that_arrives_pushes_a_moved_panel_down() {
    let f = fixture("assist-notice", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    let from = bar(&window);
    drag(&mut window, from, pos2(500.0, -500.0));
    let before = panel(&window).unwrap().top();
    f.core.shared.lock().unwrap().notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
    window.draw();
    let after = panel(&window).unwrap().top();
    assert!(after > before && after >= window.notice_bar().unwrap(), "{before} {after}");
}

#[test]
fn a_moved_panel_that_covers_what_gains_the_focus_goes_back() {
    let f = fixture("assist-focus", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    let home = window.app.assistant();
    let gear = named(&window, en(Msg::SettingsTitle)).rect;
    // Over the button that scans, wherever the empty page has it.
    let scan = window.widgets.iter().find(|w| w.role == Role::Button && w.text.starts_with("Scan")).expect("a button").rect;
    let from = bar(&window);
    let by = scan.center() - panel(&window).unwrap().center();
    drag(&mut window, from, from + by);
    assert!(panel(&window).unwrap().intersects(scan), "{:?} {scan:?}", panel(&window));
    assert!(gear.bottom() <= panel(&window).unwrap().top());
    let mut back = false;
    for _ in 0..60 {
        press(&mut window, Key::Tab, false);
        if window.focused().is_some_and(|id| window.rect_of(id).center() == scan.center()) {
            window.draw();
            back = true;
            break;
        }
    }
    assert!(back, "Tab never reached the button");
    assert_eq!(window.app.assistant(), home);
}

#[test]
fn it_docks_at_each_density_and_a_tiny_window_has_it_in_the_screens_place() {
    let f = fixture("assist-dock", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    click(&mut window, en(Msg::AssistDock));
    let Layout::Docked(side) = window.app.assistant() else { panic!("{:?}", window.app.assistant()) };
    assert_eq!((side.width(), side.right(), side.bottom()), (340.0, 1120.0, 720.0));
    let tile = named(&window, en(Msg::AssistOpen)).rect;
    assert!(tile.right() < side.left(), "the navigation fits what is left: {tile:?}");
    assert!(window.find(en(Msg::AssistMove)).is_none(), "no grip where it cannot move");
    click(&mut window, en(Msg::AssistUndock));
    assert!(matches!(window.app.assistant(), Layout::Beside(_)));

    for (width, height) in [(640.0, 400.0), (480.0, 300.0)] {
        let f = fixture(&format!("assist-dock-{width}"), Lang::En);
        let mut window = open(&f, width, height);
        let scan = |w: &Window| w.widgets.iter().any(|w| w.role == Role::Button && w.text.starts_with("Scan"));
        assert!(scan(&window));
        f1(&mut window);
        if width < 500.0 {
            // Narrowed, the screen would be under 300 wide: the panel is in its place.
            assert!(matches!(window.app.assistant(), Layout::Fill(_)), "{width}: {:?}", window.app.assistant());
            assert!(!scan(&window) && window.find(en(Msg::AssistDock)).is_none() && window.find(en(Msg::AssistMove)).is_none());
            click(&mut window, "Space");
            assert!(window.app.assistant() == Layout::Closed && scan(&window), "{width}: a destination brings the screen back");
            continue;
        }
        click(&mut window, en(Msg::AssistDock));
        assert!(matches!(window.app.assistant(), Layout::Docked(_)), "{width}: {:?}", window.app.assistant());
        assert!(!scan(&window), "{width}: the screen is not drawn");
        click(&mut window, "Space");
        assert!(!matches!(window.app.assistant(), Layout::Docked(_)) && panel(&window).is_some(), "{width}: a destination undocks it");
        click(&mut window, en(Msg::AssistDock));
        click(&mut window, en(Msg::SettingsTitle));
        assert_eq!(f.core.shared.lock().unwrap().view, View::Settings);
        assert!(!matches!(window.app.assistant(), Layout::Docked(_)) && panel(&window).is_some(), "{width}: the gear undocks it");
    }

    let f = fixture("assist-tiny", Lang::En);
    let mut window = open(&f, 320.0, 200.0);
    f1(&mut window);
    assert!(matches!(window.app.assistant(), Layout::Fill(_)), "{:?}", window.app.assistant());
    assert!(window.find(en(Msg::AssistMove)).is_none() && window.find(en(Msg::AssistDock)).is_none());
    assert!(window.find(en(Msg::AssistClose)).is_some());
}

/// Each way to stand: at its place, moved, docked.
fn stand(window: &mut Window, place: &str) {
    f1(window);
    match place {
        "moved" => {
            let from = bar(window);
            drag(window, from, from - vec2(150.0, 80.0));
        }
        "docked" => click(window, en(Msg::AssistDock)),
        _ => {}
    }
    assert!(panel(window).is_some());
}

fn gone(window: &Window) -> bool {
    window.app.assistant() == Layout::Closed && window.find(en(Msg::AssistClose)).is_none() && window.find(en(Msg::AssistOpen)).is_none()
}

#[test]
fn a_request_that_arrives_closes_it_wherever_it_stands() {
    for place in ["beside", "moved", "docked"] {
        let f = fixture(&format!("assist-request-{place}"), Lang::En);
        let cache = f.cache("CachedData");
        let plan = f.plan(&[&cache]);
        let mut window = open(&f, 1120.0, 720.0);
        stand(&mut window, place);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, false);
        f.open_id();
        window.frame(Vec::new());
        guard_assert!("assistant-decision", gone(&window), "{place}: on a request");
        press(&mut window, Key::F1, false);
        guard_assert!("assistant-decision", gone(&window), "{place}: F1 on a request");
        f.core.reject(f.card().unwrap().id);
        until("the request to close", || f.card().is_none());
        window.draw();
        assert_eq!(window.app.assistant(), Layout::Closed, "{place}: it does not come back");
        assert!(window.find(en(Msg::AssistOpen)).is_some());
    }
}

#[test]
fn a_request_from_the_first_frame_has_no_panel_and_no_tile() {
    let f = fixture("assist-request-first", Lang::En);
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.open_id();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.frame(vec![Event::Key { key: Key::F1, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    guard_assert!("assistant-decision", gone(&window), "the first frame");
    f.core.reject(f.card().unwrap().id);
    until("the request to close", || f.card().is_none());
    window.draw();
    guard_assert!("assistant-decision", window.app.assistant() == Layout::Closed, "F1 during a request opened it");
}

#[test]
fn a_confirmation_closes_it_and_the_navigation_takes_the_whole_width() {
    let f = fixture("assist-confirm", Lang::En);
    held(&f, 30);
    let mut window = open(&f, 640.0, 400.0);
    let right = |window: &Window| window.widgets.iter().filter(|w| w.role == Role::Tab).map(|w| w.rect.right()).fold(0.0, f32::max);
    let before = right(&window);
    f1(&mut window);
    f.core.start_delete(true);
    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
    window.frame(Vec::new());
    guard_assert!("assistant-decision", gone(&window), "on a confirmation");
    window.draw();
    assert!(right(&window) > before + 20.0, "{before} {}", right(&window));
    // And its rows count with no further input, as with no assistant at all.
    let without = {
        let g = fixture("assist-confirm-without", Lang::En);
        held(&g, 30);
        let mut window = open(&g, 640.0, 400.0);
        g.core.start_delete(true);
        until("the confirmation", || g.core.shared.lock().unwrap().quarantine.confirm.is_some());
        window.draw();
        unseen(&g)
    };
    assert!(without < 30);
    assert_eq!(unseen(&f), without);
}

fn entry(i: usize) -> wdc_core::quarantine::Entry {
    wdc_core::quarantine::Entry {
        id: format!("d3m0d3m0-{i}"),
        plan_hash: "d3m0".into(),
        original: format!(r"C:\Users\demo\AppData\Roaming\Code\demo-cache-{i:02}"),
        stored: format!(r"C:\Users\demo\stored\{i}"),
        file_id: i.to_string(),
        is_dir: true,
        rule_id: "demo-unknown".into(),
        class: wdc_core::rules::Class::RegenerableCache,
        bytes_on_disk: 1_000_000,
        expected_freed_bytes: 1_000_000,
        moved_at: 0,
        explained: true,
    }
}

pub(crate) fn held(f: &Fixture, n: usize) {
    f.hello(true);
    wdc_core::quarantine::record(&f.data, &(0..n).map(entry).collect::<Vec<_>>()).unwrap();
    f.core.set_view(View::Quarantine);
    f.core.shared.lock().unwrap().quarantine.hello = Some(true);
    f.core.refresh_quarantine();
    until("the held list", || f.core.shared.lock().unwrap().quarantine.listing().items.len() >= n);
}

fn unseen(f: &Fixture) -> usize {
    f.core.shared.lock().unwrap().quarantine.confirm.as_ref().expect("a confirmation").seen.unseen()
}

#[test]
fn a_request_during_its_motion_leaves_nothing_on_it() {
    let f = fixture("assist-motion", Lang::En);
    machine(&f, true, None);
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    let mut window = open(&f, 1120.0, 720.0);
    let shapes = |window: &Window| {
        let teal = |s: &egui::epaint::ClippedShape| matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.width == 1.5 && r.fill == egui::Color32::TRANSPARENT && r.rect.width() > 60.0);
        window.shapes.iter().filter(|s| teal(s)).count()
    };
    let delay = window.frame(vec![Event::Key { key: Key::F1, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert_eq!(delay, Duration::ZERO);
    window.frame(Vec::new());
    assert!(panel(&window).is_some() && window.find(en(Msg::AssistQScan)).is_some(), "it reads and works at once");
    assert_eq!(shapes(&window), 1, "its outline on the way");
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.open_id();
    window.frame(Vec::new());
    assert_eq!(shapes(&window), 0, "gone at once");
    guard_assert!("assistant-decision", gone(&window), "on a request, in motion");
    f.core.reject(f.card().unwrap().id);
}

#[test]
fn the_motion_ends_and_without_the_switch_there_is_none() {
    for animations in [true, false] {
        let f = fixture(&format!("assist-motion-{animations}"), Lang::En);
        machine(&f, animations, None);
        let mut window = open(&f, 1120.0, 720.0);
        f.core.set_assistant_closes(None);
        f1(&mut window);
        let outline = |window: &Window| window.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.width == 1.5 && r.fill == egui::Color32::TRANSPARENT));
        window.wait(0.5);
        window.frames_until_still();
        assert!(!outline(&window));
        window.wait(1.0);
        window.frame(vec![Event::Key { key: Key::F1, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        window.frame(Vec::new());
        assert_eq!(outline(&window), animations, "closing");
        window.wait(0.5);
        window.frames_until_still();
        assert!(!outline(&window));
    }
}

/// Frames with nothing done, the last of which says when the next is wanted.
fn rest(window: &mut Window) -> Duration {
    for _ in 0..3 {
        window.frame(Vec::new());
    }
    window.frame(Vec::new())
}

#[test]
fn at_rest_it_asks_for_no_frame_but_the_one_that_closes_it() {
    for place in ["beside", "moved", "docked"] {
        for minutes in [None, Some(1)] {
            let f = fixture(&format!("assist-rest-{place}-{minutes:?}"), Lang::En);
            f.core.set_assistant_closes(minutes);
            let mut window = open(&f, 1120.0, 720.0);
            stand(&mut window, place);
            click(&mut window, en(Msg::AssistQScan));
            assert_eq!(named(&window, en(Msg::AssistQScan)).expanded, Some(true));
            window.frame(vec![Event::PointerMoved(pos2(20.0, 300.0))]);
            window.wait(2.0);
            let delay = rest(&mut window);
            match minutes.filter(|_| place != "docked") {
                None => assert_eq!(delay, NEVER, "{place} {minutes:?}"),
                // One wake-up, for the moment it closes: not a poll.
                Some(_) => assert!(delay > Duration::from_secs(50) && delay < Duration::from_secs(59), "{place}: {delay:?}"),
            }
        }
    }
}

#[test]
fn left_alone_it_closes_after_its_time_and_not_under_the_pointer_or_never() {
    for (minutes, place) in [(Some(1), "beside"), (Some(5), "moved"), (None, "beside"), (Some(1), "docked")] {
        let f = fixture(&format!("assist-time-{minutes:?}-{place}"), Lang::En);
        f.core.set_assistant_closes(minutes);
        let mut window = open(&f, 1120.0, 720.0);
        stand(&mut window, place);
        window.frame(vec![Event::PointerMoved(pos2(20.0, 300.0))]);
        let secs = minutes.unwrap_or(10) as f64 * 60.0;
        window.wait(secs - 5.0);
        window.frame(Vec::new());
        assert!(panel(&window).is_some(), "{minutes:?} {place}: before its time");
        window.wait(10.0);
        window.frame(Vec::new());
        window.frame(Vec::new());
        let closes = minutes.is_some() && place != "docked";
        assert_eq!(panel(&window).is_none(), closes, "{minutes:?} {place}");
    }

    let f = fixture("assist-time-pointer", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    let over = panel(&window).unwrap().center();
    window.frame(vec![Event::PointerMoved(over)]);
    window.wait(600.0);
    window.frame(Vec::new());
    assert!(panel(&window).is_some(), "never under the pointer");
    // The pointer leaves: the time starts there.
    window.frame(vec![Event::PointerMoved(pos2(20.0, 300.0))]);
    window.wait(55.0);
    window.frame(Vec::new());
    assert!(panel(&window).is_some());
    // A key starts it again.
    press(&mut window, Key::Tab, false);
    window.wait(55.0);
    window.frame(Vec::new());
    assert!(panel(&window).is_some(), "a key in it");
    window.wait(10.0);
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(panel(&window).is_none());
}

fn click_switch(window: &mut Window, name: &str) {
    let at = window.widgets.iter().find(|w| w.role == Role::Switch && w.text == name).expect("a switch").rect.center();
    window.wait(1.0);
    window.click_at(at);
    window.draw();
}

#[test]
fn settings_show_it_hide_it_and_the_agent_screens_link_opens_them_there() {
    let f = fixture("assist-settings", Lang::En);
    f.core.set_view(View::Agent);
    let mut window = open(&f, 640.0, 400.0);
    // With no agent the link ends what tells how to connect one: Tab brings it into view.
    window.tab_to_named(en(Msg::AssistSettingsLink));
    window.key(Key::Enter);
    assert_eq!(f.core.shared.lock().unwrap().view, View::Settings);
    // The scroll that brings the section into view comes to rest.
    for _ in 0..3 {
        window.wait(1.0);
        window.draw();
    }
    let switch = window.widgets.iter().find(|w| w.role == Role::Switch && w.text == en(Msg::AssistShow)).expect("the switch").clone();
    let focused = window.focused().map(|id| window.rect_of(id));
    assert!(switch.checked == Some(true) && focused.is_some_and(|r| r.center().distance(switch.rect.center()) < 1.0), "{switch:?} {focused:?}");
    assert!(Rect::from_min_size(Pos2::ZERO, window.size).contains_rect(switch.rect), "in view: {switch:?}");
    assert!(window.shows(en(Msg::AssistShortcutSays)));
    click(&mut window, en(Msg::SettingsBack));
    assert_eq!(f.core.shared.lock().unwrap().view, View::Agent);

    let f = fixture("assist-settings-hide", Lang::En);
    f.core.open_settings();
    let mut window = open(&f, 1120.0, 900.0);
    f1(&mut window);
    click_switch(&mut window, en(Msg::AssistShow));
    assert!(!f.core.prefs().assistant_shown);
    assert!(window.find(en(Msg::AssistOpen)).is_none() && window.app.assistant() == Layout::Closed, "off: no tile, no panel");
    f1(&mut window);
    assert!(panel(&window).is_some(), "F1 still opens it");
    f1(&mut window);
    click(&mut window, en(Msg::AssistFiveMinutes));
    assert_eq!(f.core.prefs().assistant_closes, Some(5));
    click(&mut window, en(Msg::AssistNever));
    assert_eq!(f.core.prefs().assistant_closes, None);
}

#[test]
fn it_says_what_it_is_in_both_languages() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = fixture(&format!("assist-words-{}", lang.tag()), lang);
        let mut window = open(&f, 1120.0, 720.0);
        let tile = named(&window, lang.t(Msg::AssistOpen));
        assert_eq!((tile.role, tile.description.as_deref()), (Role::Button, Some(lang.t(Msg::AssistHint))));
        let tabs = window.widgets.iter().filter(|w| w.role == Role::Tab).count();
        assert_eq!(tabs, 8, "the tile is no destination");
        // After the navigation in the order of Tab.
        window.tab_to_named(lang.t(Msg::AssistOpen));
        window.key(Key::Tab);
        f1(&mut window);
        let dialog = window.widgets.iter().find(|w| w.role == Role::Dialog).expect("a dialog");
        assert_eq!(dialog.text, lang.t(Msg::AssistTitle));
        assert_eq!(named(&window, lang.t(Msg::AssistHelpHeading)).role, Role::Heading);
        for msg in [Msg::AssistMove, Msg::AssistDock, Msg::AssistClose, Msg::AssistConnect] {
            assert_eq!(named(&window, lang.t(msg)).role, Role::Button, "{msg:?}");
        }
        let (first, second) = (lang.t(Msg::AssistQScan), lang.t(Msg::AssistQWhichSize));
        assert_eq!((named(&window, first).expanded, named(&window, second).expanded), (Some(false), Some(false)));
        click(&mut window, first);
        assert!(window.shows(lang.t(Msg::AssistAScan)));
        click(&mut window, second);
        assert_eq!((named(&window, first).expanded, named(&window, second).expanded), (Some(false), Some(true)), "one at a time");
        assert!(!window.shows(lang.t(Msg::AssistAScan)));
        click(&mut window, lang.t(Msg::AssistConnect));
        assert_eq!(f.core.shared.lock().unwrap().view, View::Agent);
        assert!(window.find(lang.t(Msg::AssistQAgentCan)).is_some(), "the questions of the screen on view");
    }
}

#[test]
fn a_connected_agent_is_a_dot_and_said_and_takes_the_connect_button() {
    let f = fixture("assist-agent", Lang::En);
    let dots = |window: &Window| {
        let tile = named(window, en(Msg::AssistOpen)).rect.expand(4.0);
        window.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Circle(c) if tile.contains(c.center))).count()
    };
    let mut window = open(&f, 1120.0, 720.0);
    assert_eq!(dots(&window), 0);
    let _agent = Agent::connect(&f);
    window.draw();
    assert_eq!(dots(&window), 1);
    let said = named(&window, en(Msg::AssistOpen)).description.unwrap();
    assert!(said.contains(en(Msg::AssistAgentConnected)), "{said}");
    f1(&mut window);
    assert!(window.find(en(Msg::AssistConnect)).is_none());
}

#[test]
fn what_lies_under_the_panel_is_not_seen_and_counts_once_it_has_gone() {
    let f = fixture("assist-seen", Lang::En);
    f.core.set_view(View::Growth);
    let mut window = open(&f, 1120.0, 720.0);
    let ctx = f.core.context();
    f1(&mut window);
    let at = panel(&window).unwrap();
    guard_assert!("assistant-cover", !uncovered(&ctx, at), "under the panel");
    guard_assert!("assistant-cover", !uncovered(&ctx, Rect::from_min_size(at.min - vec2(5.0, 5.0), vec2(10.0, 10.0))), "partly");
    assert!(uncovered(&ctx, Rect::from_min_size(at.min - vec2(20.0, 20.0), vec2(10.0, 10.0))), "beside it");
    f1(&mut window);
    window.draw();
    assert!(uncovered(&ctx, at), "closed, it covers nothing");
}

/// The held list on screen for long enough that a click restores, where Windows Hello is not set
/// up.
fn restorable(name: &str) -> (Fixture, Window) {
    restorable_at(name, 720.0)
}

fn restorable_at(name: &str, height: f32) -> (Fixture, Window) {
    restorable_with(name, height, false)
}

/// As [`restorable_at`], with Windows Hello set up or not.
fn restorable_with(name: &str, height: f32, hello: bool) -> (Fixture, Window) {
    let f = fixture(name, Lang::En);
    f.hello(hello);
    wdc_core::quarantine::record(&f.data, &(0..12).map(entry).collect::<Vec<_>>()).unwrap();
    f.core.set_view(View::Quarantine);
    until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
    f.core.refresh_quarantine();
    until("the held list", || f.core.shared.lock().unwrap().quarantine.listing().items.len() == 12);
    let mut window = open(&f, 1120.0, height);
    look(&f, &mut window);
    (f, window)
}

/// More than the half second passes with what is on screen.
fn look(f: &Fixture, window: &mut Window) {
    window.draw();
    f.core.fake.advance(Duration::from_millis(600));
    window.draw();
}

/// A restore was started: it is under way, or it has ended.
fn restoring(f: &Fixture) -> bool {
    let s = f.core.shared.lock().unwrap();
    s.quarantine.busy || s.quarantine.last_change.is_some()
}

/// The Restore button of the first row.
fn restore_at(window: &Window) -> Pos2 {
    window.all(en(Msg::AppRestore)).first().expect("a Restore button").rect.center()
}

#[test]
fn a_list_covered_by_the_panel_counts_from_when_it_is_uncovered() {
    for way in ["its X", "F1", "by itself"] {
        let (f, mut window) = restorable(&format!("assist-restore-{way}"));
        stand(&mut window, "moved");
        let from = bar(&window);
        drag(&mut window, from, pos2(300.0, 300.0));
        window.frame(vec![Event::PointerMoved(pos2(5.0, 5.0))]);
        // Covered for long.
        look(&f, &mut window);
        f.core.fake.advance(Duration::from_secs(1));
        match way {
            "its X" => {
                let close = named(&window, en(Msg::AssistClose)).rect.center();
                window.click_at(close);
            }
            "F1" => {
                press(&mut window, Key::F1, false);
            }
            _ => {
                window.wait(61.0);
                window.frame(Vec::new());
            }
        }
        window.draw();
        assert!(panel(&window).is_none(), "{way}");
        // Long after the click that closed it, and at once by the core's clock.
        window.wait(1.0);
        window.click_at(restore_at(&window));
        guard_assert!("restore-covered", !restoring(&f), "{way}: a list just uncovered restored at once");
        look(&f, &mut window);
        window.click_at(restore_at(&window));
        assert!(restoring(&f), "{way}: after its half second");
    }
}

#[test]
fn a_press_on_a_restore_under_the_panel_does_nothing() {
    let f = fixture("assist-restore-under", Lang::En);
    held(&f, 12);
    let mut window = open(&f, 1120.0, 720.0);
    let at = window.all(en(Msg::AppRestore)).first().expect("a button").rect;
    // The button itself, not the row around it.
    let button = (0..60)
        .find_map(|_| {
            window.key(Key::Tab);
            window.focused().filter(|&id| window.rect_of(id) == at)
        })
        .expect("Tab reaches the button");
    f1(&mut window);
    let from = bar(&window);
    let by = at.center() - panel(&window).unwrap().center();
    drag(&mut window, from, from + by);
    assert!(panel(&window).unwrap().intersects(window.rect_of(button)), "{:?}", panel(&window));
    // A screen reader's press, which needs no focus and no pointer.
    let press = egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node: button.accesskit_id(),
        data: None,
    };
    window.frame(vec![Event::AccessKitActionRequest(press.clone())]);
    window.draw();
    guard_assert!("restore-under", !restoring(&f) && f.core.fake.messages().is_empty(), "a covered button restored");
    f1(&mut window);
    window.draw();
    window.frame(vec![Event::AccessKitActionRequest(press)]);
    assert!(restoring(&f), "uncovered, it restores");
}

#[test]
fn a_list_the_panel_stood_in_the_place_of_counts_from_when_it_is_drawn_again() {
    let f = fixture("assist-restore-filled", Lang::En);
    f.hello(false);
    wdc_core::quarantine::record(&f.data, &(0..3).map(entry).collect::<Vec<_>>()).unwrap();
    f.core.set_view(View::Quarantine);
    until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
    f.core.refresh_quarantine();
    until("the held list", || f.core.shared.lock().unwrap().quarantine.listing().items.len() == 3);
    let mut window = open(&f, 480.0, 600.0);
    look(&f, &mut window);
    let at = restore_at(&window);
    f1(&mut window);
    assert!(matches!(window.app.assistant(), Layout::Fill(_)), "{:?}", window.app.assistant());
    // What D3 asks: the list not drawn has no time to count from.
    guard_assert!("restore-filled", f.core.shared.lock().unwrap().quarantine.listed.is_none(), "a list not drawn keeps its time");
    f.core.fake.advance(Duration::from_secs(1));
    f1(&mut window);
    window.wait(1.0);
    window.click_at(at);
    assert!(!restoring(&f), "a list just drawn again restored at once");
    look(&f, &mut window);
    window.click_at(restore_at(&window));
    assert!(restoring(&f), "after its half second");
}

#[test]
fn while_the_quarantine_is_at_work_there_is_no_assistant() {
    let f = fixture("assist-busy", Lang::En);
    held(&f, 2);
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    f.core.shared.lock().unwrap().quarantine.busy = true;
    window.frame(Vec::new());
    guard_assert!("assistant-decision", gone(&window), "while a change runs");
    f.core.shared.lock().unwrap().quarantine.busy = false;
    window.draw();
    assert!(window.app.assistant() == Layout::Closed && window.find(en(Msg::AssistOpen)).is_some());
}

/// The second click of a double click: at once, at the same point.
fn twice(window: &mut Window, first: Pos2, second: Pos2) {
    window.wait(1.0);
    window.click_at(first);
    window.click_at(second);
}

#[test]
fn the_second_click_of_a_double_click_that_closed_it_does_nothing_under_it() {
    // Tall, so that the panel's X can be brought as low as a row's button.
    let (f, mut window) = restorable_at("assist-double-restore", 900.0);
    let at = restore_at(&window);
    stand(&mut window, "moved");
    // Its X over the Restore button.
    let close = named(&window, en(Msg::AssistClose)).rect.center();
    let from = bar(&window);
    drag(&mut window, from, from + (at - close));
    let close = named(&window, en(Msg::AssistClose)).rect.center();
    let under = restore_at(&window);
    assert!(close.distance(under) < 12.0, "{close:?} {under:?}");
    twice(&mut window, close, under);
    assert!(panel(&window).is_none());
    assert!(!restoring(&f), "the double click restored");
    look(&f, &mut window);
    window.wait(1.0);
    window.click_at(under);
    assert!(restoring(&f), "a click of its own restores");

    // With Windows Hello set up a list just uncovered does not wait: only the second-click rule
    // holds this click back. The premise first, in a window of its own.
    for double in [false, true] {
        let (f, mut window) = restorable_with(&format!("assist-double-restore-hello-{double}"), 900.0, true);
        if double {
            double_click_under_its_x(&mut window, restore_at);
            assert!(!restoring(&f), "the double click restored, with Windows Hello");
        } else {
            single_click_where_its_x_stood(&mut window, restore_at);
            assert!(restoring(&f), "a click of its own restores at once, with Windows Hello");
        }
    }
}

#[test]
fn the_second_click_does_not_delete_the_draft() {
    drafted_under_its_x("assist-double-delete", 720.0, |w| {
        w.widgets.iter().find(|w| w.role == Role::Button && w.text.starts_with("Delete")).expect("a delete button").rect.center()
    });
}

/// The drafted plan's button that `button` finds, under the X of the moved panel. An act starts on
/// a thread of its own: with no thread to be had, the click that starts one says so before it
/// returns.
fn drafted_under_its_x(name: &str, height: f32, button: impl Fn(&Window) -> Pos2) {
    // The premise first, in a window of its own: one click where the X stood starts the act.
    for double in [false, true] {
        let f = fixture(&format!("{name}-{double}"), Lang::En);
        let draft = wdc_core::plan::Draft { plan: f.mixed_plan(3), not_included: vec![] };
        f.core.shared.lock().unwrap().plan.draft = Some(Ok(std::sync::Arc::new(draft)));
        f.core.set_view(View::Plan);
        f.hello(false);
        f.core.fake.no_threads.store(true, std::sync::atomic::Ordering::SeqCst);
        let mut window = open(&f, 1120.0, height);
        if double {
            double_click_under_its_x(&mut window, &button);
        } else {
            single_click_where_its_x_stood(&mut window, &button);
        }
        let acted = !f.core.shared.lock().unwrap().notice.messages().is_empty();
        assert_eq!(acted, !double, "a click of its own acts, the second of a double click does not");
    }
}

/// Nothing of the screen is under the panel where it stands at its place or docked, and nothing
/// is cut at a side.
fn clear_of_it(window: &Window, said: &str, wrong: &mut Vec<String>) {
    let (Layout::Beside(at) | Layout::Docked(at)) = window.app.assistant() else { return };
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    for p in window.painted.iter().filter(|p| p.ink.is_positive() && p.clip.intersects(p.ink)) {
        let shows = p.ink.intersect(p.clip);
        let ours = at.expand(1.0).contains_rect(shows) && p.clip.left() >= at.left() - 1.0;
        if !ours && shows.intersects(at.shrink(1.0)) {
            wrong.push(format!("{said}: under the panel: {:?}", p.text));
        }
        let (left, right) = (p.clip.left().max(0.0) - 1.0, p.clip.right().min(screen.right()) + 1.0);
        if p.ink.left() < left || p.ink.right() > right {
            wrong.push(format!("{said}: cut at a side: {:?} {:?} {:?}", p.text, p.ink, p.clip));
        }
    }
}

#[test]
fn every_screen_fits_beside_the_panel_and_beside_it_docked() {
    const VIEWS: [View; 9] = [
        View::Space,
        View::Growth,
        View::Explain,
        View::Plan,
        View::Quarantine,
        View::System,
        View::Programs,
        View::Agent,
        View::Settings,
    ];
    let mut wrong = Vec::new();
    for (width, height) in [(1120.0, 720.0), (900.0, 600.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            for docked in [false, true] {
                if docked && width < 900.0 {
                    continue;
                }
                let f = fixture(&format!("assist-fits-{width}-{}-{docked}", lang.tag()), lang);
                f.hello(true);
                crate::frame_tests::fill_every_screen(&f);
                let mut window = open(&f, width, height);
                f1(&mut window);
                if docked {
                    click(&mut window, lang.t(Msg::AssistDock));
                }
                for view in VIEWS {
                    if view == View::Settings {
                        f.core.open_settings();
                    } else {
                        f.core.set_view(view);
                    }
                    window.draw();
                    assert!(panel(&window).is_some());
                    clear_of_it(&window, &format!("{width} {lang:?} docked {docked} {view:?}"), &mut wrong);
                }
                let draft = wdc_core::plan::Draft { plan: f.mixed_plan(12), not_included: vec![] };
                f.core.shared.lock().unwrap().plan.draft = Some(Ok(std::sync::Arc::new(draft)));
                f.core.set_view(View::Plan);
                window.draw();
                clear_of_it(&window, &format!("{width} {lang:?} docked {docked} drafted"), &mut wrong);
                held(&f, 30);
                window.draw();
                clear_of_it(&window, &format!("{width} {lang:?} docked {docked} held"), &mut wrong);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn at_the_small_sizes_the_tile_is_there_and_no_name_is_lost_to_it() {
    for (width, height) in [(1120.0, 720.0), (900.0, 600.0), (640.0, 400.0), (480.0, 300.0), (320.0, 200.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = fixture(&format!("assist-tile-{width}-{}", lang.tag()), lang);
            let mut window = open(&f, width, height);
            let tile = named(&window, lang.t(Msg::AssistOpen)).rect;
            assert!(tile.width() >= 24.0 && tile.height() >= 24.0 && tile.right() <= width, "{width}: {tile:?}");
            let tabs: Vec<Rect> = window.widgets.iter().filter(|w| w.role == Role::Tab).map(|w| w.rect).collect();
            assert!(tabs.iter().all(|t| t.right() < tile.left() && t.width() >= 24.0), "{width}: {tabs:?} {tile:?}");
            let shown = |w: &Window| w.painted.iter().filter(|p| p.ink.center().y >= tabs[0].top()).map(|p| p.text.clone()).collect::<Vec<_>>();
            let with = shown(&window);
            f.core.set_assistant_shown(false);
            window.draw();
            let without = shown(&window);
            let help = lang.t(Msg::AssistHelp).to_string();
            // Every name the navigation shows alone, it shows beside the tile.
            let lost: Vec<&String> = without.iter().filter(|name| !with.contains(name) && **name != help).collect();
            assert!(lost.is_empty(), "{width} {lang:?}: {lost:?}");
        }
    }
}

#[test]
fn high_contrast_uses_the_systems_colours_alone_and_nothing_fades() {
    use egui::Color32;
    let colours = SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
        highlight_text: Color32::BLACK,
        hotlight: Color32::YELLOW,
        gray_text: Color32::GREEN,
    };
    let f = fixture("assist-contrast", Lang::En);
    machine(&f, true, Some(colours));
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    click(&mut window, en(Msg::AssistQScan));
    window.wait(0.5);
    window.draw();
    let at = panel(&window).unwrap();
    let system = [colours.window, colours.window_text, colours.highlight, colours.highlight_text, colours.hotlight, colours.gray_text, Color32::TRANSPARENT];
    for s in &window.shapes {
        if let egui::Shape::Rect(r) = &s.shape {
            if at.expand(1.0).contains_rect(r.rect) {
                assert!(system.contains(&r.fill) && system.contains(&r.stroke.color), "{r:?}");
            }
        }
    }
}

#[test]
fn the_tiles_tip_is_one_line_after_its_rest_and_never_on_a_decision() {
    let f = fixture("assist-tip", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    let tile = named(&window, en(Msg::AssistOpen)).rect.center();
    window.frame(vec![Event::PointerMoved(tile)]);
    assert!(window.app.tip().is_none(), "not before its rest");
    for _ in 0..5 {
        window.frame(vec![Event::PointerMoved(tile)]);
    }
    assert!(window.app.tip().is_some() && window.painted.iter().any(|p| p.text == en(Msg::AssistHint)));
    press(&mut window, Key::Escape, false);
    assert!(window.app.tip().is_none());
}

/// The focus ring round `rect`, as it was painted.
fn ring_round(window: &Window, rect: Rect) -> Rect {
    let found = window.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Rect(r) if r.stroke.width == 2.0 && r.rect.center().distance(rect.center()) < 1.0 => Some(r.rect),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no ring round {rect:?}"))
}

/// The ink of the text painted as `text` inside `at`.
fn ink_in(window: &Window, text: &str, at: Rect) -> Rect {
    let found = window.painted.iter().find(|p| p.text == text && at.expand(1.0).contains(p.ink.center()));
    found.unwrap_or_else(|| panic!("{text:?} is not painted: {:#?}", window.painted)).ink
}

#[test]
fn a_questions_words_and_answer_stand_inside_its_ring_and_the_help_shares_their_edge() {
    let chevron = crate::ui::kit::Icon::ChevronDown.glyph().to_string();
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = fixture(&format!("assist-inside-{width}-{}", lang.tag()), lang);
            let mut window = open(&f, width, height);
            f1(&mut window);
            let (question, answer) = (lang.t(Msg::AssistQScan), lang.t(Msg::AssistAScan));
            window.key(Key::Enter);
            window.draw();
            let at = panel(&window).unwrap();
            let row = named(&window, question).rect;
            let ring = ring_round(&window, row);
            let (words, said) = (ink_in(&window, question, row), ink_in(&window, answer, at.expand(200.0)));
            let mark = ink_in(&window, &chevron, row);
            let said_at = format!("{width} {lang:?}: ring {ring:?} words {words:?} mark {mark:?} answer {said:?}");
            assert!(words.left() - ring.left() >= 8.0 && ring.right() - mark.right() >= 8.0, "{said_at}");
            assert!(said.left() - ring.left() >= 8.0 && ring.right() - said.right() >= 8.0, "{said_at}");
            assert!((said.left() - words.left()).abs() <= 2.0, "{said_at}");
            assert!(said.top() - ring.bottom() >= 6.0, "{said_at}");
            // What is scrolled out of a small panel has no ink to compare.
            for text in [lang.t(Msg::AssistHelpHeading), lang.t(Msg::AssistReady)] {
                let left = window.painted.iter().find(|p| p.text == text).map(|p| p.ink.left());
                assert!(left.is_none_or(|l| (l - words.left()).abs() <= 2.0), "{said_at}: {text:?} at {left:?}");
                assert!(width < 640.0 || left.is_some(), "{said_at}: {text:?}");
            }
        }
    }
}

/// The size of every text painted inside `at`, with the text; icons are not text.
fn sizes_in(window: &Window, at: Rect) -> Vec<(f32, String)> {
    fn walk(shape: &egui::Shape, at: Rect, out: &mut Vec<(f32, String)>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, at, out)),
            egui::Shape::Text(t) if at.contains(t.visual_bounding_rect().center()) => {
                let icons = crate::ui::kit::fonts::icon_family();
                out.extend(t.galley.job.sections.iter().filter(|s| s.format.font_id.family != icons).map(|s| (s.format.font_id.size, t.galley.job.text.clone())));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    window.shapes.iter().for_each(|s| walk(&s.shape, at, &mut out));
    out
}

#[test]
fn no_text_of_the_panel_is_small_but_the_line_on_its_answers() {
    for (width, height) in [(1120.0, 720.0), (900.0, 600.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            for connected in [false, true] {
                let f = fixture(&format!("assist-sizes-{width}-{}-{connected}", lang.tag()), lang);
                let _agent = connected.then(|| Agent::connect(&f));
                let mut window = open(&f, width, height);
                f1(&mut window);
                window.key(Key::Enter);
                window.draw();
                let texts = sizes_in(&window, panel(&window).unwrap());
                assert!(texts.iter().any(|t| t.1 == lang.t(Msg::AssistAScan)), "{texts:?}");
                for (size, text) in texts {
                    let least = if text == lang.t(Msg::AssistReady) { 13.0 } else { 14.0 };
                    assert!(size >= least, "{width} {lang:?}: {text:?} is {size}");
                }
            }
        }
    }
}

#[test]
fn every_text_of_the_panel_reads_on_its_background() {
    use crate::ui::kit::palette::tests::contrast;
    use crate::ui::kit::Palette;
    for (theme, p) in [("dark", Palette::dark()), ("light", Palette::light())] {
        // The title, a question and the tile at rest and pointed at; an answer; the line on the
        // answers; a button of the body; a balloon pointed at.
        let hover = p.card.lerp_to_gamma(p.teal, 0.14);
        for (what, fg, bg) in [
            ("words", p.text, p.card),
            ("words pointed at", p.text, p.raised),
            ("an answer", p.text_2, p.card),
            ("an answer on a box", p.text_2, p.bg),
            ("a request", p.text, p.bg),
            ("the line on the answers", p.text_3, p.card),
            ("a primary button", p.on_primary, p.primary),
            ("a balloon pointed at", p.text, hover),
        ] {
            let c = contrast(fg, bg);
            assert!(c >= 4.5, "{theme}: {what} is {c:.2}:1");
        }
    }
}

#[test]
fn a_press_a_scroll_and_an_action_of_assistive_technology_start_its_time_again() {
    for way in ["a press", "a scroll", "an action"] {
        let f = fixture(&format!("assist-again-{way}"), Lang::En);
        let mut window = open(&f, 1120.0, 720.0);
        f1(&mut window);
        let title = bar(&window);
        let away = pos2(20.0, 300.0);
        window.frame(vec![Event::PointerMoved(away)]);
        window.wait(55.0);
        window.frame(Vec::new());
        let press = |pressed| Event::PointerButton { pos: title, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        match way {
            // In one frame, with the pointer gone again: the press alone.
            "a press" => {
                window.frame(vec![press(true), press(false), Event::PointerMoved(away)]);
            }
            "a scroll" => {
                let wheel = Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0.0, -20.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: Modifiers::NONE,
                };
                window.frame(vec![Event::PointerMoved(title), wheel]);
                window.frame(vec![Event::PointerMoved(away)]);
            }
            _ => {
                let close = egui::Id::unique("assistant-panel").with("close").accesskit_id();
                let focus = egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Focus,
                    target_tree: egui::accesskit::TreeId::ROOT,
                    target_node: close,
                    data: None,
                };
                window.frame(vec![Event::AccessKitActionRequest(focus)]);
            }
        }
        window.wait(55.0);
        window.frame(Vec::new());
        window.frame(Vec::new());
        assert!(panel(&window).is_some(), "{way}: its time did not start again");
        window.wait(10.0);
        window.frame(Vec::new());
        window.frame(Vec::new());
        assert!(panel(&window).is_none(), "{way}");
    }
}

#[test]
fn the_second_click_on_the_tile_does_nothing() {
    let f = fixture("assist-double-tile", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    let tile = named(&window, en(Msg::AssistOpen)).rect.center();
    twice(&mut window, tile, tile);
    window.draw();
    assert!(panel(&window).is_some(), "the double click closed what it opened");
    twice(&mut window, tile, tile);
    window.draw();
    assert!(panel(&window).is_none(), "the double click opened what it closed");
}

#[test]
fn the_second_click_does_not_move_the_drafted_plan() {
    drafted_under_its_x("assist-double-move", 900.0, |w| {
        let moves = |w: &&Widget| w.role == Role::Button && w.text.starts_with("Move") && w.text != en(Msg::AssistMove);
        w.widgets.iter().find(moves).expect("a move button").rect.center()
    });
}

#[test]
fn the_second_click_does_not_ask_to_delete_from_the_quarantine() {
    let f = fixture("assist-double-ask", Lang::En);
    held(&f, 3);
    let mut window = open(&f, 1120.0, 900.0);
    let button = |w: &Window| w.widgets.iter().find(|w| w.role == Role::Button && w.text.starts_with("Delete")).expect("a delete button").rect.center();
    double_click_under_its_x(&mut window, button);
    let s = f.core.shared.lock().unwrap();
    assert!(s.quarantine.confirm.is_none() && !s.quarantine.preparing(), "the double click asked");
}

/// The panel moved so that its X stands over the button `under` finds. Gives the X's centre.
fn x_over(window: &mut Window, under: impl Fn(&Window) -> Pos2) -> Pos2 {
    let target = under(window);
    stand(window, "moved");
    let close = named(window, en(Msg::AssistClose)).rect.center();
    let from = bar(window);
    drag(window, from, from + (target - close));
    let close = named(window, en(Msg::AssistClose)).rect.center();
    let below = under(window);
    assert!(close.distance(below) < 20.0, "{close:?} {below:?}");
    close
}

/// A double click on the panel's X brought over the button `under` finds.
fn double_click_under_its_x(window: &mut Window, under: impl Fn(&Window) -> Pos2) {
    let close = x_over(window, &under);
    let below = under(window);
    twice(window, close, below);
    window.draw();
    assert!(panel(window).is_none(), "the first click closed it");
}

/// The same place, clicked once on the X and, later than a double click, once more.
fn single_click_where_its_x_stood(window: &mut Window, under: impl Fn(&Window) -> Pos2) {
    let close = x_over(window, &under);
    click(window, en(Msg::AssistClose));
    assert!(panel(window).is_none(), "the click closed it");
    let below = under(window);
    assert!(close.distance(below) < 20.0, "{close:?} {below:?}");
    window.wait(1.0);
    window.click_at(close);
    window.draw();
}

/// A double click whose first closes the panel does nothing on a row under it, which asks for no
/// second click of its own; a single click elsewhere works at once, and so do double clicks that
/// move nothing.
#[test]
fn the_second_click_does_nothing_on_any_row_that_comes_under_the_pointer() {
    let f = fixture("assist-double-row", Lang::En);
    crate::frame_tests::fill_every_screen(&f);
    f.core.set_view(View::System);
    let mut window = open(&f, 1120.0, 900.0);
    let row = |w: &Window| {
        let ours = |name: &str| [Msg::AssistOpen, Msg::AssistQCleansWindows].iter().any(|m| en(*m) == name);
        w.rows().into_iter().find(|r| !ours(&r.text)).expect("a row")
    };
    let first = row(&window);
    stand(&mut window, "moved");
    let close = named(&window, en(Msg::AssistClose)).rect.center();
    let from = bar(&window);
    drag(&mut window, from, from + (first.rect.center() - close));
    let close = named(&window, en(Msg::AssistClose)).rect.center();
    let under = window.find(&first.text).expect("the row").rect.center();
    assert!(close.distance(under) < 5.0, "{close:?} {under:?}");
    twice(&mut window, close, under);
    window.draw();
    assert!(panel(&window).is_none());
    let expanded = |w: &Window| w.find(&first.text).expect("the row").expanded;
    guard_assert!("panel-second", expanded(&window) == Some(false), "the double click opened the row under it");
    // A click of its own, elsewhere on the row and at once.
    let elsewhere = under - vec2(100.0, 0.0);
    window.click_at(elsewhere);
    window.draw();
    assert_eq!(expanded(&window), Some(true), "a new click works at once");
    // A double click that moves nothing is two clicks, as ever.
    twice(&mut window, elsewhere, elsewhere);
    window.draw();
    assert_eq!(expanded(&window), Some(true), "opened and closed again, or closed and opened");
    window.wait(1.0);
    window.click_at(elsewhere);
    window.draw();
    assert_eq!(expanded(&window), Some(false));
}

#[test]
fn the_second_click_does_not_tick_the_box_that_the_closed_panel_uncovered() {
    let faster = |w: &Window| w.widgets.iter().find(|w| w.text == en(Msg::AppScanFaster)).expect("the box").clone();
    let at = move |w: &Window| faster(w).rect.center();
    for double in [false, true] {
        let f = fixture(&format!("assist-double-box-{double}"), Lang::En);
        let mut window = open(&f, 1120.0, 900.0);
        if double {
            double_click_under_its_x(&mut window, at);
            guard_assert!("panel-second", faster(&window).checked == Some(false), "the double click ticked the box");
        } else {
            single_click_where_its_x_stood(&mut window, at);
            assert_eq!(faster(&window).checked, Some(true), "a click there ticks the box");
        }
    }
}

/// Undocked by itself, and given another time to close, it counts from then.
#[test]
fn its_time_starts_afresh_when_it_undocks_by_itself_and_when_the_time_changes() {
    let f = fixture("assist-fresh-undock", Lang::En);
    let mut window = open(&f, 640.0, 400.0);
    f1(&mut window);
    click(&mut window, en(Msg::AssistDock));
    window.frame(vec![Event::PointerMoved(pos2(1.0, 1.0))]);
    window.wait(600.0);
    window.click_at(named(&window, "Space").rect.center());
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(matches!(window.app.assistant(), Layout::Beside(_)), "closed as it undocked: {:?}", window.app.assistant());
    window.wait(65.0);
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(panel(&window).is_none(), "then after its time");

    for (was, is) in [(None, Some(1)), (Some(5), Some(1))] {
        let f = fixture(&format!("assist-fresh-time-{was:?}"), Lang::En);
        f.core.set_assistant_closes(was);
        let mut window = open(&f, 1120.0, 720.0);
        f1(&mut window);
        window.frame(vec![Event::PointerMoved(pos2(20.0, 300.0))]);
        window.wait(200.0);
        window.frame(Vec::new());
        assert!(panel(&window).is_some());
        f.core.set_assistant_closes(is);
        window.frame(Vec::new());
        window.frame(Vec::new());
        assert!(panel(&window).is_some(), "{was:?}: closed at once");
        window.wait(65.0);
        window.frame(Vec::new());
        window.frame(Vec::new());
        assert!(panel(&window).is_none(), "{was:?}: then after its time");
    }
}

#[test]
fn in_the_screens_place_it_does_not_close_by_itself() {
    let f = fixture("assist-fill-stays", Lang::En);
    let mut window = open(&f, 480.0, 300.0);
    f1(&mut window);
    assert!(matches!(window.app.assistant(), Layout::Fill(_)), "{:?}", window.app.assistant());
    window.frame(vec![Event::PointerMoved(pos2(1.0, 1.0))]);
    assert_eq!(rest(&mut window), NEVER, "no wake-up");
    window.wait(600.0);
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(panel(&window).is_some());
    // Floating again, its time starts there.
    window.size = vec2(1120.0, 720.0);
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(matches!(window.app.assistant(), Layout::Beside(_)), "{:?}", window.app.assistant());
    window.wait(65.0);
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(panel(&window).is_none());
}

/// The pointer that leaves after a long rest over it starts the time there, and no wake-up is
/// asked while it rests.
#[test]
fn the_pointer_over_it_asks_no_wake_up_and_its_leaving_starts_the_time() {
    let f = fixture("assist-over-leaves", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    let over = panel(&window).unwrap().center();
    window.frame(vec![Event::PointerMoved(over)]);
    rest(&mut window);
    assert_eq!(window.app.assistant_wake(), None);
    window.wait(600.0);
    window.frame(vec![Event::PointerMoved(pos2(20.0, 300.0))]);
    window.frame(Vec::new());
    assert!(panel(&window).is_some(), "it closed as the pointer left");
}

#[test]
fn a_moved_panel_stays_where_it_is_for_a_control_it_does_not_cover() {
    let f = fixture("assist-focus-clear", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    let from = bar(&window);
    drag(&mut window, from, from - vec2(150.0, 80.0));
    let at = window.app.assistant();
    assert!(matches!(at, Layout::Over(_)));
    let gear = window.tab_to_named(en(Msg::SettingsTitle));
    assert!(!window.rect_of(gear).intersects(panel(&window).unwrap()));
    window.draw();
    assert_eq!(window.app.assistant(), at);
}

/// What the screen's own button does in this very frame may be a decision: neither the panel nor
/// the balloon is drawn in it.
#[test]
fn a_decision_the_screen_itself_began_draws_no_panel_and_no_balloon_in_that_frame() {
    for open_panel in [true, false] {
        let f = fixture(&format!("assist-second-reading-{open_panel}"), Lang::En);
        held(&f, 3);
        let mut window = open(&f, 1120.0, 900.0);
        if open_panel {
            f1(&mut window);
        }
        let balloon = en(Msg::AskDoQuarantine);
        assert!(window.find(balloon).is_some());
        let delete = window.widgets.iter().find(|w| w.role == Role::Button && w.text.starts_with("Delete")).expect("a delete button").rect.center();
        window.wait(1.0);
        window.click_at(delete);
        {
            let s = f.core.shared.lock().unwrap();
            assert!(s.quarantine.preparing() || s.quarantine.confirm.is_some(), "the premise: it began");
        }
        assert!(window.find(balloon).is_none(), "{open_panel}: the balloon in the frame that began it");
        assert!(window.find(en(Msg::AssistClose)).is_none(), "{open_panel}: the panel in the frame that began it");
    }
}

#[test]
fn its_right_edge_is_the_docks() {
    for (width, height) in [(900.0, 600.0), (640.0, 400.0)] {
        let f = fixture(&format!("assist-margin-{width}"), Lang::En);
        let mut window = open(&f, width, height);
        f1(&mut window);
        let panel = panel(&window).unwrap();
        // The dock's right edge: 900 wide at most with 12 around it in a full-size window, and 6
        // from each side of a smaller one.
        let regular = crate::ui::kit::Density::of(width, height) == crate::ui::kit::Density::Regular;
        let span = if regular { (width - 24.0).min(900.0) } else { width - 12.0 };
        let right = (width + span) / 2.0;
        assert!((panel.right() - right).abs() <= 1.0, "{width}x{height}: {panel:?} {right}");
    }
}

#[test]
fn tab_stops_only_on_named_controls_and_the_grip_still_moves_it() {
    let f = fixture("assist-stops", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    f1(&mut window);
    let (mut seen, mut wrong) = (Vec::new(), Vec::new());
    for _ in 0..80 {
        window.key(Key::Tab);
        let id = window.focused().expect("a stop");
        if seen.contains(&id) {
            break;
        }
        seen.push(id);
        let stop = window.ids.iter().position(|w| *w == id).map(|n| window.widgets[n].clone());
        let at = window.rect_of(id);
        // In the focus colour: the ring round it, or the edge of a box or a field inside it.
        let focus = crate::ui::kit::Palette::dark().focus;
        let ring = window.shapes.iter().any(|s| {
            matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.color == focus && at.expand(4.5).contains_rect(r.rect))
        });
        match stop {
            Some(w) if !matches!(w.role, Role::Unknown | Role::GenericContainer) && ring => {}
            other => wrong.push(format!("{at:?} ring {ring}: {other:?}")),
        }
    }
    assert!(seen.len() > 10 && wrong.is_empty(), "{} stops: {wrong:#?}", seen.len());

    let home = panel(&window).unwrap();
    window.tab_to_named(en(Msg::AssistMove));
    press(&mut window, Key::ArrowLeft, false);
    assert_eq!(panel(&window).unwrap().min, home.min - vec2(24.0, 0.0));
}
