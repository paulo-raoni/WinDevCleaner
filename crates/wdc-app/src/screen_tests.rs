//! The request on screen: what is drawn, what counts as seen, and what a click or a key does.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Key};
use wdc_testkit::guard_assert;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine;

use crate::core::View;
use crate::testing::{until, Agent, Fixture, Window};
use crate::ui::item_words;

const APPROVE: &str = "Approve";
/// The first answer where every item is deleted now.
const DELETE: &str = "Delete for good";
const REJECT: &str = "Reject";
/// How the name of an editor cache's row begins.
const ROW: &str = "VS Code cache";

fn unseen(f: &Fixture) -> usize {
    f.card().expect("a request").seen.unseen()
}

/// Pages down to the end of the list, with the keyboard.
fn page_to_the_end(f: &Fixture, window: &mut Window) {
    for _ in 0..200 {
        if unseen(f) == 0 {
            return;
        }
        window.key(Key::PageDown);
    }
}

/// The rows of the list whose head, the row less the `pad` under it, ends above what cuts the
/// list: the ones that are on screen whole, or were when it was at its top.
fn heads_shown(window: &Window, pad: f32) -> usize {
    let list = window.app.request_visible();
    window.rows().iter().filter(|r| r.rect.top() + pad >= list.top() - 0.5 && r.rect.bottom() - pad <= list.bottom() + 0.5).count()
}

/// The room a row has under its head.
fn row_pad(width: f32) -> f32 {
    if width >= 900.0 {
        10.0
    } else {
        7.0
    }
}

/// An open request of `rows` items of as many rules, so a row each, and its window not yet drawn.
fn open_mixed(name: &str, rows: usize, purge_now: bool, lang: Lang, hello: bool) -> (Fixture, Agent) {
    let f = Fixture::new(name);
    *f.core.lang.lock().unwrap() = lang;
    f.hello(hello);
    let plan = f.mixed_plan(rows);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, purge_now);
    f.open_id();
    (f, agent)
}

/// The sign over the answers, whole: how many of the `of` rows, each of one item, are unseen.
fn sign_of(lang: Lang, unseen: usize, of: usize, purge_now: bool) -> String {
    let count = lang.fmt(Msg::AppSignOfItems, &[("n", &unseen.to_string()), ("m", &of.to_string())]);
    format!("{count} {}", lang.t(if purge_now { Msg::AppSignThenDelete } else { Msg::AppSignMoveWaits }))
}

fn inside(window: &Window, text: &str) -> bool {
    let w = window.widget(text);
    egui::Rect::from_min_size(egui::Pos2::ZERO, window.size).contains_rect(w.rect)
}

#[test]
fn a_long_list_in_both_sizes_and_languages_is_seen_by_scrolling_it() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let (f, mut agent) = open_mixed(&format!("screen-long-{width}-{}", lang.tag()), 17, true, lang, true);
            let mut window = Window::new(&f, width, height);
            window.draw();
            let (approve, reject) = (lang.t(Msg::AppDeleteHello), lang.t(Msg::AppReject));
            assert!(inside(&window, approve) && inside(&window, reject), "{width} {lang:?}: {:#?}", window.widgets);
            assert!(window.widget(approve).disabled && !window.widget(reject).disabled);
            assert_eq!(window.rows().len(), 17);
            assert_eq!(unseen(&f), 17 - heads_shown(&window, row_pad(width)), "{width} {lang:?}");
            assert!(unseen(&f) > 8, "{width} {lang:?}: {}", unseen(&f));
            assert!(inside(&window, &sign_of(lang, unseen(&f), 17, true)), "the sign follows the count");

            page_to_the_end(&f, &mut window);
            assert_eq!(unseen(&f), 0, "{width} {lang:?}: every row is inside the clip");
            f.core.fake.advance(Duration::from_millis(500));
            window.draw();
            assert!(!window.widget(approve).disabled);
            assert!(!window.shows(lang.t(Msg::AppSignThenDelete)));
            f.core.disconnect_agent();
            assert!(agent.result().is_err());
        }
    }
}

#[test]
fn the_first_frame_counts_only_the_items_shown_above_the_answers() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let (f, mut agent) = open_mixed(&format!("screen-first-frame-{width}"), 17, true, Lang::En, false);
        let mut window = Window::new(&f, width, height);
        window.frame(Vec::new());
        // The list ends where the sign of what was not seen begins.
        let bar = window.widget(&sign_of(Lang::En, 17, 17, true)).rect.top();
        assert_eq!(window.rows().len(), 17);
        let list = window.app.request_visible();
        assert!(list.bottom() <= bar, "{width}: {list:?} {bar}");
        let above = heads_shown(&window, row_pad(width));
        assert!(above > 0 && above < 17, "{width}: {above}");
        assert_eq!(17 - unseen(&f), above, "{width}");
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }
}

#[test]
fn the_end_and_a_jump_over_the_middle_are_not_enough() {
    let (f, mut agent) = open_mixed("screen-jump", 17, true, Lang::En, false);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let at_the_top = unseen(&f);
    window.key(Key::End);
    assert!(unseen(&f) < at_the_top);
    // What the end put on screen is counted, and no row that the jump passed over.
    assert_eq!(at_the_top - unseen(&f), heads_shown(&window, row_pad(1120.0)));
    assert!(unseen(&f) > 0, "the middle was never shown");
    assert!(window.widget(DELETE).disabled);
    window.click(DELETE);
    assert!(f.card().is_some_and(|c| !c.busy), "a click on the disabled button approves nothing");
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

#[test]
fn nothing_counts_as_seen_in_a_window_without_focus_or_minimised() {
    let f = Fixture::new("screen-unfocused");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.open_id();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.focused = false;
    window.draw();
    assert_eq!(unseen(&f), 1);
    window.focused = true;
    window.minimised = true;
    window.draw();
    assert_eq!(unseen(&f), 1);
    window.minimised = false;
    window.draw();
    assert_eq!(unseen(&f), 0);
    assert!(!window.shows("not shown yet"));
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

#[test]
fn a_window_resized_or_translated_half_way_still_ends_with_everything_seen() {
    let f = Fixture::new("screen-resize");
    let plan = f.long_plan(12);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, true);
    f.open_id();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    window.key(Key::PageDown);
    window.size = egui::vec2(640.0, 400.0);
    *f.core.lang.lock().unwrap() = Lang::PtBr;
    window.draw();
    window.key(Key::Home);
    page_to_the_end(&f, &mut window);
    assert_eq!(unseen(&f), 0);
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

#[test]
fn a_deletion_can_be_read_and_approved_with_the_keyboard_alone() {
    let f = Fixture::new("screen-keyboard");
    let (one, two) = (f.cache("CachedData"), f.cache("GPUCache"));
    let plan = f.plan(&[&one, &two]);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, true);
    f.open_id();
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    page_to_the_end(&f, &mut window);
    assert_eq!(unseen(&f), 0);
    f.core.fake.advance(Duration::from_millis(500));
    window.tab_to(window.widget(DELETE).rect.center());
    window.key(Key::Enter);
    assert_eq!(agent.result().expect("approved")["status"], "approved");
    assert!(!one.exists() && !two.exists());
    assert!(quarantine::list(&f.data).is_empty(), "deleted for good");
}

/// With the focus on each answer in turn, Down and Up move the list and leave the focus there;
/// Tab moves it.
pub(crate) fn arrows_scroll_and_keep_the_focus(window: &mut Window, answers: [&str; 2], in_the_list: &str) {
    let top = |window: &Window| window.widgets.iter().find(|w| w.text.contains(in_the_list)).expect("in the list").rect.top();
    for answer in answers {
        let focused = window.tab_to(window.widget(answer).rect.center());
        let start = top(window);
        for _ in 0..3 {
            window.key(Key::ArrowDown);
            assert_eq!(window.focused(), Some(focused), "Down left {answer}");
        }
        assert!(top(window) < start, "Down did not scroll with the focus on {answer}");
        for _ in 0..3 {
            window.key(Key::ArrowUp);
            assert_eq!(window.focused(), Some(focused), "Up left {answer}");
        }
        assert_eq!(top(window), start, "Up did not scroll back with the focus on {answer}");
        window.key(Key::Tab);
        assert_ne!(window.focused(), Some(focused), "Tab did not leave {answer}");
    }
}

#[test]
fn up_and_down_scroll_the_request_and_leave_the_focus_on_the_answer() {
    let (f, mut agent) = open_mixed("screen-arrows", 17, false, Lang::En, false);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    arrows_scroll_and_keep_the_focus(&mut window, [APPROVE, REJECT], ROW);
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

#[test]
fn the_second_click_of_a_double_click_does_not_approve_the_next_request() {
    let f = Fixture::new("screen-double-approve");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.settle();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    // Windows' double-click time may be longer than the half second.
    f.core.context().options_mut(|o| o.input_options.max_double_click_delay = 5.0);
    let at = window.widget(APPROVE).rect.center();
    window.click_at(at);
    assert_eq!(agent.result().expect("answered")["status"], "approved");
    // The agent asks again at once: the next card comes under the pointer, and it is on screen
    // for the half second before the second click.
    agent.apply(&plan, false);
    let second = f.open_id();
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.click_at(at);
    let waits = || f.card().is_some_and(|c| c.id == second && !c.busy);
    guard_assert!("answer-second", waits(), "the second click approved the next request");
    // A click of its own, later, approves.
    window.wait(6.0);
    window.click_at(at);
    assert_eq!(agent.result().expect("answered")["status"], "approved");
    // And the keyboard approves also right after a press of the pointer changed the screen.
    agent.apply(&plan, false);
    f.open_id();
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.click_at(at);
    assert!(f.card().is_some_and(|c| !c.busy), "the second click approved");
    window.tab_to(at);
    window.key(Key::Enter);
    assert_eq!(agent.result().expect("answered")["status"], "approved");
}

#[test]
fn a_request_says_that_it_waits_for_the_person_until_it_is_approved_and_runs() {
    for lang in [Lang::En, Lang::PtBr] {
        let (waits, runs) = match lang {
            Lang::En => ("waiting for you", "running"),
            Lang::PtBr => ("esperando você", "em andamento"),
        };
        let (f, mut agent) = open_request(&format!("screen-asking-{}", lang.tag()), 1, false, lang);
        let id = f.settle();
        f.core.decide_later();
        f.core.set_view(View::Agent);
        let mut window = Window::new(&f, 1120.0, 720.0);
        // The strip's line of the last call, and the status in the Agent screen's list.
        let says = |window: &Window, status: &str| {
            let strip = window.widgets.iter().any(|w| w.text.ends_with(&format!(" \u{b7} {status}")));
            (strip, window.find(status).is_some())
        };
        window.draw();
        assert_eq!(says(&window, waits), (true, true), "{:#?}", window.widgets);
        assert_eq!(says(&window, runs), (false, false), "{:#?}", window.widgets);
        // Approved, and the act waits for another change to end: it is running.
        let changes = f.core.hold_changes();
        f.core.approve(id);
        until("the answer", || f.card().is_none());
        // A running act asks for one frame a second: not waited for.
        window.frame(Vec::new());
        window.frame(Vec::new());
        let shown = (says(&window, waits), says(&window, runs));
        drop(changes);
        assert_eq!(shown, ((false, false), (true, true)), "{:#?}", window.widgets);
        assert_eq!(agent.result().expect("answered")["status"], "approved");
    }
}

#[test]
fn the_act_of_a_request_is_not_made_again_for_each_frame() {
    let (f, agent) = open_request("screen-act-once", 3, true, Lang::En);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let made = || crate::core::act::MADE.with(|made| made.get());
    let before = made();
    for _ in 0..5 {
        window.frame(Vec::new());
    }
    assert_eq!(made(), before, "acts made while the card was drawn");
    end(f, agent);
}

#[test]
fn a_click_meant_for_one_request_never_answers_the_next() {
    let f = Fixture::new("screen-double");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.open_id();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    let at = window.widget(APPROVE).rect.center();

    // Pressed on this request, released on the next.
    window.pointer(at, true);
    let first = f.open_id();
    f.core.reject(first);
    assert!(agent.result().is_ok());
    agent.apply(&plan, false);
    let second = f.open_id();
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.pointer(at, false);
    assert!(f.card().is_some_and(|c| c.id == second && !c.busy), "the release answered nothing");

    // A double click: the first approves this request, the second finds the next one just shown.
    window.click_at(at);
    assert!(agent.result().is_ok());
    agent.apply(&plan, false);
    let third = f.open_id();
    window.draw();
    window.click_at(at);
    assert!(f.card().is_some_and(|c| c.id == third && !c.busy), "the second click answered nothing");

    // A focus on this request's button is not one on the next's.
    window.tab_to(at);
    f.core.reject(third);
    assert!(agent.result().is_ok());
    agent.apply(&plan, false);
    let fourth = f.open_id();
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.key(Key::Enter);
    assert!(f.card().is_some_and(|c| c.id == fourth && !c.busy), "the key answered nothing");
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

#[test]
fn with_three_notices_the_small_window_keeps_the_list_and_the_answers() {
    use crate::core::notice::{Asked, Who, Why};
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("screen-notices-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        f.hello(true);
        let plan = f.long_plan(48);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, true);
        f.open_id();
        let mut window = Window::new(&f, 640.0, 400.0);
        {
            let mut s = f.core.shared.lock().unwrap();
            s.notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
            s.notice.push(Who::Agent("Demo Agent".into()), Asked::Plan("d3m0".into()), Why::Busy);
            s.follow(View::Growth, Who::You);
            s.approval.approval.as_mut().unwrap().error = Some(wdc_core::presence::PresenceError::Canceled);
        }
        window.draw();
        assert!(window.app.list_height() >= 80.0, "{lang:?}: {}", window.app.list_height());
        let (approve, reject) = (lang.t(Msg::AppDeleteHello), lang.t(Msg::AppReject));
        assert!(inside(&window, approve) && inside(&window, reject), "{lang:?}: {:#?}", window.widgets);
        page_to_the_end(&f, &mut window);
        assert_eq!(unseen(&f), 0, "{lang:?}");
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }
}

#[test]
fn a_waiting_request_is_announced_elsewhere_and_in_the_taskbar() {
    let f = Fixture::new("screen-announced");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert!(!window.shows("waits for your answer"));
    agent.apply(&plan, false);
    let id = f.open_id();
    window.draw();
    assert!(!window.shows("waits for your answer"), "not on the plan screen");
    f.core.set_view(View::Growth);
    window.draw();
    assert!(window.shows("Demo Agent waits for your answer (5:00)"), "{:#?}", window.widgets);
    f.core.fake.advance(Duration::from_secs(1));
    until("the countdown", || f.card().is_some_and(|c| c.left_secs == 299));
    window.draw();
    assert!(window.shows("(4:59)"));
    window.click("Review");
    window.draw();
    assert!(f.core.shared.lock().unwrap().view == View::Plan && window.find(REJECT).is_some());
    f.core.reject(id);
    assert!(agent.result().is_ok());
    window.draw();
    use egui::{UserAttentionType as Kind, ViewportCommand::RequestUserAttention as Attention};
    let kinds: Vec<Kind> = window
        .commands
        .iter()
        .filter_map(|c| match c {
            Attention(k) => Some(*k),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, [Kind::Critical, Kind::Reset]);

    // The message stays until the person dismisses it, on every screen.
    f.core.set_view(View::Programs);
    window.draw();
    assert!(window.shows("You rejected it"));
    window.click("Dismiss");
    window.draw();
    assert!(!window.shows("You rejected it") && f.messages().is_empty());
}

#[test]
fn the_request_hides_the_draft_and_the_result_says_what_waits() {
    let f = Fixture::new("screen-result");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(wdc_core::plan::Draft { plan, not_included: vec![] })));
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.start_human_apply(false);
    let id = f.open_id();
    window.draw();
    assert!(window.find("Draft a plan").is_none());
    assert!(window.shows("Windows Hello is not set up on this PC"));
    // Approved from a window that never had the focus: nothing was seen.
    f.core.shared.lock().unwrap().approval.approval.as_mut().unwrap().seen = crate::core::Seen::new([4]);
    f.core.request_drawn(id);
    f.core.fake.advance(Duration::from_millis(500));
    f.core.approve(id);
    until("the result", || f.core.shared.lock().unwrap().approval.last_apply.is_some());
    window.draw();
    // In sight, how long it waits; why, in "Details".
    assert!(window.find(Lang::En.t(Msg::AppResultWaits)).is_some(), "{:#?}", window.widgets);
    assert!(!window.shows("the item moved waits 7 days"), "{:#?}", window.widgets);
    window.open_details(Lang::En);
    assert!(window.shows("the item moved waits 7 days"), "{:#?}", window.widgets);
}

#[test]
fn the_title_of_the_request_shows_nothing_hidden_in_the_agents_name() {
    let f = Fixture::new("screen-title");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect_as(&f, "De\u{202e}mo\u{200b} Agent");
    agent.apply(&plan, false);
    f.open_id();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert!(window.shows(&Lang::En.fmt(Msg::AppApprovalTitle, &[("client", "Demo Agent")])), "{:#?}", window.widgets);
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

#[test]
fn a_long_path_in_the_history_leaves_the_request_its_room() {
    use wdc_core::activity::{Status, What};
    for lang in [Lang::En, Lang::PtBr] {
        for drawn_before in [false, true] {
            let f = Fixture::new(&format!("screen-history-{}-{drawn_before}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            f.hello(true);
            let path = format!(r"C:\{}", "y".repeat(297));
            let entry = f.core.log.push("Demo Agent", What::Call { tool: "tree".into(), target: path.clone() }, Status::Running);
            f.core.log.update(entry, Status::Done, None, None);
            let mut window = Window::new(&f, 640.0, 400.0);
            if drawn_before {
                window.draw();
            }
            let plan = f.long_plan(48);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, false);
            f.open_id();
            window.draw();
            let (approve, reject) = (lang.t(Msg::AppApproveHello), lang.t(Msg::AppReject));
            // An open request has the window to itself: the history waits.
            assert!(window.find(lang.t(Msg::AppActivity)).is_none(), "{lang:?} {drawn_before}");
            let wide: Vec<_> = window.widgets.iter().filter(|w| w.rect.left() < -0.5 || w.rect.right() > window.size.x + 0.5).collect();
            assert!(wide.is_empty(), "{lang:?} {drawn_before}: {wide:?}");
            assert!(inside(&window, approve) && inside(&window, reject), "{lang:?} {drawn_before}: {:#?}", window.widgets);
            assert!(window.app.list_height() >= 80.0, "{lang:?} {drawn_before}: {}", window.app.list_height());
            f.core.disconnect_agent();
            assert!(agent.result().is_err());
        }
    }
}

#[test]
fn a_scroll_bar_marks_what_does_not_fit_in_the_request_and_the_notices() {
    use crate::core::notice::{Asked, Who, Why};
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("screen-bars-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        f.hello(true);
        let plan = f.long_plan(48);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, true);
        f.open_id();
        {
            let mut s = f.core.shared.lock().unwrap();
            s.notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
            s.follow(View::Growth, Who::You);
            // Longer than the part of the bar that shows.
            s.approval.approval.as_mut().unwrap().not_started = Some("detail ".repeat(200));
        }
        let mut window = Window::new(&f, 640.0, 400.0);
        window.draw();
        let (list, texts) = window.app.request_bars();
        assert!(list > 0.0 && texts > 0.0, "{lang:?}: {list} {texts}");
        // In a small window the panel is one line, which says that there is more; the list ends
        // with all of it, and its scroll bar is the mark.
        assert!(window.shows(&lang.fmt(Msg::NoticeMore, &[("n", "1")])), "{lang:?}: {:#?}", window.widgets);
        let changed = lang.t(Msg::NoticeChanged).split("{list}").next().unwrap();
        assert!(window.shows(changed), "{lang:?}: {:#?}", window.widgets);
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }
    // Where everything fits there is no bar.
    let f = Fixture::new("screen-no-bars");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.open_id();
    f.core.shared.lock().unwrap().notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert_eq!(window.app.request_bars(), (0.0, 0.0));
    assert_eq!(window.notice_bar(), Some(0.0));
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

#[test]
fn a_button_of_the_notice_panel_is_never_narrower_than_its_text() {
    use crate::core::notice::{Asked, Who, Why};
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("screen-notice-buttons-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let plan = f.long_plan(1);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, false);
            f.open_id();
            let mut window = Window::new(&f, width, height);
            let mut narrow = Vec::new();
            // Names of growing length move where each text ends, past the right edge and on.
            for n in 1..=160 {
                let name = "i".repeat(n);
                {
                    let mut s = f.core.shared.lock().unwrap();
                    s.view = View::Space;
                    s.approval.approval.as_mut().unwrap().agent = Some(name.clone());
                    s.notice = Default::default();
                    s.notice.push(Who::Agent(name.clone()), Asked::Plan("d3m0".into()), Why::Rejected);
                    s.follow(View::Growth, Who::Agent(name));
                }
                window.draw();
                let edge = window.size.x;
                let mut buttons = window.all(lang.t(Msg::NoticeOpenPlan));
                buttons.extend(window.all(lang.t(Msg::NoticeDismiss)));
                assert_eq!(buttons.len(), 3, "{width} {lang:?} {n}: {:#?}", window.widgets);
                narrow.extend(buttons.into_iter().filter(|b| b.rect.height() > 24.0 || b.rect.right() > edge).map(|b| (n, b)));
            }
            assert!(narrow.is_empty(), "{width} {lang:?}: {:?}", &narrow[..narrow.len().min(5)]);
            f.core.disconnect_agent();
            assert!(agent.result().is_err());
        }
    }
}

#[test]
fn reject_is_enabled_while_the_app_only_looks_for_windows_hello() {
    let f = Fixture::new("screen-reject-checking");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.settle();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();

    // A click on Reject while the app looks rejects the request.
    let check = f.core.fake.hold_check.lock().unwrap();
    window.click(APPROVE);
    window.draw();
    assert!(window.widget(APPROVE).disabled && !window.widget(REJECT).disabled);
    window.click(REJECT);
    let rejected = f.card().is_none();
    drop(check);
    assert!(rejected, "the click on Reject did nothing");
    assert_eq!(agent.result().expect("a result")["status"], "rejected");

    // While Windows Hello asks, Reject waits.
    agent.apply(&plan, false);
    f.settle();
    window.draw();
    f.hello(true);
    window.click(APPROVE);
    until("the question", || !f.core.fake.messages().is_empty());
    window.draw();
    assert!(window.widget(REJECT).disabled);
    f.core.fake.answer(0, false);
    until("the error", || f.card().is_some_and(|c| !c.busy));
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

fn answers(window: &Window) -> [egui::Rect; 2] {
    [window.widget(APPROVE).rect, window.widget(REJECT).rect]
}

fn still_settings(animations: bool, software: bool) -> Option<crate::platform::Settings> {
    Some(crate::platform::Settings { animations, contrast: None, software })
}

/// Gives the open request a scan to be drawn against: a ring with something for the slice to
/// leave.
fn scanned(f: &Fixture) {
    let mut s = f.core.shared.lock().unwrap();
    let scanned = crate::core::snapshot::Scanned { parts: vec![5_000_000_000, 1_000_000_000], bytes: 6_000_000_000 };
    s.approval.approval.as_mut().unwrap().snapshot = Arc::new(crate::core::Snapshot { left_out: vec![], scanned: Some(scanned), held: 0 });
}

/// A request of the agent's, open and on screen.
fn open_request(name: &str, items: usize, purge_now: bool, lang: Lang) -> (Fixture, Agent) {
    open_with(name, items, purge_now, lang, false)
}

fn open_with(name: &str, items: usize, purge_now: bool, lang: Lang, hello: bool) -> (Fixture, Agent) {
    let f = Fixture::new(name);
    *f.core.lang.lock().unwrap() = lang;
    f.hello(hello);
    let plan = f.long_plan(items);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, purge_now);
    f.open_id();
    (f, agent)
}

fn end(f: Fixture, mut agent: Agent) {
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}

#[test]
fn the_request_reads_from_who_asks_to_the_answers_without_scrolling() {
    for (purge_now, lang) in [(false, Lang::En), (false, Lang::PtBr), (true, Lang::En), (true, Lang::PtBr)] {
        let (head, under, approve) = if purge_now {
            (Msg::AppHeadDelete, Msg::AppUndoNone, Msg::AppDeleteHello)
        } else {
            (Msg::AppHeadMove, Msg::AppLineMove, Msg::AppApproveHello)
        };
        // More rows than the window holds, so that some stay unseen.
        let (f, agent) = open_mixed(&format!("screen-order-{purge_now}-{}", lang.tag()), 17, purge_now, lang, true);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let first = |part: &str| {
            let found = window.widgets.iter().filter(|w| w.text.contains(part));
            found.map(|w| w.rect).min_by(|a, b| a.top().total_cmp(&b.top())).unwrap_or_else(|| panic!("{part}"))
        };
        let size = wdc_core::fmt::bytes(lang, 17_000_000);
        let row = window.rows()[0].clone();
        assert!(row.text.starts_with(&item_words(lang, "vscode-caches").expect("the rule").0), "{row:?}");
        let parts = [
            first(&lang.fmt(Msg::AppApprovalTitle, &[("client", "Demo Agent")])),
            first(&lang.fmt(head, &[("size", &size)])),
            first(lang.t(under)),
            row.rect,
            first(&sign_of(lang, unseen(&f), 17, purge_now)),
            window.widget(lang.t(approve)).rect,
        ];
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
        for (n, pair) in parts.windows(2).enumerate() {
            assert!(pair[0].bottom() <= pair[1].top() + 0.5, "{purge_now} {lang:?} part {n}: {pair:?}");
        }
        assert!(parts.iter().all(|r| screen.contains_rect(*r)), "{purge_now} {lang:?}: {parts:?}");
        end(f, agent);
    }
}

#[test]
fn the_list_starts_under_the_header_and_details_under_the_rows() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let (f, agent) = open_request(&format!("screen-under-{width}-{}", lang.tag()), 48, true, lang);
            let mut window = Window::new(&f, width, height);
            window.draw();
            let line = window.widget(lang.t(Msg::AppUndoNone)).rect;
            let row = window.rows()[0].rect;
            assert!(line.bottom() <= row.top() + 0.5, "{width} {lang:?}: {line:?} {row:?}");
            let rules = wdc_core::rules::RuleSet::built_in().rules;
            let rule = rules.iter().find(|r| r.id == "vscode-caches").expect("the rule");
            let said = format!("{}: {}", lang.t(Msg::AppCardHappens), rule.cost(lang));
            assert!(!window.shows(&said), "{width} {lang:?}: closed");
            window.open_details(lang);
            let details = window.widget(lang.t(Msg::AppDetails)).rect;
            let row = window.rows()[0].rect;
            let cost = window.widget(&said).rect;
            assert!(row.bottom() <= details.top() + 0.5 && details.bottom() <= cost.top() + 0.5, "{width} {lang:?}: {row:?} {details:?} {cost:?}");
            end(f, agent);
        }
    }
}

#[test]
fn both_answers_and_the_sign_stay_in_the_small_window_and_enlarged() {
    // 640x400 at 100%, 150% and 200%.
    for (width, height) in [(640.0, 400.0), (427.0, 267.0), (320.0, 200.0)] {
        for (purge_now, lang) in [(false, Lang::En), (false, Lang::PtBr), (true, Lang::En), (true, Lang::PtBr)] {
            let approve = if purge_now { Msg::AppDeleteHello } else { Msg::AppApproveHello };
            let (f, agent) = open_mixed(&format!("screen-small-{width}-{purge_now}-{}", lang.tag()), 17, purge_now, lang, true);
            let mut window = Window::new(&f, width, height);
            window.draw();
            let (approve, reject) = (lang.t(approve), lang.t(Msg::AppReject));
            assert!(unseen(&f) > 0, "{width} {lang:?}");
            let sign = sign_of(lang, unseen(&f), 17, purge_now);
            for text in [approve, reject, sign.as_str()] {
                assert!(inside(&window, text), "{width} {lang:?} {text}: {:#?}", window.widgets);
            }
            let (a, r) = (window.widget(approve).rect, window.widget(reject).rect);
            assert!(window.widget(&sign).rect.bottom() <= a.top() && r.right() <= a.left() && r.size() == a.size(), "{width} {lang:?}");
            end(f, agent);
        }
    }
}

#[test]
fn the_answers_keep_their_place_from_the_first_frame_whatever_is_said_above() {
    let (f, agent) = open_mixed("screen-fixed", 12, false, Lang::En, false);
    scanned(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.frame(Vec::new());
    let at = answers(&window);
    let unseen_at_first = window.shows("not seen yet");
    // The slice of the ring travels during these.
    for n in 0..8 {
        window.frame(Vec::new());
        assert_eq!(answers(&window), at, "frame {n}");
    }
    assert!(unseen_at_first);
    for text in ["short", &"long detail ".repeat(100)] {
        f.core.shared.lock().unwrap().approval.approval.as_mut().unwrap().not_started = Some(text.into());
        window.frame(Vec::new());
        assert_eq!(answers(&window), at, "{}", text.len());
    }
    end(f, agent);
}

#[test]
fn approve_says_it_does_not_count_yet_for_half_a_second_and_asks_for_one_frame_then() {
    let (f, agent) = open_request("screen-clock", 1, false, Lang::En);
    let mut window = Window::new(&f, 1120.0, 720.0);
    f.core.platform.replace(still_settings(false, false));
    window.draw();
    assert!(window.widget(APPROVE).disabled);
    let delay = window.frame(Vec::new());
    assert!(delay > Duration::from_millis(400) && delay < Duration::from_millis(600), "{delay:?}");
    f.core.fake.advance(Duration::from_millis(499));
    window.frame(Vec::new());
    assert!(window.widget(APPROVE).disabled);
    f.core.fake.advance(Duration::from_millis(1));
    window.frame(Vec::new());
    assert!(!window.widget(APPROVE).disabled);
    assert_eq!(window.frame(Vec::new()), Duration::MAX);
    end(f, agent);
}

#[test]
fn the_slice_travels_only_where_motion_is_allowed_and_ends() {
    let frames = |name: &str, animations, software, with_scan| {
        let (f, agent) = open_request(name, 1, false, Lang::En);
        if with_scan {
            scanned(&f);
        }
        f.core.platform.replace(still_settings(animations, software));
        let mut window = Window::new(&f, 1120.0, 720.0);
        let count = window.frames_until_still();
        // Nothing starts again.
        for _ in 0..3 {
            assert_eq!(window.frames_until_still(), 1, "{name}");
        }
        end(f, agent);
        count
    };
    let moving = frames("screen-motion", true, false, true);
    let reduced = frames("screen-motion-reduced", false, false, true);
    let software = frames("screen-motion-software", true, true, true);
    // Without a scan nothing travels: no frame is asked for because of it.
    assert_eq!(frames("screen-motion-no-scan", true, false, false), reduced);
    assert_eq!(reduced, software);
    assert!(moving >= reduced + 2, "{moving} {reduced}");
}

#[test]
fn a_deletion_of_some_or_none_of_the_items_says_so_and_nothing_unknown_is_called_harmless() {
    let (f, agent) = open_request("screen-some", 2, true, Lang::En);
    let replace = |unknown: usize| {
        let mut s = f.core.shared.lock().unwrap();
        let card = s.approval.approval.as_mut().unwrap();
        let mut items = card.plan.items.clone();
        for i in items.iter_mut().rev().take(unknown) {
            i.rule_id = "demo-unknown-rule".into();
        }
        card.ask(Arc::new(wdc_core::plan::Plan::new(items, 0)), card.purge_now);
    };
    replace(1);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    // The one of an unknown rule is not counted, and it is said why.
    let one = Lang::En.fmt(Msg::AppHeadDelete, &[("size", &wdc_core::fmt::bytes(Lang::En, 1_000_000))]);
    assert!(window.find(&one).is_some(), "{:#?}", window.widgets);
    assert!(window.find(Lang::En.t(Msg::AppPlanStayOne)).is_some(), "{:#?}", window.widgets);
    assert!(window.find(DELETE).is_some());
    window.open_details(Lang::En);
    assert!(window.shows(Lang::En.t(Msg::AppNotTouchedOne)), "{:#?}", window.widgets);

    replace(2);
    window.draw();
    assert!(window.find(Lang::En.t(Msg::AppTitleNothing)).is_some(), "{:#?}", window.widgets);
    // Nothing changes, and the rules are still said to be unknown.
    window.open_details(Lang::En);
    assert!(window.shows(Lang::En.t(Msg::AppFreedNothingDetail)), "{:#?}", window.widgets);
    assert!(window.shows(&Lang::En.fmt(Msg::AppRuleNotKnown, &[("n", "2")])), "{:#?}", window.widgets);
    assert!(window.shows(&Lang::En.fmt(Msg::AppNotTouched, &[("n", "2")])), "{:#?}", window.widgets);
    assert!(window.widget(APPROVE).disabled && window.find(DELETE).is_none());
    end(f, agent);
}

#[test]
fn nothing_on_an_open_card_changes_when_a_draft_or_a_scan_ends() {
    use wdc_core::explain::WhyNot;
    use wdc_core::plan::{Draft, NotIncluded, Plan};
    let f = Fixture::new("screen-snapshot");
    // A real folder, so that a scan of the user's would hold the plan's item.
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    // And one outside the plan, so that a ring of the scan would have a part of its own.
    f.cache("CachedExtensions");
    // A draft of another plan: nothing is claimed about what was left out.
    let left = NotIncluded { path: r"C:\left".into(), rule_id: None, why_not: vec![WhyNot::NoRule] };
    let other = Draft { plan: Plan::new(vec![], 0), not_included: vec![left.clone()] };
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(other)));
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.open_id();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert!(!window.shows(Lang::En.t(Msg::AppLeftOut)));
    let texts = |window: &Window| window.widgets.iter().map(|w| w.text.clone()).filter(|t| !t.contains("asking you")).collect::<Vec<_>>();
    let before = texts(&window);
    let own = Draft { plan, not_included: vec![left] };
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(own)));
    window.draw();
    assert_eq!(texts(&window), before);
    // A scan that ends while the card is open, of the folder the plan's item would be in.
    let folder = f.base.join("u");
    let cancel = std::sync::atomic::AtomicBool::new(false);
    f.core.call_tool("scan", &serde_json::json!({ "roots": [folder.to_string_lossy()] }), &cancel).unwrap();
    {
        let s = f.core.shared.lock().unwrap();
        let loaded = s.space.loaded.as_ref().expect("the scan is loaded");
        let loaded = loaded.clone();
        let card = s.approval.approval.as_ref().expect("still open");
        assert!(crate::core::Snapshot::of(&card.plan, None, Some(&loaded), &[]).scanned.is_some_and(|s| !s.parts.is_empty()), "a ring could be drawn from it");
    }
    window.draw();
    let after = texts(&window);
    assert!(after.iter().any(|t| t.contains(Lang::En.t(Msg::AppRingPlanOnly))), "{after:#?}");
    assert!(!after.iter().any(|t| t.contains("in the last scan")), "{after:#?}");
    end(f, agent);
}

#[test]
fn a_name_with_line_breaks_and_invisible_characters_stays_on_one_line() {
    let (f, agent) = open_request("screen-name", 1, false, Lang::En);
    f.core.shared.lock().unwrap().approval.approval.as_mut().unwrap().agent = Some("De\nmo\u{202e}\u{200b} Agent".into());
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    let who = window.widgets.iter().find(|w| w.text.ends_with("asks for your approval")).expect("who");
    assert!(!who.text.chars().any(|c| c.is_control() || matches!(c, '\u{202e}' | '\u{200b}')), "{who:?}");
    assert!(who.rect.height() < 24.0, "{who:?}");
    end(f, agent);
}

#[test]
fn the_strip_stays_on_every_screen_with_its_controls_inside_and_named() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let (f, agent) = open_request(&format!("screen-strip-{width}-{}", lang.tag()), 1, false, lang);
            let names = [lang.t(Msg::AppPauseAgent), lang.t(Msg::AppDisconnectAgent)];
            let gear = lang.t(Msg::SettingsTitle);
            let mut window = Window::new(&f, width, height);
            for view in [View::Plan, View::Growth, View::Settings] {
                f.core.set_view(view);
                window.draw();
                // The gear is on every screen but the request.
                let drawn = window.all(gear).into_iter().find(|w| w.role == eframe::egui::accesskit::Role::Button);
                assert_eq!(drawn.is_some(), view != View::Plan, "{width} {lang:?} {view:?}");
                if let Some(gear) = drawn {
                    let screen = eframe::egui::Rect::from_min_size(eframe::egui::Pos2::ZERO, window.size);
                    assert!(screen.contains_rect(gear.rect), "{width} {lang:?} {view:?}: {gear:?}");
                }
                for name in names {
                    assert!(inside(&window, name), "{width} {lang:?} {view:?} {name}: {:#?}", window.widgets);
                }
                // What Settings holds is whole on screen too.
                if view == View::Settings {
                    let languages = ["English", "Português (Brasil)"];
                    let words = [Msg::SettingsBack, Msg::SettingsThemeLight, Msg::SettingsThemeDark, Msg::SettingsAnimateTips];
                    for name in languages.into_iter().chain(words.map(|m| lang.t(m))) {
                        assert!(inside(&window, name), "{width} {lang:?} {name}: {:#?}", window.widgets);
                    }
                    // By its role: the dock has a destination of the same name.
                    let name = lang.t(Msg::SettingsThemeSystem);
                    let option = window.all(name).into_iter().find(|w| w.role == eframe::egui::accesskit::Role::RadioButton);
                    let whole = eframe::egui::Rect::from_min_size(eframe::egui::Pos2::ZERO, window.size);
                    assert!(option.is_some_and(|w| whole.contains_rect(w.rect)), "{width} {lang:?} {name}: {:#?}", window.widgets);
                }
                assert!(window.shows("Demo Agent"), "{width} {lang:?}");
                let later = window.find(lang.t(Msg::AppDecideLater));
                assert_eq!(later.is_some(), view == View::Plan, "{width} {lang:?} {view:?}");
                if view == View::Plan {
                    assert!(inside(&window, lang.t(Msg::AppDecideLater)), "{width} {lang:?}: {:#?}", window.widgets);
                }
                // What the agent did last.
                assert!(window.shows(" · "), "{width} {lang:?} {view:?}");
            }
            end(f, agent);
        }
    }
}

#[test]
fn decide_later_goes_back_and_the_theme_and_language_change_here() {
    let f = Fixture::new("screen-later");
    f.core.set_view(View::Growth);
    let plan = f.long_plan(1);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.open_id();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    window.click("Decide later");
    window.draw();
    assert!(f.core.shared.lock().unwrap().view == View::Growth);
    assert!(f.card().is_some() && window.shows("waits for your answer"));
    window.click("Review");
    window.draw();
    window.click("Decide later");
    window.draw();
    assert!(f.core.shared.lock().unwrap().view == View::Growth);

    window.click("Settings");
    window.draw();
    let (to, theme) = match f.core.context().theme() {
        eframe::egui::Theme::Dark => (Msg::SettingsThemeLight, eframe::egui::Theme::Light),
        eframe::egui::Theme::Light => (Msg::SettingsThemeDark, eframe::egui::Theme::Dark),
    };
    assert_eq!(window.widget(Lang::En.t(to)).checked, Some(false));
    window.click(Lang::En.t(to));
    window.draw();
    assert_eq!(window.widget(Lang::En.t(to)).checked, Some(true));
    assert_eq!(f.core.context().theme(), theme);

    window.click("Português (Brasil)");
    window.draw();
    assert_eq!(f.core.lang(), Lang::PtBr);
    end(f, agent);
}

#[test]
fn a_row_puts_the_name_over_its_line_and_the_sizes_at_one_edge() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (427.0, 900.0)] {
        let (f, agent) = open_mixed(&format!("screen-rows-{width}"), 3, false, Lang::En, false);
        let mut window = Window::new(&f, width, height);
        window.draw();
        assert_eq!(window.rows().len(), 3, "{width}: {:#?}", window.widgets);
        let size = wdc_core::fmt::bytes(Lang::En, 1_000_000);
        let sizes: Vec<_> = window.painted.iter().filter(|p| p.text == size).collect();
        assert_eq!(sizes.len(), 3, "{width}: {:#?}", window.painted);
        for (rule, at) in crate::testing::MOVING.iter().zip(&sizes) {
            let (name, line) = item_words(Lang::En, rule).expect("the rule");
            let name = window.painted.iter().find(|p| p.text == name).unwrap_or_else(|| panic!("{width}: {name}"));
            let line = window.painted.iter().find(|p| p.text == line).unwrap_or_else(|| panic!("{width}: {line}"));
            assert!((at.ink.right() - sizes[0].ink.right()).abs() < 1.5, "{width}: one edge for the sizes");
            assert!(line.ink.top() >= name.ink.bottom() - 1.0 && (line.ink.left() - name.ink.left()).abs() < 3.0, "{width}: {name:?} {line:?}");
            assert!(name.ink.right() < at.ink.left(), "{width}: {name:?} {at:?}");
        }
        end(f, agent);
    }
}

#[test]
fn the_list_details_and_the_answers_share_both_edges_with_and_without_a_scroll_bar() {
    // With one row at this height nothing scrolls; with 17 it does.
    for (rows, width, height, scrolls) in [(1, 1120.0, 900.0, false), (17, 1120.0, 720.0, true), (17, 640.0, 400.0, true)] {
        let (f, agent) = open_mixed(&format!("screen-edges-{width}-{rows}"), rows, false, Lang::En, false);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let (approve, reject) = (window.widget(APPROVE).rect, window.widget(REJECT).rect);
        let bar = window.app.request_bars().0;
        assert_eq!(bar > 0.0, scrolls, "{rows} {width}");
        // The rows end where the list does.
        let row = window.rows()[0].rect;
        let details = window.widget(Lang::En.t(Msg::AppDetails)).rect;
        for at in [row, details] {
            assert!((at.right() - approve.right()).abs() <= 1.0, "{rows} {width}: {at:?} {approve:?}");
            assert!((at.left() - reject.left()).abs() <= 1.0, "{rows} {width}: {at:?} {reject:?}");
        }
        end(f, agent);
    }
}

#[test]
fn the_small_window_says_the_last_call_on_every_screen() {
    let f = Fixture::new("screen-last-call");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.open_id();
    let second = |window: &Window| window.widgets.iter().find(|w| w.text.contains(" · ")).cloned();
    for view in [View::Plan, View::Space, View::Growth, View::System, View::Programs, View::Explain, View::Quarantine] {
        for (width, height) in [(640.0, 400.0), (427.0, 267.0)] {
            f.core.set_view(view);
            let mut window = Window::new(&f, width, height);
            window.draw();
            if view == View::Plan {
                // The request on screen says itself that it is asked: the strip has the name
                // alone, which says the last call whole.
                let named = window.widgets.iter().find(|w| w.text.starts_with("Demo Agent. "));
                let named = named.unwrap_or_else(|| panic!("{width}: {:#?}", window.widgets));
                assert!(named.text.ends_with(" \u{b7} waiting for you"), "{width}: {named:?}");
                assert!(window.painted.iter().all(|p| !p.text.ends_with("waiting for you")), "{width}: drawn all the same");
                continue;
            }
            let name = window.all("Demo Agent")[0].rect;
            let line = second(&window).unwrap_or_else(|| panic!("{view:?} {width}: {:#?}", window.widgets));
            assert!(line.text.ends_with("waiting for you") && line.rect.top() >= name.bottom() - 0.5, "{view:?} {width}: {line:?} {name:?}");
        }
    }
    // With no room for a second line, the name says it.
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 240.0, 200.0);
    *f.core.lang.lock().unwrap() = Lang::PtBr;
    window.draw();
    let named = window.widgets.iter().find(|w| w.text.starts_with("Demo Agent")).expect("the name");
    assert!(named.text.contains(" · "), "{named:?}");
    end(f, agent);
}

/// The plan screen while the approved act runs, drawn for a few frames: the act asks for one a
/// second, so the window never goes quiet.
fn while_it_runs(f: &Fixture, window: &mut Window, title: &str, figure: &str) {
    for _ in 0..3 {
        window.frame(Vec::new());
    }
    assert!(window.find(title).is_some(), "{title}: {:#?}", window.widgets);
    assert!(window.shows(figure), "{figure}: {:#?}", window.widgets);
    assert!(window.shows("until it ends") && !window.shows("%"), "{:#?}", window.widgets);
    assert!(!window.shows("Nothing has changed yet") && !window.shows("Nothing has moved yet"), "{:#?}", window.widgets);
    // No act can be asked for, and no earlier result is read as this one's.
    for act in [Msg::AppApplyPlan, Msg::AppApplyPurgeNow] {
        assert!(window.find(Lang::En.t(act)).is_none(), "{:#?}", window.widgets);
    }
    assert!(!window.shows("8.00 KB moved") && !window.shows("Held in quarantine"), "{:#?}", window.widgets);
    assert!(window.widget(Lang::En.t(Msg::AppDraftAnother)).disabled);
    f.core.fake.advance(Duration::from_secs(65));
    let delay = window.frame(Vec::new());
    assert!(window.shows("Working on the change: 65 s"), "{:#?}", window.widgets);
    assert!(delay > Duration::from_millis(800) && delay <= Duration::from_secs(1), "{delay:?}");
}

/// The result of an earlier apply of 8 KB, still on the plan screen.
fn earlier_result() -> Arc<wdc_core::apply::ApplyReport> {
    Arc::new(wdc_core::apply::ApplyReport {
        plan_hash: "d3m0".into(),
        items: vec![],
        moved: 1,
        skipped: 0,
        moved_bytes: 8 << 10,
        skipped_bytes: 0,
        purged_bytes: None,
        expected_freed_bytes: 8 << 10,
        volumes: vec![],
        purge: None,
        quarantine_held_bytes: 8 << 10,
        proof: wdc_core::presence::Proof::new(wdc_core::presence::Method::AppApproval),
    })
}

#[test]
fn while_an_approved_act_runs_the_plan_screen_says_so_and_offers_no_act() {
    for (purge_now, own) in [(true, true), (false, true), (true, false), (false, false)] {
        let f = Fixture::new(&format!("screen-running-{purge_now}-{own}"));
        let cache = f.cache("CachedData");
        let plan = f.plan(&[&cache]);
        let mut agent = Agent::connect(&f);
        f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(wdc_core::plan::Draft { plan: plan.clone(), not_included: vec![] })));
        f.core.shared.lock().unwrap().approval.last_apply = Some(earlier_result());
        f.core.set_view(View::Plan);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        if own {
            f.core.start_human_apply(purge_now);
        } else {
            agent.apply(&plan, purge_now);
        }
        let id = f.open_id();
        window.draw();
        f.core.fake.advance(Duration::from_millis(500));
        let held = f.core.hold_changes();
        let ended = f.core.fake.ended.load(Ordering::SeqCst);
        f.core.approve(id);
        // The thread that answers asks for its frames after the card is gone.
        until("the answer", || f.core.fake.ended.load(Ordering::SeqCst) > ended);
        assert!(f.card().is_none());
        let size = wdc_core::fmt::bytes(Lang::En, plan.items[0].bytes_on_disk);
        let freed = format!("Up to {}", wdc_core::fmt::bytes(Lang::En, plan.items[0].expected_freed_bytes));
        let (title, figure) = if purge_now { ("Deleting for good", freed) } else { ("Moving to the quarantine", size) };
        while_it_runs(&f, &mut window, title, &format!("1 item  \u{b7}  {figure}"));
        drop(held);
        until("the act to end", || f.core.shared.lock().unwrap().approval.last_apply.is_some());
        if !own {
            assert_eq!(agent.result().expect("approved")["status"], "approved");
        }
        window.draw();
        assert!(!window.shows(title), "{:#?}", window.widgets);
        assert!(window.shows(if purge_now { "deleted for good" } else { " moved" }), "{:#?}", window.widgets);
        assert!(!window.widget(Lang::En.t(Msg::AppDraftAnother)).disabled);
    }
}

#[test]
fn an_approved_act_that_ends_without_a_result_is_no_longer_said_to_run() {
    for end in ["refused", "withdrawn"] {
        let f = Fixture::new(&format!("screen-running-{end}"));
        let cache = f.cache("CachedData");
        let mut plan = f.plan(&[&cache]);
        let mut agent = Agent::connect(&f);
        f.core.set_view(View::Plan);
        f.core.shared.lock().unwrap().approval.last_apply = Some(earlier_result());
        if end == "refused" {
            // Too old by the time it is applied: the person's own way has no check before.
            plan = wdc_core::plan::Plan::new(plan.items, plan.created_at - 3 * 24 * 3600);
            f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(wdc_core::plan::Draft { plan, not_included: vec![] })));
            f.core.start_human_apply(false);
        } else {
            agent.apply(&plan, false);
        }
        let id = f.settle();
        let held = f.core.hold_changes();
        f.core.approve(id);
        until("the answer", || f.card().is_none());
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.frame(Vec::new());
        assert!(window.find("Moving to the quarantine").is_some(), "{end}: {:#?}", window.widgets);
        if end == "withdrawn" {
            f.core.disconnect_agent();
        }
        drop(held);
        until("the message", || !f.messages().is_empty());
        until("the screen to leave the act", || {
            window.frame(Vec::new());
            window.find("Moving to the quarantine").is_none()
        });
        // The result of an earlier approval does not come back as if it were this one's.
        assert!(!window.shows("8.00 KB moved"), "{end}: {:#?}", window.widgets);
        assert!(cache.exists());
    }
}

/// Presses at `at` `secs` seconds after the last click ended, and lets go.
fn click_after(window: &mut Window, secs: f64, at: egui::Pos2) {
    // The move of the pointer and the press are a frame of a tenth of a second each.
    window.wait(secs - 0.2);
    window.click_at(at);
}

/// The request left with "Decide later", and the place of the Plan tab that lies over Reject.
fn left_for_later(f: &Fixture) -> (Window, egui::Pos2, egui::Rect) {
    let mut window = Window::new(f, 1120.0, 720.0);
    window.draw();
    let reject = window.widget(REJECT).rect;
    window.click("Decide later");
    later(&mut window);
    let plan = window.widgets.iter().find(|w| w.text == "Plan" && w.role == egui::accesskit::Role::Tab).expect("the tab").rect;
    assert!(plan.intersects(reject), "Reject lies over the tab: {plan:?} {reject:?}");
    (window, plan.intersect(reject).center(), reject)
}

#[test]
fn a_slower_double_click_than_egui_knows_is_still_one_and_so_is_a_third_click() {
    let (f, mut agent) = open_request("screen-double-slow", 1, false, Lang::En);
    let id = f.open_id();
    let (mut window, at, _) = left_for_later(&f);
    window.click_at(at);
    // Windows gives 500 ms where nothing else was chosen.
    click_after(&mut window, 0.35, at);
    assert!(untouched(&f, id), "the second click answered");
    // Long after the first, and soon after one that answered nothing.
    click_after(&mut window, 0.35, at);
    assert!(untouched(&f, id), "the third click answered");
    // It does not stay so: after the time, a click counts.
    click_after(&mut window, 0.6, at);
    assert_eq!(agent.result().expect("answered")["status"], "rejected");
}

#[test]
fn a_quick_click_elsewhere_is_no_double_click() {
    for chained in [false, true] {
        let (f, mut agent) = open_request(&format!("screen-double-elsewhere-{chained}"), 1, false, Lang::En);
        let id = f.open_id();
        let (mut window, at, reject) = left_for_later(&f);
        window.click_at(at);
        if chained {
            click_after(&mut window, 0.3, at);
            assert!(untouched(&f, id), "the second click answered");
        }
        let elsewhere = egui::pos2(reject.right() - 4.0, reject.center().y);
        assert!(elsewhere.distance(at) > 20.0, "{elsewhere:?} {at:?}");
        click_after(&mut window, 0.3, elsewhere);
        assert_eq!(agent.result().expect("answered")["status"], "rejected", "{chained}");
    }
}

/// Draws frames until a click made now is no second click of the last one.
fn later(window: &mut Window) {
    for _ in 0..4 {
        window.frame(Vec::new());
    }
}

/// The agent was neither disconnected nor paused, and its request still waits. A disconnection
/// refuses at once, before the session lets the agent go.
fn untouched(f: &Fixture, id: u64) -> bool {
    let link = f.core.control.state();
    link.client.is_some() && !link.paused && !link.refusing && f.card().is_some_and(|c| c.id == id && !c.busy) && f.messages().is_empty()
}

#[test]
fn the_second_click_of_a_double_click_on_plan_does_not_reject_the_request_that_opens() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let (f, mut agent) = open_request(&format!("screen-double-plan-{width}"), 1, false, Lang::En);
        let id = f.open_id();
        let mut window = Window::new(&f, width, height);
        window.draw();
        let reject = window.widget(REJECT).rect;
        window.click("Decide later");
        later(&mut window);
        let plan = window.widgets.iter().find(|w| w.text == "Plan" && w.role == egui::accesskit::Role::Tab).expect("the tab").rect;
        let at = plan.intersect(reject).center();
        assert!(plan.intersects(reject), "{width}: Reject lies over the tab: {plan:?} {reject:?}");
        window.click_at(at);
        window.click_at(at);
        assert!(untouched(&f, id), "{width}: the second click answered");
        // One click, later, rejects at once.
        later(&mut window);
        window.click_at(at);
        assert_eq!(agent.result().expect("answered")["status"], "rejected", "{width}");
    }
}

#[test]
fn a_double_click_on_decide_later_neither_disconnects_nor_pauses_the_agent() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (427.0, 267.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let (f, agent) = open_request(&format!("screen-double-later-{width}-{}", lang.tag()), 1, false, lang);
            let id = f.open_id();
            let mut window = Window::new(&f, width, height);
            window.draw();
            let button = window.widget(lang.t(Msg::AppDecideLater)).rect;
            for x in [button.left() + 1.0, button.center().x, button.right() - 1.0] {
                f.core.set_view(View::Plan);
                later(&mut window);
                let at = egui::pos2(x, button.center().y);
                window.click_at(at);
                window.click_at(at);
                assert!(untouched(&f, id), "{width} {lang:?} {x}: the second click was taken");
            }
            end(f, agent);
        }
    }
}

#[test]
fn a_second_click_does_not_pause_or_disconnect_on_the_screen_that_came_under_it() {
    for name in [Msg::AppDecideLater, Msg::AppPauseAgent, Msg::AppDisconnectAgent] {
        let (f, agent) = open_request(&format!("screen-double-strip-{}", Lang::En.t(name).replace(' ', "-")), 1, false, Lang::En);
        let id = f.open_id();
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let button = window.widget(Lang::En.t(name)).rect;
        let at = button.center();
        f.core.decide_later();
        later(&mut window);
        // The other screen has its own button at this place, and its request could end before the
        // assertions: the cover takes the first click, recorded here and reaching no button.
        window.cover = Some(button);
        window.frame(Vec::new());
        window.click_at(at);
        window.cover = None;
        assert!(untouched(&f, id), "the request still waits and the agent is connected");
        // The request comes back under the pointer, with the button there.
        f.core.set_view(View::Plan);
        window.click_at(at);
        assert!(untouched(&f, id), "{:?}: the second click was taken", Lang::En.t(name));
        assert!(f.core.shared.lock().unwrap().view == View::Plan, "{:?}: the second click left the request", Lang::En.t(name));
        later(&mut window);
        window.click_at(at);
        // The session notices a disconnection on its own thread.
        let works = || !untouched(&f, id) || f.core.shared.lock().unwrap().view != View::Plan;
        until("a click of its own to work", works);
        if name != Msg::AppDisconnectAgent {
            end(f, agent);
        }
    }
}

#[test]
fn a_double_click_on_reject_does_not_reject_the_next_request_and_the_keyboard_is_not_held_back() {
    let (f, mut agent) = open_request("screen-double-reject", 1, false, Lang::En);
    let first = f.open_id();
    let plan = f.card().expect("open").plan;
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let at = window.widget(REJECT).rect.center();
    window.click_at(at);
    assert_eq!(agent.result().expect("answered")["status"], "rejected");
    agent.apply(&plan, false);
    let second = f.open_id();
    assert_ne!(first, second);
    // The next card is drawn, and the second click comes after. It takes this window, drawn by
    // hand at 10 frames a second, two frames to hit a new card: the double-click time is widened
    // to hold them.
    f.core.context().options_mut(|o| o.input_options.max_double_click_delay = 1.0);
    window.frame(Vec::new());
    window.frame(Vec::new());
    window.pointer(at, true);
    window.pointer(at, false);
    assert!(f.card().is_some_and(|c| c.id == second), "the second click rejected the next request");
    // The keyboard answers as ever, also before another press of the pointer.
    window.tab_to(at);
    assert!(f.card().is_some_and(|c| c.id == second));
    window.key(Key::Enter);
    assert_eq!(agent.result().expect("answered")["status"], "rejected");
}

/// Changes the items of the open request.
fn change_items(f: &Fixture, change: impl FnOnce(&mut Vec<wdc_core::plan::PlanItem>)) {
    let mut s = f.core.shared.lock().unwrap();
    let card = s.approval.approval.as_mut().unwrap();
    let mut items = card.plan.items.clone();
    change(&mut items);
    card.ask(Arc::new(wdc_core::plan::Plan::new(items, 0)), card.purge_now);
}


/// Whether what an open row says of why the item is there is on the page.
fn says_why(window: &Window) -> Option<egui::Rect> {
    let start = Lang::En.fmt(Msg::ExplainEvidence, &[("text", "")]);
    window.widgets.iter().find(|w| w.text.starts_with(&start)).map(|w| w.rect)
}

#[test]
fn a_click_on_the_words_of_a_row_opens_it_and_answers_nothing() {
    let (f, agent) = open_mixed("screen-open-click", 2, false, Lang::En, false);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.draw();
    let first = window.rows()[0].clone();
    assert_eq!((first.expanded, says_why(&window)), (Some(false), None));
    let words = window.painted.iter().find(|p| p.text.starts_with(ROW) && first.rect.contains(p.ink.center())).expect("the name").ink;
    let answers = [window.widget(APPROVE).rect, window.widget(REJECT).rect];
    window.click_at(words.center());
    window.draw();
    let now = window.rows();
    assert_eq!((now[0].expanded, now[1].expanded), (Some(true), Some(false)));
    // It opens under the row: the row stays where it was, and the answers do too.
    assert_eq!(now[0].rect, first.rect);
    assert!(says_why(&window).is_some_and(|at| at.top() >= first.rect.bottom() - 0.5 && at.bottom() <= now[1].rect.top() + 0.5));
    assert_eq!([window.widget(APPROVE).rect, window.widget(REJECT).rect], answers);
    assert!(f.card().is_some_and(|c| !c.busy), "nothing was answered");
    assert!(f.core.fake.messages().is_empty());
    window.click_at(words.center());
    window.draw();
    assert_eq!((window.rows()[0].expanded, says_why(&window)), (Some(false), None));
    end(f, agent);
}

#[test]
fn with_a_row_focused_the_arrows_still_scroll_and_enter_and_space_open_it() {
    let (f, agent) = open_mixed("screen-row-keys", 17, false, Lang::En, false);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    let first = window.rows()[0].clone();
    let focused = window.tab_to(first.rect.center());
    window.draw();
    let top = |window: &Window| window.rows()[0].rect.top();
    let start = top(&window);
    for _ in 0..2 {
        window.key(Key::ArrowDown);
        assert_eq!(window.focused(), Some(focused), "Down left the row");
    }
    assert!(top(&window) < start, "Down did not scroll with the focus on a row");
    for _ in 0..2 {
        window.key(Key::ArrowUp);
        assert_eq!(window.focused(), Some(focused), "Up left the row");
    }
    assert_eq!(top(&window), start);
    for (key, open) in [(Key::Enter, true), (Key::Space, false)] {
        window.key(key);
        window.draw();
        assert_eq!(window.rows()[0].expanded, Some(open), "{key:?}");
        assert!(f.card().is_some_and(|c| !c.busy), "{key:?} answered the request");
    }
    window.key(Key::PageDown);
    assert_eq!(window.focused(), Some(focused), "PageDown left the row");
    assert!(window.rect_of(focused).top() < start, "PageDown did not scroll");
    end(f, agent);
}

/// The row of one old temporary item in a request: all its words.
fn temporary_row(name: &str, purge_now: bool, lang: Lang) -> (String, Vec<String>) {
    let (f, agent) = open_request(name, 1, purge_now, lang);
    change_items(&f, |items| items[0].rule_id = "temp-old".into());
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let row = window.rows()[0].text.clone();
    let painted = window.painted.iter().map(|p| p.text.clone()).collect();
    end(f, agent);
    (row, painted)
}

#[test]
fn old_temporary_items_in_a_move_are_said_not_needed_and_never_lost() {
    for (lang, lost) in [(Lang::En, "do not come back"), (Lang::PtBr, "não volta")] {
        let (row, painted) = temporary_row(&format!("screen-temp-move-{}", lang.tag()), false, lang);
        assert!(row.contains(lang.t(Msg::ItemLineTempMove)), "{row}");
        assert!(!row.contains(lost) && !painted.iter().any(|t| t.contains(lost)), "{row}: {painted:#?}");
    }
}

#[test]
fn old_temporary_items_in_a_deletion_are_said_not_to_come_back() {
    for (lang, lost) in [(Lang::En, "The contents do not come back."), (Lang::PtBr, "O conteúdo não volta.")] {
        let (row, painted) = temporary_row(&format!("screen-temp-delete-{}", lang.tag()), true, lang);
        assert!(row.contains(lost), "{row}: {painted:#?}");
        assert!(!row.contains(lang.t(Msg::ItemLineTempMove)), "{row}");
    }
}

#[test]
fn a_long_name_wraps_whole_and_no_tooltip_comes_over_its_row() {
    let (f, agent) = open_request("screen-no-tooltip", 1, false, Lang::En);
    let end_of_path = format!("{}-end", "demo-long-name-".repeat(20));
    change_items(&f, |items| {
        items[0].rule_id = "temp-old".into();
        items[0].path = format!(r"C:\Users\demo\Temp\{end_of_path}");
    });
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let name = window.painted.iter().find(|p| p.text.ends_with(&format!(": {end_of_path}"))).expect("the name, whole").clone();
    assert!(!name.elided && name.clip.expand(1.0).contains_rect(name.ink) && name.ink.height() > 30.0, "{name:?}");
    let texts = |window: &Window| window.painted.iter().map(|p| p.text.clone()).collect::<Vec<_>>();
    let before = texts(&window);
    window.frame(vec![egui::Event::PointerMoved(name.ink.center())]);
    for _ in 0..25 {
        window.frame(Vec::new());
    }
    assert_eq!(texts(&window), before, "something was drawn over the list");
    end(f, agent);
}

#[test]
fn in_a_list_of_two_thousand_items_the_answers_stay_a_few_tabs_away() {
    let (f, agent) = open_request("screen-2000", 2000, false, Lang::En);
    change_items(&f, |items| {
        items.iter_mut().zip(crate::testing::MOVING.iter().cycle()).for_each(|(i, rule)| i.rule_id = (*rule).into());
    });
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert_eq!(window.rows().len(), 17, "a row for each rule");
    let shown = window.rows().iter().filter(|w| w.rect.bottom() <= window.app.request_visible().bottom()).count();
    assert!(shown > 1 && shown < 17, "{shown}");
    // Round from Reject and back to it: what stops on the way is on screen, not every item.
    let reject = window.tab_to(window.widget(REJECT).rect.center());
    let mut tabs = 0;
    loop {
        window.key(Key::Tab);
        tabs += 1;
        if window.focused() == Some(reject) {
            break;
        }
        assert!(tabs < shown + 20, "Reject is more than {tabs} Tabs away");
    }
    end(f, agent);
}

#[test]
fn deleting_an_item_whose_path_is_below_the_edge_keeps_approve_off() {
    // An item of no known rule, which stands open, under one that can be deleted.
    let (f, agent) = open_request("screen-path-below", 2, true, Lang::En);
    change_items(&f, |items| {
        items[1].rule_id = "demo-unknown-rule".into();
        items[1].path = format!(r"C:\Users\demo\{}demo", "a-long-folder-name-to-wrap\\".repeat(60));
    });
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    let list = window.app.request_visible();
    let path = window.widgets.iter().find(|w| w.text.ends_with(r"\demo") && w.text.starts_with(r"C:\Users")).expect("the path").rect;
    let name = window.painted.iter().find(|p| p.text == "VS Code cache").expect("the name").ink;
    assert!(list.contains_rect(name) && path.bottom() > list.bottom(), "{name:?} {path:?} {list:?}");
    f.core.fake.advance(Duration::from_millis(500));
    window.draw();
    assert_eq!(unseen(&f), 1);
    assert!(window.widget(DELETE).disabled);
    page_to_the_end(&f, &mut window);
    window.draw();
    assert_eq!(unseen(&f), 0);
    assert!(!window.widget(DELETE).disabled);
    end(f, agent);
}

#[test]
fn what_opens_under_a_row_need_not_be_seen() {
    let (f, agent) = open_request("screen-open-below", 1, false, Lang::En);
    change_items(&f, |items| items[0].rule_id = "pip-cache".into());
    let mut window = Window::new(&f, 480.0, 360.0);
    // Opened while nothing counts: the window has no focus.
    window.focused = false;
    window.draw();
    let name = item_words(Lang::En, "pip-cache").expect("the rule").0;
    let row = window.widgets.iter().find(|w| w.text.starts_with(&name)).expect("a row").clone();
    window.click(&row.text);
    window.draw();
    assert_eq!(unseen(&f), 1);
    window.focused = true;
    window.draw();
    let list = window.app.request_visible();
    let why = says_why(&window).expect("open");
    assert!(why.bottom() > list.bottom(), "the reason fits, {why:?} {list:?}");
    let row = window.widgets.iter().find(|w| w.text == row.text).expect("the row").rect;
    assert!(row.bottom() <= list.bottom(), "the row is cut, {row:?} {list:?}");
    assert_eq!(unseen(&f), 0, "the reason under the edge is needed");
    f.core.fake.advance(Duration::from_millis(500));
    window.draw();
    assert!(!window.widget(APPROVE).disabled);
    end(f, agent);
}

/// A move of a cache folder of each of the `editors`, a row each, answered after `look`: what
/// the quarantine then records of each as explained.
fn moved_after(name: &str, editors: &[&str], (width, height): (f32, f32), look: impl FnOnce(&Fixture, &mut Window)) -> Vec<bool> {
    let f = Fixture::new(&format!("screen-explained-{name}"));
    let caches: Vec<_> = editors.iter().map(|editor| f.cache_of(editor)).collect();
    let plan = f.plan(&caches.iter().collect::<Vec<_>>());
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.open_id();
    let mut window = Window::new(&f, width, height);
    window.draw();
    // Moving, no path is on the page: it opens with the row.
    assert_eq!(window.rows().len(), editors.len(), "{:#?}", window.widgets);
    assert!(!window.shows(r"\Roaming\"), "{:#?}", window.widgets);
    look(&f, &mut window);
    f.core.fake.advance(Duration::from_millis(500));
    f.core.approve(id);
    assert_eq!(agent.result().expect("approved")["status"], "approved");
    let held = quarantine::list(&f.data);
    assert_eq!(held.len(), editors.len());
    held.iter().map(|e| e.explained).collect()
}

/// Clicks the row `n` from the top, among all of them.
fn click_row(window: &mut Window, n: usize) {
    let at = window.rows()[n].rect.center();
    window.click_at(at);
    window.draw();
}

#[test]
fn a_move_is_explained_once_every_row_was_on_screen_and_not_before() {
    let three = ["Code", "Code - Insiders", "Cursor"];
    let closed = moved_after("closed", &three, (1120.0, 900.0), |f, _| assert_eq!(unseen(f), 0, "every row is in sight"));
    assert_eq!(closed, [false; 3], "rows closed");

    // Tall enough for every open row.
    let two_of_three = moved_after("two", &three, (1120.0, 2400.0), |f, window| {
        click_row(window, 0);
        click_row(window, 1);
        assert!(!f.card().unwrap().seen.all());
    });
    assert_eq!(two_of_three, [false; 3], "one row left closed");

    let opened = moved_after("opened", &three, (1120.0, 2400.0), |f, window| {
        (0..3).for_each(|n| click_row(window, n));
        assert!(f.card().unwrap().seen.all(), "each reason is on screen");
    });
    assert_eq!(opened, [true; 3], "every row opened and seen");

    let under = moved_after("under", &["Code"], (480.0, 300.0), |f, window| {
        window.focused = false;
        window.draw();
        click_row(window, 0);
        window.focused = true;
        window.draw();
        let cost = Lang::En.fmt(Msg::ExplainCost, &[("text", "")]);
        let cost = window.widgets.iter().find(|w| w.text.starts_with(&cost)).expect("open").rect;
        assert!(cost.bottom() > window.app.request_visible().bottom(), "the cost fits: {cost:?}");
        assert_eq!(unseen(f), 0);
    });
    assert_eq!(under, [false], "the cost under the edge");

    let closed_again = moved_after("again", &three, (1120.0, 2400.0), |f, window| {
        (0..3).for_each(|n| click_row(window, n));
        (0..3).for_each(|n| click_row(window, n));
        assert!(window.rows().iter().all(|w| w.expanded == Some(false)));
        assert!(f.card().unwrap().seen.all());
    });
    assert_eq!(closed_again, [true; 3], "what was seen stays seen");
}

#[test]
fn only_an_unknown_item_of_a_deletion_stands_open_and_is_no_button() {
    let (f, agent) = open_request("screen-fixed-rows", 2, true, Lang::En);
    change_items(&f, |items| items[1].rule_id = "demo-unknown-rule".into());
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    // The known one is a closed row, a button; nothing of why it goes is on the page.
    let rows = window.rows();
    assert_eq!(rows.len(), 1, "{:#?}", window.widgets);
    assert!(rows[0].text.starts_with(ROW) && rows[0].role == egui::accesskit::Role::Button && rows[0].expanded == Some(false));
    assert_eq!(says_why(&window), None);
    let unknown = window.widgets.iter().find(|w| w.text.starts_with(Lang::En.t(Msg::ItemNameUnknown))).expect("the unknown item").clone();
    assert!(unknown.role == egui::accesskit::Role::Label && unknown.expanded.is_none(), "{unknown:?}");
    let path = window.widgets.iter().find(|w| w.text.starts_with(r"C:\Users")).expect("its path, in sight").clone();
    let chevrons = |window: &Window| {
        let glyphs = [crate::ui::kit::Icon::ChevronRight, crate::ui::kit::Icon::ChevronDown].map(|i| i.glyph().to_string());
        window.painted.iter().filter(|p| glyphs.contains(&p.text)).count()
    };
    assert_eq!(chevrons(&window), 2, "the known row's and that of Details");
    window.click_at(path.rect.center());
    window.draw();
    assert_eq!(window.widgets.iter().find(|w| w.text == path.text).map(|w| w.rect), Some(path.rect), "a click closed something");
    // Tab goes round without stopping on the unknown item.
    for _ in 0..12 {
        window.key(Key::Tab);
        let at = window.focused().map(|id| window.rect_of(id));
        assert!(at.is_none_or(|at| !at.intersects(unknown.rect)), "{at:?}");
    }
    end(f, agent);
}

/// An item may go early by its class: only then, in a move, is it said what that needs, on a
/// line between the rows and "Details".
#[test]
fn a_move_says_above_details_what_deleting_early_needs() {
    for lang in [Lang::En, Lang::PtBr] {
        let said = lang.t(Msg::AppEarlyLine);
        for (state, purge_now, early) in [("move", false, true), ("delete", true, false), ("no-early", false, false)] {
            let (f, agent) = open_request(&format!("screen-early-{state}-{}", lang.tag()), 2, purge_now, lang);
            if state == "no-early" {
                change_items(&f, |items| items.iter_mut().for_each(|i| i.rule_id = "demo-unknown-rule".into()));
            }
            let mut window = Window::new(&f, 1120.0, 720.0);
            window.draw();
            assert_eq!(window.find(said).is_some(), early, "{state} {lang:?}: {:#?}", window.widgets);
            if early {
                let line = window.painted.iter().find(|p| p.text == said).expect("painted");
                assert!(!line.elided && line.clip.expand(1.0).contains_rect(line.ink), "{state} {lang:?}: {line:?}");
                let (at, row, details) = (window.widget(said).rect, window.rows()[0].rect, window.widget(lang.t(Msg::AppDetails)).rect);
                assert!(row.bottom() <= at.top() + 0.5 && at.bottom() <= details.top() + 0.5, "{state} {lang:?}: {row:?} {at:?} {details:?}");
            }
            end(f, agent);
        }
    }
}

/// Where one line does not hold the sentence it wraps: it is never cut.
#[test]
fn a_move_says_the_early_sentence_whole_at_every_full_size_width() {
    for lang in [Lang::En, Lang::PtBr] {
        let said = lang.t(Msg::AppEarlyLine);
        let mut wrapped = 0;
        // Every full-size width, and two small ones, where one line is too short for it.
        for width in [320.0, 480.0, 900.0, 960.0, 1000.0, 1050.0, 1070.0, 1120.0] {
            let (f, agent) = open_request(&format!("screen-both-{width}-{}", lang.tag()), 2, false, lang);
            let mut window = Window::new(&f, width, 720.0);
            window.draw();
            let line = window.painted.iter().find(|p| p.text == said);
            let line = line.unwrap_or_else(|| panic!("{width} {lang:?}: not said, {:#?}", window.widgets));
            assert!(!line.elided && line.clip.expand(1.0).contains_rect(line.ink), "{width} {lang:?}: whole, {line:?}");
            wrapped += usize::from(line.ink.height() > 20.0);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
            for answer in [lang.t(Msg::AppApproveClick), lang.t(Msg::AppReject)] {
                assert!(screen.contains_rect(window.widget(answer).rect), "{width} {lang:?}: {answer}");
            }
            end(f, agent);
        }
        assert!(wrapped > 0, "{lang:?}: no width here needs a second line");
    }
}

#[test]
fn details_say_how_many_wait_by_what_the_act_moves() {
    for lang in [Lang::En, Lang::PtBr] {
        for (items, moved) in [(1, 1), (2, 1), (2, 2)] {
            let (f, agent) = open_request(&format!("screen-wait-{items}-{moved}-{}", lang.tag()), items, false, lang);
            if moved < items {
                // The act is made again from the items that can move.
                let mut s = f.core.shared.lock().unwrap();
                let card = s.approval.approval.as_mut().unwrap();
                let mut plan = (*card.plan).clone();
                plan.items[0].rule_id = "demo-unknown-rule".into();
                card.ask(Arc::new(plan), false);
            }
            let mut window = Window::new(&f, 640.0, 400.0);
            window.draw();
            window.open_details(lang);
            let (said, other) = match moved {
                1 => (Msg::AppDetailsSevenDaysOne, Msg::AppDetailsSevenDays),
                _ => (Msg::AppDetailsSevenDays, Msg::AppDetailsSevenDaysOne),
            };
            assert!(window.shows(lang.t(said)) && !window.shows(lang.t(other)), "{items} {moved} {lang:?}: {:#?}", window.widgets);
            end(f, agent);
        }
    }
}

/// A row of several items says how many, what they are and the sum of their sizes.
#[test]
fn a_row_of_several_items_says_their_count_and_the_sum_of_their_sizes() {
    for lang in [Lang::En, Lang::PtBr] {
        for (files, noun) in [(0, Msg::ItemsFolders), (3, Msg::ItemsFiles), (1, Msg::ItemsMixed)] {
            let (f, agent) = open_request(&format!("screen-count-{files}-{}", lang.tag()), 3, false, lang);
            change_items(&f, |items| {
                for (n, item) in items.iter_mut().enumerate() {
                    item.bytes_on_disk = 1_000_000 << n;
                    item.is_dir = n >= files;
                }
            });
            let mut window = Window::new(&f, 1120.0, 720.0);
            window.draw();
            let line = lang.fmt(noun, &[("n", "3")]) + &item_words(lang, "vscode-caches").expect("the rule").1;
            let size = wdc_core::fmt::bytes(lang, 7_000_000);
            assert!(window.painted.iter().any(|p| p.text == line), "{line}: {:#?}", window.painted);
            // On the row itself: the title and the ring say sizes too.
            let row = window.rows()[0].rect;
            assert!(window.painted.iter().any(|p| p.text == size && row.contains(p.ink.center())), "{size}: {:#?}", window.painted);
            end(f, agent);
        }
    }
}

/// The title's figure is what the rows that go add up to: a row that stays is not in it.
#[test]
fn the_titles_figure_is_the_sum_of_the_rows_that_go() {
    for purge_now in [false, true] {
        let (f, agent) = open_request(&format!("screen-title-sum-{purge_now}"), 4, purge_now, Lang::En);
        change_items(&f, |items| {
            for (n, (item, rule)) in items.iter_mut().zip(["vscode-caches", "vscode-caches", "pip-cache", "demo-unknown-rule"]).enumerate() {
                item.rule_id = rule.into();
                item.bytes_on_disk = 1_000_000 << n;
            }
        });
        let mut window = Window::new(&f, 1120.0, 900.0);
        window.draw();
        let size = |b: u64| wdc_core::fmt::bytes(Lang::En, b);
        let head = if purge_now { Msg::AppHeadDelete } else { Msg::AppHeadMove };
        let title = Lang::En.fmt(head, &[("size", &size(7_000_000))]);
        assert!(window.find(&title).is_some(), "{title}: {:#?}", window.widgets);
        // The two rows that go, and the one that stays.
        for row in [3_000_000, 4_000_000, 8_000_000] {
            assert!(window.painted.iter().any(|p| p.text == size(row)), "{row}: {:#?}", window.painted);
        }
        end(f, agent);
    }
}

/// "Details" holds what is said of the whole, and reading it or not counts for nothing.
#[test]
fn details_never_counts_as_seen() {
    let (f, agent) = open_request("screen-details-uncounted", 1, false, Lang::En);
    let mut window = Window::new(&f, 1120.0, 2400.0);
    window.draw();
    window.open_details(Lang::En);
    assert!(window.shows(Lang::En.t(Msg::AppWholePlan)));
    let seen = f.card().expect("open").seen;
    assert!(seen.len() == 1 && !seen.all(), "all of Details counted as all of the row");
    // With "Details" closed, the row opened and read is all there is to see.
    window.open_details(Lang::En);
    assert!(!window.shows(Lang::En.t(Msg::AppWholePlan)));
    let row = window.rows()[0].text.clone();
    window.click(&row);
    window.draw();
    assert!(f.card().expect("open").seen.all());
    end(f, agent);
}

/// At 640x400, three rows of one line each, both answers and, without Windows Hello, the line
/// that says that the click approves are all in sight at once.
#[test]
fn three_rows_both_answers_and_the_no_hello_line_fit_the_smallest_window() {
    for lang in [Lang::En, Lang::PtBr] {
        for purge_now in [false, true] {
            let (f, agent) = open_request(&format!("screen-three-small-{purge_now}-{}", lang.tag()), 3, purge_now, lang);
            let rules = ["pip-cache", "uv-cache", "playwright-browsers"];
            change_items(&f, |items| items.iter_mut().zip(rules).for_each(|(item, rule)| item.rule_id = rule.into()));
            let mut window = Window::new(&f, 640.0, 400.0);
            window.draw();
            let list = window.app.request_visible();
            let rows = window.rows();
            assert_eq!(rows.len(), 3);
            assert!(rows.iter().all(|r| list.expand(0.5).contains_rect(r.rect)), "{purge_now} {lang:?}: {list:?} {rows:#?}");
            for rule in rules {
                let line = item_words(lang, rule).expect("the rule").1;
                let line = window.painted.iter().find(|p| p.text == line).expect("its sentence");
                assert!(!line.elided && line.ink.height() < 20.0, "{purge_now} {lang:?}: {line:?}");
            }
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
            let (yes, no) = if purge_now { (Msg::AppDeleteForGood, Msg::AppNoHelloDelete) } else { (Msg::AppApproveClick, Msg::AppNoHelloClick) };
            for text in [yes, Msg::AppReject, no] {
                assert!(screen.contains_rect(window.widget(lang.t(text)).rect), "{purge_now} {lang:?}: {}", lang.t(text));
            }
            assert_eq!(unseen(&f), 0);
            end(f, agent);
        }
    }
}

/// Nothing on the closed screen of a full-size or a 640x400 window is written under 14 points:
/// header, rows, a row that stays, the early line, "Details", the sign and the answers.
#[test]
fn nothing_on_the_closed_screen_is_written_under_14_points() {
    fn sizes(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<(String, f32, egui::Rect, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) => {
                let icons = crate::ui::kit::fonts::icon_family();
                let words = t.galley.job.sections.iter().filter(|s| s.format.font_id.family != icons);
                if let Some(least) = words.map(|s| s.format.font_id.size).reduce(f32::min) {
                    out.push((t.galley.job.text.clone(), least, t.visual_bounding_rect(), clip));
                }
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| sizes(s, clip, out)),
            _ => {}
        }
    }
    for (width, height, strip) in [(1120.0, 720.0, 44.0), (640.0, 400.0, 32.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            for purge_now in [false, true] {
                // More rows than the window holds, the second of which stays: the sign is there.
                let (f, agent) = open_mixed(&format!("screen-14-{width}-{purge_now}-{}", lang.tag()), 12, purge_now, lang, false);
                change_items(&f, |items| items[1].rule_id = "claude-desktop-data".into());
                let mut window = Window::new(&f, width, height);
                window.draw();
                assert!(unseen(&f) > 0);
                let check = |window: &Window| {
                    let mut found = Vec::new();
                    window.shapes.iter().for_each(|s| sizes(&s.shape, s.clip_rect, &mut found));
                    // The frame's own strip is not of this screen, and neither is what no clip shows.
                    found.retain(|(_, _, ink, clip)| clip.intersects(*ink) && ink.bottom() > strip);
                    assert!(found.len() > 8, "{found:?}");
                    for (text, size, ..) in &found {
                        assert!(*size >= 14.0, "{width} {purge_now} {lang:?}: {size} points: {text:?}");
                    }
                };
                check(&window);
                // Down to the end of the list, where the early line and "Details" are.
                window.key(Key::End);
                assert_eq!(window.find(lang.t(Msg::AppEarlyLine)).is_some(), !purge_now);
                check(&window);
                end(f, agent);
            }
        }
    }
}

/// In a window of 1120x720, three items of three rules show all their rows and both answers.
#[test]
fn a_move_of_three_items_of_three_rules_needs_no_scrolling() {
    for lang in [Lang::En, Lang::PtBr] {
        for hello in [false, true] {
            let (f, agent) = open_with(&format!("screen-three-{}-{hello}", lang.tag()), 3, false, lang, hello);
            change_items(&f, |items| {
                for (item, rule) in items.iter_mut().zip(["pip-cache", "uv-cache", "vscode-caches"]) {
                    item.rule_id = rule.into();
                }
            });
            let mut window = Window::new(&f, 1120.0, 720.0);
            window.draw();
            assert_eq!(unseen(&f), 0, "{lang:?} {hello}: {:#?}", window.widgets);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
            let approve = lang.t(if hello { Msg::AppApproveHello } else { Msg::AppApproveClick });
            for answer in [approve, lang.t(Msg::AppReject)] {
                assert!(screen.contains_rect(window.widget(answer).rect), "{lang:?} {hello}: {answer}");
            }
            end(f, agent);
        }
    }
}
