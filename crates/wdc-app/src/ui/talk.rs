//! The conversation with the agent in the assistant's panel: what the person writes, what the
//! agent says, and the field. The agent's words are outside text: plain, in a bubble under its
//! writer's name, and nothing that acts is made of them. Nothing here approves anything.

use std::sync::Arc;

use eframe::egui::{
    self, accesskit, accesskit::Role, pos2, vec2, Event, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
};
use eframe::egui::text::{CCursorRange, LayoutJob};
use eframe::egui::text_selection::LabelSelectionState;
use wdc_core::fmt::disturbs;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::talk::{Entry, From, Phase, Refused, Sent, MOST_TEXT};

use super::ask;
use super::kit::widgets::{Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use super::shared::second_click;
use crate::core::notice::shown_name;
use crate::core::talk::Snapshot;
use crate::core::AppCore;

/// The field's one id, so that its cursor and selection are kept.
pub(super) fn field_id() -> egui::Id {
    egui::Id::unique("talk-field")
}

fn say_id(entry: u64) -> egui::Id {
    egui::Id::unique(("talk-said", entry))
}

/// The most rows of the field before it scrolls.
const MOST_ROWS: usize = 4;
/// What the field's box keeps over and under its text.
const FIELD_PAD: f32 = 5.0;
/// What it keeps at the left and at the right.
fn field_side(d: Density) -> i8 {
    d.pick(8, 8, 6)
}
/// The room between the composer's parts.
const BETWEEN: f32 = 4.0;

/// What the conversation keeps between frames.
#[derive(Default)]
pub(super) struct Talking {
    draft: String,
    /// The field's cursor and selection, as they were when it last had the focus.
    cursor: Option<CCursorRange>,
    had_focus: bool,
    /// The empty field has just been given text: the next frame scrolls to its cursor.
    reveal: bool,
    /// An input method is composing: its Enter sends nothing.
    composing: bool,
    refusal: Option<Msg>,
    /// The latest reply the panel showed.
    seen: u64,
    /// The replies after this one are announced: those that come while it is drawn.
    live_after: u64,
    drawn: bool,
    listen_copied: bool,
    stopped_copied: bool,
    /// Whether it held the panel open in the latest frame.
    pub was_pending: bool,
}

/// Whether there is a conversation to have: an agent is connected and has waited for a message.
pub(super) fn talking(talk: &Snapshot) -> bool {
    #[allow(unused_mut)]
    let mut on = talk.name.is_some();
    // GUARD-BEGIN(talk-never)
    on &= talk.phase != Phase::Never;
    // GUARD-END(talk-never)
    on
}

fn latest_reply(talk: &Snapshot) -> u64 {
    talk.entries.iter().filter(|e| matches!(e.from, From::Agent(_))).map(|e| e.id).max().unwrap_or(0)
}

/// An agent is always called one, so that no name reads as the person or the app.
pub(super) fn writer(lang: Lang, name: &str) -> String {
    let name = shown_name(name);
    if name.trim().is_empty() {
        return lang.t(Msg::TalkAgent).to_string();
    }
    #[allow(unused_mut, unused_assignments)]
    let mut writer = name.clone();
    // GUARD-BEGIN(talk-name)
    writer = lang.fmt(Msg::TalkAgentNamed, &[("name", &name)]);
    // GUARD-END(talk-name)
    writer
}

/// The person's own words as the panel draws them: nothing in them reorders or leaves them.
fn drawn_words(text: &str) -> String {
    let keeps = |c: char| c == '\n' || matches!(c, '\u{200c}' | '\u{200d}') || !disturbs(c);
    text.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|&c| keeps(c)).collect()
}

fn font(style: Text, d: Density) -> egui::FontId {
    let mut font = style.font(d);
    if d != Density::Tiny {
        font.size = font.size.max(14.0);
    }
    font
}

/// The line under a message of the person.
fn state_font() -> egui::FontId {
    let mut font = Text::Small.font(Density::Regular);
    font.size = 13.0;
    font
}

fn heading_line(ui: &mut Ui, text: &str, font: egui::FontId, colour: egui::Color32) -> egui::Response {
    let words = egui::RichText::new(text).font(font).color(colour);
    ui.add(egui::Label::new(words).wrap().selectable(false))
}

fn announced(ui: &Ui, id: egui::Id) {
    ui.ctx().accesskit_node_builder(id, |n| n.set_live(accesskit::Live::Polite));
}

/// "Talking with <name>" and what the agent does, in words.
pub(super) fn header(ui: &mut Ui, lang: Lang, d: Density, talk: &Snapshot, paused: bool, pinned: bool) {
    let p = Palette::of(ui);
    let Some(name) = &talk.name else { return };
    let with = lang.fmt(Msg::TalkWith, &[("writer", &writer(lang, name))]);
    heading_line(ui, &with, font(Text::Strong, d), p.text);
    if talk.phase == Phase::Stopped {
        if !pinned {
            stopped_line(ui, lang, d);
        }
        return;
    }
    let state = match talk.phase {
        _ if paused => Msg::TalkPaused,
        Phase::Working => Msg::TalkWorking,
        Phase::Listening | Phase::Never | Phase::Stopped => Msg::TalkListening,
    };
    let shown = heading_line(ui, lang.t(state), font(Text::Body, d), p.text_2);
    announced(ui, shown.id);
}

/// The header's state of an agent that stopped listening. The notice under it is what a screen
/// reader hears announced, so this one is not.
pub(super) fn stopped_line(ui: &mut Ui, lang: Lang, d: Density) {
    let p = Palette::of(ui);
    heading_line(ui, lang.t(Msg::TalkHeaderStopped), font(Text::Body, d), p.amber);
}

/// What a state line says under a message of the person.
fn state_of(sent: Sent, talk: &Snapshot, paused: bool) -> Option<Msg> {
    let stopped = talk.name.is_some() && talk.phase == Phase::Stopped;
    match sent {
        Sent::Waiting if stopped => Some(Msg::TalkWaitingStopped),
        Sent::Waiting if paused => Some(Msg::TalkWaitingPaused),
        // Connected is not listening.
        Sent::Waiting if talk.name.is_some() && talk.phase == Phase::Never => Some(Msg::TalkWaitingNever),
        Sent::Waiting => Some(Msg::TalkWaiting),
        Sent::NoAnswer => Some(Msg::TalkNoAnswer),
        Sent::NotDelivered => Some(Msg::TalkNotDelivered),
        Sent::Given | Sent::Answered => None,
    }
}

/// What a press under a message did.
pub(super) enum Did {
    Nothing,
    /// The panel changed under the pointer: a second click answers nothing.
    Changed,
}

impl Talking {
    /// The panel went: all but the person's words and what it showed starts afresh.
    pub(super) fn forget(&mut self) {
        #[allow(unused_variables)]
        let draft = std::mem::take(&mut self.draft);
        *self = Talking { cursor: self.cursor, seen: self.seen, ..Default::default() };
        // GUARD-BEGIN(talk-draft)
        self.draft = draft;
        // GUARD-END(talk-draft)
    }

    /// The panel is drawn in this frame.
    pub(super) fn shown(&mut self, talk: &Snapshot) {
        let latest = latest_reply(talk);
        if !std::mem::replace(&mut self.drawn, true) {
            self.live_after = latest;
        }
        self.seen = self.seen.max(latest);
    }

    pub(super) fn not_shown(&mut self) {
        (self.drawn, self.had_focus, self.composing) = (false, false, false);
    }

    /// The replies the person has not seen.
    pub(super) fn new_replies(&self, talk: &Snapshot) -> usize {
        talk.entries.iter().filter(|e| matches!(e.from, From::Agent(_)) && e.id > self.seen).count()
    }

    /// Whether something is under way that the panel does not close on by itself.
    pub(super) fn pending(&self, talk: &Snapshot) -> bool {
        !self.draft.is_empty() || talk.entries.iter().any(|e| matches!(e.sent(), Some(Sent::Waiting | Sent::Given)))
    }

    /// These messages and replies, oldest first. Returns whether a button under one was pressed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn history(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        d: Density,
        core: &Arc<AppCore>,
        talk: &Snapshot,
        entries: &[Entry],
        paused: bool,
        ids: &mut Vec<egui::Id>,
    ) -> Did {
        let mut did = Did::Nothing;
        let gap = d.pick(8.0, 6.0, 4.0);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (n, entry) in entries.iter().enumerate() {
                if n > 0 {
                    ui.add_space(gap);
                }
                self.entry(ui, lang, d, talk, entry, paused);
                if entry.sent() != Some(Sent::NotDelivered) {
                    continue;
                }
                if let Some(name) = &talk.name {
                    let text = lang.fmt(Msg::TalkSendTo, &[("writer", &writer(lang, name))]);
                    if button(ui, d, ("send-to", entry.id), Kind::Secondary, Icon::Say, &text, ids) {
                        core.send_again(entry.id);
                        did = Did::Changed;
                    }
                }
                if button(ui, d, ("discard", entry.id), Kind::Secondary, Icon::Close, lang.t(Msg::TalkDiscard), ids) {
                    core.discard(entry.id);
                    did = Did::Changed;
                }
            }
        });
        did
    }

    fn entry(&self, ui: &mut Ui, lang: Lang, d: Density, talk: &Snapshot, entry: &Entry, paused: bool) {
        let p = Palette::of(ui);
        let (who, said, words, you) = match &entry.from {
            From::Agent(name) => {
                let who = writer(lang, name);
                let said = lang.fmt(Msg::TalkSaid, &[("writer", &who)]);
                (who, said, entry.text.clone(), false)
            }
            From::You(_) => (lang.t(Msg::TalkYou).to_string(), lang.t(Msg::TalkYouSaid).to_string(), drawn_words(&entry.text), true),
        };
        let width = ui.available_width();
        let side = |size: egui::Vec2, row: Rect| {
            let left = if you { row.right() - size.x } else { row.left() };
            Rect::from_min_size(pos2(left, row.top()), size)
        };
        // Who wrote it, told by place and name, not by colour alone.
        let name = ui.painter().layout(who, font(Text::Strong, d), p.text_2, width);
        let (row, _) = ui.allocate_exact_size(vec2(width, name.size().y), Sense::hover());
        let at = side(name.size(), row);
        ui.painter().galley(at.min, name, p.text_2);

        let pad = vec2(d.pick(10.0, 8.0, 6.0), d.pick(7.0, 5.0, 3.0));
        let most = (width * 0.9).floor();
        let ink = if you { p.on_current } else { p.text };
        let job = LayoutJob::simple(words.clone(), font(Text::Body, d), ink, (most - 2.0 * pad.x).max(1.0));
        let galley = ui.painter().layout_job(job);
        let size = (galley.size() + 2.0 * pad).ceil();
        let (row, _) = ui.allocate_exact_size(vec2(width, size.y), Sense::hover());
        let bubble = side(size, row);
        let response = ui.interact(bubble, say_id(entry.id), Sense::click_and_drag() - Sense::FOCUSABLE);
        let spoken = format!("{said} {words}");
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &spoken));
        ui.ctx().accesskit_node_builder(response.id, |n| {
            n.remove_action(accesskit::Action::Click);
            if !you && entry.id > self.live_after {
                n.set_live(accesskit::Live::Polite);
            }
        });
        // Made whether it shows or not: a child takes an id, and the ids after it stay.
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(bubble));
        if ui.is_rect_visible(bubble) {
            let (fill, edge) = if you { (p.current.fill, p.current.edge) } else { (p.bg, p.border) };
            ui.painter().rect(bubble, 10.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
            inside.set_clip_rect(bubble.intersect(ui.clip_rect()));
            LabelSelectionState::label_text_selection(&inside, &response, bubble.min + pad, galley, ink, Stroke::NONE);
        }
        if let Some(state) = entry.sent().and_then(|s| state_of(s, talk, paused)) {
            let line = ui.painter().layout(lang.t(state).to_string(), state_font(), p.text_3, width);
            let (row, shown) = ui.allocate_exact_size(vec2(width, line.size().y), Sense::hover());
            shown.widget_info(|| WidgetInfo::labeled(Role::Label, true, lang.t(state)));
            ui.painter().galley(side(line.size(), row).min, line, p.text_3);
        }
    }

    /// The agent stopped waiting: a bordered notice with the sentence to call it again.
    pub(super) fn stopped_notice(&mut self, ui: &mut Ui, lang: Lang, d: Density, ids: &mut Vec<egui::Id>) {
        let p = Palette::of(ui);
        egui::Frame::new()
            .stroke(Stroke::new(1.5, p.amber))
            .corner_radius(10.0)
            .inner_margin(d.pick(10.0, 8.0, 6.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = d.pick(8.0, 6.0, 4.0);
                let shown = heading_line(ui, lang.t(Msg::TalkStopped), font(Text::Body, d), p.text);
                announced(ui, shown.id);
                let sentence = lang.t(Msg::TalkListenSentence);
                ask::card(ui, font(Text::Body, d), d, sentence);
                let copy = if self.stopped_copied { Msg::AskCopied } else { Msg::AskCopy };
                let icon = if self.stopped_copied { Icon::Check } else { Icon::Copy };
                if button(ui, d, ("stopped", 0), Kind::Primary, icon, lang.t(copy), ids) {
                    ui.ctx().copy_text(sentence.to_string());
                    self.stopped_copied = true;
                }
            });
    }

    /// The box of the sentence that asks a connected agent to listen.
    pub(super) fn listen_box(&mut self, ui: &mut Ui, lang: Lang, d: Density, heading: egui::FontId) -> egui::Response {
        ask::ask_box(ui, lang, d, ask::LISTEN, lang.t(Msg::TalkListenSentence), &mut self.listen_copied, heading, true)
    }

    /// The most rows the field may have where `room` is left for it.
    fn rows_that_fit(ui: &Ui, d: Density, room: f32) -> usize {
        let row = ui.fonts_mut(|f| f.row_height(&font(Text::Body, d)));
        (((room - 2.0 * FIELD_PAD) / row).floor() as usize).clamp(1, MOST_ROWS)
    }

    fn note(&self) -> Option<Msg> {
        self.refusal.or_else(|| (self.draft.chars().count() >= MOST_TEXT).then_some(Msg::TalkAtLimit))
    }

    fn send_button<'a>(lang: Lang, d: Density) -> Button<'a> {
        Button { large: true, ..Button::new(Kind::Primary, Icon::Say, lang.t(Msg::TalkSend), d) }
    }

    fn lines(&self, ui: &Ui, lang: Lang, d: Density, width: f32) -> Vec<Arc<egui::Galley>> {
        let p = Palette::of(ui);
        let lay = |msg: Msg, colour| ui.painter().layout(lang.t(msg).to_string(), font(Text::Body, d), colour, width);
        let note = self.note().map(|m| lay(m, p.amber));
        note.into_iter().chain([lay(Msg::TalkApprovesNothing, p.text_2)]).collect()
    }

    /// The field's width beside Send, and its height for the draft, of `most` rows at the most
    /// and never less than Send's; then Send's size, and the height of the rows.
    fn field_size(&self, ui: &Ui, lang: Lang, d: Density, width: f32, most: usize) -> (egui::Vec2, egui::Vec2, f32) {
        let send = Self::send_button(lang, d).measure(ui, width);
        let field = (width - send.x - 6.0).max(40.0);
        let font = font(Text::Body, d);
        let row = ui.fonts_mut(|f| f.row_height(&font));
        let inner = (field - 2.0 * f32::from(field_side(d)) - super::kit::gutter()).max(1.0);
        let rows = ui.painter().layout(self.draft.clone(), font, egui::Color32::PLACEHOLDER, inner).rows.len();
        let text = rows.clamp(1, most) as f32 * row;
        (vec2(field, (text + 2.0 * FIELD_PAD).ceil().max(send.y)), send, text)
    }

    /// The height the field, Send and the lines under them take, `room` being all there is.
    pub(super) fn composer_height(&self, ui: &Ui, lang: Lang, d: Density, width: f32, room: f32) -> (f32, usize) {
        let lines: f32 = self.lines(ui, lang, d, width).iter().map(|g| g.size().y + BETWEEN).sum();
        let most = Self::rows_that_fit(ui, d, room - lines - d.pick(90.0, 60.0, 30.0));
        let (field, _, _) = self.field_size(ui, lang, d, width, most);
        (field.y + lines, most)
    }

    /// The field, Send and what is under them. Returns whether a message went.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn composer(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        d: Density,
        core: &Arc<AppCore>,
        most: usize,
        wants_focus: bool,
        ids: &mut Vec<egui::Id>,
    ) -> bool {
        let p = Palette::of(ui);
        let id = field_id();
        ids.push(id);
        let width = ui.available_width();
        let (field, send_size, text) = self.field_size(ui, lang, d, width, most);
        let (row, _) = ui.allocate_exact_size(vec2(width, field.y), Sense::hover());
        let outer = Rect::from_min_size(pos2(row.left(), row.bottom() - field.y), field);

        // As it was before what was pressed above could ask for the focus: that press is not
        // also a message.
        let was_focused = ui.memory(|m| m.has_focus(id));
        if wants_focus {
            ui.memory_mut(|m| m.request_focus(id));
            ui.ctx().request_repaint();
        }
        let focused = ui.memory(|m| m.has_focus(id));
        let enter = self.enter(ui, was_focused);
        // It collapses a selection while the field is elsewhere: it is put back with the focus.
        if focused && !self.had_focus {
            if let Some(range) = self.cursor {
                let mut state = egui::widgets::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                state.cursor.set_char_range(Some(range));
                state.store(ui.ctx(), id);
            }
        }

        ui.painter().rect_filled(outer, 8.0, p.bg);
        // The rows stand in the middle of a box that is taller than them. What is around them is
        // the field's own margin, not the box's, so that a press anywhere in the box is the
        // field's.
        let spare = (outer.height() - text).max(0.0);
        let top = (spare / 2.0).floor();
        let side = field_side(d);
        let around = egui::Margin { left: side, right: side, top: top as i8, bottom: (spare - top).floor() as i8 };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(outer).id_salt("talk-field-box"));
        // Nothing moves and nothing blinks: a waiting panel draws no frames.
        child.visuals_mut().text_cursor.blink = false;
        let before = self.draft.clone();
        let scroll = egui::ScrollArea::vertical().id_salt("talk-field-scroll").auto_shrink([false, false]).max_height(outer.height());
        let reveal = std::mem::take(&mut self.reveal);
        let output = super::kit::scroll(&mut child, scroll, |ui| {
            // One row, ending in a sign where the field is too narrow for it: left to itself the
            // hint would wrap out of the box.
            let mut hint = LayoutJob::simple_singleline(lang.t(Msg::TalkHint).to_string(), font(Text::Body, d), p.text_3);
            hint.wrap = egui::text::TextWrapping::truncate_at_width(ui.available_width() - 2.0 * f32::from(side));
            let hint = ui.painter().layout_job(hint);
            let output = egui::TextEdit::multiline(&mut self.draft)
                .id(id)
                .font(font(Text::Body, d))
                .text_color(p.text)
                .frame(egui::Frame::NONE.inner_margin(around))
                .desired_width(ui.available_width())
                .desired_rows(1)
                .hint_text(hint)
                .char_limit(MOST_TEXT)
                .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter))
                .show(ui);
            if let Some(range) = output.state.cursor.char_range().filter(|_| reveal) {
                let at = output.galley.pos_from_cursor(range.primary).translate(output.galley_pos.to_vec2());
                ui.scroll_to_rect_animation(at, None, egui::style::ScrollAnimation::none());
                ui.ctx().request_repaint();
            }
            output
        })
        .inner;
        if let Some((at, _)) = self.draft.char_indices().nth(MOST_TEXT) {
            self.draft.truncate(at);
        }
        // The frame that takes a paste into the empty field is laid out as the hint is, so the
        // view stays at its first line: one more frame goes to the cursor.
        if before.is_empty() && !self.draft.is_empty() {
            self.reveal = true;
            ui.ctx().request_repaint();
        }
        if self.draft != before {
            self.refusal = None;
        }
        ui.ctx().accesskit_node_builder(id, |n| n.set_label(lang.t(Msg::TalkField)));
        let response = &output.response.response;
        let has = response.has_focus();
        // Where the pointer put the cursor stands. A focus that came in this frame by another
        // way waits for the next, which puts the kept selection back.
        let pointed = response.is_pointer_button_down_on() || response.clicked() || response.dragged();
        self.had_focus = has && (focused || pointed);
        if self.had_focus {
            self.cursor = output.state.cursor.char_range();
        } else if has {
            ui.ctx().request_repaint();
        }
        let edge = if has { Stroke::new(2.0, p.focus) } else { Stroke::new(1.0, p.outline) };
        ui.painter().rect_stroke(outer, 8.0, edge, StrokeKind::Inside);

        let at = Rect::from_min_size(pos2(row.right() - send_size.x, row.bottom() - send_size.y), send_size);
        let mut button = Self::send_button(lang, d);
        button.size = Some(send_size);
        let mut beside = ui.new_child(egui::UiBuilder::new().max_rect(at).id_salt("talk-send"));
        let send = beside.add(button);
        ids.push(send.id);
        let clicked = send.clicked() && !second_click(ui, &send);

        let mut went = false;
        if (enter || clicked) && !self.draft.trim().is_empty() {
            match core.write_to_agent(&self.draft) {
                Ok(_) => {
                    self.draft.clear();
                    (self.cursor, self.refusal, self.had_focus) = (None, None, false);
                    went = true;
                }
                Err(why) => {
                    self.refusal = Some(match why {
                        Refused::Empty => Msg::TalkNoSession,
                        Refused::TooLong => Msg::TalkTooLong,
                        Refused::NoSession => Msg::TalkNoSession,
                        Refused::Full => Msg::TalkFull,
                    })
                }
            }
            ui.ctx().request_repaint();
        }
        if clicked {
            ui.memory_mut(|m| m.request_focus(id));
            ui.ctx().request_repaint();
        }
        for line in self.lines(ui, lang, d, width) {
            ui.add_space(BETWEEN);
            let (rect, shown) = ui.allocate_exact_size(vec2(width, line.size().y), Sense::hover());
            let text = line.job.text.clone();
            shown.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
            ui.painter().galley(rect.min, line, p.text_2);
        }
        went
    }

    /// Takes a plain Enter in the focused field, and says whether it sends: once for a press, and
    /// not the one that ends what an input method composes. Shift+Enter is left to the field.
    fn enter(&mut self, ui: &Ui, focused: bool) -> bool {
        let mut composing = self.composing && focused;
        let mut block = composing;
        ui.input(|i| {
            for event in &i.events {
                match event {
                    Event::Ime(egui::ImeEvent::Preedit { text, .. }) => {
                        composing = !text.is_empty();
                        block |= composing;
                    }
                    Event::Ime(egui::ImeEvent::Commit(_)) => {
                        composing = false;
                        block = true;
                    }
                    _ => {}
                }
            }
        });
        self.composing = composing;
        // Only where the person is writing: an Enter that presses anything else sends nothing.
        #[allow(unused_mut, unused_assignments)]
        let mut theirs = true;
        // GUARD-BEGIN(talk-balloon)
        theirs = focused;
        // GUARD-END(talk-balloon)
        let mut send = false;
        if theirs {
            ui.input_mut(|i| {
                i.events.retain(|e| match e {
                    Event::Key { key: egui::Key::Enter, pressed: true, repeat, modifiers, .. } if modifiers.is_none() => {
                        send |= !*repeat && !block;
                        false
                    }
                    _ => true,
                })
            });
        }
        send
    }
}

/// A button of the conversation, at the right.
fn button(ui: &mut Ui, d: Density, salt: (&str, u64), kind: Kind, icon: Icon, text: &str, ids: &mut Vec<egui::Id>) -> bool {
    let button = Button { large: true, ..Button::new(kind, icon, text, d) };
    let size = button.measure(ui, ui.available_width());
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y + 2.0), Sense::hover());
    let at = Rect::from_min_size(pos2(row.right() - size.x, row.top() + 2.0), size);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at).id_salt(salt));
    let response = child.add(Button { size: Some(size), ..button });
    ids.push(response.id);
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    response.clicked() && !second_click(ui, &response)
}
