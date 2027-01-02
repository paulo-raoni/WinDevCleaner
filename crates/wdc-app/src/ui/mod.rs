//! The window. It reads the shared state each frame; egui redraws only on input or when a
//! worker asks for it, so an idle window uses no CPU.
//!
//! One file per screen; this one lays out the panels and chooses the screen.

mod agent;
mod approval;
mod ask;
mod assistant;
mod decide;
mod explain;
mod frame;
mod growth;
mod item;
pub mod kit;
mod left_out;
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
mod talk;
mod tips;
mod tips_art;
mod zoom;

#[cfg(test)]
pub(crate) use kit::gutter;
#[cfg(test)]
pub(crate) use shared::{item_words, uncovered};
#[cfg(test)]
pub(crate) use assistant::Layout;
pub(crate) use zoom::SMALLEST_WINDOW;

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
    /// The focus goes to the balloon of the screen that is drawn next.
    to_balloon: bool,
    /// Windows' scale when the window was last given its smallest size.
    minimum_for: Option<f32>,
}

impl WdcApp {
    pub fn new(core: Arc<AppCore>) -> WdcApp {
        let ctx = core.context();
        kit::install(&ctx);
        ctx.add_plugin(shared::SecondClicks);
        ctx.add_plugin(shared::PlainText);
        ctx.add_plugin(crate::savings::TextureCap(crate::savings::get()));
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
            to_balloon: false,
            minimum_for: None,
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
        self.screens(ui);
        shared::watch_assistant(ui.ctx(), self.assistant.signature());
    }

    fn screens(&mut self, ui: &mut egui::Ui) {
        let core = self.core.clone();
        let lang = core.lang();
        kit::apply(ui, core.platform.read());
        ask::take(ui.ctx(), 0.0);
        zoom::keep_minimum(ui.ctx(), &mut self.minimum_for);
        zoom::handle(ui.ctx());

        // The conversation, copied once a frame at the most, and only for the panel or the tile.
        let held = assistant::held_back(&core);
        let mut talk = (!held && (self.assistant.is_open() || core.prefs().assistant_shown)).then(|| core.conversation());

        // Before anything is drawn: a decision closes the assistant, F1 opens it.
        self.assistant.begin(ui.ctx(), &core, talk.as_ref(), held);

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

        // Another screen drops what a balloon asked of the Agent screen; Settings, opened from
        // it, is on the way back to it.
        let from_agent = view == View::Settings && core.shared.lock().unwrap().settings_from == View::Agent;
        if view != View::Agent && !from_agent {
            self.agent.leave();
        }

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
            let _ = self.assistant.show(ui.ctx(), lang, &core, None, true);
            self.tips.show(ui.ctx(), lang, &core, decided);
            return;
        }

        let held = assistant::held_back(&core);
        let tile = (core.prefs().assistant_shown && !held).then(|| frame::Tile {
            open: self.assistant.is_open(),
            connected: core.control.state().client.is_some(),
            new_replies: talk.as_ref().map_or(0, |t| self.assistant.new_replies(t)),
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

        // A balloon for every screen but Settings, where the panel does not hold it: not in the
        // smallest window, and not where the request stands on the screen already.
        let balloon = (!held
            && view != View::Settings
            && density != kit::Density::Tiny
            && !self.assistant.is_open()
            && !(view == View::Agent && self.agent.holds_request()))
        .then(|| ask::Balloon { view, tail: used.tile.map(|t| t.center().x), focus: std::mem::take(&mut self.to_balloon) });
        // Where the screen's balloon was, if it was pressed.
        let mut pressed = None;
        let mut back = None;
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
            // The screen ends above the balloon's row; Space shares it with its buttons.
            let row = balloon.filter(|_| view != View::Space);
            if row.is_some() {
                area.max.y -= ask::row_height(density);
                ask::take(ui.ctx(), ask::row_height(density));
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                if row.is_some() {
                    let mut clip = ui.clip_rect();
                    clip.max.y = clip.max.y.min(area.max.y + 4.0);
                    ui.set_clip_rect(clip);
                }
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
                    View::Space => {
                        pressed = self.space.show(ui, lang, &core, balloon.as_ref()).map(|at| (view, at));
                    }
                    View::Agent => back = self.agent.show(ui, lang, &core),
                    View::Settings => settings::show(ui, lang, &core),
                }
            });
            // After the screen's own controls, also in the order of Tab. What the screen did may
            // be a decision.
            if let Some(balloon) = row.filter(|_| !assistant::held_back(&core)) {
                let edges = egui::Rangef::new(area.min.x, area.max.x);
                pressed = balloon.show_in_row(ui, lang, density, area.max.y, edges).map(|at| (view, at));
            }
        });
        // After the screen: what it did may be a decision.
        let held = assistant::held_back(&core);
        if !held && self.assistant.is_open() && talk.is_none() {
            talk = Some(core.conversation());
        }
        let in_panel = self.assistant.show(ui.ctx(), lang, &core, talk.as_ref(), held);
        if let Some((view, at)) = pressed.or(in_panel) {
            self.balloon_pressed(ui.ctx(), &core, view, at, used.tile);
        }
        if let Some(to) = back {
            self.not_now(ui.ctx(), &core, to);
        }
        // Last: it knows what this frame shows.
        self.tips.show(ui.ctx(), lang, &core, decided);
    }
}

impl WdcApp {
    /// A balloon of the screen `view`, at `at`, was pressed: with an agent connected the request
    /// is ready to copy in the panel; with none, on the Agent screen with the way to connect one.
    fn balloon_pressed(&mut self, ctx: &egui::Context, core: &Arc<AppCore>, view: View, at: egui::Rect, tile: Option<egui::Rect>) {
        let connected = core.control.state().client.is_some();
        let to = if connected { tile } else { ctx.read_response(frame::destination_id(View::Agent)).map(|r| r.rect) };
        if connected {
            let folder = ask::folder(core, view);
            self.assistant.ask(ctx, view, folder);
        } else {
            self.assistant.leave();
            self.agent.ask(view, ask::request(core.lang(), core, view, false));
            core.set_view(View::Agent);
        }
        self.assistant.fly(ctx, core, view, at, to);
        self.assistant.count_asked();
        ctx.request_repaint();
    }

    /// "Not now": back to the screen the request was asked on, the focus on its balloon; where
    /// it has none, on the navigation.
    fn not_now(&mut self, ctx: &egui::Context, core: &Arc<AppCore>, to: View) {
        self.agent.leave();
        if matches!(to, View::Quarantine | View::Plan) {
            core.refresh_quarantine();
        }
        core.set_view(to);
        let window = ctx.viewport_rect().size();
        if kit::Density::of(window.x, window.y) == kit::Density::Tiny || self.assistant.is_open() {
            ctx.memory_mut(|m| m.request_focus(frame::destination_id(to)));
        } else {
            self.to_balloon = true;
        }
        self.assistant.count_asked();
        ctx.request_repaint();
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
