//! The look: colours, fonts, icons, widgets, motion and the disk ring. Screens use it; no screen
//! writes a colour literal or a font size of its own.

pub mod disk;
pub mod fonts;
pub mod icons;
pub mod motion;
pub mod palette;
pub mod widgets;

use eframe::egui::{self, style::ScrollStyle, Stroke};

pub use fonts::{Density, Text};
pub use icons::Icon;
pub use palette::Palette;

use crate::platform::Settings;

/// Where the settings the styles were last made for are kept.
const APPLIED: &str = "wdc-kit-applied";

/// Installs the fonts. Before the first frame: a family is only known from the frame after.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts::definitions());
}

/// Makes the styles of both themes follow `settings`; on every frame, so that a change in Windows
/// takes effect on the next frame drawn.
pub fn apply(ui: &mut egui::Ui, settings: Settings) {
    let ctx = ui.ctx().clone();
    let id = egui::Id::unique(APPLIED);
    let key = (settings.contrast, settings.motion());
    if ctx.data(|d| d.get_temp::<(Option<crate::platform::SystemColors>, bool)>(id)) != Some(key) {
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.set_style_of(theme, style(theme, settings));
        }
        ctx.data_mut(|d| d.insert_temp(id, key));
        ui.set_style(ctx.style_of(ctx.theme()));
    }
}

/// The high contrast colours in force, if any.
fn contrast(ctx: &egui::Context) -> Option<crate::platform::SystemColors> {
    ctx.data(|d| d.get_temp::<(Option<crate::platform::SystemColors>, bool)>(egui::Id::unique(APPLIED))).and_then(|k| k.0)
}

/// The style of one theme.
pub fn style(theme: egui::Theme, settings: Settings) -> egui::Style {
    let p = match settings.contrast {
        Some(c) => Palette::high_contrast(&c),
        None if theme == egui::Theme::Dark => Palette::dark(),
        None => Palette::light(),
    };
    let mut s = egui::Style { visuals: p.visuals(), text_styles: fonts::text_styles(), ..Default::default() };
    s.spacing.item_spacing = egui::vec2(8.0, 4.0);
    s.spacing.button_padding = egui::vec2(8.0, 2.0);
    s.spacing.interact_size.y = 24.0;
    s.spacing.scroll = scroll_style();
    // The keyboard's focus is drawn with the stroke of a hovered or active widget.
    s.visuals.selection.stroke = Stroke::new(1.0, p.text);
    if !settings.motion() {
        s.animation_time = 0.0;
        s.scroll_animation = egui::style::ScrollAnimation::none();
    }
    s
}

/// A scroll bar that takes its own width and shows whenever something does not fit, its handle
/// in the widget's foreground colour.
pub fn scroll_style() -> ScrollStyle {
    ScrollStyle { foreground_color: true, ..ScrollStyle::solid() }
}
