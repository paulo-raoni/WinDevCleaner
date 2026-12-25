//! A decision on screen: its list in a scroll area, and a bar with the two answers fixed against
//! the bottom edge. The plan screen's request and the quarantine's confirmation are both one.
//!
//! The bar, from the top: the sign of what was not seen (under the list, never over it), the
//! notes, which scroll when long, and the two answers, always in the same place.

use std::time::Duration;

use eframe::egui::{self, pos2, text::LayoutJob, vec2, CornerRadius, Rect, Stroke, StrokeKind};

use super::kit::widgets::{cap_middle, middle, Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use super::shared::second_click;

/// The share of the height the bar's notes take before they scroll.
const NOTES: f32 = 0.45;

/// The list's scroll position, kept between frames for the keyboard.
#[derive(Default)]
pub(super) struct Scroll {
    /// The decision it belongs to.
    id: u64,
    offset: f32,
    content: f32,
    view: f32,
    /// The height of the list that was on screen: a page moves by less.
    shown: f32,
    /// A press on the first answer began while a click did not count yet, and is still down.
    early: bool,
    /// The part of the list the latest frame showed.
    #[cfg(test)]
    visible: Option<Rect>,
    /// The width the scroll bars of the list and of the bar's notes took in the latest frame.
    #[cfg(test)]
    bars: (f32, f32),
}

impl Scroll {
    #[cfg(test)]
    pub(super) fn visible(&self) -> Rect {
        self.visible.unwrap_or(Rect::NOTHING)
    }

    #[cfg(test)]
    pub(super) fn bars(&self) -> (f32, f32) {
        self.bars
    }

    #[cfg(test)]
    pub(super) fn height(&self) -> f32 {
        self.view
    }

    /// A list of its own, outside a decision: it scrolls by the keyboard too. `id` names what it
    /// shows.
    pub(super) fn list(&mut self, ui: &mut egui::Ui, id: u64, inside: impl FnOnce(&mut egui::Ui)) {
        if self.id != id {
            *self = Scroll { id, ..Scroll::default() };
        }
        let jump = self.keys(ui.ctx());
        let mut area = egui::ScrollArea::vertical().id_salt(("page", id)).auto_shrink([false, false]).animated(false);
        if let Some(to) = jump {
            area = area.vertical_scroll_offset(to);
        }
        let shown = super::kit::scroll(ui, area, inside);
        self.offset = shown.state.unclamped_offset().y;
        self.content = shown.content_size.y;
        self.view = shown.inner_rect.height();
        self.shown = self.view;
    }

    /// Where a key pressed now takes the list, if one was. PageDown moves less than what shows,
    /// so that it skips no row.
    fn keys(&self, ctx: &egui::Context) -> Option<f32> {
        if ctx.any_popup_open() || ctx.text_edit_focused() {
            return None;
        }
        let page = (self.view.min(self.shown) * 0.8).max(1.0);
        let max = (self.content - self.view).max(0.0);
        ctx.input_mut(|i| {
            [
                (egui::Key::ArrowUp, self.offset - 30.0),
                (egui::Key::ArrowDown, self.offset + 30.0),
                (egui::Key::PageUp, self.offset - page),
                (egui::Key::PageDown, self.offset + page),
                (egui::Key::Home, 0.0),
                (egui::Key::End, max),
            ]
            .into_iter()
            .find(|(key, _)| i.consume_key(egui::Modifiers::NONE, *key))
            .map(|(_, to)| to.clamp(0.0, max))
        })
    }
}

/// Up and Down scroll the list: they never take the focus off an answer. Tab does.
fn keep_focus(ui: &egui::Ui, answer: &egui::Response) {
    if answer.has_focus() {
        let filter = egui::EventFilter { vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(answer.id, filter));
    }
}

/// The height a text takes at this width.
pub(super) fn height_of(ui: &egui::Ui, text: &str, font: egui::FontId, width: f32) -> f32 {
    ui.painter().layout(text.to_string(), font, egui::Color32::PLACEHOLDER, width.max(1.0)).size().y
}

/// The size of a button with this text, wrapped where it is wider than `width`.
pub(super) fn button_size(ui: &egui::Ui, text: &str, width: f32) -> egui::Vec2 {
    let pad = ui.spacing().button_padding;
    let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Wrap), width - 2.0 * pad.x, egui::TextStyle::Button);
    let size = galley.size() + 2.0 * pad;
    vec2(size.x, size.y.max(ui.spacing().interact_size.y))
}

/// In a wrapping row, ends the row where a button with this text would not fit whole: the
/// button's own scope does not wrap with the row.
pub(super) fn keep_button_whole(ui: &mut egui::Ui, text: &str) {
    if ui.available_size_before_wrap().x < button_size(ui, text, f32::INFINITY).x {
        ui.end_row();
    }
}

/// A scroll bar that takes its own width and shows whenever something does not fit, so that
/// nothing is cut without a sign. For `ui` and what is drawn inside it only.
pub(super) fn solid_scroll_bar(ui: &mut egui::Ui) {
    ui.style_mut().spacing.scroll = super::kit::scroll_style();
}

/// One of the two answers.
pub(super) struct Answer {
    pub text: String,
    pub enabled: bool,
    pub kind: Kind,
    pub icon: Icon,
}

/// A line of the bar.
pub(super) struct Note {
    pub text: String,
    pub icon: Option<Icon>,
    pub tone: Tone,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Plain,
    Strong,
    Error,
}

/// What the bar holds.
pub(super) struct Bar {
    pub density: Density,
    /// What was not seen yet, and what follows from that.
    pub sign: Option<String>,
    pub notes: Vec<Note>,
    /// The first answer, on the right.
    pub yes: Answer,
    /// The other one, on the left.
    pub no: Answer,
    /// How long until a click on the first answer counts, while it does not.
    pub wait: Option<Duration>,
}

/// What the frame showed and what was clicked.
pub(super) struct Out {
    pub yes: bool,
    pub no: bool,
    /// The part of the list that was on screen.
    pub visible: Rect,
}

impl Out {
    /// Whether what this frame drew was put in front of the person.
    pub(super) fn reached_the_person(ui: &egui::Ui) -> bool {
        let (minimised, occluded) = ui.input(|i| (i.viewport().minimized == Some(true), i.viewport().occluded == Some(true)));
        !ui.is_sizing_pass() && !ui.ctx().will_discard() && !minimised && !occluded
    }
}

/// What stands above the list: its height, and how to draw it. It scrolls with the list where
/// fixed it would leave the list less than `least`.
pub(super) struct Header<'a> {
    pub height: f32,
    pub least: f32,
    pub draw: Box<dyn FnOnce(&mut egui::Ui) + 'a>,
}

const ICON_ROOM: f32 = 24.0;

fn sign_pad(density: Density) -> egui::Vec2 {
    density.pick(vec2(12.0, 4.0), vec2(12.0, 4.0), vec2(6.0, 2.0))
}

/// Smaller in the smallest window, where the list needs the room.
fn sign_font(density: Density) -> egui::FontId {
    density.pick(Text::Strong, Text::Strong, Text::Small).font(density)
}

/// The sign's words: the count, its first sentence, in semibold; what follows from it in regular.
fn sign_job(density: Density, text: &str, colour: egui::Color32) -> LayoutJob {
    let strong = egui::FontId::new(sign_font(density).size, Text::Strong.font(density).family);
    let regular = egui::FontId::new(strong.size, Text::Body.font(density).family);
    let format = |font_id| egui::TextFormat { font_id, color: colour, ..Default::default() };
    let (count, then) = text.split_at(text.find(". ").map_or(text.len(), |at| at + 1));
    let mut job = LayoutJob::default();
    job.append(count, 0.0, format(strong));
    if !then.is_empty() {
        job.append(then, 0.0, format(regular));
    }
    job
}

/// The sign's words as laid out in `width`.
fn sign_galley(ui: &egui::Ui, density: Density, text: &str, colour: egui::Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = sign_job(density, text, colour);
    job.wrap.max_width = width.max(1.0);
    ui.painter().layout_job(job)
}

/// Whether this frame has a key that answers held down long enough to repeat.
fn repeats(ui: &egui::Ui) -> bool {
    ui.input(|i| {
        i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, pressed: true, repeat: true, .. }))
    })
}

/// Draws the decision `id` of the given kind in all of `area`.
#[allow(unused_mut, unused_assignments, unused_variables)]
pub(super) fn screen(
    ui: &mut egui::Ui,
    (kind, id): (&str, u64),
    area: Rect,
    scroll: &mut Scroll,
    bar: Bar,
    header: Option<Header<'_>>,
    list: impl FnOnce(&mut egui::Ui),
) -> Out {
    let density = bar.density;
    // A scroll bar stands beside `area`, in the margin: what is in it has the edges of the
    // answers whether the bar shows or not.
    let gutter = super::kit::gutter();
    let clip = ui.clip_rect().intersect(area.expand(4.0).with_max_x(area.right() + gutter));
    let mut out = Out { yes: false, no: false, visible: Rect::NOTHING };
    ui.scope_builder(egui::UiBuilder::new().id_salt((kind, id)).max_rect(area), |ui| {
        ui.set_clip_rect(clip);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        solid_scroll_bar(ui);
        let p = Palette::of(ui);
        let gap = density.pick(8.0, 6.0, 4.0);
        // The answers: the same width and height, at the bottom edge.
        let width = ((area.width() - gap) / 2.0).floor();
        let height = [&bar.yes, &bar.no]
            .map(|a| Button::new(a.kind, a.icon, &a.text, density).measure(ui, width).y)
            .into_iter()
            .fold(0.0, f32::max);
        let buttons = Rect::from_min_max(pos2(area.left(), area.bottom() - height), area.max);

        let small = Text::Small.font(density);
        let sign_height = bar.sign.as_ref().map_or(0.0, |s| {
            let pad = sign_pad(density);
            sign_galley(ui, density, s, p.text, area.width() - 2.0 * pad.x - ICON_ROOM).size().y + 2.0 * pad.y
        });
        let line = ui.fonts_mut(|f| f.row_height(&small));
        let wanted: f32 = bar
            .notes
            .iter()
            .map(|n| height_of(ui, &n.text, small.clone(), area.width() - if n.icon.is_some() { ICON_ROOM } else { 0.0 }) + 2.0)
            .sum();
        let least = header.as_ref().map_or(80.0, |h| h.least);
        let most = (area.height() * NOTES).min(area.height() - height - sign_height - least - 2.0 * gap).max(line + 2.0);
        let notes_height = wanted.min(most);
        let notes = Rect::from_min_size(pos2(area.left(), buttons.top() - gap - notes_height), vec2(area.width(), notes_height));
        let sign = Rect::from_min_size(pos2(area.left(), notes.top() - gap - sign_height), vec2(area.width(), sign_height));
        let list_bottom = if bar.sign.is_some() { sign.top() } else { notes.top() - gap };
        let mut list_rect = Rect::from_min_max(area.min, pos2(area.right(), list_bottom));

        let (fixed, scrolled) = match header {
            Some(h) if list_rect.height() - h.height >= h.least => (Some(h), None),
            other => (None, other),
        };
        if let Some(h) = fixed {
            let top = Rect::from_min_size(list_rect.min, vec2(list_rect.width(), h.height));
            ui.scope_builder(egui::UiBuilder::new().max_rect(top), h.draw);
            list_rect.min.y = top.bottom();
        }

        if scroll.id != id {
            *scroll = Scroll { id, ..Scroll::default() };
        }
        let jump = scroll.keys(ui.ctx());
        let beside = list_rect.with_max_x(list_rect.right() + gutter);
        ui.scope_builder(egui::UiBuilder::new().max_rect(beside), |ui| {
            // As low as the room there is: egui's own least height would run under the sign.
            let mut area = egui::ScrollArea::vertical()
                .id_salt(("list", id))
                .auto_shrink([false, false])
                .min_scrolled_height(list_rect.height().max(0.0))
                .animated(false);
            if let Some(to) = jump {
                area = area.vertical_scroll_offset(to);
            }
            let shown = super::kit::scroll(ui, area, |ui| {
                ui.set_max_width(list_rect.width());
                // Never the margin a scroll area draws outside itself: what is under the sign
                // or the header was not shown.
                out.visible = ui.clip_rect().intersect(list_rect).intersect(ui.ctx().viewport_rect());
                if let Some(h) = scrolled {
                    (h.draw)(ui);
                }
                list(ui);
            });
            scroll.offset = shown.state.unclamped_offset().y;
            scroll.content = shown.content_size.y;
            scroll.view = shown.inner_rect.height();
            scroll.shown = out.visible.height().max(0.0);
            #[cfg(test)]
            {
                scroll.visible = Some(out.visible);
                scroll.bars.0 = beside.width() - shown.inner_rect.width();
            }
        });

        ui.painter().hline(area.x_range(), list_bottom, Stroke::new(1.0, p.border));
        if let Some(text) = &bar.sign {
            draw_sign(ui, density, sign, text);
        }

        let beside = notes.with_max_x(notes.right() + gutter);
        ui.scope_builder(egui::UiBuilder::new().max_rect(beside), |ui| {
            let area = egui::ScrollArea::vertical().id_salt("bar").max_height(notes_height).min_scrolled_height(notes_height).auto_shrink([false, false]);
            let _shown = super::kit::scroll(ui, area, |ui| {
                ui.set_max_width(notes.width());
                ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
                for n in &bar.notes {
                    ui.horizontal_top(|ui| {
                        let colour = match n.tone {
                            Tone::Plain => p.text_2,
                            Tone::Strong => p.text,
                            Tone::Error => p.red,
                        };
                        let font = if n.tone == Tone::Strong { Text::Strong } else { Text::Small }.font(density);
                        if let Some(icon) = n.icon {
                            let (r, _) = ui.allocate_exact_size(vec2(16.0, line), egui::Sense::hover());
                            let level = r.top() + cap_middle(ui.painter(), font.clone());
                            icon.paint(ui.painter(), pos2(r.center().x, level), 14.0, colour);
                        }
                        ui.add(egui::Label::new(egui::RichText::new(&n.text).font(font).color(colour)).wrap());
                    });
                }
            });
            #[cfg(test)]
            {
                scroll.bars.1 = beside.width() - _shown.inner_rect.width();
            }
        });

        ui.scope_builder(egui::UiBuilder::new().max_rect(buttons), |ui| {
            // Salted with the decision: a press or a focus of one never activates another's.
            ui.push_id(id, |ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let size = Some(vec2(width, height));
                    let no = Button { size, ..Button::new(bar.no.kind, bar.no.icon, &bar.no.text, density) };
                    let no = ui.add_enabled(bar.no.enabled, no);
                    let icon = if bar.wait.is_some() { Icon::Clock } else { bar.yes.icon };
                    let yes = Button { size, ..Button::new(bar.yes.kind, icon, &bar.yes.text, density) };
                    let yes = ui.add_enabled(bar.yes.enabled, yes);
                    // For assistive technology a click does not count yet; the button stays
                    // as it is and keeps the focus.
                    if bar.wait.is_some() {
                        ui.ctx().accesskit_node_builder(yes.id, |n| n.set_disabled());
                    }
                    keep_focus(ui, &yes);
                    keep_focus(ui, &no);
                    // A press that began before a click counted does not count when it is
                    // released after, and a key held down never does.
                    let early = bar.wait.is_some() && (yes.is_pointer_button_down_on() || yes.clicked());
                    let repeated = repeats(ui);
                    let mut stale = false;
                    // GUARD-BEGIN(answer-press)
                    scroll.early |= early;
                    stale = scroll.early || repeated;
                    // GUARD-END(answer-press)
                    let mut second = false;
                    // GUARD-BEGIN(answer-second)
                    second = second_click(ui, &yes);
                    // GUARD-END(answer-second)
                    out.yes = yes.clicked() && !stale && !second;
                    if !ui.input(|i| i.pointer.any_down()) {
                        scroll.early = false;
                    }
                    out.no = no.clicked() && !second_click(ui, &no);
                });
            });
        });
    });
    // One frame for the moment the click counts.
    if let Some(wait) = bar.wait.filter(|_| Out::reached_the_person(ui)) {
        let frame = Duration::from_secs_f32(ui.input(|i| i.predicted_dt));
        ui.ctx().request_repaint_after(wait + frame);
    }
    out
}

/// The sign attached to the lower edge of the list: its words and a down arrow.
fn draw_sign(ui: &mut egui::Ui, density: Density, rect: Rect, text: &str) {
    let p = Palette::of(ui);
    let pad = sign_pad(density);
    let galley = sign_galley(ui, density, text, p.text, rect.width() - 2.0 * pad.x - ICON_ROOM);
    let width = galley.size().x + 2.0 * pad.x + ICON_ROOM;
    let tab = Rect::from_min_size(pos2((rect.center().x - width / 2.0).round(), rect.top()), vec2(width.ceil(), rect.height()));
    let corners = CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 };
    ui.painter().rect(tab, corners, p.raised, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let level = tab.top() + pad.y + middle(ui.painter(), sign_font(density), galley.size().y);
    Icon::ArrowDown.paint(ui.painter(), pos2(tab.right() - pad.x - 8.0, level), 14.0, p.text);
    let at = Rect::from_min_size(tab.min + pad, galley.size() + vec2(1.0, 0.0));
    // Not `Ui::put`, which would justify the lines.
    ui.scope_builder(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.add(egui::Label::new(galley));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::kit::fonts::Weight;

    #[test]
    fn the_sign_has_its_count_in_semibold_and_what_follows_in_regular() {
        for density in [Density::Regular, Density::Compact, Density::Tiny] {
            let job = sign_job(density, "2 of 3 items not shown yet. Scroll through the list.", egui::Color32::WHITE);
            let parts: Vec<_> =
                job.sections.iter().map(|s| (&job.text[s.byte_range.start.0..s.byte_range.end.0], s.format.font_id.family.clone())).collect();
            assert_eq!(
                parts,
                [("2 of 3 items not shown yet.", Weight::Semibold.family()), (" Scroll through the list.", Weight::Regular.family())]
            );
        }
    }
}
