//! The activity panel: every status and every kind of line.

use std::sync::Arc;

use wdc_core::activity::{Status, What};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::tools;

use super::{Keep, State};
use crate::core::AppCore;
use crate::demo::{self, GIB, HOME};

pub fn states() -> Vec<State> {
    vec![
        State::new("no-activity", no_activity),
        State::new("session", session),
        State::new("calls-read", calls_read).size(1120.0, 900.0),
        State::new("calls-change", calls_change).size(1120.0, 900.0),
    ]
}

fn no_activity(app: &Arc<AppCore>, _: Lang) -> Keep {
    app.shared.lock().unwrap().space.loaded = Some(demo::loaded());
    None
}

fn session(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_activity(app, lang);
    for what in [
        What::Connected,
        What::Paused,
        What::Resumed,
        What::Disconnected { reason: "demonstration: the agent ended the session".into() },
    ] {
        app.log.push(demo::AGENT, what, Status::Info);
    }
    None
}

fn call(app: &AppCore, tool: &str, target: &str, status: Status, result: Option<String>) {
    let id = app.log.push(demo::AGENT, What::Call { tool: tool.into(), target: target.into() }, status);
    app.log.update(id, status, result, None);
}

fn calls_read(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_activity(app, lang);
    let scanned = lang.fmt(Msg::AppActScanResult, &[("size", &wdc_core::fmt::bytes(61 * GIB)), ("files", "412,345")]);
    let projects = format!(r"{HOME}\demo-projects");
    call(app, tools::SCAN, HOME, Status::Done, Some(scanned));
    call(app, tools::TREE, &projects, Status::Done, None);
    call(app, tools::DIFF, "", Status::Done, Some("+4.00 GiB".into()));
    call(app, tools::SYSTEM_ITEMS, "", Status::Failed, Some("demonstration: the items could not be read".into()));
    call(app, tools::PROGRAMS, "", Status::Running, None);
    None
}

fn calls_change(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_activity(app, lang);
    let cache = format!(r"{HOME}\AppData\Local\pip\Cache");
    let freed = lang.fmt(Msg::ExplainFreed, &[("size", &wdc_core::fmt::bytes(2 * GIB))]);
    call(app, tools::EXPLAIN, &cache, Status::Done, Some(freed));
    call(app, tools::PLAN, "", Status::Done, None);
    call(app, tools::QUARANTINE, "", Status::Done, Some("3.40 GiB".into()));
    call(app, tools::REQUEST_APPLY, "d3m0d3m0", Status::Waiting, None);
    // A tool this window has no sentence for: shown by its name.
    call(app, "demo_tool", HOME, Status::Done, Some("demonstration".into()));
    None
}
