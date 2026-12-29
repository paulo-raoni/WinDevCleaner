//! The assistant: beside every screen, with an answer open, moved, docked, in small windows and
//! its section of Settings.

use std::sync::Arc;

use eframe::egui::Color32;
use wdc_app::platform::{Settings, SystemColors};
use wdc_core::i18n::{Lang, Msg};

use super::{Keep, State};
use crate::core::AppCore;

const OPEN: &[Msg] = &[Msg::AssistOpen];
const ANSWER: &[Msg] = &[Msg::AssistOpen, Msg::AssistQScan];
const MOVED: &[Msg] = &[Msg::AssistOpen, Msg::AssistMove, Msg::AssistCentre];
const MENU: &[Msg] = &[Msg::AssistOpen, Msg::AssistMove];
const DOCKED: &[Msg] = &[Msg::AssistOpen, Msg::AssistDock];

/// The state `from` of another screen, under a name of its own.
fn of(states: Vec<State>, from: &str, name: &'static str) -> State {
    let mut state = states.into_iter().find(|s| s.name == from).expect("a state of that name");
    state.name = name;
    state
}

/// One of Windows' dark high contrast themes, whichever theme the image is of.
fn contrast(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let c = SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(26, 235, 255),
        highlight_text: Color32::BLACK,
        hotlight: Color32::YELLOW,
        gray_text: Color32::from_rgb(63, 242, 63),
    };
    app.platform.replace(Some(Settings { animations: false, contrast: Some(c), software: false }));
    (super::space::states().into_iter().find(|s| s.name == "loaded").expect("a state of that name").fill)(app, lang)
}

pub fn states() -> Vec<State> {
    let space = |name| of(super::space::states(), "loaded", name);
    let growth = |name| of(super::growth::states(), "changes", name);
    let explain = |name| of(super::explain::states(), "actionable", name);
    let plan = |name| of(super::plan::states(), "drafted", name);
    let quarantine = |name| of(super::quarantine::states(), "held-many", name);
    let system = |name| of(super::system::states(), "items", name);
    let programs = |name| of(super::programs::states(), "list-with-leftovers", name);
    let agent = |name| of(super::agent::states(), "connected", name);
    let settings = |name| of(super::settings::states(), "open", name);
    let at = |state: State, width, height| state.size(width, height);
    let regular = |state: State| at(state, 1120.0, 720.0);
    vec![
        regular(space("space")).press(OPEN),
        regular(growth("growth")).press(OPEN),
        regular(explain("explain")).press(OPEN),
        regular(plan("plan")).press(OPEN),
        regular(quarantine("quarantine")).press(OPEN),
        regular(system("system")).press(OPEN),
        regular(programs("programs")).press(OPEN),
        regular(agent("agent")).press(OPEN),
        regular(settings("settings")).press(OPEN),
        regular(space("space-answer")).press(ANSWER),
        State::new("high-contrast", contrast).press(ANSWER),
        regular(space("space-moved")).press(MOVED),
        regular(space("space-menu")).press(MENU),
        regular(space("space-docked")).press(DOCKED),
        regular(growth("growth-docked")).press(DOCKED),
        regular(explain("explain-docked")).press(DOCKED),
        regular(plan("plan-docked")).press(DOCKED),
        regular(quarantine("quarantine-docked")).press(DOCKED),
        regular(system("system-docked")).press(DOCKED),
        regular(programs("programs-docked")).press(DOCKED),
        regular(agent("agent-docked")).press(DOCKED),
        regular(settings("settings-docked")).press(DOCKED),
        at(space("space-regular-least"), 900.0, 600.0).press(OPEN),
        at(plan("plan-regular-least"), 900.0, 600.0).press(OPEN),
        at(quarantine("quarantine-regular-least"), 900.0, 600.0).press(OPEN),
        at(programs("programs-regular-least"), 900.0, 600.0).press(DOCKED),
        at(space("space-small"), 640.0, 400.0).press(OPEN),
        at(growth("growth-small"), 640.0, 400.0).press(OPEN),
        at(explain("explain-small"), 640.0, 400.0).press(OPEN),
        at(plan("plan-small"), 640.0, 400.0).press(OPEN),
        at(quarantine("quarantine-small"), 640.0, 400.0).press(OPEN),
        at(system("system-small"), 640.0, 400.0).press(OPEN),
        at(programs("programs-small"), 640.0, 400.0).press(OPEN),
        at(agent("agent-small"), 640.0, 400.0).press(OPEN),
        at(settings("settings-small"), 640.0, 400.0).press(OPEN),
        at(space("space-small-docked"), 640.0, 400.0).press(DOCKED),
        at(space("space-fill"), 480.0, 300.0).press(ANSWER),
        at(space("space-tiny"), 320.0, 200.0).press(OPEN),
        at(space("space-tile-small"), 480.0, 300.0),
        at(space("space-tile-tiny"), 320.0, 200.0),
        at(settings("settings-section"), 1120.0, 900.0),
        at(agent("agent-link"), 640.0, 400.0).press(&[Msg::AssistSettingsLink]),
    ]
}
