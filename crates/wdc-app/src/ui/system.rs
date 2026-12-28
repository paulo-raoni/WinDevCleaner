//! System items: what Windows itself keeps, only shown, in three groups. A kind measured as
//! nothing, whole, has no row: a line under the list says so.

use std::sync::Arc;

use eframe::egui::{self, vec2, Rect, Sense, Stroke, StrokeKind, Ui};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::system::{is_listed, Kind, Status, SystemItem};

use super::kit::widgets::{Button, Kind as ButtonKind};
use super::kit::{motion, Density, Icon, Palette, Text};
use crate::core::notice::shown_path;
use crate::core::AppCore;

#[path = "rows.rs"]
pub(super) mod rows;

use rows::{Figure, Row};

#[derive(Default)]
pub(super) struct Screen {
    /// The items last drawn, kept so that their address names one showing of them.
    shown: Option<Arc<Vec<SystemItem>>>,
}

/// Every kind, in the order of the enum: it breaks ties.
const KINDS: [Kind; 9] = [
    Kind::RecycleBin,
    Kind::PageFile,
    Kind::SwapFile,
    Kind::HibernationFile,
    Kind::ErrorReports,
    Kind::CrashDumps,
    Kind::MemoryDumps,
    Kind::LiveKernelReports,
    Kind::SystemRestore,
];

/// Why something has no figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Admin,
    Unread,
}

/// The items of one kind, as one row.
#[derive(Debug)]
struct Merged {
    kind: Kind,
    /// The sum of the figures there are; none when no item has one.
    bytes: Option<u64>,
    /// Why the figure leaves something out, when it does.
    more: Option<Why>,
    /// Why there is no figure.
    none: Option<Why>,
    /// Each path, with what its item measured and whether that is only a part.
    paths: Vec<(String, Option<u64>, bool)>,
    /// The hibernation file that is not there.
    off: bool,
}

impl Merged {
    /// Measured as nothing, all of it, or not there at all.
    fn nothing(&self) -> bool {
        self.off || (self.bytes == Some(0) && self.more.is_none())
    }
}

#[derive(Debug, Default)]
struct Groups {
    free: Vec<Merged>,
    needs: Vec<Merged>,
    admin: Vec<Merged>,
    /// Measured as nothing, whole: no row.
    nothing: Vec<Merged>,
}

impl Groups {
    fn rows(&self) -> impl Iterator<Item = &Merged> {
        self.free.iter().chain(&self.needs).chain(&self.admin)
    }

    /// Whether something that could be freed has no figure, or one that leaves something out.
    fn missing(&self) -> bool {
        self.short_of(freeable)
    }

    /// The same of what Windows uses, in whatever group it stands.
    fn uses_missing(&self) -> bool {
        self.short_of(used)
    }

    fn short_of(&self, sort: fn(Kind) -> bool) -> bool {
        self.rows().any(|r| sort(r.kind) && (r.more.is_some() || r.none.is_some()))
    }
}

/// Whether what is of this kind can be freed by the person.
fn freeable(kind: Kind) -> bool {
    matches!(kind, Kind::RecycleBin | Kind::ErrorReports | Kind::CrashDumps | Kind::MemoryDumps | Kind::LiveKernelReports)
}

/// Whether what is of this kind is what Windows uses.
fn used(kind: Kind) -> bool {
    matches!(kind, Kind::PageFile | Kind::SwapFile | Kind::HibernationFile)
}

/// The figure of one item: none where it was not measured. A partial one of nothing is none.
fn figure_of(it: &SystemItem) -> Option<u64> {
    match it.status {
        Status::Measured => it.bytes,
        Status::PartialNeedsAdmin => it.bytes.filter(|b| *b > 0),
        // Only the hibernation file is listed while absent: hibernation is off.
        Status::Absent => Some(0),
        Status::NeedsAdmin | Status::Error => None,
    }
}

fn merged(kind: Kind, items: &[&SystemItem]) -> Merged {
    let figures: Vec<u64> = items.iter().filter_map(|it| figure_of(it)).collect();
    let bytes = (!figures.is_empty()).then(|| figures.iter().fold(0u64, |a, b| a.saturating_add(*b)));
    let partial = items.iter().any(|it| it.status == Status::PartialNeedsAdmin);
    let refused = items.iter().any(|it| it.status == Status::NeedsAdmin);
    let without = items.iter().any(|it| figure_of(it).is_none());
    let why = if partial || refused { Why::Admin } else { Why::Unread };
    Merged {
        kind,
        bytes,
        more: (bytes.is_some() && (partial || without)).then_some(why),
        none: bytes.is_none().then_some(why),
        paths: items
            .iter()
            .filter(|it| it.status != Status::Absent)
            .filter_map(|it| it.path.clone().map(|path| (path, figure_of(it), it.status == Status::PartialNeedsAdmin)))
            .collect(),
        off: items.iter().all(|it| it.status == Status::Absent),
    }
}

/// One row per kind, each in its group, largest first and then those without a figure. The
/// paging and the swap file are one row, the paging file's.
fn groups(items: &[SystemItem]) -> Groups {
    let mut groups = Groups::default();
    for kind in KINDS.into_iter().filter(|k| *k != Kind::SwapFile) {
        let is_of = |it: &SystemItem| it.kind == kind || (kind == Kind::PageFile && it.kind == Kind::SwapFile);
        let of_kind: Vec<&SystemItem> = items.iter().filter(|it| is_of(it) && is_listed(it)).collect();
        if of_kind.is_empty() {
            continue;
        }
        let row = merged(kind, &of_kind);
        let refused = row.none == Some(Why::Admin);
        let group = match kind {
            _ if row.nothing() => &mut groups.nothing,
            Kind::SystemRestore => &mut groups.admin,
            _ if refused => &mut groups.admin,
            Kind::PageFile | Kind::SwapFile | Kind::HibernationFile => &mut groups.needs,
            Kind::RecycleBin | Kind::ErrorReports | Kind::CrashDumps | Kind::MemoryDumps | Kind::LiveKernelReports => &mut groups.free,
        };
        group.push(row);
    }
    for group in [&mut groups.free, &mut groups.needs, &mut groups.admin] {
        // Stable, so that ties stay in the order of the enum.
        group.sort_by_key(|row| std::cmp::Reverse(row.bytes.map_or(0, |b| u128::from(b) + 1)));
    }
    groups
}

fn sum(group: &[Merged]) -> u64 {
    group.iter().filter_map(|r| r.bytes).fold(0, u64::saturating_add)
}

/// A size, or with the sign that there is more, which is read as "at least".
fn size_figure(lang: Lang, bytes: u64, more: bool) -> Figure {
    let size = fmt::bytes(lang, bytes);
    if more {
        Figure { said: lang.fmt(Msg::AppAtLeast, &[("size", &size)]), ..Figure::size(format!("{size} +")) }
    } else {
        Figure::size(size)
    }
}

fn row_figure(lang: Lang, row: &Merged) -> Figure {
    match row.bytes {
        Some(bytes) => size_figure(lang, bytes, row.more.is_some()),
        None => Figure::words(lang.t(Msg::AppNotMeasured).into()),
    }
}

/// The sum of a group, only where it adds something: with one figure it is that row's.
fn group_figure(lang: Lang, group: &[Merged], more: bool) -> Option<Figure> {
    (group.iter().filter(|r| r.bytes.is_some()).count() >= 2).then(|| size_figure(lang, sum(group), more))
}

/// A size in a sentence, "at least" where something is left out.
fn said_size(lang: Lang, bytes: u64, more: bool) -> String {
    let size = fmt::bytes(lang, bytes);
    if more {
        lang.fmt(Msg::AppAtLeast, &[("size", &size)])
    } else {
        size
    }
}

fn name(kind: Kind) -> Msg {
    match kind {
        Kind::RecycleBin => Msg::AppItemRecycleBin,
        Kind::PageFile | Kind::SwapFile => Msg::AppItemVirtualMemory,
        Kind::HibernationFile => Msg::AppItemHibernation,
        Kind::ErrorReports => Msg::AppItemErrorReports,
        Kind::CrashDumps => Msg::AppItemCrashDumps,
        Kind::MemoryDumps => Msg::AppItemMemoryDumps,
        Kind::LiveKernelReports => Msg::AppItemKernelReports,
        Kind::SystemRestore => Msg::AppItemRestorePoints,
    }
}

fn line(kind: Kind) -> Msg {
    match kind {
        Kind::RecycleBin => Msg::AppLineRecycleBin,
        Kind::PageFile | Kind::SwapFile => Msg::AppLineVirtualMemory,
        Kind::HibernationFile => Msg::AppLineHibernation,
        Kind::ErrorReports => Msg::AppLineErrorReports,
        Kind::CrashDumps => Msg::AppLineCrashDumps,
        Kind::MemoryDumps => Msg::AppLineMemoryDumps,
        Kind::LiveKernelReports => Msg::AppLineKernelReports,
        Kind::SystemRestore => Msg::AppLineRestorePoints,
    }
}

fn icon(kind: Kind) -> Icon {
    match kind {
        Kind::RecycleBin => Icon::Trash,
        Kind::ErrorReports | Kind::LiveKernelReports => Icon::Warning,
        Kind::CrashDumps => Icon::Bug,
        Kind::MemoryDumps => Icon::Alert,
        Kind::PageFile | Kind::SwapFile => Icon::Memory,
        Kind::HibernationFile => Icon::Moon,
        Kind::SystemRestore => Icon::Undo,
    }
}

/// How the person can deal with it, in Windows. Nothing here runs anything: a command is a text
/// to select and copy. Where the figure lacks an administrator, the sentence that says so is the
/// one that says who can do it.
fn how(ui: &mut Ui, lang: Lang, density: Density, row: &Merged) {
    let p = Palette::of(ui);
    let admin = |why: Option<Why>| why == Some(Why::Admin);
    let note = |ui: &mut Ui, msg: Msg| {
        rows::para(ui, density, Text::Line, lang.t(msg), p.text_2);
    };
    let steps = |ui: &mut Ui, msgs: &[Msg]| {
        let texts: Vec<&str> = msgs.iter().map(|m| lang.t(*m)).collect();
        rows::steps(ui, density, &texts);
        rows::apart(ui);
    };
    let command = |ui: &mut Ui, command: &str, does: Option<Msg>| {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            rows::mono(ui, density, command);
            if let Some(does) = does {
                note(ui, does);
            }
        });
        rows::apart(ui);
    };
    match row.kind {
        Kind::RecycleBin => steps(ui, &[Msg::AppHowRecycleBin1, Msg::AppHowRecycleBin2, Msg::AppHowRecycleBin3]),
        Kind::ErrorReports => steps(ui, &[Msg::AppHowReports1, Msg::AppHowReports2, Msg::AppHowReports3]),
        Kind::CrashDumps => steps(ui, &[Msg::AppHowCrash1, Msg::AppHowCrash2]),
        Kind::MemoryDumps | Kind::LiveKernelReports => {
            let last = if row.kind == Kind::MemoryDumps { Msg::AppHowDumps } else { Msg::AppHowKernel };
            steps(ui, &[Msg::AppHowCleanup, last]);
            if !admin(row.none) && !admin(row.more) {
                note(ui, Msg::AppHowCleanupAdmin);
            }
        }
        Kind::PageFile | Kind::SwapFile => note(ui, Msg::AppHowVirtualMemory),
        Kind::HibernationFile => {
            note(ui, if admin(row.none) { Msg::AppHowHibernationNeverRuns } else { Msg::AppHowHibernation });
            command(ui, "powercfg /h /type reduced", Some(Msg::AppHowHibernationReduced));
            command(ui, "powercfg /h off", Some(Msg::AppHowHibernationOff));
            command(ui, "powercfg /h on", Some(Msg::AppHowHibernationOn));
        }
        Kind::SystemRestore => {
            steps(ui, &[Msg::AppHowRestore1, Msg::AppHowRestore2]);
            if admin(row.none) {
                note(ui, Msg::AppWhyAdminRestore);
            }
            command(ui, "vssadmin list shadowstorage", (!admin(row.none)).then_some(Msg::AppHowRestoreSize));
        }
    }
}

/// Why a figure is missing or partial, where `how` has not said it.
fn why(row: &Merged) -> Option<Msg> {
    let cleanup = matches!(row.kind, Kind::MemoryDumps | Kind::LiveKernelReports);
    match (row.none, row.more) {
        (Some(Why::Admin), _) => match row.kind {
            Kind::SystemRestore => None,
            Kind::HibernationFile => Some(Msg::AppWhyAdminHibernation),
            _ if cleanup => Some(Msg::AppWhyAdminCleanup),
            _ => Some(Msg::AppWhyAdmin),
        },
        (Some(Why::Unread), _) => Some(Msg::AppWhyUnread),
        (None, Some(Why::Admin)) if cleanup => Some(Msg::AppMoreAdminCleanup),
        (None, Some(Why::Admin)) => Some(Msg::AppMoreAdmin),
        (None, Some(Why::Unread)) => Some(Msg::AppMoreUnread),
        (None, None) => None,
    }
}

/// What a row opens to: how, why a figure is missing or partial, and where it is.
fn opened(ui: &mut Ui, lang: Lang, density: Density, row: &Merged, cut: bool) {
    let p = Palette::of(ui);
    if cut {
        rows::para(ui, density, Text::Line, lang.t(name(row.kind)), p.text);
        rows::para(ui, density, Text::Line, lang.t(line(row.kind)), p.text_2);
    }
    how(ui, lang, density, row);
    if let Some(why) = why(row) {
        rows::para(ui, density, Text::Line, lang.t(why), p.text_2);
    }
    // There can be one paging file on each drive: each says its size.
    let sized = row.paths.len() > 1 || row.kind == Kind::PageFile;
    for (path, bytes, partial) in &row.paths {
        if !sized {
            rows::mono(ui, density, &shown_path(path));
            continue;
        }
        let size = match bytes {
            Some(b) => said_size(lang, *b, *partial),
            None => lang.t(Msg::AppNotMeasured).into(),
        };
        rows::sized_path(ui, density, &shown_path(path), &size);
    }
}

/// The line under the list: the kinds that hold nothing, and that hibernation is off.
fn nothing_line(lang: Lang, nothing: &[Merged]) -> Option<String> {
    let names: Vec<&str> = nothing.iter().filter(|r| !r.off).map(|r| lang.t(name(r.kind))).collect();
    let empty = (!names.is_empty()).then(|| lang.fmt(Msg::AppSystemEmpty, &[("names", &names.join(", "))]));
    let off = nothing.iter().any(|r| r.off).then(|| lang.t(Msg::AppSystemHibernationOff).to_string());
    let said: Vec<String> = empty.into_iter().chain(off).collect();
    (!said.is_empty()).then(|| said.join(" "))
}

/// One bar with the two measured parts: what can be freed, then what Windows uses. With only one
/// it would say nothing, so it is not drawn.
fn bar(ui: &mut Ui, lang: Lang, density: Density, (free, needs): (u64, u64), (free_said, needs_said): (&str, &str), grown: f32) {
    if free == 0 || needs == 0 {
        return;
    }
    let p = Palette::of(ui);
    let width = ui.available_width();
    let height = density.pick(16.0, 12.0, 10.0);
    let (whole, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let said = lang.fmt(Msg::AppSystemBar, &[("free", free_said), ("needs", needs_said)]);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, &said));
    ui.add_space(density.pick(4.0, 2.0, 0.0));
    let gap = 3.0;
    // It grows from the left as it comes in.
    let room = (width - gap) * grown;
    if room < 10.0 {
        return;
    }
    let share = (free as f64 / (free as f64 + needs as f64)) as f32;
    // Each part is wide enough to be seen.
    let first = (room * share).clamp(5.0, room - 5.0);
    let left = whole.left();
    let part = Rect::from_min_size(egui::pos2(left, whole.top()), vec2(first, height));
    ui.painter().rect_filled(part, 4.0, p.teal);
    let part = Rect::from_min_size(egui::pos2(left + first + gap, whole.top()), vec2(room - first, height));
    if p.high_contrast {
        ui.painter().rect_stroke(part, 4.0, Stroke::new(1.5, p.segments[0]), StrokeKind::Inside);
    } else {
        ui.painter().rect_filled(part, 4.0, p.segments[0]);
    }
}

impl Screen {
    pub(in crate::ui) const OWNS_TITLE: bool = true;

    /// System items: always report-only, each saying how to deal with it in Windows.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let window = ui.ctx().viewport_rect().size();
        let density = Density::of(window.x, window.y);
        let p = Palette::of(ui);
        let (items, open, reading) = {
            let s = core.shared.lock().unwrap();
            (s.system.items.clone(), s.system.open, s.system.reading)
        };
        let allowed = core.platform.read().motion();
        self.shown = items.clone();
        let clock = items.as_ref().map(|items| egui::Id::unique(("system-enter", Arc::as_ptr(items) as usize)));
        let groups = items.as_ref().map(|items| groups(items));

        let mut read = false;
        let mut toggled = None;
        let head = |ui: &mut Ui| match &groups {
            None => {
                let lead = lang.t(Msg::AppSystemNeverChanges);
                rows::finding(ui, density, lang.t(Msg::AppSystemQuestion), Some(lead), None, None);
                let text = lang.t(if reading { Msg::AppReading } else { Msg::AppReadSystem });
                let button = Button { large: true, ..Button::new(ButtonKind::Primary, Icon::Disk, text, density) };
                read = ui.add_enabled(!reading, button).clicked();
            }
            Some(groups) => {
                let (free, needs) = (sum(&groups.free), sum(&groups.needs));
                let free_said = said_size(lang, free, groups.missing());
                // In the title the size never breaks between its number and its unit.
                let size = fmt::bytes(lang, free).replace(' ', "\u{a0}");
                let titled = if groups.missing() { lang.fmt(Msg::AppAtLeast, &[("size", &size)]) } else { size };
                let title = match (free, groups.missing()) {
                    (0, false) => lang.t(Msg::AppSystemNothingAtAll).to_string(),
                    (0, true) => lang.t(Msg::AppSystemNothingTitle).to_string(),
                    _ => lang.fmt(Msg::AppSystemCanFreeTitle, &[("size", &titled)]),
                };
                let lead = groups.rows().next().map(|_| lang.t(Msg::AppSystemLead));
                let text = lang.t(if reading { Msg::AppReading } else { Msg::AppReadAgain });
                let button = Button { large: true, ..Button::new(ButtonKind::Quiet, Icon::Refresh, text, density) };
                let again = rows::finding(ui, density, &title, lead, None, Some((!reading, button)));
                read = again.is_some_and(|r| r.clicked());
                let needs_said = said_size(lang, needs, groups.uses_missing());
                let grown = clock.map_or(1.0, |c| motion::progress(ui, c.with("grow"), allowed, motion::GROW));
                bar(ui, lang, density, (free, needs), (&free_said, &needs_said), grown);
            }
        };
        let list = |ui: &mut Ui, rows_list: &mut rows::List| {
            let Some(groups) = &groups else { return };
            for (rows_of, colour, ink, outline, title, figure) in [
                (&groups.free, p.teal, p.teal, false, Msg::AppSystemCanBeFreed, None),
                (&groups.needs, p.segments[0], p.blue, true, Msg::AppSystemWindowsUses, group_figure(lang, &groups.needs, groups.uses_missing())),
                (&groups.admin, p.text_3, p.text_3, false, Msg::AppSystemAdminOnly, None),
            ] {
                if rows_of.is_empty() {
                    continue;
                }
                rows::group(ui, density, (colour, outline), lang.t(title), figure.as_ref());
                for row in rows_of {
                    let is_open = open == Some(row.kind);
                    let title = lang.t(name(row.kind));
                    let shown = rows::row(
                        ui,
                        rows_list,
                        egui::Id::unique(("system-row", row.kind as u32)),
                        density,
                        Row {
                            icon: icon(row.kind),
                            colour: ink,
                            name: title,
                            said: title,
                            line: lang.t(line(row.kind)),
                            status: None,
                            figure: Some(row_figure(lang, row)),
                            share: None,
                            open: is_open,
                        },
                    );
                    if shown.toggled {
                        toggled = Some((!is_open).then_some(row.kind));
                    }
                    if is_open {
                        rows::details(ui, density, &shown, |ui| opened(ui, lang, density, row, shown.cut));
                    }
                }
            }
            if let Some(said) = nothing_line(lang, &groups.nothing) {
                ui.add_space(density.pick(14.0, 8.0, 4.0));
                rows::para(ui, density, Text::Line, &said, p.text_2);
                ui.add_space(density.pick(8.0, 4.0, 2.0));
            }
        };
        rows::column(ui, density, "system", None, clock.map(|c| (c, allowed)), head, list);
        if let Some(open) = toggled {
            core.shared.lock().unwrap().system.open = open;
            ui.ctx().request_repaint();
        }
        if read {
            core.start_system_items();
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
#[path = "system_tests.rs"]
mod tests;
