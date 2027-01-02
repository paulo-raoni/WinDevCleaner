//! An answer means exactly what was seen: requests made the way the person and an agent make
//! them, answered through the fake Windows Hello, over real folders.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;

use serde_json::json;
use wdc_core::activity::Status;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Draft, Plan};
use wdc_core::presence::{Method, Proof};
use wdc_core::quarantine::{self, PurgeOutcome, PurgeRefusal, PurgeReport};
use wdc_testkit::guard_assert;

use crate::core::notice::Who;
use crate::core::{AppCore, View};
use crate::testing::{until, Agent, Fixture, Window, AGENT};

const TIMED_OUT: &str = "timed-out";

fn status(agent: &mut Agent) -> String {
    agent.result().expect("a result")["status"].as_str().unwrap().to_string()
}

#[test]
fn deleting_needs_the_whole_list_seen_also_past_the_button() {
    let f = Fixture::new("app-delete-unseen");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, true);
    let id = f.settle();
    f.core.approve(id);
    // An accepted click leaves the card busy, or gone.
    let still_open = f.card().is_some_and(|c| c.id == id && !c.busy);
    guard_assert!("approval-delete-seen", still_open, "a deletion was approved with its list not seen");
    f.core.reject(id);
    let _ = agent.result();
    assert!(cache.exists());
}

#[test]
fn a_list_not_on_screen_is_not_recorded_as_explained() {
    let f = Fixture::new("app-unexplained");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    f.core.approve(id);
    until("the answer", || f.card().is_none());
    // A second answer finds nothing open.
    f.core.reject(id);
    assert_eq!(status(&mut agent), "approved");
    let held = quarantine::list(&f.data);
    assert_eq!(held.len(), 1);
    guard_assert!("approval-explained", !held[0].explained, "an unseen list was recorded as explained");
    assert!(f.messages().is_empty());
}

#[test]
fn a_closed_row_explains_a_deletion_and_not_a_move() {
    for (purge_now, open) in [(false, false), (false, true), (true, false)] {
        let f = Fixture::new(&format!("app-row-explains-{purge_now}-{open}"));
        let (one, two) = (f.cache("CachedData"), f.cache("GPUCache"));
        let plan = f.plan(&[&one, &two]);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, purge_now);
        let id = f.open_id();
        let mut window = Window::new(&f, 1120.0, 2400.0);
        window.draw();
        let rows: Vec<String> = window.widgets.iter().filter(|w| w.expanded.is_some() && w.text != Lang::En.t(Msg::AppDetails)).map(|w| w.text.clone()).collect();
        assert_eq!(rows.len(), 1, "two folders of one rule are one row: {rows:?}");
        assert_eq!(f.card().unwrap().seen.unseen(), 0, "the row is in sight");
        assert!(!f.card().unwrap().seen.all(), "its folders are not");
        if open {
            window.click(&rows[0]);
            window.draw();
        }
        f.core.fake.advance(Duration::from_millis(500));
        f.core.approve(id);
        let result = agent.result().expect("approved");
        assert_eq!(result["status"], "approved");
        if purge_now {
            // The engine deletes early only what was explained.
            assert_eq!(result["purged_bytes"], result["moved_bytes"], "{result}");
            assert!(quarantine::list(&f.data).is_empty());
        } else {
            let held = quarantine::list(&f.data);
            assert_eq!(held.len(), 2);
            assert!(held.iter().all(|e| e.explained == open), "{open}: {:?}", held.iter().map(|e| e.explained).collect::<Vec<_>>());
        }
    }
}

/// Windows Hello may take long, and the window goes on being read: what a move records is what
/// was seen when Approve was clicked, neither more nor less.
#[test]
fn what_a_move_records_as_explained_is_what_was_seen_at_the_click_not_at_the_answer() {
    for seen_at_click in [false, true] {
        let f = Fixture::new(&format!("app-explained-at-click-{seen_at_click}"));
        f.hello(true);
        let cache = f.cache("CachedData");
        let plan = f.plan(&[&cache]);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, false);
        let id = f.open_id();
        let mut window = Window::new(&f, 1120.0, 2400.0);
        window.draw();
        let row = window.rows()[0].text.clone();
        if seen_at_click {
            window.click(&row);
            window.draw();
        }
        assert_eq!(f.card().unwrap().seen.all(), seen_at_click);
        f.core.fake.advance(Duration::from_millis(500));
        f.core.approve(id);
        until("the question", || !f.core.fake.messages().is_empty());
        if seen_at_click {
            // What is seen is lost while Windows Hello asks.
            f.core.shared.lock().unwrap().approval.approval.as_mut().unwrap().seen = crate::core::Seen::new([4]);
        } else {
            window.click(&row);
            window.draw();
        }
        assert_eq!(f.card().unwrap().seen.all(), !seen_at_click);
        f.core.fake.answer(0, true);
        assert_eq!(status(&mut agent), "approved");
        let held = quarantine::list(&f.data);
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].explained, seen_at_click);
    }
}

/// A request to delete `n` old temporary items, open.
fn temporary(name: &str, n: usize, purge_now: bool) -> (Fixture, Agent, u64) {
    let f = Fixture::new(name);
    let plan = f.long_plan(n);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, purge_now);
    let id = f.open_id();
    let mut items = plan.items.clone();
    items.iter_mut().for_each(|i| i.rule_id = "temp-old".into());
    f.core.shared.lock().unwrap().approval.approval.as_mut().unwrap().ask(Arc::new(Plan::new(items, 0)), purge_now);
    (f, agent, id)
}

#[test]
fn a_deletion_of_temporary_items_waits_for_every_name() {
    let (f, mut agent, id) = temporary("app-temp-names", 2, true);
    let at = |y: f32| eframe::egui::Rect::from_min_size(eframe::egui::pos2(0.0, y), eframe::egui::vec2(100.0, 40.0));
    let window = eframe::egui::Rect::from_min_size(eframe::egui::Pos2::ZERO, eframe::egui::vec2(200.0, 100.0));
    // The head whole, the names half under the edge.
    f.core.rows_shown(id, Lang::En, &[(0, 0, at(0.0)), (0, 1, at(80.0))], window);
    f.core.request_drawn(id);
    f.core.fake.advance(Duration::from_millis(500));
    f.core.approve(id);
    let still_open = f.card().is_some_and(|c| c.id == id && !c.busy);
    guard_assert!("approval-temp-names", still_open, "a deletion was approved with a name off screen");
    f.core.rows_shown(id, Lang::En, &[(0, 1, at(40.0))], window);
    f.core.approve(id);
    until("the answer", || f.card().is_none());
    assert_eq!(status(&mut agent), "approved");
}

/// The list draws what the request waits for.
#[test]
fn the_names_of_temporary_items_stand_open_in_a_deletion_alone() {
    for purge_now in [true, false] {
        let (f, agent, _) = temporary(&format!("app-temp-open-{purge_now}"), 48, purge_now);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let closed = window.widgets.iter().any(|w| w.expanded == Some(false) && w.text.starts_with("Old temporary items"));
        assert!(closed, "{:#?}", window.widgets);
        assert_eq!(window.widgets.iter().any(|w| w.text.ends_with("-47")), purge_now, "{:#?}", window.widgets);
        assert_eq!(f.card().unwrap().seen.unseen(), usize::from(purge_now), "the last name is below the edge");
        (0..60).for_each(|_| window.key(eframe::egui::Key::PageDown));
        assert_eq!(f.card().unwrap().seen.unseen(), 0, "all names were on screen");
        f.core.disconnect_agent();
        drop(agent);
    }
}

#[test]
fn a_click_before_the_request_was_drawn_long_enough_does_nothing() {
    let f = Fixture::new("app-settle");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.open_id();
    let untouched = || f.card().is_some_and(|c| c.id == id && !c.busy);
    f.core.approve(id);
    assert!(untouched(), "never drawn");
    f.core.request_drawn(id);
    f.core.fake.advance(Duration::from_millis(499));
    // A later frame does not restart the count.
    f.core.request_drawn(id);
    f.core.approve(id);
    assert!(untouched(), "drawn too recently");
    // Reject does not wait.
    f.core.reject(id);
    assert_eq!(status(&mut agent), "rejected");
    assert!(f.messages()[0].contains("You rejected it"), "{:?}", f.messages());
}

#[test]
fn windows_hello_is_asked_once_and_told_the_act() {
    let f = Fixture::new("app-act");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    f.hello(true);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    f.core.approve(id);
    f.core.approve(id);
    until("the question", || !f.core.fake.messages().is_empty());
    assert!(f.card().unwrap().busy);
    // A refused question leaves the request open, and a retry asks again.
    f.core.fake.answer(0, false);
    until("the error", || f.card().is_some_and(|c| !c.busy && c.error.is_some()));
    f.core.approve(id);
    until("the second question", || f.core.fake.messages().len() == 2);
    f.core.fake.answer(1, true);
    assert_eq!(status(&mut agent), "approved");
    let asked = f.core.fake.messages();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0].starts_with("Move 1 item (") && asked[0].contains(plan.short_hash()), "{asked:?}");
    assert!(!cache.exists());
}

/// The method of the proof the latest apply was made with.
fn proven_by(f: &Fixture) -> Method {
    f.core.shared.lock().unwrap().approval.last_apply.as_ref().expect("an apply").proof.method
}

#[test]
fn windows_hello_that_appears_by_the_click_is_asked_to_approve() {
    let f = Fixture::new("app-hello-appears");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    assert!(!f.card().unwrap().hello);
    f.hello(true);
    f.core.approve(id);
    until("the question, or an approval without one", || !f.core.fake.messages().is_empty() || f.card().is_none());
    let asked = f.core.fake.messages().len() == 1 && f.card().is_some_and(|c| c.id == id && c.hello && c.busy);
    guard_assert!("click-proof", asked, "the click approved with Windows Hello set up");
    // Refused: nothing is approved and the request stays open.
    f.core.fake.answer(0, false);
    until("the error", || f.card().is_some_and(|c| c.id == id && !c.busy && c.error.is_some()));
    assert!(cache.exists() && f.card().is_some_and(|c| c.hello));
    f.core.approve(id);
    until("the second question", || f.core.fake.messages().len() == 2);
    f.core.fake.answer(1, true);
    assert_eq!(status(&mut agent), "approved");
    assert_eq!(proven_by(&f), Method::WindowsHello);
    assert!(!cache.exists());
}

#[test]
fn without_windows_hello_at_the_click_the_click_approves_once() {
    let f = Fixture::new("app-click-proof");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    let looks = f.core.fake.checks.load(Ordering::SeqCst);
    // The check for Windows Hello is under way while the second click arrives.
    let check = f.core.fake.hold_check.lock().unwrap();
    f.core.approve(id);
    assert!(f.card().is_some_and(|c| c.id == id && c.busy && !c.hello));
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert!(window.widget("Approve").disabled);
    assert!(!window.shows(Lang::En.t(Msg::PresenceHelloPrompt)), "nothing asks yet");
    f.core.approve(id);
    drop(check);
    assert_eq!(status(&mut agent), "approved");
    assert_eq!(f.core.fake.checks.load(Ordering::SeqCst), looks + 1);
    assert_eq!(proven_by(&f), Method::AppApproval);
    assert!(f.core.fake.messages().is_empty() && !cache.exists());
}

#[test]
fn a_request_that_ends_while_windows_hello_is_looked_for_is_not_asked_about() {
    for end in ["rejected", "expired", "withdrawn"] {
        let f = Fixture::new(&format!("app-hello-{end}"));
        let cache = f.cache("CachedData");
        let plan = f.plan(&[&cache]);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, false);
        let id = f.settle();
        let looks = f.core.fake.checks.load(Ordering::SeqCst);
        let ended = f.core.fake.ended.load(Ordering::SeqCst);
        let check = f.core.fake.hold_check.lock().unwrap();
        f.core.approve(id);
        until("the check", || f.core.fake.checks.load(Ordering::SeqCst) == looks + 1);
        match end {
            "rejected" => f.core.reject(id),
            "expired" => f.core.fake.advance(Duration::from_secs(300)),
            _ => f.core.disconnect_agent(),
        }
        until("the request to end", || f.card().is_none());
        f.hello(true);
        drop(check);
        until("a question, or the end of the check", || {
            !f.core.fake.messages().is_empty() || f.core.fake.ended.load(Ordering::SeqCst) > ended
        });
        assert!(f.core.fake.messages().is_empty(), "{end}: Windows Hello was asked about a request that had ended");
        let _ = agent.result();
        assert!(cache.exists() && f.card().is_none(), "{end}");
    }
}

#[test]
fn an_expired_request_answers_nothing_and_leaves_a_message() {
    let f = Fixture::new("app-expired");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    f.hello(true);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    f.core.approve(id);
    until("the question", || !f.core.fake.messages().is_empty());
    f.core.fake.advance(Duration::from_secs(300));
    assert_eq!(status(&mut agent), TIMED_OUT);
    assert!(f.card().is_none());
    assert!(f.messages()[0].contains("No answer in time") && f.messages()[0].contains(AGENT), "{:?}", f.messages());

    // Windows Hello says yes to the request that is gone, with another one open.
    agent.apply(&plan, false);
    let next = f.settle();
    f.core.fake.answer(0, true);
    f.core.approve(id);
    f.core.reject(id);
    std::thread::sleep(Duration::from_millis(100));
    assert!(f.card().is_some_and(|c| c.id == next && !c.busy && c.error.is_none()));
    f.core.reject(next);
    assert_eq!(status(&mut agent), "rejected");
    assert!(cache.exists(), "nothing was moved");
}

#[test]
fn an_approval_applies_its_own_plan_while_an_earlier_question_is_still_open() {
    let f = Fixture::new("app-crossed");
    let (one, two) = (f.cache("CachedData"), f.cache("GPUCache"));
    let (a, b) = (f.plan(&[&one]), f.plan(&[&two]));
    f.hello(true);
    let mut agent = Agent::connect(&f);
    agent.apply(&a, false);
    let old = f.settle();
    f.core.approve(old);
    until("the first question", || f.core.fake.messages().len() == 1);
    f.core.fake.advance(Duration::from_secs(300));
    assert_eq!(status(&mut agent), TIMED_OUT);

    agent.apply(&b, false);
    let new = f.settle();
    f.core.approve(new);
    until("the second question", || f.core.fake.messages().len() == 2);
    f.core.fake.answer(1, true);
    assert_eq!(status(&mut agent), "approved");
    f.core.fake.answer(0, true);
    assert!(one.exists() && !two.exists(), "only the approved plan was applied");
}

#[test]
fn a_second_request_is_refused_and_both_sides_are_told() {
    let f = Fixture::new("app-busy");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(wdc_core::plan::Draft { plan: plan.clone(), not_included: vec![] })));
    f.core.start_human_apply(false);
    let id = f.open_id();
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    assert_eq!(agent.result().unwrap_err(), "another approval is already waiting for the person");
    assert!(f.card().is_some_and(|c| c.id == id && c.agent.is_none()));
    assert!(f.messages()[0].contains("already waiting"), "{:?}", f.messages());

    // The person's second request, the same way.
    f.core.start_human_apply(true);
    until("the message", || f.messages().len() == 2);
    assert!(f.messages()[1].starts_with("You asked: Delete 1 item ("), "{:?}", f.messages());
    f.core.reject(id);
    until("the rejection", || f.messages().len() == 3);
    assert!(cache.exists());
}

#[test]
fn a_move_of_the_persons_that_cannot_start_leaves_a_message() {
    let f = Fixture::new("app-apply-not-started");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(wdc_core::plan::Draft { plan, not_included: vec![] })));
    f.core.fake.no_threads.store(true, Ordering::SeqCst);
    f.core.start_human_apply(false);
    let messages = f.messages();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].starts_with("You asked: Move 1 item ("), "{messages:?}");
    assert!(messages[0].ends_with("It could not start (no more threads). Nothing was changed."), "{messages:?}");
    assert!(f.card().is_none() && cache.exists());
}

#[test]
fn an_approval_whose_thread_cannot_start_approves_nothing_and_says_why() {
    for known in [true, false] {
        let f = Fixture::new(&format!("app-approve-not-started-{known}"));
        let cache = f.cache("CachedData");
        let plan = f.plan(&[&cache]);
        f.hello(known);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, false);
        let id = f.settle();
        f.core.fake.no_threads.store(true, Ordering::SeqCst);
        f.core.approve(id);
        let card = f.card().expect("the request is still open");
        assert!(card.id == id && !card.busy, "{known}: the card stays busy");
        assert_eq!(card.not_started.as_deref(), Some("no more threads"), "{known}");
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        assert!(window.shows(&Lang::En.fmt(Msg::AppNotStarted, &[("detail", "no more threads")])), "{known}: {:#?}", window.widgets);
        assert!(f.core.fake.messages().is_empty() && cache.exists(), "{known}");
        f.core.reject(id);
        assert_eq!(status(&mut agent), "rejected");
    }
}

#[test]
fn a_disconnected_agent_gets_nothing_applied() {
    let f = Fixture::new("app-disconnect");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    f.hello(true);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    f.core.approve(id);
    until("the question", || !f.core.fake.messages().is_empty());
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
    until("the request to close", || f.card().is_none());
    f.core.fake.answer(0, true);
    f.core.reject(id);
    assert!(cache.exists());
    assert!(f.messages()[0].contains("Withdrawn"), "{:?}", f.messages());
    drop(agent);

    // It connects again and asks again: a new request.
    f.core.control.allow();
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    until("the new request", || f.card().is_some());
    assert_ne!(f.settle(), id);
    f.core.approve(f.open_id());
    until("the question", || f.core.fake.messages().len() == 2);
    f.core.fake.answer(1, true);
    assert_eq!(status(&mut agent), "approved");
}

#[test]
fn an_agent_disconnected_while_another_change_runs_gets_nothing_moved() {
    let f = Fixture::new("app-lock");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    let change = f.core.hold_changes();
    f.core.approve(id);
    until("the answer to be accepted", || f.card().is_none());
    until("the apply to wait for the change lock", || f.core.fake.waiting_for_change.load(Ordering::SeqCst));
    f.core.disconnect_agent();
    drop(change);
    assert!(agent.result().is_err());
    // The call is over once its line in the log is closed.
    until("the call to end", || f.core.log.entries().iter().any(|e| e.status == Status::Failed));
    let kept = cache.exists() && quarantine::list(&f.data).is_empty();
    guard_assert!("approval-cancel", kept, "something was moved for an agent that had left");
    assert!(f.messages()[0].contains("Withdrawn"), "{:?}", f.messages());
}

#[test]
fn what_is_applied_stays_the_plan_that_was_shown() {
    let f = Fixture::new("app-shown-plan");
    let (one, two) = (f.cache("CachedData"), f.cache("GPUCache"));
    let shown = f.plan(&[&one]);
    let mut agent = Agent::connect(&f);
    agent.apply(&shown, false);
    let id = f.settle();
    // The draft and the plan file change while the card is open.
    let other = f.plan(&[&two]);
    std::fs::write(f.data.join("plans").join(format!("{}.json", shown.short_hash())), serde_json::to_vec(&other).unwrap()).unwrap();
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(wdc_core::plan::Draft { plan: other, not_included: vec![] })));
    assert_eq!(f.card().unwrap().plan.hash, shown.hash);
    f.core.approve(id);
    assert_eq!(status(&mut agent), "approved");
    assert!(!one.exists() && two.exists());
}

#[test]
fn a_plan_refused_not_found_or_failed_leaves_a_message() {
    let f = Fixture::new("app-refused");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    let mut agent = Agent::connect(&f);
    let old = Plan::new(plan.items.clone(), plan.created_at - 3 * 24 * 3600);
    old.save_in(&f.data).unwrap();
    agent.apply(&old, false);
    assert_eq!(status(&mut agent), "refused");
    assert!(f.messages()[0].contains("Refused:"), "{:?}", f.messages());

    agent.call("request_apply", json!({ "plan": "01-23 4567\u{7}\n89\u{202e}ab\u{e9}cd!ef0123456789abcdef" }));
    assert!(agent.result().is_err());
    let not_found = f.messages()[1].clone();
    assert!(not_found.contains("apply plan 0123456789abcdef.") && not_found.contains("not found"), "{not_found:?}");

    // The person's own plan, too old by the time it is applied.
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(wdc_core::plan::Draft { plan: old, not_included: vec![] })));
    f.core.start_human_apply(false);
    let id = f.settle();
    f.core.approve(id);
    until("the failure", || f.messages().len() == 3);
    assert!(f.messages()[2].contains("It failed:"), "{:?}", f.messages());
    assert!(f.card().is_none() && cache.exists());
}

#[test]
fn messages_are_kept_once_and_refused_ones_make_room_first() {
    use crate::core::notice::{Asked, State, Why};
    let mut s = State::default();
    let asked = || Asked::Plan("d3m0".into());
    let agent = |n: usize| Who::Agent(format!("agent {n}"));
    s.push(agent(0), asked(), Why::Busy);
    s.push(agent(1), asked(), Why::Expired);
    s.push(agent(0), asked(), Why::Busy);
    assert_eq!(s.messages().len(), 2);
    assert_eq!(s.messages()[1].who, agent(0), "the one repeated is the newest");
    for n in 2..100 {
        s.push(agent(n), asked(), Why::Rejected);
    }
    assert_eq!(s.messages().len(), 100);
    s.push(agent(100), asked(), Why::NotFound);
    assert_eq!(s.messages().len(), 100);
    assert!(!s.messages().iter().any(|m| m.who == agent(0)), "the refused one went first");
    assert!(s.messages().iter().any(|m| m.who == agent(100)));
    s.push(agent(101), asked(), Why::Expired);
    assert!(!s.messages().iter().any(|m| m.who == agent(100)));
    // With no refused one left, a refused one drops nothing.
    let before = s.messages().to_vec();
    s.push(agent(102), asked(), Why::Busy);
    assert_eq!(s.messages(), before);
}

#[test]
fn a_paused_agents_request_waits_and_opens_no_card() {
    let f = Fixture::new("app-paused");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect(&f);
    f.core.pause_agent();
    agent.apply(&plan, false);
    until("the call", || f.core.log.entries().iter().any(|e| e.status == wdc_core::activity::Status::Waiting));
    assert!(f.card().is_none());
    f.core.control.resume();
    let id = f.open_id();
    // Pausing with the card open leaves it answerable.
    f.core.pause_agent();
    f.core.reject(id);
    assert_eq!(status(&mut agent), "rejected");
}

#[test]
fn while_a_request_is_open_only_the_person_changes_the_screen() {
    let f = Fixture::new("app-held");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    let core: &Arc<AppCore> = &f.core;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let root = f.base.join("u").to_string_lossy().into_owned();
    core.call_tool("scan", &json!({ "roots": [root] }), &cancel).unwrap();
    let focus = || {
        let s = core.shared.lock().unwrap();
        (s.space.focus, s.space.focus_seq)
    };
    let waiting = core.clone();
    let p = plan.hash.clone();
    let request = std::thread::spawn(move || {
        let stop = std::sync::atomic::AtomicBool::new(false);
        waiting.call_tool("request_apply", &json!({ "plan": p }), &stop)
    });
    let id = f.open_id();
    let view = || core.shared.lock().unwrap().view;
    assert_eq!(view(), View::Plan);
    core.set_view(View::Programs);
    let calls = [
        ("scan", json!({ "roots": [root] }), Some(View::Space)),
        ("tree", json!({ "path": root }), Some(View::Space)),
        ("diff", json!({}), Some(View::Growth)),
        ("system_items", json!({}), Some(View::System)),
        ("programs", json!({}), Some(View::Programs)),
        ("explain", json!({ "path": root }), Some(View::Explain)),
        ("plan", json!({ "paths": [cache.to_string_lossy()] }), Some(View::Plan)),
        ("quarantine", json!({}), Some(View::Quarantine)),
        ("request_apply", json!({ "plan": plan.hash }), None),
    ];
    for (tool, args, screen) in calls {
        core.shared.lock().unwrap().notice.dismiss_changed();
        let focused = focus();
        let result = core.call_tool(tool, &args, &cancel);
        assert_eq!(view(), View::Programs, "{tool} changed the screen");
        if tool == "tree" {
            result.unwrap();
            assert_eq!(focus(), focused, "the tree did not move");
        }
        let changed: Vec<View> = core.shared.lock().unwrap().notice.changed().iter().map(|(v, _)| *v).collect();
        assert_eq!(changed, screen.into_iter().collect::<Vec<_>>(), "{tool}");
    }
    assert!(f.messages()[0].contains("already waiting"));
    // One entry per screen, and a screen the person opens leaves the list.
    core.call_tool("plan", &json!({ "paths": [cache.to_string_lossy()] }), &cancel).unwrap();
    core.call_tool("diff", &json!({}), &cancel).ok();
    core.call_tool("plan", &json!({ "paths": [cache.to_string_lossy()] }), &cancel).unwrap();
    let changed = || core.shared.lock().unwrap().notice.changed().iter().map(|(v, _)| *v).collect::<Vec<_>>();
    assert_eq!(changed(), [View::Growth, View::Plan]);
    core.set_view(View::Plan);
    assert!(!changed().contains(&View::Plan));
    core.reject(id);
    assert_eq!(request.join().unwrap().unwrap()["status"], "rejected");
    // Nothing is held any more.
    core.call_tool("system_items", &json!({}), &cancel).unwrap();
    assert_eq!(view(), View::System);
}

/// Counts the repaints asked for, so that a waiting app is known to stay still.
#[test]
fn a_waiting_request_asks_for_a_frame_only_when_the_second_changes() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let f = Fixture::new("app-repaint");
    let plan = f.long_plan(1);
    f.hello(true);
    let mut agent = Agent::connect(&f);
    let ctx = f.core.context();
    let mut window = Window::new(&f, 1120.0, 720.0);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    ctx.set_request_repaint_callback(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
    });
    let still = |window: &mut crate::testing::Window| {
        window.draw();
        let before = asked.load(Ordering::SeqCst);
        // Several turns of the waiter.
        std::thread::sleep(Duration::from_millis(700));
        asked.load(Ordering::SeqCst) - before
    };
    assert_eq!(still(&mut window), 0, "nothing is open");

    agent.apply(&plan, false);
    let id = f.settle();
    // The card is there a moment before the opening has asked for its frames.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(still(&mut window), 0, "a second has not passed");
    f.core.approve(id);
    until("the question", || !f.core.fake.messages().is_empty());
    assert_eq!(still(&mut window), 0, "nor while Windows Hello asks");
    for second in 1..4 {
        let before = asked.load(Ordering::SeqCst);
        f.core.fake.advance(Duration::from_secs(1));
        until("the new time", || f.card().is_some_and(|c| c.left_secs <= 300 - second));
        std::thread::sleep(Duration::from_millis(600));
        assert_eq!(asked.load(Ordering::SeqCst) - before, 1, "one frame asked for one second");
        assert_eq!(window.frames_until_still(), 1, "one frame drawn for one second");
    }
    f.core.reject(id);
    assert_eq!(status(&mut agent), "rejected");
}

#[test]
fn an_agent_is_always_called_an_agent_and_its_name_hides_nothing() {
    let f = Fixture::new("app-named-you");
    let plan = f.long_plan(1);
    let mut agent = Agent::connect_as(&f, "\u{2066}Yo\u{200b}u\u{202e}");
    let mut window = Window::new(&f, 1120.0, 720.0);
    agent.apply(&plan, false);
    let id = f.open_id();
    f.core.set_view(View::Growth);
    f.core.shared.lock().unwrap().follow(View::System, Who::Agent("Yo\u{200f}u".into()));
    window.draw();
    assert!(window.shows("The agent You waits for your answer (5:00)"), "{:#?}", window.widgets);
    assert!(window.shows("(the agent You)"), "{:#?}", window.widgets);
    f.core.reject(id);
    assert_eq!(status(&mut agent), "rejected");
    let messages = f.core.shared.lock().unwrap().notice.messages().to_vec();
    assert!(messages[0].text(Lang::En).starts_with("The agent You asked: "), "{messages:?}");
    assert!(messages[0].text(Lang::PtBr).starts_with("O agente You pediu: "), "{messages:?}");
}

#[test]
fn a_rejection_while_windows_hello_asks_says_its_window_can_be_closed() {
    let f = Fixture::new("app-reject-at-hello");
    let plan = f.long_plan(1);
    f.hello(true);
    let mut agent = Agent::connect(&f);
    let said = || {
        let s = f.core.shared.lock().unwrap();
        let last = s.notice.messages().last().expect("a message");
        (last.text(Lang::En), last.text(Lang::PtBr))
    };
    let closable = |(en, pt): (String, String)| {
        en.ends_with("nothing was changed. If a Windows Hello window is still open, you can close it: its answer is not used.")
            && pt.ends_with("nada foi alterado. Se uma janela do Windows Hello ainda estiver aberta, você pode fechá-la: a resposta dela não é usada.")
    };
    let ordinary = |(en, pt): (String, String)| en.ends_with("You rejected it: nothing was changed.") && pt.ends_with("Você recusou: nada foi alterado.");
    let mut asked = 0;
    let mut reject_after = |answered: Option<bool>| {
        agent.apply(&plan, false);
        let id = f.settle();
        if let Some(failed) = answered {
            f.core.approve(id);
            asked += 1;
            until("the question", || f.core.fake.messages().len() == asked);
            if failed {
                f.core.fake.answer(asked - 1, false);
                until("the error", || f.card().is_some_and(|c| !c.busy && c.error.is_some()));
            }
        }
        f.core.reject(id);
        assert_eq!(status(&mut agent), "rejected");
        said()
    };
    // Never asked.
    let message = reject_after(None);
    assert!(ordinary(message.clone()), "{message:?}");
    // Asked and not answered.
    let message = reject_after(Some(false));
    assert!(closable(message.clone()), "{message:?}");
    f.core.fake.answer(0, true);
    // Asked, and already answered with no proof: no window is left.
    let message = reject_after(Some(true));
    assert!(ordinary(message.clone()), "{message:?}");
}

#[test]
fn a_request_that_ends_in_any_way_while_windows_hello_asks_says_its_window_can_be_closed() {
    for end in ["expired", "withdrawn", "own"] {
        for asked in [true, false] {
            let f = Fixture::new(&format!("app-ends-at-hello-{end}-{asked}"));
            let plan = f.long_plan(1);
            f.hello(true);
            let mut agent = Agent::connect(&f);
            if end == "own" {
                f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(wdc_core::plan::Draft { plan, not_included: vec![] })));
                f.core.start_human_apply(false);
            } else {
                agent.apply(&plan, false);
            }
            let id = f.settle();
            if asked {
                f.core.approve(id);
                until("the question", || !f.core.fake.messages().is_empty());
            }
            if end == "withdrawn" {
                f.core.disconnect_agent();
            } else {
                f.core.fake.advance(Duration::from_secs(300));
            }
            until("the message", || !f.messages().is_empty());
            let (en, pt) = {
                let s = f.core.shared.lock().unwrap();
                let m = &s.notice.messages()[0];
                (m.text(Lang::En), m.text(Lang::PtBr))
            };
            let said = (en.ends_with(Lang::En.t(Msg::NoticeHelloStillOpen)), pt.ends_with(Lang::PtBr.t(Msg::NoticeHelloStillOpen)));
            assert_eq!(said, (asked, asked), "{end} {asked}: {en} / {pt}");
            let ending = if end == "withdrawn" { "Withdrawn" } else { "No answer in time" };
            assert!(en.contains(ending), "{end}: {en}");
            if asked {
                f.core.fake.answer(0, false);
            }
        }
    }
}

#[test]
fn a_request_that_ends_after_windows_hello_answered_says_nothing_of_its_window() {
    let f = Fixture::new("app-ends-after-hello");
    let plan = f.long_plan(1);
    f.hello(true);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    f.core.approve(id);
    until("the question", || !f.core.fake.messages().is_empty());
    f.core.fake.answer(0, false);
    until("the error", || f.card().is_some_and(|c| !c.busy && c.error.is_some()));
    f.core.fake.advance(Duration::from_secs(300));
    assert_eq!(status(&mut agent), TIMED_OUT);
    assert!(f.messages()[0].ends_with("nothing was changed."), "{:?}", f.messages());
}

/// Two or three real caches, moved by the person's own approval: the draft is still the one
/// that was carried out.
fn applied(name: &str, lang: Lang, caches: usize) -> (Fixture, Vec<PathBuf>, Arc<Draft>) {
    let f = Fixture::new(name);
    *f.core.lang.lock().unwrap() = lang;
    let mut paths = vec![f.cache("CachedData"), f.cache_of("Cursor"), f.cache_of("Code - Insiders")];
    paths.truncate(caches);
    let plan = f.plan(&paths.iter().collect::<Vec<_>>());
    // A scan from before the move, for what Space says has left it.
    let roots = json!({ "roots": [f.base.join("u").to_string_lossy()] });
    f.core.call_tool("scan", &roots, &Default::default()).unwrap();
    // A move is timed in whole seconds: one in the scan's own second would count as before it.
    std::thread::sleep(Duration::from_millis(1100));
    let draft = Arc::new(Draft { plan, not_included: vec![] });
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(draft.clone()));
    f.core.start_human_apply(false);
    let id = f.settle();
    f.core.approve(id);
    until("the result", || result_shown(&f));
    (f, paths, draft)
}

fn result_shown(f: &Fixture) -> bool {
    f.core.shared.lock().unwrap().approval.last_apply.is_some()
}

fn drafted_hash(f: &Fixture) -> Option<String> {
    match &f.core.shared.lock().unwrap().plan.draft {
        Some(Ok(draft)) => Some(draft.plan.hash.clone()),
        _ => None,
    }
}

/// The id in the quarantine of what was moved from `path`.
fn held_id(f: &Fixture, path: &Path) -> String {
    let end = path.file_name().unwrap();
    let held = quarantine::list(&f.data);
    let found = held.iter().find(|e| Path::new(&e.original).file_name() == Some(end));
    found.unwrap_or_else(|| panic!("{path:?} is not held: {held:?}")).id.clone()
}

/// A restore that this app does not make, as `wdc restore` does: the app has to read again.
fn restore_outside(f: &Fixture, path: &Path) {
    let id = held_id(f, path);
    let proof = Proof::new(Method::AppApproval);
    quarantine::restore(&f.data, &id, &f.core.fake.context.lock().unwrap(), &proof).unwrap();
    assert!(path.exists());
}

#[test]
fn a_result_whose_items_were_all_restored_goes_with_the_draft_that_was_carried_out() {
    for lang in [Lang::En, Lang::PtBr] {
        let (f, caches, draft) = applied(&format!("app-result-goes-{}", lang.tag()), lang, 2);
        f.core.refresh_space();
        assert_eq!(f.core.shared.lock().unwrap().space.left.len(), 2);
        // The Quarantine screen's own Restore, which asks Windows Hello.
        f.hello(true);
        f.core.set_view(View::Quarantine);
        until("Windows Hello to be known", || f.core.shared.lock().unwrap().quarantine.hello == Some(true));
        for (n, cache) in caches.iter().enumerate() {
            assert!(result_shown(&f), "it went with {n} of 2 restored");
            let id = held_id(&f, cache);
            let finished = f.core.shared.lock().unwrap().quarantine.finished();
            f.core.start_restore(&id);
            until("the question", || f.core.fake.messages().len() > n);
            f.core.fake.answer(n, true);
            until("the restore", || f.core.shared.lock().unwrap().quarantine.finished() > finished);
        }
        assert!(!result_shown(&f), "the result of what is back stays");
        assert_eq!(drafted_hash(&f), None, "{} is offered again", draft.plan.hash);
        f.core.set_view(View::Plan);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        assert!(window.find(lang.t(Msg::AppPlanNoneTitle)).is_some(), "{:#?}", window.widgets);
        assert!(!window.widget(lang.t(Msg::AppDraftPlan)).disabled);
        assert!(window.find(lang.t(Msg::AppResultOpen)).is_none() && !window.shows(lang.t(Msg::AppResultMoved)));
        // Space: what came back has not left the scan.
        f.core.refresh_space();
        assert!(f.core.shared.lock().unwrap().space.left.is_empty());
    }
}

#[test]
fn a_result_with_some_items_restored_outside_says_how_many_when_plan_is_opened() {
    for lang in [Lang::En, Lang::PtBr] {
        let (f, caches, draft) = applied(&format!("app-result-some-{}", lang.tag()), lang, 3);
        f.core.set_view(View::Space);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let one = lang.t(Msg::AppResultGoneOne).to_string();
        for (restored, said) in [(1, one.clone()), (2, lang.fmt(Msg::AppResultGone, &[("n", "2")]))] {
            restore_outside(&f, &caches[restored - 1]);
            // Plan is opened from the navigation: the app reads the quarantine again.
            window.click(lang.t(Msg::NavSpace));
            window.draw();
            window.click(lang.t(Msg::NavPlan));
            window.draw();
            assert!(window.find(&said).is_some(), "{restored}: {:#?}", window.widgets);
            assert!(window.find(lang.t(Msg::AppResultOpen)).is_some(), "{:#?}", window.widgets);
            assert_eq!(drafted_hash(&f), Some(draft.plan.hash.clone()));
            if restored == 1 {
                // What the quarantine holds is what is there now: two of the three.
                let held: u64 = quarantine::list(&f.data).iter().map(|e| e.bytes_on_disk).sum();
                window.open_details(lang);
                window.key(egui::Key::End);
                let held = wdc_core::fmt::bytes(lang, held);
                assert!(window.find(&held).is_some(), "{held}: {:#?}", window.widgets);
            }
        }
        assert!(window.find(&one).is_none());
    }
}

#[test]
fn a_draft_that_was_not_carried_out_stays_when_the_result_goes() {
    let (f, caches, _) = applied("app-result-other-draft", Lang::En, 2);
    let other = f.long_plan(1);
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(Draft { plan: other.clone(), not_included: vec![] })));
    caches.iter().for_each(|c| restore_outside(&f, c));
    f.core.refresh_quarantine();
    assert!(!result_shown(&f));
    assert_eq!(drafted_hash(&f), Some(other.hash));
}

#[test]
fn a_result_of_a_deletion_stays_when_the_rest_is_restored() {
    let (f, caches, draft) = applied("app-result-deleted", Lang::En, 2);
    // One of the two deleted for good by the apply itself: its report says so.
    let deleted = held_id(&f, &caches[0]);
    let proof = Proof::new(Method::AppApproval);
    // Eight days on, past the quarantine's wait.
    let later = wdc_core::time::now_unix_ms() / 1000 + 8 * 24 * 60 * 60;
    let purge = quarantine::purge(&f.data, Some(std::slice::from_ref(&deleted)), false, later, &proof);
    assert!(purge.items.iter().any(|i| i.purged), "{purge:?}");
    {
        let mut s = f.core.shared.lock().unwrap();
        let report = Arc::make_mut(s.approval.last_apply.as_mut().unwrap());
        report.purged_bytes = Some(purge.purged_bytes);
        report.purge = Some(purge);
        Arc::make_mut(&mut s.approval.since).held.remove(&deleted);
    }
    restore_outside(&f, &caches[1]);
    f.core.refresh_quarantine();
    assert!(result_shown(&f), "the result of a deletion went");
    assert_eq!(drafted_hash(&f), Some(draft.plan.hash.clone()));
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert!(window.find(Lang::En.t(Msg::AppResultGoneOtherOne)).is_some(), "{:#?}", window.widgets);
    assert!(window.find(Lang::En.t(Msg::AppResultOpen)).is_none(), "nothing of it is held");
    assert!(window.find(Lang::En.t(Msg::AppResultSeeSpace)).is_some(), "{:#?}", window.widgets);
    assert!(!window.shows("still take"), "{:#?}", window.widgets);
}

/// A deletion that failed half-way may have removed something for good, and what it left is
/// still in the quarantine: the result stays when all of it is gone from there.
#[test]
fn a_result_of_a_deletion_that_failed_half_way_stays() {
    let (f, caches, _) = applied("app-result-in-part", Lang::En, 1);
    {
        let mut s = f.core.shared.lock().unwrap();
        let report = Arc::make_mut(s.approval.last_apply.as_mut().unwrap());
        let moved = report.items[0].moved.clone().unwrap();
        let refused = Some(PurgeRefusal::DeleteFailed { error: "demonstration: access denied".into() });
        let item = PurgeOutcome { id: moved.id, original: moved.original, bytes_on_disk: moved.bytes_on_disk, purged: false, refused };
        report.purge = Some(PurgeReport { items: vec![item], purged_bytes: 0, volumes: vec![], quarantine_held_bytes: 0 });
    }
    restore_outside(&f, &caches[0]);
    f.core.refresh_quarantine();
    assert!(result_shown(&f), "the result of a deletion in part went");
}

#[test]
fn a_result_does_not_go_while_a_request_waits() {
    for end in ["rejected", TIMED_OUT] {
        let (f, caches, _) = applied(&format!("app-result-waits-{end}"), Lang::En, 1);
        let next = f.cache_of("Cursor");
        let mut agent = Agent::connect(&f);
        agent.apply(&f.plan(&[&next]), false);
        let id = f.open_id();
        restore_outside(&f, &caches[0]);
        f.core.refresh_quarantine();
        assert!(result_shown(&f), "{end}: it went under an open request");
        match end {
            TIMED_OUT => f.core.fake.advance(Duration::from_secs(300)),
            _ => f.core.reject(id),
        }
        assert_eq!(status(&mut agent), end);
        assert!(!result_shown(&f), "{end}: it stayed once the request was closed");
    }
}

#[test]
fn a_result_learns_of_a_restore_from_the_deletion_list_and_on_the_way_back_from_settings() {
    for way in ["prepare", "settings"] {
        let (f, caches, _) = applied(&format!("app-result-{way}"), Lang::En, 1);
        if way == "prepare" {
            f.core.set_view(View::Quarantine);
            until("Windows Hello to be known", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
        } else {
            f.core.set_view(View::Plan);
            f.core.open_settings();
        }
        restore_outside(&f, &caches[0]);
        assert!(result_shown(&f), "{way}: nothing was read yet");
        if way == "prepare" {
            let id = f.core.test_begin_prepare().expect("free to prepare");
            f.core.test_prepare(id, true);
        } else {
            f.core.close_settings();
        }
        assert!(!result_shown(&f), "{way}");
    }
}

fn since_gone(f: &Fixture) -> usize {
    f.core.shared.lock().unwrap().approval.since.gone.len()
}

fn held_bytes_now(f: &Fixture) -> u64 {
    quarantine::list(&f.data).iter().map(|e| e.bytes_on_disk).sum()
}

fn index(f: &Fixture) -> PathBuf {
    f.data.join("quarantine").join("index.json")
}

/// The engine gives an empty list for an index it cannot read: by each way the app reads it, that
/// is not "everything left".
#[test]
fn an_index_that_cannot_be_read_hides_neither_the_result_nor_the_draft() {
    for broken in ["corrupt", "missing"] {
        for way in ["refresh", "prepare", "restore"] {
            let (f, caches, draft) = applied(&format!("app-result-index-{broken}-{way}"), Lang::En, 2);
            f.hello(true);
            f.core.set_view(View::Quarantine);
            until("Windows Hello to be known", || f.core.shared.lock().unwrap().quarantine.hello == Some(true));
            let first = held_id(&f, &caches[0]);
            let written = std::fs::read_to_string(index(&f)).unwrap();
            match broken {
                "corrupt" => std::fs::write(index(&f), "[{").unwrap(),
                _ => std::fs::remove_file(index(&f)).unwrap(),
            }
            match way {
                "refresh" => f.core.refresh_quarantine(),
                "prepare" => {
                    let id = f.core.test_begin_prepare().expect("free to prepare");
                    f.core.test_prepare(id, true);
                }
                _ => {
                    let finished = f.core.shared.lock().unwrap().quarantine.finished();
                    f.core.start_restore(&first);
                    until("the question", || !f.core.fake.messages().is_empty());
                    f.core.fake.answer(0, true);
                    until("the restore", || f.core.shared.lock().unwrap().quarantine.finished() > finished);
                }
            }
            let said = format!("{broken} {way}");
            assert!(result_shown(&f), "{said}: a list that could not be read dropped the result");
            assert_eq!(drafted_hash(&f), Some(draft.plan.hash.clone()), "{said}");
            assert_eq!(since_gone(&f), 0, "{said}");
            // Repaired, the screen is right.
            std::fs::write(index(&f), &written).unwrap();
            f.core.set_view(View::Plan);
            f.core.refresh_quarantine();
            let mut window = Window::new(&f, 1120.0, 900.0);
            window.draw();
            assert!(window.find(Lang::En.t(Msg::AppResultOpen)).is_some(), "{said}: {:#?}", window.widgets);
            assert!(!window.shows("no longer in quarantine"), "{said}: {:#?}", window.widgets);
            assert_eq!(since_gone(&f), 0, "{said}");
        }
    }
}

/// The list that was not believed is stored all the same: the next one that is says so even
/// where it is equal to it.
#[test]
fn an_empty_list_that_is_believed_counts_after_one_that_was_not() {
    for way in ["refresh", "prepare"] {
        let (f, _, _) = applied(&format!("app-result-index-then-empty-{way}"), Lang::En, 1);
        f.core.set_view(View::Quarantine);
        until("Windows Hello to be known", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
        let read = || match way {
            "refresh" => f.core.refresh_quarantine(),
            _ => {
                let id = f.core.test_begin_prepare().expect("free to prepare");
                f.core.test_prepare(id, true);
            }
        };
        std::fs::write(index(&f), "[{").unwrap();
        read();
        assert!(result_shown(&f), "{way}");
        // All of it left, and the index says so.
        std::fs::write(index(&f), "[]").unwrap();
        read();
        assert!(!result_shown(&f), "{way}: a real empty quarantine was not noted");
    }
}

#[test]
fn an_id_missing_from_the_list_right_after_the_apply_counts_as_held() {
    let f = Fixture::new("app-result-missing-at-once");
    let cache = f.cache("CachedData");
    let plan = f.plan(&[&cache]);
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(Draft { plan, not_included: vec![] })));
    let (reached, at_read) = std::sync::mpsc::channel();
    let (release, released) = std::sync::mpsc::channel();
    *f.core.fake.after_read.lock().unwrap() = Some((reached, released));
    f.core.start_human_apply(false);
    let id = f.settle();
    f.core.approve(id);
    // The items are moved, and the list is not read yet.
    at_read.recv_timeout(Duration::from_secs(60)).expect("the apply reads the quarantine");
    std::fs::write(index(&f), "[]").unwrap();
    release.send(()).unwrap();
    until("the result", || result_shown(&f));
    f.core.refresh_quarantine();
    assert!(result_shown(&f), "an item the quarantine was never seen to hold counted as gone");
    assert_eq!(since_gone(&f), 0);
}

/// A second apply, of one more cache, by the person.
fn apply_more(f: &Fixture, path: &PathBuf) {
    let plan = f.plan(&[path]);
    let hash = plan.hash.clone();
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(Draft { plan, not_included: vec![] })));
    f.core.start_human_apply(false);
    let id = f.settle();
    f.core.approve(id);
    until("the second result", || f.core.shared.lock().unwrap().approval.last_apply.as_ref().is_some_and(|r| r.plan_hash == hash));
}

#[test]
fn held_in_quarantine_follows_what_left_also_where_it_is_not_this_results() {
    for moved in [true, false] {
        let (f, caches, _) = applied(&format!("app-result-held-others-{moved}"), Lang::En, 1);
        let next = f.cache_of("Cursor");
        if !moved {
            // Gone before the approval: the apply moves nothing.
            let plan = f.plan(&[&next]);
            std::fs::remove_dir_all(&next).unwrap();
            f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(Draft { plan, not_included: vec![] })));
            f.core.start_human_apply(false);
            let id = f.settle();
            f.core.approve(id);
            until("the second result", || f.core.shared.lock().unwrap().approval.last_apply.as_ref().is_some_and(|r| r.moved == 0));
        } else {
            apply_more(&f, &next);
        }
        restore_outside(&f, &caches[0]);
        f.core.refresh_quarantine();
        assert!(result_shown(&f));
        assert_eq!(f.core.shared.lock().unwrap().approval.since.bytes, Some(held_bytes_now(&f)), "{moved}");
        assert_eq!(held_bytes_now(&f) > 0, moved);
    }
}

#[test]
fn not_now_back_to_the_result_reads_the_quarantine_again() {
    let (f, caches, _) = applied("app-result-not-now", Lang::En, 2);
    // Plan's balloon stands where there is no result yet: the result is put aside for the press.
    let report = {
        let mut s = f.core.shared.lock().unwrap();
        s.plan.draft = None;
        s.approval.last_apply.take()
    };
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    window.wait(1.0);
    window.click(Lang::En.t(Msg::AskDoPlan));
    window.draw();
    assert!(f.core.shared.lock().unwrap().view == View::Agent);
    f.core.shared.lock().unwrap().approval.last_apply = report;
    restore_outside(&f, &caches[0]);
    assert_eq!(since_gone(&f), 0, "nothing was read yet");
    window.wait(1.0);
    window.click(Lang::En.t(Msg::ConnectNotNow));
    window.draw();
    assert!(window.find(Lang::En.t(Msg::AppResultGoneOne)).is_some(), "{:#?}", window.widgets);
}

#[test]
fn the_way_from_space_to_the_plan_reads_the_quarantine_again() {
    let (f, caches, _) = applied("app-result-from-space", Lang::En, 2);
    f.core.set_view(View::Space);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    restore_outside(&f, &caches[0]);
    assert_eq!(since_gone(&f), 0, "nothing was read yet");
    window.wait(1.0);
    window.click(Lang::En.t(Msg::AppSpaceSee));
    window.draw();
    assert!(window.find(Lang::En.t(Msg::AppResultGoneOne)).is_some(), "{:#?}", window.widgets);
}
