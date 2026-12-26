//! The Agent screen: who is connected and in what state, its current or last call, then every
//! other entry, newest first, in words.

use std::sync::Arc;

use eframe::egui::{self, Color32, Ui};

use wdc_core::activity::{Entry, Status, What};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::link::DISCONNECTED_BY_HUMAN;
use wdc_core::tools;

use crate::core::notice::{shown_hash, shown_name, shown_path};
use crate::core::AppCore;

use super::kit::{Density, Icon, Palette};
use super::system::rows::{self, Figure, Row};

#[derive(Default)]
pub(super) struct Screen {
    /// The list's scroll offset and the newest entry, as last drawn.
    offset: f32,
    newest: u64,
    /// The height of the head of the "Now" or "Last call" group, when it was last drawn.
    group: Option<f32>,
    /// The height of the finding, where it scrolls with the list, when it was last drawn.
    finding: Option<f32>,
}

/// The last two parts of a path: what tells one from another in a line.
fn short_path(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    let mut parts = trimmed.rsplit(['\\', '/']);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(last), Some(before), Some(_)) => format!("{before}\\{last}"),
        _ => path.to_string(),
    }
}

/// The folders of a scan in a line: the first, and how many more.
fn short_roots(target: &str) -> String {
    let starts = |s: &str| s.starts_with(['\\', '/']) || s.get(1..3) == Some(":\\");
    let more = target.match_indices(", ").filter(|(at, sep)| starts(&target[at + sep.len()..])).count();
    let first = target.match_indices(", ").find(|(at, sep)| starts(&target[at + sep.len()..])).map_or(target, |(at, _)| &target[..at]);
    match more {
        0 => short_path(first),
        n => format!("{} +{n}", short_path(first)),
    }
}

/// An entry in plain words that fit any status; `short` shortens the paths in them.
fn plain(lang: Lang, e: &Entry, short: bool) -> String {
    let client = shown_name(&e.client);
    let event = |msg: Msg| lang.fmt(msg, &[("client", &client)]);
    let path = |target: &str| if short { short_path(target) } else { target.to_string() };
    let line = match &e.what {
        What::Connected => return event(Msg::AppEventConnected),
        What::Disconnected { .. } => return event(Msg::AppEventDisconnected),
        What::Paused => return event(Msg::AppEventPaused),
        What::Resumed => return event(Msg::AppEventResumed),
        What::Call { tool, target } => match tool.as_str() {
            tools::SCAN => {
                let roots = if short { short_roots(target) } else { target.clone() };
                lang.fmt(Msg::AppCallScan, &[("roots", &roots)])
            }
            tools::TREE => lang.fmt(Msg::AppCallTree, &[("path", &path(target))]),
            tools::DIFF => lang.t(Msg::AppCallDiff).to_string(),
            tools::SYSTEM_ITEMS => lang.t(Msg::AppCallSystem).to_string(),
            tools::PROGRAMS => lang.t(Msg::AppCallPrograms).to_string(),
            tools::EXPLAIN => lang.fmt(Msg::AppCallExplain, &[("path", &path(target))]),
            tools::PLAN => lang.t(Msg::AppCallPlan).to_string(),
            tools::QUARANTINE => lang.t(Msg::AppCallQuarantine).to_string(),
            tools::REQUEST_APPLY => lang.t(Msg::AppCallApply).to_string(),
            other => format!("{other} {target}"),
        },
    };
    shown_path(&line)
}

/// What the finding says: the title, the line under it and what is wrong.
fn state(lang: Lang, core: &AppCore) -> (String, Option<String>, Option<String>) {
    let link = core.control.state();
    let error = core.shared.lock().unwrap().link_error.clone().map(|e| shown_path(&e));
    let client = link.client.as_deref().map(shown_name);
    let say = |title: Msg, lead: Msg, error: Option<String>| (lang.t(title).to_string(), Some(lang.t(lead).to_string()), error);
    match client {
        Some(client) => {
            let (title, lead) = if link.paused {
                (Msg::AppScreenPaused, Msg::AppScreenPausedLead)
            } else {
                (Msg::AppScreenConnected, Msg::AppScreenConnectedLead)
            };
            (lang.fmt(title, &[("client", &client)]), Some(lang.t(lead).to_string()), error)
        }
        None if error.is_some() => (lang.t(Msg::AppScreenLinkError).to_string(), None, error),
        None if link.refusing => say(Msg::AppScreenRefused, Msg::AppScreenRefusedLead, None),
        None => say(Msg::AppScreenNoAgent, Msg::AppScreenNoAgentLead, None),
    }
}

/// What one entry shows as a row.
struct Listed<'a> {
    lang: Lang,
    density: Density,
    figure_width: f32,
    asked: bool,
    open: Option<u64>,
    toggled: &'a mut Option<Option<u64>>,
}

impl Listed<'_> {
    /// The row of an entry. `headed` when its status word already stands at its group's head.
    fn entry(&mut self, ui: &mut Ui, e: &Entry, headed: bool) {
        let (lang, density) = (self.lang, self.density);
        let p = Palette::of(ui);
        let (status, colour, icon) = status_of(lang, e, self.asked, &p);
        let is_open = self.open == Some(e.id);
        // Out of view only the whole form is composed, for assistive technology.
        let said = plain(lang, e, false);
        let name = if is_open || rows::next_in_view(ui, density) { plain(lang, e, true) } else { String::new() };
        let line = match &e.what {
            What::Call { .. } => {
                let parts = [(!headed).then(|| status.to_string()), e.result.as_deref().map(shown_path)];
                parts.into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ")
            }
            What::Disconnected { reason } => shown_path(&gone_reason(lang, reason)),
            _ => String::new(),
        };
        let shown = rows::row(
            ui,
            egui::Id::unique(("agent-entry", e.id)),
            density,
            Row {
                icon,
                colour,
                name: &name,
                said: &said,
                line: &line,
                figure: Some(Figure::words(e.clock.clone())),
                figure_width: self.figure_width,
                share: None,
                open: is_open,
            },
        );
        if shown.response.clicked() {
            *self.toggled = Some((!is_open).then_some(e.id));
        }
        if !is_open {
            return;
        }
        rows::details(ui, density, &shown, |ui| {
            if shown.cut {
                rows::para(ui, density, &said, p.text);
                if !line.is_empty() {
                    rows::para(ui, density, &line, p.text_2);
                }
            }
            rows::value(ui, density, lang.t(Msg::AppDetailAgent), &shown_name(&e.client));
            match &e.what {
                What::Call { tool, target } => {
                    rows::value(ui, density, lang.t(Msg::AppDetailTool), &shown_path(tool));
                    if tool == tools::REQUEST_APPLY {
                        rows::value(ui, density, lang.t(Msg::AppDetailPlan), &shown_hash(target));
                    } else if !target.is_empty() {
                        rows::value(ui, density, lang.t(Msg::AppDetailTarget), &shown_path(target));
                    }
                }
                What::Disconnected { reason } => {
                    rows::value(ui, density, lang.t(Msg::AppDetailReason), &shown_path(&gone_reason(lang, reason)));
                }
                _ => {}
            }
            if let Some(result) = &e.result {
                rows::value(ui, density, lang.t(Msg::AppDetailResult), &shown_path(result));
            }
        });
    }
}

impl Screen {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let window = ui.ctx().viewport_rect().size();
        let density = Density::of(window.x, window.y);
        let mut entries = core.log.entries();
        entries.reverse();
        let asked = agent_asks(core);
        let link = core.control.state();
        // The call the strip means.
        let current = core.log.latest(|e| matches!(e.what, What::Call { .. }) && link.client.as_ref().is_none_or(|c| *c == e.client));
        let open = core.shared.lock().unwrap().agent.open;
        let (title, lead, error) = state(lang, core);
        let figures: Vec<Figure> = entries.iter().map(|e| Figure::words(e.clock.clone())).collect();
        let figure_width = rows::figure_width(ui, density, &figures);
        entries.retain(|e| current.as_ref().is_none_or(|c| c.id != e.id));

        // The head of the current call's group: its dot, its title and the call's status word.
        let p = Palette::of(ui);
        let group = current.as_ref().map(|e| {
            let (status, colour, _): (_, Color32, Icon) = status_of(lang, e, asked, &p);
            let running = matches!(e.status, Status::Running | Status::Waiting);
            let title = lang.t(if running { Msg::AppScreenNow } else { Msg::AppScreenLastCall });
            let dot = if running { colour } else { p.text_3 };
            (dot, title, Figure { colour: Some(colour), ..Figure::words(status.to_string()) })
        });
        let width = rows::column_width(ui);
        let height = group.as_ref().map(|(_, title, word)| rows::group_height(ui, density, width, title, Some(word)));

        let finding = (density != Density::Regular)
            .then(|| rows::finding_height(ui, density, width, &title, lead.as_deref(), error.as_deref()));

        // A list scrolled down stays still when entries arrive above what is on screen, when the
        // current call's group appears or goes, and when a finding that scrolls with it changes.
        let newest = current.iter().chain(entries.first()).map(|e| e.id).max().unwrap_or(0);
        let added = entries.iter().chain(current.iter()).filter(|e| e.id > self.newest).count();
        let appeared = match (self.group, height) {
            (None, Some(new)) => new,
            (Some(old), None) => -old,
            _ => 0.0,
        };
        let grown = self.finding.zip(finding).map_or(0.0, |(old, new)| new - old);
        let moved = added as f32 * rows::height(density) + appeared + grown;
        let offset = (self.newest > 0 && moved != 0.0 && self.offset > 0.0).then_some((self.offset + moved).max(0.0));
        self.newest = newest;
        self.group = height;
        self.finding = finding;

        let mut toggled = None;
        let head = |ui: &mut Ui| {
            rows::finding(ui, density, &title, lead.as_deref(), error.as_deref(), None);
        };
        let body = |ui: &mut Ui| {
            let p = Palette::of(ui);
            let mut listed = Listed { lang, density, figure_width, asked, open, toggled: &mut toggled };
            if let (Some(e), Some((dot, title, word))) = (&current, &group) {
                rows::group(ui, density, (*dot, false), title, Some(word));
                listed.entry(ui, e, true);
            }
            if current.is_none() && entries.is_empty() {
                ui.label(super::kit::Text::Body.rich(density, lang.t(Msg::AppNoActivity)).color(p.text_2));
            } else if !entries.is_empty() {
                rows::group(ui, density, (p.text_3, false), lang.t(Msg::AppScreenList), None);
                for e in &entries {
                    listed.entry(ui, e, false);
                }
            }
        };
        self.offset = rows::column(ui, density, "agent", offset, head, body);
        if let Some(open) = toggled {
            core.shared.lock().unwrap().agent.open = open;
            ui.ctx().request_repaint();
        }
    }
}

/// Whether a request of the agent is open: the person has not answered it.
pub(super) fn agent_asks(core: &AppCore) -> bool {
    core.shared.lock().unwrap().approval.approval.as_ref().is_some_and(|a| a.agent.is_some())
}

/// How a call stands, in words, colour and icon. With `asked` (see [`agent_asks`]), the agent's
/// running request to apply waits for the person; the log keeps it as running.
pub(super) fn status_of(lang: Lang, e: &Entry, asked: bool, p: &Palette) -> (&'static str, Color32, Icon) {
    let request = matches!(&e.what, What::Call { tool, .. } if tool == wdc_core::tools::REQUEST_APPLY);
    let (msg, colour, icon) = match e.status {
        Status::Running if asked && request => (Msg::AppStatusWaitingForYou, p.amber, Icon::Clock),
        Status::Running => (Msg::AppStatusRunning, p.blue, Icon::Play),
        Status::Waiting => (Msg::AppStatusWaiting, p.amber, Icon::Clock),
        Status::Done => (Msg::AppStatusDone, p.teal, Icon::Check),
        Status::Failed => (Msg::AppStatusFailed, p.red, Icon::Close),
        Status::Info => (Msg::AppStatusInfo, p.text_3, Icon::Info),
    };
    (lang.t(msg), colour, icon)
}

/// What a call did or a session went through, in a line: the paths and reasons in it come from
/// outside the app.
pub(super) fn describe(lang: Lang, e: &Entry) -> String {
    let line = match &e.what {
        What::Connected => lang.t(Msg::AppActConnected).to_string(),
        What::Disconnected { reason } => lang.fmt(Msg::AppActDisconnected, &[("reason", &gone_reason(lang, reason))]),
        What::Paused => lang.t(Msg::AppActPaused).to_string(),
        What::Resumed => lang.t(Msg::AppActResumed).to_string(),
        What::Call { tool, target } => match tool.as_str() {
            wdc_core::tools::SCAN => lang.fmt(Msg::AppActScanning, &[("roots", target)]),
            wdc_core::tools::TREE => lang.fmt(Msg::AppActTree, &[("path", target)]),
            wdc_core::tools::DIFF => lang.t(Msg::AppActDiff).to_string(),
            wdc_core::tools::SYSTEM_ITEMS => lang.t(Msg::AppActSystem).to_string(),
            wdc_core::tools::PROGRAMS => lang.t(Msg::AppActPrograms).to_string(),
            wdc_core::tools::EXPLAIN => lang.fmt(Msg::AppActExplain, &[("path", target)]),
            wdc_core::tools::PLAN => lang.t(Msg::AppActPlan).to_string(),
            wdc_core::tools::QUARANTINE => lang.t(Msg::AppActQuarantine).to_string(),
            wdc_core::tools::REQUEST_APPLY => lang.fmt(Msg::AppActRequestApply, &[("hash", &shown_hash(target))]),
            other => format!("{other} {target}"),
        },
    };
    shown_path(&line)
}

/// Why an agent is gone, in the person's language, for the reasons the engine gives; any other
/// is shown as it came.
fn gone_reason(lang: Lang, reason: &str) -> String {
    let message = match reason {
        DISCONNECTED_BY_HUMAN => Msg::AppGoneByYou,
        CLOSED => Msg::AppGoneClosed,
        ENDED => Msg::AppGoneEnded,
        INVALID => Msg::AppGoneInvalid,
        other => return other.to_string(),
    };
    lang.t(message).to_string()
}

/// The other reasons of `wdc_core::link`'s session, which it writes in place.
const CLOSED: &str = "the agent closed the connection";
const ENDED: &str = "the agent ended the session";
const INVALID: &str = "the agent sent an invalid message";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::View;
    use crate::testing::{hostile, shows_and_never_obeys, until, Agent, Fixture, Window, AGENT};

    #[test]
    fn the_engines_reasons_are_told_in_the_persons_language_and_others_as_they_came() {
        let engine = include_str!("../../../wdc-core/src/link/mod.rs");
        for (reason, message) in [
            (DISCONNECTED_BY_HUMAN, Msg::AppGoneByYou),
            (CLOSED, Msg::AppGoneClosed),
            (ENDED, Msg::AppGoneEnded),
            (INVALID, Msg::AppGoneInvalid),
        ] {
            assert!(engine.contains(&format!("\"{reason}\"")), "the engine no longer says {reason:?}");
            for lang in [Lang::En, Lang::PtBr] {
                assert_eq!(gone_reason(lang, reason), lang.t(message));
                let entry = Entry {
                    what: What::Disconnected { reason: reason.to_string() },
                    ..entry_of("demo")
                };
                assert!(describe(lang, &entry).ends_with(lang.t(message)));
            }
        }
        assert_eq!(gone_reason(Lang::PtBr, "demo reason"), "demo reason");
    }

    /// An entry as the log makes it.
    fn entry_of(client: &str) -> Entry {
        let folder = wdc_testkit::fresh_dir("agent-reasons");
        let log = wdc_core::activity::Log::new(&folder);
        log.push(client, What::Connected, Status::Info);
        let entry = log.entries().remove(0);
        wdc_testkit::remove_tree(&folder);
        entry
    }

    #[test]
    fn a_long_client_name_or_failure_does_not_widen_the_activity_panel() {
        use wdc_core::activity::{Status, What};
        for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
            for (n, word) in [format!("x.{}", "x".repeat(400)), format!("C:\\{}", "y".repeat(400)), "z".repeat(400)].iter().enumerate() {
                let f = Fixture::new(&format!("screen-activity-{width}-{n}"));
                let mut window = Window::new(&f, width, height);
                f.core.set_view(View::Agent);
                window.draw();
                let edge = |window: &Window| window.widget("Agent activity").rect.left();
                let before = edge(&window);
                let client: String = word.chars().take(80).collect();
                let entry = f.core.log.push(&client, What::Call { tool: "tree".into(), target: "demo".into() }, Status::Running);
                f.core.log.update(entry, Status::Failed, Some(word.clone()), None);
                window.draw();
                assert!((edge(&window) - before).abs() < 0.5, "{width} {n}: the panel grew from {before} to {}", edge(&window));
                // The client and the result are whole in what the row opens to.
                f.core.shared.lock().unwrap().agent.open = Some(entry);
                window.draw();
                assert!((edge(&window) - before).abs() < 0.5, "{width} {n}: open, the panel grew to {}", edge(&window));
                assert!(window.find(&client).is_some() && window.find(word).is_some(), "{width} {n}: {:#?}", window.widgets);
                let texts: Vec<_> = window.widgets.iter().filter(|w| w.text.contains(&word[word.len() - 40..]) || w.text == client).collect();
                assert!(texts.len() >= 2, "the client and the result");
                assert!(texts.iter().all(|w| w.rect.left() >= before - 0.5 && w.rect.right() <= width), "{width} {n}: {texts:?}");
            }
        }
    }

    #[test]
    fn a_long_path_in_the_agents_activity_keeps_every_line_inside_it() {
        use wdc_core::activity::{Status, What};
        for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
            for lang in [Lang::En, Lang::PtBr] {
                for drawn_before in [false, true] {
                    let f = Fixture::new(&format!("review-activity-{width}-{}-{drawn_before}", lang.tag()));
                    *f.core.lang.lock().unwrap() = lang;
                    f.core.set_view(View::Agent);
                    // Where the list begins with an empty history.
                    let mut empty = Window::new(&f, width, height);
                    empty.draw();
                    let begins = empty.widget(lang.t(Msg::AppNoActivity)).rect.left();
                    let mut window = Window::new(&f, width, height);
                    if drawn_before {
                        window.draw();
                    }
                    let path = format!(r"C:\{}", "y".repeat(297));
                    let entry = f.core.log.push("Demo Agent", What::Call { tool: "tree".into(), target: path.clone() }, Status::Running);
                    f.core.log.update(entry, Status::Done, None, None);
                    window.draw();
                    let title = window.all(lang.t(Msg::AppActivity)).into_iter().next().expect("the title").rect;
                    assert!((title.left() - begins).abs() < 0.5, "{width} {lang:?} {drawn_before}: {title:?} {begins}");
                    let line = window.widgets.iter().find(|w| w.text.contains(&path[path.len() - 40..])).expect("the call").rect;
                    assert!(line.left() >= begins - 0.5 && line.right() <= window.size.x, "{width} {lang:?} {drawn_before}: {line:?}");
                    let wide: Vec<_> = window.widgets.iter().filter(|w| w.rect.left() < -0.5 || w.rect.right() > width + 0.5).collect();
                    assert!(wide.is_empty(), "{width} {lang:?} {drawn_before}: {wide:?}");
                }
            }
        }
    }

    #[test]
    fn a_path_from_outside_in_the_activity_and_the_strip_is_shown_and_never_obeyed() {
        use wdc_core::tools;
        let f = Fixture::new("agent-hostile");
        f.core.set_view(View::Agent);
        for (tool, tag) in [(tools::SCAN, "scan"), (tools::TREE, "tree"), (tools::EXPLAIN, "explain"), ("demo-tool", "other")] {
            let call = What::Call { tool: tool.into(), target: hostile(tag) };
            let entry = f.core.log.push("Demo Agent", call, Status::Running);
            f.core.log.update(entry, Status::Failed, Some(hostile(&format!("result-{tag}"))), None);
        }
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        shows_and_never_obeys(&window, &["scan", "tree", "explain", "other", "result-scan", "result-other"]);
        // The strip says the last call, on any screen.
        f.core.set_view(View::Growth);
        window.draw();
        shows_and_never_obeys(&window, &["other"]);
    }

    fn open(f: &Fixture, width: f32, height: f32) -> Window {
        f.core.set_view(View::Agent);
        let mut window = Window::new(f, width, height);
        window.draw();
        window
    }

    #[test]
    fn who_is_connected_and_in_what_state_is_said_in_words() {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("agent-states-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let client = [("client", AGENT)];
            let says = |title: &str, lead: Msg| {
                let window = open(&f, 1120.0, 720.0);
                assert!(window.find(title).is_some(), "{title}: {:#?}", window.widgets);
                assert!(window.shows(&lang.t(lead).replace('`', "")), "{title}: {:#?}", window.widgets);
            };
            says(lang.t(Msg::AppScreenNoAgent), Msg::AppScreenNoAgentLead);
            let _agent = Agent::connect(&f);
            says(&lang.fmt(Msg::AppScreenConnected, &client), Msg::AppScreenConnectedLead);
            f.core.pause_agent();
            says(&lang.fmt(Msg::AppScreenPaused, &client), Msg::AppScreenPausedLead);
            f.core.shared.lock().unwrap().link_error = Some("demonstration error".into());
            says(&lang.fmt(Msg::AppScreenPaused, &client), Msg::AppScreenPausedLead);
            assert!(open(&f, 1120.0, 720.0).find("demonstration error").is_some(), "a line under the lead");
            f.core.shared.lock().unwrap().link_error = None;
            f.core.disconnect_agent();
            until("the disconnection", || f.core.control.state().client.is_none());
            says(lang.t(Msg::AppScreenRefused), Msg::AppScreenRefusedLead);
            f.core.shared.lock().unwrap().link_error = Some("demonstration error".into());
            let window = open(&f, 1120.0, 720.0);
            assert!(window.find(lang.t(Msg::AppScreenLinkError)).is_some() && window.find("demonstration error").is_some());
        }
    }

    #[test]
    fn a_request_not_answered_reads_waiting_for_you() {
        let f = Fixture::new("agent-waiting");
        let plan = f.long_plan(1);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, false);
        f.open_id();
        f.core.decide_later();
        let window = open(&f, 1120.0, 720.0);
        assert!(window.find(Lang::En.t(Msg::AppStatusWaitingForYou)).is_some(), "{:#?}", window.widgets);
        assert!(window.find(Lang::En.t(Msg::AppScreenNow)).is_some());
        assert!(window.shows(Lang::En.t(Msg::AppCallApply)));
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }

    #[test]
    fn a_path_is_told_by_its_last_two_parts_and_whole_in_the_name() {
        assert_eq!(short_path(r"C:\Users\demo\pip\Cache"), r"pip\Cache");
        assert_eq!(short_path(r"C:\demo"), r"C:\demo");
        assert_eq!(short_roots(r"C:\Users\demo\a, D:\x\y\z, E:\w"), r"demo\a +2");
        assert_eq!(short_roots(r"C:\demo\one, two"), r"demo\one, two");
        let f = Fixture::new("agent-short");
        let target = r"C:\Users\demo\AppData\Local\pip\Cache";
        let id = f.core.log.push(AGENT, What::Call { tool: tools::TREE.into(), target: target.into() }, Status::Running);
        f.core.log.update(id, Status::Done, None, None);
        let window = open(&f, 1120.0, 720.0);
        assert!(window.painted.iter().any(|p| p.text == r"Look at pip\Cache"), "{:#?}", window.painted);
        let row = window.widgets.iter().find(|w| w.text.starts_with("Look at ")).expect("the row");
        assert!(row.text.contains(target), "{row:?}");
    }

    /// Turns the wheel over the list and lets it come to rest.
    fn scroll_down(window: &mut Window) {
        scroll(window, eframe::egui::pos2(400.0, 500.0));
    }

    fn scroll(window: &mut Window, at: eframe::egui::Pos2) {
        let scroll = eframe::egui::Event::MouseWheel {
            unit: eframe::egui::MouseWheelUnit::Point,
            delta: eframe::egui::vec2(0.0, -300.0),
            phase: eframe::egui::TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        };
        window.frame(vec![eframe::egui::Event::PointerMoved(at), scroll]);
        for _ in 0..30 {
            window.frame(Vec::new());
        }
    }

    /// The rows of the list, top to bottom.
    fn rows(window: &Window) -> Vec<crate::testing::Widget> {
        let button = eframe::egui::accesskit::Role::Button;
        let mut rows: Vec<_> = window.widgets.iter().filter(|w| w.role == button && w.text.starts_with("Look at ")).cloned().collect();
        rows.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
        rows
    }

    fn folder(f: &Fixture, client: &str, n: usize) {
        let target = format!(r"C:\demo\folder-{n:02}");
        f.core.log.push(client, What::Call { tool: tools::TREE.into(), target }, Status::Done);
    }

    #[test]
    fn what_is_on_screen_stays_still_when_the_current_calls_group_goes_and_comes() {
        let f = Fixture::new("agent-group-still");
        (0..30).for_each(|n| folder(&f, AGENT, n));
        let mut window = open(&f, 1120.0, 720.0);
        scroll_down(&mut window);
        let top = |window: &Window| rows(window).iter().find(|w| w.text.contains("folder-15")).expect("the row").rect.top();
        let group = |window: &Window| window.find(Lang::En.t(Msg::AppScreenLastCall)).is_some();
        let before = top(&window);
        assert!(group(&window));
        // Another client, with no call of its own: the group goes.
        let _agent = Agent::connect_as(&f, "Other Agent");
        window.draw();
        window.draw();
        assert!(!group(&window));
        assert!((top(&window) - before).abs() < 1.0, "gone: {before} {}", top(&window));
        folder(&f, "Other Agent", 30);
        window.draw();
        window.draw();
        assert!(group(&window));
        assert!((top(&window) - before).abs() < 1.0, "come: {before} {}", top(&window));
    }

    #[test]
    fn a_list_at_the_top_stays_at_the_top_when_an_entry_arrives() {
        let f = Fixture::new("agent-top");
        (0..30).for_each(|n| folder(&f, AGENT, n));
        let mut window = open(&f, 1120.0, 720.0);
        let before = rows(&window)[0].rect.top();
        folder(&f, AGENT, 30);
        window.draw();
        window.draw();
        let first = rows(&window)[0].clone();
        assert!(first.text.contains("folder-30") && (first.rect.top() - before).abs() < 0.5, "{first:?} {before}");
    }

    #[test]
    fn the_call_shown_is_the_connected_clients_not_anothers_later_one() {
        let f = Fixture::new("agent-current");
        let _agent = Agent::connect(&f);
        folder(&f, AGENT, 1);
        folder(&f, "Other Agent", 2);
        let window = open(&f, 1120.0, 720.0);
        assert!(window.find(Lang::En.t(Msg::AppScreenLastCall)).is_some());
        let first = rows(&window)[0].clone();
        assert!(first.text.contains("folder-01"), "{first:?}");
    }

    #[test]
    fn a_row_closes_on_a_second_press_and_another_takes_its_place() {
        let f = Fixture::new("agent-open");
        folder(&f, AGENT, 1);
        folder(&f, AGENT, 2);
        let ids: Vec<u64> = f.core.log.entries().iter().map(|e| e.id).collect();
        let mut window = open(&f, 1120.0, 900.0);
        let is_open = || f.core.shared.lock().unwrap().agent.open;
        let at = |window: &Window, n: &str| rows(window).iter().find(|w| w.text.contains(n)).expect("the row").rect.center();
        let click = |window: &mut Window, n: &str| {
            let to = at(window, n);
            window.click_at(to);
            window.draw();
        };
        click(&mut window, "folder-01");
        assert_eq!(is_open(), Some(ids[0]));
        click(&mut window, "folder-02");
        assert_eq!(is_open(), Some(ids[1]), "another replaces it");
        click(&mut window, "folder-02");
        assert_eq!(is_open(), None, "a second click closes");
        let to = at(&window, "folder-01");
        window.tab_to(to);
        window.key(eframe::egui::Key::Enter);
        assert_eq!(is_open(), Some(ids[0]));
        window.key(eframe::egui::Key::Enter);
        assert_eq!(is_open(), None, "a second Enter closes");
    }

    #[test]
    fn what_is_on_screen_stays_still_when_an_entry_arrives() {
        for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (427.0, 267.0), (320.0, 200.0)] {
            let f = Fixture::new(&format!("agent-still-{width}"));
            (0..30).for_each(|n| folder(&f, AGENT, n));
            let mut window = open(&f, width, height);
            scroll(&mut window, eframe::egui::pos2(width / 2.0, height / 2.0));
            let row = rows(&window).into_iter().find(|w| w.rect.top() > height / 3.0).expect("a row on screen");
            let top = |window: &Window| rows(window).iter().find(|w| w.text == row.text).expect("the row").rect.top();
            folder(&f, AGENT, 30);
            window.draw();
            window.draw();
            assert!((top(&window) - row.rect.top()).abs() < 1.0, "{width}: {} {}", row.rect.top(), top(&window));
        }
    }

    #[test]
    fn what_is_on_screen_stays_still_when_a_link_error_appears_in_a_finding_that_scrolls() {
        for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
            let f = Fixture::new(&format!("agent-still-error-{width}"));
            (0..30).for_each(|n| folder(&f, AGENT, n));
            let mut window = open(&f, width, height);
            scroll(&mut window, eframe::egui::pos2(width / 2.0, height / 2.0));
            let row = rows(&window).into_iter().find(|w| w.rect.top() > height / 3.0).expect("a row on screen");
            let top = |window: &Window| rows(window).iter().find(|w| w.text == row.text).expect("the row").rect.top();
            for error in [Some("demonstration error".to_string()), None] {
                f.core.shared.lock().unwrap().link_error = error.clone();
                window.draw();
                window.draw();
                assert!((top(&window) - row.rect.top()).abs() < 1.0, "{width} {error:?}: {} {}", row.rect.top(), top(&window));
            }
        }
    }
}
