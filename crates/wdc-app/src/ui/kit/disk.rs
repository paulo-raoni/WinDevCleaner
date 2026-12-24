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
}

/// The smallest angle a part is drawn with, so that it shows.
const LEAST: f32 = 0.05;
const GAP: f32 = 0.018;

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

fn dashed(painter: &egui::Painter, points: &[Pos2], colour: Color32) {
    painter.extend(egui::Shape::dashed_line(points, Stroke::new(1.5, colour), 4.0, 3.0));
}

/// Draws the ring in a square of `side` points; `travel` is how far the slice has moved out,
/// from 0 to 1.
pub fn ring(ui: &mut Ui, side: f32, data: &Ring, travel: f32) -> egui::Response {
    let p = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &data.name));
    let painter = ui.painter();
    let c = rect.center();
    let r = side / 2.0;
    let lift = r * 0.08;
    let (outer, inner) = (r - lift - 2.0, (r - lift - 2.0) * 0.64);
    let (held_outer, held_inner) = (inner - r * 0.04, inner - r * 0.13);

    let slice_total: u64 = data.slices.iter().map(|s| s.bytes).sum();
    let mut values = vec![slice_total];
    let top = if data.parts.is_empty() {
        // The plan alone: its items are the whole ring.
        values = data.slices.iter().map(|s| s.bytes).collect();
        data.slices.len()
    } else {
        values.extend(&data.parts);
        1
    };
    let spans = angles(&values);

    // The quarantine's ring.
    sector(painter, c, held_inner, held_outer, (0.0, TAU), p.track);

    // What stays, numbered from 1 by size where the number fits.
    for (n, span) in spans.iter().enumerate().skip(top) {
        let fill = p.segments[(n - top) % p.segments.len()];
        sector(painter, c, inner, outer, (span.0 + GAP / 2.0, span.1 - GAP / 2.0), fill);
    }

    // The slice.
    let slice_spans: Vec<((f32, f32), bool)> = if data.parts.is_empty() {
        spans.iter().zip(&data.slices).map(|(s, x)| (*s, x.delete)).collect()
    } else {
        // Deleted and moved parts of the one slice, in proportion.
        let whole = spans[0];
        let mut from = whole.0;
        let mut out = Vec::new();
        for delete in [true, false] {
            let bytes: u64 = data.slices.iter().filter(|s| s.delete == delete).map(|s| s.bytes).sum();
            if data.slices.iter().any(|s| s.delete == delete) {
                let width = (whole.1 - whole.0) * if slice_total > 0 { bytes as f32 / slice_total as f32 } else { 1.0 };
                out.push(((from, from + width), delete));
                from += width;
            }
        }
        out
    };
    let gap = if slice_spans.len() > 60 { 0.0 } else { GAP };
    for &((from, to), delete) in &slice_spans {
        let span = (from + gap / 2.0, to - gap / 2.0);
        if span.1 <= span.0 {
            continue;
        }
        let ink = if delete { p.red_fill } else { p.amber_fill };
        // Where it was, and where it goes. A ring of the plan alone is all slice: only where it
        // goes is drawn.
        if !data.parts.is_empty() || slice_spans.len() <= 24 {
            if !data.parts.is_empty() {
                dashed(painter, &outline(c, inner, outer, span.0, span.1), ink);
            }
            if !delete {
                dashed(painter, &outline(c, held_inner, held_outer, span.0, span.1), ink);
            }
        }
        // Out, along the middle of the slice.
        let out = travel * lift;
        let mid = (spans[0].0 + spans[0].1) / 2.0;
        let shift = if data.parts.is_empty() { out * vec2(((from + to) / 2.0).sin(), -((from + to) / 2.0).cos()) } else { out * vec2(mid.sin(), -mid.cos()) };
        sector(painter, c + shift, inner, outer, span, ink);
        if delete {
            hatch(painter, c + shift, inner, outer, span, p.bg);
        }
    }

    let room = held_inner * 1.7;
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
}
