//! The smallest window, and the keyboard's zoom, limited so that the window never holds less than
//! 320x200 points.

use eframe::egui::{self, gui_zoom::kb_shortcuts, Vec2};

/// The smallest window, in Windows' own points: the app's zoom does not make it larger.
pub(crate) const SMALLEST_WINDOW: Vec2 = Vec2::new(640.0, 400.0);

/// Gives the window its smallest size again when Windows' scale is another than the one it was
/// `sent` for: Windows keeps it in physical pixels, worked out with the scale of that moment, so
/// on a monitor of another scale the window could shrink to half of it. Not while minimised: winit
/// then asks for the size the window has, which is none. A maximised window stays maximised.
pub(super) fn keep_minimum(ctx: &egui::Context, sent: &mut Option<f32>) {
    let (scale, minimised) = ctx.input(|i| (i.viewport().native_pixels_per_point, i.viewport().minimized == Some(true)));
    let Some(scale) = scale else { return };
    if minimised {
        return;
    }
    // GUARD-BEGIN(minimum-once)
    if *sent == Some(scale) {
        return;
    }
    // GUARD-END(minimum-once)
    *sent = Some(scale);
    // The command counts in the app's points, which its zoom makes larger.
    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(SMALLEST_WINDOW / ctx.zoom_factor()));
}

/// The smallest window in points the interface is laid out for.
const LEAST: Vec2 = Vec2::new(320.0, 200.0);

/// The most a window that shows `points` at `zoom` may be enlarged; never below 1 because of the
/// limit. None for a window with no size.
fn limit(points: Vec2, zoom: f32) -> Option<f32> {
    let whole = points * zoom;
    (whole.x > 1.0 && whole.y > 1.0).then(|| (whole.x / LEAST.x).min(whole.y / LEAST.y).max(1.0))
}

/// At the start of each frame, in place of egui's own zoom shortcuts.
pub(super) fn handle(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().minimized == Some(true)) {
        return;
    }
    let current = ctx.zoom_factor();
    let Some(most) = limit(ctx.viewport_rect().size(), current) else { return };
    let mut next = current;
    ctx.input_mut(|i| {
        let step = |z: f32, by: f32| ((z + by) * 10.0).round().clamp(2.0, 50.0) / 10.0;
        if i.consume_shortcut(&kb_shortcuts::ZOOM_RESET) {
            next = 1.0;
        } else if i.consume_shortcut(&kb_shortcuts::ZOOM_IN) || i.consume_shortcut(&kb_shortcuts::ZOOM_IN_SECONDARY) {
            next = step(next, 0.1);
        } else if i.consume_shortcut(&kb_shortcuts::ZOOM_OUT) {
            next = step(next, -0.1);
        }
    });
    let next = next.min(most);
    if (next - current).abs() > 0.001 {
        ctx.set_zoom_factor(next);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::vec2;

    use super::*;

    #[test]
    fn the_window_keeps_320_by_200_points() {
        assert_eq!(limit(vec2(640.0, 400.0), 1.0), Some(2.0));
        assert_eq!(limit(vec2(320.0, 200.0), 2.0), Some(2.0));
        assert_eq!(limit(vec2(1120.0, 720.0), 1.0), Some(3.5));
        assert_eq!(limit(vec2(300.0, 150.0), 1.0), Some(1.0));
        assert_eq!(limit(vec2(0.0, 0.0), 1.0), None);
    }
}
