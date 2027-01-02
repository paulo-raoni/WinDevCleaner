//! The request and the confirmation: the numbers the card states, the windows that are small,
//! the presses that do not count, and the text that comes from outside.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Key};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Draft, NotIncluded, Plan, PlanItem};
use wdc_core::quarantine::{self, Entry};
use wdc_core::rules::Class;
use wdc_testkit::guard_assert;

use crate::core::notice::{Asked, Who, Why};
use crate::core::View;
use crate::ui::item_words;
use crate::testing::{until, Agent, Fixture, Widget, Window, MENU_ENTRY};

const APPROVE: &str = "Approve";

fn size(lang: Lang, b: u64) -> String {
    wdc_core::fmt::bytes(lang, b)
}

fn unseen(f: &Fixture) -> usize {
    f.card().expect("a request").seen.unseen()
}

fn saved(f: &Fixture, items: Vec<PlanItem>) -> Plan {
    let plan = Plan::new(items, wdc_core::time::now_unix_ms() / 1000);
    plan.save_in(&f.data).unwrap();
    plan
}

/// Changes the items of the open request's card.
fn change_items(f: &Fixture, change: impl FnOnce(&mut Vec<PlanItem>)) {
    let mut s = f.core.shared.lock().unwrap();
    let card = s.approval.approval.as_mut().unwrap();
    let mut items = card.plan.items.clone();
    change(&mut items);
    card.ask(Arc::new(Plan::new(items, 0)), card.purge_now);
}

fn request(name: &str, items: usize, purge_now: bool) -> (Fixture, Agent) {
    let f = Fixture::new(name);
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

fn page_to_the_end(f: &Fixture, window: &mut Window) {
    for _ in 0..400 {
        if unseen(f) == 0 {
            return;
        }
        window.key(Key::PageDown);
    }
}

fn texts(window: &Window) -> Vec<String> {
    window.widgets.iter().map(|w| w.text.clone()).collect()
}

#[test]
fn the_request_counts_only_what_apply_can_act_on_and_the_engine_agrees() {
    for (purge_now, lang) in [(false, Lang::En), (true, Lang::En), (false, Lang::PtBr), (true, Lang::PtBr)] {
        let f = Fixture::new(&format!("review-actable-{purge_now}-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        f.hello(true);
        let (one, two) = (f.cache("CachedData"), f.cache("GPUCache"));
        let mut items = f.plan(&[&one, &two]).items;
        items[1].rule_id = "demo-unknown-rule".into();
        let known = items[0].clone();
        let plan = saved(&f, items);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, purge_now);
        let id = f.open_id();
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        // The title has the size of what will move, and of nothing else.
        let msg = if purge_now { Msg::AppHeadDelete } else { Msg::AppHeadMove };
        let title = lang.fmt(msg, &[("size", &size(lang, known.bytes_on_disk))]);
        let said = format!("{purge_now} {lang:?}: {:#?}", texts(&window));
        guard_assert!("act-actable", window.find(&title).is_some(), "the title counts what will not move: {said}");
        assert!(window.shows(lang.t(Msg::AppPlanStayOne)), "{said}");
        // The row that nothing knows stands open and says that it is not touched.
        assert!(window.shows(lang.t(Msg::ItemLineUnknown)), "{said}");
        assert!(window.shows(&lang.fmt(Msg::AppRuleUnknown, &[("rule", "demo-unknown-rule")])), "{said}");
        // Rules that only report, or send to the app's own setting, are not acted on either.
        for rule in ["nvidia-ota-artifacts", "vscode-installed-extension"] {
            let action = wdc_core::rules::RuleSet::built_in().rules.iter().find(|r| r.id == rule).expect(rule).action;
            assert_ne!(action, wdc_core::rules::Action::Quarantine, "{rule}");
            assert!(!crate::core::act::acts_on(rule), "{rule}");
        }
        window.click(lang.t(Msg::AppDetails));
        window.draw();
        let said = format!("{purge_now} {lang:?}: {:#?}", texts(&window));
        let caches = format!("{}: {}.", lang.t(Msg::AppCardLeaves), lang.t(Msg::AppCountCachesOne));
        assert!(window.shows(&caches), "{said}");
        assert!(window.shows(lang.t(Msg::AppNotTouchedOne)), "{said}");
        let hash = plan.short_hash();
        let msg = if purge_now { Msg::AppActDeleteOne } else { Msg::AppActMoveOne };
        let act = lang.fmt(msg, &[("n", "1"), ("size", &size(lang, known.bytes_on_disk)), ("hash", hash)]);
        assert!(window.shows(&lang.fmt(Msg::AppHelloWillShow, &[("act", &act)])), "{said}");

        page_to_the_end(&f, &mut window);
        f.core.fake.advance(Duration::from_millis(500));
        window.draw();
        window.click(lang.t(if purge_now { Msg::AppDeleteHello } else { Msg::AppApproveHello }));
        until("the question", || !f.core.fake.messages().is_empty());
        assert_eq!(f.core.fake.messages(), [act]);
        f.core.fake.answer(0, true);
        let result = agent.result().expect("approved");
        assert_eq!((result["moved"].as_u64(), result["skipped"].as_u64()), (Some(1), Some(1)), "{id}");
        assert_eq!(result["moved_bytes"].as_u64(), Some(known.bytes_on_disk));
        assert_eq!(result["purged_bytes"].as_u64(), purge_now.then_some(known.bytes_on_disk));
        assert!(!one.exists() && two.exists());
    }
}

#[test]
fn a_plan_with_nothing_this_version_can_move_or_nothing_at_all_can_only_be_rejected() {
    for lang in [Lang::En, Lang::PtBr] {
        for (empty, purge_now) in [(false, false), (false, true), (true, false), (true, true)] {
            let f = Fixture::new(&format!("review-nothing-{empty}-{purge_now}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let mut items = f.long_plan(2).items;
            items.iter_mut().for_each(|i| i.rule_id = "demo-unknown-rule".into());
            if empty {
                items.clear();
            }
            let plan = saved(&f, items);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, purge_now);
            f.settle();
            let mut window = Window::new(&f, 1120.0, 720.0);
            window.draw();
            let (title, why) = if empty { (Msg::AppTitleEmpty, Msg::AppApproveEmpty) } else { (Msg::AppTitleNothing, Msg::AppApproveNothing) };
            let said = format!("{empty} {purge_now} {lang:?}: {:#?}", texts(&window));
            assert!(window.find(lang.t(title)).is_some(), "{said}");
            assert!(window.find(lang.t(why)).is_some(), "{said}");
            let approve = window.widget(lang.t(Msg::AppApproveClick));
            assert!(approve.disabled, "{said}");
            window.click_at(approve.rect.center());
            assert!(f.card().is_some_and(|c| !c.busy), "{said}");
            window.click(lang.t(Msg::AppReject));
            assert_eq!(agent.result().expect("a result")["status"], "rejected");
        }
    }
}

#[test]
fn the_centre_of_the_ring_is_the_titles_figure_and_the_line_says_what_deleting_frees() {
    let (f, agent) = request("review-ring-centre", 2, true);
    change_items(&f, |items| items.iter_mut().for_each(|i| i.expected_freed_bytes = 100_000));
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let figure = size(Lang::En, 2_000_000);
    let named = format!("{figure} {}.", Lang::En.t(Msg::AppRingToDelete));
    assert!(window.widgets.iter().any(|w| w.role == egui::accesskit::Role::Image && w.text.starts_with(&named)), "{named}: {:#?}", texts(&window));
    assert!(window.find(&Lang::En.fmt(Msg::AppHeadDelete, &[("size", &figure)])).is_some(), "the title: {:#?}", texts(&window));
    let less = Lang::En.fmt(Msg::ItemFreesUpTo, &[("bytes", &size(Lang::En, 200_000))]);
    let line = format!("{}. {less}", Lang::En.t(Msg::AppUndoNone));
    assert!(window.find(&line).is_some(), "{line}: {:#?}", texts(&window));
    // The ring's centre and the one row, whose size it is.
    assert_eq!(window.painted.iter().filter(|p| p.text == figure).count(), 2, "{:#?}", texts(&window));
    // Under the figure, what the name says.
    assert!(window.painted.iter().any(|p| p.text == Lang::En.t(Msg::AppRingToDelete)), "{:#?}", texts(&window));
    assert!(!window.widgets.iter().any(|w| w.text.starts_with(&format!("{figure} {}", Lang::En.t(Msg::AppRingLeaves)))));
    end(f, agent);
}

#[test]
fn the_ring_says_to_delete_only_where_the_header_says_frees_up_to() {
    for lang in [Lang::En, Lang::PtBr] {
        for less in [false, true] {
            let f = Fixture::new(&format!("review-ring-under-{less}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let plan = f.long_plan(2);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, true);
            f.open_id();
            if less {
                change_items(&f, |items| items.iter_mut().for_each(|i| i.expected_freed_bytes = 100_000));
            }
            let mut window = Window::new(&f, 1120.0, 720.0);
            window.draw();
            let said = format!("{less} {lang:?}: {:#?}", texts(&window));
            let header = lang.fmt(Msg::ItemFreesUpTo, &[("bytes", &size(lang, 200_000))]);
            assert_eq!(window.painted.iter().any(|p| p.text.contains(&header)), less, "{said}");
            let (under, other) = if less { (Msg::AppRingToDelete, Msg::AppRingLeaves) } else { (Msg::AppRingLeaves, Msg::AppRingToDelete) };
            assert!(window.painted.iter().any(|p| p.text == lang.t(under)), "{said}");
            assert!(!window.painted.iter().any(|p| p.text == lang.t(other)), "{said}");
            let named = format!("{} {}.", size(lang, 2_000_000), lang.t(under));
            assert!(window.widgets.iter().any(|w| w.role == egui::accesskit::Role::Image && w.text.starts_with(&named)), "{named}: {said}");
            end(f, agent);
        }
    }
}

/// The height, width 320, of the list of a request under three notices.
#[test]
fn in_the_smallest_window_with_three_notices_the_list_is_read_to_its_end() {
    for lang in [Lang::En, Lang::PtBr] {
        for purge_now in [false, true] {
            let f = Fixture::new(&format!("review-tiny-{purge_now}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            f.hello(true);
            let plan = f.long_plan(12);
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, purge_now);
            f.open_id();
            {
                let mut s = f.core.shared.lock().unwrap();
                s.notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
                s.follow(View::Growth, Who::You);
                let scan = crate::core::ScanProgress {
                    by: crate::core::ScanBy::Human,
                    target: "demo".into(),
                    progress: wdc_core::scan::Progress { dirs: 1, files: 1, bytes_on_disk: 1, current: "demo".into() },
                };
                s.space.scanning = Some(scan);
            }
            let mut window = Window::new(&f, 320.0, 200.0);
            for _ in 0..6 {
                window.frame(Vec::new());
            }
            let visible = window.app.request_visible();
            assert!(visible.height() >= 59.5, "{purge_now} {lang:?}: {visible:?}");
            assert!(window.app.list_height() <= visible.height() + 0.5, "{purge_now} {lang:?}: the list runs past what shows");
            for _ in 0..600 {
                if unseen(&f) == 0 {
                    break;
                }
                window.frame(vec![key(Key::PageDown, true)]);
                window.frame(vec![key(Key::PageDown, false)]);
                window.frame(Vec::new());
            }
            assert_eq!(unseen(&f), 0, "{purge_now} {lang:?}");
            end(f, agent);
        }
    }
}

fn key(key: Key, pressed: bool) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }
}

#[test]
fn a_page_moves_by_less_than_what_shows() {
    for height in [200.0, 240.0, 400.0, 720.0] {
        let f = Fixture::new(&format!("review-page-{height}"));
        let mut agent = Agent::connect(&f);
        // Thirty rows: a rule's each, then items of no known rule, which are never grouped.
        let mut items = f.long_plan(30).items;
        items.iter_mut().zip(crate::testing::MOVING).for_each(|(i, rule)| i.rule_id = rule.into());
        items.iter_mut().skip(crate::testing::MOVING.len()).for_each(|i| i.rule_id = "demo-unknown-rule".into());
        agent.apply(&saved(&f, items), false);
        f.open_id();
        let mut window = Window::new(&f, 320.0, height);
        window.draw();
        for _ in 0..3 {
            let top = |w: &Window| w.rows()[10].rect.top();
            let (before, shown) = (top(&window), window.app.request_visible().height());
            window.key(Key::PageDown);
            let moved = before - top(&window);
            assert!(moved > 0.0 && moved < shown, "{height}: {moved} of {shown}");
        }
        end(f, agent);
    }
}

#[test]
fn every_item_left_out_is_listed_and_the_card_counts_the_same() {
    let (f, agent) = request("review-left-out", 1, false);
    {
        let mut s = f.core.shared.lock().unwrap();
        let card = s.approval.approval.as_mut().unwrap();
        let left_out = (0..60)
            .map(|i| NotIncluded { path: format!(r"C:\left\{i:02}"), rule_id: None, why_not: vec![wdc_core::explain::WhyNot::NoRule] })
            .collect();
        card.snapshot = Arc::new(crate::core::Snapshot { left_out, scanned: None, held: 0 });
    }
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    // How many stay is said without opening anything.
    assert!(window.find(&Lang::En.fmt(Msg::AppPlanStay, &[("n", "60")])).is_some(), "{:#?}", texts(&window));
    window.open_details(Lang::En);
    window.open_group(Lang::En);
    assert!(window.shows(&Lang::En.fmt(Msg::AppLeftOutCount, &[("n", "60")])));
    let listed = window.widgets.iter().filter(|w| w.text.starts_with(r"C:\left\")).count();
    assert_eq!(listed, 60);
    end(f, agent);
}

/// The rows of what was left out are in "Details": opening them sees none of the items for the
/// person, and answers nothing.
#[test]
fn opening_what_was_left_out_changes_nothing_of_what_is_seen_or_answered() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let (f, agent) = request(&format!("review-left-seen-{width}"), 12, true);
        {
            let mut s = f.core.shared.lock().unwrap();
            let card = s.approval.approval.as_mut().unwrap();
            let left_out = (0..60)
                .map(|i| NotIncluded { path: format!(r"C:\left\{i:02}"), rule_id: None, why_not: vec![wdc_core::explain::WhyNot::NoRule] })
                .collect();
            card.snapshot = Arc::new(crate::core::Snapshot { left_out, scanned: None, held: 0 });
        }
        let mut window = Window::new(&f, width, height);
        window.draw();
        window.open_details(Lang::En);
        let answers = |window: &Window| {
            let named = |name: &str| window.widgets.iter().find(|w| w.text == name).map(|w| w.disabled);
            (named("Reject"), named("Delete for good"), named("Approve and delete"))
        };
        let before = (unseen(&f), answers(&window));
        window.open_group(Lang::En);
        window.key(Key::End);
        assert_eq!(window.widgets.iter().filter(|w| w.text.starts_with(r"C:\left\")).count(), 60);
        assert_eq!((unseen(&f), answers(&window)), before, "{width}: {:#?}", texts(&window));
        end(f, agent);
    }
}

#[test]
fn the_undo_card_of_a_deletion_stays_true_when_one_fails() {
    let (f, agent) = request("review-undo", 2, true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert!(window.find(Lang::En.t(Msg::AppUndoNone)).is_some(), "{:#?}", texts(&window));
    window.open_details(Lang::En);
    assert!(window.shows("What is deleted cannot be restored."), "{:#?}", texts(&window));
    end(f, agent);
}

/// A line break, a direction override and an invisible space.
const HOSTILE: &str = "C:\\demo\\a\nb\u{202e}c\u{200b}d";

fn obeys_nothing(window: &Window, said: &str) {
    let bad = |c: char| matches!(c, '\n' | '\u{202e}' | '\u{200b}');
    // Only the text of a path or a rule may hold the hostile pieces.
    let found: Vec<&Widget> = window.widgets.iter().filter(|w| w.text.contains("demo\\a")).collect();
    assert!(!found.is_empty(), "{said}: {:#?}", texts(window));
    assert!(found.iter().all(|w| !w.text.contains(bad) && w.text.contains("U+202E") && w.text.contains("U+000A")), "{said}: {found:?}");
}

fn entry(path: &str) -> Entry {
    Entry {
        id: "demo-1".into(),
        plan_hash: "0".repeat(64),
        original: path.into(),
        stored: path.into(),
        file_id: "1".into(),
        is_dir: true,
        rule_id: path.into(),
        class: Class::RegenerableCache,
        bytes_on_disk: 1,
        expected_freed_bytes: 1,
        moved_at: 0,
        explained: true,
    }
}

#[test]
fn a_path_or_rule_from_outside_is_shown_and_never_obeyed() {
    // The card: the items and what was left out.
    let (f, agent) = request("review-hostile-card", 1, false);
    change_items(&f, |items| {
        items[0].path = HOSTILE.into();
        items[0].rule_id = HOSTILE.into();
    });
    {
        let mut s = f.core.shared.lock().unwrap();
        let left = NotIncluded { path: HOSTILE.into(), rule_id: None, why_not: vec![wdc_core::explain::WhyNot::NoRule] };
        s.approval.approval.as_mut().unwrap().snapshot = Arc::new(crate::core::Snapshot { left_out: vec![left], scanned: None, held: 0 });
    }
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    obeys_nothing(&window, "card");
    // The rule's id and the path are in what opens.
    let row = window.widgets.iter().find(|w| w.text.starts_with(Lang::En.t(Msg::ItemNameUnknown))).expect("the row").text.clone();
    window.click(&row);
    window.draw();
    obeys_nothing(&window, "card, open");
    let rule = Lang::En.fmt(Msg::AppRuleUnknown, &[("rule", "")]);
    assert!(window.widgets.iter().any(|w| w.text.starts_with(&rule) && w.text.contains("U+202E")), "{:#?}", texts(&window));
    end(f, agent);

    // The drafted plan.
    let f = Fixture::new("review-hostile-plan");
    let mut items = f.long_plan(1).items;
    items[0].path = HOSTILE.into();
    items[0].rule_id = HOSTILE.into();
    let left = NotIncluded { path: HOSTILE.into(), rule_id: None, why_not: vec![] };
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(Draft { plan: Plan::new(items, 0), not_included: vec![left] })));
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    obeys_nothing(&window, "plan");

    // The result.
    let skipped = wdc_core::apply::ItemOutcome {
        path: HOSTILE.into(),
        rule_id: "demo".into(),
        expected_freed_bytes: 0,
        moved: None,
        skipped: Some(wdc_core::apply::Skip::NoLongerMatches { final_path: HOSTILE.into() }),
    };
    let report = wdc_core::apply::ApplyReport {
        plan_hash: String::new(),
        items: vec![skipped],
        moved: 0,
        skipped: 1,
        moved_bytes: 0,
        skipped_bytes: 0,
        purged_bytes: None,
        expected_freed_bytes: 0,
        volumes: vec![],
        purge: None,
        quarantine_held_bytes: 0,
        proof: wdc_core::presence::Proof::new(wdc_core::presence::Method::AppApproval),
    };
    {
        let mut s = f.core.shared.lock().unwrap();
        s.plan.draft = None;
        s.approval.last_apply = Some(Arc::new(report));
    }
    window.draw();
    obeys_nothing(&window, "result");

    // The quarantine and its confirmation.
    let f = Fixture::new("review-hostile-held");
    quarantine::record(&f.data, &[entry(HOSTILE)]).unwrap();
    f.core.set_view(View::Quarantine);
    until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
    f.core.refresh_quarantine();
    until("the list", || !f.core.shared.lock().unwrap().quarantine.listing().items.is_empty());
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    // The path and the rule's id are in what the row opens.
    let row = window.widgets.iter().find(|w| w.text.starts_with(Lang::En.t(Msg::ItemNameUnknown))).expect("the row").text.clone();
    window.click(&row);
    window.draw();
    obeys_nothing(&window, "quarantine");
    f.core.fake.advance(Duration::from_secs(1));
    f.core.start_delete(false);
    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
    window.draw();
    obeys_nothing(&window, "confirmation");
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum By {
    Mouse,
    Touch,
    Enter,
    Space,
}

/// Presses, or releases, at `at` or on what has the focus.
fn press(window: &mut Window, by: By, at: egui::Pos2, pressed: bool) {
    let button = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    match by {
        By::Mouse => window.pointer(at, pressed),
        By::Touch => {
            let phase = if pressed { egui::TouchPhase::Start } else { egui::TouchPhase::End };
            let touch = egui::Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos: at, force: None };
            let mut events = vec![touch, egui::Event::PointerMoved(at), button];
            if !pressed {
                events.push(egui::Event::PointerGone);
            }
            window.frame(events);
        }
        By::Enter => {
            window.frame(vec![key(Key::Enter, pressed)]);
        }
        By::Space => {
            window.frame(vec![key(Key::Space, pressed)]);
        }
    }
}

/// A press that begins while a click does not count yet, held until after. A held key repeats.
pub(crate) fn hold_over_the_wait(f: &Fixture, window: &mut Window, by: By, at: egui::Pos2) {
    press(window, by, at, true);
    window.frame(Vec::new());
    f.core.fake.advance(Duration::from_millis(500));
    window.frame(Vec::new());
    if matches!(by, By::Enter | By::Space) {
        press(window, by, at, true);
    }
    press(window, by, at, false);
    window.frame(Vec::new());
}

#[test]
fn a_press_that_began_before_a_click_counts_does_not_count_when_released_after() {
    for by in [By::Mouse, By::Touch, By::Enter, By::Space] {
        let (f, mut agent) = request(&format!("review-press-{by:?}"), 1, false);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let at = window.widget(APPROVE).rect.center();
        if matches!(by, By::Enter | By::Space) {
            window.tab_to(at);
        }
        hold_over_the_wait(&f, &mut window, by, at);
        guard_assert!("answer-press", f.card().is_some_and(|c| !c.busy), "{by:?}: a press that began early approved");
        // A press that begins now counts.
        press(&mut window, by, at, true);
        press(&mut window, by, at, false);
        assert_eq!(agent.result().expect("approved")["status"], "approved", "{by:?}");
    }
}

#[test]
fn rows_under_an_open_menu_are_not_seen() {
    let (f, agent) = request("review-popup", 1, false);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.focused = false;
    window.draw();
    window.open_menu();
    window.draw();
    window.focused = true;
    window.draw();
    assert!(window.find(MENU_ENTRY).is_some(), "the menu is open");
    assert_eq!(unseen(&f), 1);
    window.key(Key::Escape);
    assert!(window.find(MENU_ENTRY).is_none());
    assert_eq!(unseen(&f), 0);
    end(f, agent);
}

/// The title and the key line stand between the strip and the list of a small window, so that
/// the strip's tooltips do not reach the list. What lies under one still does not count.
#[test]
fn rows_under_a_tooltip_of_the_strip_are_not_seen() {
    let (f, agent) = request("review-tooltip", 12, false);
    let mut window = Window::new(&f, 427.0, 267.0);
    window.focused = false;
    window.draw();
    let button = window.hover("Pause agent");
    for _ in 0..15 {
        window.key(Key::ArrowDown);
    }
    let tip = window.tooltip(&button);
    let list = window.app.request_visible();
    assert!(!tip.intersects(list), "{tip:?} over {list:?}");
    window.focused = true;
    window.draw();
    let ctx = f.core.context();
    assert!(!crate::ui::uncovered(&ctx, tip), "what lies under the tooltip counts as shown");
    assert!(crate::ui::uncovered(&ctx, window.app.request_visible()));
    window.key(Key::Home);
    page_to_the_end(&f, &mut window);
    assert_eq!(unseen(&f), 0, "a tooltip that lies beside the list holds back none of it");
    end(f, agent);
}

#[test]
fn sums_of_sizes_stop_at_the_largest_number() {
    for purge_now in [false, true] {
        let (f, agent) = request(&format!("review-huge-{purge_now}"), 3, purge_now);
        change_items(&f, |items| {
            for i in items {
                i.bytes_on_disk = u64::MAX;
                i.expected_freed_bytes = u64::MAX;
            }
        });
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        assert!(window.shows(&size(Lang::En, u64::MAX)), "{:#?}", texts(&window));
        end(f, agent);
    }
    // The Plan screen, over a draft of such a plan.
    let f = Fixture::new("review-huge-draft");
    let mut items = f.long_plan(3).items;
    items.iter_mut().for_each(|i| (i.bytes_on_disk, i.expected_freed_bytes) = (u64::MAX, u64::MAX));
    let draft = Draft { plan: Plan::new(items, 0), not_included: vec![] };
    f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let title = Lang::En.fmt(Msg::AppPlanCanFree, &[("size", &size(Lang::En, u64::MAX))]);
    assert!(window.find(&title).is_some(), "{:#?}", texts(&window));
    let f = Fixture::new("review-huge-held");
    let huge = |id: &str| Entry { id: id.into(), bytes_on_disk: u64::MAX, ..entry(r"C:\demo") };
    quarantine::record(&f.data, &[huge("demo-1"), huge("demo-2")]).unwrap();
    f.core.set_view(View::Quarantine);
    until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
    f.core.refresh_quarantine();
    until("the list", || !f.core.shared.lock().unwrap().quarantine.listing().items.is_empty());
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.start_delete(false);
    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
    window.draw();
    assert!(window.shows(&size(Lang::En, u64::MAX)), "{:#?}", texts(&window));
}

/// Rows that stick out of the list by a point, at each of its edges, are not seen.
#[test]
fn a_row_across_an_edge_of_the_list_is_not_seen() {
    let across = |visible: egui::Rect| {
        let row = |top: f32| egui::Rect::from_min_size(egui::pos2(visible.left(), top), egui::vec2(10.0, 10.0));
        for top in [visible.top() - 1.0, visible.bottom() - 9.0] {
            let mut seen = crate::core::Seen::new([1]);
            seen.report(0, 0, row(top), visible);
            assert_eq!(seen.unseen(), 1);
        }
    };
    let f = Fixture::new("review-edges");
    let mut agent = Agent::connect(&f);
    agent.apply(&f.mixed_plan(12), false);
    f.open_id();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let under = window.widget(Lang::En.t(Msg::AppLineMove)).rect;
    let count = Lang::En.fmt(Msg::AppSignOfItems, &[("n", &unseen(&f).to_string()), ("m", "12")]);
    let sign = window.widget(&format!("{count} {}", Lang::En.t(Msg::AppSignMoveWaits))).rect;
    let visible = window.app.request_visible();
    // The header ends 24 points under its last line; the sign's words are 4 points under its top.
    assert!(visible.top() >= under.bottom() + 23.5, "{visible:?} {under:?}");
    assert!(visible.bottom() <= sign.top() - 3.5, "{visible:?} {sign:?}");
    across(visible);
    page_to_the_end(&f, &mut window);
    let hello = window.widget(Lang::En.t(Msg::AppClickApproves)).rect;
    let visible = window.app.request_visible();
    assert!(visible.bottom() <= hello.top() - 7.5, "{visible:?} {hello:?}");
    across(visible);
    end(f, agent);
}

#[test]
fn a_row_cut_by_the_sign_is_not_seen() {
    let (name, _) = item_words(Lang::En, "vscode-caches").expect("the rule");
    // Moving, the closed row is all there is to see.
    for purge_now in [false] {
        // Where the first row stands in a tall window, and where the sign does.
        let measure = |height: f32| {
            // Two items, so that the sign stays whatever is counted of the first.
            let f = Fixture::new(&format!("review-cut-{purge_now}-{height}"));
            let mut agent = Agent::connect(&f);
            agent.apply(&f.mixed_plan(2), purge_now);
            f.open_id();
            let mut window = Window::new(&f, 640.0, height);
            window.draw();
            let first = window.rows()[0].clone();
            assert!(first.text.starts_with(&name), "{first:?}");
            let row = first.rect;
            let list = window.app.request_visible();
            let left = unseen(&f);
            end(f, agent);
            (row, list, left)
        };
        // The height at which the list ends in the last line of the first row, which is its path
        // where that is in sight: the window is shortened by what is shown beyond.
        let mut height = 600.0;
        let mut found = None;
        for _ in 0..12 {
            let (row, list, left) = measure(height);
            let shown = list.bottom() - row.top();
            // Above the room under the row, and past all but the last line.
            let (low, high) = (row.height() - 20.0, row.height() - 8.0);
            if shown > low && shown < high {
                found = Some((height, left));
                break;
            }
            height -= (shown - (low + high) / 2.0).round();
        }
        let (height, left) = found.unwrap_or_else(|| panic!("{purge_now}: no height cuts the row"));
        assert_eq!(left, 2, "{purge_now} {height}: the row is cut and the item counts as seen");
    }
}

#[test]
fn the_cost_of_an_item_cut_by_the_sign_is_not_seen() {
    let cost = wdc_core::rules::RuleSet::built_in().rules.iter().find(|r| r.id == "vscode-caches").unwrap().cost(Lang::En).to_string();
    let cost = Lang::En.fmt(Msg::ExplainCost, &[("text", &cost)]).replace('`', "");
    // A move whose one row is opened: where the cost stands, and whether all of it was seen.
    let measure = |height: f32| {
        let (f, agent) = request(&format!("review-cost-{height}"), 1, false);
        let mut window = Window::new(&f, 640.0, height);
        window.draw();
        let row = window.rows()[0].clone();
        window.click(&row.text);
        window.draw();
        let at = window.all(&cost).first().expect("the cost").rect;
        let list = window.app.request_visible();
        let all = f.card().expect("a request").seen.all();
        end(f, agent);
        (at, list, all)
    };
    // The height at which the list ends half way down the cost: the window is shortened by what
    // is shown beyond that half.
    let mut height = 600.0;
    let mut found = None;
    for _ in 0..8 {
        let (at, list, all) = measure(height);
        let shown = list.bottom() - at.top();
        if shown > 3.0 && shown < at.height() - 3.0 {
            found = Some((height, all));
            break;
        }
        height -= (shown - at.height() / 2.0).round();
    }
    let (height, all) = found.expect("a height that cuts the cost");
    assert!(!all, "{height}: the cost is cut and all counts as seen");
    assert!(measure(600.0).2, "in a tall window all of it is seen");
}

#[test]
fn what_opens_shows_the_rules_class_and_none_for_an_unknown_rule() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("review-class-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        // A plan file that says another class than each rule's, and one of a rule not known.
        let mut items = f.long_plan(2).items;
        items[0].class = Class::NeverTouch;
        items[1].rule_id = "demo-unknown-rule".into();
        let shown = |window: &Window| {
            // The line under an open item: the rule's title and its class.
            let row = |class: &str| window.widgets.iter().filter(|w| w.text.ends_with(&format!("\u{b7}  {class}"))).count();
            (row(Class::RegenerableCache.text(lang)), row(Class::NeverTouch.text(lang)))
        };
        let open_all = |window: &mut Window| {
            let size = wdc_core::fmt::bytes(lang, 1_000_000);
            let unknown = lang.t(Msg::ItemNameUnknown);
            let ours = |text: &str| text.starts_with(&item_words(lang, "vscode-caches").expect("the rule").0) || text.starts_with(unknown);
            let rows: Vec<_> = window.widgets.iter().filter(|w| ours(&w.text) && w.text.ends_with(&size)).map(|w| w.text.clone()).collect();
            assert_eq!(rows.len(), 2, "{:#?}", texts(window));
            for row in rows {
                window.click(&row);
                window.draw();
            }
        };

        // The drafted plan.
        let draft = Draft { plan: Plan::new(items.clone(), 0), not_included: vec![] };
        f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
        f.core.set_view(View::Plan);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        assert_eq!(shown(&window), (0, 0), "closed: {:#?}", texts(&window));
        open_all(&mut window);
        assert_eq!(shown(&window), (1, 0), "draft: {:#?}", texts(&window));

        // The request.
        let plan = saved(&f, items);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, false);
        f.open_id();
        window.draw();
        assert_eq!(shown(&window), (0, 0), "a new request starts closed: {:#?}", texts(&window));
        open_all(&mut window);
        assert_eq!(shown(&window), (1, 0), "request: {:#?}", texts(&window));
        end(f, agent);
    }
}
