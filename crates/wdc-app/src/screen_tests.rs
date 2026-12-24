//! The request on screen: what is drawn, what counts as seen, and what a click or a key does.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Key};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine;

use crate::core::View;
use crate::testing::{until, Agent, Fixture, Window};

const APPROVE: &str = "Approve";
const REJECT: &str = "Reject";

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

fn inside(window: &Window, text: &str) -> bool {
    let w = window.widget(text);
    egui::Rect::from_min_size(egui::Pos2::ZERO, window.size).contains_rect(w.rect)
}

#[test]
fn a_long_list_in_both_sizes_and_languages_is_seen_by_scrolling_it() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("screen-long-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            f.hello(true);
            let plan = f.long_plan(48);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, true);
            f.open_id();
            let mut window = Window::new(&f, width, height);
            window.draw();
            let (approve, reject) = (lang.t(Msg::AppApproveHello), lang.t(Msg::AppReject));
            assert!(inside(&window, approve) && inside(&window, reject), "{width} {lang:?}: {:#?}", window.widgets);
            assert!(window.widget(approve).disabled && !window.widget(reject).disabled);
            assert!(unseen(&f) > 40 && unseen(&f) < 48 + 1);
            let sign = lang.fmt(Msg::AppUnseenDelete, &[("n", &unseen(&f).to_string()), ("m", "48")]);
            assert!(inside(&window, &sign), "the sign follows the count");

            page_to_the_end(&f, &mut window);
            assert_eq!(unseen(&f), 0, "{width} {lang:?}: every row is inside the clip");
            assert!(!window.widget(approve).disabled);
            assert!(!window.shows(&lang.fmt(Msg::AppUnseenDelete, &[("n", "1"), ("m", "48")])));
            f.core.disconnect_agent();
            assert!(agent.result().is_err());
        }
    }
}

#[test]
fn the_first_frame_counts_only_the_items_shown_above_the_answers() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let f = Fixture::new(&format!("screen-first-frame-{width}"));
        let plan = f.long_plan(48);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, true);
        f.open_id();
        let mut window = Window::new(&f, width, height);
        window.frame(Vec::new());
        let bar = window.widgets.iter().find(|w| w.text.starts_with("Time left")).expect("the bar").rect.top();
        // The cost is an item's last row: all its rows end above the bar when that one does.
        let cost = Lang::En.fmt(Msg::ExplainCost, &[("text", "")]);
        let costs: Vec<_> = window.widgets.iter().filter(|w| w.text.starts_with(&cost)).collect();
        assert_eq!(costs.len(), 48);
        let above = costs.iter().filter(|w| w.rect.bottom() <= bar).count();
        assert!(above < 48, "{width}: {above}");
        assert_eq!(48 - unseen(&f), above, "{width}");
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }
}

#[test]
fn the_end_and_a_jump_over_the_middle_are_not_enough() {
    let f = Fixture::new("screen-jump");
    let plan = f.long_plan(48);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, true);
    f.open_id();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let at_the_top = unseen(&f);
    window.key(Key::End);
    assert!(unseen(&f) < at_the_top);
    assert!(unseen(&f) > 30, "the middle was never shown");
    assert!(window.widget(APPROVE).disabled);
    window.click(APPROVE);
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
    window.tab_to(window.widget(APPROVE).rect.center());
    window.key(Key::Enter);
    assert_eq!(agent.result().expect("approved")["status"], "approved");
    assert!(!one.exists() && !two.exists());
    assert!(quarantine::list(&f.data).is_empty(), "deleted for good");
}

/// With the focus on each answer in turn, Down and Up move the list and leave the focus there;
/// Tab moves it.
pub(crate) fn arrows_scroll_and_keep_the_focus(window: &mut Window, answers: [&str; 2], in_the_list: &str) {
    let top = |window: &Window| window.widgets.iter().find(|w| w.text.ends_with(in_the_list)).expect("in the list").rect.top();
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
    let f = Fixture::new("screen-arrows");
    let plan = f.long_plan(48);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    f.open_id();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    arrows_scroll_and_keep_the_focus(&mut window, [APPROVE, REJECT], "name-00");
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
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
        let (approve, reject) = (lang.t(Msg::AppApproveHello), lang.t(Msg::AppReject));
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
    window.click("Open Plan");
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
    assert!(window.shows("the 1 items moved wait 7 days"), "{:#?}", window.widgets);
}

#[test]
fn a_long_client_name_or_failure_does_not_widen_the_activity_panel() {
    use wdc_core::activity::{Status, What};
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        for (n, word) in [format!("x.{}", "x".repeat(400)), format!("C:\\{}", "y".repeat(400)), "z".repeat(400)].iter().enumerate() {
            let f = Fixture::new(&format!("screen-activity-{width}-{n}"));
            let mut window = Window::new(&f, width, height);
            window.draw();
            let edge = |window: &Window| window.widget("Agent activity").rect.left();
            let before = edge(&window);
            let client: String = word.chars().take(80).collect();
            let entry = f.core.log.push(&client, What::Call { tool: "tree".into(), target: "demo".into() }, Status::Running);
            f.core.log.update(entry, Status::Failed, Some(word.clone()), None);
            window.draw();
            assert!((edge(&window) - before).abs() < 0.5, "{width} {n}: the panel grew from {before} to {}", edge(&window));
            let texts: Vec<_> = window.widgets.iter().filter(|w| w.text.contains(&word[word.len() - 40..]) || w.text == client).collect();
            assert_eq!(texts.len(), 2, "the client and the result");
            assert!(texts.iter().all(|w| w.rect.left() >= before - 0.5 && w.rect.right() <= width), "{width} {n}: {texts:?}");
        }
    }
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
            // Where the panel begins with an empty history.
            let mut empty = Window::new(&f, 640.0, 400.0);
            empty.draw();
            let begins = empty.widget(lang.t(Msg::AppActivity)).rect.left();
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
            let now = window.widget(lang.t(Msg::AppActivity)).rect.left();
            assert!((now - begins).abs() < 0.5, "{lang:?} {drawn_before}: the panel begins at {now}, not {begins}");
            let line = window.widgets.iter().find(|w| w.text.contains(&path[path.len() - 40..])).expect("the call").rect;
            assert!(line.left() >= now - 0.5 && line.right() <= window.size.x, "{lang:?} {drawn_before}: {line:?}");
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
        }
        let mut window = Window::new(&f, 640.0, 400.0);
        window.draw();
        let (list, texts) = window.app.request_bars();
        assert!(list > 0.0 && texts > 0.0, "{lang:?}: {list} {texts}");
        assert!(window.notice_bar().is_some_and(|w| w > 0.0), "{lang:?}: {:?}", window.notice_bar());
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
