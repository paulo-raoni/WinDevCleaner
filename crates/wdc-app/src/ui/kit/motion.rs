//! One clock per transition. Where motion is not allowed the final state is drawn at once and no
//! frame is asked for; after a transition ends none is asked for either.
//!
//! A clock starts when its `id` is first asked about and never restarts, so an `id` names one
//! showing: the act (a request's number, a result) or the list shown (a screen as it was entered).
//! Something shown anew takes a new `id`. A clock is one number kept by egui for each `id`.
//!
//! The approval uses neither [`enter`] nor [`leave`]: there everything is in place from the first
//! frame.

use eframe::egui::{self, emath::TSTransform, vec2, Vec2};

/// Seconds the slice of a request takes to lift.
pub const ASK: f64 = 0.5;
/// Seconds a moved slice takes to reach the quarantine's ring.
pub const MOVE: f64 = 0.9;
/// Seconds a deleted slice takes to leave the plate.
pub const DELETE: f64 = 0.9;
/// Seconds a purged slice takes to leave the quarantine's ring.
pub const PURGE: f64 = 0.9;
/// Seconds a restored slice takes to return among what stays.
pub const RESTORE: f64 = 0.8;
/// Seconds the parts take to morph into a new list.
pub const DRILL: f64 = 0.48;
/// Seconds a row takes to come in.
pub const ENTER: f64 = 0.34;
/// Seconds between one row's start and the next's.
pub const STAGGER: f64 = 0.045;
/// The last row that waits longer than the one before; those after start with it.
pub const STAGGERED: usize = 9;
/// Seconds a row whose act is done takes to leave.
pub const LEAVE: f64 = 0.4;
/// Seconds a bar takes to grow to its share: `share * progress(ui, id, allowed, GROW)`.
pub const GROW: f64 = 0.55;

/// How far a row rises as it comes in, and slides as it leaves, in points.
const RISE: f32 = 10.0;
const SLIDE: f32 = 60.0;

/// The share of the way at this share of the time, eased out.
pub(crate) fn eased(of_time: f64) -> f32 {
    let t = of_time.clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - t).powi(3)
}

/// Seconds since the clock `id` started; without `allowed`, forever.
fn elapsed(ui: &egui::Ui, id: egui::Id, allowed: bool) -> f64 {
    let now = ui.input(|i| i.time);
    let start = ui.data_mut(|d| {
        let start = d.get_temp_mut_or_insert_with(id, || now);
        if !allowed {
            *start = f64::NEG_INFINITY;
        }
        *start
    });
    now - start
}

/// The share of `secs` that `since` is, eased, asking for the next frame while it is not over.
fn step(ui: &egui::Ui, since: f64, secs: f64) -> f32 {
    let t = eased(since / secs);
    if since < secs {
        ui.ctx().request_repaint();
    }
    t
}

/// How far the transition `id` of `secs` seconds has gone, from 0 to 1, eased out. It starts
/// when first asked about. A transition that was once drawn without motion stays finished.
pub fn progress(ui: &egui::Ui, id: egui::Id, allowed: bool, secs: f64) -> f32 {
    let since = elapsed(ui, id, allowed);
    step(ui, since, secs)
}

/// The figure shown at `t` of a count from `from` to `to`, exact at 0 and at 1.
pub fn count(from: u64, to: u64, t: f32) -> u64 {
    if t >= 1.0 {
        return to;
    }
    let way = (to as i128 - from as i128) as f64 * t.max(0.0) as f64;
    (from as i128 + way as i128).clamp(from.min(to) as i128, from.max(to) as i128) as u64
}

/// Draws `inside` as it is laid out, hit and named, and paints it `offset` away and this opaque.
fn painted<R>(ui: &mut egui::Ui, offset: Vec2, opacity: f32, inside: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let layer = ui.layer_id();
    let next = |ui: &egui::Ui| ui.ctx().graphics(|g| g.get(layer).map_or(0, |list| list.next_idx().0));
    let from = next(ui);
    let out = ui
        .scope(|ui| {
            ui.multiply_opacity(opacity);
            inside(ui)
        })
        .inner;
    let to = next(ui);
    if offset != Vec2::ZERO {
        // The shapes move and what clips them does not: nothing leaves the list it is in.
        ui.ctx().graphics_mut(|g| {
            let list = g.entry(layer);
            for n in from..to {
                list.mutate_shape(egui::layers::ShapeIdx(n), |s| s.shape.transform(TSTransform::from_translation(offset)));
            }
        });
    }
    out
}

/// A row that comes in: it fades in and rises 10 points, each row of the first ten a little after
/// the one before. `id` is the list's, one clock for all its rows, and `index` the row's place:
/// a row scrolled to after the list came in is simply there. Only the paint moves: the layout,
/// what can be clicked and the names are final from the first frame.
pub fn enter<R>(ui: &mut egui::Ui, id: egui::Id, index: usize, allowed: bool, inside: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let since = elapsed(ui, id, allowed) - index.min(STAGGERED) as f64 * STAGGER;
    let t = step(ui, since, ENTER);
    painted(ui, vec2(0.0, (1.0 - t) * RISE), t, inside)
}

/// A row whose act is done: it slides 60 points to the left and fades, and answers nothing while
/// it does. `id` names the act on that row. Returns true once it has left: the caller then stops
/// drawing it.
pub fn leave<R>(ui: &mut egui::Ui, id: egui::Id, allowed: bool, inside: impl FnOnce(&mut egui::Ui) -> R) -> bool {
    let since = elapsed(ui, id, allowed);
    let t = step(ui, since, LEAVE);
    painted(ui, vec2(-SLIDE * t, 0.0), 1.0 - t, |ui| {
        // Off, and looking no different for that: the fade is the row's.
        let visuals = ui.visuals_mut();
        visuals.disabled_alpha = 1.0;
        let rest = visuals.widgets.noninteractive.fg_stroke;
        visuals.widgets.noninteractive = visuals.widgets.inactive;
        visuals.widgets.noninteractive.fg_stroke = rest;
        ui.disable();
        inside(ui);
    });
    since >= LEAVE
}

#[cfg(test)]
pub(super) mod tests {
    use eframe::egui::{pos2, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, ViewportId};

    use super::*;

    /// A context that has drawn once, so that nothing of its own start asks for a frame.
    pub(crate) fn context() -> egui::Context {
        let ctx = egui::Context::default();
        crate::ui::kit::install(&ctx);
        for _ in 0..4 {
            frame(&ctx, 0.0, vec![], |_| {});
        }
        ctx
    }

    /// One frame at `time`: what was painted, and how long until the next frame it asks for.
    pub(crate) fn frame(ctx: &egui::Context, time: f64, events: Vec<Event>, ui: impl FnMut(&mut egui::Ui)) -> (Vec<Shape>, std::time::Duration) {
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0)));
        let input = RawInput { time: Some(time), events, screen_rect, ..Default::default() };
        let out = ctx.run_ui(input, ui);
        let shapes = out.shapes.iter().map(|s| s.shape.clone()).collect();
        let delay = out.viewport_output[&ViewportId::ROOT].repaint_delay;
        out.drop_without_applying_deltas();
        (shapes, delay)
    }

    fn click(at: Pos2) -> Vec<Event> {
        let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        vec![Event::PointerMoved(at), button(true), button(false)]
    }

    const NEVER: std::time::Duration = std::time::Duration::MAX;

    #[test]
    fn a_count_is_exact_at_both_ends_whichever_way_and_however_large() {
        for (from, to) in [(0, 100), (100, 0), (u64::MAX, 0), (0, u64::MAX), (u64::MAX - 1, u64::MAX), (0, (1 << 53) + 1), (7, 7)] {
            assert_eq!(count(from, to, 0.0), from);
            assert_eq!(count(from, to, 1.0), to);
            let half = count(from, to, 0.5);
            assert!(half >= from.min(to) && half <= from.max(to), "{from} {to} {half}");
        }
        assert_eq!(count(100, 0, 0.25), 75);
        assert_eq!(count(10, 20, 2.0), 20);
        assert_eq!(count(10, 20, -1.0), 10);
    }

    /// Each function of the module, drawn once: whether it says it has ended.
    type Run = fn(&mut egui::Ui, egui::Id, bool) -> bool;

    fn functions() -> [(&'static str, f64, Run); 3] {
        [
            ("progress", MOVE, |ui, id, allowed| progress(ui, id, allowed, MOVE) == 1.0),
            ("enter", ENTER + 9.0 * STAGGER, |ui, id, allowed| {
                enter(ui, id, 9, allowed, |ui| ui.label("row"));
                true
            }),
            ("leave", LEAVE, |ui, id, allowed| leave(ui, id, allowed, |ui| ui.label("row"))),
        ]
    }

    #[test]
    fn frames_are_asked_for_during_a_transition_and_not_after_it_nor_without_motion() {
        let id = egui::Id::unique("t");
        for (name, secs, run) in functions() {
            assert!(secs < 1.0, "{name}");
            let ctx = context();
            let (_, delay) = frame(&ctx, 1.0, vec![], |ui| {
                run(ui, id, true);
            });
            assert!(delay.is_zero(), "{name} moves");
            // The frame after a request is drawn too; then nothing.
            for (n, time) in [1.0 + secs + 0.01, 3.0, 4.0].into_iter().enumerate() {
                let mut over = false;
                let (_, delay) = frame(&ctx, time, vec![], |ui| over = run(ui, id, true));
                assert!(over, "{name} has ended");
                assert!(n == 0 || delay == NEVER, "{name} after its end: {delay:?}");
            }
            let ctx = context();
            for time in [1.0, 1.1] {
                let mut over = false;
                let (_, delay) = frame(&ctx, time, vec![], |ui| over = run(ui, id, false));
                assert!(over && delay == NEVER, "{name} without motion: {over} {delay:?}");
            }
            // And it stays ended when motion is allowed again.
            let (_, delay) = frame(&ctx, 1.2, vec![], |ui| assert!(run(ui, id, true), "{name}"));
            assert_eq!(delay, NEVER, "{name}");
        }
        assert!(ASK.max(MOVE).max(DELETE).max(PURGE).max(RESTORE).max(DRILL).max(GROW) < 1.0);
        assert!(ENTER + STAGGERED as f64 * STAGGER < 1.0);
    }

    /// Where the text of the one row is painted, and how opaque.
    fn inked(shapes: &[Shape]) -> Vec<(Pos2, u8)> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text(t) if t.galley.job.text == "row" => {
                    let own = t.galley.rows.iter().flat_map(|r| r.visuals.mesh.vertices.iter()).map(|v| v.color).next();
                    let colour = own.filter(|&c| c != egui::Color32::PLACEHOLDER).unwrap_or(t.fallback_color);
                    Some((t.pos, t.override_text_color.unwrap_or(colour).a()))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_row_that_comes_in_is_laid_out_and_clickable_where_it_ends() {
        let ctx = context();
        let id = egui::Id::unique("list");
        let draw = |time: f64| {
            let mut rect = Rect::NOTHING;
            let (shapes, _) = frame(&ctx, time, vec![], |ui| rect = enter(ui, id, 0, true, |ui| ui.button("row")).rect);
            (inked(&shapes), rect)
        };
        let (at_start, _) = draw(1.0);
        let (on_the_way, first) = draw(1.1);
        let (at_end, rect) = draw(2.0);
        assert_eq!(first, rect, "the layout is final from the first frame");
        assert!(at_start.is_empty() || at_start[0].1 == 0, "it starts unseen: {at_start:?}");
        assert!(on_the_way[0].0.y > at_end[0].0.y && on_the_way[0].0.y <= at_end[0].0.y + RISE, "{on_the_way:?} {at_end:?}");
        assert_eq!(on_the_way[0].0.x, at_end[0].0.x);

        // A click on its place, while its paint is still below.
        let ctx = context();
        let mut clicked = false;
        let mut draw = |time: f64, events: Vec<Event>| {
            frame(&ctx, time, events, |ui| clicked |= enter(ui, id, 0, true, |ui| ui.button("row")).clicked());
        };
        draw(1.0, vec![]);
        draw(1.05, click(pos2(first.center().x, first.top() + 1.0)));
        assert!(clicked, "the hit area does not move");
    }

    #[test]
    fn one_clock_for_a_list_staggered_and_not_for_a_row_that_comes_later() {
        let ctx = context();
        let id = egui::Id::unique("list");
        let shares = |time: f64, rows: &[usize]| {
            let mut out = vec![];
            frame(&ctx, time, vec![], |ui| {
                for &n in rows {
                    out.push(enter(ui, id, n, true, |ui| ui.opacity()));
                }
            });
            out
        };
        shares(1.0, &[0, 1, 9, 30]);
        let on_the_way = shares(1.2, &[0, 1, 9, 30]);
        assert!(on_the_way[0] > on_the_way[1] && on_the_way[1] > on_the_way[2], "{on_the_way:?}");
        assert_eq!(on_the_way[2], on_the_way[3], "the stagger stops at the tenth row");
        assert_eq!(shares(3.0, &[1999]), [1.0], "scrolled to later, it is just there");
    }

    #[test]
    fn a_row_that_leaves_answers_nothing_slides_left_and_says_when_it_is_gone() {
        let id = egui::Id::unique("act");
        let button = |leaving: bool, time: f64, events: Vec<Event>, ctx: &egui::Context| {
            let (mut rect, mut clicked, mut over) = (Rect::NOTHING, false, false);
            let (shapes, _) = frame(ctx, time, events, |ui| {
                let mut row = |ui: &mut egui::Ui| {
                    let r = ui.button("row");
                    rect = r.rect;
                    clicked = r.clicked();
                };
                if leaving {
                    over = leave(ui, id, true, row);
                } else {
                    row(ui);
                }
            });
            (rect, clicked, over, inked(&shapes))
        };
        for leaving in [false, true] {
            let ctx = context();
            let (rect, ..) = button(leaving, 1.0, vec![], &ctx);
            let (_, clicked, over, _) = button(leaving, 1.05, click(rect.center()), &ctx);
            assert_eq!(clicked, !leaving, "leaving: {leaving}");
            assert!(!over);
        }
        let ctx = context();
        let start = button(true, 1.0, vec![], &ctx).3;
        let (.., over, half) = button(true, 1.1, vec![], &ctx);
        assert!(!over);
        assert!(half[0].0.x < start[0].0.x && half[0].0.x >= start[0].0.x - SLIDE, "{half:?} {start:?}");
        assert!(half[0].1 < start[0].1, "it fades and does not turn grey at once: {half:?} {start:?}");
        assert_eq!(start[0].1, 255);
        assert!(button(true, 1.0 + LEAVE + 0.01, vec![], &ctx).2);
    }
}
