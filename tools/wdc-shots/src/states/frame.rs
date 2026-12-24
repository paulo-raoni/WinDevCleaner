//! The frame around every screen: toolbar, agent banner, status line, the smallest window.

use std::sync::Arc;

use wdc_core::activity::{Status, What};
use wdc_core::i18n::Lang;
use wdc_core::tools;

use super::{Keep, State};
use crate::core::{AppCore, View};
use crate::demo;

pub fn states() -> Vec<State> {
    vec![
        State::new("no-agent", no_agent),
        State::new("connected", connected),
        State::new("paused", paused),
        State::new("refused", refused),
        State::new("link-error", link_error),
        State::new("minimum-window", connected).size(640.0, 400.0),
        State::new("wide-window", wide_window).size(1600.0, 720.0),
    ]
}

fn no_agent(app: &Arc<AppCore>, _: Lang) -> Keep {
    app.shared.lock().unwrap().space.loaded = Some(demo::loaded());
    None
}

/// Wide enough that the whole tab row is drawn, with its last tab selected.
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
