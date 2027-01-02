//! The frame around every screen: agent strip, notices, navigation, the smallest window.

use std::sync::Arc;

use wdc_core::activity::{Status, What};
use wdc_core::i18n::Lang;
use wdc_core::tools;

use super::{Keep, State};
use crate::core::{AppCore, ScanBy, ScanProgress, View};
use crate::demo;

pub fn states() -> Vec<State> {
    vec![
        State::new("no-agent", no_agent),
        State::new("connected", connected),
        State::new("agent-gone", agent_gone),
        State::new("paused", paused),
        State::new("refused", refused),
        State::new("link-error", link_error),
        State::new("minimum-window", connected).size(640.0, 400.0),
        State::new("wide-window", wide_window).size(1600.0, 720.0),
        State::new("enlarged", connected).scaled(2.0),
        State::new("scan-elsewhere", scan_elsewhere),
        State::new("scan-elsewhere-small", scan_elsewhere).size(640.0, 400.0),
    ]
}

fn no_agent(app: &Arc<AppCore>, _: Lang) -> Keep {
    app.shared.lock().unwrap().space.loaded = Some(demo::loaded());
    None
}

/// A wide window, with a destination other than the first in use.
fn wide_window(app: &Arc<AppCore>, lang: Lang) -> Keep {
    demo::mark(app);
    no_agent(app, lang);
    // Set as data: opening the screen would ask the system about Windows Hello.
    app.shared.lock().unwrap().view = View::Quarantine;
    None
}

fn connected(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_agent(app, lang);
    Some(demo::connect_agent(app))
}

/// Nobody connected, with an earlier agent's call in the log: the strip says nothing of it.
fn agent_gone(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_agent(app, lang);
    app.log.push(demo::AGENT, What::Connected, Status::Info);
    app.log.push(demo::AGENT, What::Call { tool: tools::SCAN.into(), target: demo::HOME.into() }, Status::Done);
    app.log.push(demo::AGENT, What::Disconnected { reason: "demonstration data".into() }, Status::Info);
    None
}

fn paused(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let agent = connected(app, lang);
    app.pause_agent();
    app.log.push(demo::AGENT, What::Call { tool: tools::PLAN.into(), target: String::new() }, Status::Waiting);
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

fn link_error(app: &Arc<AppCore>, lang: Lang) -> Keep {
    no_agent(app, lang);
    app.shared.lock().unwrap().link_error = Some("demonstration: the named pipe could not be opened".into());
    None
}

/// A scan that runs while another screen is open.
fn scan_elsewhere(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let agent = connected(app, lang);
    let progress = wdc_core::scan::Progress { dirs: 1_024, files: 123_456, bytes_on_disk: 9 * demo::GIB, current: String::new() };
    let mut s = app.shared.lock().unwrap();
    s.space.scanning = Some(ScanProgress { by: ScanBy::Human, target: demo::HOME.into(), progress });
    s.view = View::Growth;
    drop(s);
    agent
}
