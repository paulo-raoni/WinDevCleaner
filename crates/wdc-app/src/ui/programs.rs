//! Installed programs.

use std::sync::Arc;

use eframe::egui::{self, Align, Layout};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::programs::{Program, Report, Scope};

use super::kit::widgets::{column, Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use crate::core::notice::shown_path;
use crate::core::AppCore;

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    /// Installed programs: read-only. Each program's own uninstall command is shown for the person
    /// to copy; the app never runs it. Then the folders an uninstall left behind, as candidates.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let window = ui.ctx().viewport_rect().size();
        let density = Density::of(window.x, window.y);
        if ui.add(Button::new(Kind::Quiet, Icon::Programs, lang.t(Msg::AppReadPrograms), density)).clicked() {
            core.start_programs();
        }
        ui.add_space(4.0);
        let report = core.shared.lock().unwrap().programs.report.clone();
        let Some(report) = report else {
            ui.label(lang.t(Msg::AppProgramsNotRead));
            return;
        };
        super::kit::scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
            programs(ui, lang, density, &report);
            leftovers(ui, lang, density, &report);
        });
    }
}

/// How many programs there are, and each one.
fn programs(ui: &mut egui::Ui, lang: Lang, density: Density, report: &Report) {
    let p = Palette::of(ui);
    if report.programs.is_empty() {
        ui.label(lang.t(Msg::AppProgramsNone));
        return;
    }
    let count = match report.programs.len() {
        1 => lang.t(Msg::AppProgramsCountOne).to_string(),
        n => lang.fmt(Msg::AppProgramsCount, &[("n", &fmt::count(lang, n as u64))]),
    };
    ui.label(Text::Heading.rich(density, count));
    ui.label(Text::Small.rich(density, lang.t(Msg::AppProgramsIntro)).color(p.text_3));
    ui.add_space(8.0);
    for program in &report.programs {
        entry(ui, lang, density, program);
        ui.add_space(8.0);
    }
}

/// One program: its size in a column of its own, then its name, what Windows says of it and its
/// commands.
fn entry(ui: &mut egui::Ui, lang: Lang, density: Density, program: &Program) {
    let p = Palette::of(ui);
    let scope = lang.t(match program.scope {
        Scope::User => Msg::AppProgramsThisUser,
        Scope::Machine => Msg::AppProgramsAllUsers,
    });
    let installed = program.install_date.as_deref().map(|date| lang.fmt(Msg::AppProgramsInstalled, &[("date", date)]));
    let facts: Vec<&str> = [program.version.as_deref(), program.publisher.as_deref(), installed.as_deref(), Some(scope)]
        .into_iter()
        .flatten()
        .collect();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        column(ui, density.pick(88.0, 80.0, 72.0), Layout::right_to_left(Align::Min), |ui| {
            match program.reported_size_bytes {
                Some(bytes) => ui.label(Text::Strong.rich(density, fmt::bytes(lang, bytes))),
                None => ui.label(Text::Small.rich(density, lang.t(Msg::AppProgramsNoSize)).color(p.text_3)),
            };
        });
        ui.vertical(|ui| {
            ui.add(egui::Label::new(Text::Strong.rich(density, shown_path(&program.name))).wrap());
            ui.add(egui::Label::new(Text::Small.rich(density, shown_path(&facts.join(" · "))).color(p.text_2)).wrap());
            match &program.uninstall_command {
                Some(c) => command(ui, density, lang.t(Msg::AppProgramsUninstallLabel), c),
                None => {
                    ui.label(Text::Small.rich(density, lang.t(Msg::AppProgramsNoCommand)).color(p.text_3));
                }
            }
            if let Some(c) = &program.quiet_uninstall_command {
                command(ui, density, lang.t(Msg::AppProgramsQuietLabel), c);
            }
        });
    });
}

/// A command for the person to copy: what it is for, then the command, selectable.
fn command(ui: &mut egui::Ui, density: Density, label: &str, command: &str) {
    let p = Palette::of(ui);
    ui.label(Text::Small.rich(density, label).color(p.text_3));
    ui.add(egui::Label::new(Text::Mono.rich(density, shown_path(command))).selectable(true).wrap());
}

/// What could not be read, and the folders an uninstall left behind.
fn leftovers(ui: &mut egui::Ui, lang: Lang, density: Density, report: &Report) {
    let p = Palette::of(ui);
    ui.separator();
    for e in &report.errors {
        ui.label(Text::Body.rich(density, lang.fmt(Msg::AppProgramsReadError, &[("error", &shown_path(e))])).color(p.red));
    }
    // The report says when there is a note; the window words it for itself.
    if report.leftovers_note(lang).is_some() {
        ui.label(match report.unreadable {
            0 => lang.t(Msg::AppProgramsFirstLook).to_string(),
            1 => lang.t(Msg::AppProgramsUnreadableOne).to_string(),
            n => lang.fmt(Msg::AppProgramsUnreadable, &[("n", &fmt::count(lang, n as u64))]),
        });
        return;
    }
    if !report.leftovers_checked {
        return;
    }
    if report.leftovers.is_empty() {
        ui.label(lang.t(Msg::AppProgramsNoLeftovers));
        return;
    }
    ui.label(Text::Heading.rich(density, lang.t(Msg::AppProgramsLeftovers)));
    ui.add_space(4.0);
    for l in &report.leftovers {
        ui.add(egui::Label::new(Text::Mono.rich(density, shown_path(&l.folder))).selectable(true).wrap());
        ui.label(Text::Body.rich(density, shown_path(&l.why(lang))));
        ui.label(Text::Small.rich(density, lang.t(Msg::AppProgramsCandidate)).color(p.text_3));
        ui.add_space(8.0);
    }
}

#[cfg(test)]
#[path = "programs_tests.rs"]
mod tests;
