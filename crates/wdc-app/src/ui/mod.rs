//! The window. It reads the shared state each frame; egui redraws only on input or when a
//! worker asks for it, so an idle window uses no CPU.
//!
//! One file per screen; this one lays out the panels and chooses the screen.

mod agent;
mod approval;
mod assistant;
mod decide;
mod explain;
mod frame;
mod growth;
mod item;
pub mod kit;
mod list;
mod notice;
mod plan;
mod programs;
mod quarantine;
mod result;
mod settings;
mod shared;
mod space;
mod system;
mod tips;
mod tips_art;
mod zoom;

#[cfg(test)]
pub(crate) use kit::gutter;
#[cfg(test)]
pub(crate) use shared::{item_words, uncovered};
#[cfg(test)]
pub(crate) use assistant::Layout;

use std::sync::Arc;

use eframe::egui;

use crate::core::{AppCore, View};

/// How long a screen takes to rise into place, in seconds, and from how far below.
const ENTRANCE: f64 = 0.2;
const RISE: f32 = 8.0;

/// The part of `panel` between the page's two edges: the navigation dock's, on whole pixels. Every
/// screen starts and ends on them, an open request too, which has no dock. `panel` is as wide as
/// the window, or as what a docked assistant leaves of it.
fn page(ui: &egui::Ui, density: kit::Density, panel: egui::Rect) -> egui::Rect {
    let edges = frame::dock_edges(panel, density);
    let points = ui.ctx().pixels_per_point();
    let whole = |v: f32| (v * points).round() / points;
    egui::Rect::from_x_y_ranges(whole(edges.min)..=whole(edges.max), panel.y_range())
}

/// For a list in `ui`, which is as wide as the page or as its column: how wide its content is,
/// and how wide the list is with its scroll bar. At Regular the content ends on the edge and the
/// bar stands in the window's margin; smaller, where the margin does not hold the bar, the
/// content ends one gutter before the edge.
pub(in crate::ui) fn list_widths(ui: &egui::Ui) -> (f32, f32) {
    let (width, gutter) = (ui.available_width(), kit::gutter());
    let window = ui.ctx().viewport_rect().size();
    if kit::Density::of(window.x, window.y) == kit::Density::Regular {
        (width, width + gutter)
    } else {
        ((width - gutter).max(1.0), width)
    }
}

/// Whether a screen draws the page's title itself. It does not until its file says so:
///
/// ```ignore
/// impl Screen {
///     pub(in crate::ui) const OWNS_TITLE: bool = true;
/// }
/// ```
///
/// A type's own associated constant shadows the trait's, which is every screen's default.
// Once every screen opts in, the default is used by none.
#[allow(dead_code)]
trait GenericTitle {
    const OWNS_TITLE: bool = false;
}

impl<T> GenericTitle for T {}

/// Whether the screen of `view` draws its own title. Each path names its type: in a generic
/// function the default would be taken for all.
pub(crate) fn owns_title(view: View) -> bool {
    match view {
        View::Space => space::Screen::OWNS_TITLE,
        View::Growth => growth::Screen::OWNS_TITLE,
        View::Explain => explain::Screen::OWNS_TITLE,
        View::Plan => plan::Screen::OWNS_TITLE,
        View::Quarantine => quarantine::Screen::OWNS_TITLE,
        View::System => system::Screen::OWNS_TITLE,
        View::Programs => programs::Screen::OWNS_TITLE,
        View::Agent => agent::Screen::OWNS_TITLE,
        View::Settings => settings::Screen::OWNS_TITLE,
    }
}

pub struct WdcApp {
    core: Arc<AppCore>,
    // One per screen, so that a screen can keep interface state without editing this file.
    space: space::Screen,
    growth: growth::Screen,
    explain: explain::Screen,
    plan: plan::Screen,
    quarantine: quarantine::Screen,
    system: system::Screen,
    programs: programs::Screen,
    agent: agent::Screen,
    tips: tips::Tips,
    assistant: assistant::Assistant,
}

impl WdcApp {
    pub fn new(core: Arc<AppCore>) -> WdcApp {
        let ctx = core.context();
        kit::install(&ctx);
        // The app's own zoom keeps the window at 320x200 points at least.
        let double_click = crate::platform::double_click_delay();
        ctx.options_mut(|o| {
            o.zoom_with_keyboard = false;
            o.input_options.max_double_click_delay = double_click;
        });
        WdcApp {
            core,
            space: Default::default(),
            growth: Default::default(),
            explain: Default::default(),
            plan: Default::default(),
            quarantine: Default::default(),
            system: Default::default(),
            programs: Default::default(),
            agent: Default::default(),
            tips: Default::default(),
            assistant: Default::default(),
        }
    }
}

#[cfg(test)]
impl WdcApp {
    /// The height the open request's list was drawn with.
    pub(crate) fn list_height(&self) -> f32 {
        self.plan.list_height()
    }

    /// The part of the open request's list the latest frame showed.
    pub(crate) fn request_visible(&self) -> egui::Rect {
        self.plan.list_visible()
    }

    /// The height the open confirmation's list was drawn with.
    pub(crate) fn confirm_height(&self) -> f32 {
        self.quarantine.list_height()
    }

    /// The width the scroll bars of the open request's list and bar texts took.
    pub(crate) fn request_bars(&self) -> (f32, f32) {
        self.plan.bars()
    }

    /// The same for the open confirmation.
    pub(crate) fn confirm_bars(&self) -> (f32, f32) {
        self.quarantine.bars()
    }

    /// The width the notice panel's scroll bar took, when the panel was drawn.
    pub(crate) fn notice_bar(&self, ctx: &egui::Context) -> Option<f32> {
        ctx.data(|d| d.get_temp(egui::Id::unique(notice::BAR_TAKEN)))
    }

    /// The tip of the navigation the latest frame painted.
    pub(crate) fn tip(&self) -> Option<tips::Shown> {
        self.tips.shown()
    }

    /// Where the assistant's panel stands in the latest frame.
    pub(crate) fn assistant(&self) -> Layout {
        if self.assistant.is_open() {
            self.assistant.layout()
        } else {
            Layout::Closed
        }
    }

    /// The wake-up the assistant asked for in the latest frame.
    pub(crate) fn assistant_wake(&self) -> Option<std::time::Duration> {
        self.assistant.wake()
    }

    /// The part of the open confirmation's list the latest frame showed.
    pub(crate) fn confirm_visible(&self) -> egui::Rect {
        self.quarantine.list_visible()
    }
}

impl eframe::App for WdcApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl WdcApp {
    /// Draws the window into `ui`.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let core = self.core.clone();
        let lang = core.lang();
        kit::apply(ui, core.platform.read());
        zoom::handle(ui.ctx());

        // Before anything is drawn: a decision closes the assistant, F1 opens it.
        self.assistant.begin(ui.ctx(), &core, assistant::held_back(&core));

        // An open request has the window to itself: the strip, the notices and the request.
        let (view, request, confirm, entered) = {
            let s = core.shared.lock().unwrap();
            let request = s.approval.approval.as_ref().map(|a| a.id).filter(|_| s.view == View::Plan);
            let confirm = s.quarantine.confirm.as_ref().map(|c| c.id).filter(|_| s.view == View::Quarantine);
            (s.view, request, confirm, s.entered)
        };
        let on_request = request.is_some();
        // Asked before the navigation can change the view: the tips are told what this frame draws.
        let decided = tips::decision(&core);
        // The decision on screen, of either kind: their ids are counted apart.
        shared::watch_clicks(ui.ctx(), request.map(|id| (false, id)).or(confirm.map(|id| (true, id))), self.assistant.signature());

        let window = ui.ctx().viewport_rect().size();
        let density = kit::Density::of(window.x, window.y);
        let p = kit::Palette::of(ui);
        frame::strip(ui, lang, &core, on_request, confirm.is_some());
        // A docked assistant takes its width from the strip to the window's foot.
        let side = (!on_request && self.assistant.takes_the_side(density)).then(|| {
            let panel = egui::Panel::right("assistant-side")
                .frame(egui::Frame::new().fill(p.bg))
                .exact_size(assistant::Assistant::side_width())
                .resizable(false)
                .show_separator_line(false);
            panel.show(ui, |ui| ui.max_rect()).inner
        });
        notice::show(ui, lang, &core);

        // The entrance of a screen the person just opened; a request has none.
        let motion = !on_request && entered > 0 && core.platform.read().motion();
        let arrived = kit::motion::progress(ui, egui::Id::unique(("entrance", entered)), motion, ENTRANCE);

        if on_request {
            let (top, bottom) = match density {
                kit::Density::Regular => (4, 12),
                kit::Density::Compact => (2, 8),
                kit::Density::Tiny => (0, 4),
            };
            let frame = egui::Frame::new().fill(p.bg).inner_margin(egui::Margin { left: 0, right: 0, top, bottom });
            egui::CentralPanel::default().frame(frame).show(ui, |ui| {
                let area = page(ui, density, ui.max_rect());
                ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| self.plan.show(ui, lang, &core, area));
            });
            // No navigation: a tip that was up goes.
            self.assistant.show(ui.ctx(), lang, &core, true);
            self.tips.show(ui.ctx(), lang, &core, decided);
            return;
        }

        let held = assistant::held_back(&core);
        let tile = (core.prefs().assistant_shown && !held).then(|| frame::Tile {
            open: self.assistant.is_open(),
            connected: core.control.state().client.is_some(),
        });
        let used = frame::navigation(ui, lang, &core, view, &mut self.tips, tile);
        if used.chosen {
            self.assistant.chose(ui.ctx());
        }
        self.assistant.tile_drawn(used.tile);
        if used.tile_pressed {
            self.assistant.toggle(ui.ctx(), &core);
        }
        // Before any screen reads the key.
        self.assistant.escape(ui.ctx(), &core);
        let free = ui.available_rect_before_wrap();
        let layout = self.assistant.lay(ui.ctx(), free, side, frame::dock_edges(free, density));

        let margin = egui::Margin { left: 0, right: 0, top: density.pick(12, 4, 2), bottom: 0 };
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg).inner_margin(margin)).show(ui, |ui| {
            let mut area = page(ui, density, ui.max_rect());
            // It rises into place; all of it is readable on the way.
            area.min.y += (1.0 - arrived) * RISE;
            // Beside the assistant the screen ends before it; where it stands in the screen's
            // place, nothing of the screen is drawn, for Tab and a screen reader too.
            match layout {
                assistant::Layout::Beside(at) => area.max.x = area.max.x.min((at.left() - assistant::APART).floor()),
                assistant::Layout::Fill(_) => return covered_screen(&core, view),
                assistant::Layout::Docked(_) if density != kit::Density::Regular => return covered_screen(&core, view),
                _ => {}
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                // A screen that owns its title draws it, over a confirmation too.
                if !owns_title(view) {
                    let title = lang.t(frame::title(view));
                    kit::text::title(ui, density, title, Default::default());
                    ui.add_space(density.pick(12.0, 4.0, 2.0));
                }
                match view {
                    View::Growth => self.growth.show(ui, lang, &core),
                    View::System => self.system.show(ui, lang, &core),
                    View::Programs => self.programs.show(ui, lang, &core),
                    View::Explain => self.explain.show(ui, lang, &core),
                    View::Plan => self.plan.show(ui, lang, &core, area),
                    View::Quarantine => self.quarantine.show(ui, lang, &core, area),
                    View::Space => self.space.show(ui, lang, &core),
                    View::Agent => self.agent.show(ui, lang, &core),
                    View::Settings => settings::show(ui, lang, &core),
                }
            });
        });
        // After the screen: what it did may be a decision.
        self.assistant.show(ui.ctx(), lang, &core, assistant::held_back(&core));
        // Last: it knows what this frame shows.
        self.tips.show(ui.ctx(), lang, &core, decided);
    }
}

/// A screen the assistant stands in the place of was not drawn: no list of it counts as having
/// stood where the person could read it.
#[allow(unused_variables)]
fn covered_screen(core: &AppCore, view: View) {
    // GUARD-BEGIN(restore-filled)
    if view == View::Quarantine {
        core.shared.lock().unwrap().quarantine.listed = None;
    }
    // GUARD-END(restore-filled)
}

#[cfg(test)]
mod tests {
    use super::GenericTitle;

    struct Drawn;
    struct Owns;

    impl Owns {
        const OWNS_TITLE: bool = true;
    }

    #[test]
    fn a_screen_owns_its_title_only_where_it_says_so() {
        assert_eq!((Drawn::OWNS_TITLE, Owns::OWNS_TITLE), (false, true));
    }
}
