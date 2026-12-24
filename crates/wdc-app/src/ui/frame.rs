//! The frame around every screen: toolbar, agent banner and tab row.

use std::sync::Arc;

use eframe::egui::{self, Color32, RichText};

use wdc_core::i18n::{Lang, Msg};

use crate::core::{AppCore, View};

#[derive(Default)]
pub(super) struct Screen {
    /// The "Scan faster" switch: off at every start, not saved.
    scan_faster: bool,
}

impl Screen {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let link = core.control.state();

        // Toolbar.
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("WinDevCleaner");
                ui.separator();
                let scanning = core.shared.lock().unwrap().space.scanning.is_some();
                if ui.add_enabled(!scanning, egui::Button::new(lang.t(Msg::AppScan))).clicked() {
                    core.start_human_scan(self.scan_faster);
                }
                ui.checkbox(&mut self.scan_faster, lang.t(Msg::AppScanFaster))
                    .on_hover_text(lang.t(Msg::AppScanFasterHint));
                ui.label(RichText::new(lang.t(Msg::AppReadOnlyNote)).weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut chosen = lang;
                    egui::ComboBox::from_id_salt("lang")
                        .selected_text(chosen.tag())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut chosen, Lang::En, "English");
                            ui.selectable_value(&mut chosen, Lang::PtBr, "Português (Brasil)");
                        });
                    ui.label(lang.t(Msg::AppLanguage));
                    if chosen != lang {
                        *core.lang.lock().unwrap() = chosen;
                    }
                });
            });
            ui.add_space(4.0);
        });

        // Agent banner with the human's controls, always visible.
        egui::Panel::top("agent").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                match &link.client {
                    Some(client) => {
                        ui.label(
                            RichText::new(lang.fmt(Msg::AppAgentConnected, &[("client", client)]))
                                .strong()
                                .color(Color32::from_rgb(0x2f, 0x80, 0xed)),
                        );
                    }
                    None if link.refusing => {
                        ui.label(RichText::new(lang.t(Msg::AppAgentsRefused)).color(Color32::from_rgb(0xd9, 0x8c, 0x00)));
                    }
                    None => {
                        ui.label(RichText::new(lang.t(Msg::AppNoAgent)).weak());
                    }
                }
                let connected = link.client.is_some();
                if link.paused {
                    if ui.add_enabled(connected, egui::Button::new(lang.t(Msg::AppResumeAgent))).clicked() {
                        core.resume_agent();
                    }
                } else if ui.add_enabled(connected, egui::Button::new(lang.t(Msg::AppPauseAgent))).clicked() {
                    core.pause_agent();
                }
                if ui.add_enabled(connected, egui::Button::new(lang.t(Msg::AppDisconnectAgent))).clicked() {
                    core.disconnect_agent();
                }
                if link.refusing && !connected && ui.button(lang.t(Msg::AppAllowAgents)).clicked() {
                    core.allow_agents();
                }
                if link.paused {
                    ui.label(RichText::new(lang.t(Msg::AppAgentPausedBanner)).color(Color32::from_rgb(0xd9, 0x8c, 0x00)));
                }
                if let Some(err) = &core.shared.lock().unwrap().link_error {
                    ui.label(RichText::new(lang.fmt(Msg::AppLinkUnavailable, &[("error", err)])).color(Color32::from_rgb(0xeb, 0x57, 0x57)));
                }
            });
            ui.add_space(4.0);
        });
    }
}

/// The row of tabs at the top of the central panel.
pub(super) fn tabs(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, view: View) {
    ui.horizontal(|ui| {
        for (v, label) in [
            (View::Space, Msg::AppWhereIsMySpace),
            (View::Growth, Msg::AppTabGrowth),
            (View::System, Msg::AppTabSystem),
            (View::Programs, Msg::AppTabPrograms),
            (View::Explain, Msg::AppTabExplain),
            (View::Plan, Msg::AppTabPlan),
            (View::Quarantine, Msg::AppTabQuarantine),
        ] {
            if ui.selectable_label(view == v, RichText::new(lang.t(label)).heading()).clicked() {
                if v == View::Quarantine {
                    core.refresh_quarantine();
                }
                core.set_view(v);
            }
        }
    });
    ui.separator();
}
