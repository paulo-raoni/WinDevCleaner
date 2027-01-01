//! The Agent screen: every status and every kind of line.

use std::sync::Arc;

use wdc_core::activity::{Status, What};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::tools;

use super::{Keep, State};
use crate::core::{AppCore, View};
use crate::demo::{self, GIB, HOME};

pub fn states() -> Vec<State> {
    vec![
        State::new("no-activity", no_activity),
        State::new("session", session),
        State::new("calls-read", calls_read).size(1120.0, 900.0),
        State::new("calls-change", calls_change).size(1120.0, 900.0),
        State::new("connected", connected),
        State::new("paused", paused),
        State::new("refused", refused),
        State::new("connected-small", connected).size(640.0, 400.0),
        State::new("no-activity-small", no_activity).size(640.0, 400.0),
        State::new("session-small", session).size(640.0, 400.0),
        State::new("calls-change-small", calls_change).size(640.0, 400.0),
        State::new("long-words-small", long_words).size(640.0, 400.0),
        State::new("call-open", call_open).size(1120.0, 900.0),
        State::new("call-open-small", call_open).size(640.0, 400.0),
        State::new("link-error", link_error),
    ]
}

pub(super) fn no_activity(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(demo::loaded());
    s.view = View::Agent;
    None
}

/// The demonstration agent at work, with a call of its own.
fn connected(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_activity(app, lang);
    let agent = demo::connect_agent(app);
    call(app, tools::PLAN, "", Status::Done, None);
    Some(agent)
}

fn paused(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let agent = connected(app, lang);
    app.pause_agent();
    call(app, tools::DIFF, "", Status::Waiting, None);
    agent
}

fn refused(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let agent = connected(app, lang);
    app.disconnect_agent();
    demo::wait("the disconnection", || {
        app.control.state().client.is_none() && app.log.entries().iter().any(|e| matches!(e.what, What::Disconnected { .. }))
    });
    agent
}

/// Words longer than a line, in every part of a call.
fn long_words(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_activity(app, lang);
    let long = format!(r"{HOME}\{}", "demo-folder-with-no-space-".repeat(8));
    let id = app.log.push(&"demo-client-".repeat(6), What::Call { tool: tools::TREE.into(), target: long.clone() }, Status::Failed);
    app.log.update(id, Status::Failed, Some(format!("demonstration:{long}")), None);
    None
}

fn session(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_activity(app, lang);
    for what in [
        What::Connected,
        What::Paused,
        What::Resumed,
        What::Disconnected { reason: "the agent ended the session".into() },
        What::Disconnected { reason: "demonstration: a reason the app does not know".into() },
    ] {
        app.log.push(demo::AGENT, what, Status::Info);
    }
    None
}

pub(super) fn call(app: &AppCore, tool: &str, target: &str, status: Status, result: Option<String>) {
    let id = app.log.push(demo::AGENT, What::Call { tool: tool.into(), target: target.into() }, status);
    app.log.update(id, status, result, None);
}

fn calls_read(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_activity(app, lang);
    let scanned = lang.fmt(Msg::AppActScanResult, &[("size", &wdc_core::fmt::bytes(lang, 61 * GIB)), ("files", &wdc_core::fmt::count(lang, 412_345))]);
    let projects = format!(r"{HOME}\demo-projects");
    call(app, tools::SCAN, HOME, Status::Done, Some(scanned));
    call(app, tools::TREE, &projects, Status::Done, None);
    call(app, tools::DIFF, "", Status::Done, Some(wdc_core::fmt::signed(lang, 4 * GIB as i64)));
    call(app, tools::SYSTEM_ITEMS, "", Status::Failed, Some("demonstration: the items could not be read".into()));
    call(app, tools::PROGRAMS, "", Status::Running, None);
    None
}

fn calls_change(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_activity(app, lang);
    let cache = format!(r"{HOME}\AppData\Local\pip\Cache");
    let freed = lang.fmt(Msg::ExplainFreed, &[("size", &wdc_core::fmt::bytes(lang, 2 * GIB))]);
    call(app, tools::EXPLAIN, &cache, Status::Done, Some(freed));
    call(app, tools::PLAN, "", Status::Done, None);
    call(app, tools::QUARANTINE, "", Status::Done, Some(wdc_core::fmt::bytes(lang, 34 * GIB / 10)));
    call(app, tools::REQUEST_APPLY, "d3m0d3m0", Status::Waiting, None);
    // A tool this window has no sentence for: shown by its name.
    call(app, "demo_tool", HOME, Status::Done, Some("demonstration".into()));
    None
}

/// An explanation open, with its whole target and result.
fn call_open(app: &Arc<AppCore>, lang: Lang) -> Keep {
    calls_change(app, lang);
    let explained = app.log.entries().into_iter().find(|e| matches!(&e.what, What::Call { tool, .. } if tool == tools::EXPLAIN));
    app.shared.lock().unwrap().agent.open = explained.map(|e| e.id);
    None
}

fn link_error(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_activity(app, lang);
    app.shared.lock().unwrap().link_error = Some("demonstration: the pipe is in use".into());
    None
}
