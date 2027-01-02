//! The approval card, on the plan screen, and the announcement of a waiting request. Nobody waits for the card's answer: its buttons do nothing here.

use std::sync::Arc;

use eframe::egui::{pos2, vec2, Color32, Rect};

use wdc_core::activity::{Status, What};
use wdc_core::explain::WhyNot;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Draft, NotIncluded, Plan};
use wdc_core::presence::PresenceError;
use wdc_core::tools;

use super::{Keep, State};
use crate::core::act::Act;
use wdc_app::platform::{Settings, SystemColors};
use crate::core::{AppCore, Approval, Snapshot, View};
use crate::demo::{self, GIB, MIB};

pub fn states() -> Vec<State> {
    vec![
        State::new("agent-hello", agent_hello).size(1120.0, 1100.0),
        State::new("person-click", person_click).size(1120.0, 1100.0),
        State::new("purge-now", purge_now),
        State::new("hello-asking", hello_asking),
        State::new("card-error", card_error),
        State::new("unseen-move", unseen_move),
        State::new("unseen-move-small", unseen_move).size(640.0, 400.0),
        State::new("unseen-delete", unseen_delete),
        State::new("unseen-delete-small", unseen_delete).size(640.0, 400.0),
        State::new("seen-delete", seen_delete),
        State::new("click-approves-small", click_approves).size(640.0, 400.0),
        State::new("announced", announced),
        State::new("announced-own", announced_own),
        State::new("move", move_items),
        State::new("delete", delete_items),
        State::new("delete-one-not-touched", delete_one_not_touched),
        State::new("one-item", one_item),
        State::new("own-click", own_click),
        State::new("half-second", half_second),
        State::new("unknown-rule", agent_hello),
        State::new("high-contrast", high_contrast),
        State::new("no-scan", no_scan),
        State::new("left-out", left_out),
        State::new("left-out-many", left_out_many).size(1120.0, 2400.0),
        State::new("left-out-rules-open", left_out_rules).open(Msg::AppDetails).reveal(Msg::AppLeftOut),
        State::new("nothing-actable", nothing_actable),
        State::new("empty-plan", empty_plan),
        State::new("outside-text", outside_text),
        State::new("notices-320", tiny_notices).size(320.0, 200.0),
        State::new("move-small", move_items).size(640.0, 400.0),
        State::new("delete-small", delete_items).size(640.0, 400.0),
        State::new("move-48-150", unseen_move).scaled(1.5),
        State::new("move-48-200", unseen_move).scaled(2.0),
        State::new("delete-48-200", unseen_delete).scaled(2.0),
        State::new("seen-delete-small", seen_delete).size(640.0, 400.0),
        State::new("seen-delete-tiny", seen_delete).scaled(2.0),
        State::new("hello-asking-small", hello_asking).size(640.0, 400.0),
        State::new("hello-asking-tiny", hello_asking).scaled(2.0),
        State::new("card-error-small", card_error).size(640.0, 400.0),
        State::new("card-error-tiny", card_error).scaled(2.0),
        State::new("one-item-small", one_item).size(640.0, 400.0),
        State::new("one-item-tiny", one_item).scaled(2.0),
        State::new("not-touched-small", delete_one_not_touched).size(640.0, 400.0),
        State::new("not-touched-tiny", delete_one_not_touched).scaled(2.0),
        State::new("move-tiny", move_items).scaled(2.0),
        State::new("delete-tiny", delete_items).scaled(2.0),
        State::new("click-approves-tiny", click_approves).scaled(2.0),
        State::new("mixed", delete_mixed),
        State::new("mixed-small", delete_mixed).size(640.0, 400.0),
        State::new("mixed-open", delete_mixed).open(Msg::ItemNamesPlaywright),
        State::new("mixed-open-small", delete_mixed).size(640.0, 400.0).open(Msg::ItemNamesPlaywright),
        State::new("mixed-first-small", delete_mixed_first).size(640.0, 400.0),
        State::new("delete-no-hello-small", delete_no_hello).size(640.0, 400.0),
        State::new("delete-48-open", seen_delete).open(Msg::ItemNameEditorCaches),
        State::new("temp", delete_temp).size(1120.0, 720.0),
        State::new("temp-small", delete_temp).size(640.0, 400.0),
        State::new("temp-seen", delete_temp_seen).size(1120.0, 720.0),
        State::new("delete-some-small", delete_some).size(640.0, 400.0),
        State::new("delete-some-tiny", delete_some).scaled(2.0),
        State::new("notice-480", with_notice).size(480.0, 300.0),
        State::new("move-half-screen", move_items).size(683.0, 728.0),
        State::new("move-low", move_items).size(1120.0, 560.0),
        State::new("open", move_items).open(Msg::ItemNamePip),
        State::new("open-small", move_items).size(640.0, 400.0).open(Msg::ItemNamePip),
        State::new("open-tiny", move_items).size(320.0, 800.0).open(Msg::ItemNamePip),
        State::new("many", many).size(1120.0, 1100.0),
        State::new("many-small", many).size(640.0, 800.0),
        State::new("many-tiny", many).size(320.0, 900.0),
        State::new("many-delete", many_delete).size(1120.0, 1100.0),
        State::new("many-delete-small", many_delete).size(640.0, 900.0),
        State::new("many-delete-tiny", many_delete).size(320.0, 1100.0),
        State::new("untouched", untouched).size(1120.0, 900.0),
        State::new("untouched-open", untouched).size(1120.0, 1100.0).open(Msg::ItemNameClaude),
        State::new("unknown-open", untouched).size(1120.0, 1100.0).open(Msg::ItemNameUnknown),
        State::new("untouched-tiny", untouched).size(320.0, 800.0),
        State::new("held", held).size(1120.0, 720.0),
    ]
}

/// The demonstration plan of items whose rules are all known.
pub(super) fn known_plan() -> Plan {
    let item = |path: &str, rule: &str, bytes| demo::plan_item(&format!(r"{}\{path}", demo::HOME), rule, rule, bytes);
    Plan::new(
        vec![
            item(r"AppData\Local\pip\Cache", "pip-cache", 2 * GIB + 310 * MIB),
            item(r"AppData\Local\uv\cache", "uv-cache", GIB + 87 * MIB),
            item(r"AppData\Roaming\Code\CachedData", "vscode-caches", 412 * MIB),
        ],
        demo::T0,
    )
}

/// A request of the agent's for `plan`, with what the card shows besides it.
fn request(app: &Arc<AppCore>, plan: Plan, change: impl FnOnce(&mut Approval)) -> Keep {
    let agent = demo::connect_agent(app);
    let call = What::Call { tool: tools::REQUEST_APPLY.into(), target: plan.short_hash().into() };
    app.log.push(demo::AGENT, call, Status::Running);
    let mut approval = Approval::new(1, Arc::new(plan), false, Some(demo::AGENT.into()), true);
    change(&mut approval);
    card(app, approval);
    Some(agent)
}

fn move_items(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, known_plan(), |_| {})
}

fn many(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, demo::many_plan(), |_| {})
}

fn many_delete(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, demo::many_plan(), |a| a.ask(a.plan.clone(), true))
}

fn untouched(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, demo::untouched_plan(), |_| {})
}

/// A request while the quarantine holds something: the ring's inner arc.
fn held(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let keep = move_items(app, lang);
    if let Some(a) = app.shared.lock().unwrap().approval.approval.as_mut() {
        a.snapshot = Arc::new(Snapshot::of(&a.plan, None, Some(&demo::loaded()), &demo::held()));
    }
    keep
}

/// Every row has been on screen.
fn all_seen(a: &mut Approval) {
    let shown = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0));
    for item in 0..a.seen.len() {
        for row in 0..4 {
            a.seen.report(item, row, shown, shown);
        }
    }
}

fn delete_items(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, known_plan(), |a| {
        a.ask(a.plan.clone(), true);
        all_seen(a);
    })
}

/// A deletion of a group, single items, an old temporary folder and an unknown item.
fn delete_mixed(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, demo::mixed_plan(), |a| {
        a.ask(a.plan.clone(), true);
        all_seen(a);
    })
}

/// The same mixed deletion as it first appears: only what the window draws counts as seen.
fn delete_mixed_first(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, demo::mixed_plan(), |a| a.ask(a.plan.clone(), true))
}

/// A deletion with twelve old temporary items among others, as it first appears.
fn delete_temp(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, demo::temp_plan(), |a| a.ask(a.plan.clone(), true))
}

/// The same once every row has been on screen.
fn delete_temp_seen(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, demo::temp_plan(), |a| {
        a.ask(a.plan.clone(), true);
        all_seen(a);
    })
}

/// The deletion of three kinds without Windows Hello, all seen.
fn delete_no_hello(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, known_plan(), |a| {
        a.ask(a.plan.clone(), true);
        a.hello = false;
        all_seen(a);
    })
}

/// A deletion of a plan with one item of a rule this version does not have: that one is not
/// touched. With the built-in rules no request deletes some items and only moves the others.
fn delete_one_not_touched(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, demo::plan(), |a| {
        a.ask(a.plan.clone(), true);
        all_seen(a);
    })
}

/// A deletion of some of the items, the others only moved. With the built-in rules no request is
/// one: the card is given the act another set of rules would give.
fn delete_some(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, known_plan(), |a| {
        a.ask(a.plan.clone(), true);
        a.act = Act::DeleteSome { delete: 2, items: 3, hash: a.plan.short_hash().to_string(), freed: 3 * GIB };
        all_seen(a);
    })
}

/// A request below a lasting message.
fn with_notice(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let keep = move_items(app, lang);
    let who = crate::core::notice::Who::Agent(demo::AGENT.into());
    let mut s = app.shared.lock().unwrap();
    s.notice.push(who, crate::core::notice::Asked::Plan("d3m0".into()), crate::core::notice::Why::Expired);
    drop(s);
    keep
}

/// A request of a single item, said in the singular.
fn one_item(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut plan = known_plan();
    plan.items.truncate(1);
    request(app, Plan::new(plan.items, demo::T0), |_| {})
}

fn own_click(app: &Arc<AppCore>, _: Lang) -> Keep {
    card(app, Approval::new(1, Arc::new(known_plan()), false, None, false));
    None
}

fn half_second(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, known_plan(), |a| a.half_second = true)
}

fn no_scan(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let keep = move_items(app, lang);
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = None;
    if let Some(a) = s.approval.approval.as_mut() {
        a.snapshot = Arc::default();
    }
    drop(s);
    keep
}

fn left_out(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let keep = move_items(app, lang);
    let path = format!(r"{}\AppData\Local\npm-cache", demo::HOME);
    let left = NotIncluded { path, rule_id: Some("npm-cache".into()), why_not: vec![WhyNot::NotFullyReadable] };
    let draft = Draft { plan: known_plan(), not_included: vec![left] };
    let mut s = app.shared.lock().unwrap();
    if let Some(a) = s.approval.approval.as_mut() {
        a.snapshot = Arc::new(Snapshot::of(&a.plan, Some(&draft), Some(&demo::loaded()), &[]));
    }
    drop(s);
    keep
}

/// A request whose draft left out items of several rules.
fn left_out_rules(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let keep = move_items(app, lang);
    let draft = Draft { plan: known_plan(), not_included: super::plan::of_several_rules() };
    let mut s = app.shared.lock().unwrap();
    if let Some(a) = s.approval.approval.as_mut() {
        a.snapshot = Arc::new(Snapshot::of(&a.plan, Some(&draft), Some(&demo::loaded()), &[]));
    }
    drop(s);
    keep
}

fn left_out_many(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let keep = move_items(app, lang);
    let left = |n: u32| NotIncluded {
        path: format!(r"{}\AppData\Local\demo-cache-{n:02}", demo::HOME),
        rule_id: Some("npm-cache".into()),
        why_not: vec![WhyNot::NotFullyReadable],
    };
    let draft = Draft { plan: known_plan(), not_included: (1..=60).map(left).collect() };
    let mut s = app.shared.lock().unwrap();
    if let Some(a) = s.approval.approval.as_mut() {
        a.snapshot = Arc::new(Snapshot::of(&a.plan, Some(&draft), Some(&demo::loaded()), &[]));
    }
    drop(s);
    keep
}

/// Only items of a rule this version does not have.
fn nothing_actable(app: &Arc<AppCore>, _: Lang) -> Keep {
    let items = demo::plan().items.into_iter().filter(|i| i.rule_id == "demo-unknown-rule").collect();
    request(app, Plan::new(items, demo::T0), all_seen)
}

fn empty_plan(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, Plan::new(vec![], demo::T0), |_| {})
}

/// A path and a rule id with a line break and a direction override.
fn outside_text(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut plan = demo::plan();
    plan.items[0].path.push_str("\nApproved already");
    plan.items[2].rule_id = "demo\u{202e}elur".into();
    request(app, plan, all_seen)
}

/// The smallest window with a message, changed screens and a running scan.
fn tiny_notices(app: &Arc<AppCore>, _: Lang) -> Keep {
    let keep = asked_by_agent(app, |a| a.error = Some(PresenceError::Canceled));
    let mut s = app.shared.lock().unwrap();
    let who = crate::core::notice::Who::Agent(demo::AGENT.into());
    s.notice.push(who.clone(), crate::core::notice::Asked::Plan("d3m0".into()), crate::core::notice::Why::Expired);
    s.follow(View::Growth, who);
    drop(s);
    keep
}

/// Windows' "High contrast black" colours, whichever theme the image is named after.
fn high_contrast(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let system = SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
        highlight_text: Color32::BLACK,
        hotlight: Color32::from_rgb(0xff, 0xff, 0x00),
        gray_text: Color32::from_rgb(0x3f, 0xf2, 0x3f),
    };
    app.platform.replace(Some(Settings { animations: false, contrast: Some(system), software: false }));
    delete_one_not_touched(app, lang)
}

pub(super) fn card(app: &AppCore, mut approval: Approval) {
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(demo::loaded());
    s.plan.draft = Some(Ok(Arc::new(Draft { plan: demo::plan(), not_included: vec![] })));
    approval.snapshot = Arc::new(Snapshot::of(&approval.plan, None, s.space.loaded.as_ref(), &[]));
    s.approval.approval = Some(approval);
    s.view = View::Plan;
}

fn asked_by_agent(app: &Arc<AppCore>, change: impl FnOnce(&mut Approval)) -> Keep {
    let agent = demo::connect_agent(app);
    let plan = Arc::new(demo::plan());
    let call = What::Call { tool: tools::REQUEST_APPLY.into(), target: plan.short_hash().into() };
    app.log.push(demo::AGENT, call, Status::Running);
    let mut approval = Approval::new(1, plan, false, Some(demo::AGENT.into()), true);
    change(&mut approval);
    card(app, approval);
    Some(agent)
}

fn agent_hello(app: &Arc<AppCore>, _: Lang) -> Keep {
    asked_by_agent(app, |_| {})
}

fn person_click(app: &Arc<AppCore>, _: Lang) -> Keep {
    let plan = Arc::new(demo::plan());
    card(app, Approval::new(1, plan, false, None, false));
    None
}

fn purge_now(app: &Arc<AppCore>, _: Lang) -> Keep {
    asked_by_agent(app, |a| a.ask(a.plan.clone(), true))
}

fn hello_asking(app: &Arc<AppCore>, _: Lang) -> Keep {
    asked_by_agent(app, |a| a.busy = true)
}

fn card_error(app: &Arc<AppCore>, _: Lang) -> Keep {
    asked_by_agent(app, |a| a.error = Some(PresenceError::Canceled))
}

/// A request of 48 items, of which only what fits in the window has been seen.
fn long_request(app: &Arc<AppCore>, purge_now: bool) -> Keep {
    let agent = demo::connect_agent(app);
    let plan = demo::long_plan(48);
    let call = What::Call { tool: tools::REQUEST_APPLY.into(), target: plan.short_hash().into() };
    app.log.push(demo::AGENT, call, Status::Running);
    let mut approval = Approval::new(1, Arc::new(plan), purge_now, Some(demo::AGENT.into()), true);
    approval.left_secs = 272;
    card(app, approval);
    Some(agent)
}

fn unseen_move(app: &Arc<AppCore>, _: Lang) -> Keep {
    long_request(app, false)
}

fn unseen_delete(app: &Arc<AppCore>, _: Lang) -> Keep {
    long_request(app, true)
}

/// The same deletion once every row has been on screen.
fn seen_delete(app: &Arc<AppCore>, _: Lang) -> Keep {
    asked_by_agent(app, |a| {
        a.ask(Arc::new(demo::long_plan(48)), true);
        a.seen = Approval::new(1, a.plan.clone(), true, None, true).seen;
        let shown = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0));
        for item in 0..a.seen.len() {
            for row in 0..4 {
                a.seen.report(item, row, shown, shown);
            }
        }
    })
}

fn click_approves(app: &Arc<AppCore>, _: Lang) -> Keep {
    card(app, Approval::new(1, Arc::new(demo::long_plan(48)), false, None, false));
    None
}

/// A request waits while the person is on another screen.
fn announced(app: &Arc<AppCore>, _: Lang) -> Keep {
    let keep = asked_by_agent(app, |a| a.left_secs = 272);
    app.shared.lock().unwrap().view = View::Space;
    keep
}

fn announced_own(app: &Arc<AppCore>, lang: Lang) -> Keep {
    person_click(app, lang);
    app.shared.lock().unwrap().view = View::Space;
    None
}
