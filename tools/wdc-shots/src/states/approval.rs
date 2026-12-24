//! The approval card and the result of an apply, both on the plan screen. Nobody waits for the
//! card's answer: its buttons do nothing here.

use std::sync::Arc;

use wdc_core::activity::{Status, What};
use wdc_core::apply::{ApplyReport, ItemOutcome, Skip};
use wdc_core::i18n::Lang;
use wdc_core::plan::Draft;
use wdc_core::presence::{Method, Proof};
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
    let mut approval = Approval { id: 1, plan, purge_now: false, agent: Some(demo::AGENT.into()), hello: true, busy: false, error: None };
    change(&mut approval);
    card(app, approval);
    Some(agent)
}

fn agent_hello(app: &Arc<AppCore>, _: Lang) -> Keep {
    asked_by_agent(app, |_| {})
}

fn person_click(app: &Arc<AppCore>, _: Lang) -> Keep {
    let plan = Arc::new(demo::plan());
    card(app, Approval { id: 1, plan, purge_now: false, agent: None, hello: false, busy: false, error: None });
    None
}

fn purge_now(app: &Arc<AppCore>, _: Lang) -> Keep {
    asked_by_agent(app, |a| a.purge_now = true)
}

fn hello_asking(app: &Arc<AppCore>, _: Lang) -> Keep {
    asked_by_agent(app, |a| a.busy = true)
}

fn card_error(app: &Arc<AppCore>, _: Lang) -> Keep {
    asked_by_agent(app, |a| a.error = Some("demonstration: Windows Hello was cancelled".into()))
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
