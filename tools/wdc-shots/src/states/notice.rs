//! The panel under the agent strip: the message a request leaves when it ends without being
//! applied, the screens that changed while the person decides, and both with an announcement.

use std::sync::Arc;

use wdc_core::i18n::Lang;
use wdc_core::plan::PlanRefusal;

use super::{Keep, State};
use crate::core::act::Act;
use crate::core::notice::{Asked, Who, Why};
use crate::core::quarantine::Confirm;
use crate::core::{AppCore, Approval, View};
use crate::demo;

pub fn states() -> Vec<State> {
    vec![
        State::new("expired", expired),
        State::new("withdrawn", withdrawn),
        State::new("rejected", rejected),
        State::new("rejected-at-hello-small", rejected_at_hello).size(640.0, 400.0),
        State::new("refused", refused),
        State::new("failed", failed),
        State::new("several", several),
        State::new("screens-changed", screens_changed),
        State::new("all-small", all_small).size(640.0, 400.0),
        State::new("request-small", request_small).size(640.0, 400.0),
        State::new("confirm-small", confirm_small).size(640.0, 400.0),
    ]
}

fn agent() -> Who {
    Who::Agent(demo::AGENT.into())
}

fn moving() -> Asked {
    Asked::Act(Act::for_plan(&demo::plan(), false))
}

/// The first screen with these messages, oldest first.
fn messages(app: &AppCore, whys: impl IntoIterator<Item = (Who, Why)>) -> Keep {
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(demo::loaded());
    for (who, why) in whys {
        s.notice.push(who, moving(), why);
    }
    None
}

fn expired(app: &Arc<AppCore>, _: Lang) -> Keep {
    messages(app, [(agent(), Why::Expired)])
}

fn withdrawn(app: &Arc<AppCore>, _: Lang) -> Keep {
    messages(app, [(agent(), Why::Withdrawn)])
}

fn rejected(app: &Arc<AppCore>, _: Lang) -> Keep {
    messages(app, [(Who::You, Why::Rejected)])
}

fn rejected_at_hello(app: &Arc<AppCore>, _: Lang) -> Keep {
    messages(app, [(Who::You, Why::HelloOpen(Box::new(Why::Rejected)))])
}

fn refused(app: &Arc<AppCore>, _: Lang) -> Keep {
    messages(app, [(agent(), Why::Refused(PlanRefusal::TooOld { hours: 30 }))])
}

fn failed(app: &Arc<AppCore>, _: Lang) -> Keep {
    messages(app, [(Who::You, Why::Failed(PlanRefusal::Edited))])
}

fn several(app: &Arc<AppCore>, _: Lang) -> Keep {
    messages(app, [(Who::You, Why::Rejected), (agent(), Why::Busy), (agent(), Why::Expired)])
}

/// The agent's calls wanted two other screens while a request was open.
fn changed(app: &AppCore) {
    let mut s = app.shared.lock().unwrap();
    s.follow(View::Growth, agent());
    s.follow(View::Programs, agent());
}

fn waiting(app: &AppCore, items: usize) {
    let mut approval = Approval::new(1, Arc::new(demo::long_plan(items)), true, Some(demo::AGENT.into()), true);
    approval.left_secs = 272;
    let mut s = app.shared.lock().unwrap();
    s.approval.approval = Some(approval);
}

fn screens_changed(app: &Arc<AppCore>, _: Lang) -> Keep {
    let agent_line = demo::connect_agent(app);
    waiting(app, 3);
    app.shared.lock().unwrap().view = View::Plan;
    changed(app);
    Some(agent_line)
}

/// Announcement, message and changed screens together, away from the request.
fn all_small(app: &Arc<AppCore>, _: Lang) -> Keep {
    let agent_line = demo::connect_agent(app);
    messages(app, [(agent(), Why::Busy), (agent(), Why::Expired)]);
    waiting(app, 48);
    changed(app);
    Some(agent_line)
}

/// The request itself under a message and the changed screens: the panel gives it room.
fn request_small(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let keep = all_small(app, lang);
    app.shared.lock().unwrap().view = View::Plan;
    keep
}

/// All three over a confirmation in the quarantine.
fn confirm_small(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let keep = all_small(app, lang);
    let item = |n: u32| {
        let id = format!("d3m0d3m0-{n}");
        wdc_core::quarantine::Entry {
            plan_hash: "d3m0".into(),
            original: format!(r"{}\AppData\Roaming\Code\demo-cache-with-a-rather-long-name-{n:02}", demo::HOME),
            stored: format!(r"{}\AppData\Local\WinDevCleaner\quarantine\{id}", demo::HOME),
            id,
            file_id: "0:0".into(),
            is_dir: true,
            rule_id: "vscode-caches".into(),
            class: wdc_core::rules::Class::RegenerableCache,
            bytes_on_disk: 64 * demo::MIB,
            expected_freed_bytes: 64 * demo::MIB,
            moved_at: demo::T0,
            explained: true,
        }
    };
    let items = Arc::new((1..=48).map(item).collect::<Vec<_>>());
    let mut s = app.shared.lock().unwrap();
    s.view = View::Quarantine;
    s.quarantine.hello = Some(true);
    s.quarantine.items = Some(items.clone());
    s.quarantine.confirm = Some(Confirm::new(2, items, true, true));
    drop(s);
    keep
}
