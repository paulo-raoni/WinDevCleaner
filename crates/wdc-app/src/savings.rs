//! What the app asks of the graphics card and of egui to stay within the memory budget (plan 6.4),
//! and the one switch that turns a saving off, so that the same program measures before and after
//! (`docs/development.md`).

use std::sync::OnceLock;

use eframe::egui;

/// Names, separated by commas, of the savings to turn off: `heap`, `indirect`, `atlas`.
const VARIABLE: &str = "WDC_WITHOUT";

/// The room for bindings asked of the device. Direct3D 12 allocates a descriptor heap for as many
/// as are asked for, 64 bytes each: 61 MiB for wgpu's default of 1,000,000, 256 KiB for these.
/// egui binds one descriptor for its uniform and three for each texture (the view, its flags and
/// the sampler's index), and the app has one texture, the font atlas, with a few more alive for a
/// frame while it grows: under 30.
const HEAP_BINDINGS: u32 = 4096;

/// The widest the font atlas may be, and with it about the highest: 16 MiB, rarely 32 (`epaint`
/// can double once more when a row ends exactly at the limit), on the processor and on the
/// graphics card each. As wide as the card allows (8192), it doubles in height as glyphs of other
/// scales and zooms pile up, up to 256 MiB, and starts again only when nearly full.
const ATLAS_SIDE: usize = 2048;

/// Which savings are on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Savings {
    pub heap: bool,
    pub indirect: bool,
    pub atlas: bool,
}

impl Savings {
    /// All on but those `without` names; a name it does not know says nothing.
    pub fn parse(without: Option<&str>) -> Savings {
        let off = |name: &str| without.is_some_and(|list| list.split(',').any(|n| n.trim() == name));
        Savings { heap: !off("heap"), indirect: !off("indirect"), atlas: !off("atlas") }
    }

    /// The bindings to ask for, where egui-wgpu would ask for `default`.
    pub fn bindings(self, default: u32) -> u32 {
        // GUARD-BEGIN(gpu-heap)
        if self.heap {
            return HEAP_BINDINGS;
        }
        // GUARD-END(gpu-heap)
        default
    }

    /// wgpu's `flags` without the check of indirect draws: a release build keeps it, and for it
    /// wgpu compiles compute pipelines when the device is made. egui draws nothing indirectly.
    pub fn flags(self, mut flags: wgpu::InstanceFlags) -> wgpu::InstanceFlags {
        // GUARD-BEGIN(gpu-indirect)
        if self.indirect {
            flags.remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
        }
        // GUARD-END(gpu-indirect)
        flags
    }

    /// The largest texture egui may make, where the card allows `side`.
    pub fn texture_side(self, side: Option<usize>) -> Option<usize> {
        // GUARD-BEGIN(atlas-cap)
        if self.atlas {
            return side.map(|s| s.min(ATLAS_SIDE));
        }
        // GUARD-END(atlas-cap)
        side
    }
}

/// What the environment says, read once.
pub fn get() -> Savings {
    static SAVINGS: OnceLock<Savings> = OnceLock::new();
    *SAVINGS.get_or_init(|| Savings::parse(std::env::var(VARIABLE).ok().as_deref()))
}

/// Tells egui a smaller largest texture than the card's, before it makes the font atlas.
pub struct TextureCap(pub Savings);

impl egui::Plugin for TextureCap {
    fn debug_name(&self) -> &'static str {
        "texture-cap"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        input.max_texture_side = self.0.texture_side(input.max_texture_side);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_turns_off_its_own_saving_and_no_other() {
        let on = Savings { heap: true, indirect: true, atlas: true };
        for nothing in [None, Some(""), Some("foo"), Some("heaps, atlas2")] {
            assert_eq!(Savings::parse(nothing), on, "{nothing:?}");
        }
        assert_eq!(Savings::parse(Some("heap")), Savings { heap: false, ..on });
        assert_eq!(Savings::parse(Some("indirect")), Savings { indirect: false, ..on });
        assert_eq!(Savings::parse(Some("atlas")), Savings { atlas: false, ..on });
        assert_eq!(Savings::parse(Some("atlas, foo ,heap")), Savings { heap: false, atlas: false, ..on });
    }

    #[test]
    fn a_saving_turned_off_leaves_what_there_was() {
        let all = wgpu::InstanceFlags::all();
        let (on, off) = (Savings::parse(None), Savings::parse(Some("heap,indirect,atlas")));
        assert_eq!((on.bindings(1_000_000), off.bindings(1_000_000)), (4096, 1_000_000));
        assert_eq!((on.flags(all), off.flags(all)), (all - wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL, all));
        assert_eq!((on.texture_side(Some(8192)), off.texture_side(Some(8192))), (Some(2048), Some(8192)));
        assert_eq!((on.texture_side(Some(1024)), on.texture_side(None)), (Some(1024), None));
    }
}
