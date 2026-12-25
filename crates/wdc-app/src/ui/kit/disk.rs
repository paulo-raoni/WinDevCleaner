//! The disk ring: what was scanned as numbered parts, and the slice that leaves, at the top. It
//! takes plain data, so that any screen can draw one.

use std::f32::consts::TAU;

use eframe::egui::{self, accesskit::Role, epaint, pos2, vec2, Align2, Color32, FontId, Pos2, Sense, Stroke, Ui, WidgetInfo};

use super::fonts::Weight;
use super::Palette;

/// Part of the slice at the top: moved, or deleted for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slice {
    pub bytes: u64,
    pub delete: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Ring {
    /// What stays, the largest first.
    pub parts: Vec<u64>,
    pub slices: Vec<Slice>,
    /// The centre: a figure and what happens to it.
    pub centre: String,
    pub under: String,
    /// The sentence that names the image for assistive technology.
    pub name: String,
    /// The ring of a result: the slice shows where it is now, not where it was asked to go.
    pub done: bool,
}

/// The smallest angle a part is drawn with, so that it shows.
const LEAST: f32 = 0.05;
const GAP: f32 = 0.018;

/// The most slices drawn apart; the smallest of more are joined.
const MOST_SLICES: usize = 24;

/// The slices as drawn: at most [`MOST_SLICES`], the smallest joined into one part for each way
/// of leaving, and those that are deleted together at the start, to be hatched once.
fn drawn_slices(slices: &[Slice]) -> Vec<Slice> {
    let mut out = slices.to_vec();
    if out.len() > MOST_SLICES {
        out.sort_by_key(|s| std::cmp::Reverse(s.bytes));
        let ways = [true, false].into_iter().filter(|&d| slices.iter().any(|s| s.delete == d)).count();
        let rest = out.split_off(MOST_SLICES - ways);
        for delete in [true, false] {
            let mut same = rest.iter().filter(|s| s.delete == delete).peekable();
            if same.peek().is_some() {
                out.push(Slice { bytes: same.fold(0, |sum, s| sum.saturating_add(s.bytes)), delete });
            }
        }
    }
    out.sort_by_key(|s| !s.delete);
    out
}

/// The angles of each value, clockwise from the top, together a whole turn.
fn angles(values: &[u64]) -> Vec<(f32, f32)> {
    let total: f64 = values.iter().map(|&v| v as f64).sum();
    let shown = |v: u64| if total > 0.0 { ((v as f64 / total) as f32 * TAU).max(LEAST) } else { TAU / values.len() as f32 };
    let raw: Vec<f32> = values.iter().map(|&v| if v == 0 && total > 0.0 { 0.0 } else { shown(v) }).collect();
    let sum: f32 = raw.iter().sum();
    let mut from = 0.0;
    raw.iter()
        .map(|a| {
            let a = a * TAU / sum.max(f32::EPSILON);
            let span = (from, from + a);
            from += a;
            span
        })
        .collect()
}

fn at(c: Pos2, r: f32, a: f32) -> Pos2 {
    c + r * vec2(a.sin(), -a.cos())
}

fn arc(c: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    let n = (((to - from) * r / 4.0).ceil() as usize).max(2);
    (0..=n).map(|i| at(c, r, from + (to - from) * i as f32 / n as f32)).collect()
}

fn outline(c: Pos2, inner: f32, outer: f32, from: f32, to: f32) -> Vec<Pos2> {
    let mut points = arc(c, outer, from, to);
    points.extend(arc(c, inner, from, to).into_iter().rev());
    points.push(points[0]);
    points
}

fn sector(painter: &egui::Painter, c: Pos2, inner: f32, outer: f32, (from, to): (f32, f32), fill: Color32) {
    if to <= from {
        return;
    }
    let (a, b) = (arc(c, outer, from, to), arc(c, inner, from, to));
    // Both arcs with the outer one's steps.
    let b: Vec<Pos2> = if a.len() == b.len() { b } else { (0..a.len()).map(|i| at(c, inner, from + (to - from) * i as f32 / (a.len() - 1) as f32)).collect() };
    let mut mesh = epaint::Mesh::default();
    for (i, (outer, inner)) in a.iter().zip(&b).enumerate() {
        mesh.colored_vertex(*outer, fill);
        mesh.colored_vertex(*inner, fill);
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n, n - 1, n + 1);
        }
    }
    painter.add(epaint::Shape::mesh(mesh));
    // The edge smooths the mesh.
    painter.add(epaint::Shape::line(outline(c, inner, outer, from, to), Stroke::new(0.75, fill)));
}

/// Diagonal lines inside the sector.
fn hatch(painter: &egui::Painter, c: Pos2, inner: f32, outer: f32, (from, to): (f32, f32), ink: Color32) {
    let inside = |p: Pos2| {
        let v = p - c;
        let r = v.length();
        let a = v.x.atan2(-v.y).rem_euclid(TAU);
        r > inner + 1.0 && r < outer - 1.0 && a >= from && a <= to
    };
    let mut k = -2.0 * outer;
    while k <= 2.0 * outer {
        let mut start: Option<Pos2> = None;
        let mut x = -outer;
        while x <= outer + 1.0 {
            let p = c + vec2(x, k - x);
            match (inside(p), start) {
                (true, None) => start = Some(p),
                (false, Some(s)) => {
                    painter.line_segment([s, c + vec2(x - 1.0, k - x + 1.0)], Stroke::new(1.5, ink));
                    start = None;
                }
                _ => {}
            }
            x += 1.0;
        }
        k += 7.0;
    }
}

/// The width of the solid outline of a place that was freed: thicker than the outline of what
/// stays in high contrast, which has the same colour there.
const FREED_EDGE: f32 = 3.0;

fn dashed(painter: &egui::Painter, points: &[Pos2], colour: Color32) {
    painter.extend(egui::Shape::dashed_line(points, Stroke::new(1.5, colour), 4.0, 3.0));
}

/// The radii, as shares of the plate's, and how far the slice moves out.
const OUTER: f32 = 0.946;
const INNER: f32 = 0.634;
const HELD_OUTER: f32 = 0.570;
const HELD_INNER: f32 = 0.495;
const CORE: f32 = 0.43;
const LIFT: f32 = 0.086;
/// The square's half side over the plate's radius: the rest is the glow and the moving slice.
const ROOM: f32 = 1.1;

/// A ring of colour that fades from one radius to the other.
fn fade(painter: &egui::Painter, c: Pos2, (from, from_colour): (f32, Color32), (to, to_colour): (f32, Color32)) {
    const STEPS: u32 = 96;
    let mut mesh = epaint::Mesh::default();
    for i in 0..=STEPS {
        let a = TAU * i as f32 / STEPS as f32;
        mesh.colored_vertex(at(c, from, a), from_colour);
        mesh.colored_vertex(at(c, to, a), to_colour);
        if i > 0 {
            let n = 2 * i;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n, n - 1, n + 1);
        }
    }
    painter.add(epaint::Shape::mesh(mesh));
}

/// What the ring lies on: a soft light, a plate lit from above with a thin rim, the groove of the
/// quarantine's ring and the core the figure stands in.
fn stage(painter: &egui::Painter, p: &Palette, c: Pos2, plate: f32, side: f32) {
    let rim = Stroke::new(1.0, p.border);
    if p.glow != Color32::TRANSPARENT {
        fade(painter, c, (plate, p.glow), (side / 2.0, Color32::TRANSPARENT));
    }
    const STEPS: u32 = 96;
    let [top, foot] = p.plate;
    let mut mesh = epaint::Mesh::default();
    mesh.colored_vertex(c, top.lerp_to_gamma(foot, 0.5));
    for i in 0..=STEPS {
        let point = at(c, plate, TAU * i as f32 / STEPS as f32);
        mesh.colored_vertex(point, top.lerp_to_gamma(foot, (point.y - c.y + plate) / (2.0 * plate)));
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    painter.add(epaint::Shape::mesh(mesh));
    painter.circle_stroke(c, plate, rim);
    // The channel the parts lie in, so that the gaps between them show the window's colour.
    sector(painter, c, plate * INNER, plate * OUTER, (0.0, TAU), p.bg);
    sector(painter, c, plate * HELD_INNER, plate * HELD_OUTER, (0.0, TAU), p.track);
    painter.circle_stroke(c, plate * HELD_INNER, rim);
    painter.circle_stroke(c, plate * HELD_OUTER, rim);
    painter.circle(c, plate * CORE, p.bg, rim);
}

/// Draws the ring in a square of `side` points; `travel` is how far the slice has moved out,
/// from 0 to 1. Without what stays, the slices are the whole ring, whole and in place.
///
/// When the ring is `done`, `travel` is how far the slice has gone to where it is now: what was
/// moved ends filled in the quarantine's ring, its place dashed; what was deleted ends gone, its
/// place outlined in the freed colour. At 1 nothing of the request is left in the picture.
pub fn ring(ui: &mut Ui, side: f32, data: &Ring, travel: f32) -> egui::Response {
    let p = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &data.name));
    let painter = ui.painter();
    let c = rect.center();
    let plate = side / 2.0 / ROOM;
    let (outer, inner) = (plate * OUTER, plate * INNER);
    let (held_outer, held_inner) = (plate * HELD_OUTER, plate * HELD_INNER);
    stage(painter, &p, c, plate, side);

    let slices = drawn_slices(&data.slices);
    let slice_total = slices.iter().fold(0u64, |sum, s| sum.saturating_add(s.bytes));
    let whole_ring = data.parts.is_empty();
    let (values, top) = if whole_ring {
        (slices.iter().map(|s| s.bytes).collect(), slices.len())
    } else {
        let mut values = vec![slice_total];
        values.extend(&data.parts);
        (values, 1)
    };
    let spans = angles(&values);

    // What stays, the largest first. In high contrast an outline: only the slice is filled.
    for (n, span) in spans.iter().enumerate().skip(top) {
        let fill = p.segments[(n - top) % p.segments.len()];
        let span = (span.0 + GAP / 2.0, span.1 - GAP / 2.0);
        if !p.high_contrast {
            sector(painter, c, inner, outer, span, fill);
        } else if span.1 > span.0 {
            painter.add(epaint::Shape::line(outline(c, inner, outer, span.0, span.1), Stroke::new(1.0, fill)));
        }
    }

    // The slice.
    let slice_spans: Vec<((f32, f32), bool)> = if whole_ring {
        spans.iter().zip(&slices).map(|(s, x)| (*s, x.delete)).collect()
    } else {
        // Deleted and moved parts of the one slice, in proportion.
        let whole = spans[0];
        let mut from = whole.0;
        let mut out = Vec::new();
        for delete in [true, false] {
            let bytes = slices.iter().filter(|s| s.delete == delete).fold(0u64, |sum, s| sum.saturating_add(s.bytes));
            if slices.iter().any(|s| s.delete == delete) {
                let width = (whole.1 - whole.0) * if slice_total > 0 { bytes as f32 / slice_total as f32 } else { 1.0 };
                out.push(((from, from + width), delete));
                from += width;
            }
        }
        out
    };
    // Parts of a whole ring keep a thin gap, narrower where there are many.
    let gap = match slice_spans.len() {
        1 if whole_ring => 0.0,
        n => GAP.min(TAU / n.max(1) as f32 * 0.3),
    };
    // The deleted ones stand together: from the first of them to the last, and its shift.
    let mut deleted: Option<((f32, f32), egui::Vec2)> = None;
    for &((from, to), delete) in &slice_spans {
        let span = (from + gap / 2.0, to - gap / 2.0);
        if span.1 <= span.0 {
            continue;
        }
        let ink = if delete { p.red_fill } else { p.amber_fill };
        if data.done {
            let place = outline(c, inner, outer, span.0, span.1);
            if delete {
                painter.add(epaint::Shape::line(place, Stroke::new(FREED_EDGE, p.teal)));
                if travel < 1.0 {
                    sector(painter, c, inner, outer, span, ink.gamma_multiply(1.0 - travel));
                }
            } else {
                dashed(painter, &place, ink);
                let between = |from: f32, to: f32| from + (to - from) * travel;
                sector(painter, c, between(inner, held_inner), between(outer, held_outer), span, ink);
            }
            continue;
        }
        let mut shift = egui::Vec2::ZERO;
        if !whole_ring {
            // Where it was, and where it goes.
            dashed(painter, &outline(c, inner, outer, span.0, span.1), ink);
            if !delete {
                dashed(painter, &outline(c, held_inner, held_outer, span.0, span.1), ink);
            }
            // Out, along the middle of the slice.
            let mid = (spans[0].0 + spans[0].1) / 2.0;
            shift = travel * plate * LIFT * vec2(mid.sin(), -mid.cos());
        }
        sector(painter, c + shift, inner, outer, span, ink);
        if delete {
            let from = deleted.map_or(span.0, |((from, _), _)| from);
            deleted = Some(((from, span.1), shift));
        }
    }
    // Hatched once; the gaps between them are the colour of the lines already.
    if let Some((span, shift)) = deleted {
        hatch(painter, c + shift, inner, outer, span, p.bg);
    }

    let room = plate * CORE * 1.7;
    let mut size = side * 0.095;
    let mut galley = painter.layout_no_wrap(data.centre.clone(), FontId::new(size, Weight::Bold.family()), p.text);
    if galley.size().x > room {
        size *= room / galley.size().x;
        galley = painter.layout_no_wrap(data.centre.clone(), FontId::new(size, Weight::Bold.family()), p.text);
    }
    painter.galley(pos2(c.x - galley.size().x / 2.0, c.y - galley.size().y * 0.75), galley, p.text);
    painter.text(c + vec2(0.0, side * 0.045), Align2::CENTER_CENTER, &data.under, FontId::new((side * 0.038).max(11.0), Weight::Regular.family()), p.text_2);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{Settings, SystemColors};

    fn drawn(contrast: Option<SystemColors>, parts: Vec<u64>, travel: f32) -> Vec<egui::Shape> {
        let ctx = egui::Context::default();
        crate::ui::kit::install(&ctx);
        let slices = vec![Slice { bytes: 30, delete: false }, Slice { bytes: 10, delete: false }];
        let data = Ring { parts, slices, centre: "40".into(), under: "u".into(), name: "n".into(), done: false };
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                crate::ui::kit::apply(ui, Settings { animations: false, contrast, software: false });
                ring(ui, 300.0, &data, travel);
            });
            shapes = out.shapes.iter().map(|s| s.shape.clone()).collect();
            out.drop_without_applying_deltas();
        }
        shapes
    }

    /// How many filled parts have this colour.
    fn filled(shapes: &[egui::Shape], colour: Color32) -> usize {
        shapes.iter().filter(|s| matches!(s, egui::Shape::Mesh(m) if m.vertices.iter().all(|v| v.color == colour))).count()
    }

    #[test]
    fn a_ring_without_what_stays_is_whole_and_in_place() {
        let amber = Palette::dark().amber_fill;
        assert_eq!(drawn(None, vec![], 0.0), drawn(None, vec![], 1.0), "nothing moves apart");
        assert_eq!(filled(&drawn(None, vec![], 1.0), amber), 2, "one part for each item");
        assert!(!drawn(None, vec![], 1.0).iter().any(|s| matches!(s, egui::Shape::LineSegment { .. })), "nothing dashed");
        assert_ne!(drawn(None, vec![100], 0.0), drawn(None, vec![100], 1.0));
    }

    #[test]
    fn in_high_contrast_only_the_slice_is_filled() {
        let system = SystemColors {
            window: Color32::BLACK,
            window_text: Color32::WHITE,
            highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
            highlight_text: Color32::BLACK,
            hotlight: Color32::YELLOW,
            gray_text: Color32::GREEN,
        };
        let shapes = drawn(Some(system), vec![100, 50], 0.0);
        assert_eq!(filled(&shapes, system.window_text) + filled(&shapes, system.hotlight), 0);
        assert_eq!(filled(&shapes, system.highlight), 1);
        assert_eq!(shapes.iter().filter(|s| matches!(s, egui::Shape::Path(p) if matches!(p.stroke.color, egui::epaint::ColorMode::Solid(c) if c == system.window_text))).count(), 2);
    }

    #[test]
    fn many_items_are_at_most_24_parts_and_hatched_once() {
        let ring_of = |items: u64, delete: fn(u64) -> bool| {
            let ctx = egui::Context::default();
            crate::ui::kit::install(&ctx);
            let slices = (0..items).map(|n| Slice { bytes: n + 1, delete: delete(n) }).collect();
            let data = Ring { parts: vec![], slices, centre: "1".into(), under: "u".into(), name: "n".into(), done: false };
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                ring(ui, 300.0, &data, 1.0);
            });
            let shapes: Vec<_> = out.shapes.iter().map(|s| s.shape.clone()).collect();
            out.drop_without_applying_deltas();
            shapes
        };
        let p = Palette::dark();
        let parts = |shapes: &[egui::Shape]| filled(shapes, p.red_fill) + filled(shapes, p.amber_fill);
        let lines = |shapes: &[egui::Shape]| shapes.iter().filter(|s| matches!(s, egui::Shape::LineSegment { .. })).count();
        let one = lines(&ring_of(1, |_| true));
        for delete in [(|_| true) as fn(u64) -> bool, |_| false, |n| n % 2 == 0] {
            let shapes = ring_of(2000, delete);
            assert!(parts(&shapes) <= 24, "{}", parts(&shapes));
            assert!(lines(&shapes) <= one * 3 / 2, "{} against {one}", lines(&shapes));
        }
        assert_eq!(parts(&ring_of(24, |_| true)), 24);
    }

    #[test]
    fn the_parts_make_a_whole_turn_and_a_small_one_still_shows() {
        let spans = angles(&[1, 1_000_000, 0]);
        assert!((spans[1].1 - TAU).abs() < 0.01 || (spans[2].1 - TAU).abs() < 0.01);
        assert!(spans[0].1 - spans[0].0 >= LEAST * 0.9);
        assert_eq!(spans[2].0, spans[2].1, "nothing is drawn for nothing");
        let even = angles(&[0, 0]);
        assert!((even[1].1 - TAU).abs() < 0.001 && even[0].1 > 3.0);
        assert!(angles(&[]).is_empty());
    }

    #[test]
    fn a_done_ring_shows_where_each_thing_is_and_not_what_was_asked() {
        let system = SystemColors {
            window: Color32::BLACK,
            window_text: Color32::WHITE,
            highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
            highlight_text: Color32::BLACK,
            hotlight: Color32::YELLOW,
            gray_text: Color32::GREEN,
        };
        for (contrast, p) in [(None, Palette::dark()), (Some(system), Palette::high_contrast(&system))] {
            let ring_of = |delete: bool, travel: f32| {
                let ctx = egui::Context::default();
                crate::ui::kit::install(&ctx);
                let slices = vec![Slice { bytes: 30, delete }];
                let data = Ring { parts: vec![100, 50], slices, centre: "1".into(), under: "u".into(), name: "n".into(), done: true };
                let mut shapes = Vec::new();
                for _ in 0..2 {
                    let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                        crate::ui::kit::apply(ui, Settings { animations: false, contrast, software: false });
                        ring(ui, 300.0, &data, travel);
                    });
                    shapes = out.shapes.iter().map(|s| s.shape.clone()).collect();
                    out.drop_without_applying_deltas();
                }
                shapes
            };
            // Dashes are lines; the freed place is one closed line, heavier than those of what stays.
            let dashes = |shapes: &[egui::Shape]| shapes.iter().filter(|s| matches!(s, egui::Shape::LineSegment { .. })).count();
            let freed = |shapes: &[egui::Shape]| {
                let solid = |c: &egui::epaint::ColorMode| matches!(c, egui::epaint::ColorMode::Solid(c) if *c == p.teal);
                shapes.iter().filter(|s| matches!(s, egui::Shape::Path(l) if l.stroke.width == FREED_EDGE && solid(&l.stroke.color))).count()
            };
            // How far from the centre the filled parts of this colour reach.
            let reach = |shapes: &[egui::Shape], colour: Color32| -> Vec<f32> {
                let centre = shapes.iter().find_map(|s| match s {
                    egui::Shape::Circle(c) => Some(c.center),
                    _ => None,
                });
                let centre = centre.expect("the core");
                shapes
                    .iter()
                    .filter_map(|s| match s {
                        egui::Shape::Mesh(m) if m.vertices.iter().all(|v| v.color == colour) => {
                            Some(m.vertices.iter().map(|v| (v.pos - centre).length()).fold(0.0, f32::max))
                        }
                        _ => None,
                    })
                    .collect()
            };
            let held = 300.0 / 2.0 / ROOM * HELD_OUTER;

            let moved = ring_of(false, 1.0);
            let amber = reach(&moved, p.amber_fill);
            assert!(amber.len() == 1 && amber[0] <= held + 0.5, "filled, and in the inner ring only: {amber:?}");
            assert!(dashes(&moved) > 0 && freed(&moved) == 0, "its place is dashed");

            let deleted = ring_of(true, 1.0);
            assert!(reach(&deleted, p.amber_fill).is_empty());
            assert!(p.red_fill == p.teal || reach(&deleted, p.red_fill).is_empty(), "nothing is left, inside or out");
            assert_eq!(dashes(&deleted), 0, "no hatch and no dashes");
            assert_eq!(freed(&deleted), 1);
            // On the way, it is still to be seen.
            assert_ne!(ring_of(true, 0.0), deleted);
            assert_ne!(ring_of(false, 0.0), moved);
        }
    }
}
