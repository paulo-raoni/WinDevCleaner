//! The approval card and the result of an apply, both on the plan screen, and the announcement of
//! a waiting request. Nobody waits for the card's answer: its buttons do nothing here.

use std::sync::Arc;

use eframe::egui::{pos2, vec2, Rect};

use wdc_core::activity::{Status, What};
use wdc_core::apply::{ApplyReport, ItemOutcome, Skip};
use wdc_core::i18n::Lang;
use wdc_core::plan::Draft;
use wdc_core::presence::{Method, PresenceError, Proof};
use wdc_core::quarantine::{PurgeReport, VolumeMeasure};
use wdc_core::tools;

use super::{Keep, State};
use crate::core::{AppCore, Approval, View};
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
    ]
}

fn card(app: &AppCore, approval: Approval) {
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(demo::loaded());
    s.plan.draft = Some(Ok(Arc::new(Draft { plan: demo::plan(), not_included: vec![] })));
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
    let mut approval = Approval::new(1, Arc::new(demo::long_plan(48)), purge_now, Some(demo::AGENT.into()), true);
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
