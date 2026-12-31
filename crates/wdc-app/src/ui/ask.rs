//! The request ready to paste: the balloon of each screen, what it asks in the person's words,
//! and the box that holds it with "Copy". Nothing is sent to anyone: the person copies it.

use std::sync::Arc;

use eframe::egui::{self, accesskit::Role, pos2, vec2, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo};
use wdc_core::i18n::{Lang, Msg};

use super::kit::widgets::{focus_ring, Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use super::shared::second_click;
use crate::core::notice::shown_path;
use crate::core::{AppCore, View};

/// The icon of a balloon, the room beside it and around its words.
const ICON: f32 = 16.0;
const GAP: f32 = 8.0;
const PAD: f32 = 14.0;

/// What a balloon of the screen `view` says.
pub(super) fn label(view: View) -> Msg {
    match view {
        View::Space | View::Settings => Msg::AskDoSpace,
        View::Growth => Msg::AskDoGrowth,
        View::Explain => Msg::AskDoExplain,
        View::Plan => Msg::AskDoPlan,
        View::Quarantine => Msg::AskDoQuarantine,
        View::System => Msg::AskDoSystem,
        View::Programs => Msg::AskDoPrograms,
        View::Agent => Msg::AskDoAgent,
    }
}

/// The folder a request of the screen `view` names: the one Explain has on view.
pub(super) fn folder(core: &AppCore, view: View) -> Option<String> {
    match view {
        View::Explain => core.shared.lock().unwrap().explain.explanation.as_ref().map(|e| e.path.clone()),
        _ => None,
    }
}

/// What the screen `view` asks of an agent. It never asks for more than looking, planning and
/// asking for the person's approval. Explain's names the folder on view, on a line of its own and
/// marked as a name: it comes from outside the app, and nothing in it can start another line.
/// With `keep_listening`, for an agent that is connected and never waited: it says to wait for
/// the person after, and Explain's folder line stays last and alone.
pub(super) fn request(lang: Lang, core: &Arc<AppCore>, view: View, keep_listening: bool) -> String {
    let folder = folder(core, view);
    let words = match view {
        View::Space | View::Settings => Msg::AskSpace,
        View::Growth => Msg::AskGrowth,
        View::Explain if folder.is_some() => Msg::AskExplain,
        View::Explain => Msg::AskExplainNone,
        View::Plan => Msg::AskPlan,
        View::Quarantine => Msg::AskQuarantine,
        View::System => Msg::AskSystem,
        View::Programs => Msg::AskPrograms,
        View::Agent => Msg::AskAgent,
    };
    let mut request = format!("{} {}", lang.t(Msg::AskToolsOnly), lang.t(words));
    if keep_listening {
        request = format!("{request} {}", lang.t(Msg::TalkKeepListening));
    }
    if let Some(path) = folder {
        #[allow(unused_mut, unused_assignments)]
        let mut name = path.clone();
        // GUARD-BEGIN(request-folder)
        name = shown_path(&path);
        // GUARD-END(request-folder)
        request = format!("{request}\n{} {name}", lang.t(Msg::AskExplainFolder));
    }
    request
}

/// A balloon to be drawn: whose it is, where its tail points (none where the tile is hidden) and
/// whether the focus comes back to it.
#[derive(Clone, Copy)]
pub(super) struct Balloon {
    pub view: View,
    pub tail: Option<f32>,
    pub focus: bool,
}

fn font(d: Density) -> egui::FontId {
    let mut font = Text::Strong.font(d);
    if d != Density::Tiny {
        font.size = 14.0;
    }
    font
}

fn height(d: Density) -> f32 {
    d.pick(40.0, 32.0, 28.0)
}

fn tail_height(d: Density) -> f32 {
    d.pick(7.0, 5.0, 4.0)
}

fn above(d: Density) -> f32 {
    d.pick(6.0, 3.0, 2.0)
}

/// The room a row of its own takes from the screen.
pub(super) fn row_height(d: Density) -> f32 {
    above(d) + height(d) + tail_height(d)
}

/// What a screen keeps at its right beside the page's edge.
pub(super) fn kept(d: Density) -> f32 {
    if d == Density::Regular {
        0.0
    } else {
        super::kit::gutter()
    }
}

fn taken_id() -> egui::Id {
    egui::Id::unique("balloon-row")
}

/// Says what this frame's balloon took from the screen's height.
pub(super) fn take(ctx: &egui::Context, height: f32) {
    ctx.data_mut(|d| d.insert_temp(taken_id(), height));
}

/// What the balloon's row took from the screen: its rings count the room as if it were theirs.
pub(super) fn taken(ui: &Ui) -> f32 {
    ui.data(|d| d.get_temp(taken_id())).unwrap_or(0.0)
}

/// The height a row shared with buttons takes: the balloon, and its tail under the row.
pub(super) fn shared(d: Density) -> (f32, f32) {
    (height(d), tail_height(d))
}

impl Balloon {
    /// Its size where `width` is all it may take: one line, wrapped only where that is too long.
    pub(super) fn size(&self, ui: &Ui, lang: Lang, d: Density, width: f32) -> egui::Vec2 {
        let room = (width - 2.0 * PAD - ICON - GAP).max(1.0);
        let text = ui.painter().layout(lang.t(label(self.view)).to_string(), font(d), egui::Color32::PLACEHOLDER, room);
        vec2((text.size().x + 2.0 * PAD + ICON + GAP).ceil(), (text.size().y + 10.0).max(height(d)).ceil())
    }

    /// Draws it at `rect`, its tail under it. Returns where it is, if it was pressed.
    pub(super) fn show(&self, ui: &mut Ui, lang: Lang, d: Density, id: egui::Id, rect: Rect) -> Option<Rect> {
        let p = Palette::of(ui);
        let response = ui.interact(rect, id, Sense::click());
        let name = lang.t(label(self.view));
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        let fill = if response.hovered() { p.card.lerp_to_gamma(p.teal, 0.14) } else { p.card };
        let fill = if p.high_contrast { p.card } else { fill };
        let edge = Stroke::new(if response.hovered() && p.high_contrast { 2.5 } else { 1.5 }, p.teal);
        let radius = d.pick(14.0, 11.0, 10.0);
        ui.painter().rect(rect, radius, fill, edge, StrokeKind::Inside);
        if let Some(at) = self.tail {
            let half = tail_height(d);
            let at = at.clamp(rect.left() + radius + half, (rect.right() - radius - half).max(rect.left() + radius + half));
            let top = rect.bottom() - 1.5;
            let tip = pos2(at, rect.bottom() + tail_height(d));
            let ends = [pos2(at - half, top), pos2(at + half, top)];
            let points = vec![ends[0], pos2(at, top), ends[1], tip];
            ui.painter().add(egui::Shape::convex_polygon(points, fill, Stroke::NONE));
            ui.painter().line_segment([ends[0], tip], edge);
            ui.painter().line_segment([ends[1], tip], edge);
        }
        let room = (rect.width() - 2.0 * PAD - ICON - GAP).max(1.0) + 0.5;
        let text = ui.painter().layout(name.to_string(), font(d), p.text, room);
        let left = rect.center().x - (ICON + GAP + text.size().x) / 2.0;
        Icon::Say.paint(ui.painter(), pos2(left + ICON / 2.0, rect.center().y), ICON, p.teal);
        ui.painter().galley(pos2(left + ICON + GAP, rect.center().y - text.size().y / 2.0), text, p.text);
        if self.focus {
            response.request_focus();
            ui.ctx().request_repaint();
        }
        focus_ring(ui, &response);
        (response.clicked() && !second_click(ui, &response)).then_some(rect)
    }

    /// Draws it at the right of a row of its own that starts at `top` and ends on `right`.
    pub(super) fn show_in_row(&self, ui: &mut Ui, lang: Lang, d: Density, top: f32, edges: egui::Rangef) -> Option<Rect> {
        let size = self.size(ui, lang, d, edges.span());
        self.show_at(ui, lang, d, pos2(edges.max, top + above(d) + height(d) - size.y / 2.0), edges.span())
    }

    /// Draws the screen's balloon, `right_middle` being the middle of the page's right edge
    /// beside it. Where lists keep a scroll bar's room, it ends where they do.
    pub(super) fn show_at(&self, ui: &mut Ui, lang: Lang, d: Density, right_middle: egui::Pos2, width: f32) -> Option<Rect> {
        let size = self.size(ui, lang, d, width);
        let right_middle = right_middle - vec2(kept(d), 0.0);
        let rect = Rect::from_min_size(right_middle - vec2(size.x, size.y / 2.0), size);
        self.show(ui, lang, d, egui::Id::unique("balloon"), rect)
    }
}

/// What a box says over the words to copy and under its button.
pub(super) struct BoxWords {
    pub heading: Msg,
    pub paste: Msg,
}

/// A request to paste.
pub(super) const REQUEST: BoxWords = BoxWords { heading: Msg::AskHeading, paste: Msg::AskPaste };
/// The sentence that asks an agent to listen.
pub(super) const LISTEN: BoxWords = BoxWords { heading: Msg::TalkHeading, paste: Msg::TalkPasteOnce };

/// The box of a request: what it is, the request as it will be copied, "Copy" and where it goes.
/// `wide` is whether "Copy" takes the whole width, else it stands at the box's right edge.
/// Returns the button.
#[allow(clippy::too_many_arguments)]
pub(super) fn ask_box(ui: &mut Ui, lang: Lang, d: Density, says: BoxWords, request: &str, copied: &mut bool, heading: egui::FontId, wide: bool) -> egui::Response {
    let p = Palette::of(ui);
    let words = egui::RichText::new(lang.t(says.heading)).font(heading).color(p.text);
    let shown = ui.add(egui::Label::new(words).wrap().selectable(false));
    ui.ctx().accesskit_node_builder(shown.id, |n| n.set_role(Role::Heading));
    let mut font = Text::Body.font(d);
    if d != Density::Tiny {
        font.size = 14.0;
    }
    card(ui, font, d, request);
    let text = lang.t(if *copied { Msg::AskCopied } else { Msg::AskCopy });
    let mut button = Button { large: true, ..Button::new(Kind::Primary, if *copied { Icon::Check } else { Icon::Copy }, text, d) };
    let size = button.measure(ui, ui.available_width());
    button.size = wide.then(|| vec2(ui.available_width(), size.y));
    let add = |ui: &mut Ui| ui.push_id("ask-copy", |ui| ui.add(button)).inner;
    let response = if wide { add(ui) } else { ui.with_layout(egui::Layout::top_down(egui::Align::Max), add).inner };
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if response.clicked() && !second_click(ui, &response) {
        ui.ctx().copy_text(request.to_string());
        *copied = true;
        ui.ctx().request_repaint();
    }
    let mut small = Text::Small.font(d);
    if d != Density::Tiny {
        small.size = 14.0;
    }
    let paste = egui::RichText::new(lang.t(says.paste)).font(small).color(p.text_2);
    ui.add(egui::Label::new(paste).wrap());
    response
}

/// A request in a box, which can be selected.
pub(super) fn card(ui: &mut Ui, font: egui::FontId, d: Density, text: &str) {
    let p = Palette::of(ui);
    egui::Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(9.0)
        .inner_margin(d.pick(10.0, 8.0, 6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let job = egui::text::LayoutJob::simple(text.to_string(), font, p.text, ui.available_width());
            ui.add(egui::Label::new(job).selectable(true).wrap());
        });
}
