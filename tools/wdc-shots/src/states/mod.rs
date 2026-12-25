//! Every screen and state, one file per screen: adding a state to a screen touches that
//! screen's file only.

use std::sync::Arc;

use wdc_core::i18n::Lang;

use crate::core::AppCore;
use crate::demo::Agent;

mod agent;
mod approval;
mod explain;
mod frame;
mod growth;
mod notice;
mod plan;
mod programs;
mod quarantine;
mod result;
mod space;
mod system;

/// What must stay alive until the image is taken: the connected agent, if any.
pub type Keep = Option<Agent>;

/// Fills the app for one state.
pub type Fill = fn(&Arc<AppCore>, Lang) -> Keep;

pub struct State {
    pub name: &'static str,
    /// The window, in points.
    pub size: [f32; 2],
    /// Pixels per point: the window's scale.
    pub scale: f32,
    pub fill: Fill,
}

impl State {
    /// A state drawn in the window's first size.
    pub fn new(name: &'static str, fill: Fill) -> State {
        State { name, size: [1120.0, 720.0], scale: 1.0, fill }
    }

    pub fn size(mut self, width: f32, height: f32) -> State {
        self.size = [width, height];
        self
    }

    /// The image of a 640x400 window at this scale.
    pub fn scaled(mut self, scale: f32) -> State {
        self.size = [(640.0 / scale).round(), (400.0 / scale).round()];
        self.scale = scale;
        self
    }
}

/// Every state with the name of its screen.
pub fn all() -> Vec<(&'static str, State)> {
    [
        ("frame", frame::states()),
        ("space", space::states()),
        ("growth", growth::states()),
        ("explain", explain::states()),
        ("plan", plan::states()),
        ("approval", approval::states()),
        ("result", result::states()),
        ("quarantine", quarantine::states()),
        ("notice", notice::states()),
        ("system", system::states()),
        ("programs", programs::states()),
        ("agent", agent::states()),
    ]
    .into_iter()
    .flat_map(|(screen, states)| states.into_iter().map(move |s| (screen, s)))
    .collect()
}
