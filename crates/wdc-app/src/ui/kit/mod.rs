//! The look: colours, fonts, icons, widgets, motion and the disk ring. Screens use it; no screen
//! writes a colour literal or a font size of its own.
//!
//! | To show | Call |
//! |---|---|
//! | the disk, its slice and the quarantine | [`disk::ring`] with a [`disk::Ring`] and its [`disk::Scene`] |
//! | parts a person can choose | [`disk::choose`] with [`disk::Choices`]; a node's id is [`disk::part_id`] |
//! | the quarantine as the subject | `Ring { lit: true, .. }` |
//! | what a scan has not read | [`disk::Key::Unread`] in [`disk::parts`], or in [`disk::Ring`]'s `keys` |
//! | a drawing of a screen's own over the ring | [`disk::angles`] and [`disk::radii`] |
//! | what happened to the slice | `ring` at `progress(.., motion::MOVE)` (`DELETE`, `PURGE`, `RESTORE`; `ASK` for a lift) |
//! | parts that change (scan, drill-in) | [`disk::parts`], with [`disk::Pace::Scan`] while scanning |
//! | a transition of its own | [`motion::progress`] |
//! | a figure that counts | [`motion::count`] with a `progress` |
//! | a bar that grows | its share times `progress(.., motion::GROW)` |
//! | rows that come in | [`motion::enter`], one `id` for the list |
//! | a row whose act is done | [`motion::leave`], until it returns true |
//!
//! `allowed` is `platform.read().motion()`: false shows the end at once.

pub mod disk;
pub mod fonts;
pub mod icons;
pub mod motion;
pub mod palette;
pub mod text;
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
    s.spacing.button_padding = egui::vec2(12.0, 4.0);
    s.spacing.interact_size.y = 24.0;
    // Check boxes, combos, menus and the tree, on the same 4-point grid as the kit's widgets.
    s.spacing.icon_width = 18.0;
    s.spacing.icon_width_inner = 10.0;
    s.spacing.icon_spacing = 8.0;
    s.spacing.indent = 20.0;
    s.spacing.menu_margin = egui::Margin::same(8);
    let w = &mut s.visuals.widgets;
    for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        state.corner_radius = egui::CornerRadius::same(8);
    }
    s.visuals.window_corner_radius = egui::CornerRadius::same(12);
    s.visuals.menu_corner_radius = egui::CornerRadius::same(10);
    s.spacing.scroll = scroll_style();
    // The keyboard's focus is drawn with the stroke of a hovered or active widget.
    // egui also writes selected text in it: in high contrast it stands on the highlight.
    s.visuals.selection.stroke = Stroke::new(1.0, if p.high_contrast { p.on_primary } else { p.text });
    if !settings.motion() {
        s.animation_time = 0.0;
        s.scroll_animation = egui::style::ScrollAnimation::none();
    }
    s
}

/// A scroll bar that takes its own width and shows whenever something does not fit, its handle
/// in the widget's foreground colour.
pub fn scroll_style() -> ScrollStyle {
    ScrollStyle { foreground_color: true, bar_width: 6.0, bar_inner_margin: 2.0, ..ScrollStyle::solid() }
}

/// The width a scroll bar takes beside what it scrolls.
pub fn gutter() -> f32 {
    let s = scroll_style();
    s.bar_inner_margin + s.bar_width + s.bar_outer_margin
}

/// Shows `area` with the palette's handle; what is inside keeps the widgets' own colours.
pub fn scroll<R>(ui: &mut egui::Ui, area: egui::ScrollArea, inside: impl FnOnce(&mut egui::Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
    let own = ui.visuals().widgets.clone();
    let [rest, hovered, dragged] = Palette::of(ui).handle_inks();
    let w = &mut ui.visuals_mut().widgets;
    w.inactive.fg_stroke.color = rest;
    w.hovered.fg_stroke.color = hovered;
    w.active.fg_stroke.color = dragged;
    let shown = area.show(ui, |ui| {
        ui.visuals_mut().widgets = own.clone();
        inside(ui)
    });
    ui.visuals_mut().widgets = own;
    shown
}
