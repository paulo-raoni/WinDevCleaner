//! Installed programs, largest first, and the folders an uninstall left behind.

use std::sync::Arc;

use eframe::egui::{self, Ui};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::programs::{Leftover, Program, Report, Scope};

use super::kit::widgets::{Button, Kind};
use super::kit::{Density, Icon, Palette};
use super::system::rows::{self, Figure, Row};
use crate::core::notice::shown_path;
use crate::core::programs::Open;
use crate::core::AppCore;

#[derive(Default)]
pub(super) struct Screen {
    /// The report last drawn, and its programs sorted: those with a size, then those without.
    sorted: Option<(Arc<Report>, Vec<usize>, usize)>,
}

/// Largest first, then without a size; ties and the rest by name, ignoring case. With how many
/// have a size.
fn order(programs: &[Program]) -> (Vec<usize>, usize) {
    let mut order: Vec<usize> = (0..programs.len()).collect();
    order.sort_by_cached_key(|&i| {
        let p = &programs[i];
        (std::cmp::Reverse(p.reported_size_bytes.map_or(0, |b| u128::from(b) + 1)), p.name.to_lowercase())
    });
    let sized = programs.iter().filter(|p| p.reported_size_bytes.is_some()).count();
    (order, sized)
}

fn identity(program: &Program) -> Open {
    Open::Program(program.scope, program.view, program.key_name.clone())
}

fn id(open: &Open) -> egui::Id {
    egui::Id::unique(match open {
        Open::Program(scope, view, key) => (0, *scope as u32, *view as u32, key.as_str()),
        Open::Leftover(folder) => (1, 0, 0, folder.as_str()),
        Open::Errors => (2, 0, 0, ""),
    })
}

fn for_whom(lang: Lang, program: &Program) -> &'static str {
    lang.t(match program.scope {
        Scope::User => Msg::AppProgramsThisUser,
        Scope::Machine => Msg::AppProgramsAllUsers,
    })
}

/// What a row of this screen needs to be drawn and opened.
struct List<'a> {
    lang: Lang,
    density: Density,
    figure_width: f32,
    open: &'a Option<Open>,
    toggled: Option<Option<Open>>,
}

impl List<'_> {
    /// A row and, when it is the open one, what it opens to.
    fn row(&mut self, ui: &mut Ui, what: Open, row: Row<'_>, opened: impl FnOnce(&mut Ui, bool)) {
        let is_open = self.open.as_ref() == Some(&what);
        let figure_width = self.figure_width;
        let shown = rows::row(ui, id(&what), self.density, Row { open: is_open, figure_width, ..row });
        if shown.response.clicked() {
            self.toggled = Some((!is_open).then_some(what));
        }
        if is_open {
            rows::details(ui, self.density, &shown, |ui| opened(ui, shown.cut));
        }
    }

    fn program(&mut self, ui: &mut Ui, program: &Program, largest: u64) {
        let (lang, density) = (self.lang, self.density);
        let p = Palette::of(ui);
        let name = shown_path(&program.name);
        let line = shown_path(program.publisher.as_deref().unwrap_or(lang.t(match program.scope {
            Scope::User => Msg::AppProgramsThisUserLine,
            Scope::Machine => Msg::AppProgramsAllUsersLine,
        })));
        let figure = match program.reported_size_bytes {
            Some(bytes) => Figure::size(fmt::bytes(lang, bytes)),
            None => Figure::words(lang.t(Msg::AppProgramsNoSize).into()),
        };
        let row = Row {
            icon: Icon::Programs,
            colour: p.blue,
            name: &name,
            said: &name,
            line: &line,
            figure: Some(figure),
            figure_width: 0.0,
            share: program.reported_size_bytes.map(|b| if largest == 0 { 0.0 } else { (b as f64 / largest as f64) as f32 }),
            open: false,
        };
        self.row(ui, identity(program), row, |ui, cut| {
            if cut {
                rows::para(ui, density, &name, p.text);
                rows::para(ui, density, &line, p.text_2);
            }
            let installed = program.install_date.as_deref().map(|date| lang.fmt(Msg::AppProgramsInstalled, &[("date", date)]));
            let facts: Vec<&str> =
                [program.version.as_deref(), installed.as_deref(), Some(for_whom(lang, program))].into_iter().flatten().collect();
            rows::para(ui, density, &shown_path(&facts.join(" · ")), p.text_2);
            match &program.uninstall_command {
                Some(c) => {
                    rows::value(ui, density, lang.t(Msg::AppProgramsUninstallLabel), &shown_path(c));
                    rows::apart(ui);
                }
                None => {
                    rows::para(ui, density, lang.t(Msg::AppProgramsNoCommand), p.text_2);
                }
            }
            if let Some(c) = &program.quiet_uninstall_command {
                rows::value(ui, density, lang.t(Msg::AppProgramsQuietLabel), &shown_path(c));
                rows::apart(ui);
            }
            if program.uninstall_command.is_some() || program.quiet_uninstall_command.is_some() {
                rows::para(ui, density, lang.t(Msg::AppProgramsCopy), p.text_2);
            }
        });
    }

    /// What could not be read, folded in one row.
    fn errors(&mut self, ui: &mut Ui, report: &Report) {
        let (lang, density) = (self.lang, self.density);
        let p = Palette::of(ui);
        let failed = report.errors.len().max(report.unreadable);
        if failed == 0 {
            return;
        }
        // More errors than unreadable keys: something else failed, such as saving the list.
        let (one, many) = if report.errors.len() > report.unreadable {
            (Msg::AppProgramsNotSavedOne, Msg::AppProgramsNotSaved)
        } else {
            (Msg::AppProgramsFailedOne, Msg::AppProgramsFailed)
        };
        let name = match failed {
            1 => lang.t(one).to_string(),
            n => lang.fmt(many, &[("n", &fmt::count(lang, n as u64))]),
        };
        let unchecked = match report.unreadable {
            0 => None,
            1 => Some(lang.t(Msg::AppProgramsUnreadableOne).to_string()),
            n => Some(lang.fmt(Msg::AppProgramsUnreadable, &[("n", &fmt::count(lang, n as u64))])),
        };
        let line = unchecked.clone().unwrap_or_default();
        let row = Row {
            icon: Icon::Alert,
            colour: p.red,
            name: &name,
            said: &name,
            line: &line,
            figure: None,
            figure_width: 0.0,
            share: None,
            open: false,
        };
        self.row(ui, Open::Errors, row, |ui, _| {
            if let Some(unchecked) = &unchecked {
                rows::para(ui, density, unchecked, p.text_2);
            }
            for e in &report.errors {
                rows::para(ui, density, &lang.fmt(Msg::AppProgramsReadError, &[("error", &shown_path(e))]), p.red);
            }
        });
    }

    fn leftover(&mut self, ui: &mut Ui, left: &Leftover) {
        let (lang, density) = (self.lang, self.density);
        let p = Palette::of(ui);
        let folder = left.folder.trim_end_matches(['\\', '/']);
        let name = shown_path(folder.rsplit(['\\', '/']).next().unwrap_or(folder));
        let line = shown_path(&lang.fmt(Msg::AppProgramsFrom, &[("program", &left.program)]));
        let row = Row {
            icon: Icon::Package,
            colour: p.amber,
            name: &name,
            said: &name,
            line: &line,
            figure: Some(Figure::words(lang.t(Msg::AppNotMeasured).into())),
            figure_width: 0.0,
            share: None,
            open: false,
        };
        self.row(ui, Open::Leftover(left.folder.clone()), row, |ui, cut| {
            if cut {
                rows::para(ui, density, &name, p.text);
                rows::para(ui, density, &line, p.text_2);
            }
            rows::value(ui, density, lang.t(Msg::AppWhereItIs), &shown_path(&left.folder));
            rows::para(ui, density, &shown_path(&left.why(lang)), p.text_2);
            rows::para(ui, density, lang.t(Msg::AppProgramsCandidate), p.text_2);
        });
    }
}

/// How many programs there are, with the total of the sizes that are reported.
fn title(lang: Lang, report: &Report) -> String {
    let n = report.programs.len();
    if n == 0 {
        return lang.t(Msg::AppProgramsNone).to_string();
    }
    let count = fmt::count(lang, n as u64);
    if report.programs.iter().all(|p| p.reported_size_bytes.is_none()) {
        return match n {
            1 => lang.t(Msg::AppProgramsCountOne).to_string(),
            _ => lang.fmt(Msg::AppProgramsCount, &[("n", &count)]),
        };
    }
    let size = fmt::bytes(lang, report.reported_bytes_total());
    match n {
        1 => lang.fmt(Msg::AppProgramsTotalOne, &[("size", &size)]),
        _ => lang.fmt(Msg::AppProgramsTotal, &[("n", &count), ("size", &size)]),
    }
}

/// A line of its own, level with the rows' icons.
fn note(ui: &mut Ui, density: Density, text: &str) {
    let p = Palette::of(ui);
    let margin = egui::Margin { left: rows::PAD as i8, right: rows::PAD as i8, top: 8, bottom: 8 };
    egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        rows::para(ui, density, text, p.text_2);
    });
}

impl Screen {
    /// Installed programs: read-only. Each program's own uninstall command is shown for the person
    /// to copy; the app never runs it. Then the folders an uninstall left behind, as candidates.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let window = ui.ctx().viewport_rect().size();
        let density = Density::of(window.x, window.y);
        let (report, open, reading) = {
            let s = core.shared.lock().unwrap();
            (s.programs.report.clone(), s.programs.open.clone(), s.programs.reading)
        };
        match &report {
            Some(report) if !self.sorted.as_ref().is_some_and(|(of, ..)| Arc::ptr_eq(of, report)) => {
                let (order, sized) = order(&report.programs);
                self.sorted = Some((report.clone(), order, sized));
            }
            None => self.sorted = None,
            _ => {}
        }
        let figures: Vec<Figure> = report
            .iter()
            .flat_map(|r| {
                let sizes = r.programs.iter().map(|p| match p.reported_size_bytes {
                    Some(b) => Figure::size(fmt::bytes(lang, b)),
                    None => Figure::words(lang.t(Msg::AppProgramsNoSize).into()),
                });
                sizes.chain((!r.leftovers.is_empty()).then(|| Figure::words(lang.t(Msg::AppNotMeasured).into())))
            })
            .collect();
        let mut list = List { lang, density, figure_width: rows::figure_width(ui, density, &figures), open: &open, toggled: None };

        let mut read = false;
        let head = |ui: &mut Ui| match &report {
            None => {
                let lead = lang.t(Msg::AppProgramsNotRead);
                rows::finding(ui, density, lang.t(Msg::AppProgramsQuestion), Some(lead), None, None);
                let text = lang.t(if reading { Msg::AppReading } else { Msg::AppReadPrograms });
                read = ui.add_enabled(!reading, Button::new(Kind::Primary, Icon::Programs, text, density)).clicked();
            }
            Some(report) => {
                let sized = report.programs.iter().any(|p| p.reported_size_bytes.is_some());
                let lead = sized.then(|| lang.t(Msg::AppProgramsIntro));
                let text = lang.t(if reading { Msg::AppReading } else { Msg::AppReadAgain });
                let button = Button::new(Kind::Quiet, Icon::Programs, text, density);
                let again = rows::finding(ui, density, &title(lang, report), lead, None, Some((!reading, button)));
                read = again.is_some_and(|r| r.clicked());
            }
        };
        let sorted = &self.sorted;
        let body = |ui: &mut Ui| {
            let Some((report, order, sized)) = sorted else { return };
            let p = Palette::of(ui);
            list.errors(ui, report);
            // The report says when there is a note; the window words it for itself.
            let noted = report.leftovers_note(lang).is_some();
            if noted && report.unreadable == 0 {
                note(ui, density, lang.t(Msg::AppProgramsFirstLook));
            }
            let checked = !noted && report.leftovers_checked;
            let leftovers = checked && !report.leftovers.is_empty();
            if leftovers {
                rows::group(ui, density, (p.amber, false), lang.t(Msg::AppProgramsLeftovers), None);
                for left in &report.leftovers {
                    list.leftover(ui, left);
                }
            }
            let largest = order.first().and_then(|&i| report.programs[i].reported_size_bytes).unwrap_or(0);
            // Apart from the leftovers by a head of their own.
            if leftovers && *sized > 0 {
                rows::group(ui, density, (p.blue, false), lang.t(Msg::AppProgramsInstalledGroup), None);
            } else if *sized > 0 {
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), egui::Stroke::new(1.0, p.border));
            }
            for &i in &order[..*sized] {
                list.program(ui, &report.programs[i], largest);
            }
            if *sized < order.len() {
                let count = fmt::count(lang, (order.len() - sized) as u64);
                let head = lang.fmt(Msg::AppProgramsNoSizeGroup, &[("n", &count)]);
                rows::group(ui, density, (p.text_3, false), &head, None);
                for &i in &order[*sized..] {
                    list.program(ui, &report.programs[i], largest);
                }
            }
            if checked && report.leftovers.is_empty() {
                note(ui, density, lang.t(Msg::AppProgramsNoLeftovers));
            }
        };
        rows::column(ui, density, "programs", None, head, body);
        if let Some(open) = list.toggled {
            core.shared.lock().unwrap().programs.open = open;
            ui.ctx().request_repaint();
        }
        if read {
            core.start_programs();
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
#[path = "programs_tests.rs"]
mod tests;
