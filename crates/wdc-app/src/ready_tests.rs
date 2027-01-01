//! Ready to show (slice 15, part C): every screen at every scale, in the three looks, checked for
//! what is cut, what overlaps, what high contrast paints and what a decision shows. Then the
//! keyboard alone.

use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui::{self, accesskit::Role, pos2, Color32, Rect, Shape, Theme};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::link::AgentHandler;
use wdc_testkit::fresh_dir;

use crate::core::notice::{Asked, Who, Why};
use crate::core::View;
use crate::grid_tests::{fill, Screen, SCREENS};
use crate::platform::{Settings, SystemColors};
use crate::testing::{Agent, Fixture, Window};
use crate::ui::kit::palette::tests::schemes;
use crate::ui::kit::{fonts, Palette};
use crate::ui::Layout;

/// What the window shows: a screen, or a state that the screens alone do not reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Plain(Screen),
    /// The assistant's panel open over a screen.
    Panel(Screen),
    /// A conversation with a message written and not sent.
    Draft,
    /// A notice above a screen.
    Notice(Screen),
    /// A request that deletes, with rows not seen.
    DeleteUnseen,
}

fn states() -> Vec<State> {
    use Screen::*;
    let mut all: Vec<State> = SCREENS.into_iter().map(State::Plain).collect();
    all.extend([Space, Growth, Explain, Plan, Quarantine, System, Programs, Agent, Settings].map(State::Panel));
    all.push(State::Draft);
    all.extend([Space, Plan, Quarantine, Request].map(State::Notice));
    all.push(State::DeleteUnseen);
    all
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Dark,
    Light,
    Contrast(&'static str, SystemColors),
}

impl Look {
    /// Every scheme of Windows' high contrast.
    fn schemes() -> Vec<Look> {
        schemes().into_iter().map(|(name, c)| Look::Contrast(name, c)).collect()
    }

    fn set(self, f: &Fixture, window: &mut Window) {
        let contrast = match self {
            Look::Contrast(_, c) => Some(c),
            _ => None,
        };
        f.core.platform.replace(Some(Settings { animations: false, contrast, software: false }));
        window.system_theme = Some(if self == Look::Light { Theme::Light } else { Theme::Dark });
    }

    fn name(self) -> &'static str {
        match self {
            Look::Dark => "dark",
            Look::Light => "light",
            Look::Contrast(name, _) => name,
        }
    }
}

/// A state on screen, with what keeps it there.
struct Shown {
    window: Window,
    f: Fixture,
    agent: Option<Agent>,
}

impl Drop for Shown {
    fn drop(&mut self) {
        if self.agent.is_some() {
            self.f.core.disconnect_agent();
        }
    }
}

/// Folders of this process's tests are told apart by number.
fn name() -> String {
    static SHOWN: AtomicUsize = AtomicUsize::new(0);
    format!("ready{}", SHOWN.fetch_add(1, Ordering::Relaxed))
}

fn show(state: State, rows: usize, lang: Lang, look: Look, (width, height, scale): (f32, f32, f32)) -> Shown {
    let f = Fixture::at(fresh_dir(&name()));
    *f.core.lang.lock().unwrap() = lang;
    let mut agent = match state {
        State::Plain(screen) | State::Panel(screen) | State::Notice(screen) => fill(&f, screen, rows),
        State::Draft => fill(&f, Screen::Space, rows),
        State::DeleteUnseen => {
            let plan = f.mixed_plan(17);
            let mut client = Agent::connect(&f);
            client.apply(&plan, true);
            f.open_id();
            Some(client)
        }
    };
    if state == State::Draft {
        agent = Some(Agent::connect(&f));
        f.core.wait_asked(&serde_json::json!({ "do": "ask" })).expect("the agent listens");
    }
    if let State::Notice(_) = state {
        f.core.shared.lock().unwrap().notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
    }
    let mut window = Window::new(&f, width, height);
    window.scale = scale;
    look.set(&f, &mut window);
    let frames = |window: &mut Window| (0..8).for_each(|_| {
        window.frame(Vec::new());
    });
    frames(&mut window);
    if matches!(state, State::Panel(_) | State::Draft) {
        window.key(egui::Key::F1);
        frames(&mut window);
        assert!(window.app.assistant() != Layout::Closed, "{state:?} {width}x{height}: the panel did not open");
    }
    if state == State::Draft {
        window.frame(vec![egui::Event::Paste("a demonstration message, not sent yet".into())]);
        frames(&mut window);
    }
    Shown { window, f, agent }
}

fn screen_of(window: &Window) -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), window.size)
}

fn flat<'a>(shape: &'a Shape, clip: Rect, out: &mut Vec<(Rect, &'a Shape)>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|s| flat(s, clip, out)),
        _ => out.push((clip, shape)),
    }
}

fn shapes(window: &Window) -> Vec<(Rect, &Shape)> {
    let mut out = Vec::new();
    for s in &window.shapes {
        flat(&s.shape, s.clip_rect, &mut out);
    }
    out
}

fn is_icon(t: &egui::epaint::TextShape) -> bool {
    t.galley.job.sections.iter().any(|s| s.format.font_id.family == fonts::icon_family())
}

/// Whether a text is drawn whole in the window: its ink inside its clip and the window.
fn whole(window: &Window, p: &crate::testing::Painted) -> bool {
    p.clip.intersect(screen_of(window)).expand(1.0).contains_rect(p.ink)
}

/// The handle of a vertical scroll bar that says `p` goes on: to its right, on its side of the
/// assistant, and beside what clips it. Where the screen is narrowed beside the assistant, its
/// list's bar stands inside the clip, not at its edge. A text scrolled wholly away has a clip
/// with no height, and any bar to its right on its side is its list's.
fn has_scroll_bar(window: &Window, p: &crate::testing::Painted, panel: Option<Rect>) -> bool {
    let width = crate::ui::kit::scroll_style().bar_width;
    let shows = p.clip.intersect(screen_of(window));
    let in_panel = |x: f32, y: f32| panel.is_some_and(|p| p.expand(1.0).contains(pos2(x, y)));
    // A clip with no height stands at its top.
    let at = if shows.is_positive() { shows.center().y } else { p.clip.top() };
    let side = in_panel(shows.center().x, at);
    shapes(window).iter().any(|(_, s)| match s {
        Shape::Rect(r) => {
            (r.rect.width() - width).abs() < 0.5
                && r.rect.height() > width
                && r.rect.left() >= p.ink.right() - 1.0
                && (!shows.is_positive() || (r.rect.center().x <= shows.right() + 16.0 && shows.y_range().contains(r.rect.center().y)))
                && in_panel(r.rect.center().x, r.rect.center().y) == side
        }
        _ => false,
    })
}

/// Each painted text is whole, or is in a list that shows its bar and is cut along it only.
fn nothing_is_cut(window: &Window, said: &str, wrong: &mut Vec<String>) {
    let screen = screen_of(window);
    let panel = panel_of(window);
    for p in window.painted.iter().filter(|p| !p.text.trim().is_empty() && p.ink.is_positive()) {
        if whole(window, p) {
            continue;
        }
        let across = p.ink.left() >= p.clip.left().max(screen.left()) - 1.0 && p.ink.right() <= p.clip.right().min(screen.right()) + 1.0;
        if !(across && has_scroll_bar(window, p, panel)) {
            wrong.push(format!("{said}: cut with no sign: {:?} ink {:?} clip {:?}", p.text, p.ink, p.clip));
        }
    }
}

fn panel_of(window: &Window) -> Option<Rect> {
    window.widgets.iter().find(|w| w.role == Role::Dialog).map(|w| w.rect)
}

/// Whether the two share more than a point each way.
fn overlap(a: Rect, b: Rect) -> bool {
    let shared = a.intersect(b);
    shared.width() > 1.0 && shared.height() > 1.0
}

/// The rules of `tools/wdc-shots/src/sweep.rs`: no two texts and no two controls overlap, and
/// nothing of the screen is under the open assistant. A button inside its row is meant, and so is
/// a status word painted again over its row's line. What is the panel's own is told apart from
/// the screen's and checked among itself.
fn nothing_overlaps(window: &Window, said: &str, wrong: &mut Vec<String>) {
    let panel = panel_of(window);
    let in_panel = |r: Rect| panel.is_some_and(|p| p.expand(1.0).contains(r.center()));
    let screen = screen_of(window);
    let mut texts: Vec<(&str, Rect)> = Vec::new();
    for (clip, shape) in shapes(window) {
        let Shape::Text(t) = shape else { continue };
        if t.galley.job.text.trim().is_empty() {
            continue;
        }
        // Row by row: a text that goes on from another on the same line is not over it.
        for row in &t.galley.rows {
            let ink = row.visuals.mesh_bounds.translate(t.pos.to_vec2() + row.pos.to_vec2());
            let at = ink.intersect(clip).intersect(screen);
            if ink.is_positive() && at.is_positive() {
                texts.push((&t.galley.job.text, at));
            }
        }
    }
    for (n, (a, at)) in texts.iter().enumerate() {
        if !in_panel(*at) && panel.is_some_and(|p| overlap(p.shrink(1.0), *at)) {
            wrong.push(format!("{said}: under the panel: {a:?}"));
        }
        for (b, bt) in &texts[n + 1..] {
            let again = at.min.distance(bt.min) < 0.5 && (a.starts_with(b) || b.starts_with(a));
            if in_panel(*at) == in_panel(*bt) && overlap(*at, *bt) && !again {
                wrong.push(format!("{said}: texts overlap: {a:?} {at:?} and {b:?} {bt:?}"));
            }
        }
    }
    let ctx = window.app_context();
    let controls: Vec<(&str, Rect)> = window
        .widgets
        .iter()
        .zip(&window.ids)
        .filter(|(w, _)| matches!(w.role, Role::Button | Role::Tab | Role::CheckBox | Role::RadioButton | Role::Switch | Role::Link))
        .filter_map(|(w, id)| {
            // What of it can be seen and pressed: a row scrolled away is nowhere.
            let at = ctx.read_response(*id)?.interact_rect;
            at.is_positive().then_some((w.text.as_str(), at))
        })
        .collect();
    for (n, (a, at)) in controls.iter().enumerate() {
        if !in_panel(*at) && panel.is_some_and(|p| overlap(p.shrink(1.0), *at)) {
            wrong.push(format!("{said}: under the panel: the control {a:?}"));
        }
        for (b, bt) in &controls[n + 1..] {
            // Within the same point that two may share: a scaled window rounds an edge by less.
            let nested = at.expand(1.0).contains_rect(*bt) || bt.expand(1.0).contains_rect(*at);
            if in_panel(*at) == in_panel(*bt) && overlap(*at, *bt) && !nested {
                wrong.push(format!("{said}: controls overlap: {a:?} {at:?} and {b:?} {bt:?}"));
            }
        }
    }
}

/// Every opaque colour painted in high contrast is one of the scheme's: `Palette::high_contrast`
/// makes no mix of them.
fn only_the_schemes_colours(window: &Window, c: SystemColors, said: &str, wrong: &mut Vec<String>) {
    let own = [c.window, c.window_text, c.highlight, c.highlight_text, c.hotlight, c.gray_text];
    for (_, shape) in shapes(window) {
        let mut used: Vec<Color32> = Vec::new();
        let mut strokes: Vec<(f32, Color32)> = Vec::new();
        let path = |colour: &egui::epaint::ColorMode| match colour {
            egui::epaint::ColorMode::Solid(c) => *c,
            egui::epaint::ColorMode::UV(_) => Color32::TRANSPARENT,
        };
        match shape {
            Shape::Rect(r) => {
                strokes.push((r.stroke.width, r.stroke.color));
                used.push(r.fill);
            }
            Shape::Circle(s) => {
                strokes.push((s.stroke.width, s.stroke.color));
                used.push(s.fill);
            }
            Shape::Ellipse(s) => {
                strokes.push((s.stroke.width, s.stroke.color));
                used.push(s.fill);
            }
            Shape::LineSegment { stroke: s, .. } => strokes.push((s.width, s.color)),
            Shape::Path(s) => {
                strokes.push((s.stroke.width, path(&s.stroke.color)));
                used.push(s.fill);
            }
            Shape::Mesh(m) => used.extend(m.vertices.iter().map(|v| v.color)),
            Shape::Text(t) if !t.galley.job.text.trim().is_empty() => {
                for s in &t.galley.job.sections {
                    let colour = t.override_text_color.unwrap_or(s.format.color);
                    used.push(if colour == Color32::PLACEHOLDER { t.fallback_color } else { colour });
                    used.push(s.format.background);
                    strokes.push((s.format.underline.width, s.format.underline.color));
                    strokes.push((s.format.strikethrough.width, s.format.strikethrough.color));
                }
                strokes.push((t.underline.width, t.underline.color));
            }
            _ => {}
        }
        used.extend(strokes.into_iter().filter(|(width, _)| *width > 0.0).map(|(_, c)| c));
        for colour in used {
            if colour.a() == 255 && !own.contains(&colour) {
                wrong.push(format!("{said}: {colour:?} is not the scheme's, in {}", format!("{shape:?}").chars().take(160).collect::<String>()));
            }
        }
    }
}

/// In a request and in the quarantine's confirmation, both answers are whole in the window, and
/// so is the sign of what was not seen.
fn the_decision_is_whole(shown: &Shown, state: State, lang: Lang, said: &str, wrong: &mut Vec<String>) {
    let request = matches!(state, State::Plain(Screen::Request) | State::Notice(Screen::Request) | State::DeleteUnseen);
    if !request && state != State::Plain(Screen::Confirmation) {
        return;
    }
    let window = &shown.window;
    let screen = screen_of(window);
    let painted_in = |rect: Rect| window.painted.iter().any(|p| !p.elided && rect.expand(1.0).contains(p.ink.center()) && whole(window, p));
    let yes = [Msg::AppApproveHello, Msg::AppApproveClick, Msg::AppDeleteHello, Msg::AppDeleteForGood];
    let no = if request { Msg::AppReject } else { Msg::AppCancel };
    for names in [&yes[..], &[no][..]] {
        let found: Vec<_> = window.widgets.iter().filter(|w| w.role == Role::Button && names.iter().any(|m| w.text == lang.t(*m))).collect();
        match found[..] {
            [w] if screen.expand(0.5).contains_rect(w.rect) && painted_in(w.rect) => {}
            _ => wrong.push(format!("{said}: the answer {:?} is not whole: {found:?}", lang.t(names[0]))),
        }
    }
    let (unseen, total) = {
        let s = shown.f.core.shared.lock().unwrap();
        match (&s.approval.approval, &s.quarantine.confirm) {
            (Some(a), _) if request => (a.seen.unseen(), a.seen.len()),
            (_, Some(c)) if !request => (c.card().unseen, c.card().total),
            _ => panic!("{said}: no decision is open"),
        }
    };
    if state == State::DeleteUnseen {
        assert!(unseen > 0, "{said}: every row was seen");
    }
    if unseen == 0 {
        return;
    }
    let numbers = [("n", unseen.to_string()), ("m", total.to_string())];
    let numbers: Vec<(&str, &str)> = numbers.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let starts: Vec<String> = if request {
        [Msg::AppSignOfItems, Msg::AppSignItems].map(|m| lang.fmt(m, &numbers)).to_vec()
    } else {
        [Msg::AppUnseenPurge, Msg::AppUnseenDeleteForGoodLast, Msg::AppUnseenDeleteForGoodOne].map(|m| lang.fmt(m, &numbers)).to_vec()
    };
    let sign = window.widgets.iter().find(|w| w.role == Role::Label && starts.iter().any(|s| w.text.starts_with(s.as_str())));
    if !sign.is_some_and(|w| screen.expand(0.5).contains_rect(w.rect) && painted_in(w.rect)) {
        wrong.push(format!("{said}: {unseen} of {total} unseen, and the sign is not whole: {sign:?}"));
    }
}

/// Draws every state at each window, in both languages, with a short page and a long one, in each
/// of `looks`.
fn check(windows: &[(f32, f32, f32)], looks: &[Look]) {
    let mut wrong = Vec::new();
    for &size in windows {
        for &look in looks {
            for state in states() {
                for lang in [Lang::En, Lang::PtBr] {
                    for rows in [3, 30] {
                        let said = format!("{state:?} {}x{}@{} {} {} {rows}", size.0, size.1, size.2, look.name(), lang.tag());
                        let shown = show(state, rows, lang, look, size);
                        let window = &shown.window;
                        // An empty page fails: it has its title, or the panel that stands in its
                        // place, and texts beside the strip's and the navigation's icons.
                        let heading = window.widgets.iter().any(|w| matches!(w.role, Role::Heading | Role::Dialog));
                        let texts = shapes(window).iter().filter(|(_, s)| matches!(s, Shape::Text(t) if !is_icon(t) && !t.galley.job.text.trim().is_empty())).count();
                        if !heading || texts < 4 {
                            wrong.push(format!("{said}: title {heading}, {texts} texts"));
                        }
                        nothing_is_cut(window, &said, &mut wrong);
                        nothing_overlaps(window, &said, &mut wrong);
                        if let Look::Contrast(_, colours) = look {
                            only_the_schemes_colours(window, colours, &said, &mut wrong);
                        }
                        the_decision_is_whole(&shown, state, lang, &said, &mut wrong);
                    }
                }
            }
        }
    }
    let count = wrong.len();
    wrong.truncate(60);
    assert!(count == 0, "{count} findings, the first:\n{}", wrong.join("\n"));
}

// 640x400 in all six looks. Every other window in one of them: the look decides colours and, in
// high contrast, edges, and nothing of where a thing stands.

#[test]
fn at_640_by_400_in_every_look() {
    let mut looks = vec![Look::Dark, Look::Light];
    looks.extend(Look::schemes());
    check(&[(640.0, 400.0, 1.0)], &looks);
}

#[test]
fn at_1120_by_720_at_every_scale() {
    check(&[(1120.0, 720.0, 1.0)], &[Look::Dark]);
    check(&[(1120.0, 720.0, 1.5)], &[Look::Light]);
    check(&[(1120.0, 720.0, 2.0)], &Look::schemes()[..1]);
}

#[test]
fn at_640_by_400_points_scaled() {
    check(&[(640.0, 400.0, 1.5)], &[Look::Light]);
    check(&[(640.0, 400.0, 2.0)], &Look::schemes()[1..2]);
}

#[test]
fn at_640_by_400_pixels_scaled() {
    check(&[(427.0, 267.0, 1.5)], &[Look::Dark]);
    check(&[(320.0, 200.0, 2.0)], &Look::schemes()[2..3]);
}

// By the keyboard alone.

const KEYBOARD_WINDOWS: [(f32, f32, f32); 2] = [(1120.0, 720.0, 1.0), (640.0, 400.0, 1.0)];

/// The most presses of Tab a screen may take to come round.
const ROUND: usize = 200;

fn focus_colour(look: Look) -> Color32 {
    match look {
        Look::Dark => Palette::dark().focus,
        Look::Light => Palette::light().focus,
        Look::Contrast(_, c) => c.highlight,
    }
}

/// Where a focus mark is painted: an outline in the focus colour, 2 points at least. The
/// navigation's current place has one of 1.5 points in light, whose two blues are one.
fn marks(window: &Window, colour: Color32) -> Vec<Rect> {
    shapes(window)
        .into_iter()
        .filter_map(|(clip, shape)| {
            let at = match shape {
                Shape::Rect(r) if r.stroke.width >= 2.0 && r.stroke.color == colour => r.rect,
                Shape::Path(p) if p.stroke.width >= 2.0 && matches!(p.stroke.color, egui::epaint::ColorMode::Solid(c) if c == colour) => p.visual_bounding_rect(),
                _ => return None,
            };
            let shown = at.intersect(clip);
            shown.is_positive().then_some(shown)
        })
        .collect()
}

/// Whether `mark` is the mark of what stands at `at`: over its middle and no far larger. A part
/// of the ring is a point in an arc.
fn marks_it(mark: Rect, at: Rect) -> bool {
    let ring = at.width() <= 2.5 && at.height() <= 2.5;
    mark.expand(1.0).contains(at.center()) && (ring || (mark.width() <= at.width() + 40.0 && mark.height() <= at.height() + 40.0))
}

/// Presses Tab, or Shift+Tab, and draws until nothing moves.
fn tab(window: &mut Window, back: bool) {
    let modifiers = if back { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE };
    for pressed in [true, false] {
        window.frame(vec![egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed, repeat: false, modifiers }]);
    }
    window.draw();
}

/// The controls of the latest frame's tree that Tab has to reach: enabled, and not one of those
/// meant not to be a stop:
/// - a place of the navigation other than the one in use: Tab stops on that one and Left and
///   Right go on from it (plan 11.2, "Keyboard only"; walked in
///   `frame_tests::the_navigation_is_walked_with_the_keyboard_alone`);
/// - a part of the ring other than the current one: the ring is one stop and the arrows go round
///   it (plan 11.4, slice 12, "the ring works by keyboard").
fn controls(window: &Window) -> Vec<(egui::Id, String)> {
    let ring = |r: Rect| r.width() <= 2.5 && r.height() <= 2.5;
    window
        .widgets
        .iter()
        .zip(&window.ids)
        .filter(|(w, _)| {
            matches!(w.role, Role::Button | Role::Tab | Role::CheckBox | Role::RadioButton | Role::Switch | Role::Link | Role::TextInput | Role::MultilineTextInput)
                && !w.disabled
                && !(w.role == Role::Tab && w.selected != Some(true))
                && !ring(w.rect)
        })
        .map(|(w, id)| (*id, w.text.clone()))
        .collect()
}

/// Walks a state with Tab from a fresh window until it comes round, then back with Shift+Tab.
fn walk(state: State, lang: Lang, look: Look, size: (f32, f32, f32), wrong: &mut Vec<String>) {
    let said = format!("{state:?} {}x{} {} {}", size.0, size.1, look.name(), lang.tag());
    let mut shown = show(state, 30, lang, look, size);
    let window = &mut shown.window;
    let screen = screen_of(window);
    let colour = focus_colour(look);
    window.draw();
    let mut wanted: std::collections::BTreeMap<String, egui::Id> = Default::default();
    let see = |window: &Window, wanted: &mut std::collections::BTreeMap<String, egui::Id>| {
        for (id, name) in controls(window) {
            wanted.entry(format!("{name} {id:?}")).or_insert(id);
        }
    };
    see(window, &mut wanted);
    let mut order: Vec<egui::Id> = Vec::new();
    let mut before: Option<Rect> = None;
    loop {
        tab(window, false);
        see(window, &mut wanted);
        let Some(id) = window.focused() else {
            wrong.push(format!("{said}: the focus is lost after {} presses", order.len()));
            return;
        };
        if order.first() == Some(&id) {
            break;
        }
        if order.len() >= ROUND || order.contains(&id) {
            wrong.push(format!("{said}: Tab does not come round to the first, after {}", order.len()));
            return;
        }
        order.push(id);
        let at = window.rect_of(id);
        let name = window.ids.iter().position(|i| *i == id).map(|n| window.widgets[n].text.clone()).unwrap_or_default();
        if !screen.expand(1.0).contains_rect(at) {
            wrong.push(format!("{said}: {name:?} has the focus outside the window: {at:?}"));
        }
        // What of it shows: a list's edge cuts its mark with it.
        let part = window.app_context().read_response(id).map_or(Rect::NOTHING, |r| r.interact_rect);
        let found = marks(window, colour);
        if !found.iter().any(|m| marks_it(*m, part)) {
            wrong.push(format!("{said}: no focus mark at {name:?} {at:?}"));
        }
        if let Some(before) = before {
            if found.iter().any(|m| marks_it(*m, before) && !marks_it(*m, part)) {
                wrong.push(format!("{said}: the mark stays on what {name:?} took the focus from"));
            }
        }
        before = Some(part);
    }
    // Back the same way: from the first, the last, and on to the second.
    for (n, expected) in order.iter().enumerate().rev() {
        tab(window, true);
        if window.focused() != Some(*expected) {
            wrong.push(format!("{said}: Shift+Tab leaves the way at stop {n}"));
            return;
        }
    }
    // A list gives the Tab focus to the rows on screen only, and the one that has it (plan 11.4,
    // "Only rows on screen, or the one with the focus, take the Tab focus"): what was below is
    // reached by paging the list, by keyboard too, and going round again.
    let mut reached = order.clone();
    for _ in 0..12 {
        window.key(egui::Key::PageDown);
        see(window, &mut wanted);
        for _ in 0..ROUND {
            tab(window, false);
            see(window, &mut wanted);
            match window.focused() {
                Some(id) if order.first() != Some(&id) => reached.push(id),
                _ => break,
            }
        }
    }
    for (name, id) in &wanted {
        if !reached.contains(id) {
            wrong.push(format!("{said}: Tab never reaches {name}"));
        }
    }
}

fn walk_all(size: (f32, f32, f32)) {
    let mut wrong = Vec::new();
    for screen in SCREENS {
        for lang in [Lang::En, Lang::PtBr] {
            for look in [Look::Dark, Look::Light, Look::schemes()[0]] {
                walk(State::Plain(screen), lang, look, size, &mut wrong);
            }
        }
    }
    let count = wrong.len();
    wrong.truncate(60);
    assert!(count == 0, "{count} findings, the first:\n{}", wrong.join("\n"));
}

#[test]
fn tab_reaches_everything_and_comes_round_at_1120_by_720() {
    walk_all(KEYBOARD_WINDOWS[0]);
}

#[test]
fn tab_reaches_everything_and_comes_round_at_640_by_400() {
    walk_all(KEYBOARD_WINDOWS[1]);
}

/// Presses a key that acts, and lets the window come to rest.
fn press(window: &mut Window, key: egui::Key) {
    window.key(key);
    window.draw();
}

#[test]
fn a_journey_by_keyboard_alone() {
    for size in KEYBOARD_WINDOWS {
        for lang in [Lang::En, Lang::PtBr] {
            let said = format!("{}x{} {}", size.0, size.1, lang.tag());
            let mut shown = show(State::Plain(Screen::Space), 3, lang, Look::Dark, size);
            let view = |f: &Fixture| f.core.shared.lock().unwrap().view;
            shown.window.draw();
            // The 8 screens: Tab to the navigation, then Right from each to the next.
            let first = shown.window.widgets.iter().find(|w| w.role == Role::Tab && w.selected == Some(true)).expect("the screen in use").rect;
            shown.window.tab_to(first.center());
            let mut seen = vec![view(&shown.f)];
            for _ in 1..8 {
                press(&mut shown.window, egui::Key::ArrowRight);
                seen.push(view(&shown.f));
            }
            use View::*;
            assert_eq!(seen, [Space, Growth, Explain, Plan, Quarantine, System, Programs, Agent], "{said}");
            press(&mut shown.window, egui::Key::ArrowRight);

            shown.window.tab_to_named(lang.t(Msg::SettingsTitle));
            press(&mut shown.window, egui::Key::Enter);
            assert!(view(&shown.f) == Settings, "{said}: the gear opens Settings");
            shown.window.tab_to_named(lang.t(Msg::SettingsBack));
            press(&mut shown.window, egui::Key::Enter);
            assert!(view(&shown.f) == Space, "{said}: back from Settings");

            press(&mut shown.window, egui::Key::F1);
            assert!(shown.window.app.assistant() != Layout::Closed, "{said}: F1 opens");
            press(&mut shown.window, egui::Key::F1);
            assert!(shown.window.app.assistant() == Layout::Closed, "{said}: F1 closes");
            drop(shown);

            let mut shown = show(State::Plain(Screen::Plan), 3, lang, Look::Dark, size);
            shown.window.draw();
            let row = shown.window.rows().first().expect("a row").clone();
            shown.window.tab_to_named(&row.text);
            press(&mut shown.window, egui::Key::Enter);
            assert_eq!(shown.window.widget(&row.text).expanded, Some(true), "{said}: the row opens");
            drop(shown);

            // A request with rows unseen: the focus stays on its answer while the list is read to
            // the end and the sign over the answers goes.
            let mut shown = show(State::DeleteUnseen, 17, lang, Look::Dark, size);
            shown.window.draw();
            // Back from nowhere is the last stop: Reject, while Approve is off.
            tab(&mut shown.window, true);
            let reject = shown.window.focused().expect("a focus");
            let at = shown.window.widget(lang.t(Msg::AppReject)).rect.center();
            assert!((shown.window.rect_of(reject).center() - at).length() < 1.0, "{said}: Shift+Tab is not at Reject");
            let unseen = |f: &Fixture| f.card().expect("open").seen.unseen();
            assert!(unseen(&shown.f) > 0, "{said}: every row was seen");
            for _ in 0..30 {
                press(&mut shown.window, egui::Key::PageDown);
            }
            assert_eq!(unseen(&shown.f), 0, "{said}");
            assert_eq!(shown.window.focused(), Some(reject), "{said}: the focus left Reject as the sign went");
            press(&mut shown.window, egui::Key::Enter);
            let agent = shown.agent.as_mut().expect("the agent");
            let answer = agent.result().expect("an answer");
            assert_eq!(answer["status"], "rejected", "{said}: {answer}");
            assert!(shown.f.card().is_none(), "{said}: the request is closed");
        }
    }
}
