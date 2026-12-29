//! The tips of the navigation: resting on a destination, or reaching it by keyboard, shows a
//! small card right above it, with a drawing that explains the screen and plays once, the
//! screen's name and one sentence. Never where the person decides.
//!
//! The tile "Help" beside the navigation has a tip of one line under the same rules.
//!
//! The navigation reports its destinations ([`Tips::item`]) and hands Escape over
//! ([`Tips::escape`]); the window calls [`Tips::show`] once, after everything else is drawn.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, pos2, vec2, Align2, Color32, Galley, Rect, Shape, Stroke, StrokeKind};
use wdc_core::i18n::{Lang, Msg};

use super::frame::{destination_id, DESTINATIONS};
use super::kit::fonts::Weight;
use super::kit::{Density, Palette};
use super::tips_art;
use crate::core::{AppCore, View};

/// Seconds the pointer rests on a destination before its tip shows, and seconds after a tip
/// was up in which the next one shows at once.
const REST: f64 = 0.25;
/// Seconds a drawing takes; in the first `RISE_IN` of them the card fades and rises `RISE`.
const PLAY: f64 = 1.2;
const RISE_IN: f64 = 0.13;
const RISE: f32 = 4.0;
/// From the card's foot to its destination's top, and the tail that points across it.
const GAP: f32 = 7.0;
const TAIL: f32 = 6.0;

/// The place of the tile "Help" after the eight destinations.
pub(super) const TILE_TIP: usize = 8;
const ITEMS: usize = TILE_TIP + 1;

/// The widget of the item `n`.
fn id_of(n: usize) -> egui::Id {
    if n == TILE_TIP {
        super::assistant::tile_id()
    } else {
        destination_id(DESTINATIONS[n].0)
    }
}

/// The sentence of each destination, in the navigation's order.
const SENTENCES: [Msg; 8] = [
    Msg::TipSpace,
    Msg::TipGrowth,
    Msg::TipExplain,
    Msg::TipPlan,
    Msg::TipQuarantine,
    Msg::TipSystem,
    Msg::TipPrograms,
    Msg::TipAgent,
];

/// What the destination `n` says of its screen: its tip's sentence, and its description for
/// assistive technology whether a tip is up or not.
pub(super) fn sentence(n: usize) -> Msg {
    if n == TILE_TIP {
        Msg::AssistHint
    } else {
        SENTENCES[n]
    }
}

/// A destination as this frame drew it.
#[derive(Clone, Copy)]
struct Item {
    rect: Rect,
    pointed: bool,
    clicked: bool,
}

/// The tip that is up.
#[derive(Clone, Copy)]
struct Up {
    item: usize,
    /// It came with the keyboard's focus, and leaves with it.
    keys: bool,
    since: f64,
    /// Its drawing has ended: it stays at its final frame.
    done: bool,
}

/// What a tip looked like, for the tests.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
    pub item: usize,
    /// The card, without its tail, where it ends.
    pub card: Rect,
    /// The tip of its tail.
    pub tail: egui::Pos2,
    /// The drawing's plate, where there is one.
    pub plate: Option<Rect>,
}

pub(super) struct Tips {
    items: [Option<Item>; ITEMS],
    up: Option<Up>,
    /// The destination the pointer rests on, and since when it has waited for its tip.
    over: Option<usize>,
    wait: Option<f64>,
    /// When a tip was last up.
    up_at: f64,
    /// The destination under the pointer that shows nothing until the pointer leaves it.
    mute: Option<usize>,
    /// The destination that had the focus in the last frame.
    focus: Option<usize>,
    /// Frames drawn, and the one of the latest Tab or arrow press.
    frame: u64,
    key_frame: Option<u64>,
    touch: bool,
    /// Escape closed a tip and is still held: its repeats are nobody's.
    held_escape: bool,
    /// What had the focus while the tip was up: Escape takes it away before anything is drawn.
    kept_focus: Option<egui::Id>,
    #[cfg(test)]
    last: Option<Shown>,
}

impl Default for Tips {
    fn default() -> Tips {
        Tips {
            items: [None; ITEMS],
            up: None,
            over: None,
            wait: None,
            up_at: f64::NEG_INFINITY,
            mute: None,
            focus: None,
            frame: 0,
            key_frame: None,
            touch: false,
            held_escape: false,
            kept_focus: None,
            #[cfg(test)]
            last: None,
        }
    }
}

/// Whether the person is deciding, or reading what a decision did.
pub(super) fn decision(core: &AppCore) -> bool {
    {
        let s = core.shared.lock().unwrap();
        match s.view {
            View::Plan if s.approval.approval.is_some() || s.approval.last_apply.is_some() => return true,
            View::Plan => {}
            View::Quarantine => return s.quarantine.confirm.is_some(),
            _ => return false,
        }
    }
    core.running().is_some()
}

impl Tips {
    pub(super) fn item(&mut self, n: usize, response: &egui::Response) {
        self.items[n] = Some(Item { rect: response.rect, pointed: response.contains_pointer(), clicked: response.clicked() });
    }

    /// Takes Escape while a tip is up: it closes the tip and does nothing else, and the focus
    /// stays where it was, for as long as the key is held. Before any screen reads the key.
    pub(super) fn escape(&mut self, ctx: &egui::Context) {
        let repeated = self.take_repeats(ctx);
        let closed = self.up.is_some() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if closed {
            self.close(ctx.input(|i| i.time));
            self.mute = self.mute.or(self.over);
            self.held_escape = true;
        }
        // egui lets the focus go at each press, a repeat too.
        if let Some(id) = self.kept_focus.filter(|_| closed || repeated) {
            ctx.memory_mut(|m| m.request_focus(id));
        }
    }

    /// Removes the repeats of the Escape that closed a tip, and says whether there were any.
    fn take_repeats(&mut self, ctx: &egui::Context) -> bool {
        if !self.held_escape {
            return false;
        }
        ctx.input_mut(|i| {
            let mut repeated = false;
            i.events.retain(|e| match e {
                egui::Event::Key { key: egui::Key::Escape, pressed, repeat, .. } => {
                    // A release or a new press ends it, also inside one frame. A release that
                    // never arrived is covered: the next press is a new one, not a repeat.
                    self.held_escape &= *pressed && *repeat;
                    repeated |= self.held_escape;
                    !self.held_escape
                }
                _ => true,
            });
            repeated
        })
    }

    fn hide(&mut self, now: f64) {
        if self.up.take().is_some() {
            self.up_at = now;
        }
    }

    fn close(&mut self, now: f64) {
        self.hide(now);
        self.wait = None;
    }

    /// One card at most: this one takes the place of any other, and keeps the clock where it is
    /// of the same destination.
    fn raise(&mut self, item: usize, keys: bool, now: f64) {
        match &mut self.up {
            Some(up) if up.item == item => up.keys = keys,
            up => *up = Some(Up { item, keys, since: now, done: false }),
        }
    }

    /// Follows the pointer and the focus, and paints the tip that is up. `decided` is whether
    /// what this frame drew is a decision: the navigation may have changed the view since.
    pub(super) fn show(&mut self, ctx: &egui::Context, lang: Lang, core: &Arc<AppCore>, decided: bool) {
        self.frame += 1;
        #[cfg(test)]
        {
            self.last = None;
        }
        let items = std::mem::take(&mut self.items);
        self.follow(ctx, core, &items, decided);
        let up = self.up.and_then(|up| items[up.item].map(|item| (up, item)));
        match up {
            Some((up, item)) => {
                self.paint(ctx, lang, core, up, item.rect);
                self.kept_focus = ctx.memory(|m| m.focused());
            }
            None => self.up = None,
        }
    }

    fn follow(&mut self, ctx: &egui::Context, core: &Arc<AppCore>, items: &[Option<Item>; ITEMS], decided: bool) {
        let (now, down, keyed, touched, moved) = ctx.input(|i| {
            // The raw events: the navigation consumes its arrows before this.
            let events = &i.raw.events;
            let keyed = events.iter().any(|e| {
                use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Tab};
                matches!(e, egui::Event::Key { key: Tab | ArrowDown | ArrowLeft | ArrowRight | ArrowUp, pressed: true, .. })
            });
            let touched = events.iter().any(|e| matches!(e, egui::Event::Touch { .. }));
            let moved = events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_)));
            (i.time, i.pointer.any_down() || i.pointer.any_pressed(), keyed, touched, moved)
        });
        if keyed {
            self.key_frame = Some(self.frame);
        }
        if touched {
            self.touch = true;
        } else if moved {
            self.touch = false;
        }
        let mut quiet = ctx.any_popup_open() || egui::Popup::is_any_open(ctx);
        // A window without the focus, so maybe behind another, has no tip.
        let away = !ctx.input(|i| i.focused);
        quiet |= away;
        // GUARD-BEGIN(tip-decision)
        quiet |= decided || decision(core);
        // GUARD-END(tip-decision)

        let focused = ctx.memory(|m| m.focused());
        let focus = (0..ITEMS).find(|&n| focused == Some(id_of(n)));
        // Shift+Tab and a Tab that wraps arrive a frame after the press.
        let by_keys = self.key_frame.is_some_and(|k| self.frame - k <= 1);
        let gained = focus.filter(|_| focus != self.focus && by_keys);
        // Where only what was drawn was a decision, the focus counts as gained in the next
        // frame, which draws the screen it brought.
        if !decided || decision(core) {
            self.focus = focus;
        }

        let pointed = (0..ITEMS).find(|&n| !self.touch && items[n].is_some_and(|i| i.pointed));
        let clicked = (0..ITEMS).find(|&n| items[n].is_some_and(|i| i.clicked));
        if pointed.is_some() && (clicked == pointed || down || away) {
            self.mute = pointed;
        }
        if self.mute != pointed {
            self.mute = None;
        }
        if quiet || down || clicked.is_some() {
            self.close(now);
        }
        if self.up.is_some_and(|up| up.keys && focus != Some(up.item)) {
            self.hide(now);
        }

        let over = pointed.filter(|_| !quiet && !down && self.mute.is_none());
        if over != self.over {
            self.over = over;
            self.wait = None;
            let lately = self.up.is_some() || now - self.up_at < REST;
            // It goes in the frame the pointer leaves its destination.
            let left = self.up.is_some_and(|up| !up.keys && over != Some(up.item));
            match over {
                Some(n) if lately => self.raise(n, false, now),
                Some(_) => {
                    if left {
                        self.hide(now);
                    }
                    self.wait = Some(now);
                }
                None if left => self.hide(now),
                None => {}
            }
        }

        if let Some(n) = gained.filter(|_| !quiet && !down && clicked.is_none()) {
            self.raise(n, true, now);
            self.wait = None;
            // The pointer's rest is used up: its tip does not come back after this one.
            self.mute = pointed;
        }

        if let (Some(since), Some(n)) = (self.wait, self.over) {
            let rest = REST - (now - since);
            if rest <= 1e-6 {
                self.wait = None;
                self.raise(n, false, now);
            } else {
                // Each frame forgets what was asked of the one before.
                ctx.request_repaint_after(Duration::from_secs_f64(rest));
            }
        }
    }

    fn paint(&mut self, ctx: &egui::Context, lang: Lang, core: &Arc<AppCore>, up: Up, item: Rect) {
        let now = ctx.input(|i| i.time);
        let moves = core.platform.read().motion() && core.prefs().animate_tips;
        let played = (now - up.since) / PLAY;
        let done = up.done || !moves || played >= 1.0;
        if let Some(mine) = &mut self.up {
            mine.done = done;
        }
        let t = if done { 1.0 } else { played as f32 };
        if !done {
            ctx.request_repaint();
        }
        // Half seen already in the first frame.
        let risen = if done { 1.0 } else { super::kit::motion::eased((now - up.since + 1.0 / 60.0) / RISE_IN) };

        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("nav-tip"));
        let mut painter = ctx.layer_painter(layer);
        let p = Palette::of_window(ctx);
        let window = ctx.viewport_rect();
        let d = Density::of(window.width(), window.height());
        let card = Card::lay(&painter, window, item, d, lang, up.item, &p);

        let size = vec2(card.rect.width(), card.rect.height() + TAIL);
        let area = egui::Area::new(layer.id)
            .order(layer.order)
            .fixed_pos(card.rect.min)
            .interactable(false)
            .fade_in(false)
            .constrain(false);
        area.show(ctx, |ui| ui.allocate_space(size));

        // Fading would mix colours of its own into Windows' ones.
        if !p.high_contrast {
            painter.multiply_opacity(risen);
        }
        let rise = vec2(0.0, (1.0 - risen) * RISE);
        let at = card.rect.translate(rise);
        let edge = Stroke::new(1.0, p.border);
        painter.rect(at, d.pick(12.0, 11.0, 9.0), p.raised, edge, StrokeKind::Inside);
        let x = item.center().x;
        let foot = at.bottom() - 1.0;
        let point = pos2(x, at.bottom() + TAIL);
        painter.add(Shape::convex_polygon(vec![pos2(x - TAIL, foot), pos2(x + TAIL, foot), point], p.raised, Stroke::NONE));
        painter.add(Shape::line(vec![pos2(x - TAIL, foot + 0.5), point, pos2(x + TAIL, foot + 0.5)], edge));
        if let Some(plate) = card.plate {
            tips_art::draw(&painter, plate.min + rise, up.item, t, lang, &p);
        }
        if let Some((at, name)) = card.name {
            painter.galley(at + rise, name, p.text);
        }
        painter.galley(card.sentence.0 + rise, card.sentence.1, p.text_2);

        #[cfg(test)]
        {
            self.last = Some(Shown { item: up.item, card: card.rect, tail: pos2(x, card.rect.bottom() + TAIL), plate: card.plate });
        }
    }

    #[cfg(test)]
    pub(super) fn shown(&self) -> Option<Shown> {
        self.last
    }
}

/// Where the parts of a tip stand, where it ends.
struct Card {
    rect: Rect,
    plate: Option<Rect>,
    /// The tile's tip is its sentence alone.
    name: Option<(egui::Pos2, Arc<Galley>)>,
    sentence: (egui::Pos2, Arc<Galley>),
}

impl Card {
    /// The card right above `item`: kept inside the window, with its drawing where there is one.
    fn lay(painter: &egui::Painter, window: Rect, item: Rect, d: Density, lang: Lang, n: usize, p: &Palette) -> Card {
        let margin = d.pick(6.0, 6.0, 4.0);
        let pad = d.pick(8.0, 7.0, 6.0);
        let beside = d.pick(12.0, 8.0, 8.0);
        let between = d.pick(3.0, 3.0, 2.0);
        let widest = d.pick(320.0_f32, 260.0, 240.0).min(window.width() - 2.0 * margin);
        let room = item.top() - GAP - window.top() - margin;
        let words = |width: f32| {
            let lay = |msg: Msg, weight: Weight, size: f32, colour: Color32| {
                painter.layout(lang.t(msg).to_string(), egui::FontId::new(size, weight.family()), colour, width)
            };
            let name = (n != TILE_TIP).then(|| lay(DESTINATIONS[n].2, Weight::Bold, d.pick(15.0, 14.0, 12.5), p.text));
            let sentence = lay(sentence(n), Weight::Regular, d.pick(13.5, 12.5, 11.5), p.text_2);
            let height = name.as_ref().map_or(0.0, |name| name.size().y + between) + sentence.size().y;
            (name, sentence, height)
        };
        let drawn = (d != Density::Tiny && n != TILE_TIP)
            .then(|| {
                let (name, sentence, height) = words(widest - 2.0 * pad - tips_art::PLATE.x - beside);
                let size = vec2(widest, height.max(tips_art::PLATE.y) + 2.0 * pad);
                (size, name, sentence, height)
            })
            .filter(|(size, ..)| size.y <= room);
        let with_drawing = drawn.is_some();
        let (size, name, sentence, height) = drawn.unwrap_or_else(|| {
            let (name, sentence, height) = words(widest - 2.0 * pad);
            let wide = name.as_ref().map_or(0.0, |name| name.size().x).max(sentence.size().x);
            let size = vec2(wide.ceil() + 2.0 * pad, height + 2.0 * pad);
            (size, name, sentence, height)
        });
        let size = size.ceil();
        let left = (item.center().x - size.x / 2.0).min(window.right() - margin - size.x).max(window.left() + margin);
        let min = pos2(left.floor().max(window.left() + margin), (item.top() - GAP - size.y).floor());
        let rect = Align2::LEFT_TOP.anchor_size(min, size);
        let plate = with_drawing.then(|| Rect::from_min_size(pos2(rect.left() + pad, (rect.center().y - tips_art::PLATE.y / 2.0).floor()), tips_art::PLATE));
        let text = plate.map_or(rect.left() + pad, |plate| plate.right() + beside);
        let top = rect.center().y - height / 2.0;
        let under = pos2(text, top + name.as_ref().map_or(0.0, |name| name.size().y + between));
        Card { rect, plate, name: name.map(|name| (pos2(text, top), name)), sentence: (under, sentence) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_has_no_drawing_where_the_height_above_its_item_does_not_hold_it() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::ui::kit::fonts::definitions());
        let window = Rect::from_min_size(egui::Pos2::ZERO, vec2(640.0, 400.0));
        for _ in 0..2 {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                for (top, drawn) in [(340.0, true), (60.0, false)] {
                    let item = Rect::from_min_size(pos2(300.0, top), vec2(60.0, 40.0));
                    let card = Card::lay(ui.painter(), window, item, Density::Compact, Lang::En, 0, &Palette::dark());
                    assert_eq!(card.plate.is_some(), drawn, "{top}: {:?}", card.rect);
                    assert!(window.contains_rect(card.rect), "{:?}", card.rect);
                }
            });
            out.drop_without_applying_deltas();
        }
    }
}
