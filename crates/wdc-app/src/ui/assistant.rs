//! The assistant at hand: the panel with the app's own written help, opened by the tile "Help"
//! beside the navigation or by F1. It floats over the screen, which narrows so that nothing of it
//! is under the panel at its default place, or docks at the right. It is never there while the
//! person decides, and nothing under it counts as seen.
//!
//! The window calls, in this order: [`Assistant::begin`] before anything is drawn,
//! [`Assistant::escape`] before any screen, [`Assistant::lay`] once the navigation is drawn and
//! [`Assistant::show`] after the screen.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, pos2, vec2, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo};
use wdc_core::i18n::{Lang, Msg};

use super::ask::{self, Balloon};
use super::frame::{destination_id, dock_margin};
use super::kit::widgets::{focus_ring, Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use super::shared::{second_click, take_repeats};
use super::talk::{self, Did, Talking};
use super::tips;
use crate::core::talk::Snapshot;
use crate::core::{AppCore, View};
use wdc_core::talk::{Phase, Sent};

/// The panel's width where it floats or docks, and its height at the most.
const WIDTH: f32 = 340.0;
const NARROW: f32 = 270.0;
const HEIGHT: f32 = 440.0;
/// What a screen beside the panel ends before it, and the least it is narrowed to: where less
/// would be left, the panel fills the screen's place.
pub(super) const APART: f32 = 12.0;
pub(super) const LEAST_SCREEN: f32 = 300.0;
/// What an arrow key moves the panel by.
const STEP: f32 = 24.0;
/// What the words of the body stand inside a question's focus ring, and the room between the ring
/// and an answer under it.
const INSET: f32 = 8.0;
const UNDER_RING: f32 = 10.0;
/// The seconds from and to the tile, and a balloon's flight to it.
const MOTION: f64 = 0.24;
const FLIGHT: f64 = 0.26;

/// The panel's font of `style`: none of its texts is under 14 points but in the smallest window.
fn font(style: Text, d: Density) -> egui::FontId {
    let mut font = style.font(d);
    if d != Density::Tiny {
        font.size = font.size.max(14.0);
    }
    font
}

/// Words of the body, on the left edge of the questions' words.
fn inset<R>(ui: &mut Ui, inside: impl FnOnce(&mut Ui) -> R) -> R {
    let margin = egui::Margin { left: INSET as i8, right: INSET as i8, top: 0, bottom: 0 };
    egui::Frame::new().inner_margin(margin).show(ui, inside).inner
}

/// A line across what is being drawn.
fn rule(ui: &mut Ui, p: Palette) {
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, p.border));
}

/// The layer of the panel, and the widgets that are found by id.
pub(super) fn panel_id() -> egui::Id {
    egui::Id::unique("assistant-panel")
}

pub(super) fn tile_id() -> egui::Id {
    egui::Id::unique("assistant-tile")
}

fn part(name: &str) -> egui::Id {
    panel_id().with(name)
}

fn menu_id() -> egui::Id {
    part("menu")
}

/// What this frame puts over the screen, for [`covers`].
fn covering() -> egui::Id {
    part("covering")
}

/// Whether the panel meets `visible`: where this frame puts it, or where egui last had its layer
/// while that layer is still among the shown ones (egui keeps the rect of a closed area, which
/// counts for nothing).
pub(super) fn covers(ctx: &egui::Context, visible: Rect) -> bool {
    let planned: Vec<Rect> = ctx.data(|d| d.get_temp(covering())).unwrap_or_default();
    if planned.iter().any(|r| r.intersects(visible)) {
        return true;
    }
    let shown = ctx.memory(|m| m.areas().visible_layer_ids());
    shown.iter().any(|l| l.id == panel_id()) && ctx.memory(|m| m.area_rect(panel_id())).is_some_and(|r| r.intersects(visible))
}

/// Whether the person decides, or the quarantine is at work on what they decided: then there is
/// no assistant at all.
pub(super) fn held_back(core: &AppCore) -> bool {
    #[allow(unused_mut, unused_assignments)]
    let mut held = false;
    // GUARD-BEGIN(assistant-decision)
    held = tips::decision(core) || {
        let s = core.shared.lock().unwrap();
        s.view == View::Quarantine && (s.quarantine.preparing() || s.quarantine.busy)
    };
    // GUARD-END(assistant-decision)
    held
}

/// Where the panel stands in this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Layout {
    Closed,
    /// At its default place: the screen ends before it.
    Beside(Rect),
    /// Moved by hand, over the screen.
    Over(Rect),
    /// In place of the screen, which is not drawn.
    Fill(Rect),
    /// At the right, the screen and the navigation in what is left, or in place of the screen.
    Docked(Rect),
}

impl Layout {
    fn rect(self) -> Option<Rect> {
        match self {
            Layout::Closed => None,
            Layout::Beside(r) | Layout::Over(r) | Layout::Fill(r) | Layout::Docked(r) => Some(r),
        }
    }
}

/// What tells whether the panel is where it was, for the second click of a double click.
pub(super) type Signature = (bool, bool, Option<(i32, i32)>, u32);

/// A request ready to copy in the panel: the screen it was asked on and the folder Explain had
/// on view then, which it names.
#[derive(Clone)]
struct Ready {
    view: View,
    folder: Option<String>,
}

#[derive(Default)]
pub(super) struct Assistant {
    open: bool,
    docked: bool,
    /// Where the person moved it, its top left corner.
    place: Option<egui::Pos2>,
    /// The question whose answer is open.
    question: Option<(View, usize)>,
    /// The latest use of it, in the frames' time.
    used: f64,
    /// The pointer was over it in the latest frame.
    over: bool,
    /// The person's changes of screen, as last seen.
    entered: u64,
    /// Whether the tile was to be shown, and after how long it closes by itself, as last seen.
    shown_setting: Option<bool>,
    closes_setting: Option<Option<u64>>,
    /// Where it stood last, and where the tile did.
    at: Option<Rect>,
    tile_at: Option<Rect>,
    /// Its widgets, and whether one of them had the focus in the latest frame.
    ids: Vec<egui::Id>,
    focus_in: bool,
    focused: Option<egui::Id>,
    /// The focus goes to its first question.
    wants_focus: bool,
    /// Escape did something here and is still held: its repeats are nobody's.
    held_escape: bool,
    kept_focus: Option<egui::Id>,
    /// Since when, from where and to where it moves.
    moving: Option<(f64, Rect, Rect)>,
    drawn: bool,
    /// The wake-up asked in the latest frame, for the moment it closes by itself.
    wake: Option<Duration>,
    layout: Option<Layout>,
    /// The request a balloon put in the panel.
    ready: Option<Ready>,
    /// It was copied; and the focus goes to "Copy".
    copied: bool,
    ready_focus: bool,
    /// The presses that asked something, or took the person back from asking.
    asked: u32,
    /// A balloon on its way: since when, from where, to where and whose.
    flight: Option<(f64, Rect, Rect, View)>,
    /// The conversation with the agent.
    talk: Talking,
}

impl Assistant {
    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    /// The replies that came while the panel was closed.
    pub(super) fn new_replies(&self, talk: &Snapshot) -> usize {
        if self.open {
            0
        } else {
            self.talk.new_replies(talk)
        }
    }

    #[cfg(test)]
    pub(super) fn layout(&self) -> Layout {
        self.layout.unwrap_or(Layout::Closed)
    }

    #[cfg(test)]
    pub(super) fn wake(&self) -> Option<Duration> {
        self.wake
    }

    pub(super) fn signature(&self) -> Signature {
        let place = self.place.map(|p| (p.x.round() as i32, p.y.round() as i32));
        (self.open, self.docked && self.open, place.filter(|_| self.open), self.asked)
    }

    /// Whether it takes a part of the window's width at the right, at this size.
    pub(super) fn takes_the_side(&self, d: Density) -> bool {
        self.open && self.docked && d == Density::Regular
    }

    pub(super) fn side_width() -> f32 {
        WIDTH
    }

    /// Looks at what came since the last frame, before anything is drawn: a decision closes the
    /// panel, F1 opens and closes it, and a floating one left alone closes by itself.
    pub(super) fn begin(&mut self, ctx: &egui::Context, core: &Arc<AppCore>, talk: Option<&Snapshot>, held: bool) {
        ctx.data_mut(|d| d.insert_temp(covering(), Vec::<Rect>::new()));
        let now = ctx.input(|i| i.time);
        let prefs = core.prefs();
        let (entered, view) = {
            let s = core.shared.lock().unwrap();
            (s.entered, s.view)
        };
        let changed_screen = std::mem::replace(&mut self.entered, entered) != entered;
        let hidden = self.shown_setting.replace(prefs.assistant_shown) == Some(true) && !prefs.assistant_shown;

        // F1 once for each press, also where it does nothing.
        let f1 = ctx.input_mut(|i| {
            let mut pressed = false;
            i.events.retain(|e| match e {
                egui::Event::Key { key: egui::Key::F1, pressed: down, repeat, modifiers, .. } if modifiers.is_none() => {
                    pressed |= *down && !*repeat;
                    false
                }
                _ => true,
            });
            pressed
        });

        // Another screen drops the request, and so does another folder on Explain: it names one.
        if self.ready.as_ref().is_some_and(|r| r.view != view || r.folder != ask::folder(core, view)) {
            self.ready = None;
        }
        if held {
            // It goes without moving the focus: what the person decides has its own.
            if self.open || self.moving.is_some() || self.flight.is_some() {
                self.forget();
                ctx.request_repaint();
            }
            return;
        }
        if hidden && self.open {
            self.close(ctx, core, view);
        }
        if changed_screen {
            self.chose(ctx);
        }
        if f1 {
            self.toggle(ctx, core);
        }
        // Another time to close by itself starts afresh.
        if self.closes_setting.replace(prefs.assistant_closes).is_some_and(|was| was != prefs.assistant_closes) {
            self.used = now;
        }
        if !self.open {
            return;
        }
        self.note_use(ctx, now);
        // In place of the screen it does not close by itself, as docked: only while it floats.
        if matches!(self.layout, Some(Layout::Fill(_))) {
            self.used = now;
        }
        // A message under way or a draft holds it open, and its time starts when that ends.
        let busy = talk.is_some_and(|t| self.talk.pending(t));
        if std::mem::replace(&mut self.talk.was_pending, busy) || busy {
            self.used = now;
        }
        let Some(minutes) = prefs.assistant_closes else { return };
        if !self.docked && !self.over && now - self.used >= minutes as f64 * 60.0 - 1e-3 {
            self.close(ctx, core, view);
        }
    }

    /// Any press, key or scroll in it starts the time again, and so do an action of assistive
    /// technology on it and the pointer leaving it.
    fn note_use(&mut self, ctx: &egui::Context, now: f64) {
        let at = self.at.unwrap_or(Rect::NOTHING);
        let (pointer, down, origin, events) =
            ctx.input(|i| (i.pointer.latest_pos(), i.pointer.any_down(), i.pointer.press_origin(), i.events.clone()));
        let in_menu = egui::Popup::is_id_open(ctx, menu_id());
        let over = in_menu || pointer.is_some_and(|p| at.contains(p)) || (down && origin.is_some_and(|p| at.contains(p)));
        let used = events.iter().any(|e| match e {
            egui::Event::PointerButton { pos, .. } => at.contains(*pos),
            egui::Event::MouseWheel { .. } => over,
            egui::Event::Key { .. } => self.focus_in,
            egui::Event::AccessKitActionRequest(r) => self.ids.iter().any(|id| id.accesskit_id() == r.target_node),
            _ => false,
        });
        if used || over || self.over {
            self.used = now;
        }
        self.over = over;
    }

    /// By the tile and by F1.
    pub(super) fn toggle(&mut self, ctx: &egui::Context, core: &Arc<AppCore>) {
        let view = core.shared.lock().unwrap().view;
        if self.open {
            self.close(ctx, core, view);
        } else {
            self.open = true;
            // A place is for one opening.
            (self.docked, self.place, self.question, self.ready) = (false, None, None, None);
            self.used = ctx.input(|i| i.time);
            self.over = false;
            self.wants_focus = true;
            self.at = None;
            self.moves(ctx, core, true);
        }
        ctx.request_repaint();
    }

    /// Closes it, and gives the focus to the tile if the panel had it.
    fn close(&mut self, ctx: &egui::Context, core: &Arc<AppCore>, view: View) {
        if !self.open {
            return;
        }
        if self.focus_in {
            let to = if core.prefs().assistant_shown {
                tile_id()
            } else {
                destination_id(match view {
                    View::Settings => core.shared.lock().unwrap().settings_from,
                    other => other,
                })
            };
            ctx.memory_mut(|m| m.request_focus(to));
        }
        self.moves(ctx, core, false);
        egui::Popup::close_id(ctx, menu_id());
        (self.open, self.docked, self.focus_in, self.wants_focus, self.over) = (false, false, false, false, false);
        (self.ready, self.ready_focus) = (None, false);
        self.talk.not_shown();
        ctx.request_repaint();
    }

    /// Closed with nothing left: no motion and no focus.
    fn forget(&mut self) {
        (self.open, self.docked, self.focus_in, self.wants_focus, self.over) = (false, false, false, false, false);
        (self.moving, self.held_escape, self.kept_focus) = (None, false, None);
        (self.ready, self.ready_focus, self.flight) = (None, false, None);
        self.talk.forget();
        self.ids.clear();
    }

    /// A press asked something, or took the person back from asking: what was under it has
    /// changed, and the second click of a double click answers nothing.
    pub(super) fn count_asked(&mut self) {
        self.asked += 1;
    }

    /// Opens with the request of the screen `view` ready to copy, where an agent is connected.
    pub(super) fn ask(&mut self, ctx: &egui::Context, view: View, folder: Option<String>) {
        if !self.open {
            self.open = true;
            (self.docked, self.place, self.question, self.over, self.at) = (false, None, None, false, None);
        }
        (self.ready, self.copied, self.ready_focus, self.wants_focus) = (Some(Ready { view, folder }), false, true, false);
        self.used = ctx.input(|i| i.time);
        ctx.request_repaint();
    }

    /// Closes it at once, where a balloon takes the person to another screen.
    pub(super) fn leave(&mut self) {
        self.forget();
    }

    /// A copy of the balloon goes from `from` to `to`, where Windows allows motion and the tile
    /// is shown. It only says where to look: the press has already acted.
    pub(super) fn fly(&mut self, ctx: &egui::Context, core: &Arc<AppCore>, view: View, from: Rect, to: Option<Rect>) {
        self.flight = None;
        let Some(to) = to.filter(|_| core.platform.read().motion() && core.prefs().assistant_shown) else { return };
        // The panel's own outline would be a second thing on its way.
        self.moving = None;
        self.flight = Some((ctx.input(|i| i.time), from, to, view));
        ctx.request_repaint();
    }

    fn flying(&self, now: f64) -> Option<(f32, Rect, View)> {
        let (since, from, to, view) = self.flight?;
        let t = ((now - since) / FLIGHT).max(0.0);
        if t >= 1.0 {
            return None;
        }
        let t = super::kit::motion::eased(t);
        Some((t, Rect::from_min_max(from.min.lerp(to.min, t), from.max.lerp(to.max, t)), view))
    }

    /// The motion from the tile, or back to it.
    fn moves(&mut self, ctx: &egui::Context, core: &Arc<AppCore>, opening: bool) {
        self.moving = None;
        if !core.platform.read().motion() || !core.prefs().assistant_shown {
            return;
        }
        let now = ctx.input(|i| i.time);
        let Some(tile) = self.tile_at else { return };
        // Where it is to stand is known once it is laid out.
        let panel = self.at.unwrap_or(Rect::NOTHING);
        self.moving = Some(if opening { (now, tile, Rect::NOTHING) } else { (now, panel, tile) });
        if !opening && !panel.is_positive() {
            self.moving = None;
        }
    }

    /// The person chose a destination or the gear: where the panel stands in place of the screen,
    /// the screen comes back.
    pub(super) fn chose(&mut self, ctx: &egui::Context) {
        let window = ctx.viewport_rect().size();
        match (self.layout, self.docked) {
            (Some(Layout::Docked(_)), true) if Density::of(window.x, window.y) != Density::Regular => {
                // It floats from now: its time starts.
                self.docked = false;
                self.used = ctx.input(|i| i.time);
            }
            (Some(Layout::Fill(_)), false) => self.forget(),
            _ => {}
        }
    }

    pub(super) fn tile_drawn(&mut self, rect: Option<Rect>) {
        self.tile_at = rect;
    }

    /// Escape, before any screen is drawn: it closes the grip's menu, else the panel if the
    /// focus was in it, and then does nothing else for as long as the key is held.
    pub(super) fn escape(&mut self, ctx: &egui::Context, core: &Arc<AppCore>) {
        let repeated = take_repeats(ctx, &mut self.held_escape);
        let pressed = |ctx: &egui::Context| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut done = false;
        if self.open && egui::Popup::is_id_open(ctx, menu_id()) {
            if pressed(ctx) {
                egui::Popup::close_id(ctx, menu_id());
                self.kept_focus = Some(part("grip"));
                done = true;
            }
        } else if self.open && self.focus_in && pressed(ctx) {
            let view = core.shared.lock().unwrap().view;
            self.close(ctx, core, view);
            self.kept_focus = ctx.memory(|m| m.focused());
            done = true;
        }
        self.held_escape |= done;
        if let Some(id) = self.kept_focus.filter(|_| done || repeated) {
            ctx.memory_mut(|m| m.request_focus(id));
        }
    }

    /// Where the panel stands, once the navigation is drawn: `free` is what is left of the window
    /// for the screen, `side` what the docked panel took and `edges` the page's two edges there.
    pub(super) fn lay(&mut self, ctx: &egui::Context, free: Rect, side: Option<Rect>, edges: egui::Rangef) -> Layout {
        let window = ctx.viewport_rect();
        let d = Density::of(window.width(), window.height());
        let layout = if !self.open {
            Layout::Closed
        } else if let Some(side) = side.filter(|_| self.takes_the_side(d)) {
            Layout::Docked(side)
        } else {
            let filled = Rect::from_x_y_ranges(edges, free.y_range());
            let margin = dock_margin(d);
            let width = if d == Density::Regular { WIDTH } else { NARROW };
            let beside = free.right() - margin - width - APART - edges.min;
            if self.docked && d != Density::Regular {
                Layout::Docked(filled)
            } else if d == Density::Tiny || beside < LEAST_SCREEN {
                Layout::Fill(filled)
            } else {
                let gap = d.pick(8.0, 4.0, 4.0);
                let height = HEIGHT.min(free.height() - 2.0 * gap).max(1.0);
                let size = vec2(width, height);
                let home = pos2(free.right() - margin - width, free.bottom() - gap - height);
                match self.place {
                    Some(at) => {
                        let at = pos2(
                            at.x.min(free.right() - width).max(free.left()),
                            at.y.min(free.bottom() - height).max(free.top()),
                        );
                        self.place = Some(at);
                        Layout::Over(Rect::from_min_size(at, size))
                    }
                    None => Layout::Beside(Rect::from_min_size(home, size)),
                }
            }
        };
        self.layout = Some(layout);
        self.at = layout.rect().or(self.at);
        // The panel's own rect, for the end of its way that was not known yet.
        if let (Some((_, _, to)), Some(rect)) = (&mut self.moving, layout.rect()) {
            if !to.is_positive() {
                *to = rect;
            }
        }
        let now = ctx.input(|i| i.time);
        let outline = self.ghost(now).map(|(_, rect)| rect);
        #[allow(unused_mut)]
        let mut planned: Vec<Rect> = layout.rect().into_iter().chain(outline).collect();
        // GUARD-BEGIN(flight-cover)
        planned.extend(self.flying(now).map(|f| f.1));
        // GUARD-END(flight-cover)
        ctx.data_mut(|d| d.insert_temp(covering(), planned));
        layout
    }

    /// The outline on its way, and how far it has come.
    fn ghost(&self, now: f64) -> Option<(f32, Rect)> {
        let (since, from, to) = self.moving?;
        let t = ((now - since) / MOTION).max(0.0);
        if t >= 1.0 || !from.is_positive() || !to.is_positive() {
            return None;
        }
        let t = super::kit::motion::eased(t);
        Some((t, Rect::from_min_max(from.min.lerp(to.min, t), from.max.lerp(to.max, t))))
    }

    /// Draws the panel after the screen. `held` is what a second reading says, after what the
    /// screen did. Returns where its balloon was, if it was pressed.
    pub(super) fn show(&mut self, ctx: &egui::Context, lang: Lang, core: &Arc<AppCore>, talk: Option<&Snapshot>, held: bool) -> Option<(View, Rect)> {
        let layout = self.layout.unwrap_or(Layout::Closed);
        let was = std::mem::replace(&mut self.drawn, false);
        if held {
            (self.moving, self.flight) = (None, None);
            ctx.data_mut(|d| d.insert_temp(covering(), Vec::<Rect>::new()));
        }
        let mut pressed = None;
        if let Some((rect, talk)) = layout.rect().filter(|_| self.open && !held).zip(talk) {
            self.drawn = true;
            self.talk.shown(talk);
            pressed = self.panel(ctx, lang, core, talk, layout, rect);
        } else if !self.open {
            self.ids.clear();
        }
        if !self.drawn {
            self.talk.not_shown();
        }
        // The frame after it went still has its layer: one more, so that what was under it counts.
        if was && !self.drawn {
            ctx.request_repaint();
        }
        let now = ctx.input(|i| i.time);
        if let Some((_, rect)) = self.ghost(now) {
            let layer = egui::LayerId::new(egui::Order::Foreground, part("ghost"));
            let p = Palette::of_window(ctx);
            ctx.layer_painter(layer).rect_stroke(rect, 14.0, Stroke::new(1.5, p.teal), StrokeKind::Inside);
            ctx.request_repaint();
        } else if self.moving.is_some_and(|(since, ..)| now - since >= MOTION) {
            self.moving = None;
            ctx.data_mut(|d| d.insert_temp(covering(), layout.rect().into_iter().collect::<Vec<Rect>>()));
            ctx.request_repaint();
        }
        if let Some((_, rect, view)) = self.flying(now) {
            flight_copy(ctx, lang, view, rect);
            ctx.request_repaint();
        } else if self.flight.take().is_some() {
            ctx.data_mut(|d| d.insert_temp(covering(), layout.rect().into_iter().collect::<Vec<Rect>>()));
            ctx.request_repaint();
        }
        self.follow_focus(ctx, layout);
        // One wake-up, for the moment it closes by itself.
        self.wake = None;
        let busy = talk.is_some_and(|t| self.talk.pending(t));
        if self.drawn && !busy && !self.docked && !self.over && !matches!(layout, Layout::Fill(_)) {
            if let Some(minutes) = core.prefs().assistant_closes {
                let left = (minutes as f64 * 60.0 - (now - self.used)).max(0.0);
                self.wake = Some(Duration::from_secs_f64(left));
                ctx.request_repaint_after(Duration::from_secs_f64(left));
            }
        }
        pressed
    }

    /// Where a moved panel covers a control that gains the focus, it goes back to its place.
    fn follow_focus(&mut self, ctx: &egui::Context, layout: Layout) {
        let focused = ctx.memory(|m| m.focused());
        self.focus_in = self.drawn && focused.is_some_and(|id| self.ids.contains(&id));
        let gained = focused.filter(|_| focused != self.focused);
        self.focused = focused;
        let Layout::Over(panel) = layout else { return };
        let Some(id) = gained.filter(|id| !self.ids.contains(id) && self.drawn) else { return };
        let covered = ctx.read_response(id).is_some_and(|r| r.rect.intersects(panel));
        if covered {
            self.place = None;
            ctx.request_repaint();
        }
    }

    fn panel(&mut self, ctx: &egui::Context, lang: Lang, core: &Arc<AppCore>, talk: &Snapshot, layout: Layout, rect: Rect) -> Option<(View, Rect)> {
        let window = ctx.viewport_rect();
        let d = Density::of(window.width(), window.height());
        let p = Palette::of_window(ctx);
        let side = matches!(layout, Layout::Docked(_)) && d == Density::Regular;
        let fills = matches!(layout, Layout::Fill(_)) || (matches!(layout, Layout::Docked(_)) && !side);
        let area = egui::Area::new(panel_id())
            .order(egui::Order::Middle)
            .fixed_pos(rect.min)
            .constrain(false)
            .movable(false)
            .fade_in(false);
        let (view, current) = {
            let s = core.shared.lock().unwrap();
            let view = match s.view {
                View::Settings => s.settings_from,
                other => other,
            };
            (view, s.view)
        };
        let mut pressed = None;
        area.show(ctx, |ui| {
            ui.set_min_size(rect.size());
            ui.set_max_size(rect.size());
            ui.set_clip_rect(window);
            ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
                n.set_role(Role::Dialog);
                n.set_label(lang.t(Msg::AssistTitle));
                let at = |v: f32| f64::from(v);
                n.set_bounds(egui::accesskit::Rect { x0: at(rect.left()), y0: at(rect.top()), x1: at(rect.right()), y1: at(rect.bottom()) });
            });
            // What is under it takes nothing from the pointer. No focus: a ground is no stop of Tab.
            ui.interact(rect, part("ground"), Sense::CLICK | Sense::DRAG);
            let radius = if side { 0.0 } else { d.pick(14.0, 11.0, 10.0) };
            if !side && !p.high_contrast {
                let shadow = egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(80) };
                ui.painter().add(shadow.as_shape(rect, radius));
            }
            ui.painter().rect_filled(rect, radius, p.card);
            if side {
                ui.painter().vline(rect.left() + 0.5, rect.y_range(), Stroke::new(1.0, p.border));
            } else {
                ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, p.border), StrokeKind::Inside);
            }
            self.ids.clear();
            let inner = rect.shrink(1.0);
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
            ui.set_clip_rect(inner);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let bar = d.pick(54.0, 36.0, 32.0);
            let talking = talk::talking(talk);
            // In place of the screen the notices can take half the height: the bar scrolls too.
            // In a conversation it stays where there is room for it above the field.
            let bar_scrolls = fills && !(talking && rect.height() >= 240.0);
            if !bar_scrolls {
                self.bar(&mut ui, lang, core, d, layout, bar);
                let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, p.border));
            }
            if talking {
                pressed = self.conversation(&mut ui, lang, core, talk, d, current, bar_scrolls.then_some((layout, bar)));
                return;
            }
            let height = ui.available_height();
            ui.spacing_mut().scroll.bar_inner_margin = 0.0;
            let mut scroll = egui::ScrollArea::vertical().id_salt(("assistant-body", view as u8)).auto_shrink([false, false]).max_height(height);
            // A request just put in it is read from its heading down.
            if self.ready_focus {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            super::kit::scroll(&mut ui, scroll, |ui| {
                if bar_scrolls {
                    self.bar(ui, lang, core, d, layout, bar);
                    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, p.border));
                }
                pressed = self.body(ui, lang, core, talk, d, (view, current), fills);
            });
        });
        pressed
    }

    fn bar(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, d: Density, layout: Layout, height: f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let button = d.pick(vec2(44.0, 44.0), vec2(32.0, 30.0), vec2(30.0, 28.0));
        let pad = d.pick(6.0, 4.0, 3.0);
        let floating = matches!(layout, Layout::Beside(_) | Layout::Over(_));
        if floating {
            // Under its buttons: a press on one of them is theirs. The keyboard moves it by its grip,
            // so the bar takes no focus.
            let drag = ui.interact(rect, part("bar"), Sense::DRAG);
            if drag.hovered() || drag.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
            }
            if drag.dragged() {
                if let Some(at) = layout.rect() {
                    let delta = drag.drag_delta();
                    if delta != egui::Vec2::ZERO {
                        self.place = Some(at.min + delta);
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
        let middle = rect.center().y - button.y / 2.0;
        let mut left = rect.left() + pad;
        if floating {
            let at = Rect::from_min_size(pos2(left, middle), button);
            self.grip(ui, lang, layout, at);
            left = at.right() + pad;
        } else {
            left += pad;
        }
        let close = Rect::from_min_size(pos2(rect.right() - pad - button.x, middle), button);
        let dockable = matches!(layout, Layout::Beside(_) | Layout::Over(_) | Layout::Docked(_));
        let dock = Rect::from_min_size(pos2(close.left() - 2.0 - button.x, middle), button);
        let end = if dockable { dock.left() } else { close.left() };
        let title = ui.painter().layout_no_wrap(lang.t(Msg::AssistTitle).to_string(), font(Text::Who, d), Palette::of(ui).text);
        let title_at = Rect::from_min_size(pos2(left, rect.center().y - title.size().y / 2.0), vec2((end - left).max(0.0), title.size().y));
        let label = ui.interact(title_at, part("title"), Sense::hover());
        label.widget_info(|| WidgetInfo::labeled(Role::Label, true, lang.t(Msg::AssistTitle)));
        ui.painter().with_clip_rect(title_at.intersect(ui.clip_rect())).galley(title_at.min, title, Palette::of(ui).text);
        if dockable {
            let (icon, name) = if self.docked { (Icon::Float, Msg::AssistUndock) } else { (Icon::Dock, Msg::AssistDock) };
            let response = self.icon_button(ui, part("dock"), dock, icon, lang.t(name), d);
            if response.clicked() && !second_click(ui, &response) {
                self.docked = !self.docked;
                self.place = None;
                self.used = ui.input(|i| i.time);
                ui.ctx().request_repaint();
            }
        }
        let response = self.icon_button(ui, part("close"), close, Icon::Close, lang.t(Msg::AssistClose), d);
        if response.clicked() && !second_click(ui, &response) {
            let view = core.shared.lock().unwrap().view;
            self.focus_in |= response.has_focus() || response.clicked();
            self.close(ui.ctx(), core, view);
        }
    }

    /// The grip: its menu puts the panel left, in the middle or back, and with the focus on it
    /// the arrows move the panel and Home puts it back.
    fn grip(&mut self, ui: &mut Ui, lang: Lang, layout: Layout, at: Rect) {
        let d = Density::of(ui.ctx().viewport_rect().width(), ui.ctx().viewport_rect().height());
        let Some(panel) = layout.rect() else { return };
        let response = self.icon_button(ui, part("grip"), at, Icon::Grip, lang.t(Msg::AssistMove), d);
        if response.has_focus() {
            let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(response.id, filter));
            let step = ui.input_mut(|i| {
                let mut step = egui::Vec2::ZERO;
                for (key, by) in [
                    (egui::Key::ArrowLeft, vec2(-STEP, 0.0)),
                    (egui::Key::ArrowRight, vec2(STEP, 0.0)),
                    (egui::Key::ArrowUp, vec2(0.0, -STEP)),
                    (egui::Key::ArrowDown, vec2(0.0, STEP)),
                ] {
                    step += by * i.count_and_consume_key(egui::Modifiers::NONE, key) as f32;
                }
                step
            });
            if step != egui::Vec2::ZERO {
                self.place = Some(panel.min + step);
                ui.ctx().request_repaint();
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Home)) {
                self.place = None;
                ui.ctx().request_repaint();
            }
        }
        let open = egui::Popup::is_id_open(ui.ctx(), menu_id());
        ui.ctx().accesskit_node_builder(response.id, |n| {
            n.set_has_popup(egui::accesskit::HasPopup::Menu);
            n.set_expanded(open);
        });
        let window = ui.ctx().viewport_rect();
        let margin = dock_margin(d);
        egui::Popup::menu(&response).id(menu_id()).show(|ui| {
            ui.spacing_mut().interact_size.y = d.pick(32.0, 26.0, 24.0);
            for (name, x) in [
                (Msg::AssistLeft, Some(window.left() + margin)),
                (Msg::AssistCentre, Some(window.center().x - panel.width() / 2.0)),
                (Msg::AssistRight, None),
            ] {
                let item = ui.button(egui::RichText::new(lang.t(name)).font(font(Text::Strong, d)));
                self.ids.push(item.id);
                if item.clicked() {
                    // The height is the default place's: just above the navigation.
                    self.place = x.map(|x| pos2(x, f32::MAX));
                    ui.ctx().request_repaint();
                    ui.close();
                }
            }
        });
    }

    fn icon_button(&mut self, ui: &mut Ui, id: egui::Id, at: Rect, icon: Icon, name: &str, d: Density) -> egui::Response {
        let response = ui.interact(at, id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        self.ids.push(id);
        let p = Palette::of(ui);
        if response.hovered() {
            ui.painter().rect_filled(at, 9.0, p.raised);
        }
        icon.paint(ui.painter(), at.center(), d.pick(18.0, 16.0, 15.0), p.text);
        focus_ring(ui, &response);
        // In a conversation in place of the screen the bar scrolls with what was said.
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        response.on_hover_text(name)
    }

    #[allow(clippy::too_many_arguments)]
    fn body(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, talk: &Snapshot, d: Density, (view, current): (View, View), fills: bool) -> Option<(View, Rect)> {
        let p = Palette::of(ui);
        let pad = d.pick(12.0, 8.0, 6.0);
        let gap = d.pick(9.0, 6.0, 4.0);
        let state = core.control.state();
        let connected = state.client.is_some();
        let mut pressed = None;
        egui::Frame::new().inner_margin(pad).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(0.0, gap);
            let ready = self.ready.clone().filter(|r| r.view == current && connected);
            let asked_here = ready.is_some();
            let heading = font(Text::Section, d);
            if asked_here {
                let request = ask::request(lang, core, current, talk.phase == Phase::Never);
                let copy = inset(ui, |ui| ask::ask_box(ui, lang, d, ask::REQUEST, &request, &mut self.copied, heading, true));
                self.ids.push(copy.id);
                if std::mem::take(&mut self.ready_focus) {
                    copy.request_focus();
                    ui.ctx().request_repaint();
                }
                rule(ui, p);
            } else if connected && talk.name.is_some() && talk.phase == Phase::Never {
                let copy = inset(ui, |ui| self.talk.listen_box(ui, lang, d, heading));
                self.ids.push(copy.id);
                rule(ui, p);
            }
            if !talk.entries.is_empty() {
                let did = inset(ui, |ui| self.talk.history(ui, lang, d, core, talk, &talk.entries, state.paused, &mut self.ids));
                if matches!(did, Did::Changed) {
                    self.count_asked();
                }
                rule(ui, p);
            }
            let heading = lang.t(Msg::AssistHelpHeading);
            let words = egui::RichText::new(heading).font(font(Text::Section, d)).color(p.text);
            let shown = inset(ui, |ui| ui.add(egui::Label::new(words).wrap().selectable(false)));
            ui.ctx().accesskit_node_builder(shown.id, |n| n.set_role(Role::Heading));
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (n, &(question, answer)) in questions(view).iter().enumerate() {
                    self.question_row(ui, lang, d, view, n, question, answer);
                }
            });
            let mut small = Text::Small.font(d);
            if d != Density::Tiny {
                small.size = small.size.max(13.0);
            }
            let ready = egui::RichText::new(lang.t(Msg::AssistReady)).font(small).color(p.text_3);
            inset(ui, |ui| ui.add(egui::Label::new(ready).wrap()));
            if !connected {
                let text = lang.t(Msg::AssistConnect);
                let mut button = Button { large: true, ..Button::new(Kind::Secondary, Icon::Plug, text, d) };
                let size = button.measure(ui, ui.available_width());
                button.size = Some(vec2(ui.available_width(), size.y));
                let response = ui.push_id("assistant-connect", |ui| ui.add(button)).inner;
                self.ids.push(response.id);
                if response.clicked() && !second_click(ui, &response) {
                    core.set_view(View::Agent);
                    if fills {
                        self.forget();
                    }
                }
            }
            // Where there is no screen's balloon, the panel holds it; not the one whose request
            // is in it already.
            if current != View::Settings && !asked_here {
                pressed = self.balloon(ui, lang, core, d, current);
            }
        });
        pressed
    }

    /// The balloon of the screen `current`, inside the panel.
    fn balloon(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, d: Density, current: View) -> Option<(View, Rect)> {
        let tail = core.prefs().assistant_shown;
        let balloon = Balloon { view: current, tail: None, focus: false };
        let size = balloon.size(ui, lang, d, ui.available_width());
        let (below, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y + 8.0), Sense::hover());
        let at = Rect::from_min_size(pos2(below.right() - size.x, below.top()), size);
        let balloon = Balloon { tail: tail.then_some(at.right() - 22.0), ..balloon };
        self.ids.push(part("balloon"));
        let pressed = balloon.show(ui, lang, d, part("balloon"), at).map(|at| (current, at));
        if ui.memory(|m| m.has_focus(part("balloon"))) && ui.ctx().read_response(part("balloon")).is_some_and(|r| r.gained_focus()) {
            ui.scroll_to_rect(at, None);
        }
        pressed
    }

    /// The panel while a conversation is on: who it is with, what was said, and the field. What
    /// else it holds is under what was said, so that it takes no room from the field.
    #[allow(clippy::too_many_arguments)]
    fn conversation(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        core: &Arc<AppCore>,
        talk: &Snapshot,
        d: Density,
        current: View,
        bar: Option<(Layout, f32)>,
    ) -> Option<(View, Rect)> {
        let paused = core.control.state().paused;
        let pad = d.pick(12.0, 8.0, 4.0);
        let gap = d.pick(8.0, 6.0, 4.0);
        let area = ui.available_rect_before_wrap();
        let inner = area.shrink2(vec2(pad + INSET * 0.5, 0.0));
        let room = (area.height() - pad).max(0.0);
        let (composer, most) = self.talk.composer_height(ui, lang, d, inner.width(), room);
        let above = (room - composer - gap).max(0.0);
        // Who it is with stays in view where the list under it keeps a few lines.
        let fixed = above >= d.pick(160.0, 120.0, 90.0) && bar.is_none();
        let mut pressed = None;
        let mut top = area.top();
        // Where the header scrolls with what was said, that the agent stopped stays in view.
        let pinned = !fixed && talk.phase == Phase::Stopped;
        if pinned {
            let at = Rect::from_min_max(pos2(inner.left(), top + 2.0), pos2(inner.right(), area.bottom()));
            let mut head = ui.new_child(egui::UiBuilder::new().max_rect(at).id_salt("talk-stopped-head"));
            talk::stopped_line(&mut head, lang, d);
            top = head.min_rect().bottom();
        }
        if fixed {
            let mut head = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(inner.left(), top + gap), pos2(inner.right(), area.bottom()))).id_salt("talk-head"));
            head.spacing_mut().item_spacing.y = 0.0;
            talk::header(&mut head, lang, d, talk, paused, false);
            top = head.min_rect().bottom() + gap;
        }
        let list = Rect::from_min_max(pos2(area.left(), top), pos2(area.right(), (area.bottom() - pad - composer - gap).max(top)));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list).id_salt("talk-list"));
        child.set_clip_rect(list.intersect(ui.clip_rect()));
        let scroll = egui::ScrollArea::vertical()
            .id_salt("assistant-talk")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .max_height(list.height());
        super::kit::scroll(&mut child, scroll, |ui| {
            if let Some((layout, height)) = bar {
                let p = Palette::of(ui);
                self.bar(ui, lang, core, d, layout, height);
                rule(ui, p);
            }
            let margin = egui::Margin::symmetric((pad + INSET * 0.5) as i8, gap as i8);
            egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(0.0, gap);
                if !fixed {
                    talk::header(ui, lang, d, talk, paused, pinned);
                }
                let ready = self.ready.as_ref().is_some_and(|r| r.view == current);
                let balloon = current != View::Settings && !ready;
                // In the smallest window the latest words keep the end of the list.
                if balloon && d == Density::Tiny {
                    pressed = self.balloon(ui, lang, core, d, current);
                }
                // What still waits for an agent that stopped listening stays under the notice,
                // where the end of the list shows what was just written.
                let stopped = talk.phase == Phase::Stopped;
                let waiting = talk.entries.iter().rev().take_while(|e| stopped && e.sent() == Some(Sent::Waiting)).count();
                let (before, after) = talk.entries.split_at(talk.entries.len() - waiting);
                let mut did = Did::Nothing;
                if !before.is_empty() {
                    did = self.talk.history(ui, lang, d, core, talk, before, paused, &mut self.ids);
                }
                if stopped {
                    self.talk.stopped_notice(ui, lang, d, &mut self.ids);
                }
                if !after.is_empty() {
                    self.talk.history(ui, lang, d, core, talk, after, paused, &mut self.ids);
                }
                if matches!(did, Did::Changed) {
                    self.count_asked();
                }
                if ready {
                    self.asked_box(ui, lang, core, d, current);
                }
                if balloon && d != Density::Tiny {
                    pressed = self.balloon(ui, lang, core, d, current);
                }
            });
        });
        let below = Rect::from_min_max(pos2(inner.left(), list.bottom() + gap), pos2(inner.right(), area.bottom()));
        let mut bottom = ui.new_child(egui::UiBuilder::new().max_rect(below).id_salt("talk-composer"));
        bottom.spacing_mut().item_spacing = vec2(0.0, 0.0);
        // The panel's first pass only measures: nothing can take the focus in it.
        let wants = !bottom.is_sizing_pass() && std::mem::take(&mut self.wants_focus);
        if self.wants_focus {
            bottom.ctx().request_repaint();
        }
        if self.talk.composer(&mut bottom, lang, d, core, most, wants, &mut self.ids) {
            self.count_asked();
        }
        pressed
    }

    /// A balloon's request while the agent converses: the box with its request and "Copy", and a
    /// way to put it away.
    fn asked_box(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, d: Density, current: View) {
        let request = ask::request(lang, core, current, false);
        let heading = font(Text::Section, d);
        let copy = ask::ask_box(ui, lang, d, ask::REQUEST, &request, &mut self.copied, heading, true);
        self.ids.push(copy.id);
        if std::mem::take(&mut self.ready_focus) {
            copy.request_focus();
            copy.scroll_to_me(None);
            ui.ctx().request_repaint();
        }
        let text = lang.t(Msg::TalkDismiss);
        let mut button = Button { large: true, ..Button::new(Kind::Secondary, Icon::Close, text, d) };
        button.size = Some(vec2(ui.available_width(), button.measure(ui, ui.available_width()).y));
        let dismiss = ui.push_id("talk-dismiss", |ui| ui.add(button)).inner;
        self.ids.push(dismiss.id);
        if dismiss.gained_focus() {
            dismiss.scroll_to_me(None);
        }
        if dismiss.clicked() && !second_click(ui, &dismiss) {
            self.ready = None;
            self.wants_focus = true;
            self.count_asked();
            ui.ctx().request_repaint();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn question_row(&mut self, ui: &mut Ui, lang: Lang, d: Density, view: View, n: usize, question: Msg, answer: Msg) {
        let p = Palette::of(ui);
        let open = self.question == Some((view, n));
        let width = ui.available_width();
        let chevron = d.pick(16.0, 14.0, 12.0);
        let room = (width - 2.0 * INSET - chevron - 10.0).max(1.0);
        let text = ui.painter().layout(lang.t(question).to_string(), font(Text::Strong, d), p.text, room);
        let height = (text.size().y + d.pick(14.0, 8.0, 6.0)).max(d.pick(44.0, 34.0, 28.0));
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let id = part("question").with(n);
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, lang.t(question)));
        ui.ctx().accesskit_node_builder(id, |node| node.set_expanded(open));
        self.ids.push(id);
        if std::mem::take(&mut self.wants_focus) && n == 0 {
            response.request_focus();
            ui.ctx().request_repaint();
        }
        if response.hovered() {
            ui.painter().rect_filled(rect, 8.0, p.raised);
        }
        ui.painter().galley(pos2(rect.left() + INSET, rect.center().y - text.size().y / 2.0), text, p.text);
        let mark = if open { Icon::ChevronDown } else { Icon::ChevronRight };
        mark.paint(ui.painter(), pos2(rect.right() - INSET - chevron / 2.0, rect.center().y), chevron, p.text_3);
        focus_ring(ui, &response);
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        if response.clicked() && !second_click(ui, &response) {
            self.question = (!open).then_some((view, n));
            ui.ctx().request_repaint();
        }
        if open {
            ui.add_space(UNDER_RING);
            let words = egui::RichText::new(lang.t(answer)).font(font(Text::Body, d)).color(p.text_2);
            inset(ui, |ui| ui.add(egui::Label::new(words).wrap()));
            ui.add_space(d.pick(10.0, 6.0, 4.0));
        }
        let (line, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
        ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, p.border));
    }
}

/// The three questions about a screen, each with its answer.
fn questions(view: View) -> [(Msg, Msg); 3] {
    match view {
        View::Space | View::Settings => [
            (Msg::AssistQScan, Msg::AssistAScan),
            (Msg::AssistQWhichSize, Msg::AssistAWhichSize),
            (Msg::AssistQAmber, Msg::AssistAAmber),
        ],
        View::Growth => [
            (Msg::AssistQSince, Msg::AssistASince),
            (Msg::AssistQGrowth, Msg::AssistAGrowth),
            (Msg::AssistQGrowthDeletes, Msg::AssistAGrowthDeletes),
        ],
        View::Explain => [
            (Msg::AssistQExplainFrom, Msg::AssistAExplainFrom),
            (Msg::AssistQSafe, Msg::AssistASafe),
            (Msg::AssistQExplainChanges, Msg::AssistAExplainChanges),
        ],
        View::Plan => [
            (Msg::AssistQQuarantineIs, Msg::AssistAQuarantineIs),
            (Msg::AssistQFreesNow, Msg::AssistAFreesNow),
            (Msg::AssistQApprove, Msg::AssistAApprove),
        ],
        View::Quarantine => [
            (Msg::AssistQWhenDelete, Msg::AssistAWhenDelete),
            (Msg::AssistQTakesSpace, Msg::AssistATakesSpace),
            (Msg::AssistQUndone, Msg::AssistAUndone),
        ],
        View::System => [
            (Msg::AssistQCleansWindows, Msg::AssistACleansWindows),
            (Msg::AssistQNotMeasured, Msg::AssistANotMeasured),
            (Msg::AssistQReadingChanges, Msg::AssistAReadingChanges),
        ],
        View::Programs => [
            (Msg::AssistQUninstalls, Msg::AssistAUninstalls),
            (Msg::AssistQProgramSizes, Msg::AssistAProgramSizes),
            (Msg::AssistQLeftover, Msg::AssistALeftover),
        ],
        View::Agent => [
            (Msg::AssistQAgentCan, Msg::AssistAAgentCan),
            (Msg::AssistQPause, Msg::AssistAPause),
            (Msg::AssistQDisconnect, Msg::AssistADisconnect),
        ],
    }
}

/// The balloon on its way, on a layer that takes no input.
fn flight_copy(ctx: &egui::Context, lang: Lang, view: View, rect: Rect) {
    let p = Palette::of_window(ctx);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, part("flight")));
    painter.rect(rect, 14.0, p.card, Stroke::new(1.5, p.teal), StrokeKind::Inside);
    let words = painter.with_clip_rect(rect.shrink(2.0));
    words.text(rect.center(), egui::Align2::CENTER_CENTER, lang.t(ask::label(view)), egui::FontId::proportional(13.0), p.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the second click of a double click goes by: each of these changes what is under it.
    #[test]
    fn the_signature_tells_where_it_stands_whether_docked_and_what_was_asked() {
        let open = || Assistant { open: true, ..Default::default() };
        let base = open().signature();
        assert_ne!(base, Assistant::default().signature(), "open");
        assert_ne!(base, Assistant { docked: true, ..open() }.signature(), "docked");
        let at = |x| Assistant { place: Some(pos2(x, 10.0)), ..open() }.signature();
        assert_ne!(base, at(10.0), "moved");
        assert_ne!(at(10.0), at(34.0), "moved again");
        assert_ne!(base, Assistant { asked: 1, ..open() }.signature(), "asked");
    }
}
