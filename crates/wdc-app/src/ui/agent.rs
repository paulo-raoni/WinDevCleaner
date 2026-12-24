//! The activity panel: every call of the agent, live.

use std::sync::Arc;

use eframe::egui::{self, Color32, RichText};

use wdc_core::activity::{Entry, Status, What};
use wdc_core::i18n::{Lang, Msg};

use crate::core::notice::shown_hash;
use crate::core::AppCore;

/// The width the panel starts with.
const WIDTH: f32 = 380.0;

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        // Activity panel.
        // While the person decides, nothing in the history takes room from what they decide on:
        // the panel is no wider than it starts, and every line of it stays inside.
        let held = core.shared.lock().unwrap().held();
        let mut panel = egui::Panel::right("activity").default_size(WIDTH);
        if held {
            panel = panel.max_size(WIDTH);
        }
        panel.show(ui, |ui| {
            ui.heading(lang.t(Msg::AppActivity));
            ui.separator();
            let entries = core.log.entries();
            if entries.is_empty() {
                ui.label(RichText::new(lang.t(Msg::AppNoActivity)).weak());
            }
            egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                for e in &entries {
                    let (status, color) = status_text(lang, e.status);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&e.clock).monospace().weak());
                        fitted(ui, RichText::new(&e.client).strong());
                        if held {
                            fitted(ui, RichText::new(describe(lang, e)));
                        } else {
                            ui.label(describe(lang, e));
                        }
                        ui.label(RichText::new(status).color(color));
                        if let Some(r) = &e.result {
                            fitted(ui, RichText::new(r).weak());
                        }
                    });
                }
            });
        });
    }
}

/// A label that stays inside the panel. A text with a word too long for a whole line breaks
/// anywhere: left to break between words, such a word can widen the panel.
fn fitted(ui: &mut egui::Ui, text: RichText) {
    let room = ui.available_width();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let too_long = text
        .text()
        .split(|c: char| c.is_whitespace() && c != '\u{a0}')
        .any(|word| ui.fonts_mut(|f| f.layout_no_wrap(word.to_owned(), font.clone(), Color32::PLACEHOLDER).size().x) > room);
    if too_long {
        let job = egui::WidgetText::from(text).into_layout_job(ui.style(), egui::FontSelection::Default, egui::Align::Center);
        let mut job = Arc::unwrap_or_clone(job);
        job.wrap.break_anywhere = true;
        ui.label(job);
    } else {
        ui.label(text);
    }
}

fn status_text(lang: Lang, s: Status) -> (&'static str, Color32) {
    match s {
        Status::Running => (lang.t(Msg::AppStatusRunning), Color32::from_rgb(0x2f, 0x80, 0xed)),
        Status::Waiting => (lang.t(Msg::AppStatusWaiting), Color32::from_rgb(0xd9, 0x8c, 0x00)),
        Status::Done => (lang.t(Msg::AppStatusDone), Color32::from_rgb(0x27, 0xae, 0x60)),
        Status::Failed => (lang.t(Msg::AppStatusFailed), Color32::from_rgb(0xeb, 0x57, 0x57)),
        Status::Info => (lang.t(Msg::AppStatusInfo), Color32::GRAY),
    }
}

fn describe(lang: Lang, e: &Entry) -> String {
    match &e.what {
        What::Connected => lang.t(Msg::AppActConnected).to_string(),
        What::Disconnected { reason } => lang.fmt(Msg::AppActDisconnected, &[("reason", reason)]),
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
