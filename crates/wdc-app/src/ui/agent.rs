//! The Agent screen: every call of the agent, live, with its status in words and an icon.

use std::sync::Arc;

use eframe::egui::{self, vec2, Color32, RichText};

use wdc_core::activity::{Entry, Status, What};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::link::DISCONNECTED_BY_HUMAN;

use crate::core::notice::{shown_hash, shown_name, shown_path};
use crate::core::AppCore;

use super::kit::{Icon, Palette};

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let entries = core.log.entries();
        let asked = agent_asks(core);
        if entries.is_empty() {
            ui.label(RichText::new(lang.t(Msg::AppNoActivity)).weak());
        }
        super::kit::scroll(ui, egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]), |ui| {
            for e in &entries {
                entry(ui, lang, e, asked);
                ui.separator();
            }
        });
    }
}

/// One call: when, how it stands, who and what, and what came of it.
fn entry(ui: &mut egui::Ui, lang: Lang, e: &Entry, asked: bool) {
    let p = Palette::of(ui);
    let (status, colour, icon) = status_of(lang, e, asked, &p);
    let line = ui.text_style_height(&egui::TextStyle::Body);
    ui.spacing_mut().interact_size.y = line;
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.horizontal_top(|ui| {
        ui.label(RichText::new(&e.clock).monospace().weak());
        let (slot, _) = ui.allocate_exact_size(vec2(16.0, line), egui::Sense::hover());
        icon.paint(ui.painter(), slot.center(), 16.0, colour);
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                fitted(ui, RichText::new(shown_name(&e.client)).strong());
                fitted(ui, RichText::new(describe(lang, e)));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(status).color(colour));
                if let Some(r) = &e.result {
                    fitted(ui, RichText::new(shown_path(r)).weak());
                }
            });
        });
    });
}

/// A label that stays inside the screen. A text with a word too long for a whole line breaks
/// anywhere: left to break between words, such a word can widen the screen.
fn fitted(ui: &mut egui::Ui, text: RichText) {
    let room = ui.available_width();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let too_long = text
        .text()
        .split(|c: char| c.is_whitespace() && c != '\u{a0}')
        .any(|word| ui.fonts_mut(|f| f.layout_no_wrap(word.to_owned(), font.clone(), Color32::PLACEHOLDER).size().x) > room);
    if too_long {
        // From a line's start, so that no word is broken after its first letters.
        if ui.cursor().left() > ui.max_rect().left() + 1.0 {
            ui.end_row();
        }
        let job = egui::WidgetText::from(text).into_layout_job(ui.style(), egui::FontSelection::Default, egui::Align::Center);
        let mut job = Arc::unwrap_or_clone(job);
        job.wrap.break_anywhere = true;
        ui.label(job);
    } else {
        ui.label(text);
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
    use crate::testing::{hostile, shows_and_never_obeys, Fixture, Window};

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
                let texts: Vec<_> = window.widgets.iter().filter(|w| w.text.contains(&word[word.len() - 40..]) || w.text == client).collect();
                assert_eq!(texts.len(), 2, "the client and the result");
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
}
