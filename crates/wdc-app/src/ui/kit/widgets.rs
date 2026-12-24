//! Buttons and cards painted by the kit.

use eframe::egui::{self, accesskit::Role, pos2, vec2, Color32, Response, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo};

use super::{Density, Icon, Palette, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Danger,
    /// As heavy as the primary one.
    Neutral,
    /// A quiet button of the frame.
    Quiet,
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
            Kind::Quiet => vec2(self.density.pick(10.0, 8.0, 6.0), 4.0),
            _ => vec2(self.density.pick(16.0, 10.0, 8.0), self.density.pick(12.0, 8.0, 4.0)),
        }
    }

    fn font(&self) -> egui::FontId {
        match self.kind {
            Kind::Quiet => Text::Strong.font(if self.density == Density::Regular { Density::Compact } else { self.density }),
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
        let height = if self.kind == Kind::Quiet { self.density.pick(28.0, 24.0, 22.0) } else { Self::base_height(self.density) };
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
