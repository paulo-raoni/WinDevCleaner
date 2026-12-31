//! The colours, by role: dark, light and Windows' high contrast. Everything drawn asks the
//! palette of the current `Ui`.

use eframe::egui::{self, Color32, Stroke, Visuals};
use eframe::epaint::FontColorTransferFunction;

use crate::platform::SystemColors;

/// How much of a pixel a glyph covers is how opaque it is drawn there.
const TEXT_COVERAGE: FontColorTransferFunction = FontColorTransferFunction::Off;

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// A card with a tint: its fill and its edge.
#[derive(Clone, Copy, Debug)]
pub struct Tint {
    pub fill: Color32,
    pub edge: Color32,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub high_contrast: bool,
    /// The window.
    pub bg: Color32,
    /// Cards.
    pub card: Color32,
    /// Controls and raised things.
    pub raised: Color32,
    pub text: Color32,
    pub text_2: Color32,
    pub text_3: Color32,
    /// Lines that only decorate.
    pub border: Color32,
    /// The outline that is the only sign of a control.
    pub outline: Color32,
    pub focus: Color32,
    pub blue: Color32,
    pub teal: Color32,
    pub amber: Color32,
    pub red: Color32,
    /// Fills, each with the colour of the text on it.
    pub primary: Color32,
    pub on_primary: Color32,
    pub danger: Color32,
    pub on_danger: Color32,
    /// Reject and Cancel: as heavy as Approve.
    pub neutral: Color32,
    pub on_neutral: Color32,
    pub amber_card: Tint,
    pub teal_card: Tint,
    pub red_card: Tint,
    /// The slice of the ring that moves, and the one that is deleted.
    pub amber_fill: Color32,
    /// The text on an amber fill.
    pub on_amber: Color32,
    /// The destination in use in the navigation: its fill, outline and text.
    pub current: Tint,
    pub on_current: Color32,
    pub red_fill: Color32,
    /// The segments of the ring, and the quarantine's ring inside it.
    pub segments: [Color32; 6],
    pub track: Color32,
    /// The ring's plate, from its top to its foot, and the soft light around it.
    pub plate: [Color32; 2],
    pub glow: Color32,
    /// The handle of a scroll bar at rest: the least strong colour that still stands out.
    pub handle: Color32,
}

impl Palette {
    /// The palette of what `ui` is drawn in.
    pub fn of(ui: &egui::Ui) -> Palette {
        Palette::chosen(ui.ctx(), ui.visuals().dark_mode)
    }

    /// The palette of the window, for what is painted on a layer of its own.
    pub fn of_window(ctx: &egui::Context) -> Palette {
        Palette::chosen(ctx, ctx.theme() == egui::Theme::Dark)
    }

    fn chosen(ctx: &egui::Context, dark: bool) -> Palette {
        match super::contrast(ctx) {
            Some(c) => Palette::high_contrast(&c),
            None if dark => Palette::dark(),
            None => Palette::light(),
        }
    }

    pub fn dark() -> Palette {
        Palette {
            dark: true,
            high_contrast: false,
            bg: hex(0x0b0f1a),
            card: hex(0x111827),
            raised: hex(0x1f2937),
            text: hex(0xf9fafb),
            text_2: hex(0xcbd5e1),
            text_3: hex(0x9ca3af),
            border: hex(0x374151),
            outline: hex(0x9ca3af),
            focus: hex(0x60a5fa),
            blue: hex(0x60a5fa),
            teal: hex(0x2dd4bf),
            amber: hex(0xfbbf24),
            red: hex(0xf87171),
            primary: hex(0x2563eb),
            on_primary: Color32::WHITE,
            danger: hex(0xb91c1c),
            on_danger: Color32::WHITE,
            neutral: hex(0xe5e7eb),
            on_neutral: hex(0x111827),
            amber_card: Tint { fill: hex(0x231f1f), edge: hex(0xfbbf24) },
            teal_card: Tint { fill: hex(0x102a33), edge: hex(0x2dd4bf) },
            red_card: Tint { fill: hex(0x261a28), edge: hex(0xef4444) },
            amber_fill: hex(0xfbbf24),
            on_amber: hex(0x1a1203),
            current: Tint { fill: hex(0x172744), edge: hex(0x3b82f6) },
            on_current: hex(0xf9fafb),
            red_fill: hex(0xdc2626),
            segments: [hex(0x2f70e0), hex(0x4f82cf), hex(0x1f8a76), hex(0x6b7fa8), hex(0x516ba6), hex(0x76829a)],
            track: hex(0x1a2333),
            plate: [hex(0x22304d), hex(0x101828)],
            glow: Color32::from_rgba_unmultiplied(0x3b, 0x82, 0xf6, 52),
            handle: hex(0x6b7385),
        }
    }

    pub fn light() -> Palette {
        Palette {
            dark: false,
            high_contrast: false,
            bg: hex(0xf4f7fb),
            card: hex(0xffffff),
            raised: hex(0xeef2f8),
            text: hex(0x13203a),
            text_2: hex(0x33415c),
            text_3: hex(0x566175),
            border: hex(0xd3dbe8),
            outline: hex(0x566175),
            focus: hex(0x2563eb),
            blue: hex(0x1d56d0),
            teal: hex(0x0f766e),
            amber: hex(0x8a5a00),
            red: hex(0xb91c1c),
            primary: hex(0x2563eb),
            on_primary: Color32::WHITE,
            danger: hex(0xb91c1c),
            on_danger: Color32::WHITE,
            neutral: hex(0x33415c),
            on_neutral: Color32::WHITE,
            amber_card: Tint { fill: hex(0xfdf3e0), edge: hex(0xb7791f) },
            teal_card: Tint { fill: hex(0xe8f4f3), edge: hex(0x0f766e) },
            red_card: Tint { fill: hex(0xfbeaea), edge: hex(0xdc2626) },
            amber_fill: hex(0xb7791f),
            on_amber: hex(0x1a1203),
            current: Tint { fill: hex(0xebf1fd), edge: hex(0x2563eb) },
            on_current: hex(0x13203a),
            red_fill: hex(0xb91c1c),
            segments: [hex(0x2563eb), hex(0x3f74cc), hex(0x0f766e), hex(0x5b6e93), hex(0x3d5688), hex(0x66738a)],
            track: hex(0xdde5f0),
            plate: [hex(0xffffff), hex(0xdfe7f3)],
            glow: Color32::from_rgba_unmultiplied(0x25, 0x63, 0xeb, 31),
            handle: hex(0x828b9d),
        }
    }

    /// Windows' high contrast: its colours only. Meaning is carried by words, icons, edges and
    /// the hatch pattern.
    pub fn high_contrast(c: &SystemColors) -> Palette {
        let luma = |c: Color32| u32::from(c.r()) * 3 + u32::from(c.g()) * 6 + u32::from(c.b());
        let tint = Tint { fill: c.window, edge: c.window_text };
        Palette {
            dark: luma(c.window) < luma(c.window_text),
            high_contrast: true,
            bg: c.window,
            card: c.window,
            raised: c.window,
            text: c.window_text,
            text_2: c.window_text,
            text_3: c.window_text,
            border: c.window_text,
            outline: c.window_text,
            focus: c.highlight,
            blue: c.hotlight,
            teal: c.window_text,
            amber: c.window_text,
            red: c.window_text,
            primary: c.highlight,
            on_primary: c.highlight_text,
            danger: c.highlight,
            on_danger: c.highlight_text,
            neutral: c.window_text,
            on_neutral: c.window,
            amber_card: tint,
            teal_card: tint,
            red_card: tint,
            amber_fill: c.highlight,
            on_amber: c.highlight_text,
            current: Tint { fill: c.highlight, edge: c.window_text },
            on_current: c.highlight_text,
            red_fill: c.window_text,
            // High contrast draws what stays as outlines in this colour.
            segments: [c.window_text; 6],
            track: c.window,
            plate: [c.window; 2],
            glow: Color32::TRANSPARENT,
            handle: c.window_text,
        }
    }

    /// The colours of a scroll bar's handle: at rest, under the pointer and dragged.
    pub fn handle_inks(&self) -> [Color32; 3] {
        [self.handle, self.text_3, self.text_2]
    }

    /// egui's own widgets in these colours.
    pub fn visuals(&self) -> Visuals {
        let mut v = if self.dark { Visuals::dark() } else { Visuals::light() };
        // Light text on dark is not thickened: regular text then looks regular, as in light.
        v.text_options.color_transfer_function = TEXT_COVERAGE;
        v.panel_fill = self.bg;
        v.window_fill = self.card;
        v.window_stroke = Stroke::new(1.0, self.outline);
        v.extreme_bg_color = self.raised;
        v.text_edit_bg_color = Some(self.raised);
        v.faint_bg_color = self.card;
        v.code_bg_color = self.raised;
        v.weak_text_color = Some(self.text_3);
        // egui's own caret is a blue of its own.
        if self.high_contrast {
            v.text_cursor.stroke.color = self.text;
        }
        v.hyperlink_color = self.blue;
        v.warn_fg_color = self.amber;
        v.error_fg_color = self.red;
        v.selection.bg_fill = if self.high_contrast { self.primary } else { self.primary.gamma_multiply(0.45) };
        let w = &mut v.widgets;
        for (state, edge, ink) in [
            (&mut w.noninteractive, self.border, self.text),
            (&mut w.inactive, self.border, self.text_3),
            (&mut w.hovered, self.focus, self.text_2),
            (&mut w.active, self.focus, self.text),
            (&mut w.open, self.border, self.text_2),
        ] {
            state.bg_stroke = Stroke::new(1.0, edge);
            state.fg_stroke = Stroke::new(1.0, ink);
            state.bg_fill = self.raised;
            state.weak_bg_fill = self.raised;
        }
        // The text of a control is the text colour; its foreground stroke also draws the handle
        // of a scroll bar, and a label's text takes the noninteractive one.
        v.override_text_color = None;
        v
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let lin = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    pub(crate) fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// The colours of Windows' "High contrast black" theme.
    fn system() -> SystemColors {
        SystemColors {
            window: Color32::BLACK,
            window_text: Color32::WHITE,
            highlight: hex(0x1aebff),
            highlight_text: Color32::BLACK,
            hotlight: hex(0xffff00),
            gray_text: hex(0x3ff23f),
        }
    }

    fn all() -> [(&'static str, Palette); 3] {
        [("dark", Palette::dark()), ("light", Palette::light()), ("high contrast", Palette::high_contrast(&system()))]
    }

    #[test]
    fn every_text_on_every_background_it_is_drawn_on_reads() {
        for (name, p) in all() {
            let plain = [p.bg, p.card, p.raised];
            let mut pairs = Vec::new();
            for bg in plain {
                pairs.extend([p.text, p.text_2, p.text_3, p.blue, p.teal, p.amber, p.red].map(|fg| (fg, bg)));
            }
            // What a tinted card holds: its label, answer and detail, and its own colour.
            for (tint, own) in [(p.amber_card, p.amber), (p.teal_card, p.teal), (p.red_card, p.red)] {
                pairs.extend([p.text, p.text_2, p.text_3, own].map(|fg| (fg, tint.fill)));
            }
            pairs.extend([(p.on_primary, p.primary), (p.on_danger, p.danger), (p.on_neutral, p.neutral)]);
            pairs.extend([(p.on_amber, p.amber_fill), (p.on_current, p.current.fill)]);
            for (fg, bg) in pairs {
                let c = contrast(fg, bg);
                assert!(c >= 4.5, "{name}: {fg:?} on {bg:?} is {c:.2}:1");
            }
        }
    }

    #[test]
    fn every_pair_of_high_contrast_reads_in_each_of_windows_schemes() {
        for (name, c) in schemes() {
            let p = Palette::high_contrast(&c);
            let settings = crate::platform::Settings { animations: false, contrast: Some(c), software: false };
            let v = super::super::style(egui::Theme::Dark, settings).visuals;
            let mut pairs = vec![("selected text", v.selection.stroke.color, v.selection.bg_fill)];
            for bg in [p.bg, p.card, p.raised] {
                pairs.extend([p.text, p.text_2, p.text_3, p.blue, p.teal, p.amber, p.red].map(|fg| ("text", fg, bg)));
            }
            for (tint, own) in [(p.amber_card, p.amber), (p.teal_card, p.teal), (p.red_card, p.red)] {
                pairs.extend([p.text, p.text_2, p.text_3, own].map(|fg| ("card", fg, tint.fill)));
            }
            pairs.extend([
                ("primary", p.on_primary, p.primary),
                ("danger", p.on_danger, p.danger),
                ("neutral", p.on_neutral, p.neutral),
                ("amber", p.on_amber, p.amber_fill),
                ("current", p.on_current, p.current.fill),
            ]);
            for (what, fg, bg) in pairs {
                let c = contrast(fg, bg);
                assert!(c >= 4.5, "{name}: {what} {fg:?} on {bg:?} is {c:.2}:1");
            }
        }
    }

    /// The default colours of Windows 11's four contrast themes.
    pub(crate) fn schemes() -> [(&'static str, SystemColors); 4] {
        let of = |window, text, highlight, highlight_text, hotlight, gray| SystemColors {
            window: hex(window),
            window_text: hex(text),
            highlight: hex(highlight),
            highlight_text: hex(highlight_text),
            hotlight: hex(hotlight),
            gray_text: hex(gray),
        };
        [
            ("Aquatic", of(0x202020, 0xffffff, 0x8ee3f0, 0x263b50, 0x75e9fc, 0xa6a6a6)),
            ("Desert", of(0xfffaef, 0x3d3d3d, 0x903909, 0xfff5e3, 0x1c5e75, 0x676767)),
            ("Dusk", of(0x2d3236, 0xffffff, 0xa1bfde, 0x212d3b, 0x70ebde, 0xa6a6a6)),
            ("Night sky", of(0x000000, 0xffffff, 0xd6b4fd, 0x2b2b2b, 0x8080ff, 0xa6a6a6)),
        ]
    }

    #[test]
    fn focus_outlines_segments_and_scroll_bars_stand_out() {
        for (name, p) in all() {
            let mut pairs = Vec::new();
            for bg in [p.bg, p.card, p.raised] {
                pairs.extend([("focus", p.focus, bg), ("outline", p.outline, bg)]);
            }
            for s in p.segments {
                pairs.push(("segment", s, p.bg));
            }
            pairs.push(("the current destination's outline", p.current.edge, p.card));
            pairs.extend([("moving slice", p.amber_fill, p.bg), ("deleted slice", p.red_fill, p.bg)]);
            let v = p.visuals();
            for (state, w) in [("idle", &v.widgets.inactive), ("hovered", &v.widgets.hovered), ("dragged", &v.widgets.active)] {
                pairs.push((state, w.fg_stroke.color, v.extreme_bg_color));
            }
            for (what, fg, bg) in pairs {
                let c = contrast(fg, bg);
                assert!(c >= 3.0, "{name}: {what} {fg:?} on {bg:?} is {c:.2}:1");
            }
        }
        assert!(super::super::scroll_style().foreground_color && !super::super::scroll_style().floating);
        assert_eq!(super::super::scroll_style().bar_width, 6.0);
    }

    #[test]
    fn a_scroll_handle_stands_out_and_is_no_stronger_than_that_at_rest() {
        for (name, p) in all() {
            let track = p.visuals().extreme_bg_color;
            for ink in p.handle_inks() {
                assert!(contrast(ink, track) >= 3.0, "{name}: {ink:?} on {track:?}");
            }
            if !p.high_contrast {
                assert!(contrast(p.handle, track) <= 3.3, "{name}: {}", contrast(p.handle, track));
            }
        }
    }

    #[test]
    fn the_outline_of_a_control_with_words_or_an_icon_is_the_border_colour() {
        for (name, p) in all() {
            let v = p.visuals();
            assert_eq!(v.widgets.inactive.bg_stroke.color, p.border, "{name}");
            assert_eq!(v.widgets.open.bg_stroke.color, p.border, "{name}");
            assert_eq!(v.text_options.color_transfer_function, FontColorTransferFunction::Off, "{name}");
        }
    }
}
