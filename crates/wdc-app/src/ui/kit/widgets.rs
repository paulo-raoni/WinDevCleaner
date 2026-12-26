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
}

const ICON: f32 = 16.0;
const GAP: f32 = 8.0;

impl<'a> Button<'a> {
    pub fn new(kind: Kind, icon: Icon, text: &'a str, density: Density) -> Button<'a> {
        Button { kind, icon, text, name: None, density, size: None }
    }

    fn pad(&self) -> egui::Vec2 {
        match self.kind {
            Kind::Quiet | Kind::Solid => vec2(self.density.pick(10.0, 8.0, 6.0), 4.0),
            _ => vec2(self.density.pick(16.0, 10.0, 8.0), self.density.pick(12.0, 8.0, 4.0)),
        }
    }

    fn font(&self) -> egui::FontId {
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
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let (fill, ink, edge) = match self.kind {
            Kind::Primary => (p.primary, p.on_primary, p.primary),
            Kind::Danger => (p.danger, p.on_danger, p.danger),
            Kind::Neutral => (p.neutral, p.on_neutral, p.neutral),
            Kind::Quiet => (p.raised, p.text, p.border),
            Kind::Solid => (p.amber_fill, p.on_amber, p.amber_fill),
        };
        let fill = if !p.high_contrast && ui.is_enabled() && response.is_pointer_button_down_on() {
            fill.lerp_to_gamma(Color32::BLACK, 0.2)
        } else {
            fill
        };
        let edge = if response.hovered() && ui.is_enabled() { p.focus } else { edge };
        let painter = ui.painter();
        painter.rect(rect, 8.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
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

/// A destination of the navigation: its icon above its name, or the icon alone with the name in
/// a tooltip. The one in use is marked by fill, outline and weight, is the only one Tab stops on,
/// and says to assistive technology that it is selected.
pub struct Destination<'a> {
    pub icon: Icon,
    pub label: &'a str,
    pub current: bool,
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
        let sense = if self.current { Sense::click() } else { Sense::CLICK };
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
        if self.labelled {
            response
        } else {
            response.on_hover_text(self.label)
        }
    }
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

/// The ring around the widget the keyboard is on.
pub fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        let stroke = Stroke::new(2.0, Palette::of(ui).focus);
        ui.painter().with_clip_rect(response.rect.expand(5.0)).rect_stroke(response.rect.expand(2.0), 10.0, stroke, StrokeKind::Outside);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2, Rect, Shape};

    use super::*;
    use crate::ui::kit::fonts;

    /// Whether drawing `widget`, with the focus, paints a ring in the focus colour.
    fn ringed(widget: impl Fn(&mut Ui) -> Response) -> bool {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions());
        let mut ringed = false;
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 200.0))), ..Default::default() };
            let mut focus = Color32::PLACEHOLDER;
            let out = ctx.run_ui(input, |ui| {
                focus = Palette::of(ui).focus;
                widget(ui).request_focus();
            });
            ringed = out.shapes.iter().any(|s| matches!(&s.shape, Shape::Rect(r) if r.stroke.width == 2.0 && r.stroke.color == focus));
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

    #[test]
    fn every_kit_widget_paints_a_focus_ring() {
        for kind in [Kind::Primary, Kind::Danger, Kind::Neutral, Kind::Quiet, Kind::Solid] {
            assert!(ringed(|ui| ui.add(Button::new(kind, Icon::Check, "Demo", Density::Regular))), "{kind:?}");
        }
        // Only the destination in use can have the focus.
        assert!(
            ringed(|ui| {
                let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(80.0, 48.0));
                let tab = Destination { icon: Icon::Pie, label: "Demo", current: true, labelled: true, density: Density::Regular };
                tab.show(ui, rect, egui::Id::unique("demo"))
            }),
            "a destination"
        );
    }
}
