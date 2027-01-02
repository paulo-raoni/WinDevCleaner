//! Every screen and state, one file per screen: adding a state to a screen touches that
//! screen's file only.

use std::sync::Arc;

use eframe::egui;
use wdc_core::i18n::{Lang, Msg};

use crate::core::AppCore;
use crate::demo::Agent;

mod agent;
mod approval;
mod assistant;
mod explain;
mod frame;
pub mod gallery;
mod growth;
mod kit;
mod kit_parts;
mod notice;
mod plan;
mod programs;
mod quarantine;
mod result;
mod settings;
mod space;
mod system;
mod tips;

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
    /// A state that is no screen: it draws itself, and `fill` is not used.
    pub canvas: Option<Canvas>,
    /// The first button whose name has this message is pressed before the image: an item's row
    /// is shown open.
    pub open: Option<Msg>,
    /// After `open`, the first button whose name has this message is pressed too: a row inside
    /// what `open` opened.
    pub then_open: Option<Msg>,
    /// After `open`, the list is scrolled with the wheel until the first thing whose name has this
    /// message stands near the top.
    pub reveal: Option<Msg>,
    /// The row that `open` opened has the keyboard's focus.
    pub focused: bool,
    /// The quarantine holds [`crate::demo::held`], in a data folder of the state's own.
    pub held: bool,
    /// The pointer rests on the navigation's destination of this name, so that its tip is up.
    pub tip: Option<Msg>,
    /// With a tip: the image is taken this many seconds after the pointer arrived, with the
    /// drawing under way; none for the drawing's end.
    pub tip_at: Option<f32>,
    /// The buttons of these names are pressed one after the other before the image, after
    /// `open`: the assistant opened, moved or docked.
    pub presses: &'static [Msg],
    /// An agent is connected once the state is filled.
    pub agent: bool,
    /// An agent connects after the presses.
    pub late_agent: bool,
    /// After the presses, the button of this name is pressed with motion on, and the image is
    /// taken this many seconds later.
    pub flight: Option<(Msg, f32)>,
    /// How to connect an agent, or the request's box, stands above the Agent screen's list:
    /// rows of it may be out of the window.
    pub above: bool,
    /// After the presses, something is typed where the focus is, and then something happens.
    pub arrival: Option<Arrival>,
    /// The focus the set-up left in a field or on a button is taken away before the image.
    pub unfocus: bool,
}

/// What happens to a panel with a draft in it.
#[derive(Clone, Copy)]
pub struct Arrival {
    pub draft: fn(Lang) -> &'static str,
    pub arrives: fn(&Arc<AppCore>, Lang),
}

/// Draws a state that is no screen.
#[derive(Clone, Copy)]
pub struct Canvas {
    pub draw: fn(&mut egui::Ui, Lang),
    /// The interface time of the image, in seconds: what moves is drawn as it is then.
    pub at: f64,
}

impl State {
    /// A state drawn in the window's first size.
    pub fn new(name: &'static str, fill: Fill) -> State {
        State { name, size: [1120.0, 720.0], scale: 1.0, fill, canvas: None, open: None, then_open: None, reveal: None, focused: false, held: false, tip: None, tip_at: None, presses: &[], agent: false, late_agent: false, flight: None, above: false, arrival: None, unfocus: false }
    }

    /// A state drawn by `draw` alone, as it is after `at` seconds.
    pub fn canvas(name: &'static str, size: [f32; 2], at: f64, draw: fn(&mut egui::Ui, Lang)) -> State {
        State { size, canvas: Some(Canvas { draw, at }), ..State::new(name, |_, _| None) }
    }

    /// The state with the row of this name open.
    pub fn open(mut self, name: Msg) -> State {
        self.open = Some(name);
        self
    }

    /// The state with a row of this name open too, inside what `open` opened.
    pub fn then_open(mut self, name: Msg) -> State {
        self.then_open = Some(name);
        self
    }

    /// The state scrolled to what has this name.
    pub fn reveal(mut self, name: Msg) -> State {
        self.reveal = Some(name);
        self
    }

    /// The row of this name open, with the keyboard's focus on it.
    pub fn open_focused(mut self, name: Msg) -> State {
        self.focused = true;
        self.open(name)
    }

    /// The state with an agent connected.
    pub fn agent(mut self) -> State {
        self.agent = true;
        self
    }

    pub fn late_agent(mut self) -> State {
        self.late_agent = true;
        self
    }

    /// The state once `draft` was typed and `arrives` came.
    pub fn arrival(mut self, draft: fn(Lang) -> &'static str, arrives: fn(&Arc<AppCore>, Lang)) -> State {
        self.arrival = Some(Arrival { draft, arrives });
        self
    }

    pub fn unfocus(mut self) -> State {
        self.unfocus = true;
        self
    }

    pub fn above(mut self) -> State {
        self.above = true;
        self
    }

    pub fn flight(mut self, name: Msg, seconds: f32) -> State {
        self.flight = Some((name, seconds));
        self
    }

    /// The state after these buttons were pressed.
    pub fn press(mut self, names: &'static [Msg]) -> State {
        self.presses = names;
        self
    }

    /// The state with a quarantine that holds something.
    pub fn held(mut self) -> State {
        self.held = true;
        self
    }

    /// The state with the tip of the destination of this name up.
    pub fn tip(mut self, name: Msg) -> State {
        self.tip = Some(name);
        self
    }

    /// The tip as it is this many seconds after the pointer arrived.
    pub fn tip_at(mut self, seconds: f32) -> State {
        self.tip_at = Some(seconds);
        self
    }

    /// The same state again: it is drawn once for each language and theme.
    pub fn copy(&self) -> State {
        State { ..*self }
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
        ("settings", settings::states()),
        ("tips", tips::states()),
        ("assistant", assistant::states()),
        ("kit", kit::states()),
        ("kit-parts", kit_parts::states()),
    ]
    .into_iter()
    .flat_map(|(screen, states)| states.into_iter().map(move |s| (screen, s)))
    .collect()
}
