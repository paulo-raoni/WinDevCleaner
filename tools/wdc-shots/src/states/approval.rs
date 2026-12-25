//! The approval card and the result of an apply, both on the plan screen, and the announcement of
//! a waiting request. Nobody waits for the card's answer: its buttons do nothing here.

use std::sync::Arc;

use eframe::egui::{pos2, vec2, Color32, Rect};

use wdc_core::activity::{Status, What};
use wdc_core::apply::{ApplyReport, ItemOutcome, Skip};
use wdc_core::explain::WhyNot;
use wdc_core::i18n::Lang;
use wdc_core::plan::{Draft, NotIncluded, Plan};
use wdc_core::presence::{Method, PresenceError, Proof};
use wdc_core::quarantine::{PurgeReport, VolumeMeasure};
use wdc_core::tools;

use super::{Keep, State};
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
        State::new("result", result).size(1120.0, 900.0),
        State::new("result-purged", result_purged).size(1120.0, 900.0),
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
        State::new("delete-some", delete_some),
        State::new("own-click", own_click),
        State::new("half-second", half_second),
        State::new("unknown-rule", agent_hello),
        State::new("high-contrast", high_contrast),
        State::new("no-scan", no_scan),
        State::new("left-out", left_out),
        State::new("left-out-many", left_out_many).size(1120.0, 2400.0),
        State::new("nothing-actable", nothing_actable),
        State::new("empty-plan", empty_plan),
        State::new("outside-text", outside_text),
        State::new("notices-320", tiny_notices).size(320.0, 200.0),
        State::new("move-small", move_items).size(640.0, 400.0),
        State::new("delete-small", delete_items).size(640.0, 400.0),
        State::new("move-48-150", unseen_move).scaled(1.5),
        State::new("move-48-200", unseen_move).scaled(2.0),
        State::new("delete-48-200", unseen_delete).scaled(2.0),
    ]
}

/// The demonstration plan of items whose rules are all known.
fn known_plan() -> Plan {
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
        a.purge_now = true;
        all_seen(a);
    })
}

fn delete_some(app: &Arc<AppCore>, _: Lang) -> Keep {
    request(app, demo::plan(), |a| {
        a.purge_now = true;
        all_seen(a);
    })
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
    delete_some(app, lang)
}

fn card(app: &AppCore, mut approval: Approval) {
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
    asked_by_agent(app, |a| a.purge_now = true)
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
        a.plan = Arc::new(demo::long_plan(48));
        a.purge_now = true;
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

fn volume(volume: &str, free_before: Option<u64>, free_after: Option<u64>) -> VolumeMeasure {
    VolumeMeasure { volume: volume.into(), free_before, free_after, expected_freed_bytes: 0 }
}

fn report(purge: Option<PurgeReport>) -> ApplyReport {
    let plan = demo::plan();
    let items = plan
        .items
        .iter()
        .enumerate()
        .map(|(n, i)| ItemOutcome {
            path: i.path.clone(),
            rule_id: i.rule_id.clone(),
            expected_freed_bytes: i.expected_freed_bytes,
            moved: None,
            skipped: (n == 2).then_some(Skip::Missing),
        })
        .collect();
    let moved_bytes = 3 * GIB + 397 * MIB;
    ApplyReport {
        plan_hash: plan.hash,
        items,
        moved: 2,
        skipped: 1,
        moved_bytes,
        skipped_bytes: 412 * MIB,
        purged_bytes: purge.as_ref().map(|p| p.purged_bytes),
        expected_freed_bytes: moved_bytes,
        // The second volume has no measure after the move: the view leaves it out.
        volumes: vec![volume(r"C:\", Some(100 * GIB), Some(100 * GIB)), volume(r"D:\", Some(10 * GIB), None)],
        purge,
        quarantine_held_bytes: moved_bytes,
        proof: Proof::new(Method::AppApproval),
    }
}

fn show(app: &AppCore, report: ApplyReport) {
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(demo::loaded());
    s.plan.draft = Some(Ok(Arc::new(Draft { plan: demo::plan(), not_included: vec![] })));
    s.approval.last_apply = Some(Arc::new(report));
    s.view = View::Plan;
}

fn result(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, report(None));
    None
}

fn result_purged(app: &Arc<AppCore>, _: Lang) -> Keep {
    let purged = 3 * GIB + 397 * MIB;
    let purge = PurgeReport {
        items: vec![],
        purged_bytes: purged,
        volumes: vec![volume(r"C:\", Some(100 * GIB), Some(100 * GIB + purged))],
        quarantine_held_bytes: 0,
    };
    show(app, report(Some(purge)));
    None
}
