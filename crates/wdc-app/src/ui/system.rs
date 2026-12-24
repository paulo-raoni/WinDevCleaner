//! System items.

use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::i18n::{Lang, Msg};

use crate::core::AppCore;

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    /// System items: always report-only, each with the Windows tool that manages it.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        if ui.button(lang.t(Msg::AppReadSystem)).clicked() {
            core.start_system_items();
        }
        let items = core.shared.lock().unwrap().system.items.clone();
        let Some(items) = items else {
            ui.label(lang.t(Msg::AppSystemNotRead));
            return;
        };
        super::kit::scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
            for it in items.iter().filter(|i| wdc_core::system::is_listed(i)) {
                let size = wdc_core::system::size_text(lang, it);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{size:>10}")).monospace().strong());
                    ui.label(RichText::new(lang.t(it.kind.name())).strong());
                    if let Some(p) = &it.path {
                        ui.label(RichText::new(p).monospace().weak());
                    }
                });
                ui.label(RichText::new(lang.t(it.kind.managed_by())).weak());
                ui.add_space(4.0);
            }
        });
    }
}
