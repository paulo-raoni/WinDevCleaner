//! What the window keeps in memory.

use wdc_testkit::guard_assert;

use crate::core::View;
use crate::grid_tests::{fill, Screen};
use crate::testing::{Fixture, Window};

#[test]
fn the_font_atlas_is_never_wider_than_the_cap() {
    let f = Fixture::new("atlas-cap");
    fill(&f, Screen::Space, 30);
    let mut window = Window::new(&f, 1120.0, 720.0);
    // As the integration says it for a graphics card.
    window.max_texture_side = Some(8192);
    let mut widths = Vec::new();
    for scale in [1.0, 1.5, 2.0] {
        window.scale = scale;
        for view in [View::Space, View::Quarantine, View::Agent, View::Settings] {
            f.core.set_view(view);
            for _ in 0..4 {
                window.frame(Vec::new());
                widths.push(window.app_context().fonts(|fonts| fonts.font_image_size()[0]));
            }
        }
    }
    widths.dedup();
    guard_assert!("atlas-cap", widths == [2048], "the widths of the font atlas: {widths:?}");
}
