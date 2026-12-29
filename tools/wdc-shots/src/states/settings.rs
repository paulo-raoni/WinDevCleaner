//! The Settings screen, opened from the Space screen.

use std::sync::Arc;

use wdc_core::i18n::{Lang, Msg};

use super::{Keep, State};
use crate::core::{AppCore, View};
use wdc_app::platform::Settings;

pub fn states() -> Vec<State> {
    vec![
        State::new("open", open),
        State::new("with-a-tip", open).tip(Msg::NavGrowth),
        State::new("chosen", chosen),
        State::new("less-motion", less_motion),
        State::new("no-graphics-card", software),
        State::new("not-saved", not_saved),
        State::new("minimum-window", open).size(640.0, 400.0),
        State::new("minimum-window-less-motion", less_motion).size(640.0, 400.0),
        State::new("enlarged", open).scaled(1.5),
        State::new("enlarged-most", less_motion).scaled(2.0),
    ]
}

fn settings(app: &Arc<AppCore>, animations: bool, software: bool) -> Keep {
    app.platform.replace(Some(Settings { animations, contrast: None, software }));
    app.shared.lock().unwrap().view = View::Settings;
    None
}

fn open(app: &Arc<AppCore>, _: Lang) -> Keep {
    settings(app, true, false)
}

/// The tips' animation turned off.
fn chosen(app: &Arc<AppCore>, lang: Lang) -> Keep {
    app.set_animate_tips(false);
    open(app, lang)
}

fn less_motion(app: &Arc<AppCore>, _: Lang) -> Keep {
    settings(app, false, false)
}

fn software(app: &Arc<AppCore>, _: Lang) -> Keep {
    settings(app, true, true)
}

/// A write that fails: a folder stands where the file is written first.
fn not_saved(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let blocked = app.data_dir().join("settings.json.tmp");
    std::fs::create_dir_all(&blocked).expect("a folder in the demonstration's data");
    app.set_animate_tips(false);
    let _ = std::fs::remove_dir(&blocked);
    open(app, lang)
}
