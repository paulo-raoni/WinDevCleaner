//! The disk ring: what was scanned as numbered parts, the slice that leaves, at the top, and in
//! the inner ring what the quarantine holds. It takes plain data, so that any screen can draw one:
//! [`ring`] draws a [`Ring`] at a moment `t` of its [`Scene`], and [`parts`] morphs the parts when
//! the list changes (a scan, a drill-in). [`choose`] is a ring whose parts can be chosen.

use std::borrow::Cow;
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
    /// parts' scale. Not drawn without parts unless `lit`, and no part of the outer ring.
    pub held: u64,
    /// The quarantine is the subject: the held arc is thicker and glows (in high contrast, a
    /// second line beside it). Without parts there is no scale: the inner ring is whole, and
    /// `slices` share it with `held` by bytes, leaving it in [`Scene::Purged`],
    /// [`Scene::Restored`] and, for the deleted ones, [`Scene::Done`].
    pub lit: bool,
    /// What each of `parts` is, as [`Drawn::keys`]; empty, or too short: folders. A part whose
    /// key is [`Key::Unread`] is drawn as an empty track and cannot be chosen.
    pub keys: Vec<Key>,
    /// The place of each of `parts` in the caller's list, as [`Drawn::places`]: none for one that
    /// is leaving. Empty: each part's own position.
    pub places: Vec<Option<usize>>,
    /// The centre: a figure and what happens to it.
    pub centre: String,
    pub under: String,
    /// The words under the centre's figure are no smaller than 14 points: a request's ring and
    /// its plan's.
    pub large: bool,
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
    /// What a running scan has not read yet. It stays at the end while it leaves.
    Unread,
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

/// The parts to draw now: what a [`Ring`] takes as `parts`, `tones`, `keys` and `places`. While
/// `moving`, they are between two lists and no figure to tell the person.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub parts: Vec<u64>,
    pub tones: Vec<usize>,
    pub keys: Vec<Key>,
    /// The place of each part in the list given to [`parts`]; none for one that is leaving.
    pub places: Vec<Option<usize>>,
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
            // It was at the end, and what is new is not put after it.
            None if old.key == Key::Unread => out.push(Segment { bytes: lerp(old.bytes, 0), ..*old }),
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
    // What is unread takes no colour.
    let mut tones = 0;
    let to: Vec<Segment> = list
        .iter()
        .map(|&(key, bytes)| {
            let tone = tones;
            tones += usize::from(key != Key::Unread);
            Segment { key, bytes, tone }
        })
        .collect();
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
    Drawn {
        parts: drawn.iter().map(|s| s.bytes).collect(),
        tones: drawn.iter().map(|s| s.tone).collect(),
        keys: drawn.iter().map(|s| s.key).collect(),
        places: drawn.iter().map(|s| list.iter().position(|&(key, _)| key == s.key)).collect(),
        moving,
    }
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

/// The angles of each value, clockwise from the top in radians, together a whole turn. A value
/// that is not zero has at least a visible angle; a zero has none unless all are zero. These are
/// the places before the gap between parts is taken off.
pub fn angles(values: &[u64]) -> Vec<(f32, f32)> {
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

/// The radii of what [`ring`] draws in a square of `side` points, from the centre of the
/// response's rectangle, for a drawing of a screen's own over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    /// The parts lie between `inner` and `outer`.
    pub outer: f32,
    pub inner: f32,
    /// The quarantine's ring. A lit arc is a little wider on both sides.
    pub held_outer: f32,
    pub held_inner: f32,
    /// The disc the centre's words stand in.
    pub core: f32,
}

pub fn radii(side: f32) -> Radii {
    let plate = side / 2.0 / ROOM;
    Radii { outer: plate * OUTER, inner: plate * INNER, held_outer: plate * HELD_OUTER, held_inner: plate * HELD_INNER, core: plate * CORE }
}

/// Where everything of a [`Ring`] stands, in angles.
struct Layout {
    slices: Vec<Slice>,
    slice_total: u64,
    /// Nothing stays: the slices are the whole ring.
    whole_ring: bool,
    /// The places of the slices (or of the one slice) and then of what stays.
    spans: Vec<(f32, f32)>,
    /// The same as the outer ring shows what stays, from `top` on.
    outer_spans: Vec<(f32, f32)>,
    top: usize,
}

fn layout(data: &Ring) -> Layout {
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
    // A purged slice has no place among what stays.
    let outer_spans = if data.scene == Scene::Purged && !whole_ring {
        let mut values = vec![0];
        values.extend(&data.parts);
        angles(&values)
    } else {
        spans.clone()
    };
    Layout { slices, slice_total, whole_ring, spans, outer_spans, top }
}

/// The angles each of `parts` is drawn between, the gaps taken off.
fn part_spans(layout: &Layout) -> impl Iterator<Item = (f32, f32)> + '_ {
    layout.outer_spans.iter().skip(layout.top).map(|s| (s.0 + GAP / 2.0, s.1 - GAP / 2.0))
}

fn unread(data: &Ring, part: usize) -> bool {
    data.keys.get(part) == Some(&Key::Unread)
}

/// How much wider a lit arc is on each side, how far its glow reaches, and where its second line
/// stands in high contrast.
const LIT_GROW: f32 = 0.016;
const LIT_GLOW: f32 = 0.034;
const LIT_LINE: f32 = 0.032;

/// The inner and outer radius of the held arc.
fn held_radii(data: &Ring, plate: f32) -> (f32, f32) {
    let grow = if data.lit { LIT_GROW } else { 0.0 };
    (plate * (HELD_INNER - grow), plate * (HELD_OUTER + grow))
}

/// Light that fades from `colour` at the radius `from` to nothing at `to`.
fn glow(painter: &egui::Painter, c: Pos2, from: f32, to: f32, span: (f32, f32), colour: Color32) {
    let (a, n) = (span.0, arc(c, from.max(to), span.0, span.1).len() - 1);
    let mut mesh = epaint::Mesh::default();
    for i in 0..=n {
        let angle = a + (span.1 - a) * i as f32 / n as f32;
        mesh.colored_vertex(at(c, from, angle), colour);
        mesh.colored_vertex(at(c, to, angle), Color32::TRANSPARENT);
        if i > 0 {
            let k = 2 * i as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k, k - 1, k + 1);
        }
    }
    painter.add(epaint::Shape::mesh(mesh));
}

/// The arc of what is held, where the quarantine is the subject.
fn lit_arc(painter: &egui::Painter, p: &Palette, c: Pos2, plate: f32, span: (f32, f32)) {
    let (inner, outer) = (plate * (HELD_INNER - LIT_GROW), plate * (HELD_OUTER + LIT_GROW));
    if !p.high_contrast {
        let light = p.amber_fill.gamma_multiply(0.5);
        glow(painter, c, outer, outer + plate * LIT_GLOW, span, light);
        glow(painter, c, inner, inner - plate * LIT_GLOW, span, light);
    }
    sector(painter, c, inner, outer, span, p.amber_fill);
    if p.high_contrast {
        painter.add(epaint::Shape::line(arc(c, outer + plate * LIT_LINE, span.0, span.1), Stroke::new(1.5, p.amber_fill)));
    }
}

/// The inner ring of a lit ring without parts: all of it is the quarantine's, shared by bytes
/// between what stays and what of the slice leaves it.
fn quarantine_alone(painter: &egui::Painter, p: &Palette, c: Pos2, plate: f32, data: &Ring, layout: &Layout, t: f32) {
    let deleted = layout.slices.iter().filter(|s| s.delete).fold(0u64, |sum, s| sum.saturating_add(s.bytes));
    let leaving = match data.scene {
        Scene::Purged | Scene::Restored => layout.slice_total,
        Scene::Done => deleted,
        Scene::Asked => 0,
    };
    let all = data.held.saturating_add(layout.slice_total);
    let staying = all - leaving.min(all);
    let whole = |bytes: u64| {
        if bytes > 0 {
            lit_arc(painter, p, c, plate, (0.0, TAU));
        }
    };
    if leaving == 0 {
        return whole(staying);
    }
    if t <= 0.0 {
        return whole(all);
    }
    let width = if staying == 0 { TAU } else { ((leaving as f64 / all as f64) as f32 * TAU).clamp(LEAST, TAU - LEAST) };
    // The piece goes first and then what stays closes on its place, so that they do not lie on
    // each other. A gap comes between them at the start, and the arc closes at the end.
    let gap = if staying == 0 { 0.0 } else { GAP * (4.0 * t).min(4.0 * (1.0 - t)).min(1.0) };
    if staying > 0 {
        let close = (2.0 * t - 1.0).max(0.0);
        lit_arc(painter, p, c, plate, (mix(width, 0.0, close) + gap / 2.0, TAU - gap / 2.0));
    }
    let span = (gap / 2.0, width - gap / 2.0);
    let (inner, outer) = (plate * (HELD_INNER - LIT_GROW), plate * (HELD_OUTER + LIT_GROW));
    if data.scene == Scene::Restored {
        // Out to the parts' ring, and gone at the end: there is no part to join, so it stays amber.
        let left = 1.0 - ((t - AMBER_UNTIL) / (1.0 - AMBER_UNTIL)).clamp(0.0, 1.0);
        if let Some(ink) = faded(p.amber_fill, left) {
            sector(painter, c, mix(inner, plate * INNER, t), mix(outer, plate * OUTER, t), span, ink);
        }
    } else {
        // Deleted: it turns red and hatched, and flies out all round.
        let out = t * plate * PURGE_FLIGHT;
        let left = 1.0 - t * t;
        let turned = (4.0 * t).min(1.0);
        if let Some(ink) = faded(p.amber_fill.lerp_to_gamma(p.red_fill, turned), left) {
            sector(painter, c, inner + out, outer + out, span, ink);
        }
        if let Some(ink) = faded(p.bg, left * turned) {
            hatch(painter, c, inner + out, outer + out, span, ink);
        }
    }
}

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
    let Radii { outer, inner, held_outer, held_inner, .. } = radii(side);
    let (held_from, held_to) = held_radii(data, plate);
    stage(painter, &p, c, plate, side);

    let layout = layout(data);
    let (slices, slice_total, whole_ring, spans) = (&layout.slices, layout.slice_total, layout.whole_ring, &layout.spans);
    // What is purged or restored goes as one, whatever it was asked for.
    let (purged, restored) = (data.scene == Scene::Purged, data.scene == Scene::Restored);
    // What stays, the largest first. In high contrast an outline: only the slice is filled.
    let part = |span: (f32, f32), colour: Color32| {
        if !p.high_contrast {
            sector(painter, c, inner, outer, span, colour);
        } else if span.1 > span.0 {
            painter.add(epaint::Shape::line(outline(c, inner, outer, span.0, span.1), Stroke::new(1.0, colour)));
        }
    };
    for (n, span) in part_spans(&layout).enumerate() {
        if !unread(data, n) {
            let tone = data.tones.get(n).copied().unwrap_or(n);
            part(span, p.segments[tone % p.segments.len()]);
        } else if !p.high_contrast {
            sector(painter, c, inner, outer, span, p.track);
        } else if span.1 > span.0 {
            // A narrow hollow track, told from a part's outline by its shape.
            let thin = (outer - inner) / 4.0;
            painter.add(epaint::Shape::line(outline(c, inner + thin, outer - thin, span.0, span.1), Stroke::new(1.0, p.text)));
        }
    }

    if data.lit && whole_ring {
        quarantine_alone(painter, &p, c, plate, data, &layout, t);
    } else if let Some(span) = held_arc(data, slice_total, spans.first().filter(|_| !whole_ring).map_or(0.0, |s| s.1), t) {
        if data.lit {
            lit_arc(painter, &p, c, plate, span);
        } else {
            sector(painter, c, held_inner, held_outer, span, p.amber_fill);
        }
    }

    // The slice.
    let slice_spans: Vec<((f32, f32), bool)> = if data.lit && whole_ring {
        // Drawn above, in the inner ring.
        vec![]
    } else if whole_ring {
        spans.iter().zip(slices).map(|(s, x)| (*s, (x.delete || purged) && !restored)).collect()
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
                let count = (0..data.parts.len()).filter(|&i| !unread(data, i)).count();
                let tone = match whole_ring {
                    true => n,
                    false if count % p.segments.len() == 0 => 3,
                    false => count,
                };
                let as_part = p.segments[tone % p.segments.len()];
                let radii = (mix(held_from, inner, t), mix(held_to, outer, t));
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
    let figure = pos2(c.x - galley.size().x / 2.0, c.y - galley.size().y * 0.75);
    match words(painter, side, data.large, galley.size().y, &data.under, p.text_2) {
        Words::Line(under) => {
            painter.galley(figure, galley, p.text);
            painter.text(c + vec2(0.0, side * 0.045), Align2::CENTER_CENTER, under, under_font(side, data.large), p.text_2);
        }
        // Two lines: the figure and the words are centred together.
        Words::Lines(under) => {
            let top = c.y - (galley.size().y + under.size().y) / 2.0;
            let below = top + galley.size().y;
            painter.galley(pos2(figure.x, top), galley, p.text);
            painter.galley(pos2(c.x, below), under, p.text_2);
        }
    }
    response
}

/// What [`choose`] is told about a ring besides what it draws.
#[derive(Clone, Copy, Debug, Default)]
pub struct Choices<'a> {
    /// The accessible name of each part, by its place in the caller's list. A part without one
    /// (a "rest" after the named ones) cannot be chosen.
    pub names: &'a [String],
    /// The accessible name of the held arc.
    pub held_name: Option<&'a str>,
    /// The part to outline as if the pointer were on it: the one whose row is under the pointer.
    pub marked: Option<usize>,
}

/// What [`choose`] found. Parts are places in the caller's list.
pub struct Chosen {
    /// The image's.
    pub response: egui::Response,
    pub hovered: Option<usize>,
    pub focused: Option<usize>,
    pub clicked: Option<usize>,
    /// The click was the keyboard's or assistive technology's, not the pointer's.
    pub keyboard: bool,
}

/// The id of the node of the part at `place` of the ring `id`.
pub fn part_id(id: Id, place: usize) -> Id {
    id.with(("wdc-kit-ring-part", place))
}

/// The words under the ring's figure, as they are written in the core.
enum Words<'a> {
    /// On one line, cut with an ellipsis where no two lines hold them.
    Line(Cow<'a, str>),
    /// Wrapped onto two lines, still one text.
    Lines(std::sync::Arc<egui::Galley>),
}

/// The air kept between a line of words and the core's outline, on each side.
const WORDS_AIR: f32 = 2.0;

/// One line where they fit the disc of the core at their least size, else two where each word and
/// each line does. A line stands off the centre, so what it may take is the disc's chord at the
/// height where it is painted, not its diameter. `figure` is the height of what stands above.
fn words<'a>(painter: &egui::Painter, side: f32, large: bool, figure: f32, under: &'a str, colour: Color32) -> Words<'a> {
    let font = under_font(side, large);
    let core = radii(side).core;
    let width = |text: &str| painter.layout_no_wrap(text.to_string(), font.clone(), colour).size().x;
    let chord = |y: f32| (2.0 * ((core * core - y * y).max(0.0).sqrt() - WORDS_AIR)).max(0.0);
    let row = painter.layout_no_wrap(under.to_string(), font.clone(), colour).size().y;
    // One line's middle stands this far under the centre.
    let one = chord(side * 0.045 + row / 2.0);
    if width(under) <= one {
        return Words::Line(Cow::Borrowed(under));
    }
    // Two lines are centred with the figure: the lower one ends this far under the centre.
    for room in [core * 1.8, chord((figure + 2.0 * row) / 2.0)] {
        if !under.split_whitespace().all(|word| width(word) <= room) {
            continue;
        }
        let mut job = egui::text::LayoutJob::simple(under.to_string(), font.clone(), colour, room);
        job.halign = egui::Align::Center;
        let galley = painter.layout_job(job);
        if galley.rows.len() != 2 {
            continue;
        }
        let top = (figure - galley.size().y) / 2.0;
        let fits = galley.rows.iter().all(|r| {
            let far = (top + r.rect().top()).abs().max((top + r.rect().bottom()).abs());
            width(r.text().trim_end()) <= chord(far)
        });
        if fits {
            return Words::Lines(galley);
        }
    }
    // A small ring that two lines do not fit either: the words stay whole where the disc's
    // diameter holds them, with less air, before any is cut.
    if width(under) <= 2.0 * core {
        return Words::Line(Cow::Borrowed(under));
    }
    let mut kept = under.chars().count();
    loop {
        kept = kept.saturating_sub(1);
        let cut = format!("{}\u{2026}", under.chars().take(kept).collect::<String>().trim_end());
        if kept == 0 || width(&cut) <= one.min(core * 1.8) {
            return Words::Line(Cow::Owned(cut));
        }
    }
}

fn under_font(side: f32, large: bool) -> FontId {
    FontId::new((side * 0.038).max(if large { 14.0 } else { 11.0 }), Weight::Regular.family())
}

/// [`ring`] with each part a thing of its own: a button with its name, chosen by pointer (by its
/// radius and angle), keyboard or assistive technology. The ring is one Tab stop, at `current`;
/// the arrows go round its parts while one of them has the focus. `current` follows the focus and
/// is kept on a part that is there. A part that is leaving, or unread, cannot be chosen. `id` keeps
/// two rings apart. The slice is not chosen here.
pub fn choose(ui: &mut Ui, id: Id, side: f32, data: &Ring, t: f32, choices: Choices<'_>, current: &mut usize) -> Chosen {
    let p = Palette::of(ui);
    // The places drawn that can be outlined, with their angles, in the caller's order.
    let layout = layout(data);
    let mut here: Vec<(usize, (f32, f32))> = part_spans(&layout)
        .enumerate()
        .filter(|&(n, _)| !unread(data, n))
        .filter_map(|(n, span)| {
            let place = if data.places.is_empty() { Some(n) } else { data.places.get(n).copied().flatten() };
            place.map(|place| (place, span))
        })
        .collect();
    here.sort_by_key(|&(place, _)| place);
    let named: Vec<(usize, (f32, f32))> = here.iter().copied().filter(|&(place, _)| place < choices.names.len()).collect();
    let nearest = |to: usize| named.iter().map(|&(place, _)| place).min_by_key(|place| place.abs_diff(to));
    if let Some(place) = nearest(*current) {
        *current = place;
    }

    // Focus on a part that is no longer there goes to the nearest one.
    let memory_id = id.with("wdc-kit-ring-focus");
    if let Some(was) = ui.data(|d| d.get_temp::<usize>(memory_id)) {
        if ui.memory(|m| m.focused()) == Some(part_id(id, was)) && !named.iter().any(|&(place, _)| place == was) {
            if let Some(place) = nearest(was) {
                ui.memory_mut(|m| m.request_focus(part_id(id, place)));
            }
        }
    }
    let focus = ui.memory(|m| m.focused());
    let mut focused = named.iter().position(|&(place, _)| Some(part_id(id, place)) == focus);
    if let Some(at) = focused {
        let (forward, back) = ui.input_mut(|i| {
            let mut count = |key| i.count_and_consume_key(egui::Modifiers::NONE, key);
            (count(egui::Key::ArrowRight) + count(egui::Key::ArrowDown), count(egui::Key::ArrowLeft) + count(egui::Key::ArrowUp))
        });
        if forward + back > 0 {
            let n = named.len();
            let to = (at + forward % n + n - back % n) % n;
            focused = Some(to);
            ui.memory_mut(|m| {
                m.request_focus(part_id(id, named[to].0));
                // egui would take the arrow as its own move too.
                m.move_focus(egui::FocusDirection::None);
            });
        }
    }
    let focused = focused.map(|at| named[at].0);
    if let Some(place) = focused {
        *current = place;
        ui.data_mut(|d| d.insert_temp(memory_id, place));
    }

    let response = ring(ui, side, data, t);
    let c = response.rect.center();
    let plate = side / 2.0 / ROOM;
    let Radii { outer, inner, .. } = radii(side);
    let mut chosen = Chosen { response, hovered: None, focused, clicked: None, keyboard: false };

    if let Some(name) = choices.held_name {
        let after = if layout.whole_ring { 0.0 } else { layout.spans[0].1 };
        let span = if data.lit && layout.whole_ring {
            (data.held > 0 || layout.slice_total > 0).then_some((0.0, TAU))
        } else {
            held_arc(data, layout.slice_total, after, t.clamp(0.0, 1.0))
        };
        if let Some((from, to)) = span {
            let (held_inner, held_outer) = held_radii(data, plate);
            let middle = at(c, (held_inner + held_outer) / 2.0, (from + to) / 2.0);
            let node = ui.interact(egui::Rect::from_center_size(middle, vec2(4.0, 4.0)), id.with("wdc-kit-ring-held"), Sense::hover());
            node.widget_info(|| WidgetInfo::labeled(Role::Image, true, name));
        }
    }

    for &(place, span) in &named {
        let middle = at(c, (inner + outer) / 2.0, (span.0 + span.1) / 2.0);
        // Only the current one is a Tab stop.
        let sense = if place == *current { Sense::click() } else { Sense::CLICK };
        let node = ui.interact(egui::Rect::from_center_size(middle, vec2(2.0, 2.0)), part_id(id, place), sense);
        node.widget_info(|| WidgetInfo::labeled(Role::Button, true, &choices.names[place]));
        if node.has_focus() {
            let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(node.id, filter));
        }
        if node.clicked() {
            (chosen.clicked, chosen.keyboard) = (Some(place), !node.clicked_by(egui::PointerButton::Primary));
        }
    }

    // The pointer is on a part by its radius and angle, not by a box.
    if !named.is_empty() {
        let hit = ui.interact(chosen.response.rect, id.with("wdc-kit-ring-hit"), Sense::CLICK);
        chosen.hovered = hit.hover_pos().or(hit.interact_pointer_pos()).and_then(|pointer| {
            let v = pointer - c;
            let angle = v.x.atan2(-v.y).rem_euclid(TAU);
            let on = named.iter().find(|(_, s)| (s.0..=s.1).contains(&angle));
            on.filter(|_| (inner..=outer).contains(&v.length())).map(|&(place, _)| place)
        });
        if let Some(place) = chosen.hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if hit.clicked() {
                (chosen.clicked, chosen.keyboard) = (Some(place), false);
            }
        }
    }

    // In high contrast what stays is already outlined in the text colour: the mark is heavier.
    let heavy = if p.high_contrast { 3.5 } else { 2.0 };
    for (place, colour, halo) in [(choices.marked.or(chosen.hovered), p.text, false), (chosen.focused, p.focus, true)] {
        if let Some(&(_, span)) = here.iter().find(|&&(at, _)| Some(at) == place) {
            let around = outline(c, inner, outer, span.0, span.1);
            if halo {
                // The focus colour may be a part's own: the window's colour sets it apart.
                ui.painter().add(epaint::Shape::line(around.clone(), Stroke::new(heavy + 3.0, p.bg)));
            }
            ui.painter().add(epaint::Shape::line(around, Stroke::new(heavy, colour)));
        }
    }
    chosen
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
        assert!(end == Drawn { parts: vec![70], tones: vec![0], keys: vec![Key::Part(3)], places: vec![Some(0)], moving: false }, "{end:?}");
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

#[cfg(test)]
mod choose_tests {
    use egui::{Event, Key as Press, Modifiers, PointerButton, Rect};

    use super::super::motion::tests::{context, frame};
    use super::*;
    use crate::platform::{Settings, SystemColors};

    const SIDE: f32 = 300.0;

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

    fn ring_of(parts: &[u64]) -> Ring {
        Ring { parts: parts.to_vec(), centre: "1".into(), under: "u".into(), name: "n".into(), ..Default::default() }
    }

    fn named(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("part {i}")).collect()
    }

    fn key(key: Press) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
    }

    fn click(at: Pos2) -> Vec<Event> {
        let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        vec![Event::PointerMoved(at), button(true), button(false)]
    }

    /// A ring between two buttons, and what it said in the last frame.
    struct Stage {
        ctx: egui::Context,
        data: Ring,
        t: f32,
        names: Vec<String>,
        current: usize,
        marked: Option<usize>,
        held_name: Option<String>,
        contrast: bool,
    }

    #[derive(Default)]
    struct Said {
        hovered: Option<usize>,
        focused: Option<usize>,
        clicked: Option<usize>,
        keyboard: bool,
        centre: Pos2,
        shapes: Vec<egui::Shape>,
        delay: Duration,
        /// The arrow to the right was still there after the ring.
        arrow_left: bool,
    }

    impl Stage {
        fn new(data: Ring, names: usize) -> Stage {
            Stage { ctx: context(), data, t: 0.0, names: named(names), current: 0, marked: None, held_name: None, contrast: false }
        }

        fn run(&mut self, events: Vec<Event>) -> Said {
            let ctx = self.ctx.clone();
            let mut said = Said::default();
            let contrast = self.contrast.then(system);
            let (shapes, delay) = frame(&ctx, 1.0, events, |ui| {
                crate::ui::kit::apply(ui, Settings { animations: false, contrast, software: false });
                let _ = ui.button("before");
                let choices = Choices { names: &self.names, held_name: self.held_name.as_deref(), marked: self.marked };
                let chosen = choose(ui, Id::unique("ring"), SIDE, &self.data, self.t, choices, &mut self.current);
                said.arrow_left = ui.input(|i| i.key_pressed(Press::ArrowRight));
                let _ = ui.button("after");
                said.hovered = chosen.hovered;
                said.focused = chosen.focused;
                said.clicked = chosen.clicked;
                said.keyboard = chosen.keyboard;
                said.centre = chosen.response.rect.center();
            });
            (said.shapes, said.delay) = (shapes, delay);
            said
        }

        fn focused_part(&self) -> Option<usize> {
            let focus = self.ctx.memory(|m| m.focused());
            (0..64).find(|&i| Some(part_id(Id::unique("ring"), i)) == focus)
        }

        /// Tab until the focus is in the ring.
        fn enter(&mut self) {
            self.run(vec![]);
            for _ in 0..3 {
                self.run(vec![key(Press::Tab)]);
                if self.focused_part().is_some() {
                    self.run(vec![]);
                    return;
                }
            }
            panic!("Tab did not reach the ring");
        }
    }

    /// The angle and distance of a point from the centre.
    fn polar(c: Pos2, p: Pos2) -> (f32, f32) {
        let v = p - c;
        (v.x.atan2(-v.y).rem_euclid(TAU), v.length())
    }

    /// The middle of each filled part of the outer ring as painted, in the order painted.
    fn middles(said: &Said, colours: &[Color32]) -> Vec<Pos2> {
        let r = radii(SIDE);
        said.shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Mesh(m) if colours.iter().any(|&c| m.vertices.iter().all(|v| v.color == c)) => Some(m),
                _ => None,
            })
            .filter(|m| m.vertices.iter().all(|v| (r.inner - 0.5..=r.outer + 0.5).contains(&polar(said.centre, v.pos).1)))
            .map(|m| {
                // The vertices are pairs, outer then inner, from the start to the end.
                let angle = |v: &epaint::Vertex| polar(said.centre, v.pos).0;
                let (from, to) = (angle(&m.vertices[1]), angle(&m.vertices[m.vertices.len() - 1]));
                at(said.centre, (r.inner + r.outer) / 2.0, (from + to) / 2.0)
            })
            .collect()
    }

    fn colours() -> Vec<Color32> {
        let p = Palette::dark();
        let mut all = p.segments.to_vec();
        all.push(p.track);
        all
    }

    /// The closed outlines of this colour and width.
    fn outlines(said: &Said, colour: Color32, width: f32) -> Vec<&epaint::PathShape> {
        said.shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Path(p) if p.stroke.width == width && p.stroke.color == epaint::ColorMode::Solid(colour) => Some(p),
                _ => None,
            })
            .collect()
    }

    /// The node of a part, and where it is.
    fn node(stage: &Stage, place: usize) -> Option<Pos2> {
        stage.ctx.read_response(part_id(Id::unique("ring"), place)).map(|r| r.rect.center())
    }

    #[test]
    fn tab_reaches_the_ring_once_and_at_the_current_part() {
        for current in [0, 2] {
            let mut stage = Stage::new(ring_of(&[40, 30, 20]), 3);
            stage.current = current;
            stage.run(vec![]);
            let mut seen = Vec::new();
            for _ in 0..3 {
                stage.run(vec![key(Press::Tab)]);
                stage.run(vec![]);
                seen.push(stage.focused_part());
            }
            assert_eq!(seen, [None, Some(current), None], "before, the ring, after");
        }
    }

    #[test]
    fn arrows_go_round_both_ways_even_in_frames_that_follow_each_other() {
        let mut stage = Stage::new(ring_of(&[25, 25, 25, 25]), 4);
        stage.enter();
        // No idle frame between these two.
        stage.run(vec![key(Press::ArrowRight)]);
        stage.run(vec![key(Press::ArrowRight)]);
        assert_eq!(stage.focused_part(), Some(2));
        assert_eq!(stage.run(vec![]).focused, Some(2));
        assert_eq!(stage.current, 2);
        for (press, place) in [(Press::ArrowDown, 3), (Press::ArrowRight, 0), (Press::ArrowLeft, 3), (Press::ArrowUp, 2)] {
            let said = stage.run(vec![key(press)]);
            assert_eq!((said.focused, stage.focused_part()), (Some(place), Some(place)), "{press:?}");
        }
        stage.run(vec![key(Press::ArrowRight), key(Press::ArrowRight), key(Press::ArrowRight)]);
        assert_eq!(stage.focused_part(), Some(1), "three presses in one frame are three parts");
        stage.run(vec![]);
        assert!(!stage.run(vec![key(Press::ArrowRight)]).arrow_left, "consumed");
        stage.run(vec![]);
        // Tab leaves, and Escape lets go: neither is the ring's.
        stage.run(vec![key(Press::Tab)]);
        stage.run(vec![]);
        assert_eq!(stage.focused_part(), None);
        assert!(stage.run(vec![key(Press::ArrowRight)]).arrow_left, "not the ring's without the focus");
        let mut stage = Stage::new(ring_of(&[50, 50]), 2);
        stage.enter();
        stage.run(vec![key(Press::Escape)]);
        assert_eq!(stage.ctx.memory(|m| m.focused()), None);
    }

    #[test]
    fn enter_space_and_assistive_technology_click_and_say_it_was_not_the_pointer() {
        let mut stage = Stage::new(ring_of(&[40, 30, 20]), 3);
        stage.enter();
        stage.run(vec![key(Press::ArrowRight)]);
        stage.run(vec![]);
        for press in [Press::Enter, Press::Space] {
            let said = stage.run(vec![key(press)]);
            assert_eq!((said.clicked, said.keyboard), (Some(1), true), "{press:?}");
            stage.run(vec![]);
        }
        // Assistive technology, on a part that is not the current one.
        let target = part_id(Id::unique("ring"), 2).accesskit_id();
        let request = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: target, data: None };
        let said = stage.run(vec![Event::AccessKitActionRequest(request)]);
        assert_eq!((said.clicked, said.keyboard), (Some(2), true));
    }

    #[test]
    fn a_click_at_the_middle_of_each_painted_part_picks_it_and_none_in_the_core_or_outside() {
        let moved = Slice { bytes: 30, delete: false };
        let mut unread_ring = ring_of(&[30, 20, 25]);
        unread_ring.keys = vec![Key::Part(1), Key::Part(2), Key::Unread];
        unread_ring.slices = vec![moved];
        let mut cases = vec![(ring_of(&[40, 30, 20]), 0.0, 3)];
        for t in [0.0, 0.5, 1.0] {
            for scene in [Scene::Asked, Scene::Done, Scene::Purged, Scene::Restored] {
                cases.push((Ring { slices: vec![moved], held: 10, scene, ..ring_of(&[40, 30, 20]) }, t, 3));
            }
            cases.push((unread_ring.clone(), t, 2));
        }
        for (data, t, choosable) in cases {
            let scene = data.scene;
            let mut stage = Stage::new(data, 3);
            stage.t = t;
            let first = stage.run(vec![]);
            let mut points = middles(&first, &Palette::dark().segments);
            // The restored piece in its part's colour is no part.
            points.truncate(choosable);
            assert_eq!(points.len(), choosable, "{scene:?} {t}");
            for (place, &point) in points.iter().enumerate() {
                let said = stage.run(click(point));
                assert_eq!((said.clicked, said.keyboard, said.hovered), (Some(place), false, Some(place)), "{scene:?} {t}");
                let on = node(&stage, place).expect("a node");
                assert!(on.distance(point) < 1.0, "{scene:?} {t}: the node is on its part, {on:?} {point:?}");
            }
            let r = radii(SIDE);
            let c = first.centre;
            for r in [0.0, r.core, r.held_outer - 2.0, r.outer + 4.0] {
                for point in &points {
                    let angle = polar(c, *point).0;
                    let said = stage.run(click(at(c, r, angle)));
                    assert_eq!((said.clicked, said.hovered), (None, None), "{scene:?} {t} at {r}");
                }
            }
        }
    }

    #[test]
    fn halfway_through_a_change_each_painted_part_gives_its_place_or_nothing() {
        let ctx = context();
        let list = |values: &[(u64, u64)]| values.iter().map(|&(k, v)| (Key::Part(k), v)).collect::<Vec<_>>();
        let (before, after) = (list(&[(1, 40), (2, 30), (3, 20)]), list(&[(1, 40), (4, 30), (3, 20)]));
        let names = named(3);
        let mut current = 0;
        let mut run = |time: f64, list: &[(Key, u64)], events: Vec<Event>| {
            let mut said = Said::default();
            let mut drawn = Drawn::default();
            let (shapes, _) = frame(&ctx, time, events, |ui| {
                drawn = parts(ui, Id::unique("parts"), list, true, Pace::Smooth);
                let data = Ring { tones: drawn.tones.clone(), keys: drawn.keys.clone(), places: drawn.places.clone(), ..ring_of(&drawn.parts) };
                let choices = Choices { names: &names, ..Default::default() };
                let chosen = choose(ui, Id::unique("ring"), SIDE, &data, 0.0, choices, &mut current);
                (said.clicked, said.hovered, said.centre) = (chosen.clicked, chosen.hovered, chosen.response.rect.center());
            });
            said.shapes = shapes;
            (said, drawn)
        };
        run(1.0, &before, vec![]);
        run(2.0, &after, vec![]);
        let (said, drawn) = run(2.1, &after, vec![]);
        assert_eq!(drawn.places, [Some(0), None, Some(1), Some(2)], "what left stays after what it followed");
        let points = middles(&said, &colours());
        assert_eq!(points.len(), 4, "{drawn:?}");
        for (point, place) in points.into_iter().zip(drawn.places) {
            let (said, _) = run(2.1, &after, click(point));
            assert_eq!((said.clicked, said.hovered), (place, place));
        }
    }

    #[test]
    fn only_named_parts_that_are_there_and_read_can_be_chosen() {
        // Fewer names than parts: the "rest" after them cannot be chosen. More: no panic.
        let mut stage = Stage::new(ring_of(&[40, 30, 20]), 2);
        let first = stage.run(vec![]);
        let points = middles(&first, &Palette::dark().segments);
        assert_eq!(stage.run(click(points[2])).clicked, None);
        assert!(node(&stage, 2).is_none() && node(&stage, 1).is_some());
        stage.names = named(9);
        stage.current = 40;
        stage.run(vec![]);
        assert_eq!(stage.current, 2, "clamped to the last part");
        assert!(node(&stage, 3).is_none());
        stage.names = vec![];
        stage.run(vec![]);
        let said = stage.run(click(points[0]));
        assert_eq!((said.clicked, node(&stage, 0)), (None, None));

        // Unread is never chosen: not by pointer, not by arrows, wherever it stands.
        let mut data = ring_of(&[40, 30, 20]);
        data.keys = vec![Key::Part(1), Key::Unread, Key::Part(3)];
        data.places = vec![];
        let mut stage = Stage::new(data, 3);
        let first = stage.run(vec![]);
        let points = middles(&first, &colours());
        assert_eq!(points.len(), 3);
        assert!(node(&stage, 1).is_none());
        let said = stage.run(click(points[1]));
        assert_eq!((said.clicked, said.hovered), (None, None));
        stage.marked = Some(1);
        assert!(outlines(&stage.run(vec![]), Palette::dark().text, 2.0).is_empty());
        stage.enter();
        stage.run(vec![key(Press::ArrowRight)]);
        assert_eq!(stage.focused_part(), Some(2));
        stage.run(vec![key(Press::ArrowRight)]);
        assert_eq!(stage.focused_part(), Some(0));
    }

    #[test]
    fn focus_on_a_part_that_left_goes_to_the_nearest_one() {
        let mut stage = Stage::new(ring_of(&[25, 25, 25, 25]), 4);
        stage.enter();
        stage.run(vec![key(Press::ArrowLeft)]);
        stage.run(vec![]);
        assert_eq!(stage.focused_part(), Some(3));
        stage.data = ring_of(&[50, 50]);
        stage.names = named(2);
        stage.run(vec![]);
        let said = stage.run(vec![]);
        assert_eq!((said.focused, stage.current, stage.focused_part()), (Some(1), 1, Some(1)));
        // And the focus that is elsewhere is not taken.
        stage.run(vec![key(Press::Tab)]);
        stage.run(vec![]);
        stage.data = ring_of(&[100]);
        stage.names = named(1);
        stage.run(vec![]);
        stage.run(vec![]);
        assert_eq!((stage.focused_part(), stage.current), (None, 0));
    }

    #[test]
    fn two_rings_are_apart() {
        let ctx = context();
        let data = ring_of(&[40, 30, 20]);
        let names = named(3);
        let mut current = [0, 0];
        let mut run = |events: Vec<Event>| {
            frame(&ctx, 1.0, events, |ui| {
                ui.horizontal(|ui| {
                    for (n, current) in current.iter_mut().enumerate() {
                        choose(ui, Id::unique(n), 180.0, &data, 0.0, Choices { names: &names, ..Default::default() }, current);
                    }
                });
            });
        };
        run(vec![]);
        for press in [Press::Tab, Press::Tab] {
            run(vec![key(press)]);
            run(vec![]);
        }
        assert_eq!(ctx.memory(|m| m.focused()), Some(part_id(Id::unique(1usize), 0)));
        run(vec![key(Press::ArrowRight)]);
        assert_eq!(current, [0, 1]);
    }

    #[test]
    fn the_marked_the_hovered_and_the_focused_part_are_outlined() {
        for contrast in [false, true] {
            let p = if contrast { Palette::high_contrast(&system()) } else { Palette::dark() };
            let heavy = if contrast { 3.5 } else { 2.0 };
            let mut stage = Stage::new(ring_of(&[40, 30, 20]), 3);
            stage.contrast = contrast;
            let still = stage.run(vec![]);
            assert!(outlines(&still, p.text, heavy).is_empty() && outlines(&still, p.focus, heavy).is_empty(), "{contrast}");
            stage.marked = Some(2);
            let marked = stage.run(vec![]);
            let around = outlines(&marked, p.text, heavy);
            assert_eq!(around.len(), 1, "{contrast}");
            let on = node(&stage, 2).unwrap();
            assert!(Rect::from_points(&around[0].points).contains(on), "{contrast}");
            stage.marked = None;
            let point = node(&stage, 1).unwrap();
            stage.run(vec![Event::PointerMoved(point)]);
            let hovered = stage.run(vec![]);
            assert_eq!(hovered.hovered, Some(1));
            assert!(Rect::from_points(&outlines(&hovered, p.text, heavy)[0].points).contains(point), "{contrast}");
            stage.run(vec![Event::PointerGone]);
            stage.enter();
            let focused = stage.run(vec![]);
            assert_eq!(outlines(&focused, p.focus, heavy).len(), 1, "{contrast}");
            assert_eq!(outlines(&focused, p.bg, heavy + 3.0).len(), 1, "{contrast}: set apart from a part of its colour");
        }
    }

    #[test]
    fn standing_still_asks_for_no_frame() {
        let mut stage = Stage::new(Ring { held: 10, lit: true, ..ring_of(&[40, 30]) }, 2);
        stage.held_name = Some("held".into());
        stage.enter();
        for _ in 0..3 {
            stage.run(vec![]);
        }
        assert_eq!(stage.run(vec![]).delay, Duration::MAX);
    }

    #[test]
    fn a_long_under_is_cut_to_the_core_and_a_short_one_is_not() {
        let texts = |said: &Said| {
            said.shapes
                .iter()
                .filter_map(|s| match s {
                    egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.galley.size().x)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let long = "a folder with a very long name indeed, longer than any core";
        let mut stage = Stage::new(Ring { under: long.into(), ..ring_of(&[1]) }, 1);
        let shown = texts(&stage.run(vec![]));
        let (cut, width) = shown.iter().find(|t| t.0.ends_with('\u{2026}')).expect("an ellipsis");
        assert!(long.starts_with(cut.trim_end_matches('\u{2026}')) && cut.chars().count() > 8, "{cut}");
        assert!(*width <= radii(SIDE).core * 1.8, "{width}");
        let mut stage = Stage::new(Ring { under: "moved".into(), ..ring_of(&[1]) }, 1);
        assert!(texts(&stage.run(vec![])).iter().any(|t| t.0 == "moved"));
    }

    #[test]
    fn what_is_held_has_a_node_of_its_own_on_its_arc() {
        for data in [
            Ring { held: 30, ..ring_of(&[60, 30]) },
            Ring { held: 30, lit: true, ..ring_of(&[60, 30]) },
            Ring { held: 30, lit: true, ..ring_of(&[]) },
        ] {
            let ctx = context();
            ctx.enable_accesskit();
            let names = named(2);
            let mut centre = Pos2::ZERO;
            let mut update = None;
            for _ in 0..2 {
                let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let choices = Choices { names: &names, held_name: Some("in quarantine"), marked: None };
                    centre = choose(ui, Id::unique("ring"), SIDE, &data, 0.0, choices, &mut 0).response.rect.center();
                });
                update = out.platform_output.accesskit_update.clone();
                out.drop_without_applying_deltas();
            }
            let id = Id::unique("ring").with("wdc-kit-ring-held");
            let nodes = update.expect("accesskit").nodes;
            let held = &nodes.iter().find(|n| n.0 == id.accesskit_id()).expect("the node").1;
            assert_eq!((held.role(), held.label()), (Role::Image, Some("in quarantine")));
            let (angle, r) = polar(centre, ctx.read_response(id).unwrap().rect.center());
            let ring = radii(SIDE);
            assert!(r > ring.held_inner - 1.0 && r < ring.held_outer + 1.0, "{r}");
            // With parts it is a third of a turn from the top (30 of 90): its middle is half of that.
            let middle = if data.parts.is_empty() { TAU / 2.0 } else { TAU / 6.0 };
            assert!((angle - middle).abs() < 0.1, "{angle}");
        }
    }

    fn shown(contrast: bool, data: &Ring, t: f32) -> Vec<egui::Shape> {
        let ctx = context();
        let contrast = contrast.then(system);
        frame(&ctx, 1.0, vec![], |ui| {
            crate::ui::kit::apply(ui, Settings { animations: false, contrast, software: false });
            ring(ui, SIDE, data, t);
        })
        .0
    }

    /// The words under every ring that has some, in both languages, in the ring's column of 276
    /// points: one text, on one line or two, clear of the arc.
    #[test]
    fn the_words_of_every_ring_stand_in_the_core_on_one_line_or_two() {
        use wdc_core::i18n::{Lang, Msg};
        const AT_276: f32 = 260.0;
        let messages = [
            Msg::AppPlanRingUnder,
            Msg::AppPlanRingScanned,
            Msg::AppRingChanges,
            Msg::AppRingLeaves,
            Msg::AppRingFreed,
            Msg::AppRingDeleted,
            Msg::AppRingToDelete,
            Msg::AppHeldRingUnder,
            Msg::AppConfirmRingUnder,
            Msg::AppSpaceReadWord,
            Msg::AppSpaceInFolder,
            Msg::AppSpaceFreeOn,
            Msg::AppResultFreeOn,
        ];
        let r = radii(AT_276);
        let mut two = Vec::new();
        for lang in [Lang::En, Lang::PtBr] {
            for msg in messages {
                let under = lang.fmt(msg, &[("volume", "C:")]);
                let data = Ring { centre: "999.9 GB".into(), under: under.clone(), large: true, ..ring_of(&[1]) };
                let ctx = context();
                let shapes = frame(&ctx, 1.0, vec![], |ui| {
                    ring(ui, AT_276, &data, 0.0);
                })
                .0;
                let core = shapes.iter().find_map(|s| match s {
                    egui::Shape::Circle(c) => Some(c.center),
                    _ => None,
                });
                let c = core.expect("the core");
                let text = |wanted: &str| {
                    let found = shapes.iter().find_map(|s| match s {
                        egui::Shape::Text(t) if t.galley.job.text == wanted => Some((t.galley.clone(), t.galley.rect.translate(t.pos.to_vec2()), t.visual_bounding_rect())),
                        _ => None,
                    });
                    found.unwrap_or_else(|| panic!("{wanted:?} is not one text"))
                };
                let (words, block, ink) = text(&under);
                let (_, figure, figure_ink) = text(&data.centre);
                assert!(!words.elided && ink.width() <= 2.0 * r.core, "{under:?}: {ink:?}");
                for rect in [ink, figure_ink] {
                    for corner in [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()] {
                        assert!(corner.distance(c) < r.held_inner, "{under:?}: {rect:?} reaches {}", corner.distance(c));
                    }
                }
                if words.rows.len() == 1 {
                    assert!((block.center().y - (c.y + AT_276 * 0.045)).abs() < 1.0, "{under:?}: moved, {block:?}");
                } else {
                    assert_eq!(words.rows.len(), 2, "{under:?}");
                    let both = figure.union(block);
                    assert!((both.center().y - c.y).abs() < 1.0 && figure.bottom() <= block.top() + 1.0, "{under:?}: {both:?} at {c:?}");
                    two.push(under);
                }
            }
        }
        assert!(two.iter().any(|t| t == "podem ser liberados"), "{two:?}");
    }

    fn lit(parts: &[u64], slices: &[Slice], held: u64, scene: Scene) -> Ring {
        Ring { lit: true, held, slices: slices.to_vec(), scene, ..ring_of(parts) }
    }

    fn amber(shapes: &[egui::Shape], colour: Color32) -> Vec<(f32, f32, usize)> {
        let centre = shapes.iter().find_map(|s| match s {
            egui::Shape::Circle(c) => Some(c.center),
            _ => None,
        });
        let centre = centre.expect("the core");
        shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Mesh(m) if m.vertices.iter().all(|v| v.color == colour) => {
                    let all = m.vertices.iter().map(|v| (v.pos - centre).length());
                    let (low, high) = all.fold((f32::MAX, 0.0_f32), |(l, h), r| (l.min(r), h.max(r)));
                    Some((low, high, m.vertices.len()))
                }
                _ => None,
            })
            .collect()
    }

    fn dashes(shapes: &[egui::Shape]) -> usize {
        shapes.iter().filter(|s| matches!(s, egui::Shape::LineSegment { .. })).count()
    }

    #[test]
    fn lit_without_parts_is_a_whole_thicker_glowing_ring_and_nothing_held_is_no_arc() {
        let r = radii(SIDE);
        for contrast in [false, true] {
            let p = if contrast { Palette::high_contrast(&system()) } else { Palette::dark() };
            let shapes = shown(contrast, &lit(&[], &[], 5, Scene::Asked), 0.0);
            let arcs = amber(&shapes, p.amber_fill);
            assert_eq!(arcs.len(), 1, "{contrast}");
            let (low, high, _) = arcs[0];
            assert!(low < r.held_inner - 1.0 && high > r.held_outer + 1.0 && high < r.inner, "{low} {high}");
            // A whole turn: the mesh is as long as the circle.
            let steps = arc(Pos2::ZERO, high, 0.0, TAU).len();
            assert_eq!(arcs[0].2, 2 * steps, "{contrast}: whole");
            assert_eq!(dashes(&shapes), 0);
            let none = shown(contrast, &lit(&[], &[], 0, Scene::Asked), 0.0);
            assert!(amber(&none, p.amber_fill).is_empty(), "{contrast}");
            // In high contrast a second line, by shape; otherwise a glow that fades out.
            let beside = shapes.iter().filter(|s| matches!(s, egui::Shape::Path(l) if l.stroke.width == 1.5 && l.stroke.color == epaint::ColorMode::Solid(p.amber_fill))).count();
            let glows = shapes
                .iter()
                .filter(|s| matches!(s, egui::Shape::Mesh(m) if m.vertices.iter().any(|v| v.color == Color32::TRANSPARENT) && m.vertices.iter().any(|v| v.color == p.amber_fill.gamma_multiply(0.5))))
                .count();
            assert_eq!((beside, glows), if contrast { (1, 0) } else { (0, 2) });
        }
        // Not lit: as before, nothing without parts.
        assert!(amber(&shown(false, &Ring { held: 5, ..ring_of(&[]) }, 0.0), Palette::dark().amber_fill).is_empty());
    }

    #[test]
    fn lit_with_parts_keeps_the_scale_and_has_no_dashes_at_rest() {
        for contrast in [false, true] {
            let p = if contrast { Palette::high_contrast(&system()) } else { Palette::dark() };
            let plain = shown(contrast, &Ring { held: 25, ..ring_of(&[75, 25]) }, 0.0);
            let bright = shown(contrast, &Ring { held: 25, lit: true, ..ring_of(&[75, 25]) }, 0.0);
            assert_eq!(dashes(&bright), 0);
            let held = |shapes: &[egui::Shape]| {
                amber(shapes, p.amber_fill).into_iter().filter(|a| a.1 < radii(SIDE).inner).collect::<Vec<_>>()
            };
            let (a, b) = (held(&plain), held(&bright));
            assert_eq!((a.len(), b.len()), (1, 1), "{contrast}");
            assert!(b[0].1 > a[0].1 + 1.0 && b[0].0 < a[0].0 - 1.0, "thicker: {a:?} {b:?}");
            // What is restored leaves from the lit arc, as thick as it.
            let back = Ring { slices: vec![Slice { bytes: 10, delete: false }], scene: Scene::Restored, held: 25, lit: true, ..ring_of(&[75, 25]) };
            let start = held(&shown(contrast, &back, 0.0));
            assert_eq!(start.len(), 2, "{contrast}");
            assert!(start.iter().all(|x| (x.0 - b[0].0).abs() < 0.1 && (x.1 - b[0].1).abs() < 0.1), "{start:?} {b:?}");
        }
    }

    #[test]
    fn a_lit_ring_without_parts_goes_from_what_was_held_to_what_is_left() {
        const PURGED: Slice = Slice { bytes: 20, delete: true };
        const BACK: Slice = Slice { bytes: 30, delete: false };
        for contrast in [false, true] {
            let rest = |held: u64| shown(contrast, &lit(&[], &[], held, Scene::Asked), 0.0);
            for held in [0, 50] {
                for (scene, slices, before, after) in [
                    (Scene::Purged, &[PURGED][..], held + 20, held),
                    (Scene::Restored, &[BACK], held + 30, held),
                    (Scene::Done, &[PURGED, BACK], held + 50, held + 30),
                    (Scene::Asked, &[PURGED], held + 20, held + 20),
                ] {
                    let at = |t: f32| shown(contrast, &lit(&[], slices, held, scene), t);
                    assert!(at(0.0) == rest(before), "{contrast} {held} {scene:?}: before");
                    assert!(at(1.0) == rest(after), "{contrast} {held} {scene:?}: after");
                    assert_eq!(at(0.5) == at(0.0), before == after, "{contrast} {held} {scene:?}: on the way");
                }
            }
        }
        // On the way the two share the ring by bytes, and what is deleted turns red and hatched.
        let p = Palette::dark();
        let half = shown(false, &lit(&[], &[PURGED], 60, Scene::Purged), 0.5);
        let left = faded(p.red_fill, 0.75).unwrap();
        let (piece, stays) = (amber(&half, left), amber(&half, p.amber_fill));
        assert_eq!((piece.len(), stays.len()), (1, 1));
        assert!(piece[0].1 > stays[0].1 + 20.0, "farther out");
        assert!(dashes(&half) > 0, "hatched");
        // A quarter of the bytes is a quarter of the turn.
        let share = piece[0].2 as f32 / (2 * arc(Pos2::ZERO, piece[0].1, 0.0, TAU).len()) as f32;
        assert!((share - 0.25).abs() < 0.03, "{share}");
    }

    #[test]
    fn unread_is_an_empty_track_that_takes_no_colour_and_stays_at_the_end() {
        let p = Palette::dark();
        let ctx = context();
        let at = |time: f64, list: &[(Key, u64)]| {
            let mut drawn = Drawn::default();
            frame(&ctx, time, vec![], |ui| drawn = parts(ui, Id::unique("parts"), list, true, Pace::Smooth));
            drawn
        };
        at(1.0, &[(Key::Part(1), 10), (Key::Unread, 90)]);
        at(2.0, &[(Key::Part(1), 10), (Key::Part(2), 30), (Key::Unread, 60)]);
        let reading = at(2.1, &[(Key::Part(1), 10), (Key::Part(2), 30), (Key::Unread, 60)]);
        assert_eq!(reading.keys, [Key::Part(1), Key::Part(2), Key::Unread]);
        assert_eq!(reading.tones[..2], [0, 1]);
        // The scan ends, and smaller folders come with its last list.
        at(3.0, &[(Key::Part(1), 10), (Key::Part(2), 30), (Key::Part(3), 5), (Key::Rest, 4)]);
        let ending = at(3.1, &[(Key::Part(1), 10), (Key::Part(2), 30), (Key::Part(3), 5), (Key::Rest, 4)]);
        assert_eq!(ending.keys.last(), Some(&Key::Unread), "{ending:?}");
        assert_eq!((ending.places.last(), ending.tones[..4].to_vec()), (Some(&None), vec![0, 1, 2, 3]));
        // Unread anywhere takes no colour from the ones after it.
        at(5.0, &[(Key::Unread, 1), (Key::Part(9), 1)]);
        let mixed = at(6.0, &[(Key::Unread, 1), (Key::Part(9), 1)]);
        assert_eq!(mixed.tones[mixed.keys.iter().position(|&k| k == Key::Part(9)).unwrap()], 0);

        // Drawn as the track, also while it leaves; in high contrast a narrower outline.
        let data = Ring { keys: ending.keys.clone(), tones: ending.tones.clone(), ..ring_of(&ending.parts) };
        let r = radii(SIDE);
        let outer = |shapes: &[egui::Shape], colour: Color32| amber(shapes, colour).iter().filter(|a| a.1 > r.outer - 0.5 && a.0 > r.inner - 0.5).count();
        let shapes = shown(false, &data, 0.0);
        assert_eq!(outer(&shapes, p.track), 1);
        assert_eq!(p.segments.iter().map(|&c| outer(&shapes, c)).sum::<usize>(), 4);
        let hc = Palette::high_contrast(&system());
        let shapes = shown(true, &data, 0.0);
        let centre = shapes.iter().find_map(|s| match s {
            egui::Shape::Circle(c) => Some(c.center),
            _ => None,
        });
        let centre = centre.expect("the core");
        let outlines: Vec<f32> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Path(l) if l.stroke.color == epaint::ColorMode::Solid(hc.text) => Some(l.points.iter().map(|&q| (q - centre).length()).fold(0.0, f32::max)),
                _ => None,
            })
            .collect();
        assert_eq!(outlines.iter().filter(|&&far| (far - r.outer).abs() < 0.5).count(), 4, "{outlines:?}");
        assert_eq!(outlines.iter().filter(|&&far| far < r.outer - 3.0 && far > r.inner).count(), 1, "{outlines:?}");
    }

    #[test]
    fn a_restored_piece_takes_the_colour_of_the_next_part_not_counting_the_unread() {
        let p = Palette::dark();
        let mut data = Ring { slices: vec![Slice { bytes: 30, delete: false }], scene: Scene::Restored, ..ring_of(&[100, 50, 20]) };
        data.keys = vec![Key::Part(1), Key::Part(2), Key::Unread];
        let shapes = shown(false, &data, 1.0);
        assert_eq!((amber(&shapes, p.segments[2]).len(), amber(&shapes, p.segments[3]).len()), (1, 0));
    }
}
