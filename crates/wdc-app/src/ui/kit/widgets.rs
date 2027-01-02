//! Buttons and cards painted by the kit.

use eframe::egui::{self, accesskit::Role, pos2, vec2, Color32, Response, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo};

use super::fonts::Weight;
use super::palette::Tint;
use super::{Density, Icon, Palette, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Danger,
    /// As heavy as the primary one.
    Neutral,
    /// A quiet button of the frame.
    Quiet,
    /// The amber one of a waiting request, sized as a quiet one.
    Solid,
    /// Asks before deleting, where a filled [`Kind::Danger`] deletes: danger text and outline,
    /// nothing filled.
    Outlined,
    /// The action beside a primary one: as large as an answer and lighter than `Neutral`.
    Secondary,
}

/// A button: a fill, an icon and a text that wraps inside it. Its name for assistive technology
/// is `name`, or the text.
pub struct Button<'a> {
    pub kind: Kind,
    pub icon: Icon,
    pub text: &'a str,
    pub name: Option<&'a str>,
    pub density: Density,
    /// The size to take; none for the size of what it holds.
    pub size: Option<egui::Vec2>,
    /// The words of a request's screens, no smaller than 14 points above the smallest window.
    pub large: bool,
    /// For a button that stays pressed: whether it is now. Only a quiet button shows it.
    pub selected: Option<bool>,
}

const ICON: f32 = 16.0;
const GAP: f32 = 8.0;

impl<'a> Button<'a> {
    pub fn new(kind: Kind, icon: Icon, text: &'a str, density: Density) -> Button<'a> {
        Button { kind, icon, text, name: None, density, size: None, large: false, selected: None }
    }

    fn pad(&self) -> egui::Vec2 {
        match self.kind {
            Kind::Quiet | Kind::Solid => vec2(self.density.pick(10.0, 8.0, 6.0), 4.0),
            _ => vec2(self.density.pick(16.0, 10.0, 8.0), self.density.pick(12.0, 8.0, 4.0)),
        }
    }

    fn font(&self) -> egui::FontId {
        if self.large && self.density != Density::Tiny {
            return egui::FontId::new(14.0, Weight::Semibold.family());
        }
        match self.kind {
            Kind::Quiet | Kind::Solid => Text::Strong.font(if self.density == Density::Regular { Density::Compact } else { self.density }),
            _ => Text::Strong.font(self.density),
        }
    }

    /// The height a button of an answer has when its text fits in `width`.
    pub fn base_height(density: Density) -> f32 {
        density.pick(44.0, 36.0, 32.0)
    }

    fn icon_room(&self) -> f32 {
        if self.text.is_empty() {
            ICON
        } else {
            ICON + GAP
        }
    }

    /// The size it takes in `width` at most.
    pub fn measure(&self, ui: &Ui, width: f32) -> egui::Vec2 {
        let pad = self.pad();
        let text = ui.painter().layout(self.text.to_string(), self.font(), Color32::PLACEHOLDER, (width - 2.0 * pad.x - self.icon_room()).max(1.0));
        let height = if matches!(self.kind, Kind::Quiet | Kind::Solid) { self.density.pick(28.0, 24.0, 22.0) } else { Self::base_height(self.density) };
        vec2(text.size().x + self.icon_room() + 2.0 * pad.x, (text.size().y + 2.0 * pad.y).max(height)).ceil()
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::of(ui);
        let size = self.size.unwrap_or_else(|| self.measure(ui, ui.available_width()));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let name = self.name.unwrap_or(self.text);
        match self.selected {
            Some(on) => {
                response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), on, name));
                ui.ctx().accesskit_node_builder(response.id, |n| n.set_selected(on));
            }
            None => response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name)),
        }
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let (fill, ink, edge) = match self.kind {
            Kind::Primary => (p.primary, p.on_primary, p.primary),
            Kind::Danger => (p.danger, p.on_danger, p.danger),
            Kind::Neutral => (p.neutral, p.on_neutral, p.neutral),
            Kind::Quiet => (p.raised, p.text, p.border),
            Kind::Solid => (p.amber_fill, p.on_amber, p.amber_fill),
            Kind::Outlined => (Color32::TRANSPARENT, p.red, p.red),
            Kind::Secondary => (p.card, p.text, p.outline),
        };
        let pressed = ui.is_enabled() && response.is_pointer_button_down_on();
        let outlined = matches!(self.kind, Kind::Outlined | Kind::Secondary);
        let (fill, ink) = match self.kind {
            // In high contrast only Windows' colours, and these two have no fill to darken.
            Kind::Outlined | Kind::Secondary if pressed && p.high_contrast => (p.primary, p.on_primary),
            Kind::Outlined if pressed => (p.red.gamma_multiply(0.10), ink),
            _ if pressed && !p.high_contrast => (fill.lerp_to_gamma(Color32::BLACK, if outlined { 0.1 } else { 0.2 }), ink),
            _ => (fill, ink),
        };
        let hovered = response.hovered() && ui.is_enabled();
        let edge = match (outlined, hovered) {
            (true, true) => Stroke::new(2.0, p.focus),
            (true, false) => Stroke::new(if self.kind == Kind::Outlined { 1.5 } else { 1.0 }, edge),
            (false, true) => Stroke::new(1.0, p.focus),
            (false, false) => Stroke::new(1.0, edge),
        };
        // Held down: as the destination in use in the navigation.
        let (fill, ink, edge) = match self.selected {
            Some(true) => (p.current.fill, p.on_current, Stroke::new(1.5, p.current.edge)),
            _ => (fill, ink, edge),
        };
        let painter = ui.painter();
        painter.rect(rect, 8.0, fill, edge, StrokeKind::Inside);
        let pad = self.pad();
        let room = self.icon_room();
        let text = painter.layout(self.text.to_string(), self.font(), ink, (rect.width() - 2.0 * pad.x - room).max(1.0) + 0.5);
        let left = rect.center().x - (room + text.size().x) / 2.0;
        let top = rect.center().y - text.size().y / 2.0;
        // Beside a text, level with its letters; alone, in the middle.
        let level = if self.text.is_empty() { rect.center().y } else { top + middle(painter, self.font(), text.size().y) };
        self.icon.paint(painter, pos2(left + ICON / 2.0, level), ICON, ink);
        if !self.text.is_empty() {
            painter.galley(pos2(left + room, top), text, ink);
        }
        focus_ring(ui, &response);
        response
    }
}

/// A destination of the navigation: its icon above its name, or the icon alone. The one in use is marked by fill, outline and weight, is the only one Tab stops on,
/// and says to assistive technology that it is selected.
pub struct Destination<'a> {
    pub icon: Icon,
    pub label: &'a str,
    pub current: bool,
    /// The one Tab stops on: the one in use, or where none is, one of them.
    pub stop: bool,
    /// Whether the name is written under the icon.
    pub labelled: bool,
    pub density: Density,
}

impl Destination<'_> {
    /// The font of the name, at its widest.
    pub fn font(current: bool, d: Density) -> egui::FontId {
        let weight = if current { Weight::Semibold } else { Weight::Medium };
        egui::FontId::new(d.pick(12.5, 11.5, 11.0), weight.family())
    }

    pub fn show(self, ui: &mut Ui, rect: egui::Rect, id: egui::Id) -> Response {
        let p = Palette::of(ui);
        let sense = if self.current || self.stop { Sense::click() } else { Sense::CLICK };
        let response = ui.interact(rect, id, sense);
        response.widget_info(|| WidgetInfo::selected(Role::Tab, ui.is_enabled(), self.current, self.label));
        ui.ctx().accesskit_node_builder(id, |n| n.set_selected(self.current));
        let radius = self.density.pick(13.0, 9.0, 8.0);
        let painter = ui.painter();
        let ink = if self.current {
            painter.rect(rect, radius, p.current.fill, Stroke::new(1.5, p.current.edge), StrokeKind::Inside);
            p.on_current
        } else if response.hovered() {
            painter.rect(rect, radius, p.raised, Stroke::new(1.0, p.border), StrokeKind::Inside);
            p.text
        } else {
            p.text_2
        };
        let size = self.density.pick(18.0, 15.0, 16.0);
        if self.labelled {
            let text = painter.layout_no_wrap(self.label.to_string(), Self::font(self.current, self.density), ink);
            let gap = self.density.pick(4.0, 2.0, 1.0);
            let top = rect.center().y - (size + gap + text.size().y) / 2.0;
            self.icon.paint(painter, pos2(rect.center().x, top + size / 2.0), size, ink);
            painter.galley(pos2(rect.center().x - text.size().x / 2.0, top + size + gap), text, ink);
        } else {
            self.icon.paint(painter, rect.center(), size, ink);
        }
        focus_ring(ui, &response);
        response
    }
}

/// The title of a section of settings, its icon at the left. It is no heading: a page has one.
pub fn section_title(ui: &mut Ui, d: Density, icon: Icon, text: &str) -> Response {
    let p = Palette::of(ui);
    let font = egui::FontId::new(d.pick(20.0, 16.0, 13.0), Weight::Bold.family());
    let size = d.pick(20.0, 17.0, 14.0);
    let gap = d.pick(9.0, 7.0, 5.0);
    let galley = ui.painter().layout(text.to_string(), font.clone(), p.text, (ui.available_width() - size - gap).max(1.0));
    let (rect, response) = ui.allocate_exact_size(vec2(size + gap + galley.size().x, galley.size().y.max(size)), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    let painter = ui.painter();
    let top = rect.center().y - galley.size().y / 2.0;
    icon.paint(painter, pos2(rect.left() + size / 2.0, top + middle(painter, font, galley.size().y)), size, p.blue);
    painter.galley(pos2(rect.left() + size + gap, top), galley, p.text);
    response
}

/// The font of the label of an option.
pub fn option_font(d: Density) -> egui::FontId {
    egui::FontId::new(d.pick(15.0, 13.0, 12.0), Weight::Medium.family())
}

/// The font of a segment: the one in use is heavier.
fn segment_font(on: bool, d: Density) -> egui::FontId {
    let weight = if on { Weight::Semibold } else { Weight::Medium };
    egui::FontId::new(d.pick(14.0, 13.0, 12.0), weight.family())
}

/// How far the segments stand inside their track.
fn segment_inset(d: Density) -> f32 {
    d.pick(3.0, 2.0, 2.0)
}

/// The width of each segment: of its text in the heavier weight, so that choosing moves nothing.
fn segment_widths(ui: &Ui, options: &[&str], d: Density) -> Vec<f32> {
    let pad = d.pick(14.0, 10.0, 8.0);
    let width = |text: &&str| ui.painter().layout_no_wrap(text.to_string(), segment_font(true, d), Color32::PLACEHOLDER).size().x;
    options.iter().map(|o| (width(o) + 2.0 * pad).max(44.0).ceil()).collect()
}

/// The size [`segments`] takes.
pub fn segments_size(ui: &Ui, options: &[&str], d: Density) -> egui::Vec2 {
    let width: f32 = segment_widths(ui, options, d).iter().sum();
    vec2(width + 2.0 * segment_inset(d), d.pick(36.0, 32.0, 28.0))
}

/// A choice of one of two or three, side by side, `name` naming the choice: radio buttons to
/// assistive technology, the one in use checked, and marked by fill, outline and weight. Returns
/// the response of the one with the focus, else of the track, and the one pressed now, by
/// pointer, Space or Enter. `id` is the choice's own, whatever language names it, so that the
/// focus stays where it is when the words change.
pub fn segments(ui: &mut Ui, id: egui::Id, name: &str, options: &[&str], on: usize, d: Density) -> (Response, Option<usize>) {
    let p = Palette::of(ui);
    let widths = segment_widths(ui, options, d);
    let size = segments_size(ui, options, d);
    let inset = segment_inset(d);
    ui.scope(|ui| {
        let (rect, mut all) = ui.allocate_exact_size(size, Sense::hover());
        ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
            n.set_role(Role::RadioGroup);
            n.set_label(name);
            let at = |v: f32| f64::from(v);
            n.set_bounds(egui::accesskit::Rect { x0: at(rect.left()), y0: at(rect.top()), x1: at(rect.right()), y1: at(rect.bottom()) });
        });
        ui.painter().rect(rect, 9.0, p.raised, Stroke::new(1.0, p.border), StrokeKind::Inside);
        let mut pressed = None;
        let mut left = rect.left() + inset;
        for (n, (text, width)) in options.iter().zip(widths).enumerate() {
            let at = egui::Rect::from_min_size(pos2(left, rect.top() + inset), vec2(width, rect.height() - 2.0 * inset));
            left += width;
            let response = ui.interact(at, id.with(n), Sense::click());
            response.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), n == on, *text));
            let painter = ui.painter();
            let ink = if n == on {
                painter.rect(at, 7.0, p.current.fill, Stroke::new(1.5, p.current.edge), StrokeKind::Inside);
                p.on_current
            } else if response.hovered() {
                painter.rect(at, 7.0, p.card, Stroke::new(1.0, p.focus), StrokeKind::Inside);
                p.text
            } else {
                p.text_2
            };
            // Scrolled out of view, it paints no word, as a label does.
            if ui.is_rect_visible(at) {
                let galley = painter.layout_no_wrap(text.to_string(), segment_font(n == on, d), ink);
                painter.galley(at.center() - galley.size() / 2.0, galley, ink);
            }
            focus_ring(ui, &response);
            if response.clicked() {
                pressed = Some(n);
            }
            // The one with the focus stands for all, so that the caller can bring it into view.
            if response.has_focus() {
                all = response;
            }
        }
        (all, pressed)
    })
    .inner
}

/// The size [`switch`] takes.
pub fn switch_size(d: Density) -> egui::Vec2 {
    vec2(d.pick(48.0, 42.0, 38.0), d.pick(28.0, 24.0, 24.0))
}

/// A switch that is on or off, named `name`. Its state is the knob's side and the track's fill,
/// and is said to assistive technology. A press, Space or Enter is in `clicked`. `id` is its
/// own, as in [`segments`].
pub fn switch(ui: &mut Ui, id: egui::Id, name: &str, on: bool, d: Density) -> Response {
    let p = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(switch_size(d), Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), on, name));
    let (fill, edge, knob) = if on { (p.primary, p.primary, p.on_primary) } else { (p.track, p.outline, p.outline) };
    let edge = if response.hovered() { Stroke::new(2.0, p.focus) } else { Stroke::new(1.5, edge) };
    let painter = ui.painter();
    painter.rect(rect, rect.height() / 2.0, fill, edge, StrokeKind::Inside);
    let radius = rect.height() / 2.0 - 5.0;
    let side = if on { rect.right() - rect.height() / 2.0 } else { rect.left() + rect.height() / 2.0 };
    painter.circle_filled(pos2(side, rect.center().y), radius, knob);
    focus_ring(ui, &response);
    response
}

/// A bar across the window that says one thing: an icon, the words, wrapped in their own column,
/// and at the right its button, whole, when it has one. `id` keeps a press on the button of one
/// thing from answering another. Returns the button's response.
pub fn bar(
    ui: &mut Ui,
    tint: Tint,
    icon: (Icon, Color32),
    button: Option<(egui::Id, Button<'_>)>,
    words: impl FnOnce(&mut Ui),
) -> Option<Response> {
    let frame = egui::Frame::new()
        .fill(tint.fill)
        .stroke(Stroke::new(1.0, tint.edge))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(10, 2));
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = BAR_BUTTON;
            ui.horizontal(|ui| {
                let (slot, _) = ui.allocate_exact_size(vec2(ICON, BAR_BUTTON), Sense::hover());
                icon.0.paint(ui.painter(), slot.center(), ICON, icon.1);
                let button = button.map(|(id, mut button)| {
                    let width = button.measure(ui, f32::INFINITY).x;
                    button.size = Some(vec2(width, BAR_BUTTON));
                    (id, width, button)
                });
                let taken = button.as_ref().map_or(0.0, |b| b.1 + ui.spacing().item_spacing.x);
                let width = (ui.available_width() - taken).max(0.0);
                ui.allocate_ui_with_layout(vec2(width, BAR_BUTTON), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(width);
                    // A first line level with the button's text.
                    let row = ui.text_style_height(&egui::TextStyle::Body);
                    ui.add_space(((BAR_BUTTON - row) / 2.0).max(0.0));
                    ui.spacing_mut().interact_size.y = row;
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal_wrapped(words);
                });
                button.map(|(id, _, button)| ui.push_id(id, |ui| ui.add(button)).inner)
            })
            .inner
        })
        .inner
}

/// The height of a button in a [`bar`].
pub const BAR_BUTTON: f32 = 24.0;

/// A column of at most `max_width` points in the middle of what is available, for a screen
/// without a ring; all of the width where there is less. Its edges are on whole pixels.
pub fn centred<R>(ui: &mut Ui, max_width: f32, inside: impl FnOnce(&mut Ui) -> R) -> R {
    let area = ui.available_rect_before_wrap();
    let points = ui.ctx().pixels_per_point();
    let whole = |v: f32| (v * points).floor() / points;
    let width = whole(max_width).min(area.width());
    let left = area.left() + whole((area.width() - width) / 2.0);
    let column = egui::Rect::from_min_max(pos2(left, area.top()), pos2(left + width, area.bottom()));
    let layout = egui::Layout::top_down(egui::Align::Min);
    ui.scope_builder(egui::UiBuilder::new().max_rect(column).layout(layout), |ui| {
        ui.set_width(width);
        inside(ui)
    })
    .inner
}

/// A column of a row, `width` points wide whatever is in it, so that what stands beside it lines
/// up from one row to the next.
pub fn column<R>(ui: &mut Ui, width: f32, layout: egui::Layout, inside: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| {
        ui.set_width(width);
        inside(ui)
    })
    .inner
}

/// How far below the top of a line of `font` the middle of its capital letters is.
pub fn cap_middle(painter: &egui::Painter, font: egui::FontId) -> f32 {
    painter.layout_no_wrap("H".into(), font, Color32::PLACEHOLDER).mesh_bounds.center().y
}

/// The same for the middle of a whole text of `height` points, from its first line's capitals to
/// its last line's.
pub fn middle(painter: &egui::Painter, font: egui::FontId, height: f32) -> f32 {
    let line = painter.layout_no_wrap("H".into(), font, Color32::PLACEHOLDER);
    line.mesh_bounds.center().y + (height - line.size().y).max(0.0) / 2.0
}

/// The small triangle that says which way something went, centred on `centre`.
pub fn trend(painter: &egui::Painter, centre: egui::Pos2, up: bool, colour: Color32) {
    let tip = if up { -4.0 } else { 4.0 };
    let points = vec![centre + vec2(0.0, tip), centre + vec2(5.0, -tip), centre + vec2(-5.0, -tip)];
    painter.add(egui::Shape::convex_polygon(points, colour, Stroke::NONE));
}

/// The least a share shows, so that something is not nothing.
const SHARE_LEAST: f32 = 4.0;

/// A share of a whole: the track `rect` and on it the share from its left, filled, or `outlined`
/// for what is not certain. A share that is not a number draws the track alone. In high contrast
/// the track has a border, and an outline stands 2 points inside it: a full one is not the
/// track's own border.
pub fn share_bar(painter: &egui::Painter, p: &Palette, rect: egui::Rect, share: f32, colour: Color32, outlined: bool) {
    let radius = rect.height() / 2.0;
    let edge = if p.high_contrast { Stroke::new(1.0, p.border) } else { Stroke::NONE };
    painter.rect(rect, radius, p.track, edge, StrokeKind::Inside);
    if share.is_nan() {
        return;
    }
    let room = if outlined && p.high_contrast {
        // Less of an inset where the track has no room for it.
        rect.shrink2(vec2(2.0_f32.min(rect.width() / 4.0), 2.0_f32.min(rect.height() / 3.0)))
    } else {
        rect
    };
    let radius = room.height() / 2.0;
    let width = (room.width() * share.clamp(0.0, 1.0)).max(SHARE_LEAST).min(room.width());
    let filled = egui::Rect::from_min_size(room.min, vec2(width, room.height()));
    if outlined {
        painter.rect_stroke(filled, radius, Stroke::new(1.5, colour), StrokeKind::Inside);
    } else {
        painter.rect_filled(filled, radius, colour);
    }
}

/// The air between a row and what it opens: the focus ring stands 4 points outside the row, and
/// must not touch the first line.
pub fn above_opened(d: Density) -> f32 {
    d.pick(8.0, 6.0, 5.0)
}

/// The ring around the widget the keyboard is on, kept inside what the widget's list shows: at
/// an edge that cuts the widget it closes along that edge. None where no part of the widget shows.
/// One rectangle, never lines: a decision's list reads those as rules.
pub fn focus_ring(ui: &Ui, response: &Response) {
    let clip = ui.clip_rect();
    if response.has_focus() && response.rect.intersect(clip).is_positive() {
        let stroke = Stroke::new(2.0, Palette::of(ui).focus);
        ui.painter().rect_stroke(response.rect.expand(4.0).intersect(clip), 12.0, stroke, StrokeKind::Inside);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2, Rect, Shape};

    use super::*;
    use crate::platform::{Settings, SystemColors};
    use crate::ui::kit::fonts;
    use crate::ui::kit::palette::tests::contrast;

    /// Whether drawing `widget`, with the focus, paints a ring in the focus colour.
    fn ringed(widget: impl Fn(&mut Ui) -> Response) -> bool {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions());
        let mut ringed = false;
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 200.0))), ..Default::default() };
            let mut focus = Color32::PLACEHOLDER;
            let mut at = Rect::NOTHING;
            let out = ctx.run_ui(input, |ui| {
                focus = Palette::of(ui).focus;
                let response = widget(ui);
                response.request_focus();
                at = response.rect;
            });
            // Round the widget, in the focus colour, and none of it cut away.
            ringed = out.shapes.iter().any(|s| {
                matches!(&s.shape, Shape::Rect(r) if r.stroke.width == 2.0 && r.stroke.color == focus
                    && r.rect == at.expand(4.0).intersect(s.clip_rect) && s.clip_rect.contains_rect(r.rect))
            });
            out.drop_without_applying_deltas();
        }
        ringed
    }

    #[test]
    fn a_centred_column_is_in_the_middle_on_whole_pixels_and_no_wider_than_there_is() {
        for (screen, zoom, wanted) in [(1000.0, 1.0, (70.0, 860.0)), (861.0, 1.0, (0.0, 860.0)), (500.0, 1.0, (0.0, 500.0)), (1001.0, 1.5, (70.0, 860.0))] {
            let ctx = egui::Context::default();
            ctx.set_fonts(fonts::definitions());
            let mut got = Rect::NOTHING;
            for _ in 0..2 {
                let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(screen, 200.0))), ..Default::default() };
                input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(zoom);
                let out = ctx.run_ui(input, |ui| {
                    centred(ui, 860.0, |ui| got = ui.available_rect_before_wrap());
                });
                out.drop_without_applying_deltas();
            }
            assert!((got.left() - wanted.0).abs() < 1.0 && (got.width() - wanted.1).abs() < 0.01, "{screen} {zoom}: {got:?}");
            let pixels = got.left() * zoom;
            assert!((pixels - pixels.round()).abs() < 0.01, "{screen} {zoom}: {pixels}");
        }
    }

    #[test]
    fn a_column_takes_its_width_whatever_is_in_it() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions());
        for layout in [egui::Layout::top_down(egui::Align::Min), egui::Layout::right_to_left(egui::Align::Min)] {
            let (mut start, mut after) = (0.0, 0.0);
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    start = ui.cursor().left();
                    column(ui, 144.0, layout, |ui| ui.label("a"));
                    after = ui.cursor().left();
                });
            });
            out.drop_without_applying_deltas();
            assert_eq!(after - start, 144.0, "{layout:?}");
        }
    }

    fn themes() -> [(&'static str, egui::Theme, Option<SystemColors>); 3] {
        let colours = SystemColors {
            window: Color32::BLACK,
            window_text: Color32::WHITE,
            highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
            highlight_text: Color32::BLACK,
            hotlight: Color32::YELLOW,
            gray_text: Color32::GREEN,
        };
        [("dark", egui::Theme::Dark, None), ("light", egui::Theme::Light, None), ("high contrast", egui::Theme::Dark, Some(colours))]
    }

    /// A button of `kind` at rest, hovered or pressed: its box, its text's colour, its size and
    /// the palette.
    fn button(kind: Kind, theme: egui::Theme, contrast: Option<SystemColors>, pointer: (bool, bool)) -> (egui::epaint::RectShape, Color32, egui::Vec2, Palette) {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions());
        ctx.set_theme(theme);
        let mut at = Rect::NOTHING;
        let mut palette = Palette::dark();
        let mut out = None;
        for frame in 0..4 {
            let mut events = Vec::new();
            if pointer.0 && frame >= 1 {
                events.push(egui::Event::PointerMoved(at.center()));
            }
            if pointer.1 && frame == 2 {
                let pos = at.center();
                events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
            }
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 200.0))), events, ..Default::default() };
            let drawn = ctx.run_ui(input, |ui| {
                crate::ui::kit::apply(ui, Settings { animations: false, contrast, software: false });
                palette = Palette::of(ui);
                at = ui.add(Button::new(kind, Icon::Trash, "Demo", Density::Regular)).rect;
            });
            let boxed = drawn.shapes.iter().find_map(|s| match &s.shape {
                Shape::Rect(r) if r.rect == at => Some(r.clone()),
                _ => None,
            });
            let ink = drawn.shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.text == "Demo" => t.galley.job.sections.first().map(|s| s.format.color),
                _ => None,
            });
            out = boxed.zip(ink).map(|(b, ink)| (b, ink, at.size()));
            drawn.drop_without_applying_deltas();
        }
        let (boxed, ink, size) = out.expect("a box and a text");
        (boxed, ink, size, palette)
    }

    #[test]
    fn the_outlined_and_the_secondary_button_read_and_show_their_states() {
        for (name, theme, system) in themes() {
            let (_, _, answer, _) = button(Kind::Neutral, theme, system, (false, false));
            for kind in [Kind::Outlined, Kind::Secondary] {
                let said = format!("{name} {kind:?}");
                let (rest, ink, size, p) = button(kind, theme, system, (false, false));
                assert_eq!(size, answer, "{said}");
                if kind == Kind::Outlined {
                    assert_eq!((rest.fill, rest.stroke, ink), (Color32::TRANSPARENT, Stroke::new(1.5, p.red), p.red), "{said}");
                    for ground in [p.bg, p.card, p.red_card.fill] {
                        assert!(contrast(ink, ground) >= 4.5, "{said}: {ink:?} on {ground:?}");
                    }
                } else {
                    assert_eq!((rest.fill, rest.stroke, ink), (p.card, Stroke::new(1.0, p.outline), p.text), "{said}");
                    assert!(contrast(p.outline, p.bg) >= 3.0, "{said}");
                    for ground in [rest.fill, p.bg, p.card, p.red_card.fill] {
                        assert!(contrast(ink, ground) >= 4.5, "{said}: {ink:?} on {ground:?}");
                    }
                }
                let (hovered, ..) = button(kind, theme, system, (true, false));
                assert_eq!(hovered.stroke, Stroke::new(2.0, p.focus), "{said}");
                let (pressed, on, ..) = button(kind, theme, system, (true, true));
                assert_ne!(pressed.fill, rest.fill, "{said}");
                for ground in [p.bg, p.card, p.red_card.fill] {
                    let under = ground.blend(pressed.fill);
                    assert!(contrast(on, under) >= 4.5, "{said}: {on:?} on {under:?}");
                    // The press is seen on the ground it is on.
                    if kind == Kind::Outlined && system.is_none() {
                        assert!(contrast(ground, under) >= 1.05, "{said}: {under:?} is as {ground:?}");
                    }
                }
            }
        }
    }

    /// The shapes of a button that is off, with the pointer away, over it, or held down on it.
    fn off(kind: Kind, pointer: (bool, bool)) -> Vec<Shape> {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions());
        let mut at = Rect::NOTHING;
        let mut shapes = Vec::new();
        for frame in 0..4 {
            let mut events = Vec::new();
            if pointer.0 && frame >= 1 {
                events.push(egui::Event::PointerMoved(at.center()));
            }
            if pointer.1 && frame == 2 {
                let pos = at.center();
                events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
            }
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 200.0))), events, ..Default::default() };
            let drawn = ctx.run_ui(input, |ui| {
                at = ui.add_enabled(false, Button::new(kind, Icon::Trash, "Demo", Density::Regular)).rect;
            });
            shapes = drawn.shapes.iter().map(|s| s.shape.clone()).filter(|s| *s != Shape::Noop).collect();
            drawn.drop_without_applying_deltas();
        }
        shapes
    }

    #[test]
    fn a_button_that_is_off_shows_no_hover_or_press() {
        for kind in [Kind::Primary, Kind::Danger, Kind::Neutral, Kind::Quiet, Kind::Solid, Kind::Outlined, Kind::Secondary] {
            let rest = off(kind, (false, false));
            assert_eq!(off(kind, (true, false)), rest, "{kind:?} hovered");
            assert_eq!(off(kind, (true, true)), rest, "{kind:?} pressed");
        }
    }

    #[test]
    fn a_trend_points_the_way_it_went() {
        for (up, tip) in [(true, -4.0), (false, 4.0)] {
            let shapes = painted(|painter, _| trend(painter, pos2(50.0, 50.0), up, Color32::RED), None);
            let [Shape::Path(path)] = &shapes[..] else { panic!("{shapes:?}") };
            assert_eq!(path.points, [pos2(50.0, 50.0 + tip), pos2(55.0, 50.0 - tip), pos2(45.0, 50.0 - tip)]);
            assert!(path.closed && path.fill == Color32::RED);
        }
    }

    /// What `draw` paints in the palette of a theme.
    fn painted(draw: impl Fn(&egui::Painter, &Palette), contrast: Option<SystemColors>) -> Vec<Shape> {
        let ctx = egui::Context::default();
        let p = contrast.map_or_else(Palette::dark, |c| Palette::high_contrast(&c));
        let out = ctx.run_ui(egui::RawInput::default(), |ui| draw(ui.painter(), &p));
        let shapes = out.shapes.iter().map(|s| s.shape.clone()).filter(|s| *s != Shape::Noop).collect();
        out.drop_without_applying_deltas();
        shapes
    }

    #[test]
    fn a_share_bar_is_a_track_and_the_share_on_it() {
        let track = Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 12.0));
        for (name, _, system) in themes() {
            for (share, width) in [(0.5, Some(100.0)), (0.001, Some(4.0)), (-1.0, Some(4.0)), (7.0, Some(200.0)), (f32::NAN, None)] {
                for outlined in [false, true] {
                    let shapes = painted(|painter, p| share_bar(painter, p, track, share, Color32::RED, outlined), system);
                    let rects: Vec<_> = shapes.iter().filter_map(|s| match s { Shape::Rect(r) => Some(r.clone()), _ => None }).collect();
                    let said = format!("{name} {share} {outlined}: {rects:?}");
                    assert_eq!(rects[0].rect, track, "{said}");
                    assert_eq!(rects[0].corner_radius, egui::CornerRadius::same(6), "{said}");
                    assert_eq!(rects[0].stroke.width, if system.is_some() { 1.0 } else { 0.0 }, "{said}");
                    let Some(width) = width else {
                        assert_eq!(rects.len(), 1, "{said}");
                        continue;
                    };
                    let part = &rects[1];
                    // In high contrast an outline stands inside the track's border, apart from it.
                    let inset = if system.is_some() && outlined { 2.0 } else { 0.0 };
                    let room = track.shrink(inset);
                    let width = match share {
                        s if s >= 1.0 => room.width(),
                        0.5 => room.width() / 2.0,
                        _ => width,
                    };
                    assert_eq!(part.rect, Rect::from_min_size(room.min, vec2(width, room.height())), "{said}");
                    let (fill, stroke) = if outlined { (Color32::TRANSPARENT, Stroke::new(1.5, Color32::RED)) } else { (Color32::RED, Stroke::NONE) };
                    assert_eq!((part.fill, part.stroke), (fill, stroke), "{said}");
                }
            }
        }
    }

    #[test]
    fn a_report_rows_outline_in_high_contrast_is_inset_by_two_points_too() {
        let (.., system) = themes()[2];
        let track = Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 6.0));
        for (share, width) in [(1.0, 196.0), (0.001, 4.0)] {
            let shapes = painted(|painter, p| share_bar(painter, p, track, share, Color32::RED, true), system);
            let Shape::Rect(part) = &shapes[1] else { panic!("{shapes:?}") };
            assert_eq!(part.rect, Rect::from_min_size(pos2(12.0, 12.0), vec2(width, 2.0)), "{share}");
        }
    }

    #[test]
    fn nothing_of_a_share_bar_is_outside_a_track_narrower_than_the_least_share() {
        for (name, _, system) in themes() {
            for size in [vec2(3.0, 12.0), vec2(1.0, 6.0), vec2(0.0, 6.0)] {
                let track = Rect::from_min_size(pos2(10.0, 10.0), size);
                for (share, outlined) in [(0.001, false), (0.001, true), (1.0, false), (1.0, true)] {
                    for shape in painted(|painter, p| share_bar(painter, p, track, share, Color32::RED, outlined), system) {
                        let Shape::Rect(r) = shape else { panic!("{shape:?}") };
                        assert!(track.contains_rect(r.rect) && r.rect.width() >= 0.0 && r.rect.height() >= 0.0, "{name} {size:?} {share} {outlined}: {:?}", r.rect);
                    }
                }
            }
        }
    }

    /// A list scrolled so that its focused button is half out, at its `top` or its foot, or
    /// wholly out, with something under it: what the focus ring paints and what the list shows.
    fn ring_in_a_list(offset: f32, row: usize) -> (Option<Rect>, Rect) {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions());
        let (mut ring, mut view) = (None, Rect::NOTHING);
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0))), ..Default::default() };
            let mut focus = Color32::PLACEHOLDER;
            let out = ctx.run_ui(input, |ui| {
                focus = Palette::of(ui).focus;
                ui.add_space(40.0);
                let area = egui::ScrollArea::vertical().max_height(100.0).vertical_scroll_offset(offset);
                area.show(ui, |ui| {
                    view = ui.clip_rect();
                    for n in 0..8 {
                        let button = ui.add(Button::new(Kind::Quiet, Icon::Check, "Demo", Density::Regular));
                        if n == row {
                            button.request_focus();
                        }
                    }
                });
                ui.label("demo: what is under the list");
            });
            ring = out.shapes.iter().find_map(|s| match &s.shape {
                Shape::Rect(r) if r.stroke.width == 2.0 && r.stroke.color == focus => Some(r.rect),
                _ => None,
            });
            out.drop_without_applying_deltas();
        }
        (ring, view)
    }

    #[test]
    fn a_focus_ring_stays_inside_what_its_list_shows() {
        // Each row takes 28 points and the 3 between rows: the offsets leave the first and the
        // fourth half out.
        for (offset, row) in [(14.0, 0), (14.0, 3), (0.0, 1)] {
            let (ring, view) = ring_in_a_list(offset, row);
            let ring = ring.unwrap_or_else(|| panic!("{offset} {row}: no ring"));
            assert!(view.expand(0.01).contains_rect(ring), "{offset} {row}: {ring:?} past {view:?}");
        }
        assert_eq!(ring_in_a_list(0.0, 7).0, None, "a button out of sight has no ring");
    }

    /// Also for a caller that draws the ring of a widget it does not show.
    #[test]
    fn a_widget_wholly_out_of_the_clip_has_no_ring_though_the_ring_would_reach_in() {
        for (top, rings) in [(101.0, 0), (99.0, 1)] {
            let ctx = egui::Context::default();
            let mut found = 0;
            for _ in 0..3 {
                let mut focus = Color32::PLACEHOLDER;
                let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    focus = Palette::of(ui).focus;
                    ui.set_clip_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0)));
                    let rect = Rect::from_min_size(pos2(10.0, top), vec2(50.0, 20.0));
                    let response = ui.interact(rect, egui::Id::unique("demo"), Sense::click());
                    response.request_focus();
                    focus_ring(ui, &response);
                });
                found = out.shapes.iter().filter(|s| matches!(&s.shape, Shape::Rect(r) if r.stroke.color == focus)).count();
                out.drop_without_applying_deltas();
            }
            assert_eq!(found, rings, "{top}");
        }
    }

    #[test]
    fn every_kit_widget_paints_a_focus_ring() {
        for kind in [Kind::Primary, Kind::Danger, Kind::Neutral, Kind::Quiet, Kind::Solid, Kind::Outlined, Kind::Secondary] {
            assert!(ringed(|ui| ui.add(Button::new(kind, Icon::Check, "Demo", Density::Regular))), "{kind:?}");
        }
        // Only the destination in use can have the focus.
        assert!(
            ringed(|ui| {
                let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(80.0, 48.0));
                let tab = Destination { icon: Icon::Pie, label: "Demo", current: true, stop: true, labelled: true, density: Density::Regular };
                tab.show(ui, rect, egui::Id::unique("demo"))
            }),
            "a destination"
        );
    }
}
