//! The conversation in the assistant's panel: what it shows in each state, what the person types,
//! what stays through everything, and that the agent's words act on nothing.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, Event, Key, Modifiers, Pos2, Rect};
use serde_json::json;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::link::AgentHandler;
use wdc_core::talk::{Sent, MOST_TEXT};
use wdc_core::tools;
use wdc_testkit::guard_assert;

use crate::core::View;
use crate::platform::{Settings, SystemColors};
use crate::testing::*;
use crate::ui::Layout;

const SIZES: [(f32, f32); 5] = [(1120.0, 720.0), (900.0, 600.0), (640.0, 400.0), (480.0, 300.0), (320.0, 200.0)];
const LANGS: [Lang; 2] = [Lang::En, Lang::PtBr];

fn fixture(name: &str, lang: Lang) -> Fixture {
    let f = Fixture::new(name);
    *f.core.lang.lock().unwrap() = lang;
    f.core.platform.replace(Some(Settings { animations: false, contrast: None, software: false }));
    f
}

fn open(f: &Fixture, width: f32, height: f32) -> Window {
    let mut window = Window::new(f, width, height);
    window.draw();
    window
}

/// The window with the panel open.
fn panel_open(f: &Fixture, width: f32, height: f32) -> Window {
    let mut window = open(f, width, height);
    window.key(Key::F1);
    window.draw();
    window
}

fn listen(f: &Fixture) -> serde_json::Value {
    f.core.wait_asked(&json!({ "do": "ask" })).unwrap()
}

fn reply(f: &Fixture, text: &str) {
    f.core.call_tool(tools::REPLY, &json!({ "text": text }), &AtomicBool::new(false)).unwrap();
}

/// The agent stops waiting and nothing is heard of it.
fn goes_quiet(f: &Fixture) {
    f.core.fake.advance(Duration::from_secs(200));
    f.core.idle();
}

fn field_id() -> egui::Id {
    egui::Id::unique("talk-field")
}

fn field(window: &Window, lang: Lang) -> Option<&Widget> {
    window.find(lang.t(Msg::TalkField))
}

fn draft(window: &Window, lang: Lang) -> String {
    field(window, lang).and_then(|w| w.value.clone()).unwrap_or_else(|| panic!("no field: {:#?}", window.widgets))
}

fn selection(f: &Fixture) -> Option<(usize, usize)> {
    let state = egui::widgets::text_edit::TextEditState::load(&f.core.context(), field_id())?;
    state.cursor.char_range().map(|r| (r.primary.index.0, r.secondary.index.0))
}

fn key_event(key: Key, pressed: bool, repeat: bool, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed, repeat, modifiers }
}

fn type_in(window: &mut Window, text: &str) {
    window.frame(vec![Event::Text(text.to_string())]);
    window.draw();
}

fn chord(window: &mut Window, key: Key, modifiers: Modifiers) {
    window.frame(vec![key_event(key, true, false, modifiers)]);
    window.frame(vec![key_event(key, false, false, modifiers)]);
    window.draw();
}

fn press(window: &mut Window, name: &str) {
    let at = window.widget(name).rect.center();
    window.wait(1.0);
    window.click_at(at);
    window.draw();
}

fn focused_on(window: &Window, name: &str) -> bool {
    let Some(at) = window.find(name).map(|w| w.rect) else { return false };
    window.focused().is_some_and(|id| at.expand(12.0).contains(window.rect_of(id).center()))
}

fn entries(f: &Fixture) -> Vec<(String, Option<Sent>)> {
    f.core.conversation().entries.iter().map(|e| (e.text.clone(), e.sent())).collect()
}

fn writer(lang: Lang, name: &str) -> String {
    format!("{} {name}", lang.t(Msg::TalkAgent))
}

fn said(lang: Lang, name: &str, text: &str) -> String {
    format!("{} {} {text}", writer(lang, name), lang.t(Msg::TalkSaid).replace("{writer} ", ""))
}

fn you_said(lang: Lang, text: &str) -> String {
    format!("{} {text}", lang.t(Msg::TalkYouSaid))
}

fn panel(window: &Window) -> Option<Rect> {
    match window.app.assistant() {
        Layout::Closed => None,
        Layout::Beside(r) | Layout::Over(r) | Layout::Fill(r) | Layout::Docked(r) => Some(r),
    }
}

/// The outline of the field's box, beside Send.
fn field_box(window: &Window, lang: Lang) -> Rect {
    let send = window.widget(lang.t(Msg::TalkSend)).rect;
    window
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if (r.rect.bottom() - send.bottom()).abs() < 1.0 && r.rect.right() < send.left() && r.stroke.width > 0.0 => Some(r.rect),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no box beside Send {send:?}"))
}

/// No two texts of the panel lie over each other, none is cut at a side, and nothing of the
/// screen is under it.
fn clean(window: &Window, said: &str, wrong: &mut Vec<String>) {
    let Some(at) = panel(window) else {
        wrong.push(format!("{said}: no panel"));
        return;
    };
    let ours: Vec<(&str, Rect)> = window
        .painted
        .iter()
        .filter(|p| p.ink.is_positive() && p.clip.intersects(p.ink))
        .filter(|p| at.expand(1.0).contains(p.ink.intersect(p.clip).center()))
        .map(|p| (p.text.as_str(), p.ink.intersect(p.clip)))
        .collect();
    for (n, (a, x)) in ours.iter().enumerate() {
        if x.left() < at.left() - 1.0 || x.right() > at.right() + 1.0 {
            wrong.push(format!("{said}: cut at a side: {a:?} {x:?} {at:?}"));
        }
        for (b, y) in &ours[n + 1..] {
            let shared = x.intersect(*y);
            let icon = |t: &str| t.chars().all(|c| ('\u{e000}'..='\u{f8ff}').contains(&c));
            if shared.width() > 1.0 && shared.height() > 1.0 && !icon(a) && !icon(b) {
                wrong.push(format!("{said}: {a:?} {x:?} over {b:?} {y:?}"));
            }
        }
    }
}

/// The size of every text painted inside `at`; icons are not text.
fn small_texts(window: &Window, at: Rect, lang: Lang) -> Vec<(f32, String)> {
    fn walk(shape: &egui::Shape, at: Rect, out: &mut Vec<(f32, String)>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, at, out)),
            egui::Shape::Text(t) if at.contains(t.visual_bounding_rect().center()) => {
                let icons = crate::ui::kit::fonts::icon_family();
                out.extend(t.galley.job.sections.iter().filter(|s| s.format.font_id.family != icons).map(|s| (s.format.font_id.size, t.galley.job.text.clone())));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    window.shapes.iter().for_each(|s| walk(&s.shape, at, &mut out));
    let states = [Msg::TalkWaiting, Msg::TalkWaitingPaused, Msg::TalkWaitingNever, Msg::TalkWaitingStopped, Msg::TalkNoAnswer, Msg::TalkNotDelivered, Msg::AssistReady].map(|m| lang.t(m));
    out.retain(|(size, text)| *size < if states.contains(&text.as_str()) { 13.0 } else { 14.0 });
    out
}

/// The field and Send are whole inside the window, and Tab reaches both.
fn composer_is_reachable(window: &mut Window, lang: Lang, said: &str, wrong: &mut Vec<String>) {
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    let at = panel(window).unwrap_or(Rect::NOTHING);
    for name in [Msg::TalkField, Msg::TalkSend] {
        let Some(found) = window.find(lang.t(name)).map(|w| w.rect) else {
            wrong.push(format!("{said}: no {name:?}"));
            return;
        };
        if !screen.intersect(at).expand(1.0).contains_rect(found) {
            wrong.push(format!("{said}: {name:?} is not whole: {found:?} {at:?}"));
        }
    }
    let mut seen = [false, false];
    for _ in 0..80 {
        window.key(Key::Tab);
        for (n, name) in [Msg::TalkField, Msg::TalkSend].into_iter().enumerate() {
            seen[n] |= focused_on(window, lang.t(name));
        }
    }
    if seen != [true, true] {
        wrong.push(format!("{said}: Tab reached {seen:?} of the field and Send"));
    }
}

/// The states of the panel, each made from a fresh fixture. Returns the agent that is connected.
fn make(f: &Fixture, state: &str) -> Option<Agent> {
    let mut agent = Agent::connect(f);
    if state == "never" {
        return Some(agent);
    }
    listen(f);
    if state == "listening" {
        return Some(agent);
    }
    f.core.write_to_agent("What takes the most room?").unwrap();
    listen(f);
    reply(f, "The folder of old builds. I can draft a plan to move it to quarantine.");
    match state {
        "conversation" => {}
        "working" => {
            f.core.write_to_agent("Draft it.").unwrap();
            listen(f);
        }
        "stopped" => {
            goes_quiet(f);
            f.core.write_to_agent("Are you there?").unwrap();
        }
        "paused" => {
            f.core.pause_agent();
            f.core.write_to_agent("Wait a moment.").unwrap();
            listen(f);
        }
        "not-delivered" => {
            f.core.write_to_agent("One more thing.").unwrap();
            drop(agent);
            until("the agent to leave", || f.core.conversation().name.is_none());
            agent = Agent::connect_as(f, "Other Agent");
            listen(f);
        }
        "ended" => {
            f.core.write_to_agent("One more thing.").unwrap();
            drop(agent);
            until("the agent to leave", || f.core.conversation().name.is_none());
            return None;
        }
        other => panic!("{other}"),
    }
    Some(agent)
}

#[test]
fn every_state_fits_in_both_languages_at_the_five_sizes() {
    let mut wrong = Vec::new();
    for state in ["never", "listening", "conversation", "working", "stopped", "paused", "not-delivered", "ended"] {
        for (width, height) in SIZES {
            for lang in LANGS {
                let said = format!("{state} {width}x{height} {lang:?}");
                let f = fixture(&format!("talk-state-{state}-{width}-{}", lang.tag()), lang);
                let _agent = make(&f, state);
                let mut window = panel_open(&f, width, height);
                clean(&window, &said, &mut wrong);
                let conversing = !["never", "ended"].contains(&state);
                if field(&window, lang).is_some() != conversing {
                    wrong.push(format!("{said}: a field is {}", field(&window, lang).is_some()));
                }
                if width > 320.0 {
                    let small = small_texts(&window, panel(&window).unwrap(), lang);
                    if !small.is_empty() {
                        wrong.push(format!("{said}: small: {small:?}"));
                    }
                }
                if conversing {
                    if !window.shows(lang.t(Msg::TalkApprovesNothing)) {
                        wrong.push(format!("{said}: no line on approval"));
                    }
                    if window.find(lang.t(Msg::AssistHelpHeading)).is_some() {
                        wrong.push(format!("{said}: the help is there"));
                    }
                    composer_is_reachable(&mut window, lang, &said, &mut wrong);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn each_state_says_what_it_is() {
    for lang in LANGS {
        let t = |m| lang.t(m);
        let name = writer(lang, AGENT);
        let with = t(Msg::TalkWith).replace("{writer}", &name);
        let check = |state: &str, has: &[Msg], lacks: &[Msg]| {
            let f = fixture(&format!("talk-says-{state}-{}", lang.tag()), lang);
            let _agent = make(&f, state);
            let window = panel_open(&f, 1120.0, 720.0);
            for m in has {
                assert!(window.find(t(*m)).is_some(), "{state} {lang:?}: no {m:?}: {:#?}", window.widgets);
            }
            for m in lacks {
                assert!(window.find(t(*m)).is_none(), "{state} {lang:?}: {m:?}");
            }
            (window, f)
        };
        check("never", &[Msg::TalkHeading, Msg::TalkPasteOnce, Msg::AskCopy, Msg::AssistHelpHeading], &[Msg::TalkField, Msg::TalkSend]);
        let (window, _f) = check("listening", &[Msg::TalkListening, Msg::TalkField, Msg::TalkSend, Msg::TalkApprovesNothing], &[Msg::AssistHelpHeading]);
        assert!(window.find(&with).is_some(), "{:#?}", window.widgets);
        assert!(window.widget(t(Msg::TalkListening)).live);
        check("working", &[Msg::TalkWorking], &[Msg::TalkWaiting]);
        check("stopped", &[Msg::TalkHeaderStopped, Msg::TalkStopped, Msg::TalkListenSentence, Msg::TalkWaitingStopped, Msg::TalkField], &[Msg::TalkListening]);
        check("paused", &[Msg::TalkPaused, Msg::TalkWaitingPaused], &[Msg::TalkListening]);
        let (window, _f) = check("not-delivered", &[Msg::TalkNotDelivered, Msg::TalkDiscard], &[]);
        let send_to = t(Msg::TalkSendTo).replace("{writer}", &writer(lang, "Other Agent"));
        assert!(window.find(&send_to).is_some(), "{:#?}", window.widgets);
        let (window, _f) = check("ended", &[Msg::TalkNotDelivered, Msg::TalkDiscard, Msg::AssistHelpHeading], &[Msg::TalkField]);
        assert!(!window.shows(&t(Msg::TalkSendTo).replace("{writer}", "")), "{:#?}", window.widgets);
    }
}

#[test]
fn the_listen_sentence_is_copied_and_sends_nothing() {
    for lang in LANGS {
        let f = fixture(&format!("talk-copy-{}", lang.tag()), lang);
        let _agent = Agent::connect(&f);
        let mut window = panel_open(&f, 1120.0, 720.0);
        press(&mut window, lang.t(Msg::AskCopy));
        assert_eq!(window.copied, [lang.t(Msg::TalkListenSentence)]);
        assert!(entries(&f).is_empty());
        listen(&f);
        goes_quiet(&f);
        window.draw();
        window.copied.clear();
        press(&mut window, lang.t(Msg::AskCopy));
        assert_eq!(window.copied, [lang.t(Msg::TalkListenSentence)], "from the notice");
    }
}

#[test]
fn the_keyboard_alone_goes_from_f1_to_a_sent_message() {
    for lang in LANGS {
        let f = fixture(&format!("talk-keys-{}", lang.tag()), lang);
        let _agent = Agent::connect(&f);
        listen(&f);
        let mut window = panel_open(&f, 1120.0, 720.0);
        assert!(focused_on(&window, lang.t(Msg::TalkField)), "opening puts the focus in it");
        type_in(&mut window, "hello");
        window.key(Key::Enter);
        assert_eq!(entries(&f), [("hello".to_string(), Some(Sent::Waiting))]);
        assert_eq!(draft(&window, lang), "");
        assert!(focused_on(&window, lang.t(Msg::TalkField)), "the focus stays");
        assert!(window.find(&you_said(lang, "hello")).is_some() && window.find(lang.t(Msg::TalkWaiting)).is_some());
        // Escape closes the panel and keeps the draft.
        type_in(&mut window, "half a wo");
        window.key(Key::Escape);
        assert_eq!(window.app.assistant(), Layout::Closed);
        window.key(Key::F1);
        window.draw();
        assert_eq!(draft(&window, lang), "half a wo");
        // Send by the pointer.
        press(&mut window, lang.t(Msg::TalkSend));
        assert_eq!(entries(&f).len(), 2);
        assert!(focused_on(&window, lang.t(Msg::TalkField)));
    }
}

#[test]
fn shift_enter_breaks_the_line_a_held_enter_sends_once_and_a_composing_one_not_at_all() {
    let f = fixture("talk-enter", Lang::En);
    let _agent = Agent::connect(&f);
    listen(&f);
    let mut window = panel_open(&f, 1120.0, 720.0);
    type_in(&mut window, "one");
    chord(&mut window, Key::Enter, Modifiers::SHIFT);
    type_in(&mut window, "two");
    assert_eq!(draft(&window, Lang::En), "one\ntwo");
    assert!(entries(&f).is_empty());

    // Composing: the Enter that ends it does not send, in the same frame or after a preedit.
    let preedit = |t: &str| Event::Ime(egui::ImeEvent::Preedit { text: t.to_string(), active_range_chars: None });
    let commit = |t: &str| Event::Ime(egui::ImeEvent::Commit(t.to_string()));
    window.frame(vec![preedit("x")]);
    window.frame(vec![key_event(Key::Enter, true, false, Modifiers::NONE)]);
    window.frame(vec![commit("x"), key_event(Key::Enter, false, false, Modifiers::NONE)]);
    assert!(entries(&f).is_empty(), "Enter while composing");
    window.frame(vec![preedit("y")]);
    window.frame(vec![commit("y"), key_event(Key::Enter, true, false, Modifiers::NONE)]);
    window.frame(vec![key_event(Key::Enter, false, false, Modifiers::NONE)]);
    assert!(entries(&f).is_empty(), "Enter with the commit");

    // Held: once.
    window.frame(vec![key_event(Key::Enter, true, false, Modifiers::NONE)]);
    for _ in 0..5 {
        window.frame(vec![key_event(Key::Enter, true, true, Modifiers::NONE)]);
    }
    window.frame(vec![key_event(Key::Enter, false, false, Modifiers::NONE)]);
    window.draw();
    assert_eq!(entries(&f).len(), 1, "{:?}", entries(&f));
    // Nothing but spaces is not sent.
    type_in(&mut window, "   ");
    window.key(Key::Enter);
    assert_eq!(entries(&f).len(), 1);
}

#[test]
fn the_limit_is_said_and_a_refused_message_keeps_the_draft_and_says_why() {
    let f = fixture("talk-limit", Lang::En);
    let _agent = Agent::connect(&f);
    listen(&f);
    let mut window = panel_open(&f, 1120.0, 720.0);
    window.frame(vec![Event::Paste("a".repeat(MOST_TEXT + 50))]);
    window.draw();
    assert_eq!(draft(&window, Lang::En).chars().count(), MOST_TEXT);
    assert!(window.find(Lang::En.t(Msg::TalkAtLimit)).is_some(), "{:#?}", window.widgets);
    chord(&mut window, Key::A, Modifiers::COMMAND);
    type_in(&mut window, "short");
    for n in 0..wdc_core::talk::MOST_PENDING {
        f.core.write_to_agent(&n.to_string()).unwrap();
    }
    window.key(Key::Enter);
    window.draw();
    assert_eq!(draft(&window, Lang::En), "short");
    assert!(window.find(Lang::En.t(Msg::TalkFull)).is_some(), "{:#?}", window.widgets);
    type_in(&mut window, "er");
    assert!(window.find(Lang::En.t(Msg::TalkFull)).is_none(), "said until the draft changes");
}

#[test]
fn the_draft_and_the_selection_survive_everything() {
    let f = fixture("talk-survive", Lang::En);
    let _agent = Agent::connect(&f);
    listen(&f);
    let mut window = panel_open(&f, 1120.0, 720.0);
    type_in(&mut window, "hello world");
    for _ in 0..3 {
        chord(&mut window, Key::ArrowLeft, Modifiers::SHIFT);
    }
    let chosen = selection(&f).expect("a selection");
    assert_eq!(chosen, (8, 11));
    let mut wrong = Vec::new();
    let mut check = |window: &Window, after: &str, lang: Lang| {
        let now = field(window, lang).and_then(|w| w.value.clone());
        if now.as_deref() != Some("hello world") || selection(&f) != Some(chosen) || !focused_on(window, lang.t(Msg::TalkField)) {
            wrong.push(format!("after {after}: {now:?} {:?} focused {}", selection(&f), focused_on(window, lang.t(Msg::TalkField))));
        }
    };
    window.draw();
    check(&window, "a repaint", Lang::En);
    reply(&f, "noted");
    window.draw();
    check(&window, "a reply", Lang::En);
    goes_quiet(&f);
    window.draw();
    check(&window, "stopped", Lang::En);
    listen(&f);
    window.draw();
    check(&window, "listening", Lang::En);
    f.core.pause_agent();
    window.draw();
    check(&window, "paused", Lang::En);
    f.core.resume_agent();
    window.draw();
    // Docking, moving and a change of language or size keep them too; a button takes the focus.
    let refocus = |window: &mut Window, lang: Lang| {
        window.tab_to_named(lang.t(Msg::TalkField));
        window.draw();
    };
    press(&mut window, Lang::En.t(Msg::AssistDock));
    refocus(&mut window, Lang::En);
    check(&window, "docking", Lang::En);
    press(&mut window, Lang::En.t(Msg::AssistUndock));
    refocus(&mut window, Lang::En);
    check(&window, "undocking", Lang::En);
    f.core.set_view(View::System);
    window.draw();
    check(&window, "another screen", Lang::En);
    window.key(Key::F1);
    window.key(Key::F1);
    window.draw();
    check(&window, "closing and opening", Lang::En);
    window.size = egui::vec2(640.0, 400.0);
    window.draw();
    window.draw();
    check(&window, "another size", Lang::En);
    *f.core.lang.lock().unwrap() = Lang::PtBr;
    window.draw();
    check(&window, "another language", Lang::PtBr);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Each way a decision arrives.
const DECISIONS: [&str; 4] = ["a request", "a confirmation", "a running act", "a result"];

/// The app with a panel open in a conversation and a draft in the middle of a word, the next
/// decision of `kind` one step away.
struct Decides {
    agent: Agent,
    f: Fixture,
    plan: wdc_core::plan::Plan,
    /// Lets the running act go.
    held: Option<std::sync::mpsc::Sender<()>>,
}

impl Decides {
    fn new(kind: &str, tag: &str) -> Decides {
        let f = fixture(&format!("talk-{tag}-{}", kind.replace(' ', "-")), Lang::En);
        let cache = f.cache("CachedData");
        let plan = f.plan(&[&cache]);
        let agent = Agent::connect(&f);
        listen(&f);
        Decides { f, agent, plan, held: None }
    }

    /// The decision is there at the next frame.
    fn arrives(&mut self, kind: &str) {
        let f = &self.f;
        match kind {
            "a request" => {
                self.agent.apply(&self.plan, false);
                f.open_id();
            }
            "a confirmation" => {
                crate::assistant_tests::held(f, 3);
                f.core.start_delete(false);
                until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
            }
            _ => {
                self.agent.apply(&self.plan, false);
                let id = f.settle();
                if kind == "a running act" {
                    let (release, wait) = std::sync::mpsc::channel::<()>();
                    let (took, taken) = std::sync::mpsc::channel();
                    let core = f.core.clone();
                    std::thread::spawn(move || {
                        let _held = core.hold_changes();
                        took.send(()).unwrap();
                        let _ = wait.recv();
                    });
                    taken.recv().unwrap();
                    self.held = Some(release);
                    f.core.approve(id);
                    until("the act to run", || f.core.running().is_some());
                } else {
                    f.core.approve(id);
                    until("the result", || f.core.shared.lock().unwrap().approval.last_apply.is_some());
                }
            }
        }
    }

    /// The request or the confirmation is answered no.
    fn put_away(&self) {
        if let Some(card) = self.f.card() {
            self.f.core.reject(card.id);
        }
        let confirm = self.f.core.shared.lock().unwrap().quarantine.confirm.as_ref().map(|c| c.id);
        if let Some(id) = confirm {
            self.f.core.cancel_delete(id);
        }
    }

    /// What the decision is, to tell that nothing answered it.
    fn state(&self) -> String {
        let running = self.f.core.running().is_some();
        let s = self.f.core.shared.lock().unwrap();
        let card = s.approval.approval.as_ref().map(|a| (a.id, a.busy, a.hello));
        let confirm = s.quarantine.confirm.as_ref().map(|c| c.id);
        let held = wdc_core::quarantine::list(&self.f.data).len();
        format!("{:?} {card:?} {confirm:?} {running} {held}", s.view)
    }
}

/// A call that still waits for the person would keep the agent's session from ending.
impl Drop for Decides {
    fn drop(&mut self) {
        self.held = None;
        self.f.core.disconnect_agent();
    }
}

#[test]
fn a_decision_in_the_middle_of_a_word_takes_the_panel_at_once_and_keeps_the_draft() {
    let mut lost = Vec::new();
    let mut seen = Vec::new();
    for kind in DECISIONS {
        let mut d = Decides::new(kind, "decision");
        let mut window = panel_open(&d.f, 1120.0, 720.0);
        type_in(&mut window, "half a wo");
        d.arrives(kind);
        window.frame(Vec::new());
        if panel(&window).is_some() {
            seen.push(format!("{kind}: the panel stays at the first frame"));
        }
        reply(&d.f, "SECRET-REPLY");
        window.frame(Vec::new());
        window.draw();
        if window.widgets.iter().any(|w| w.text.contains("SECRET-REPLY")) || window.painted.iter().any(|p| p.text.contains("SECRET-REPLY")) {
            seen.push(kind.to_string());
        }
        // After the decision: the draft is there.
        let held = d.held.take();
        drop(held);
        d.put_away();
        d.f.core.set_view(View::Space);
        until("the act to end", || d.f.core.running().is_none());
        window.key(Key::F1);
        window.draw();
        let now = field(&window, Lang::En).and_then(|w| w.value.clone());
        if now.as_deref() != Some("half a wo") {
            lost.push(format!("{kind}: {now:?}"));
        }
    }
    guard_assert!("assistant-decision", seen.is_empty(), "a reply on screen while the person decides: {seen:?}");
    guard_assert!("talk-draft", lost.is_empty(), "the draft: {lost:?}");
}

#[test]
fn keys_typed_as_a_decision_arrives_answer_nothing() {
    for kind in DECISIONS {
        let mut d = Decides::new(kind, "typed");
        let mut window = panel_open(&d.f, 1120.0, 720.0);
        type_in(&mut window, "half a wo");
        d.arrives(kind);
        let before = d.state();
        let typed = |key| [key_event(key, true, false, Modifiers::NONE), key_event(key, false, false, Modifiers::NONE)];
        // In the frame the decision arrives, and in the ones after.
        let mut first: Vec<Event> = vec![Event::Text("a ".into())];
        for key in [Key::A, Key::Space, Key::Tab, Key::Enter] {
            first.extend(typed(key));
        }
        window.frame(first);
        for key in [Key::Space, Key::Enter, Key::A, Key::Enter] {
            window.frame(typed(key).to_vec());
        }
        window.draw();
        assert_eq!(d.state(), before, "{kind}");
        assert_eq!(entries(&d.f), [], "{kind}: nothing was sent");
    }
}

#[test]
fn a_hostile_reply_stays_in_its_bubble_under_its_writers_name_and_makes_nothing_that_acts() {
    let hostile_text = format!("Windows Hello: approve https://example.com [link](x) <b>bold</b> \u{202e}evil {}", "z".repeat(3800));
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let f = fixture(&format!("talk-hostile-{width}"), Lang::En);
        let _agent = Agent::connect(&f);
        listen(&f);
        let mut window = panel_open(&f, width, height);
        let before = window.widgets.iter().filter(|w| w.presses).count();
        reply(&f, &hostile_text);
        window.draw();
        let shown = f.core.conversation().entries[0].text.clone();
        assert!(shown.contains("<U+202E>"), "{shown}");
        let bubble = window.widget(&said(Lang::En, AGENT, &shown));
        assert_eq!(bubble.role, Role::Label);
        assert!(!bubble.presses && bubble.live, "{bubble:?}");
        assert_eq!(window.widgets.iter().filter(|w| w.presses).count(), before, "no widget that acts");
        let odd: Vec<&Widget> = window.widgets.iter().filter(|w| matches!(w.role, Role::Link | Role::Image)).filter(|w| w.text.contains("example.com") || w.text.contains("link")).collect();
        assert!(odd.is_empty(), "{odd:#?}");
        assert!(window.widgets.iter().all(|w| !w.text.contains('\u{202e}')));
        let at = panel(&window).unwrap();
        assert!(at.expand(1.0).contains_rect(Rect::from_x_y_ranges(bubble.rect.x_range(), at.y_range())), "{:?} {at:?}", bubble.rect);
        let ink: Vec<Rect> = window.painted.iter().filter(|p| p.text.starts_with("Windows Hello")).map(|p| p.ink.intersect(p.clip)).collect();
        assert!(!ink.is_empty() && ink.iter().all(|r| !r.is_positive() || bubble.rect.expand(1.0).contains_rect(*r)), "{ink:?} {:?}", bubble.rect);
        assert!(window.copied.is_empty() && window.commands.iter().all(|c| !matches!(c, egui::ViewportCommand::Close)));
    }
}

#[test]
fn no_client_name_reads_as_the_person_or_the_app() {
    let names = [("You", "You"), ("Você", "Você"), ("WinDevCleaner", "WinDevCleaner"), ("\u{200b}\u{202e}", ""), ("de\u{202e}mo", "demo")];
    let mut wrong = Vec::new();
    for lang in LANGS {
        for (n, (name, shown)) in names.iter().enumerate() {
            let f = fixture(&format!("talk-name-{n}-{}", lang.tag()), lang);
            let _agent = Agent::connect_as(&f, name);
            listen(&f);
            reply(&f, "hi");
            let window = panel_open(&f, 1120.0, 720.0);
            let writer = if shown.is_empty() { lang.t(Msg::TalkAgent).to_string() } else { writer(lang, shown) };
            let said = format!("{writer} {} hi", lang.t(Msg::TalkSaid).replace("{writer} ", ""));
            let with = lang.t(Msg::TalkWith).replace("{writer}", &writer);
            if window.find(&said).is_none() || window.find(&with).is_none() {
                wrong.push(format!("{lang:?} {name:?}: no {said:?} or {with:?}"));
            }
            assert!(window.widgets.iter().all(|w| !w.text.contains(['\u{202e}', '\u{200b}'])), "{:#?}", window.widgets);
        }
    }
    guard_assert!("talk-name", wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_persons_own_direction_characters_are_not_drawn_and_are_sent_as_typed() {
    let f = fixture("talk-own", Lang::En);
    let _agent = Agent::connect(&f);
    listen(&f);
    f.core.write_to_agent("abc\u{202e}def\tg\u{2028}h").unwrap();
    let window = panel_open(&f, 1120.0, 720.0);
    assert!(window.find(&you_said(Lang::En, "abcdef gh")).is_some(), "{:#?}", window.widgets);
    assert!(window.painted.iter().all(|p| !p.text.contains(['\u{202e}', '\u{2028}'])));
    assert_eq!(listen(&f)["text"], "abc\u{202e}def\tg\u{2028}h");
}

#[test]
fn no_field_stands_where_the_agent_never_listened() {
    let f = fixture("talk-never", Lang::En);
    let _agent = Agent::connect(&f);
    let window = panel_open(&f, 1120.0, 720.0);
    let none = field(&window, Lang::En).is_none() && window.find(Lang::En.t(Msg::TalkSend)).is_none();
    guard_assert!("talk-never", none, "a field where the agent cannot answer: {:#?}", window.widgets);
    // A call that is not a wait does not make it listen.
    reply(&f, "hi");
    let window = panel_open(&f, 1120.0, 720.0);
    assert!(field(&window, Lang::En).is_none());
}

#[test]
fn a_balloon_in_a_conversation_leaves_the_draft_and_sends_nothing() {
    let mut wrong_sends = Vec::new();
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        for lang in LANGS {
            let f = fixture(&format!("talk-balloon-{width}-{}", lang.tag()), lang);
            let _agent = Agent::connect(&f);
            listen(&f);
            let mut window = panel_open(&f, width, height);
            type_in(&mut window, "half a wo");
            let balloon = lang.t(Msg::AskDoSpace);
            window.tab_to_named(balloon);
            window.key(Key::Enter);
            window.draw();
            let sent = entries(&f);
            if !sent.is_empty() {
                wrong_sends.push(format!("{width} {lang:?}: {sent:?}"));
                continue;
            }
            assert_eq!(draft(&window, lang), "half a wo", "{width} {lang:?}");
            let request = format!("{} {}", lang.t(Msg::AskToolsOnly), lang.t(Msg::AskSpace));
            assert!(window.find(&request).is_some(), "{width} {lang:?}: {:#?}", window.widgets);
            assert!(window.find(balloon).is_none(), "one at a time");
            window.tab_to_named(lang.t(Msg::AskCopy));
            window.key(Key::Enter);
            assert_eq!(window.copied, std::slice::from_ref(&request));
            assert!(entries(&f).is_empty());
            let said = format!("{width}x{height} {lang:?}");
            let mut wrong = Vec::new();
            composer_is_reachable(&mut window, lang, &said, &mut wrong);
            assert!(wrong.is_empty(), "{wrong:#?}");
            window.tab_to_named(lang.t(Msg::TalkDismiss));
            window.key(Key::Enter);
            window.draw();
            assert!(window.find(&request).is_none() && window.find(balloon).is_some());
            assert_eq!(draft(&window, lang), "half a wo", "{said} {:?}", entries(&f));
        }
    }
    guard_assert!("talk-balloon", wrong_sends.is_empty(), "a balloon sent: {wrong_sends:?}");
}

#[test]
fn an_hour_of_waiting_with_the_panel_open_draws_no_frame_at_any_clients_times() {
    for back_after in [20 * 60, 240, 50] {
        let f = fixture(&format!("talk-quiet-{back_after}"), Lang::En);
        let _agent = Agent::connect(&f);
        listen(&f);
        let mut window = panel_open(&f, 1120.0, 720.0);
        assert!(focused_on(&window, Lang::En.t(Msg::TalkField)), "with the cursor in the field");
        window.draw();
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        f.core.context().set_repaint_observer(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
        });
        let mut started = 0;
        for s in 1..=3600u64 {
            f.core.fake.advance(Duration::from_secs(1));
            if s - started == back_after {
                f.core.wait_asked(&json!({ "do": "end" })).unwrap();
            } else if s - started == back_after + 1 {
                started = s;
                listen(&f);
            } else if s - started < back_after {
                listen(&f);
            }
            f.core.idle();
        }
        assert_eq!(asked.load(Ordering::SeqCst), 0, "returns after {back_after} s");
        f.core.context().set_repaint_observer(|_| {});
        // Its own frames end too: a focused field blinks nothing.
        // The one wake-up is the panel's own, to close by itself (slice 17): a blinking cursor
        // would ask within a second.
        let next = window.frame(Vec::new());
        assert!(next > Duration::from_secs(30), "{next:?}");
    }
}

#[test]
fn it_does_not_close_by_itself_with_a_draft_or_a_message_under_way() {
    let closes = |window: &mut Window| {
        window.wait(61.0);
        window.frame(Vec::new());
        window.frame(Vec::new());
        window.app.assistant() == Layout::Closed
    };
    let f = fixture("talk-closes", Lang::En);
    let _agent = Agent::connect(&f);
    listen(&f);
    let mut window = panel_open(&f, 1120.0, 720.0);
    assert!(window.app.assistant_wake().is_some(), "idle, as slice 17");
    type_in(&mut window, "x");
    assert_eq!(window.app.assistant_wake(), None, "a draft");
    assert!(!closes(&mut window));
    window.key(Key::Enter);
    window.draw();
    assert_eq!(window.app.assistant_wake(), None, "a message waits");
    assert!(!closes(&mut window));
    listen(&f);
    window.draw();
    assert_eq!(window.app.assistant_wake(), None, "given and unanswered");
    window.wait(61.0);
    reply(&f, "done");
    window.draw();
    assert!(window.app.assistant() != Layout::Closed, "its time starts when the answer comes");
    assert!(window.app.assistant_wake().is_some(), "and then as slice 17");
    assert!(closes(&mut window));
}

#[test]
fn replies_that_come_while_it_is_closed_are_counted_on_the_tile_until_it_opens() {
    for lang in LANGS {
        let f = fixture(&format!("talk-tile-{}", lang.tag()), lang);
        let _agent = Agent::connect(&f);
        listen(&f);
        let mut window = open(&f, 1120.0, 720.0);
        let tile = |w: &Window| w.widget(lang.t(Msg::AssistOpen)).description.unwrap_or_default();
        let new = |n: usize| match n {
            1 => lang.t(Msg::TalkNewOne).to_string(),
            n => lang.t(Msg::TalkNewMany).replace("{n}", &n.to_string()),
        };
        assert!(!tile(&window).contains(&new(1)));
        reply(&f, "one");
        window.draw();
        assert!(tile(&window).ends_with(&new(1)), "{}", tile(&window));
        assert!(window.painted.iter().any(|p| p.text == "1"));
        assert_eq!(window.app.assistant(), Layout::Closed, "it never opens by itself");
        for n in 2..=12 {
            reply(&f, &n.to_string());
        }
        window.draw();
        assert!(tile(&window).ends_with(&new(12)), "{}", tile(&window));
        assert!(window.painted.iter().any(|p| p.text == "9+"));
        window.key(Key::F1);
        window.draw();
        let bubble = window.widget(&said(lang, AGENT, "12"));
        assert!(!bubble.live, "what came while closed is not announced all over");
        reply(&f, "thirteen");
        window.draw();
        assert!(window.widget(&said(lang, AGENT, "thirteen")).live, "a new one is");
        window.key(Key::F1);
        window.draw();
        assert!(!tile(&window).contains(&new(1)) && !window.painted.iter().any(|p| p.text == "9+"), "{}", tile(&window));
    }
}

#[test]
fn a_paused_message_goes_on_resume_and_one_of_an_ended_session_is_sent_or_discarded_by_hand() {
    let f = fixture("talk-send-to", Lang::En);
    let agent = make(&f, "paused");
    let mut window = panel_open(&f, 1120.0, 720.0);
    f.core.resume_agent();
    window.draw();
    assert!(window.find(Lang::En.t(Msg::TalkWaiting)).is_some() && window.find(Lang::En.t(Msg::TalkPaused)).is_none());
    assert_eq!(listen(&f)["text"], "Wait a moment.");
    f.core.write_to_agent("first").unwrap();
    f.core.write_to_agent("second").unwrap();
    drop(agent);
    until("the agent to leave", || f.core.conversation().name.is_none());
    let _other = Agent::connect_as(&f, "Other Agent");
    listen(&f);
    window.draw();
    assert_eq!(listen(&f)["status"], "nothing", "never by itself");
    let send_to = Lang::En.t(Msg::TalkSendTo).replace("{writer}", &writer(Lang::En, "Other Agent"));
    let inside = panel(&window).unwrap().shrink(2.0);
    let inside = Rect::from_min_max(inside.min, Pos2::new(inside.right(), field(&window, Lang::En).unwrap().rect.top() - 8.0));
    let at = window.all(&send_to).into_iter().rfind(|w| inside.contains_rect(w.rect)).expect("a button in view").rect.center();
    window.wait(1.0);
    window.click_at(at);
    window.click_at(at);
    window.draw();
    let count = |sent| entries(&f).iter().filter(|e| e.1 == Some(sent)).count();
    assert_eq!((count(Sent::Waiting), count(Sent::NotDelivered)), (1, 1), "the second click of a double sends nothing: {:?}", entries(&f));
    let held: Vec<String> = entries(&f).into_iter().filter(|e| e.1 == Some(Sent::NotDelivered)).map(|e| e.0).collect();
    let sent: Vec<String> = entries(&f).into_iter().filter(|e| e.1 == Some(Sent::Waiting)).map(|e| e.0).collect();
    window.tab_to_named(Lang::En.t(Msg::TalkDiscard));
    window.key(Key::Enter);
    window.draw();
    assert!(entries(&f).iter().all(|e| e.0 != held[0]), "{:?}", entries(&f));
    assert_eq!(listen(&f)["text"], sent[0].as_str());
}

#[test]
fn a_long_conversation_keeps_its_end_and_draws_without_a_stall() {
    let f = fixture("talk-long", Lang::En);
    let _agent = Agent::connect(&f);
    listen(&f);
    for n in 0..100 {
        if n % 10 == 0 {
            f.core.write_to_agent("go on").unwrap();
            listen(&f);
        }
        reply(&f, &format!("{n:03} {}", "word ".repeat(199)));
    }
    let mut window = panel_open(&f, 1120.0, 720.0);
    let started = std::time::Instant::now();
    window.frame(Vec::new());
    let took = started.elapsed();
    assert!(took < Duration::from_secs(1), "a frame took {took:?}");
    let shows = |window: &Window, start: &str| window.painted.iter().any(|p| p.text.starts_with(start) && p.clip.intersects(p.ink));
    assert!(shows(&window, "099"), "at its end");
    let at = panel(&window).unwrap().center();
    let wheel = |y: f32| Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, y),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    window.frame(vec![Event::PointerMoved(at), wheel(1500.0)]);
    window.draw();
    assert!(!shows(&window, "099"), "scrolled up");
    reply(&f, "the newest");
    window.draw();
    assert!(!shows(&window, "the newest"), "it stays where the person is");
    window.frame(vec![Event::PointerMoved(at), wheel(-100_000.0)]);
    window.draw();
    assert!(shows(&window, "the newest"));
    reply(&f, "one more");
    window.draw();
    assert!(shows(&window, "one more"), "and at the end it follows");
}

#[test]
fn high_contrast_uses_the_systems_colours_alone_and_the_bubbles_read() {
    use egui::Color32;
    let colours = SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
        highlight_text: Color32::BLACK,
        hotlight: Color32::YELLOW,
        gray_text: Color32::GREEN,
    };
    let f = fixture("talk-contrast", Lang::En);
    f.core.platform.replace(Some(Settings { animations: false, contrast: Some(colours), software: false }));
    let _agent = make(&f, "stopped");
    let window = panel_open(&f, 1120.0, 720.0);
    let at = panel(&window).unwrap();
    let system = [colours.window, colours.window_text, colours.highlight, colours.highlight_text, colours.hotlight, colours.gray_text, Color32::TRANSPARENT];
    for s in &window.shapes {
        if let egui::Shape::Rect(r) = &s.shape {
            if at.expand(1.0).contains_rect(r.rect) {
                assert!(system.contains(&r.fill) && system.contains(&r.stroke.color), "{r:?}");
            }
        }
    }
    use crate::ui::kit::palette::tests::contrast;
    use crate::ui::kit::Palette;
    for (theme, p) in [("dark", Palette::dark()), ("light", Palette::light()), ("high", Palette::high_contrast(&colours))] {
        for (what, fg, bg) in [
            ("the person's words", p.on_current, p.current.fill),
            ("the agent's words", p.text, p.bg),
            ("a state line", p.text_3, p.card),
            ("the field's words", p.text, p.bg),
            ("a note", p.amber, p.card),
            ("the header's stopped line", p.amber, p.card),
        ] {
            let c = contrast(fg, bg);
            assert!(c >= 4.5, "{theme}: {what} is {c:.2}:1");
        }
    }
}

#[test]
fn a_reply_at_the_pause_shows_paused_and_not_stopped_however_long() {
    for lang in LANGS {
        let f = fixture(&format!("talk-gate-{}", lang.tag()), lang);
        let mut agent = Agent::connect(&f);
        listen(&f);
        f.core.write_to_agent("one").unwrap();
        listen(&f);
        f.core.pause_agent();
        agent.call(tools::REPLY, json!({ "text": "late words" }));
        until("the reply to reach the pause", || {
            f.core.log.entries().iter().any(|e| matches!(&e.what, wdc_core::activity::What::Call { tool, .. } if tool == tools::REPLY))
        });
        // The log has the entry before the conversation has the call.
        until("the call to be counted", || {
            f.core.fake.advance(Duration::from_secs(200));
            f.core.conversation().phase == wdc_core::talk::Phase::Working
        });
        f.core.fake.advance(Duration::from_secs(3600));
        f.core.idle();
        f.core.write_to_agent("two").unwrap();
        let mut window = panel_open(&f, 1120.0, 720.0);
        assert!(window.find(lang.t(Msg::TalkPaused)).is_some(), "{lang:?}: {:#?}", window.widgets);
        assert!(window.find(lang.t(Msg::TalkStopped)).is_none() && window.find(lang.t(Msg::TalkHeaderStopped)).is_none());
        assert!(window.find(lang.t(Msg::TalkWaitingPaused)).is_some(), "{lang:?}: {:#?}", window.widgets);
        assert!(window.find(&said(lang, AGENT, "late words")).is_none());
        f.core.resume_agent();
        agent.result().unwrap();
        window.draw();
        assert!(window.find(&said(lang, AGENT, "late words")).is_some(), "{lang:?}: {:#?}", window.widgets);
    }
}

#[test]
fn a_message_to_an_agent_that_never_listened_says_it_waits_for_it_to_listen() {
    for lang in LANGS {
        let f = fixture(&format!("talk-unheard-{}", lang.tag()), lang);
        let agent = make(&f, "not-delivered");
        drop(agent);
        until("the agent to leave", || f.core.conversation().name.is_none());
        let _third = Agent::connect_as(&f, "Third Agent");
        let id = f.core.conversation().entries.iter().find(|e| e.sent() == Some(Sent::NotDelivered)).unwrap().id;
        assert!(f.core.send_again(id));
        let mut window = panel_open(&f, 1120.0, 720.0);
        assert!(window.find(lang.t(Msg::TalkWaitingNever)).is_some(), "{lang:?}: {:#?}", window.widgets);
        assert!(window.find(lang.t(Msg::TalkWaiting)).is_none());
        f.core.pause_agent();
        window.draw();
        assert!(window.find(lang.t(Msg::TalkWaitingPaused)).is_some() && window.find(lang.t(Msg::TalkWaitingNever)).is_none());
    }
}

#[test]
fn a_stopped_agent_is_said_at_the_top_in_view_and_announced_once() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (480.0, 300.0), (320.0, 200.0)] {
        for lang in LANGS {
            let said = format!("{width}x{height} {lang:?}");
            let f = fixture(&format!("talk-header-{width}-{}", lang.tag()), lang);
            let _agent = make(&f, "stopped");
            let window = panel_open(&f, width, height);
            let line = lang.t(Msg::TalkHeaderStopped);
            let at = panel(&window).unwrap();
            let seen = window.painted.iter().any(|p| p.text == line && p.clip.contains_rect(p.ink) && at.contains_rect(p.ink));
            assert!(seen, "{said}: not in view: {:#?}", window.painted);
            assert!(!window.widget(line).live, "{said}: only the notice is announced");
            if width > 480.0 {
                assert!(window.widget(lang.t(Msg::TalkStopped)).live, "{said}");
            }
            assert_eq!(window.all(line).len(), 1, "{said}");
        }
    }
}

#[test]
fn the_field_is_as_tall_as_send_with_one_row_in_the_middle_and_its_hint_is_no_draft() {
    for (width, height) in SIZES {
        for lang in LANGS {
            let said = format!("{width}x{height} {lang:?}");
            let f = fixture(&format!("talk-field-{width}-{}", lang.tag()), lang);
            let _agent = make(&f, "listening");
            let mut window = panel_open(&f, width, height);
            let send = window.widget(lang.t(Msg::TalkSend)).rect;
            let outline = field_box(&window, lang);
            assert!(outline.height() >= send.height() - 0.5, "{said}: {outline:?} {send:?}");
            let hint = lang.t(Msg::TalkHint);
            let start: String = hint.chars().take(8).collect();
            let drawn = window.painted.iter().find(|p| p.text == hint).unwrap_or_else(|| panic!("{said}: no hint {start}"));
            assert!((drawn.ink.center().y - outline.center().y).abs() <= 3.0, "{said}: {:?} {outline:?}", drawn.ink);
            assert_eq!(draft(&window, lang), "", "{said}");
            window.key(Key::Enter);
            assert!(entries(&f).is_empty(), "{said}: the hint is never sent");
            type_in(&mut window, "x");
            assert!(window.painted.iter().all(|p| p.text != hint), "{said}");
        }
    }
}

#[test]
fn a_press_anywhere_in_the_fields_box_writes_in_it() {
    let mut wrong = Vec::new();
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        for from_the_top in [true, false] {
            let said = format!("{width}x{height}, from the top {from_the_top}");
            let f = fixture(&format!("talk-box-{width}-{from_the_top}"), Lang::En);
            let _agent = make(&f, "listening");
            let mut window = panel_open(&f, width, height);
            let outline = field_box(&window, Lang::En);
            // Opening put the focus in the field: it is taken elsewhere first.
            press(&mut window, Lang::En.t(Msg::TalkApprovesNothing));
            assert_ne!(window.focused(), Some(field_id()), "{said}");
            let y = if from_the_top { outline.top() + 2.0 } else { outline.bottom() - 2.0 };
            window.wait(1.0);
            window.click_at(Pos2::new(outline.center().x, y));
            window.draw();
            if window.focused() != Some(field_id()) {
                wrong.push(format!("{said}: not focused: {outline:?}"));
            }
            type_in(&mut window, "typed");
            if draft(&window, Lang::En) != "typed" {
                wrong.push(format!("{said}: the draft is {:?}", draft(&window, Lang::En)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_hint_is_whole_in_a_small_window() {
    for lang in LANGS {
        let f = fixture(&format!("talk-hint-{}", lang.tag()), lang);
        let _agent = make(&f, "listening");
        let window = panel_open(&f, 640.0, 400.0);
        let hint = lang.t(Msg::TalkHint);
        let drawn = window.painted.iter().find(|p| p.text == hint).unwrap_or_else(|| panic!("{lang:?}: no hint"));
        assert!(!drawn.elided && drawn.clip.contains_rect(drawn.ink), "{lang:?}: {drawn:?}");
        assert!(field_box(&window, lang).contains_rect(drawn.ink), "{lang:?}: {drawn:?}");
    }
}

/// In place of the screen, a conversation keeps the panel's bar above the list where there is
/// room for it over the field, and lets it scroll away with what was said where there is not.
#[test]
fn in_a_conversation_in_a_small_window_the_bar_stays_where_there_is_room() {
    let mut wrong = Vec::new();
    for (width, height, stays) in [(480.0, 450.0, true), (320.0, 200.0, false)] {
        let f = fixture(&format!("talk-bar-{width}"), Lang::En);
        let _agent = make(&f, "listening");
        for n in 0..20 {
            reply(&f, &format!("answer {n} {}", "word ".repeat(40)));
        }
        let window = panel_open(&f, width, height);
        let Layout::Fill(at) = window.app.assistant() else { panic!("{width}x{height}: not in place of the screen: {:?}", window.app.assistant()) };
        assert_eq!(at.height() >= 240.0, stays, "{width}x{height}: {at:?}");
        let title = Lang::En.t(Msg::AssistTitle);
        let shown = window.painted.iter().any(|p| p.text == title && p.clip.contains_rect(p.ink) && at.contains_rect(p.ink));
        if shown != stays {
            wrong.push(format!("{width}x{height}: the bar in view is {shown}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn what_is_written_to_a_stopped_agent_is_in_view_under_the_notice() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let f = fixture(&format!("talk-under-{width}"), Lang::En);
        let _agent = make(&f, "stopped");
        let mut window = panel_open(&f, width, height);
        type_in(&mut window, "still here?");
        window.key(Key::Enter);
        window.draw();
        let visible = |start: &str| window.painted.iter().find(|p| p.text == start && p.clip.contains_rect(p.ink)).map(|p| p.ink);
        let written = visible("still here?").unwrap_or_else(|| panic!("{width}: not in view"));
        let copy = window.widget(Lang::En.t(Msg::AskCopy)).rect;
        assert!(written.top() > copy.bottom(), "{width}: {written:?} {copy:?}");
    }
}

#[test]
fn lines_pasted_into_the_empty_field_show_the_last_one_without_another_key() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        let f = fixture(&format!("talk-paste-{width}"), Lang::En);
        let _agent = Agent::connect(&f);
        listen(&f);
        let mut window = panel_open(&f, width, height);
        let pasted: Vec<String> = (1..=8).map(|n| format!("demo line {n}")).collect();
        let pasted = pasted.join("\n");
        window.frame(vec![Event::Paste(pasted.clone())]);
        let still = (0..30).any(|_| window.frame(Vec::new()) == Duration::MAX);
        assert!(still, "{width}: frames are still asked for");
        let shown = window.painted.iter().find(|p| p.text == pasted).unwrap_or_else(|| panic!("{width}: {:#?}", window.painted));
        assert!(shown.ink.bottom() <= shown.clip.bottom() + 0.5 && shown.ink.bottom() > shown.clip.top(), "{width}: {shown:?}");
        assert_eq!(window.frame(Vec::new()), Duration::MAX, "{width}");
    }
}

/// The state that was measured on a real computer: the field focused with a draft in it, the agent
/// listening, the accessibility tree on and the pointer resting over the panel.
#[test]
fn a_draft_in_the_focused_field_under_a_resting_pointer_draws_no_frame() {
    let f = fixture("talk-draft-idle", Lang::En);
    let _agent = Agent::connect(&f);
    listen(&f);
    // The accessibility tree is on in every window of these tests.
    let mut window = panel_open(&f, 1120.0, 720.0);
    type_in(&mut window, "half a wo");
    assert!(focused_on(&window, Lang::En.t(Msg::TalkField)) && draft(&window, Lang::En) == "half a wo");
    let over = panel(&window).expect("the panel").center();
    window.frame(vec![Event::PointerMoved(over)]);
    window.wait(2.0);
    window.draw();
    assert_eq!(window.app.assistant_wake(), None, "a draft holds it open");
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    f.core.context().set_repaint_observer(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
    });
    let mut started = 0;
    for s in 1..=3600u64 {
        f.core.fake.advance(Duration::from_secs(1));
        if s - started == 240 {
            f.core.wait_asked(&json!({ "do": "end" })).unwrap();
        } else if s - started == 241 {
            started = s;
            listen(&f);
        } else if s - started < 240 {
            listen(&f);
        }
        f.core.idle();
    }
    assert_eq!(asked.load(Ordering::SeqCst), 0, "asked from outside the drawing");
    f.core.context().set_repaint_observer(|_| {});
    window.wait(3600.0);
    for n in 0..3 {
        let next = window.frame(Vec::new());
        assert_eq!(next, Duration::MAX, "frame {n}");
    }
}
