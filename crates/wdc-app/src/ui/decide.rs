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
    /// The height of the list that was on screen whole lines and all: a page moves by less.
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
        let area = egui::ScrollArea::vertical().id_salt(("page", id)).auto_shrink([false, false]).animated(false);
        // Never taller than the room it has: what is scrolled into view would be cut there.
        let area = area.min_scrolled_height(ui.available_height());
        self.area(ui, area, false, inside);
    }

    /// Draws `area`, scrolled by the keys; where `top` it starts again from its top, and that wins
    /// over a key.
    pub(super) fn area<R>(
        &mut self,
        ui: &mut egui::Ui,
        mut area: egui::ScrollArea,
        top: bool,
        inside: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::scroll_area::ScrollAreaOutput<R> {
        let jump = self.keys(ui.ctx());
        if let Some(to) = if top { Some(0.0) } else { jump } {
            area = area.vertical_scroll_offset(to);
        }
        let shown = super::kit::scroll(ui, area, inside);
        self.offset = shown.state.unclamped_offset().y;
        self.content = shown.content_size.y;
        self.view = shown.inner_rect.height();
        self.shown = self.view;
        shown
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
pub(super) fn keep_focus(ui: &egui::Ui, answer: &egui::Response) {
    if answer.has_focus() {
        let filter = egui::EventFilter { vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(answer.id, filter));
    }
}

/// The height a text takes at this width.
pub(super) fn height_of(ui: &egui::Ui, text: &str, font: egui::FontId, width: f32) -> f32 {
    ui.painter().layout(text.to_string(), font, egui::Color32::PLACEHOLDER, width.max(1.0)).size().y
}

/// A scroll bar that takes its own width and shows whenever something does not fit, so that
/// nothing is cut without a sign. For `ui` and what is drawn inside it only.
pub(super) fn solid_scroll_bar(ui: &mut egui::Ui) {
    ui.style_mut().spacing.scroll = super::kit::scroll_style();
}

/// One of the two answers.
pub(super) struct Answer {
    pub text: String,
    /// Where the window is small and `text` does not fit on one line of either answer: what is
    /// written instead, with `text` as the name.
    pub short: Option<String>,
    pub enabled: bool,
    pub kind: Kind,
    pub icon: Icon,
}

/// A line of the bar.
pub(super) struct Note {
    pub text: String,
    /// Its name, where that says more than what is written.
    pub name: Option<String>,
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
    /// The words of a request's bar are [`Text::Bar`] in size.
    pub large: bool,
    /// What was not seen yet, and what follows from that.
    pub sign: Option<String>,
    /// What is written instead where `sign` does not fit on one line.
    pub sign_short: Option<String>,
    /// The name of the sign, where it says more than what is written.
    pub sign_name: Option<String>,
    /// Notes in the sign's place: one in two lines at most, or several of one line each; under a
    /// sign, one of one line.
    pub stand_in: Vec<Note>,
    pub notes: Vec<Note>,
    /// A note of one line over `notes` that never scrolls.
    pub fixed: Option<Note>,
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

/// What stands above the list: its height, and how to draw it. Where fixed it would leave the
/// list less than `least`, all of it scrolls with the list.
pub(super) struct Header<'a> {
    pub height: f32,
    pub least: f32,
    pub draw: Draw<'a>,
}

/// Draws a header.
pub(super) type Draw<'a> = Box<dyn FnOnce(&mut egui::Ui) + 'a>;

const ICON_ROOM: f32 = 24.0;

fn sign_pad(density: Density) -> egui::Vec2 {
    density.pick(vec2(12.0, 4.0), vec2(12.0, 4.0), vec2(6.0, 2.0))
}

/// Smaller in the smallest window, where the list needs the room.
fn sign_font(density: Density, large: bool) -> egui::FontId {
    bar_font(density, large, density.pick(Text::Strong, Text::Strong, Text::Small))
}

/// The font of a line of the bar in `text`; in a request's large bar, of its weight and no
/// smaller than [`Text::Bar`].
fn bar_font(density: Density, large: bool, text: Text) -> egui::FontId {
    let font = text.font(density);
    if large {
        egui::FontId::new(font.size.max(Text::Bar.font(density).size), font.family)
    } else {
        font
    }
}

/// The sign's words: the count, its first sentence, in semibold; what follows from it in regular.
fn sign_job((density, large): (Density, bool), text: &str, colour: egui::Color32) -> LayoutJob {
    let strong = egui::FontId::new(sign_font(density, large).size, Text::Strong.font(density).family);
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
fn sign_galley(ui: &egui::Ui, style: (Density, bool), text: &str, colour: egui::Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = sign_job(style, text, colour);
    job.wrap.max_width = width.max(1.0);
    ui.painter().layout_job(job)
}

/// The lines of the texts in these shapes: the top and the bottom of each. And the horizontal
/// rules at least `wide` across.
fn lines(shape: &egui::Shape, wide: f32, out: &mut Vec<(f32, f32)>, rules: &mut Vec<f32>) {
    match shape {
        egui::Shape::Text(t) => out.extend(t.galley.rows.iter().map(|r| (t.pos.y + r.rect().top(), t.pos.y + r.rect().bottom()))),
        egui::Shape::LineSegment { points: [a, b], stroke } if (a.y - b.y).abs() < 0.01 && (b.x - a.x).abs() >= wide => {
            rules.push(a.y - stroke.width / 2.0);
        }
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| lines(s, wide, out, rules)),
        _ => {}
    }
}

/// `visible` less each line that one of its edges would cut; `visible` itself where that would
/// leave nothing.
fn whole_lines(visible: Rect, lines: &[(f32, f32)]) -> Rect {
    const ROUNDING: f32 = 0.5;
    let crosses = |edge: f32, (top, bottom): (f32, f32)| top < edge - ROUNDING && bottom > edge + ROUNDING;
    let mut whole = visible;
    loop {
        let before = whole;
        for &line in lines {
            if crosses(whole.bottom(), line) {
                whole.max.y = line.0;
            }
            if crosses(whole.top(), line) {
                whole.min.y = line.1;
            }
        }
        if whole == before {
            break;
        }
    }
    if whole.height() > 0.0 {
        whole
    } else {
        visible
    }
}

/// `whole` with its lower edge raised to a rule that no whole line follows, where the content
/// goes on below: no rule is followed by nothing.
fn without_a_last_rule(whole: Rect, lines: &[(f32, f32)], rules: &[f32], content_end: f32) -> Rect {
    const ROUNDING: f32 = 0.5;
    if content_end <= whole.bottom() + ROUNDING {
        return whole;
    }
    let inside = lines.iter().filter(|l| l.0 >= whole.top() - ROUNDING && l.1 <= whole.bottom() + ROUNDING);
    let last = inside.map(|l| l.1).fold(whole.top(), f32::max);
    let after = rules.iter().copied().filter(|&y| y >= last - ROUNDING && y < whole.bottom());
    match after.reduce(f32::min) {
        Some(y) if y > whole.top() => Rect::from_min_max(whole.min, pos2(whole.right(), y)),
        _ => whole,
    }
}

/// Where what must not be half drawn, besides the lines of texts, is kept for the frame.
fn kept_whole() -> egui::Id {
    egui::Id::unique("kept-whole")
}

/// Keeps `rect`, drawn in the list being decided on, from being half drawn.
pub(super) fn keep_whole(ui: &egui::Ui, rect: Rect) {
    ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Vec<(f32, f32)>>(kept_whole()).push((rect.top(), rect.bottom())));
}

/// What has been kept so in this frame: (top, bottom).
#[cfg(test)]
pub(super) fn kept(ui: &egui::Ui) -> Vec<(f32, f32)> {
    ui.ctx().data(|d| d.get_temp(kept_whole())).unwrap_or_default()
}

/// Draws `content` and, so that no line of it is half drawn, returns the part of `visible` with
/// whole lines only, after cutting what `content` drew to it.
fn draw_whole_lines(ui: &mut egui::Ui, visible: Rect, content: impl FnOnce(&mut egui::Ui)) -> Rect {
    let layer = ui.layer_id();
    let end = |ui: &egui::Ui| ui.ctx().graphics(|g| g.get(layer).map_or(0, |l| l.next_idx().0));
    ui.ctx().data_mut(|d| d.remove::<Vec<(f32, f32)>>(kept_whole()));
    let from = end(ui);
    content(ui);
    let to = end(ui);
    let mut found = ui.ctx().data_mut(|d| d.remove_temp::<Vec<(f32, f32)>>(kept_whole())).unwrap_or_default();
    let mut rules = Vec::new();
    ui.ctx().graphics(|g| {
        for clipped in g.get(layer).into_iter().flat_map(|l| l.all_entries().take(to).skip(from)) {
            lines(&clipped.shape, visible.width() / 2.0, &mut found, &mut rules);
        }
    });
    let whole = without_a_last_rule(whole_lines(visible, &found), &found, &rules, ui.min_rect().bottom());
    ui.ctx().graphics_mut(|g| {
        let list = g.entry(layer);
        for at in from..to {
            list.mutate_shape(egui::layers::ShapeIdx(at), |c| c.clip_rect = c.clip_rect.intersect(whole));
        }
    });
    whole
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
    let large = bar.large;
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
        let small_window = density != Density::Regular;
        // In a small window a line is drawn whole and in its own colour, or not at all.
        if small_window {
            ui.spacing_mut().scroll.fade.strength = 0.0;
        }
        // The answers: the same width and height, at the bottom edge.
        let width = ((area.width() - gap) / 2.0).floor();
        let wraps = |a: &Answer, ui: &egui::Ui| Button { large, ..Button::new(a.kind, a.icon, &a.text, density) }.measure(ui, f32::INFINITY).x > width;
        let shortened = small_window && bar.yes.short.is_some() && (wraps(&bar.yes, ui) || wraps(&bar.no, ui));
        let yes_text = bar.yes.short.clone().filter(|_| shortened).unwrap_or_else(|| bar.yes.text.clone());
        let yes_name = bar.yes.text.clone();
        let height = [(&bar.yes, &yes_text), (&bar.no, &bar.no.text)]
            .map(|(a, text)| Button { large, ..Button::new(a.kind, a.icon, text, density) }.measure(ui, width).y)
            .into_iter()
            .fold(0.0, f32::max);
        let buttons = Rect::from_min_max(pos2(area.left(), area.bottom() - height), area.max);

        let small = bar_font(density, large, Text::Small);
        let pad = sign_pad(density);
        let sign_room = area.width() - 2.0 * pad.x - ICON_ROOM;
        let one_line = |s: &String| sign_galley(ui, (density, large), s, p.text, f32::INFINITY).size().x <= sign_room;
        let words = match (&bar.sign, &bar.sign_short) {
            // Where neither fits on one line, the whole one takes two.
            (Some(whole), Some(short)) if !one_line(whole) && one_line(short) => Some(short),
            (sign, _) => sign.as_ref(),
        };
        // The sign of what was not seen is never replaced: a note in its place stands under it.
        let mut kept = bar.stand_in.is_empty();
        // GUARD-BEGIN(unseen-sign-kept)
        kept = true;
        // GUARD-END(unseen-sign-kept)
        let words = words.filter(|_| kept);
        let rows = stand_in_rows(&bar.stand_in, words.is_some());
        let words_height = words.map_or(0.0, |s| sign_galley(ui, (density, large), s, p.text, sign_room).size().y + 2.0 * pad.y);
        // A note has no box around it: less room over and under than the sign.
        let notes_high = match bar.stand_in.as_slice() {
            [] => 0.0,
            notes => {
                let high = |n| stand_in_galley(ui, (density, large), n, p.text, rows, area.width() - ICON_ROOM).size().y;
                notes.iter().map(high).sum::<f32>() + pad.y
            }
        };
        let sign_height = words_height + notes_high;
        let under = words.is_some() || !bar.stand_in.is_empty();
        let line = ui.fonts_mut(|f| f.row_height(&small));
        // A small window measures each note in the font it is drawn in.
        let measured = |n: &Note| if small_window && n.tone == Tone::Strong { bar_font(density, large, Text::Strong) } else { small.clone() };
        let wanted: f32 = bar
            .notes
            .iter()
            .map(|n| height_of(ui, &n.text, measured(n), area.width() - if n.icon.is_some() { ICON_ROOM } else { 0.0 }) + 2.0)
            .sum();
        // What the header keeps fixed, and the list with it.
        let least = header.as_ref().map_or(80.0, |h| h.least.max(0.0));
        let fixed_height = if bar.fixed.is_some() { line + 2.0 } else { 0.0 };
        let most = (area.height() * NOTES).min(area.height() - height - sign_height - fixed_height - least - 2.0 * gap).max(line + 2.0);
        let notes_height = wanted.min(most);
        let notes = Rect::from_min_size(pos2(area.left(), buttons.top() - gap - notes_height), vec2(area.width(), notes_height));
        // In a small window without notes, one gap over the answers is enough.
        let over_notes = if small_window && bar.notes.is_empty() && bar.fixed.is_none() { 0.0 } else { gap };
        let sign = Rect::from_min_size(pos2(area.left(), notes.top() - fixed_height - over_notes - sign_height), vec2(area.width(), sign_height));
        let list_bottom = if under { sign.top() } else { notes.top() - fixed_height - over_notes };
        let mut list_rect = Rect::from_min_max(area.min, pos2(area.right(), list_bottom));

        let mut scrolled = None;
        if let Some(h) = header {
            if list_rect.height() - h.height >= h.least {
                let top = Rect::from_min_size(list_rect.min, vec2(list_rect.width(), h.height));
                ui.scope_builder(egui::UiBuilder::new().max_rect(top), |ui| (h.draw)(ui));
                list_rect.min.y = top.bottom();
            } else {
                scrolled = Some(h.draw);
            }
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
                let visible = ui.clip_rect().intersect(list_rect).intersect(ui.ctx().viewport_rect());
                #[cfg(test)]
                {
                    scroll.visible = Some(visible);
                }
                let content = |ui: &mut egui::Ui| {
                    if let Some(draw) = scrolled {
                        draw(ui);
                    }
                    list(ui);
                };
                let whole = if small_window {
                    draw_whole_lines(ui, visible, content)
                } else {
                    content(ui);
                    visible
                };
                // What counts as shown is what was drawn: without these lines, the loose one.
                out.visible = visible;
                // GUARD-BEGIN(approval-drawn)
                out.visible = whole;
                // GUARD-END(approval-drawn)
            });
            scroll.offset = shown.state.unclamped_offset().y;
            scroll.content = shown.content_size.y;
            scroll.view = shown.inner_rect.height();
            scroll.shown = out.visible.height().max(0.0);
            #[cfg(test)]
            {
                scroll.bars.0 = beside.width() - shown.inner_rect.width();
            }
        });

        ui.painter().hline(area.x_range(), list_bottom, Stroke::new(1.0, p.border));
        let mut at = sign;
        if let Some(text) = words {
            let own = Rect::from_min_size(sign.min, vec2(sign.width(), words_height));
            draw_sign(ui, (density, large), own, text, bar.sign_name.as_deref());
            at.min.y = own.bottom();
        }
        for note in &bar.stand_in {
            at.min.y += draw_stand_in(ui, (density, large), at, note, rows);
        }

        if let Some(n) = &bar.fixed {
            let at = pos2(notes.left(), notes.top() - fixed_height);
            let level = at.y + cap_middle(ui.painter(), small.clone());
            if let Some(icon) = n.icon {
                icon.paint(ui.painter(), pos2(at.x + 8.0, level), 14.0, p.text_2);
            }
            let room = Rect::from_min_size(at + vec2(ICON_ROOM, 0.0), vec2(area.width() - ICON_ROOM, line));
            let said = egui::RichText::new(&n.text).font(small.clone()).color(p.text_2);
            ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| ui.add(egui::Label::new(said).truncate().show_tooltip_when_elided(false)));
        }

        let beside = notes.with_max_x(notes.right() + gutter);
        // Without notes a small window draws no scroll area for them.
        if !(small_window && bar.notes.is_empty()) {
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
                        let font = bar_font(density, large, if n.tone == Tone::Strong { Text::Strong } else { Text::Small });
                        if let Some(icon) = n.icon {
                            let (r, _) = ui.allocate_exact_size(vec2(16.0, line), egui::Sense::hover());
                            let level = r.top() + cap_middle(ui.painter(), font.clone());
                            icon.paint(ui.painter(), pos2(r.center().x, level), 14.0, colour);
                        }
                        let said = ui.add(egui::Label::new(egui::RichText::new(&n.text).font(font).color(colour)).wrap());
                        if let Some(name) = &n.name {
                            said.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name));
                        }
                    });
                }
            });
            #[cfg(test)]
            {
                scroll.bars.1 = beside.width() - _shown.inner_rect.width();
            }
        });
        }

        // Ids of their own, whatever is drawn above: the sign leaves once all was seen, and the
        // focus must stay on its button.
        let own = egui::UiBuilder::new().max_rect(buttons).scope_id(egui::Id::unique("answers"));
        ui.scope_builder(own, |ui| {
            // Salted with the decision: a press or a focus of one never activates another's.
            ui.push_id(id, |ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let size = Some(vec2(width, height));
                    let no = Button { size, large, ..Button::new(bar.no.kind, bar.no.icon, &bar.no.text, density) };
                    let no = ui.add_enabled(bar.no.enabled, no);
                    let icon = if bar.wait.is_some() { Icon::Clock } else { bar.yes.icon };
                    let name = shortened.then_some(yes_name.as_str());
                    let yes = Button { size, name, large, ..Button::new(bar.yes.kind, icon, &yes_text, density) };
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

/// How many lines each of the notes in the sign's place has: one where the sign stands too.
fn stand_in_rows(notes: &[Note], signed: bool) -> usize {
    if notes.len() > 1 || signed {
        1
    } else {
        2
    }
}

/// The words of a note in the sign's place, in `rows` lines at most.
fn stand_in_galley(ui: &egui::Ui, (density, large): (Density, bool), note: &Note, colour: egui::Color32, rows: usize, width: f32) -> std::sync::Arc<egui::Galley> {
    let font = bar_font(density, large, if note.tone == Tone::Strong { Text::Strong } else { Text::Small });
    let mut job = LayoutJob::simple(note.text.clone(), font, colour, width.max(1.0));
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    job.halign = egui::Align::Center;
    ui.painter().layout_job(job)
}

/// Whether the first note in the sign's place is cut there, the place being `width` wide.
pub(super) fn stand_in_cuts(ui: &egui::Ui, style: (Density, bool), notes: &[Note], signed: bool, width: f32) -> bool {
    notes.first().is_none_or(|n| stand_in_galley(ui, style, n, egui::Color32::PLACEHOLDER, stand_in_rows(notes, signed), width - ICON_ROOM).elided)
}

/// A note where the sign is, at the top of `rect`: its icon and its words. Returns its height.
fn draw_stand_in(ui: &mut egui::Ui, (density, large): (Density, bool), rect: Rect, note: &Note, rows: usize) -> f32 {
    let p = Palette::of(ui);
    let colour = match note.tone {
        Tone::Plain => p.text_2,
        Tone::Strong => p.text,
        Tone::Error => p.red,
    };
    let pad = sign_pad(density) / 2.0;
    let galley = stand_in_galley(ui, (density, large), note, colour, rows, rect.width() - ICON_ROOM);
    let width = galley.size().x;
    let height = galley.size().y;
    let left = (rect.center().x - (width + ICON_ROOM) / 2.0).max(rect.left()).floor();
    let first = galley.rows.first().map_or(0.0, |r| r.rect().height());
    if let Some(icon) = note.icon {
        icon.paint(ui.painter(), pos2(left + 8.0, rect.top() + pad.y + first / 2.0), 14.0, colour);
    }
    let at = Rect::from_min_size(pos2(left + ICON_ROOM, rect.top() + pad.y), vec2(width + 1.0, height));
    let name = note.name.as_ref().unwrap_or(&note.text);
    // The galley is centred on the point it is put at.
    let response = ui.interact(at, ui.unique_id().with(("stand-in", &note.text)), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name));
    ui.painter().galley(pos2(at.left() + width / 2.0, at.top()), galley, colour);
    height
}

/// The sign attached to the lower edge of the list: its words and a down arrow. `name` is what
/// it is called where that says more than its words.
fn draw_sign(ui: &mut egui::Ui, (density, large): (Density, bool), rect: Rect, text: &str, name: Option<&str>) {
    let p = Palette::of(ui);
    let pad = sign_pad(density);
    let galley = sign_galley(ui, (density, large), text, p.text, rect.width() - 2.0 * pad.x - ICON_ROOM);
    let width = galley.size().x + 2.0 * pad.x + ICON_ROOM;
    let tab = Rect::from_min_size(pos2((rect.center().x - width / 2.0).round(), rect.top()), vec2(width.ceil(), rect.height()));
    let corners = CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 };
    ui.painter().rect(tab, corners, p.raised, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let level = tab.top() + pad.y + middle(ui.painter(), sign_font(density, large), galley.size().y);
    Icon::ArrowDown.paint(ui.painter(), pos2(tab.right() - pad.x - 8.0, level), 14.0, p.text);
    let at = Rect::from_min_size(tab.min + pad, galley.size() + vec2(1.0, 0.0));
    // Not `Ui::put`, which would justify the lines.
    ui.scope_builder(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        let response = ui.add(egui::Label::new(galley).show_tooltip_when_elided(false));
        if let Some(name) = name {
            response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::kit::fonts::Weight;

    /// A line that one frame cuts at the bottom and the next at the top was never drawn whole:
    /// it was not seen, though the two parts would cover it.
    #[test]
    fn a_line_cut_at_the_bottom_and_then_at_the_top_is_not_seen() {
        let row = |top: f32| Rect::from_min_size(pos2(0.0, top), vec2(100.0, 16.0));
        let mut seen = crate::core::Seen::new([1]);
        for top in [90.0, -6.0] {
            let visible = whole_lines(Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0)), &[(top, top + 16.0)]);
            assert!(visible.height() < 100.0, "{visible:?}");
            seen.report(0, 0, row(top), visible);
        }
        assert_eq!(seen.unseen(), 1);
    }

    #[test]
    fn an_edge_moves_until_it_cuts_no_line_and_stays_where_nothing_would_be_left() {
        let visible = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 100.0));
        // The second line is cut only once the edge is at the first one's top.
        let whole = whole_lines(visible, &[(90.0, 110.0), (80.0, 95.0), (-5.0, 10.0), (5.0, 20.0)]);
        assert_eq!((whole.top(), whole.bottom()), (20.0, 80.0));
        assert_eq!(whole_lines(visible, &[(-10.0, 120.0)]), visible);
    }

    #[test]
    fn a_rule_that_no_whole_line_follows_is_cut_off_while_the_content_goes_on() {
        let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 100.0));
        let lines = [(10.0, 25.0), (30.0, 45.0)];
        let cut = without_a_last_rule(whole, &lines, &[50.0, 70.0], 200.0);
        assert_eq!((cut.top(), cut.bottom()), (0.0, 50.0));
        // A whole line follows it, or nothing goes on below.
        assert_eq!(without_a_last_rule(whole, &[(10.0, 25.0), (60.0, 75.0)], &[50.0], 200.0), whole);
        assert_eq!(without_a_last_rule(whole, &lines, &[50.0], 100.0), whole);
    }

    #[test]
    fn the_sign_has_its_count_in_semibold_and_what_follows_in_regular() {
        for density in [Density::Regular, Density::Compact, Density::Tiny] {
            let job = sign_job((density, false), "2 of 3 items not shown yet. Scroll through the list.", egui::Color32::WHITE);
            let parts: Vec<_> =
                job.sections.iter().map(|s| (&job.text[s.byte_range.start.0..s.byte_range.end.0], s.format.font_id.family.clone())).collect();
            assert_eq!(
                parts,
                [("2 of 3 items not shown yet.", Weight::Semibold.family()), (" Scroll through the list.", Weight::Regular.family())]
            );
        }
    }
}
