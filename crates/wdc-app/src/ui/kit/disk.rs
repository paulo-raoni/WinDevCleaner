//! The disk ring: what was scanned as numbered parts, the slice that leaves, at the top, and in
//! the inner ring what the quarantine holds. It takes plain data, so that any screen can draw one:
//! [`ring`] draws a [`Ring`] at a moment `t` of its [`Scene`], and [`parts`] morphs the parts when
//! the list changes (a scan, a drill-in).

use std::f32::consts::TAU;
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, epaint, pos2, vec2, Align2, Color32, FontId, Id, Pos2, Sense, Stroke, Ui, WidgetInfo};

use super::fonts::Weight;
use super::{motion, Palette};

/// Part of the slice at the top: moved, or deleted for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slice {
    pub bytes: u64,
    pub delete: bool,
}

/// What happens to the slice; `t` in [`ring`] goes through it from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scene {
    /// The slice of a plan or of a request. `t` is how far it is lifted: its place is dashed, and
    /// for a move also where it goes; what would be deleted is red and hatched.
    #[default]
    Asked,
    /// Each slice goes where it is now: a moved one into the inner ring, a deleted one out of the
    /// plate, fading. At 0 it is [`Scene::Asked`] at 1.
    Done,
    /// The slice is deleted for good out of the quarantine: it leaves the inner ring. The outer
    /// ring has no place for it.
    Purged,
    /// The slice returns from the inner ring to its place in the outer one, as a part.
    Restored,
}

#[derive(Clone, Debug, Default)]
pub struct Ring {
    /// What stays, the largest first.
    pub parts: Vec<u64>,
    /// The colour of each part, as a place in the palette's segments; empty: by position. Only
    /// [`parts`] has a use for it.
    pub tones: Vec<usize>,
    pub slices: Vec<Slice>,
    /// What the quarantine holds apart from `slices`: an amber arc in the inner ring, at the
    /// parts' scale. Not drawn without parts, and no part of the outer ring.
    pub held: u64,
    /// The centre: a figure and what happens to it.
    pub centre: String,
    pub under: String,
    /// The sentence that names the image for assistive technology.
    pub name: String,
    pub scene: Scene,
}

/// A segment's name, which stays with it when the list is sorted anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A folder, by any number that is the same from one list to the next.
    Part(u64),
    /// The smallest ones joined.
    Rest,
}

/// How often a change of the parts asks to be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Every frame: a drill-in.
    Smooth,
    /// At most 4 redraws a second in all: a scan, whose figures ask for no more.
    Scan,
}

/// The wait between two redraws at [`Pace::Scan`]; with the frame egui takes off a wait, at most
/// 4 a second (as `PROGRESS_REDRAW` in `core/space.rs`).
const SCAN_WAIT: Duration = Duration::from_millis(270);

/// The parts to draw now: what a [`Ring`] takes as `parts` and `tones`. While `moving`, they are
/// between two lists and no figure to tell the person.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub parts: Vec<u64>,
    pub tones: Vec<usize>,
    pub moving: bool,
}

#[derive(Clone, Copy)]
struct Segment {
    key: Key,
    bytes: u64,
    tone: usize,
}

#[derive(Clone)]
struct Change {
    from: Vec<Segment>,
    to: Vec<Segment>,
    start: f64,
}

/// Between two lists: in the order of `to`, each of `from` that left after what it followed. At 1
/// it is `to`.
fn between(from: &[Segment], to: &[Segment], t: f32) -> Vec<Segment> {
    if t >= 1.0 {
        return to.to_vec();
    }
    let lerp = |a: u64, b: u64| (a as f64 + (b as f64 - a as f64) * t as f64).round() as u64;
    let was = |key: Key| from.iter().find(|s| s.key == key).map_or(0, |s| s.bytes);
    let mut out: Vec<Segment> = to.iter().map(|s| Segment { bytes: lerp(was(s.key), s.bytes), ..*s }).collect();
    let mut after = 0;
    for old in from {
        match out.iter().position(|s| s.key == old.key) {
            Some(at) => after = at + 1,
            None => {
                out.insert(after, Segment { bytes: lerp(old.bytes, 0), ..*old });
                after += 1;
            }
        }
    }
    out
}

/// The parts of the ring `id` as they are drawn now, on the way to `list`, which the caller passes
/// on each frame. When the list changes, each segment goes from what was drawn to its new size in
/// [`motion::DRILL`] seconds: a new one grows from nothing, one that left shrinks to nothing. The
/// first call, and any call without `allowed`, shows the list at once.
///
/// `id` names the ring shown (the screen's), not the list: a new list under it is a change.
pub fn parts(ui: &Ui, id: Id, list: &[(Key, u64)], allowed: bool, pace: Pace) -> Drawn {
    let now = ui.input(|i| i.time);
    let to: Vec<Segment> = list.iter().enumerate().map(|(tone, &(key, bytes))| Segment { key, bytes, tone }).collect();
    let id = id.with("wdc-kit-parts");
    let mut change = ui
        .data(|d| d.get_temp::<Change>(id))
        .unwrap_or_else(|| Change { from: to.clone(), to: to.clone(), start: f64::NEG_INFINITY });
    let gone = |c: &Change| motion::eased((now - c.start) / motion::DRILL);
    if !allowed {
        change = Change { from: to.clone(), to: to.clone(), start: f64::NEG_INFINITY };
    } else if !change.to.iter().map(|s| (s.key, s.bytes)).eq(list.iter().copied()) {
        change = Change { from: between(&change.from, &change.to, gone(&change)), to, start: now };
    }
    let t = gone(&change);
    let drawn = between(&change.from, &change.to, t);
    ui.data_mut(|d| d.insert_temp(id, change));
    let moving = t < 1.0;
    if moving {
        match pace {
            Pace::Smooth => ui.ctx().request_repaint(),
            Pace::Scan => ui.ctx().request_repaint_after(SCAN_WAIT),
        }
    }
    Drawn { parts: drawn.iter().map(|s| s.bytes).collect(), tones: drawn.iter().map(|s| s.tone).collect(), moving }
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
/// How far beyond that a deleted slice flies.
const FLING: f32 = 1.0 / 3.0;
/// How much thicker than the quarantine's ring a purged piece starts, on each side, and how far
/// it flies: past the outer edge, over the parts.
const PURGE_GROW: f32 = 0.016;
const PURGE_FLIGHT: f32 = 0.56;
/// The width of the edge, in the window's colour, that keeps a purged piece apart from what it
/// flies over.
const PURGE_EDGE: f32 = 1.5;
/// The share of the way a restored piece stays amber before it takes its part's colour.
const AMBER_UNTIL: f32 = 0.75;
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

/// `from` at 0 and `to` at 1, exactly.
fn mix(from: f32, to: f32, t: f32) -> f32 {
    if t >= 1.0 {
        to
    } else {
        from + (to - from) * t
    }
}

/// `colour` this opaque; None where nothing is to be drawn.
fn faded(colour: Color32, opacity: f32) -> Option<Color32> {
    if opacity >= 1.0 {
        Some(colour)
    } else {
        (opacity > 0.0).then(|| colour.gamma_multiply(opacity))
    }
}

/// The amber arc of what the quarantine holds, after the slice's `place` where there is one. On
/// the way out of the quarantine or back from it, it moves up into the place that was left. What
/// a move has just brought stands twice as far from it as two parts do from each other.
fn held_arc(data: &Ring, slice_total: u64, place: f32, t: f32) -> Option<(f32, f32)> {
    if data.held == 0 || data.parts.is_empty() {
        return None;
    }
    let parts: f64 = data.parts.iter().map(|&v| v as f64).sum();
    let angle = |of: f64| (data.held as f64 / of) as f32 * TAU;
    let (mut start, mut span) = (place, angle(parts + slice_total as f64));
    // The second gap, as what was moved arrives, and until what is restored has gone.
    let moved = data.slices.iter().any(|s| !s.delete);
    let apart = match data.scene {
        Scene::Done if moved => GAP * t,
        Scene::Restored if moved => GAP * (1.0 - t),
        _ => 0.0,
    };
    if matches!(data.scene, Scene::Purged | Scene::Restored) {
        start = mix(place, 0.0, t);
    }
    start += apart;
    if data.scene == Scene::Purged {
        // What was purged no longer counts.
        span = mix(span, angle(parts), t);
    }
    // At least a visible angle, at most what is left of the turn.
    let span = span.max(LEAST + GAP).min(TAU - start);
    Some((start + GAP / 2.0, start + span - GAP / 2.0))
}

/// Draws the ring in a square of `side` points, at the moment `t`, from 0 to 1, of its
/// [`Scene`]. At 0 and at 1 it is the still picture before and after, so a screen passes the
/// progress of its transition and nothing else. Without what stays, the slices are the whole
/// ring, whole and in place when asked.
///
/// A deleted slice flies out of the square: the caller's clip rectangle cuts it.
pub fn ring(ui: &mut Ui, side: f32, data: &Ring, t: f32) -> egui::Response {
    let t = t.clamp(0.0, 1.0);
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
    // What is purged or restored goes as one, whatever it was asked for.
    let (purged, restored) = (data.scene == Scene::Purged, data.scene == Scene::Restored);
    let (values, top) = if whole_ring {
        (slices.iter().map(|s| s.bytes).collect(), slices.len())
    } else {
        let mut values = vec![slice_total];
        values.extend(&data.parts);
        (values, 1)
    };
    let spans = angles(&values);
    // A purged slice has no place among what stays.
    let outer_spans = if purged && !whole_ring {
        let mut values = vec![0];
        values.extend(&data.parts);
        angles(&values)
    } else {
        spans.clone()
    };

    // What stays, the largest first. In high contrast an outline: only the slice is filled.
    let part = |span: (f32, f32), colour: Color32| {
        let span = (span.0 + GAP / 2.0, span.1 - GAP / 2.0);
        if !p.high_contrast {
            sector(painter, c, inner, outer, span, colour);
        } else if span.1 > span.0 {
            painter.add(epaint::Shape::line(outline(c, inner, outer, span.0, span.1), Stroke::new(1.0, colour)));
        }
    };
    for (n, span) in outer_spans.iter().enumerate().skip(top) {
        let tone = data.tones.get(n - top).copied().unwrap_or(n - top);
        part(*span, p.segments[tone % p.segments.len()]);
    }

    if let Some(span) = held_arc(data, slice_total, spans.first().filter(|_| !whole_ring).map_or(0.0, |s| s.1), t) {
        sector(painter, c, held_inner, held_outer, span, p.amber_fill);
    }

    // The slice.
    let slice_spans: Vec<((f32, f32), bool)> = if whole_ring {
        spans.iter().zip(&slices).map(|(s, x)| (*s, (x.delete || purged) && !restored)).collect()
    } else if purged || restored {
        if slices.is_empty() {
            vec![]
        } else {
            vec![(spans[0], purged)]
        }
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
    let towards = |(from, to): (f32, f32)| {
        let mid = (from + to) / 2.0;
        vec2(mid.sin(), -mid.cos())
    };
    // Out of the place, along the middle of the slice.
    let lifted = |t: f32| if whole_ring || restored || purged { egui::Vec2::ZERO } else { t * plate * LIFT * towards(spans[0]) };
    // The deleted ones stand together: from the first of them to the last. They fly as one.
    let gone = slice_spans.iter().filter(|s| s.1).fold(None, |all: Option<(f32, f32)>, &((from, to), _)| {
        Some(all.map_or((from, to), |(first, _)| (first, to)))
    });
    let far = if data.scene == Scene::Purged { PURGE_FLIGHT } else { FLING };
    let flight = match (data.scene, gone) {
        (Scene::Done | Scene::Purged, Some((from, to))) => t * plate * far * towards((from, to)),
        _ => egui::Vec2::ZERO,
    };
    let left = match data.scene {
        Scene::Asked => 1.0,
        // The purged piece keeps its opacity longer.
        Scene::Purged => 1.0 - t * t,
        _ => 1.0 - t,
    };
    // The deleted ones, to be hatched: from the first to the last, and its shift.
    let mut deleted: Option<((f32, f32), egui::Vec2, f32, f32)> = None;
    for (n, &((from, to), delete)) in slice_spans.iter().enumerate() {
        let span = (from + gap / 2.0, to - gap / 2.0);
        if span.1 <= span.0 {
            continue;
        }
        let ink = if delete { p.red_fill } else { p.amber_fill };
        let place = || outline(c, inner, outer, span.0, span.1);
        // The radii the filled piece has, how far it is from its place and how opaque it is.
        let (radii, shift, opacity) = match data.scene {
            Scene::Asked => {
                if !whole_ring {
                    // Where it was, and where it goes.
                    dashed(painter, &place(), ink);
                    if !delete {
                        dashed(painter, &outline(c, held_inner, held_outer, span.0, span.1), ink);
                    }
                }
                ((inner, outer), lifted(t), 1.0)
            }
            Scene::Done if delete => {
                if let Some(ink) = faded(ink, left).filter(|_| !whole_ring) {
                    dashed(painter, &place(), ink);
                }
                // The freed place appears as the piece leaves it.
                if let Some(freed) = faded(p.teal, t) {
                    painter.add(epaint::Shape::line(place(), Stroke::new(FREED_EDGE, freed)));
                }
                ((inner, outer), lifted(1.0) + flight, left)
            }
            Scene::Done => {
                if let Some(ink) = faded(ink, if whole_ring { t } else { 1.0 }) {
                    dashed(painter, &place(), ink);
                }
                if let Some(ink) = faded(ink, left).filter(|_| !whole_ring) {
                    dashed(painter, &outline(c, held_inner, held_outer, span.0, span.1), ink);
                }
                ((mix(inner, held_inner, t), mix(outer, held_outer, t)), lifted(1.0 - t), 1.0)
            }
            Scene::Purged => ((held_inner - plate * PURGE_GROW, held_outer + plate * PURGE_GROW), flight, left),
            Scene::Restored => {
                if let Some(ink) = faded(ink, left) {
                    dashed(painter, &place(), ink);
                }
                // The colour it ends with: the next part's, never the first's again.
                let count = data.parts.len();
                let tone = match whole_ring {
                    true => n,
                    false if count % p.segments.len() == 0 => 3,
                    false => count,
                };
                let as_part = p.segments[tone % p.segments.len()];
                let radii = (mix(held_inner, inner, t), mix(held_outer, outer, t));
                // Amber most of the way: halfway between the two colours is neither.
                let turned = ((t - AMBER_UNTIL) / (1.0 - AMBER_UNTIL)).clamp(0.0, 1.0);
                if p.high_contrast {
                    // The fill goes and the outline of a part comes.
                    if let Some(amber) = faded(ink, 1.0 - turned) {
                        sector(painter, c, radii.0, radii.1, span, amber);
                    }
                    if let Some(line) = faded(as_part, turned) {
                        painter.add(epaint::Shape::line(outline(c, radii.0, radii.1, span.0, span.1), Stroke::new(1.0, line)));
                    }
                } else {
                    sector(painter, c, radii.0, radii.1, span, ink.lerp_to_gamma(as_part, turned));
                }
                continue;
            }
        };
        let Some(ink) = faded(ink, opacity) else { continue };
        sector(painter, c + shift, radii.0, radii.1, span, ink);
        if data.scene == Scene::Purged {
            if let Some(edge) = faded(p.bg, opacity) {
                let around = outline(c + shift, radii.0, radii.1, span.0, span.1);
                painter.add(epaint::Shape::line(around, Stroke::new(PURGE_EDGE, edge)));
            }
        }
        if delete {
            let from = deleted.map_or(span.0, |((from, _), ..)| from);
            deleted = Some(((from, span.1), shift, radii.0, radii.1));
        }
    }
    // Hatched once; the gaps between them are the colour of the lines already.
    if let Some((span, shift, from, to)) = deleted {
        let opacity = match data.scene {
            Scene::Asked => 1.0,
            _ => left,
        };
        if let Some(ink) = faded(p.bg, opacity) {
            hatch(painter, c + shift, from, to, span, ink);
        }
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
        let data = Ring { parts, slices, centre: "40".into(), under: "u".into(), name: "n".into(), ..Default::default() };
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
            let data = Ring { parts: vec![], slices, centre: "1".into(), under: "u".into(), name: "n".into(), ..Default::default() };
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
                let data = Ring { parts: vec![100, 50], slices, centre: "1".into(), under: "u".into(), name: "n".into(), scene: Scene::Done, ..Default::default() };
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

#[cfg(test)]
mod motion_tests {
    use std::time::Duration;

    use super::super::motion::tests::{context, frame};
    use super::*;
    use crate::platform::{Settings, SystemColors};

    fn system() -> SystemColors {
        SystemColors {
            window: Color32::BLACK,
            window_text: Color32::WHITE,
            highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
            highlight_text: Color32::BLACK,
            hotlight: Color32::YELLOW,
            gray_text: Color32::GREEN,
        }
    }

    fn shown(contrast: bool, data: &Ring, t: f32) -> Vec<egui::Shape> {
        let ctx = context();
        let contrast = contrast.then(system);
        frame(&ctx, 1.0, vec![], |ui| {
            crate::ui::kit::apply(ui, Settings { animations: false, contrast, software: false });
            ring(ui, 300.0, data, t);
        })
        .0
    }

    const MOVED: Slice = Slice { bytes: 30, delete: false };
    const DELETED: Slice = Slice { bytes: 20, delete: true };

    fn data(parts: &[u64], slices: &[Slice], held: u64, scene: Scene) -> Ring {
        Ring { parts: parts.to_vec(), slices: slices.to_vec(), held, scene, centre: "1".into(), under: "u".into(), name: "n".into(), ..Default::default() }
    }

    const ALL: [Scene; 4] = [Scene::Asked, Scene::Done, Scene::Purged, Scene::Restored];

    /// The filled shapes of exactly this colour.
    fn meshes(shapes: &[egui::Shape], colour: Color32) -> Vec<&epaint::Mesh> {
        shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Mesh(m) if m.vertices.iter().all(|v| v.color == colour) => Some(&**m),
                _ => None,
            })
            .collect()
    }

    fn lines(shapes: &[egui::Shape]) -> usize {
        shapes.iter().filter(|s| matches!(s, egui::Shape::LineSegment { .. })).count()
    }

    /// The solid heavy outlines: freed places.
    fn freed(shapes: &[egui::Shape]) -> usize {
        shapes.iter().filter(|s| matches!(s, egui::Shape::Path(l) if l.stroke.width == FREED_EDGE)).count()
    }

    /// The centre of the ring, and the nearest and farthest a mesh is from it.
    fn radii(shapes: &[egui::Shape], mesh: &epaint::Mesh) -> (f32, f32) {
        let centre = shapes.iter().find_map(|s| match s {
            egui::Shape::Circle(c) => Some(c.center),
            _ => None,
        });
        let centre = centre.expect("the core");
        let all = mesh.vertices.iter().map(|v| (v.pos - centre).length());
        all.fold((f32::MAX, 0.0), |(low, high), r| (low.min(r), high.max(r)))
    }

    const PLATE: f32 = 150.0 / ROOM;

    fn same_picture(a: &[egui::Shape], b: &[egui::Shape]) -> bool {
        let sorted = |shapes: &[egui::Shape]| {
            let mut all: Vec<String> = shapes.iter().map(|s| format!("{s:?}")).collect();
            all.sort();
            all
        };
        sorted(a) == sorted(b)
    }

    #[test]
    fn done_starts_exactly_where_asked_ends() {
        for contrast in [false, true] {
            for parts in [&[100, 50][..], &[]] {
                for slices in [&[MOVED][..], &[DELETED], &[DELETED, MOVED]] {
                    let asked = shown(contrast, &data(parts, slices, 7, Scene::Asked), 1.0);
                    let done = shown(contrast, &data(parts, slices, 7, Scene::Done), 0.0);
                    assert!(asked == done, "{contrast} {parts:?} {slices:?}");
                }
            }
        }
    }

    #[test]
    fn done_ends_with_each_thing_where_it_is_now() {
        let p = Palette::dark();
        let at = |slices: &[Slice]| shown(false, &data(&[100, 50], slices, 0, Scene::Done), 1.0);
        let moved = at(&[MOVED]);
        let amber = meshes(&moved, p.amber_fill);
        assert_eq!(amber.len(), 1);
        let (low, high) = radii(&moved, amber[0]);
        assert!((low - PLATE * HELD_INNER).abs() < 0.5 && (high - PLATE * HELD_OUTER).abs() < 0.5, "{low} {high}");
        assert_eq!(freed(&moved), 0);
        let deleted = at(&[DELETED]);
        assert!(meshes(&deleted, p.red_fill).is_empty() && lines(&deleted) == 0 && freed(&deleted) == 1);
        let both = at(&[DELETED, MOVED]);
        assert!(meshes(&both, p.red_fill).is_empty() && meshes(&both, p.amber_fill).len() == 1 && freed(&both) == 1);
        // The dashes left are those of the moved place alone, so fewer than at the start.
        let start = shown(false, &data(&[100, 50], &[MOVED], 0, Scene::Done), 0.0);
        assert!(lines(&moved) > 0 && lines(&moved) < lines(&start));
    }

    #[test]
    fn a_purge_leaves_the_inner_ring_and_no_place_outside() {
        for contrast in [false, true] {
            let p = if contrast { Palette::high_contrast(&system()) } else { Palette::dark() };
            for held in [0, 25] {
                let after = shown(contrast, &data(&[100, 50], &[], held, Scene::Asked), 0.0);
                let done = shown(contrast, &data(&[100, 50], &[DELETED], held, Scene::Purged), 1.0);
                assert!(after == done, "{contrast} {held}: at 1 it is the ring without the slice");
            }
            let start = shown(contrast, &data(&[100, 50], &[DELETED], 0, Scene::Purged), 0.0);
            let piece = meshes(&start, p.red_fill);
            assert_eq!(piece.len(), 1, "{contrast}");
            let (low, high) = radii(&start, piece[0]);
            // A little thicker than the inner ring, by the same on each side.
            let (from, to) = (HELD_INNER - PURGE_GROW, HELD_OUTER + PURGE_GROW);
            assert!((low - PLATE * from).abs() < 0.5 && (high - PLATE * to).abs() < 0.5, "{low} {high}");
            assert!(low < PLATE * HELD_INNER - 1.0 && high > PLATE * HELD_OUTER + 1.0, "{low} {high}");
            let edged = |s: &egui::Shape| matches!(s, egui::Shape::Path(l) if l.stroke.width == PURGE_EDGE && l.stroke.color == epaint::ColorMode::Solid(p.bg));
            assert_eq!(start.iter().filter(|s| edged(s)).count(), 1, "{contrast}: an edge in the window's colour");
            assert!(lines(&start) > 0, "hatched");
            assert_eq!(freed(&start), 0);
            // What stays is drawn as if the slice were not there, from the first frame.
            let after = shown(contrast, &data(&[100, 50], &[], 0, Scene::Asked), 0.0);
            assert!(after.iter().all(|s| start.contains(s)), "no gap for it outside");
        }
    }

    #[test]
    fn a_restored_slice_goes_from_the_done_move_to_a_part() {
        for contrast in [false, true] {
            for held in [0, 25] {
                let before = shown(contrast, &data(&[100, 50], &[MOVED], held, Scene::Done), 1.0);
                let start = shown(contrast, &data(&[100, 50], &[MOVED], held, Scene::Restored), 0.0);
                assert!(before == start, "{contrast} {held}");
                let mut part = data(&[30, 100, 50], &[], held, Scene::Asked);
                part.tones = vec![2, 0, 1];
                let end = shown(contrast, &data(&[100, 50], &[MOVED], held, Scene::Restored), 1.0);
                assert!(same_picture(&shown(contrast, &part, 0.0), &end), "{contrast} {held}");
            }
        }
    }

    #[test]
    fn what_is_held_is_drawn_in_every_scene_and_not_at_all_when_nothing() {
        let p = Palette::dark();
        // The arcs of the inner ring other than the piece of the slice.
        let held = |shapes: &[egui::Shape]| {
            meshes(shapes, p.amber_fill).iter().filter(|m| (radii(shapes, m).1 - PLATE * HELD_OUTER).abs() < 0.5).count()
        };
        for scene in ALL {
            // A deletion: the slice itself is never amber.
            let slices = [DELETED];
            for t in [0.0, 0.5, 1.0] {
                let with = shown(false, &data(&[100, 50], &slices, 25, scene), t);
                let without = shown(false, &data(&[100, 50], &slices, 0, scene), t);
                let slice_is_amber = usize::from(scene == Scene::Restored && (t == 0.0));
                assert_eq!(held(&without), slice_is_amber, "{scene:?} {t}");
                assert_eq!(held(&with), slice_is_amber + 1, "{scene:?} {t}");
                assert_eq!(shown(false, &data(&[], &slices, 25, scene), t), shown(false, &data(&[], &slices, 0, scene), t), "no scale without parts");
            }
        }
        // At least visible, at most a turn, after the slice's place.
        let arc = |parts: &[u64], slices: &[Slice], held: u64| held_arc(&data(parts, slices, held, Scene::Asked), 30, if slices.is_empty() { 0.0 } else { 1.0 }, 0.0).unwrap();
        let (from, to) = arc(&[1_000_000_000], &[MOVED], 1);
        assert!(to - from >= LEAST * 0.99 && (from - 1.0 - GAP / 2.0).abs() < 1e-6, "{from} {to}");
        let (from, to) = arc(&[1], &[], u64::MAX);
        assert!(to - from <= TAU && to - from > TAU * 0.99);
        let (_, to) = arc(&[100], &[MOVED], u64::MAX);
        assert!(to <= TAU, "it does not come round over the slice");
    }

    #[test]
    fn a_restored_slice_is_amber_until_the_last_quarter_and_a_moved_one_arrives_apart() {
        let p = Palette::dark();
        let at = |t: f32| shown(false, &data(&[100, 50], &[MOVED], 0, Scene::Restored), t);
        for t in [0.0, 0.5, 0.75] {
            assert_eq!(meshes(&at(t), p.amber_fill).len(), 1, "{t}");
        }
        assert_eq!(meshes(&at(0.9), p.amber_fill).len(), 0);
        // Where the held arc starts, past the slice's place: once a gap, and after a move twice.
        let start = |scene, t| held_arc(&data(&[100, 50], &[MOVED], 25, scene), 30, 1.0, t).unwrap().0;
        let gap = |scene, t| start(scene, t) - (1.0 - GAP / 2.0);
        assert!((gap(Scene::Asked, 1.0) - GAP).abs() < 1e-5 && (gap(Scene::Done, 0.0) - GAP).abs() < 1e-5);
        assert!((gap(Scene::Done, 1.0) - 2.0 * GAP).abs() < 1e-5, "{}", gap(Scene::Done, 1.0));
    }

    #[test]
    fn a_leaving_slice_fades_as_it_goes_and_is_gone_at_the_end() {
        let p = Palette::dark();
        for scene in [Scene::Done, Scene::Purged] {
            let ring_at = |t: f32| shown(false, &data(&[100, 50], &[DELETED], 0, scene), t);
            let mut far = 0.0;
            for t in [0.0, 0.25, 0.5, 0.75] {
                let shapes = ring_at(t);
                // A purged one keeps its opacity longer.
                let opacity = if scene == Scene::Purged { 1.0 - t * t } else { 1.0 - t };
                let piece = meshes(&shapes, faded(p.red_fill, opacity).unwrap());
                assert_eq!(piece.len(), 1, "{scene:?} {t}: as opaque as what is left of the way");
                let (_, high) = radii(&shapes, piece[0]);
                assert!(high > far, "{scene:?} {t}: farther out");
                far = high;
            }
            // Both pass the outer edge: the plate's parts.
            assert!(far > PLATE * OUTER, "{scene:?}: {far}");
            let gone = ring_at(1.0);
            assert!(!gone.iter().any(|s| matches!(s, egui::Shape::Mesh(m) if m.vertices.iter().any(|v| v.color.r() > 200 && v.color.g() < 50))));
            assert_eq!(lines(&gone), 0);
        }
    }

    /// The parts `id` draws at `time`, and the wait it asks for.
    fn parts_at(ctx: &egui::Context, time: f64, list: &[(Key, u64)], allowed: bool, pace: Pace) -> (Drawn, Duration) {
        let mut drawn = Drawn::default();
        let (_, delay) = frame(ctx, time, vec![], |ui| drawn = parts(ui, egui::Id::unique("parts"), list, allowed, pace));
        (drawn, delay)
    }

    fn list(values: &[(u64, u64)]) -> Vec<(Key, u64)> {
        values.iter().map(|&(k, v)| (if k == 0 { Key::Rest } else { Key::Part(k) }, v)).collect()
    }

    #[test]
    fn parts_go_from_what_is_drawn_to_the_new_list_by_their_keys() {
        let ctx = context();
        let at = |time, l: &[(u64, u64)]| parts_at(&ctx, time, &list(l), true, Pace::Smooth).0;
        let a = [(1, 100), (2, 50)];
        let first = at(1.0, &a);
        assert!(first.parts == [100, 50] && !first.moving, "the first list is there at once: {first:?}");
        // Longer, in another order: each keeps its own value on the way.
        let b = [(2, 80), (3, 40), (1, 10), (0, 0)];
        assert_eq!(at(2.0, &b).parts, [50, 0, 100, 0], "a change starts from what is drawn");
        let half = at(2.1, &b);
        assert!(half.moving && half.parts[0] > 50 && half.parts[0] < 80 && half.parts[2] < 100 && half.parts[2] > 10, "{half:?}");
        // Interrupted on the way, by a shorter list.
        let c = [(3, 70)];
        let cut = at(2.1, &c);
        let total = |d: &Drawn| d.parts.iter().sum::<u64>();
        assert_eq!(total(&cut), total(&half), "nothing jumps: {cut:?} after {half:?}");
        assert_eq!(cut.parts.len(), 4, "what left is still there, to shrink: {cut:?}");
        let mut sorted = (cut.parts.clone(), half.parts.clone());
        sorted.0.sort_unstable();
        sorted.1.sort_unstable();
        assert_eq!(sorted.0, sorted.1);
        let end = at(2.1 + motion::DRILL + 0.01, &c);
        assert!(end == Drawn { parts: vec![70], tones: vec![0], moving: false }, "{end:?}");
        // Zeros and nothing at all.
        at(4.0, &[]);
        assert!(at(5.0, &[]).parts.is_empty());
        assert_eq!(at(6.0, &[(1, 0), (2, 9)]).parts, [0, 0]);
        assert_eq!(at(7.0, &[(1, 0), (2, 9)]).parts, [0, 9]);
    }

    #[test]
    fn a_segment_that_stays_keeps_its_tone_through_a_drill_in() {
        let ctx = context();
        let at = |time, l: &[(u64, u64)]| parts_at(&ctx, time, &list(l), true, Pace::Smooth).0;
        at(1.0, &[(1, 100), (2, 50)]);
        let on_the_way = at(1.1, &[(3, 5), (4, 4)]);
        assert_eq!(on_the_way.tones, [0, 1, 0, 1], "what leaves keeps its colour and is not under the new ones: {on_the_way:?}");
        assert_eq!(on_the_way.parts, [100, 50, 0, 0]);
    }

    #[test]
    fn parts_ask_for_frames_only_while_they_move() {
        for pace in [Pace::Smooth, Pace::Scan] {
            let ctx = context();
            assert_eq!(parts_at(&ctx, 1.0, &list(&[(1, 10)]), true, pace).1, Duration::MAX, "the first list");
            let (drawn, delay) = parts_at(&ctx, 2.0, &list(&[(1, 30)]), true, pace);
            assert!(drawn.moving);
            assert_eq!(delay, if pace == Pace::Smooth { Duration::ZERO } else { SCAN_WAIT });
            for (n, time) in [3.0, 3.1, 3.2].into_iter().enumerate() {
                let (drawn, delay) = parts_at(&ctx, time, &list(&[(1, 30)]), true, pace);
                assert!(drawn.parts == [30] && !drawn.moving);
                assert!(n == 0 || delay == Duration::MAX, "{pace:?}: {delay:?}");
            }
            let (drawn, delay) = parts_at(&ctx, 4.0, &list(&[(1, 90)]), false, pace);
            assert!(drawn.parts == [90] && !drawn.moving && delay == Duration::MAX, "{pace:?} without motion: {drawn:?}");
        }
    }

    #[test]
    fn a_scan_is_drawn_at_most_four_times_a_second_and_ends_at_the_last_list() {
        let ctx = context();
        let (mut time, mut frames, mut bytes) = (1.0, 0, 10);
        parts_at(&ctx, time, &list(&[(1, bytes)]), true, Pace::Scan);
        time += 0.1;
        // The figures change at every redraw for 3 seconds.
        while time < 4.1 {
            bytes += 100;
            let (_, delay) = parts_at(&ctx, time, &list(&[(1, bytes), (2, bytes / 2)]), true, Pace::Scan);
            frames += 1;
            time += delay.as_secs_f64().clamp(0.001, 1.0);
        }
        assert!(frames <= 12, "{frames} frames in 3 seconds");
        let mut last = Drawn::default();
        for _ in 0..4 {
            let (drawn, delay) = parts_at(&ctx, time, &list(&[(1, bytes), (2, bytes / 2)]), true, Pace::Scan);
            last = drawn;
            if delay == Duration::MAX {
                break;
            }
            time += delay.as_secs_f64();
        }
        assert!(!last.moving && last.parts == [bytes, bytes / 2], "{last:?}");
    }
}
