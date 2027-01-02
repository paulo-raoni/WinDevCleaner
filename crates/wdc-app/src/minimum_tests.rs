//! The smallest window on monitors of another scale. The harness has no real window or monitor:
//! these say what is sent to the window, not what Windows does with it.

use eframe::egui::{Vec2, ViewportCommand};
use wdc_testkit::guard_assert;

use crate::testing::{Fixture, Window};
use crate::ui::SMALLEST_WINDOW;

/// The smallest sizes sent to the window since the last asked, over a few frames.
fn sent(window: &mut Window) -> Vec<Vec2> {
    for _ in 0..4 {
        window.frame(Vec::new());
    }
    let commands = std::mem::take(&mut window.commands);
    commands.into_iter().filter_map(|c| if let ViewportCommand::MinInnerSize(size) = c { Some(size) } else { None }).collect()
}

#[test]
fn the_smallest_window_is_sent_once_for_each_scale() {
    let f = Fixture::new("minimum-scale");
    let mut window = Window::new(&f, 1120.0, 720.0);
    let opened = sent(&mut window);
    let quiet = sent(&mut window);
    window.scale = 2.0;
    let moved = sent(&mut window);
    let still = sent(&mut window);
    guard_assert!("minimum-once", quiet.is_empty() && still.is_empty(), "sent on a quiet frame: {quiet:?}, {still:?}");
    assert_eq!(opened, [SMALLEST_WINDOW]);
    // In the window's pixels, twice as many: 640x400 points of a 200% monitor.
    assert_eq!(moved, [SMALLEST_WINDOW]);
}

#[test]
fn the_apps_zoom_does_not_make_the_smallest_window_larger() {
    let f = Fixture::new("minimum-zoom");
    let mut window = Window::new(&f, 1120.0, 720.0);
    sent(&mut window);
    window.app_context().set_zoom_factor(1.5);
    let zoomed = sent(&mut window);
    assert!(zoomed.is_empty(), "the zoom alone changes no monitor: {zoomed:?}");
    window.scale = 2.0;
    let moved = sent(&mut window);
    // egui multiplies by the zoom and the scale: 640x400 points of the monitor.
    assert_eq!(moved.len(), 1, "{moved:?}");
    assert!((moved[0] * 1.5 - SMALLEST_WINDOW).length() < 0.01, "{moved:?}");
}

#[test]
fn a_minimised_window_is_sent_its_smallest_size_when_it_returns() {
    let f = Fixture::new("minimum-minimised");
    let mut window = Window::new(&f, 1120.0, 720.0);
    sent(&mut window);
    window.minimised = true;
    window.scale = 2.0;
    let minimised = sent(&mut window);
    assert!(minimised.is_empty(), "{minimised:?}");
    window.minimised = false;
    assert_eq!(sent(&mut window), [SMALLEST_WINDOW]);
}
