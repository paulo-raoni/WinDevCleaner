//! The Agent screen: every call of the agent, live, with its status in words and an icon.

use std::sync::Arc;

use eframe::egui::{self, vec2, Color32, RichText};

use wdc_core::activity::{Entry, Status, What};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::link::DISCONNECTED_BY_HUMAN;

use crate::core::notice::{shown_hash, shown_name};
use crate::core::AppCore;

use super::kit::{Icon, Palette};

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let entries = core.log.entries();
        if entries.is_empty() {
            ui.label(RichText::new(lang.t(Msg::AppNoActivity)).weak());
        }
        super::kit::scroll(ui, egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]), |ui| {
            for e in &entries {
                entry(ui, lang, e);
                ui.separator();
            }
        });
    }
}

/// One call: when, how it stands, who and what, and what came of it.
fn entry(ui: &mut egui::Ui, lang: Lang, e: &Entry) {
    let p = Palette::of(ui);
    let (status, colour) = status_text(lang, e.status, &p);
    let line = ui.text_style_height(&egui::TextStyle::Body);
    ui.spacing_mut().interact_size.y = line;
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.horizontal_top(|ui| {
        ui.label(RichText::new(&e.clock).monospace().weak());
        let icon = match e.status {
            Status::Running => Icon::Play,
            Status::Waiting => Icon::Clock,
            Status::Done => Icon::Check,
            Status::Failed => Icon::Close,
            Status::Info => Icon::Info,
        };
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
                    fitted(ui, RichText::new(r).weak());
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

pub(super) fn status_text(lang: Lang, s: Status, p: &Palette) -> (&'static str, Color32) {
    match s {
        Status::Running => (lang.t(Msg::AppStatusRunning), p.blue),
        Status::Waiting => (lang.t(Msg::AppStatusWaiting), p.amber),
        Status::Done => (lang.t(Msg::AppStatusDone), p.teal),
        Status::Failed => (lang.t(Msg::AppStatusFailed), p.red),
        Status::Info => (lang.t(Msg::AppStatusInfo), p.text_3),
    }
}

pub(super) fn describe(lang: Lang, e: &Entry) -> String {
    match &e.what {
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
    }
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
}
