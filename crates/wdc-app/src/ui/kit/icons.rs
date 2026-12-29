//! The icons: the subset of Lucide in `assets/fonts`, drawn as text of the icon family.

use eframe::egui::{Color32, FontId, Painter, Pos2};

use super::fonts::icon_family;

macro_rules! icons {
    ($($name:ident = $glyph:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon {
            $($name,)*
        }

        impl Icon {
            #[cfg(test)]
            pub const ALL: &'static [Icon] = &[$(Icon::$name,)*];

            pub fn glyph(self) -> char {
                match self {
                    $(Icon::$name => $glyph,)*
                }
            }
        }
    };
}

icons! {
    Plug = '\u{e37f}',
    Unplug = '\u{e45d}',
    Clock = '\u{e087}',
    Package = '\u{e129}',
    Trash = '\u{e18e}',
    List = '\u{e1d0}',
    Disk = '\u{e0ed}',
    Info = '\u{e0f9}',
    Undo = '\u{e2a1}',
    Warning = '\u{e193}',
    ArrowDown = '\u{e042}',
    Back = '\u{e06e}',
    Check = '\u{e06c}',
    Close = '\u{e1b2}',
    Pause = '\u{e12e}',
    Play = '\u{e13c}',
    Face = '\u{e371}',
    Sun = '\u{e178}',
    Moon = '\u{e11e}',
    Languages = '\u{e0fe}',
    Person = '\u{e19f}',
    Alert = '\u{e077}',
    Pie = '\u{e06b}',
    Trend = '\u{e191}',
    Help = '\u{e082}',
    Grid = '\u{e0ff}',
    Programs = '\u{e426}',
    ChevronRight = '\u{e06f}',
    ChevronDown = '\u{e06d}',
    Code = '\u{e093}',
    Globe = '\u{e0e8}',
    Puzzle = '\u{e29c}',
    Cpu = '\u{e0a9}',
    History = '\u{e1f5}',
    Refresh = '\u{e145}',
    Lock = '\u{e10b}',
    Memory = '\u{e445}',
    Bug = '\u{e20c}',
    Settings = '\u{e154}',
    Say = '\u{e575}',
    Grip = '\u{e0eb}',
    Dock = '\u{e431}',
    Float = '\u{e3af}',
    Copy = '\u{e09e}',
}

impl Icon {
    /// Draws the icon in a font of `size` points, what it draws centred at `at`: the glyph's own
    /// bounds, not the line it would stand on.
    pub fn paint(self, painter: &Painter, at: Pos2, size: f32, colour: Color32) {
        let glyph = painter.layout_no_wrap(self.glyph().to_string(), FontId::new(size, icon_family()), colour);
        painter.galley(at - glyph.mesh_bounds.center().to_vec2(), glyph, colour);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{self, pos2, vec2, Rect, Shape, Widget};

    use super::*;
    use crate::ui::kit::widgets::{cap_middle, Button, Kind};
    use crate::ui::kit::{fonts, Density, Text};

    /// Draws `button` at `zoom` and returns its rectangle and where the icon's ink is.
    fn painted(ctx: &egui::Context, zoom: f32, button: impl Fn() -> Button<'static>) -> (Rect, Rect) {
        let mut rect = Rect::NOTHING;
        let mut ink = Vec::new();
        for _ in 0..2 {
            let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 200.0))), ..Default::default() };
            input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(zoom);
            let out = ctx.run_ui(input, |ui| rect = button().ui(ui).rect);
            ink = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.job.sections.iter().any(|s| s.format.font_id.family == icon_family()) => {
                        Some(t.visual_bounding_rect())
                    }
                    _ => None,
                })
                .collect();
            out.drop_without_applying_deltas();
        }
        assert_eq!(ink.len(), 1);
        (rect, ink[0])
    }

    #[test]
    fn an_icon_is_in_the_middle_of_its_button_or_level_with_the_letters_beside_it() {
        for zoom in [1.0, 1.5, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_fonts(fonts::definitions());
            for &icon in Icon::ALL {
                for density in [Density::Regular, Density::Compact, Density::Tiny] {
                    let (button, ink) = painted(&ctx, zoom, || Button::new(Kind::Quiet, icon, "", density));
                    let off = ink.center() - button.center();
                    assert!(off.x.abs() <= 1.0 && off.y.abs() <= 1.0, "{icon:?} at {zoom}: {off:?}");

                    let (button, ink) = painted(&ctx, zoom, || Button::new(Kind::Primary, icon, "Approve", density));
                    let mut letters = 0.0;
                    let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                        let font = Text::Strong.font(density);
                        let height = ui.painter().layout_no_wrap("H".into(), font.clone(), Color32::WHITE).size().y;
                        letters = button.center().y - height / 2.0 + cap_middle(ui.painter(), font);
                    });
                    out.drop_without_applying_deltas();
                    assert!((ink.center().y - letters).abs() <= 1.0, "{icon:?} at {zoom}: {} {letters}", ink.center().y);
                }
            }
        }
    }
}
