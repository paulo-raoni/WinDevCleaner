//! Installed programs, largest first, and what each uninstalled one may have left behind.

use std::sync::Arc;

use eframe::egui::{self, Ui};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::programs::{Leftover, Program, Report, Scope};

use super::kit::widgets::{Button, Kind};
use super::kit::{motion, Density, Icon, Palette, Text};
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
        Open::Program(scope, view, key) => (0, *scope as u32, *view as u32, key.as_str(), None),
        Open::Leftover(program, publisher) => (1, 0, 0, program.as_str(), publisher.as_deref()),
        Open::Errors => (2, 0, 0, "", None),
    })
}

/// The egui id of the row of the user's program with this key.
#[cfg(test)]
pub(super) fn row_id_of(key: &str) -> egui::Id {
    id(&Open::Program(Scope::User, wdc_core::programs::View::X64, key.into()))
}

fn for_whom(lang: Lang, program: &Program) -> &'static str {
    lang.t(match program.scope {
        Scope::User => Msg::AppProgramsThisUser,
        Scope::Machine => Msg::AppProgramsAllUsers,
    })
}

const MONTHS: [Msg; 12] = [
    Msg::AppMonthJan,
    Msg::AppMonthFeb,
    Msg::AppMonthMar,
    Msg::AppMonthApr,
    Msg::AppMonthMay,
    Msg::AppMonthJun,
    Msg::AppMonthJul,
    Msg::AppMonthAug,
    Msg::AppMonthSep,
    Msg::AppMonthOct,
    Msg::AppMonthNov,
    Msg::AppMonthDec,
];

/// The date of `raw`, `YYYY-MM-DD` as the engine gives it, in words; anything else as it came.
fn date(lang: Lang, raw: &str) -> String {
    let number = |part: &str, len: usize| {
        (part.len() == len && part.bytes().all(|b| b.is_ascii_digit())).then(|| part.parse::<u32>().ok()).flatten()
    };
    let parts: Vec<&str> = raw.split('-').collect();
    let read = match parts[..] {
        [year, month, day] => number(year, 4).zip(number(month, 2)).zip(number(day, 2)).map(|((y, m), d)| (year, y, m, d)),
        _ => None,
    };
    let valid = read.filter(|&(_, y, m, d)| {
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let days = match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => 28 + u32::from(leap),
            _ => 0,
        };
        d >= 1 && d <= days
    });
    let Some((year, _, month, day)) = valid else { return raw.to_string() };
    let msg = if day == 1 { Msg::AppDateFirst } else { Msg::AppDate };
    let month = lang.t(MONTHS[month as usize - 1]);
    lang.fmt(msg, &[("month", month), ("day", &day.to_string()), ("year", year)])
}

/// The leftover folders of each uninstalled program, in the order they come.
fn by_program(leftovers: &[Leftover]) -> Vec<Vec<&Leftover>> {
    let mut groups: Vec<Vec<&Leftover>> = Vec::new();
    for left in leftovers {
        match groups.iter_mut().find(|g| g[0].program == left.program && g[0].publisher == left.publisher) {
            Some(group) => group.push(left),
            None => groups.push(vec![left]),
        }
    }
    groups
}

/// What a row of this screen needs to be drawn and opened.
struct Drawing<'a> {
    lang: Lang,
    density: Density,
    open: &'a Option<Open>,
    toggled: Option<Option<Open>>,
}

impl Drawing<'_> {
    /// A row and, when it is the open one, what it opens to.
    fn row(&mut self, ui: &mut Ui, list: &mut rows::List, what: Open, row: Row<'_>, opened: impl FnOnce(&mut Ui, bool)) {
        let is_open = self.open.as_ref() == Some(&what);
        let shown = rows::row(ui, list, id(&what), self.density, Row { open: is_open, ..row });
        if shown.toggled {
            self.toggled = Some((!is_open).then_some(what));
        }
        if is_open {
            rows::details(ui, self.density, &shown, |ui| opened(ui, shown.cut));
        }
    }

    fn program(&mut self, ui: &mut Ui, list: &mut rows::List, program: &Program, share: Option<(f32, f32)>) {
        let (lang, density) = (self.lang, self.density);
        let p = Palette::of(ui);
        let name = shown_path(&program.name);
        let line = program.publisher.as_deref().map(shown_path).unwrap_or_default();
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
            status: None,
            figure: Some(figure),
            share: program.reported_size_bytes.and(share),
            open: false,
        };
        self.row(ui, list, identity(program), row, |ui, cut| {
            if cut {
                rows::para(ui, density, Text::Line, &name, p.text);
                if !line.is_empty() {
                    rows::para(ui, density, Text::Line, &line, p.text_2);
                }
            }
            let installed = program.install_date.as_deref().map(|d| lang.fmt(Msg::AppProgramsInstalled, &[("date", &date(lang, d))]));
            let facts: Vec<&str> =
                [program.version.as_deref(), installed.as_deref(), Some(for_whom(lang, program))].into_iter().flatten().collect();
            rows::para(ui, density, Text::Line, &shown_path(&facts.join(" · ")), p.text_2);
            let commands = [
                (&program.uninstall_command, Msg::AppProgramsUninstallLabel),
                (&program.quiet_uninstall_command, Msg::AppProgramsQuietLabel),
            ];
            if program.uninstall_command.is_none() {
                rows::para(ui, density, Text::Line, lang.t(Msg::AppProgramsNoCommand), p.text_2);
            }
            for (command, label) in commands {
                let Some(command) = command else { continue };
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    rows::para(ui, density, Text::Line, lang.t(label), p.text_2);
                    rows::mono(ui, density, &shown_path(command));
                });
            }
            if commands.iter().any(|(c, _)| c.is_some()) {
                rows::apart(ui);
                rows::para(ui, density, Text::Line, lang.t(Msg::AppProgramsCopy), p.text_2);
            }
        });
    }

    /// What could not be read, folded in one row.
    fn errors(&mut self, ui: &mut Ui, list: &mut rows::List, report: &Report) {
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
        let line = if report.unreadable > 0 { lang.t(Msg::AppProgramsUnreadableOne) } else { "" };
        let row = Row {
            icon: Icon::Alert,
            colour: p.red,
            name: &name,
            said: &name,
            line,
            status: None,
            figure: None,
            share: None,
            open: false,
        };
        self.row(ui, list, Open::Errors, row, |ui, cut| {
            if cut {
                rows::para(ui, density, Text::Line, &name, p.text);
                if !line.is_empty() {
                    rows::para(ui, density, Text::Line, line, p.text_2);
                }
            }
            for e in &report.errors {
                rows::para(ui, density, Text::Line, &lang.fmt(Msg::AppProgramsReadError, &[("error", &shown_path(e))]), p.red);
            }
        });
    }

    /// The folders one uninstalled program may have left.
    fn leftover(&mut self, ui: &mut Ui, list: &mut rows::List, folders: &[&Leftover]) {
        let (lang, density) = (self.lang, self.density);
        let p = Palette::of(ui);
        let first = folders[0];
        let name = shown_path(&first.program);
        let line = match folders.len() {
            1 => lang.t(Msg::AppProgramsLeftoverOne).to_string(),
            n => lang.fmt(Msg::AppProgramsLeftoverMany, &[("n", &fmt::count(lang, n as u64))]),
        };
        let row = Row {
            icon: Icon::Package,
            colour: p.amber,
            name: &name,
            said: &name,
            line: &line,
            status: None,
            figure: Some(Figure::words(lang.t(Msg::AppNotMeasured).into())),
            share: None,
            open: false,
        };
        let what = Open::Leftover(first.program.clone(), first.publisher.clone());
        self.row(ui, list, what, row, |ui, cut| {
            if cut {
                rows::para(ui, density, Text::Line, &name, p.text);
                rows::para(ui, density, Text::Line, &line, p.text_2);
            }
            let mut reasons: Vec<String> = Vec::new();
            for left in folders {
                let why = left.why(lang);
                if !reasons.contains(&why) {
                    reasons.push(why);
                }
            }
            for why in &reasons {
                rows::para(ui, density, Text::Line, &shown_path(why), p.text_2);
                for left in folders.iter().filter(|l| l.why(lang) == *why) {
                    rows::mono(ui, density, &shown_path(&left.folder));
                }
            }
            rows::apart(ui);
            rows::para(ui, density, Text::Line, lang.t(Msg::AppProgramsCandidate), p.text_2);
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
    // The size never breaks between its number and its unit.
    let size = fmt::bytes(lang, report.reported_bytes_total()).replace(' ', "\u{a0}");
    match n {
        1 => lang.fmt(Msg::AppProgramsTotalOne, &[("size", &size)]),
        _ => lang.fmt(Msg::AppProgramsTotal, &[("n", &count), ("size", &size)]),
    }
}

/// A line of its own, apart from the rows.
fn note(ui: &mut Ui, density: Density, text: &str) {
    let p = Palette::of(ui);
    ui.add_space(density.pick(10.0, 6.0, 3.0));
    rows::para(ui, density, Text::Line, text, p.text_2);
    ui.add_space(density.pick(10.0, 6.0, 3.0));
}

impl Screen {
    pub(in crate::ui) const OWNS_TITLE: bool = true;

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
        let allowed = core.platform.read().motion();
        let clock = report.as_ref().map(|r| egui::Id::unique(("programs-enter", Arc::as_ptr(r) as usize)));
        let mut list = Drawing { lang, density, open: &open, toggled: None };

        let mut read = false;
        let head = |ui: &mut Ui| match &report {
            None => {
                let lead = lang.t(Msg::AppProgramsNotRead);
                rows::finding(ui, density, lang.t(Msg::AppProgramsQuestion), Some(lead), None, None);
                let text = lang.t(if reading { Msg::AppReading } else { Msg::AppReadPrograms });
                let button = Button { large: true, ..Button::new(Kind::Primary, Icon::Programs, text, density) };
                read = ui.add_enabled(!reading, button).clicked();
            }
            Some(report) => {
                let sized = report.programs.iter().any(|p| p.reported_size_bytes.is_some());
                let lead = sized.then(|| lang.t(Msg::AppProgramsIntro));
                let text = lang.t(if reading { Msg::AppReading } else { Msg::AppReadAgain });
                let button = Button { large: true, ..Button::new(Kind::Quiet, Icon::Refresh, text, density) };
                let again = rows::finding(ui, density, &title(lang, report), lead, None, Some((!reading, button)));
                read = again.is_some_and(|r| r.clicked());
            }
        };
        let sorted = &self.sorted;
        let body = |ui: &mut Ui, rows_list: &mut rows::List| {
            let Some((report, order, sized)) = sorted else { return };
            let p = Palette::of(ui);
            let grown = clock.map_or(1.0, |c| motion::progress(ui, c.with("grow"), allowed, motion::GROW));
            list.errors(ui, rows_list, report);
            // The report says when there is a note; the window words it for itself.
            let noted = report.leftovers_note(lang).is_some();
            if noted && report.unreadable == 0 {
                note(ui, density, lang.t(Msg::AppProgramsFirstLook));
            }
            let checked = !noted && report.leftovers_checked;
            let leftovers = checked && !report.leftovers.is_empty();
            if leftovers {
                rows::group(ui, density, (p.amber, false), lang.t(Msg::AppProgramsLeftovers), None);
                for folders in by_program(&report.leftovers) {
                    list.leftover(ui, rows_list, &folders);
                }
                // Apart from the leftovers by a head of their own.
                if !report.programs.is_empty() {
                    rows::group(ui, density, (p.blue, false), lang.t(Msg::AppProgramsInstalledGroup), None);
                }
            }
            let largest = order.first().and_then(|&i| report.programs[i].reported_size_bytes).unwrap_or(0);
            let figures: Vec<Figure> = report
                .programs
                .iter()
                .map(|p| match p.reported_size_bytes {
                    Some(b) => Figure::size(fmt::bytes(lang, b)),
                    None => Figure::words(lang.t(Msg::AppProgramsNoSize).into()),
                })
                .collect();
            let widest = if *sized > 0 { rows::figure_width(ui, density, &figures) } else { 0.0 };
            for &i in order {
                let program = &report.programs[i];
                let share = program.reported_size_bytes.map(|b| if largest == 0 { 0.0 } else { (b as f64 / largest as f64) as f32 });
                list.program(ui, rows_list, program, share.map(|part| (part * grown, widest)));
            }
            if checked && report.leftovers.is_empty() {
                note(ui, density, lang.t(Msg::AppProgramsNoLeftovers));
            }
        };
        rows::column(ui, density, "programs", None, clock.map(|c| (c, allowed)), head, body);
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
