//! Installed programs.

use std::sync::Arc;

use eframe::egui::{self, Color32, RichText};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use crate::core::AppCore;

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    /// Installed programs: read-only. Each program's own uninstall command is shown for the person
    /// to copy; the app never runs it. Then the folders an uninstall left behind, as candidates.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        use wdc_core::programs::Scope;
        if ui.button(lang.t(Msg::AppReadPrograms)).clicked() {
            core.start_programs();
        }
        let report = core.shared.lock().unwrap().programs.report.clone();
        let Some(report) = report else {
            ui.label(lang.t(Msg::AppProgramsNotRead));
            return;
        };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(
                RichText::new(lang.fmt(Msg::CliProgramsHeader, &[("n", &fmt::count(report.programs.len() as u64))])).weak(),
            );
            if report.programs.is_empty() {
                ui.label(lang.t(Msg::CliProgramsNone));
            }
            ui.add_space(4.0);
            for p in &report.programs {
                let size = p.reported_size_bytes.map(fmt::bytes).unwrap_or_else(|| lang.t(Msg::CliProgramsNoSize).to_string());
                let scope = lang.t(match p.scope {
                    Scope::User => Msg::ProgScopeUser,
                    Scope::Machine => Msg::ProgScopeMachine,
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{size:>10}")).monospace().strong());
                    ui.label(RichText::new(&p.name).strong());
                    for extra in [p.version.as_deref(), p.publisher.as_deref(), p.install_date.as_deref()].into_iter().flatten() {
                        ui.label(RichText::new(extra).weak());
                    }
                    ui.label(RichText::new(format!("[{scope}]")).weak());
                });
                match &p.uninstall_command {
                    Some(c) => {
                        ui.add(egui::Label::new(RichText::new(c).monospace()).selectable(true));
                    }
                    None => {
                        ui.label(RichText::new(lang.t(Msg::CliProgramsNoCommand)).weak());
                    }
                }
                if let Some(c) = &p.quiet_uninstall_command {
                    ui.label(RichText::new(lang.t(Msg::AppProgramsQuietLabel)).weak());
                    ui.add(egui::Label::new(RichText::new(c).monospace()).selectable(true));
                }
                ui.add_space(4.0);
            }
            ui.separator();
            for e in &report.errors {
                ui.label(RichText::new(lang.fmt(Msg::CliProgramsReadError, &[("error", e)])).color(Color32::from_rgb(0xeb, 0x57, 0x57)));
            }
            if let Some(note) = report.leftovers_note(lang) {
                ui.label(note);
            } else if report.leftovers_checked {
                if report.leftovers.is_empty() {
                    ui.label(lang.t(Msg::CliProgramsLeftoversNone));
                } else {
                    ui.label(RichText::new(lang.t(Msg::CliProgramsLeftoversHeader)).strong());
                    for l in &report.leftovers {
                        ui.add(egui::Label::new(RichText::new(&l.folder).monospace()).selectable(true));
                        ui.label(
                            RichText::new(l.why(lang)).weak(),
                        );
                        ui.label(RichText::new(lang.fmt(Msg::ProgLeftoverNote, &[("explain", &l.explain)])).weak());
                        ui.add_space(4.0);
                    }
                }
            }
        });
    }
}
