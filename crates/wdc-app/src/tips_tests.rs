//! The tips of the navigation. Time is the test window's own, 0.1 s a frame: nothing sleeps.
//! Each test says what the machine's settings are.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, pos2, vec2, Key, Modifiers, Pos2, Rect, Shape};
use wdc_core::apply::ApplyReport;
use wdc_core::i18n::{Lang, Msg};
use wdc_testkit::guard_assert;

use crate::core::View;
use crate::platform::{Settings, SystemColors};
use crate::testing::{until, Agent, Fixture, Widget, Window, MENU_ENTRY};

const SIZES: [(f32, f32); 3] = [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)];

/// The navigation's destinations: the screen, its name and its sentence.
const EIGHT: [(View, Msg, Msg); 8] = [
    (View::Space, Msg::NavSpace, Msg::TipSpace),
    (View::Growth, Msg::NavGrowth, Msg::TipGrowth),
    (View::Explain, Msg::NavExplain, Msg::TipExplain),
    (View::Plan, Msg::NavPlan, Msg::TipPlan),
    (View::Quarantine, Msg::NavQuarantine, Msg::TipQuarantine),
    (View::System, Msg::NavSystem, Msg::TipSystem),
    (View::Programs, Msg::NavPrograms, Msg::TipPrograms),
    (View::Agent, Msg::NavAgent, Msg::TipAgent),
];

const NEVER: Duration = Duration::MAX;

fn machine(f: &Fixture, animations: bool, software: bool) {
    f.core.platform.replace(Some(Settings { animations, contrast: None, software }));
}

/// A fixture on a machine that moves nothing, so that only the tips' own rules ask for frames.
fn fixture(name: &str, lang: Lang) -> Fixture {
    let f = Fixture::new(name);
    *f.core.lang.lock().unwrap() = lang;
    machine(&f, false, false);
    f
}

fn open(f: &Fixture, width: f32, height: f32) -> Window {
    let mut window = Window::new(f, width, height);
    window.draw();
    window
}

fn destination(window: &Window, lang: Lang, n: usize) -> Widget {
    let name = lang.t(EIGHT[n].1);
    let found = window.widgets.iter().find(|w| w.role == Role::Tab && w.text == name);
    found.unwrap_or_else(|| panic!("no destination {name}: {:#?}", window.widgets)).clone()
}

fn moved(window: &mut Window, to: Pos2) -> Duration {
    window.frame(vec![egui::Event::PointerMoved(to)])
}

/// The pointer rests on the destination `n` until long after its tip is due.
fn rest(window: &mut Window, lang: Lang, n: usize) {
    let at = destination(window, lang, n).rect.center();
    for _ in 0..5 {
        moved(window, at);
    }
}

/// The destination whose tip is up.
fn up(window: &Window) -> Option<usize> {
    window.app.tip().map(|t| t.item)
}

fn says(window: &Window, lang: Lang, n: usize) -> bool {
    window.painted.iter().any(|p| p.text == lang.t(EIGHT[n].2))
}

fn key(window: &mut Window, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        window.frame(vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
    }
    window.frame(Vec::new());
}

/// Tabs until the focus is on the destination `n`.
fn tab_to(window: &mut Window, lang: Lang, n: usize, modifiers: Modifiers) {
    for _ in 0..80 {
        key(window, Key::Tab, modifiers);
        if focused(window, lang, n) {
            return;
        }
    }
    panic!("the focus never reached {n}");
}

fn focused(window: &Window, lang: Lang, n: usize) -> bool {
    let at = destination(window, lang, n).rect;
    window.focused().is_some_and(|id| window.rect_of(id) == at)
}

fn area(f: &Fixture) -> Rect {
    f.core.context().memory(|m| m.area_rect(egui::Id::unique("nav-tip"))).expect("a tip's area")
}

#[test]
fn every_tip_stands_right_above_its_item_inside_the_window_with_nothing_cut() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = fixture(&format!("tips-place-{width}-{}", lang.tag()), lang);
            f.core.set_view(View::Agent);
            let mut window = open(&f, width, height);
            let margin = if width < 400.0 { 4.0 } else { 6.0 };
            for (n, &(_, name, sentence)) in EIGHT.iter().enumerate() {
                moved(&mut window, pos2(1.0, 1.0));
                window.wait(1.0);
                rest(&mut window, lang, n);
                let said = format!("{width} {lang:?} {n}");
                let tip = window.app.tip().unwrap_or_else(|| panic!("{said}: no tip"));
                let item = destination(&window, lang, n).rect;
                assert_eq!(tip.item, n, "{said}");
                assert!((item.top() - tip.card.bottom() - 7.0).abs() <= 1.0, "{said}: {:?} over {item:?}", tip.card);
                assert!((tip.tail.x - item.center().x).abs() < 0.5 && tip.tail.y <= item.top(), "{said}: {:?} {item:?}", tip.tail);
                // The tail stands on the card's straight foot.
                assert!(tip.tail.x - 6.0 >= tip.card.left() && tip.tail.x + 6.0 <= tip.card.right(), "{said}: {tip:?}");
                let inner = Rect::from_min_max(pos2(margin, margin), pos2(width - margin, height - margin));
                assert!(inner.expand(0.5).contains_rect(tip.card), "{said}: {:?}", tip.card);
                // Where there is room, centred on its item.
                let free = item.center().x - tip.card.width() / 2.0 >= margin && item.center().x + tip.card.width() / 2.0 <= width - margin;
                assert!(!free || (tip.card.center().x - item.center().x).abs() <= 1.0, "{said}: {:?} {item:?}", tip.card);
                assert_eq!(tip.plate.is_some(), width > 400.0, "{said}");
                match width as u32 {
                    1120 => assert_eq!(tip.card.width(), 320.0, "{said}"),
                    640 => assert_eq!(tip.card.width(), 260.0, "{said}"),
                    _ => assert!(tip.card.width() <= 240.0, "{said}: {:?}", tip.card),
                }
                for words in [lang.t(name), lang.t(sentence)] {
                    let found = window.painted.iter().rev().find(|p| p.text == words && tip.card.expand(0.5).contains_rect(p.ink));
                    let p = found.unwrap_or_else(|| panic!("{said}: {words:?} is not whole in {:?}: {:#?}", tip.card, window.painted));
                    assert!(!p.elided, "{said}: {words}");
                    assert!(tip.plate.is_none_or(|plate| !plate.intersects(p.ink)), "{said}: {words} over the drawing");
                }
                // The tail is painted, pointing where it is said to.
                let painted = window.shapes.iter().any(|s| match &s.shape {
                    Shape::Path(path) => path.closed && path.points.len() == 3 && (path.points[2] - tip.tail).length() < 0.5,
                    _ => false,
                });
                assert!(painted, "{said}: no tail at {:?}", tip.tail);
            }
        }
    }
}

#[test]
fn a_tip_has_its_size_in_its_first_frame() {
    for animations in [false, true] {
        let f = fixture(&format!("tips-first-{animations}"), Lang::En);
        machine(&f, animations, false);
        let mut window = open(&f, 1120.0, 720.0);
        let at = destination(&window, Lang::En, 0).rect.center();
        moved(&mut window, at);
        window.wait(0.2);
        window.frame(Vec::new());
        assert_eq!(up(&window), Some(0), "{animations}");
        let tip = window.app.tip().expect("a tip");
        let whole = Rect::from_min_max(tip.card.min, pos2(tip.card.right(), tip.card.bottom() + 6.0));
        assert_eq!(area(&f), whole, "{animations}");
        assert!(says(&window, Lang::En, 0), "{animations}");
        // The card is painted, at its whole size, already risen at most four points.
        let card = window.shapes.iter().find_map(|s| match &s.shape {
            Shape::Rect(r) if r.rect.size() == tip.card.size() => Some(r.rect),
            _ => None,
        });
        let card = card.expect("the card");
        let below = card.top() - tip.card.top();
        assert!(if animations { below > 0.0 && below <= 4.0 } else { below == 0.0 }, "{animations}: {below}");
    }
}

#[test]
fn the_tip_shows_after_the_pointer_rests_a_quarter_of_a_second_asking_to_be_woken() {
    let f = fixture("tips-delay", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    let at = destination(&window, Lang::En, 1).rect.center();
    moved(&mut window, at);
    assert_eq!(up(&window), None);
    // The frames a pointer's arrival brings, then 0.24 s after it arrived.
    window.frame(Vec::new());
    window.wait(0.04);
    let delay = window.frame(Vec::new());
    assert_eq!(up(&window), None);
    assert!(delay > Duration::ZERO && delay <= Duration::from_millis(15), "{delay:?}");
    window.wait(-0.085);
    window.frame(Vec::new());
    assert_eq!(up(&window), Some(1), "0.255 s after it arrived");
    // And once it is up, nothing is asked for.
    window.frames_until_still();
    assert_eq!(window.frame(Vec::new()), NEVER);
}

#[test]
fn it_goes_in_the_frame_the_pointer_leaves_also_onto_the_card_which_takes_no_pointer() {
    let f = fixture("tips-leave", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    rest(&mut window, Lang::En, 0);
    assert_eq!(up(&window), Some(0));
    let tip = window.app.tip().expect("a tip");
    moved(&mut window, tip.card.center());
    assert_eq!(up(&window), None);
    assert!(!says(&window, Lang::En, 0), "{:#?}", window.painted);
    // Resting where the card was brings nothing back.
    for _ in 0..6 {
        window.frame(Vec::new());
    }
    assert_eq!(up(&window), None);
    // What lies under a tip is what a click there reaches.
    window.wait(1.0);
    rest(&mut window, Lang::En, 0);
    let under = f.core.context().layer_id_at(window.app.tip().expect("a tip").card.center());
    assert!(under.is_none_or(|layer| layer.order != egui::Order::Tooltip), "{under:?}");
}

#[test]
fn another_item_shows_its_own_at_once_while_one_is_up_or_was_a_moment_ago() {
    let f = fixture("tips-next", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    let at = |window: &Window, n| destination(window, Lang::En, n).rect.center();
    rest(&mut window, Lang::En, 0);
    let next = at(&window, 1);
    moved(&mut window, next);
    assert_eq!(up(&window), Some(1), "straight from the one before");
    moved(&mut window, pos2(1.0, 1.0));
    assert_eq!(up(&window), None);
    let next = at(&window, 2);
    moved(&mut window, next);
    assert_eq!(up(&window), Some(2), "0.1 s after the last one");
    moved(&mut window, pos2(1.0, 1.0));
    window.wait(0.2);
    let next = at(&window, 3);
    moved(&mut window, next);
    assert_eq!(up(&window), None, "0.3 s after the last one, it waits again");
    window.wait(0.2);
    window.frame(Vec::new());
    assert_eq!(up(&window), Some(3));
}

#[test]
fn a_held_button_shows_none_and_a_click_silences_its_item_until_the_pointer_leaves() {
    let f = fixture("tips-press", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    let at = destination(&window, Lang::En, 1).rect.center();
    rest(&mut window, Lang::En, 1);
    assert_eq!(up(&window), Some(1));
    window.pointer(at, true);
    assert_eq!(up(&window), None, "gone with the press");
    for _ in 0..6 {
        window.frame(Vec::new());
    }
    assert_eq!(up(&window), None, "none while it is held");
    window.pointer(at, false);
    for _ in 0..6 {
        moved(&mut window, at + vec2(2.0, 0.0));
    }
    assert_eq!(up(&window), None, "none after the click");
    moved(&mut window, pos2(1.0, 1.0));
    window.wait(1.0);
    rest(&mut window, Lang::En, 1);
    assert_eq!(up(&window), Some(1), "back once the pointer left");

    // A button held from elsewhere, over an item.
    moved(&mut window, pos2(1.0, 1.0));
    window.wait(1.0);
    window.pointer(pos2(300.0, 300.0), true);
    for _ in 0..6 {
        moved(&mut window, at);
    }
    assert_eq!(up(&window), None, "a drag shows none");
}

#[test]
fn touch_shows_none() {
    let f = fixture("tips-touch", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    let at = destination(&window, Lang::En, 1).rect.center();
    let touch = |phase| egui::Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos: at, force: None };
    // A finger that rests, with no button reported.
    window.frame(vec![touch(egui::TouchPhase::Start), egui::Event::PointerMoved(at)]);
    for _ in 0..6 {
        window.frame(Vec::new());
    }
    assert_eq!(up(&window), None);
    // The mouse afterwards has tips again.
    moved(&mut window, pos2(1.0, 1.0));
    rest(&mut window, Lang::En, 1);
    assert_eq!(up(&window), Some(1));
}

#[test]
fn the_keyboard_shows_the_tip_of_where_it_brings_the_focus_and_it_leaves_with_it() {
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
        let f = fixture(&format!("tips-tab-{}", modifiers.shift), Lang::En);
        let mut window = open(&f, 1120.0, 720.0);
        tab_to(&mut window, Lang::En, 0, modifiers);
        assert_eq!(up(&window), Some(0), "{modifiers:?}");
        key(&mut window, Key::ArrowRight, Modifiers::NONE);
        assert!(focused(&window, Lang::En, 1));
        assert_eq!(up(&window), Some(1), "{modifiers:?}: the arrows bring its own");
        key(&mut window, Key::ArrowLeft, Modifiers::NONE);
        assert_eq!(up(&window), Some(0), "{modifiers:?}");
        key(&mut window, Key::Tab, modifiers);
        assert!(!focused(&window, Lang::En, 0));
        // Tab goes on to the assistant's tile, which has a tip of its own; Shift+Tab into the screen.
        let next = (!modifiers.shift).then_some(8);
        assert_eq!(up(&window), next, "{modifiers:?}: it leaves with the focus");
        // And round the whole window, back onto the navigation.
        tab_to(&mut window, Lang::En, 0, modifiers);
        assert_eq!(up(&window), Some(0), "{modifiers:?}: after wrapping");
    }
}

#[test]
fn a_focus_the_program_moves_shows_no_tip() {
    let f = fixture("tips-program", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    let id = egui::Id::unique(("destination", View::Space as u8));
    f.core.context().memory_mut(|m| m.request_focus(id));
    for _ in 0..5 {
        window.frame(Vec::new());
    }
    assert!(focused(&window, Lang::En, 0));
    assert_eq!(up(&window), None);
}

#[test]
fn one_card_at_most_the_latest_of_pointer_and_focus() {
    let f = fixture("tips-one", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    rest(&mut window, Lang::En, 2);
    assert_eq!(up(&window), Some(2));
    tab_to(&mut window, Lang::En, 0, Modifiers::NONE);
    assert_eq!(up(&window), Some(0), "the focus came last");
    key(&mut window, Key::Tab, Modifiers::NONE);
    for _ in 0..6 {
        window.frame(Vec::new());
    }
    assert_eq!(up(&window), Some(8), "the pointer's does not return: the tile's, where Tab went");
    // The pointer after the focus: its own, and the focus's does not return.
    window.wait(1.0);
    tab_to(&mut window, Lang::En, 0, Modifiers::NONE);
    moved(&mut window, pos2(1.0, 1.0));
    rest(&mut window, Lang::En, 3);
    assert_eq!(up(&window), Some(3));
    moved(&mut window, pos2(1.0, 1.0));
    window.frame(Vec::new());
    assert_eq!(up(&window), None);
}

#[test]
fn escape_closes_the_tip_keeps_the_focus_and_does_nothing_else() {
    let f = fixture("tips-escape", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    tab_to(&mut window, Lang::En, 0, Modifiers::NONE);
    assert_eq!(up(&window), Some(0));
    window.key(Key::Escape);
    assert_eq!(up(&window), None);
    assert!(focused(&window, Lang::En, 0), "the focus stays on the item");
    for _ in 0..6 {
        window.frame(Vec::new());
    }
    assert_eq!(up(&window), None, "and it does not come back");
    key(&mut window, Key::Tab, Modifiers::NONE);
    key(&mut window, Key::Tab, Modifiers::SHIFT);
    assert_eq!(up(&window), Some(0), "back once the focus left and returned");

    // By the pointer, with the focus on a control of the page.
    let f = fixture("tips-escape-page", Lang::En);
    f.core.set_view(View::Settings);
    let mut window = open(&f, 1120.0, 720.0);
    let back = window.tab_to_named(Lang::En.t(Msg::SettingsBack));
    rest(&mut window, Lang::En, 1);
    assert_eq!(up(&window), Some(1));
    window.key(Key::Escape);
    assert_eq!(up(&window), None);
    assert_eq!(window.focused(), Some(back), "the focus stays on the page's control");
    assert!(f.core.shared.lock().unwrap().view == View::Settings, "that Escape does not go back");
    for _ in 0..6 {
        window.frame(Vec::new());
    }
    assert_eq!(up(&window), None, "not while the pointer stays");
    window.key(Key::Escape);
    assert!(f.core.shared.lock().unwrap().view != View::Settings, "the next one does");
}

#[test]
fn a_request_takes_the_tip_in_the_frame_it_appears_whether_up_or_about_to_show() {
    for waiting in [false, true] {
        let f = fixture(&format!("tips-request-{waiting}"), Lang::En);
        let mut window = open(&f, 1120.0, 720.0);
        let at = destination(&window, Lang::En, 1).rect.center();
        moved(&mut window, at);
        if !waiting {
            rest(&mut window, Lang::En, 1);
            assert_eq!(up(&window), Some(1));
        }
        let mut agent = Agent::connect(&f);
        agent.apply(&f.long_plan(1), false);
        f.open_id();
        for _ in 0..6 {
            window.frame(Vec::new());
            assert_eq!(up(&window), None, "{waiting}");
            assert!(!says(&window, Lang::En, 1), "{waiting}");
        }
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }
}

/// A quarantine with `n` held items, its screen open and its confirmation asked for when `ask`.
fn held(f: &Fixture, n: usize) {
    let entry = |i: usize| wdc_core::quarantine::Entry {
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
    };
    f.hello(true);
    wdc_core::quarantine::record(&f.data, &(0..n).map(entry).collect::<Vec<_>>()).unwrap();
    f.core.set_view(View::Quarantine);
    f.core.shared.lock().unwrap().quarantine.hello = Some(true);
    f.core.refresh_quarantine();
    until("the held list", || f.core.shared.lock().unwrap().quarantine.listing().items.len() == n);
}

fn ask_to_delete(f: &Fixture) {
    f.core.start_delete(true);
    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
}

fn unseen(f: &Fixture) -> usize {
    f.core.shared.lock().unwrap().quarantine.confirm.as_ref().expect("a confirmation").seen.unseen()
}

#[test]
fn no_tip_on_a_confirmation() {
    for waiting in [false, true] {
        let f = fixture(&format!("tips-confirm-{waiting}"), Lang::En);
        held(&f, 1);
        let mut window = open(&f, 1120.0, 720.0);
        let at = destination(&window, Lang::En, 1).rect.center();
        moved(&mut window, at);
        if !waiting {
            rest(&mut window, Lang::En, 1);
            assert_eq!(up(&window), Some(1));
        }
        ask_to_delete(&f);
        window.frame(Vec::new());
        guard_assert!("tip-decision", up(&window).is_none() && !says(&window, Lang::En, 1), "a tip on the confirmation");
        for _ in 0..6 {
            window.frame(Vec::new());
        }
        guard_assert!("tip-decision", up(&window).is_none(), "a tip came over the confirmation");
        // Nor by the keyboard.
        moved(&mut window, pos2(1.0, 1.0));
        tab_to(&mut window, Lang::En, 4, Modifiers::NONE);
        guard_assert!("tip-decision", up(&window).is_none(), "a tip by the keyboard over the confirmation");
    }
}

/// The result of an act that moved nothing.
fn report() -> Arc<ApplyReport> {
    Arc::new(ApplyReport {
        plan_hash: "d3m0".into(),
        moved: 0,
        items: vec![],
        skipped: 0,
        moved_bytes: 0,
        skipped_bytes: 0,
        purged_bytes: None,
        expected_freed_bytes: 0,
        volumes: vec![],
        purge: None,
        quarantine_held_bytes: 0,
        proof: wdc_core::presence::Proof::new(wdc_core::presence::Method::AppApproval),
    })
}

#[test]
fn no_tip_on_a_result_nor_while_an_act_runs() {
    let f = fixture("tips-result", Lang::En);
    f.core.set_view(View::Plan);
    f.core.shared.lock().unwrap().approval.last_apply = Some(report());
    let mut window = open(&f, 1120.0, 720.0);
    rest(&mut window, Lang::En, 1);
    assert_eq!(up(&window), None);
    moved(&mut window, pos2(1.0, 1.0));
    f.core.shared.lock().unwrap().approval.last_apply = None;
    window.wait(1.0);
    rest(&mut window, Lang::En, 1);
    assert_eq!(up(&window), Some(1), "back where there is no result");

    // An approved act that waits for the change lock.
    moved(&mut window, pos2(1.0, 1.0));
    let lock = f.core.hold_changes();
    let cache = f.cache("CachedData");
    let mut agent = Agent::connect(&f);
    f.hello(false);
    agent.apply(&f.plan(&[&cache]), false);
    f.core.approve(f.settle());
    until("the act", || f.core.running().is_some());
    f.core.set_view(View::Plan);
    window.wait(1.0);
    for _ in 0..3 {
        window.frame(Vec::new());
    }
    let at = destination(&window, Lang::En, 1).rect.center();
    for _ in 0..5 {
        moved(&mut window, at);
    }
    assert_eq!(up(&window), None, "none while it runs");
    drop(lock);
    agent.result().expect("done");
}

/// The focus stands on the Plan destination; Right is pressed, and that frame alone is drawn.
fn right_from_plan(f: &Fixture, window: &mut Window) {
    let id = egui::Id::unique(("destination", View::Plan as u8));
    f.core.context().memory_mut(|m| m.request_focus(id));
    window.frame(Vec::new());
    assert!(focused(window, Lang::En, 3));
    assert_eq!(up(window), None);
    let press = egui::Event::Key { key: Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    window.frame(vec![press]);
    assert!(f.core.shared.lock().unwrap().view == View::Quarantine);
}

#[test]
fn no_tip_in_the_press_that_leaves_a_result() {
    let f = fixture("tips-leave-result", Lang::En);
    f.core.set_view(View::Plan);
    f.core.shared.lock().unwrap().approval.last_apply = Some(report());
    let mut window = open(&f, 1120.0, 720.0);
    right_from_plan(&f, &mut window);
    guard_assert!("tip-decision", up(&window).is_none() && !says(&window, Lang::En, 4), "a tip over the result");
    // The next frame draws the screen the keyboard brought, with its tip.
    window.frame(Vec::new());
    assert_eq!(up(&window), Some(4));
}

#[test]
fn no_tip_in_the_press_that_leaves_a_running_act() {
    let f = fixture("tips-leave-running", Lang::En);
    let lock = f.core.hold_changes();
    let cache = f.cache("CachedData");
    let mut agent = Agent::connect(&f);
    f.hello(false);
    agent.apply(&f.plan(&[&cache]), false);
    f.core.approve(f.settle());
    until("the act", || f.core.running().is_some());
    f.core.set_view(View::Plan);
    let mut window = open(&f, 1120.0, 720.0);
    right_from_plan(&f, &mut window);
    guard_assert!("tip-decision", up(&window).is_none() && !says(&window, Lang::En, 4), "a tip over the running act");
    drop(lock);
    agent.result().expect("done");
}

#[test]
fn a_held_escape_closes_the_tip_and_nothing_else() {
    let f = fixture("tips-escape-held", Lang::En);
    f.core.set_view(View::Settings);
    let mut window = open(&f, 1120.0, 720.0);
    let back = window.tab_to_named(Lang::En.t(Msg::SettingsBack));
    rest(&mut window, Lang::En, 1);
    assert_eq!(up(&window), Some(1));
    let escape = |pressed| egui::Event::Key { key: Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    // The key's repeats arrive as presses with no release between; egui marks them.
    for _ in 0..4 {
        window.frame(vec![escape(true)]);
        assert_eq!(up(&window), None);
        assert!(f.core.shared.lock().unwrap().view == View::Settings, "a repeat went back");
        assert_eq!(window.focused(), Some(back), "a repeat took the focus");
    }
    // Also a frame with no repeat in it, and one with a repeat and the release.
    window.frame(Vec::new());
    window.frame(vec![escape(true), escape(false)]);
    assert!(f.core.shared.lock().unwrap().view == View::Settings);
    assert_eq!(window.focused(), Some(back));
    window.frame(vec![escape(true)]);
    assert!(f.core.shared.lock().unwrap().view != View::Settings, "the next press goes back");
}

#[test]
fn a_window_without_the_focus_has_no_tip_and_coming_back_opens_none() {
    let f = fixture("tips-away", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    let settle = |window: &mut Window| {
        for _ in 0..6 {
            window.frame(Vec::new());
        }
    };
    rest(&mut window, Lang::En, 1);
    assert_eq!(up(&window), Some(1));
    window.focused = false;
    window.frame(Vec::new());
    assert_eq!(up(&window), None, "gone with the window's focus");
    window.focused = true;
    settle(&mut window);
    assert_eq!(up(&window), None, "not back by itself");

    // Behind another window the pointer raises none, nor does coming back to it.
    window.focused = false;
    moved(&mut window, pos2(1.0, 1.0));
    window.wait(1.0);
    rest(&mut window, Lang::En, 2);
    assert_eq!(up(&window), None, "none while away");
    window.focused = true;
    settle(&mut window);
    assert_eq!(up(&window), None, "none on coming back");
    moved(&mut window, pos2(1.0, 1.0));
    rest(&mut window, Lang::En, 2);
    assert_eq!(up(&window), Some(2), "back once the pointer left");

    // The keyboard's.
    moved(&mut window, pos2(1.0, 1.0));
    tab_to(&mut window, Lang::En, 0, Modifiers::NONE);
    assert_eq!(up(&window), Some(0));
    window.focused = false;
    window.frame(Vec::new());
    assert_eq!(up(&window), None);
    window.focused = true;
    settle(&mut window);
    assert_eq!(up(&window), None, "not back by itself");
}

#[test]
fn a_focus_tip_leaves_the_resting_pointer_silent() {
    let f = fixture("tips-focus-mutes", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    rest(&mut window, Lang::En, 2);
    tab_to(&mut window, Lang::En, 0, Modifiers::NONE);
    assert_eq!(up(&window), Some(0));
    // A menu that opens and closes under a still pointer: without the focus having had the last
    // word, the pointer's rest would start over.
    window.open_menu();
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(window.find(MENU_ENTRY).is_some());
    window.key(Key::Escape);
    for _ in 0..6 {
        window.frame(Vec::new());
    }
    assert!(window.find(MENU_ENTRY).is_none());
    assert_eq!(up(&window), None);
}

#[test]
fn none_while_a_menu_is_open() {
    let f = fixture("tips-menu", Lang::En);
    let mut window = open(&f, 1120.0, 720.0);
    rest(&mut window, Lang::En, 1);
    window.open_menu();
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(window.find(MENU_ENTRY).is_some());
    assert_eq!(up(&window), None);
    for _ in 0..6 {
        window.frame(Vec::new());
    }
    assert_eq!(up(&window), None);
}

#[test]
fn what_lies_under_a_tip_is_not_seen_and_counts_once_it_has_gone() {
    let f = fixture("tips-seen", Lang::En);
    f.core.set_view(View::Growth);
    let mut window = open(&f, 1120.0, 720.0);
    rest(&mut window, Lang::En, 1);
    let tip = window.app.tip().expect("a tip").card;
    let ctx = f.core.context();
    assert!(!crate::ui::uncovered(&ctx, tip));
    let clear = Rect::from_min_size(Pos2::ZERO, vec2(10.0, 10.0));
    assert!(crate::ui::uncovered(&ctx, clear));
    // The pointer's own frame asks for one more, after which nothing lies there.
    let delay = moved(&mut window, pos2(1.0, 1.0));
    assert_eq!(delay, Duration::ZERO);
    window.frames_until_still();
    assert!(crate::ui::uncovered(&ctx, tip));
}

#[test]
fn a_confirmations_rows_count_without_input_after_a_tip() {
    let run = |tip: bool| {
        let f = fixture(&format!("tips-rows-{tip}"), Lang::En);
        held(&f, 30);
        let mut window = open(&f, 640.0, 400.0);
        let at = destination(&window, Lang::En, 4).rect.center();
        for _ in 0..5 {
            moved(&mut window, if tip { at } else { pos2(1.0, 1.0) });
        }
        assert_eq!(up(&window).is_some(), tip);
        let covered = window.app.tip().map(|t| t.card);
        ask_to_delete(&f);
        window.draw();
        assert_eq!(up(&window), None);
        let list = window.app.confirm_visible();
        assert!(covered.is_none_or(|card| card.intersects(list)), "{covered:?} {list:?}");
        unseen(&f)
    };
    let (with, without) = (run(true), run(false));
    assert!(without < 30);
    assert_eq!(with, without);
}

#[test]
fn a_drawing_plays_once_and_then_no_frame_is_asked_for() {
    let f = fixture("tips-play", Lang::En);
    machine(&f, true, false);
    let mut window = open(&f, 1120.0, 720.0);
    let at = destination(&window, Lang::En, 0).rect.center();
    moved(&mut window, at);
    window.wait(0.2);
    window.frame(Vec::new());
    assert_eq!(up(&window), Some(0));
    // It is up for 1.2 s from here.
    for _ in 0..11 {
        assert_eq!(window.frame(Vec::new()), Duration::ZERO);
    }
    window.wait(0.1);
    window.frames_until_still();
    assert_eq!(window.frame(Vec::new()), NEVER);
    assert_eq!(up(&window), Some(0), "it stays");
    // Once only: resting on, much later, plays nothing again.
    window.wait(5.0);
    assert_eq!(moved(&mut window, at + vec2(1.0, 0.0)), Duration::ZERO, "the pointer's own frame");
    window.frames_until_still();
    assert_eq!(window.frame(Vec::new()), NEVER);
}

/// The first frame of the tip is the drawing's last where nothing may move: it is painted the
/// same a second later, and no frame is asked for to play it.
#[test]
fn where_nothing_may_move_the_first_frame_is_the_final_drawing() {
    for (name, animations, software, tips) in
        [("switch", true, false, false), ("reduced", false, false, true), ("software", true, true, true)]
    {
        let f = fixture(&format!("tips-still-{name}"), Lang::En);
        machine(&f, animations, software);
        f.core.set_animate_tips(tips);
        let mut window = open(&f, 1120.0, 720.0);
        let at = destination(&window, Lang::En, 5).rect.center();
        moved(&mut window, at);
        window.wait(0.2);
        window.frame(Vec::new());
        assert_eq!(up(&window), Some(5), "{name}");
        let first: Vec<Shape> = plate_shapes(&window);
        // The frame of the area's first showing and the one after it, and no motion.
        let frames = window.frames_until_still();
        assert!(frames <= 3, "{name}: {frames}");
        window.wait(2.0);
        window.frame(Vec::new());
        assert_eq!(plate_shapes(&window), first, "{name}");
    }
}

/// The shapes painted on the drawing's plate.
fn plate_shapes(window: &Window) -> Vec<Shape> {
    let plate = window.app.tip().expect("a tip").plate.expect("a drawing").expand(0.5);
    let on = window.shapes.iter().map(|s| &s.shape).filter(|s| !matches!(s, Shape::Noop) && plate.contains_rect(s.visual_bounding_rect()));
    on.cloned().collect()
}

#[test]
fn a_change_of_either_switch_while_it_plays_ends_it_at_the_final_drawing() {
    for name in ["switch", "windows"] {
        let f = fixture(&format!("tips-change-{name}"), Lang::En);
        machine(&f, true, false);
        let mut window = open(&f, 1120.0, 720.0);
        rest(&mut window, Lang::En, 7);
        assert_eq!(up(&window), Some(7));
        let playing = plate_shapes(&window);
        match name {
            "switch" => f.core.set_animate_tips(false),
            _ => machine(&f, false, false),
        }
        window.frame(Vec::new());
        window.frames_until_still();
        let ended = plate_shapes(&window);
        assert_ne!(ended, playing, "{name}");
        // Turned on again, it does not start over.
        f.core.set_animate_tips(true);
        machine(&f, true, false);
        // The first frame already: a drawing that started over would not be at its end yet.
        window.frame(Vec::new());
        assert_eq!(plate_shapes(&window), ended, "{name}");
    }
}

#[test]
fn each_destination_is_described_by_its_sentence_and_the_card_adds_no_name() {
    for (width, height) in SIZES {
        for lang in [Lang::En, Lang::PtBr] {
            let f = fixture(&format!("tips-said-{width}-{}", lang.tag()), lang);
            let mut window = open(&f, width, height);
            let described = |window: &Window| {
                for (n, &(.., sentence)) in EIGHT.iter().enumerate() {
                    assert_eq!(destination(window, lang, n).description.as_deref(), Some(lang.t(sentence)), "{width} {lang:?} {n}");
                }
            };
            described(&window);
            let names = |window: &Window| window.read.clone();
            let before = names(&window);
            rest(&mut window, lang, 1);
            assert_eq!(up(&window), Some(1));
            described(&window);
            assert_eq!(names(&window), before, "{width} {lang:?}: the tip adds no name");
        }
    }
}

#[test]
fn in_high_contrast_a_tip_has_only_the_systems_colours() {
    let c = SystemColors {
        window: egui::Color32::BLACK,
        window_text: egui::Color32::WHITE,
        highlight: egui::Color32::from_rgb(26, 235, 255),
        highlight_text: egui::Color32::from_rgb(1, 0, 0),
        hotlight: egui::Color32::YELLOW,
        gray_text: egui::Color32::from_rgb(63, 242, 63),
    };
    let f = fixture("tips-contrast", Lang::En);
    f.core.platform.replace(Some(Settings { animations: true, contrast: Some(c), software: false }));
    let mut window = open(&f, 1120.0, 720.0);
    rest(&mut window, Lang::En, 0);
    let tip = window.app.tip().expect("a tip");
    let at = tip.card.expand(8.0);
    let system = [egui::Color32::TRANSPARENT, c.window, c.window_text, c.hotlight, c.highlight];
    for shape in window.shapes.iter().map(|s| &s.shape) {
        let used = match shape {
            Shape::Rect(r) if at.contains_rect(r.rect) => vec![r.fill, r.stroke.color],
            Shape::Circle(r) if at.contains_rect(r.visual_bounding_rect()) => vec![r.fill, r.stroke.color],
            _ => vec![],
        };
        assert!(used.iter().all(|u| system.contains(u)), "{used:?}: {shape:?}");
    }
}
