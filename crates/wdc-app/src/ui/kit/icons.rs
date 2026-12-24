//! The icons: the subset of Lucide in `assets/fonts`, drawn as text of the icon family.

use eframe::egui::{Align2, Color32, FontId, Painter, Pos2};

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
}

impl Icon {
    /// Draws the icon `size` points high, centred at `at`.
    pub fn paint(self, painter: &Painter, at: Pos2, size: f32, colour: Color32) {
        painter.text(at, Align2::CENTER_CENTER, self.glyph(), FontId::new(size, icon_family()), colour);
    }
}
