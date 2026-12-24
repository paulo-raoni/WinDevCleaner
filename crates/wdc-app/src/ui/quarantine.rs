//! "Quarantine".

use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::shared::rule_of;
use crate::core::AppCore;

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    /// "Quarantine": what is held, with restore and purge.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let (items, last, busy) = {
            let s = core.shared.lock().unwrap();
            (s.quarantine.items.clone().unwrap_or_default(), s.quarantine.last_change.clone(), s.quarantine.busy)
        };
        let held: u64 = items.iter().map(|e| e.bytes_on_disk).sum();
        ui.label(
            RichText::new(if items.is_empty() {
                lang.t(Msg::CliQuarantineEmpty).to_string()
            } else {
                lang.fmt(Msg::CliQuarantineHeld, &[("size", &fmt::bytes(held)), ("n", &items.len().to_string())])
            })
            .strong(),
        );
        if let Some(t) = last {
            ui.label(t);
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy && !items.is_empty(), egui::Button::new(lang.t(Msg::AppPurgeOld))).clicked() {
                core.start_quarantine_change(None, false);
            }
            if ui.add_enabled(!busy && !items.is_empty(), egui::Button::new(lang.t(Msg::AppPurgeNow))).clicked() {
                core.start_quarantine_change(None, true);
            }
            if busy {
                ui.spinner();
            }
        });
        ui.separator();
        let now = wdc_core::time::now_unix_ms() / 1000;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for e in items.iter() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&e.id).monospace().weak());
                    ui.label(format!("{:>10}", fmt::bytes(e.bytes_on_disk)));
                    ui.label(RichText::new(&e.original).monospace());
                    if ui.add_enabled(!busy, egui::Button::new(lang.t(Msg::AppRestore))).clicked() {
                        core.start_quarantine_change(Some(e.id.clone()), false);
                    }
                });
                let title = rule_of(&e.rule_id).map(|r| r.title(lang).to_string()).unwrap_or_else(|| e.rule_id.clone());
                let days = now.saturating_sub(e.moved_at) / 86_400;
                ui.label(RichText::new(lang.fmt(Msg::CliQuarantineLine, &[("rule", &title), ("days", &days.to_string()), ("stored", &e.stored)])).weak());
            }
        });
    }
}
