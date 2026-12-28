//! The drawings of the navigation's tips. Each explains its screen and plays once: `t` goes from
//! 0 to 1, on a plate of 132 x 84 points. Only shapes egui paints, in the palette's roles; in high
//! contrast every shape is whole or absent, so that only Windows' colours are on screen.

use eframe::egui::{self, epaint, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};
use wdc_core::i18n::{Lang, Msg};

use super::kit::fonts::Weight;
use super::kit::Palette;

/// The size of the plate, in points.
pub(super) const PLATE: egui::Vec2 = vec2(132.0, 84.0);

/// How far `t` is from `from` to `to`, from 0 to 1.
fn ph(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

fn out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}

fn in_out(x: f32) -> f32 {
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

/// Past its end and back.
fn pop(x: f32) -> f32 {
    if x <= 0.0 {
        0.0
    } else if x >= 1.0 {
        1.0
    } else {
        1.0 + 2.7 * (x - 1.0).powi(3) + 1.7 * (x - 1.0).powi(2)
    }
}

fn mix(a: f32, b: f32, x: f32) -> f32 {
    a + (b - a) * x
}

type Point = [f32; 2];

/// The points of a line drawn up to the share `u` of its length.
fn trace(points: &[Point], u: f32) -> Vec<Point> {
    let lengths: Vec<f32> = points.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).collect();
    let mut left = lengths.iter().sum::<f32>() * u;
    let mut drawn = vec![points[0]];
    for (n, length) in lengths.iter().enumerate() {
        if left <= 0.0 {
            break;
        }
        let f = (left / length).min(1.0);
        drawn.push([mix(points[n][0], points[n + 1][0], f), mix(points[n][1], points[n + 1][1], f)]);
        left -= length;
    }
    drawn
}

/// The points of a quadratic curve from `a` to `b` bent towards `c`.
fn curve(a: Point, c: Point, b: Point) -> [Point; 17] {
    std::array::from_fn(|i| {
        let u = i as f32 / 16.0;
        let v = 1.0 - u;
        std::array::from_fn(|k| v * v * a[k] + 2.0 * v * u * c[k] + u * u * b[k])
    })
}

/// What a drawing paints with: the plate's place, its painter and whether only whole shapes may
/// be painted.
struct Pen<'a> {
    painter: &'a Painter,
    origin: Pos2,
    whole: bool,
}

/// A rectangle: its place, size and corner radius on the plate.
type Box4 = (f32, f32, f32, f32, f32);

impl Pen<'_> {
    /// The colour as opaque as `o` says; none where nothing is to be seen.
    fn ink(&self, colour: Color32, o: f32) -> Option<Color32> {
        if self.whole {
            (o >= 0.2).then_some(colour)
        } else {
            (o > 0.01).then(|| colour.gamma_multiply(o.min(1.0)))
        }
    }

    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y)
    }

    fn boxed(&self, (x, y, w, h, r): Box4, fill: Option<Color32>, edge: Option<(Color32, f32)>, o: f32) {
        if w <= 0.3 || h <= 0.3 {
            return;
        }
        let rect = Rect::from_min_size(self.at(x, y), vec2(w, h));
        let fill = fill.and_then(|f| self.ink(f, o)).unwrap_or(Color32::TRANSPARENT);
        let edge = edge.and_then(|(c, width)| Some(Stroke::new(width, self.ink(c, o)?))).unwrap_or(Stroke::NONE);
        if fill != Color32::TRANSPARENT || edge != Stroke::NONE {
            self.painter.rect(rect, r.min(w / 2.0).min(h / 2.0), fill, edge, StrokeKind::Middle);
        }
    }

    fn rect(&self, shape: Box4, fill: Color32, o: f32) {
        self.boxed(shape, Some(fill), None, o);
    }

    fn circle(&self, x: f32, y: f32, r: f32, fill: Option<Color32>, edge: Option<(Color32, f32)>, o: f32) {
        if r <= 0.3 {
            return;
        }
        let fill = fill.and_then(|f| self.ink(f, o)).unwrap_or(Color32::TRANSPARENT);
        // egui draws a circle's outline outside its radius: half of it goes inside, as with a
        // rectangle's.
        let r = r - edge.map_or(0.0, |(_, width)| width / 2.0);
        let edge = edge.and_then(|(c, width)| Some(Stroke::new(width, self.ink(c, o)?))).unwrap_or(Stroke::NONE);
        if fill != Color32::TRANSPARENT || edge != Stroke::NONE {
            self.painter.add(Shape::Circle(epaint::CircleShape { center: self.at(x, y), radius: r, fill, stroke: edge }));
        }
    }

    fn line(&self, points: &[Point], colour: Color32, width: f32, o: f32) {
        let Some(colour) = self.ink(colour, o).filter(|_| width > 0.1 && points.len() > 1) else { return };
        let points = points.iter().map(|p| self.at(p[0], p[1])).collect();
        self.painter.add(Shape::line(points, Stroke::new(width, colour)));
    }

    /// A thick part of a circle, from `from` to `to` degrees, clockwise from the top.
    fn arc(&self, (x, y, r): (f32, f32, f32), from: f32, to: f32, colour: Color32, width: f32, o: f32) {
        let steps = (((to - from) / 6.0).ceil() as usize).max(2);
        let points: Vec<Point> = (0..=steps)
            .map(|i| {
                let a = (mix(from, to, i as f32 / steps as f32) - 90.0).to_radians();
                [x + r * a.cos(), y + r * a.sin()]
            })
            .collect();
        self.line(&points, colour, width, o);
    }

    /// A check mark around (`x`, `y`), drawn up to the share `u`.
    fn check(&self, x: f32, y: f32, u: f32, colour: Color32, width: f32) {
        if u > 0.0 {
            self.line(&trace(&[[x - 4.0, y], [x - 1.0, y + 3.0], [x + 4.5, y - 3.5]], u), colour, width, 1.0);
        }
    }

    /// A word centred on `x`, its baseline at `y`.
    fn text(&self, (x, y): (f32, f32), words: &str, colour: Color32, o: f32, size: f32, weight: Weight) {
        let Some(colour) = self.ink(colour, o) else { return };
        let galley = self.painter.layout_no_wrap(words.to_string(), egui::FontId::new(size, weight.family()), colour);
        let baseline = galley.rows.first().and_then(|r| r.glyphs.first().map(|g| r.pos.y + g.pos.y)).unwrap_or_default();
        let at = self.at(x - galley.size().x / 2.0, y - baseline);
        self.painter.galley(pos2(at.x, at.y), galley, colour);
    }
}

/// Paints the drawing of the destination `n`, at the share `t` of its way, with the plate's top
/// left corner at `origin`.
pub(super) fn draw(painter: &Painter, origin: Pos2, n: usize, t: f32, lang: Lang, p: &Palette) {
    let pen = Pen { painter, origin, whole: p.high_contrast };
    pen.rect((0.0, 0.0, PLATE.x, PLATE.y, 9.0), p.card, 1.0);
    let w = |msg| lang.t(msg);
    match n {
        0 => space(&pen, t, p, w(Msg::TipDrawingFolder), w(Msg::TipDrawingSize)),
        1 => growth(&pen, t, p, w(Msg::TipDrawingWas), w(Msg::TipDrawingNow)),
        2 => explain(&pen, t, p, w(Msg::TipDrawingClean)),
        3 => plan(&pen, t, p, w(Msg::TipDrawingApprove)),
        4 => quarantine(&pen, t, p, w(Msg::TipDrawingBack)),
        5 => system(&pen, t, p, w(Msg::TipDrawingFree)),
        6 => programs(&pen, t, p, w(Msg::TipDrawingLeft)),
        _ => agent(&pen, t, p, w(Msg::TipDrawingOn)),
    }
}

fn space(pen: &Pen, t: f32, p: &Palette, folder: &str, size: &str) {
    let sweep = 360.0 * in_out(ph(t, 0.0, 0.6));
    let lift = pop(ph(t, 0.55, 0.8));
    pen.circle(30.0, 42.0, 23.0, None, Some((p.track, 12.0)), 1.0);
    let mut a = 0.0;
    let parts = [(150.0, p.segments[0]), (102.0, p.segments[2]), (66.0, p.segments[1]), (42.0, p.segments[3])];
    for (n, (degrees, colour)) in parts.into_iter().enumerate() {
        let end = (a + degrees - 1.5_f32).min(sweep - 1.5);
        if end - (a + 1.5) > -1.0 {
            let (dx, dy, width) = if n == 0 { (6.0 * lift, -2.0 * lift, 11.0 + 4.0 * lift) } else { (0.0, 0.0, 11.0) };
            pen.arc((30.0 + dx, 42.0 + dy, 23.0), a + 1.5, end, colour, width, 1.0);
        }
        a += degrees;
    }
    let u = out(ph(t, 0.66, 0.9));
    pen.text((99.0 + 4.0 * (1.0 - u), 40.0), folder, p.text, u, 12.0, Weight::Bold);
    pen.text((99.0, 55.0), size, p.text_2, out(ph(t, 0.76, 0.96)), 11.0, Weight::Semibold);
}

fn growth(pen: &Pen, t: f32, p: &Palette, was: &str, now: &str) {
    let a = out(ph(t, 0.0, 0.28));
    let b = out(ph(t, 0.18, 0.42));
    let g = pop(ph(t, 0.45, 0.75));
    let q = pop(ph(t, 0.72, 0.95));
    let base = 62.0;
    pen.line(&[[14.0, base + 0.5], [118.0, base + 0.5]], p.text_3, 1.0, 0.6);
    pen.rect((26.0, base - 24.0 * a, 26.0, 24.0 * a, 4.0), p.segments[3], 1.0);
    if g > 0.0 {
        // What grew, over what there was: told apart by its outline where the colours are one.
        let grown = (70.0, base - 24.0 - 26.0 * g, 26.0, 26.0 * g + 6.0, 4.0);
        if pen.whole {
            pen.boxed(grown, None, Some((p.teal, 1.6)), 1.0);
        } else {
            pen.rect(grown, p.teal, 1.0);
        }
    }
    pen.rect((70.0, base - 24.0 * b, 26.0, 24.0 * b, 4.0), p.segments[0], 1.0);
    for n in 0..4 {
        let x = 54.0 + n as f32 * 5.0;
        pen.line(&[[x, 38.0], [x + 3.0, 38.0]], p.text_3, 1.5, out(ph(t, 0.4, 0.55)));
    }
    pen.circle(112.0, 22.0, 11.0 * q, Some(p.teal), None, 1.0);
    pen.line(&[[112.0 - 5.5 * q, 22.0], [112.0 + 5.5 * q, 22.0]], p.card, 2.6 * q, 1.0);
    pen.line(&[[112.0, 22.0 - 5.5 * q], [112.0, 22.0 + 5.5 * q]], p.card, 2.6 * q, 1.0);
    pen.text((39.0, 76.0), was, p.text_3, a, 11.0, Weight::Semibold);
    pen.text((83.0, 76.0), now, p.text, b, 11.0, Weight::Semibold);
}

fn explain(pen: &Pen, t: f32, p: &Palette, clean: &str) {
    let a = out(ph(t, 0.0, 0.25));
    let q = pop(ph(t, 0.2, 0.42));
    let m = in_out(ph(t, 0.54, 0.7));
    let c = ph(t, 0.66, 0.86);
    let dx = -14.0 * (1.0 - a);
    pen.rect((12.0 + dx, 16.0, 20.0, 10.0, 3.0), p.segments[0], a);
    pen.rect((12.0 + dx, 21.0, 46.0, 32.0, 5.0), p.segments[0], a);
    pen.rect((12.0 + dx, 27.0, 46.0, 26.0, 5.0), p.segments[1], a);
    for n in 0..3 {
        let n = n as f32;
        pen.circle(64.0 + n * 6.0, 36.0, 1.8, Some(p.text_3), None, out(ph(t, 0.18 + n * 0.07, 0.3 + n * 0.07)));
    }
    pen.circle(100.0, 35.0, 19.0 * q, Some(p.card), Some((p.amber, 2.0)), 1.0);
    pen.text((100.0, 42.0), "?", p.amber, (1.0 - m) * q.min(1.0), 20.0, Weight::Bold);
    if m > 0.0 {
        pen.circle(100.0, 35.0, 19.0, Some(p.teal), None, m);
    }
    if c > 0.0 {
        pen.line(&trace(&[[91.0, 35.0], [97.0, 41.0], [110.0, 28.0]], out(c)), p.card, 3.6, 1.0);
    }
    let u = out(ph(t, 0.78, 1.0));
    pen.text((66.0, 73.0 + 4.0 * (1.0 - u)), clean, p.teal, u, 11.5, Weight::Bold);
}

fn plan(pen: &Pen, t: f32, p: &Palette, approve: &str) {
    for (n, length) in [62.0, 48.0, 56.0].into_iter().enumerate() {
        let after = n as f32 * 0.16;
        let a = out(ph(t, 0.02 + after, 0.22 + after));
        let c = out(ph(t, 0.14 + after, 0.3 + after));
        let y = 7.0 + n as f32 * 15.0;
        let dx = -10.0 * (1.0 - a);
        let check = (17.0 + dx, y, 11.0, 11.0, 3.0);
        if c > 0.0 {
            pen.boxed(check, Some(p.teal), None, a);
        } else {
            pen.boxed(check, None, Some((p.text_3, 1.4)), a);
        }
        pen.check(22.5 + dx, y + 5.5, c, p.card, 2.0);
        pen.rect((36.0 + dx, y + 3.0, length, 5.0, 2.5), p.text_3, a * 0.75);
        pen.rect((104.0 + dx, y + 3.0, 12.0, 5.0, 2.5), p.text_2, a);
    }
    let b = out(ph(t, 0.66, 0.9));
    let y = 55.0 + 8.0 * (1.0 - b);
    pen.boxed((14.0, y, 104.0, 20.0, 8.0), Some(p.card), Some((p.blue, 1.6)), b);
    pen.circle(27.0, y + 7.0, 3.2, Some(p.blue), None, b);
    pen.arc((27.0, y + 18.0, 6.0), -62.0, 62.0, p.blue, 2.0, b);
    pen.text((74.0, y + 14.0), approve, p.text, b, 11.5, Weight::Bold);
}

fn quarantine(pen: &Pen, t: f32, p: &Palette, back_words: &str) {
    let a = out(ph(t, 0.0, 0.18));
    let go = in_out(ph(t, 0.16, 0.55));
    let arrow = out(ph(t, 0.56, 0.86));
    let way = curve([31.0, 42.0], [62.0, 8.0], [101.0, 46.0]);
    let i = ((go * 16.0).floor() as usize).min(15);
    let f = go * 16.0 - i as f32;
    let (bx, by) = (mix(way[i][0], way[i + 1][0], f), mix(way[i][1], way[i + 1][1], f));
    pen.rect((10.0, 28.0, 18.0, 9.0, 3.0), p.segments[0], a);
    pen.rect((10.0, 33.0, 42.0, 28.0, 5.0), p.segments[0], a);
    pen.line(&[[74.0, 57.0], [124.0, 57.0]], p.text_2, 2.5, a);
    pen.line(&[[80.0, 57.0], [80.0, 64.0]], p.text_3, 2.0, a);
    pen.line(&[[118.0, 57.0], [118.0, 64.0]], p.text_3, 2.0, a);
    pen.rect((bx - 11.0, by - 10.0, 22.0, 20.0, 4.0), p.amber, a);
    pen.line(&[[bx - 11.0, by - 3.0], [bx + 11.0, by - 3.0]], p.card, 1.6, a);
    pen.line(&[[bx - 3.0, by + 2.0], [bx + 3.0, by + 2.0]], p.card, 2.0, a);
    pen.rect((10.0, 42.0, 42.0, 19.0, 5.0), p.segments[1], a);
    if arrow > 0.0 {
        let drawn = trace(&curve([102.0, 30.0], [68.0, -6.0], [34.0, 27.0]), arrow);
        if let [.., from, end] = drawn[..] {
            let g = (end[1] - from[1]).atan2(end[0] - from[0]);
            let head = |k: f32| [end[0] - 7.0 * (g + k).cos(), end[1] - 7.0 * (g + k).sin()];
            pen.line(&drawn, p.teal, 2.2, 1.0);
            pen.line(&[head(0.6), end, head(-0.6)], p.teal, 2.2, ph(arrow, 0.15, 0.5));
        }
    }
    pen.text((66.0, 77.0), back_words, p.teal, out(ph(t, 0.76, 1.0)), 11.5, Weight::Bold);
}

fn system(pen: &Pen, t: f32, p: &Palette, free_words: &str) {
    let part = out(ph(t, 0.56, 0.76));
    for (n, (x, y)) in [(42.0, 37.0), (69.0, 37.0), (42.0, 10.0), (69.0, 10.0)].into_iter().enumerate() {
        let u = out(ph(t, 0.02 + n as f32 * 0.11, 0.26 + n as f32 * 0.11));
        let free = n == 3;
        let lift = if free { pop(ph(t, 0.6, 0.84)) } else { 0.0 };
        let (x, y) = (x + 9.0 * lift, y - 4.0 * lift);
        pen.rect((x, y, 24.0, 24.0, 4.0), p.track, if free { 1.0 - part } else { 1.0 });
        pen.rect((x, y + 24.0 * (1.0 - u), 24.0, 24.0 * u, 4.0), p.segments[0], 1.0);
        if free {
            pen.rect((x, y, 24.0, 24.0, 4.0), p.teal, part);
            pen.check(x + 12.0, y + 12.0, out(ph(t, 0.72, 0.92)), p.card, 2.4);
        }
    }
    let u = out(ph(t, 0.72, 0.96));
    pen.text((66.0, 77.0 + 4.0 * (1.0 - u)), free_words, p.teal, u, 11.5, Weight::Bold);
}

fn programs(pen: &Pen, t: f32, p: &Palette, left: &str) {
    let gone = in_out(ph(t, 0.52, 0.74));
    let dash = out(ph(t, 0.6, 0.8));
    for (n, x) in [8.0, 49.0, 90.0].into_iter().enumerate() {
        let after = n as f32 * 0.12;
        let u = pop(ph(t, 0.02 + after, 0.3 + after));
        let last = n == 2;
        let y = 18.0 + 14.0 * (1.0 - u) - if last { 20.0 * gone } else { 0.0 };
        let a = ph(t, 0.02 + after, 0.18 + after) * if last { 1.0 - gone } else { 1.0 };
        pen.boxed((x, y, 34.0, 30.0, 4.0), Some(p.card), Some((p.segments[1], 1.5)), a);
        pen.rect((x + 1.0, y + 1.0, 32.0, 7.0, 3.0), p.segments[1], a);
        pen.circle(x + 28.0, y + 4.5, 1.4, Some(p.card), None, a);
        pen.rect((x + 6.0, y + 13.0, 22.0, 3.0, 1.5), p.text_3, a);
        pen.rect((x + 6.0, y + 20.0, 15.0, 3.0, 1.5), p.text_3, a);
    }
    // Where the third one was, what may have stayed.
    for n in 0..4 {
        let x = 91.0 + n as f32 * 9.0;
        pen.line(&[[x, 19.0], [x + 5.0, 19.0]], p.amber, 1.6, dash);
        pen.line(&[[x, 47.0], [x + 5.0, 47.0]], p.amber, 1.6, dash);
    }
    for n in 0..3 {
        let y = 21.0 + n as f32 * 9.0;
        pen.line(&[[90.0, y], [90.0, y + 5.0]], p.amber, 1.6, dash);
        pen.line(&[[124.0, y], [124.0, y + 5.0]], p.amber, 1.6, dash);
    }
    pen.rect((99.0, 36.0, 7.0, 7.0, 2.0), p.amber, dash * 0.8);
    pen.rect((110.0, 33.0, 6.0, 10.0, 2.0), p.amber, dash * 0.55);
    let u = out(ph(t, 0.74, 0.97));
    pen.text((105.0, 66.0 + 4.0 * (1.0 - u)), left, p.amber, u, 11.5, Weight::Bold);
}

fn agent(pen: &Pen, t: f32, p: &Palette, on_words: &str) {
    let go = in_out(ph(t, 0.04, 0.44));
    let x = mix(0.0, 31.0, go);
    let on = out(ph(t, 0.45, 0.6));
    let halo = ph(t, 0.45, 0.72);
    // The cable comes in from the plate's edge, its end whole within it.
    pen.line(&[[2.0, 31.0], [x.max(2.0), 31.0]], p.text_2, 3.0, 1.0);
    pen.rect((x, 20.0, 18.0, 22.0, 6.0), p.segments[0], 1.0);
    pen.line(&[[x + 18.0, 26.0], [x + 27.0, 26.0]], p.text_2, 3.0, 1.0);
    pen.line(&[[x + 18.0, 36.0], [x + 27.0, 36.0]], p.text_2, 3.0, 1.0);
    pen.boxed((58.0, 13.0, 24.0, 36.0, 7.0), Some(p.card), Some((p.text_3, 1.6)), 1.0);
    pen.rect((62.0, 24.5, 8.0, 3.0, 1.5), p.text_3, 1.0);
    pen.rect((62.0, 34.5, 8.0, 3.0, 1.5), p.text_3, 1.0);
    pen.circle(108.0, 22.0, 6.0, Some(p.track), Some((p.text_3, 1.0)), 1.0);
    pen.circle(108.0, 22.0, 6.0, Some(p.teal), None, on);
    if halo > 0.0 && halo < 1.0 {
        pen.circle(108.0, 22.0, 6.0 + 10.0 * out(halo), None, Some((p.teal, 2.0)), 1.0 - halo);
    }
    if on > 0.0 {
        pen.circle(108.0, 22.0, 10.0, None, Some((p.teal, 1.5)), 0.35 * on);
        pen.text((109.0, 46.0), on_words, p.teal, on, 11.5, Weight::Bold);
    }
    for (n, length) in [84.0, 62.0, 74.0].into_iter().enumerate() {
        let after = n as f32 * 0.12;
        let u = out(ph(t, 0.56 + after, 0.76 + after));
        if u > 0.0 {
            let y = n as f32 * 9.0;
            pen.circle(19.0, 58.0 + y, 2.4, Some(p.teal), None, u);
            pen.rect((27.0, 56.0 + y, length * u, 4.0, 2.0), p.text_3, 0.8 * u);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::SystemColors;

    fn shapes(n: usize, t: f32, lang: Lang, p: &Palette) -> Vec<Shape> {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::ui::kit::fonts::definitions());
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| draw(ui.painter(), pos2(100.0, 100.0), n, t, lang, p));
            shapes = out.shapes.iter().map(|s| s.shape.clone()).filter(|s| !matches!(s, Shape::Noop)).collect();
            out.drop_without_applying_deltas();
        }
        shapes
    }

    #[test]
    fn the_last_frame_of_each_drawing_stays_inside_its_plate_in_both_languages() {
        let plate = Rect::from_min_size(pos2(100.0, 100.0), PLATE);
        for n in 0..8 {
            for lang in [Lang::En, Lang::PtBr] {
                let drawn = shapes(n, 1.0, lang, &Palette::dark());
                assert!(drawn.len() > 3, "{n}: {drawn:?}");
                for shape in drawn {
                    // A circle's outline is drawn outside its radius.
                    let at = match &shape {
                        Shape::Circle(c) => Rect::from_center_size(c.center, egui::Vec2::splat(2.0 * (c.radius + c.stroke.width))),
                        other => other.visual_bounding_rect(),
                    };
                    assert!(plate.expand(0.5).contains_rect(at), "drawing {n} {lang:?}: {at:?} outside {plate:?}: {shape:?}");
                }
            }
        }
    }

    #[test]
    fn in_high_contrast_each_drawing_has_only_the_systems_colours() {
        let c = SystemColors {
            window: Color32::from_rgb(0, 0, 0),
            window_text: Color32::from_rgb(255, 255, 255),
            highlight: Color32::from_rgb(26, 235, 255),
            highlight_text: Color32::from_rgb(1, 0, 0),
            hotlight: Color32::from_rgb(255, 255, 0),
            gray_text: Color32::from_rgb(63, 242, 63),
        };
        let system = [Color32::TRANSPARENT, c.window, c.window_text, c.highlight, c.highlight_text, c.hotlight, c.gray_text];
        for n in 0..8 {
            // The whole way, not only its end.
            for t in [0.1, 0.3, 0.5, 0.65, 0.8, 1.0] {
                for shape in shapes(n, t, Lang::En, &Palette::high_contrast(&c)) {
                    let used: Vec<Color32> = match &shape {
                        Shape::Rect(r) => vec![r.fill, r.stroke.color],
                        Shape::Circle(r) => vec![r.fill, r.stroke.color],
                        Shape::LineSegment { stroke, .. } => vec![stroke.color],
                        Shape::Path(path) => match path.stroke.color {
                            epaint::ColorMode::Solid(colour) => vec![path.fill, colour],
                            epaint::ColorMode::UV(_) => panic!("{shape:?}"),
                        },
                        Shape::Text(text) => text.galley.job.sections.iter().map(|s| s.format.color).collect(),
                        other => panic!("drawing {n}: {other:?}"),
                    };
                    assert!(used.iter().all(|u| system.contains(u)), "drawing {n} at {t}: {used:?}");
                }
            }
        }
    }
}
