//! The tips of the navigation, each over the Space screen before any scan.

use std::sync::Arc;

use wdc_core::i18n::{Lang, Msg};

use super::{Keep, State};
use crate::core::{AppCore, View};
use wdc_app::platform::{Settings, SystemColors};

pub fn states() -> Vec<State> {
    vec![
        State::new("space", space).tip(Msg::NavSpace),
        State::new("growth", space).tip(Msg::NavGrowth),
        State::new("explain", space).tip(Msg::NavExplain),
        State::new("plan", space).tip(Msg::NavPlan),
        State::new("quarantine", space).tip(Msg::NavQuarantine),
        State::new("system", space).tip(Msg::NavSystem),
        State::new("programs", space).tip(Msg::NavPrograms),
        State::new("agent", space).tip(Msg::NavAgent),
        State::new("quarantine-under-way", space).tip(Msg::NavQuarantine).tip_at(0.7),
        State::new("programs-under-way", space).tip(Msg::NavPrograms).tip_at(1.15),
        State::new("minimum-window", space).tip(Msg::NavSpace).size(640.0, 400.0),
        State::new("minimum-window-last", space).tip(Msg::NavAgent).size(640.0, 400.0),
        State::new("enlarged", space).tip(Msg::NavSystem).scaled(1.5),
        State::new("enlarged-most", space).tip(Msg::NavSpace).scaled(2.0),
        State::new("high-contrast", contrast).tip(Msg::NavGrowth),
        State::new("high-contrast-explain", contrast).tip(Msg::NavExplain),
    ]
}

fn space(app: &Arc<AppCore>, _: Lang) -> Keep {
    app.shared.lock().unwrap().view = View::Space;
    None
}

/// One of Windows' dark high contrast themes, whichever theme the image is of.
fn contrast(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let c = SystemColors {
        window: eframe::egui::Color32::BLACK,
        window_text: eframe::egui::Color32::WHITE,
        highlight: eframe::egui::Color32::from_rgb(26, 235, 255),
        highlight_text: eframe::egui::Color32::BLACK,
        hotlight: eframe::egui::Color32::YELLOW,
        gray_text: eframe::egui::Color32::from_rgb(63, 242, 63),
    };
    app.platform.replace(Some(Settings { animations: false, contrast: Some(c), software: false }));
    space(app, lang)
}
