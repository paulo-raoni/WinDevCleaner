//! The fonts and the named text styles. egui's default fonts stay behind them, because a path may
//! hold any alphabet.

use std::collections::BTreeMap;
use std::sync::Arc;

use eframe::egui::{FontData, FontDefinitions, FontFamily, FontId, FontTweak, RichText, TextStyle};
use eframe::epaint::text::VariationCoords;

/// A variable font: one file for every weight.
const INTER: &[u8] = include_bytes!("../../../assets/fonts/Inter-latin.ttf");
const MONO: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-latin.ttf");
const ICONS: &[u8] = include_bytes!("../../../assets/fonts/Lucide-subset.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
    Bold,
}

impl Weight {
    pub fn family(self) -> FontFamily {
        match self {
            Weight::Regular => FontFamily::Proportional,
            Weight::Medium => FontFamily::Name("medium".into()),
            Weight::Semibold => FontFamily::Name("semibold".into()),
            Weight::Bold => FontFamily::Name("bold".into()),
        }
    }
}

/// The family that holds the icons alone.
pub fn icon_family() -> FontFamily {
    FontFamily::Name("icons".into())
}

pub fn definitions() -> FontDefinitions {
    let mut d = FontDefinitions::default();
    let fallback = d.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    // Optical size follows how large the weight is used.
    for (name, weight, wght, opsz) in [
        ("inter", Weight::Regular, 400.0, 14.0),
        ("inter-medium", Weight::Medium, 500.0, 14.0),
        ("inter-semibold", Weight::Semibold, 600.0, 18.0),
        ("inter-bold", Weight::Bold, 700.0, 28.0),
    ] {
        let tweak = FontTweak { coords: VariationCoords::new([(b"wght", wght), (b"opsz", opsz)]), ..Default::default() };
        d.font_data.insert(name.into(), Arc::new(FontData::from_static(INTER).tweak(tweak)));
        let mut family = vec![name.to_string()];
        family.extend(fallback.iter().cloned());
        d.families.insert(weight.family(), family);
    }
    d.font_data.insert("mono".into(), Arc::new(FontData::from_static(MONO)));
    d.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    d.font_data.insert("icons".into(), Arc::new(FontData::from_static(ICONS)));
    d.families.insert(icon_family(), vec!["icons".into()]);
    d
}

/// How much room the window has: its sizes and paddings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Density {
    Regular,
    /// The smallest window, 640x400.
    Compact,
    /// The smallest window enlarged, down to 320x200 points.
    Tiny,
}

impl Density {
    /// For a window of this size in points.
    pub fn of(width: f32, height: f32) -> Density {
        if width >= 900.0 && height >= 600.0 {
            Density::Regular
        } else if width >= 480.0 && height >= 300.0 {
            Density::Compact
        } else {
            Density::Tiny
        }
    }

    pub fn pick<T>(self, regular: T, compact: T, tiny: T) -> T {
        match self {
            Density::Regular => regular,
            Density::Compact => compact,
            Density::Tiny => tiny,
        }
    }
}

/// A named text style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    /// The act of a request.
    Title,
    /// A section, or who asks.
    Heading,
    /// The short answer of a card, and the time left.
    Figure,
    Strong,
    Body,
    Small,
    Mono,
    /// An item's name in the list, the line under it and its size.
    Name,
    Line,
    Size,
    /// The screens of a request, a draft and a result: who asks, the line under the title, what
    /// the bar and the buttons say, a heading of a list, and what a row opens.
    Who,
    Lead,
    Bar,
    Section,
    Open,
    OpenStrong,
    OpenPath,
    /// The title of a request, a draft and a result, and the line under it on undoing.
    Head,
    Undo,
}

impl Text {
    pub fn font(self, d: Density) -> FontId {
        let (size, weight) = match self {
            Text::Title => (d.pick(30.0, 20.0, 16.0), Weight::Bold),
            Text::Heading => (d.pick(15.0, 13.0, 12.0), Weight::Semibold),
            Text::Figure => (d.pick(18.0, 14.0, 13.0), Weight::Bold),
            Text::Strong => (d.pick(14.0, 13.0, 12.0), Weight::Semibold),
            Text::Body => (d.pick(14.0, 12.5, 12.0), Weight::Regular),
            Text::Small => (d.pick(13.0, 11.5, 11.0), Weight::Regular),
            Text::Name => (d.pick(20.0, 17.0, 12.5), Weight::Semibold),
            Text::Line => (d.pick(16.0, 14.0, 11.5), Weight::Regular),
            Text::Size => (d.pick(20.0, 17.0, 13.0), Weight::Bold),
            Text::Who => (d.pick(15.0, 14.0, 12.0), Weight::Semibold),
            Text::Lead => (d.pick(16.0, 14.0, 11.5), Weight::Regular),
            Text::Bar => (d.pick(14.0, 14.0, 11.0), Weight::Regular),
            Text::Section => (d.pick(16.0, 14.0, 12.0), Weight::Semibold),
            Text::Open => (d.pick(13.0, 13.0, 11.0), Weight::Regular),
            Text::OpenStrong => (d.pick(13.0, 13.0, 11.0), Weight::Semibold),
            Text::OpenPath => return FontId::new(d.pick(13.0, 13.0, 11.0), FontFamily::Monospace),
            Text::Head => (d.pick(36.0, 24.0, 16.0), Weight::Bold),
            Text::Undo => (d.pick(18.0, 15.0, 11.5), Weight::Semibold),
            Text::Mono => return FontId::new(d.pick(12.5, 11.5, 11.0), FontFamily::Monospace),
        };
        FontId::new(size, weight.family())
    }

    /// `text` in this style.
    pub fn rich(self, d: Density, text: impl Into<String>) -> RichText {
        RichText::new(text).font(self.font(d))
    }
}

/// The styles egui's own widgets use.
pub fn text_styles() -> BTreeMap<TextStyle, FontId> {
    [
        (TextStyle::Body, FontId::new(14.0, Weight::Regular.family())),
        (TextStyle::Button, FontId::new(14.0, Weight::Medium.family())),
        (TextStyle::Heading, FontId::new(16.0, Weight::Semibold.family())),
        (TextStyle::Small, FontId::new(12.0, Weight::Regular.family())),
        (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use eframe::egui;
    use wdc_core::i18n::{Lang, Msg};

    use super::*;
    use crate::ui::kit::Icon;

    #[test]
    fn every_character_of_every_message_and_every_icon_has_a_glyph() {
        let ctx = egui::Context::default();
        ctx.set_fonts(definitions());
        let out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.drop_without_applying_deltas();
        let families =
            [Weight::Regular, Weight::Medium, Weight::Semibold, Weight::Bold].map(Weight::family).into_iter().chain([FontFamily::Monospace]);
        for family in families {
            let font = FontId::new(14.0, family);
            for &m in Msg::ALL {
                for lang in [Lang::En, Lang::PtBr] {
                    for c in m.text(lang).chars().filter(|c| !c.is_control()) {
                        assert!(ctx.fonts_mut(|f| f.has_glyph(&font, c)), "{:?} has no glyph for {c:?} ({m:?})", font.family);
                    }
                }
            }
        }
        let font = FontId::new(14.0, icon_family());
        for icon in Icon::ALL {
            assert!(ctx.fonts_mut(|f| f.has_glyph(&font, icon.glyph())), "{icon:?} has no glyph");
        }
    }
}
