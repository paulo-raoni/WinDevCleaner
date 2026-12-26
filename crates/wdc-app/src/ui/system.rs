//! System items: what Windows itself keeps, only shown, in three groups.

use std::sync::Arc;

use eframe::egui::{self, vec2, Rect, Sense, Stroke, StrokeKind, Ui};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::system::{is_listed, Kind, Status, SystemItem};

use super::kit::widgets::{Button, Kind as ButtonKind};
use super::kit::{Density, Icon, Palette};
use crate::core::notice::shown_path;
use crate::core::AppCore;

#[path = "rows.rs"]
pub(super) mod rows;

use rows::{Figure, Row};

#[derive(Default)]
pub(super) struct Screen {}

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

#[derive(Debug, Default)]
struct Groups {
    free: Vec<Merged>,
    needs: Vec<Merged>,
    admin: Vec<Merged>,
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

/// One row per kind, each in its group, largest first and then those without a figure.
fn groups(items: &[SystemItem]) -> Groups {
    let mut groups = Groups::default();
    for kind in KINDS {
        let of_kind: Vec<&SystemItem> = items.iter().filter(|it| it.kind == kind && is_listed(it)).collect();
        if of_kind.is_empty() {
            continue;
        }
        let row = merged(kind, &of_kind);
        let refused = row.none == Some(Why::Admin);
        let group = match kind {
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

fn group_figure(lang: Lang, group: &[Merged]) -> Option<Figure> {
    group.iter().any(|r| r.bytes.is_some()).then(|| size_figure(lang, sum(group), group.iter().any(|r| r.more.is_some())))
}

fn name(kind: Kind) -> Msg {
    match kind {
        Kind::RecycleBin => Msg::AppItemRecycleBin,
        Kind::PageFile => Msg::AppItemPageFile,
        Kind::SwapFile => Msg::AppItemSwapFile,
        Kind::HibernationFile => Msg::AppItemHibernation,
        Kind::ErrorReports => Msg::AppItemErrorReports,
        Kind::CrashDumps => Msg::AppItemCrashDumps,
        Kind::MemoryDumps => Msg::AppItemMemoryDumps,
        Kind::LiveKernelReports => Msg::AppItemKernelReports,
        Kind::SystemRestore => Msg::AppItemRestorePoints,
    }
}

fn line(row: &Merged) -> Msg {
    match row.kind {
        Kind::RecycleBin => Msg::AppLineRecycleBin,
        Kind::PageFile => Msg::AppLinePageFile,
        Kind::SwapFile => Msg::AppLineSwapFile,
        Kind::HibernationFile if row.off => Msg::AppLineHibernationOff,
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
        Kind::CrashDumps | Kind::MemoryDumps => Icon::Alert,
        Kind::PageFile | Kind::SwapFile => Icon::Disk,
        Kind::HibernationFile => Icon::Moon,
        Kind::SystemRestore => Icon::Undo,
    }
}

/// How the person can deal with it, in Windows. Nothing here runs anything: a command is a text
/// to select and copy.
fn how(ui: &mut Ui, lang: Lang, density: Density, row: &Merged) {
    let p = Palette::of(ui);
    let note = |ui: &mut Ui, msg: Msg| {
        rows::para(ui, density, lang.t(msg), p.text_2);
    };
    let steps = |ui: &mut Ui, msgs: &[Msg]| {
        let texts: Vec<&str> = msgs.iter().map(|m| lang.t(*m)).collect();
        rows::steps(ui, density, &texts);
        rows::apart(ui);
    };
    let command = |ui: &mut Ui, command: &str, does: Msg| {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            rows::mono(ui, density, command);
            note(ui, does);
        });
        rows::apart(ui);
    };
    // Measured as nothing, all of it.
    if row.off || (row.bytes == Some(0) && row.more.is_none()) {
        note(ui, Msg::AppNothingToDo);
        return;
    }
    match row.kind {
        Kind::RecycleBin => steps(ui, &[Msg::AppHowRecycleBin1, Msg::AppHowRecycleBin2, Msg::AppHowRecycleBin3]),
        Kind::ErrorReports => steps(ui, &[Msg::AppHowReports1, Msg::AppHowReports2, Msg::AppHowReports3]),
        Kind::CrashDumps => {
            note(ui, Msg::AppHowCrashKeep);
            steps(ui, &[Msg::AppHowCrash1, Msg::AppHowCrash2]);
        }
        Kind::MemoryDumps => steps(ui, &[Msg::AppHowCleanup, Msg::AppHowDumps]),
        Kind::LiveKernelReports => steps(ui, &[Msg::AppHowCleanup, Msg::AppHowKernel]),
        Kind::PageFile => note(ui, Msg::AppHowPageFile),
        Kind::SwapFile => note(ui, Msg::AppHowSwapFile),
        Kind::HibernationFile => {
            note(ui, Msg::AppHowHibernation);
            command(ui, "powercfg /h /type reduced", Msg::AppHowHibernationReduced);
            command(ui, "powercfg /h off", Msg::AppHowHibernationOff);
            command(ui, "powercfg /h on", Msg::AppHowHibernationOn);
        }
        Kind::SystemRestore => {
            steps(ui, &[Msg::AppHowRestore1, Msg::AppHowRestore2]);
            command(ui, "vssadmin list shadowstorage", Msg::AppHowRestoreSize);
        }
    }
}

/// What a row opens to: how, why a figure is missing or partial, and where it is.
fn opened(ui: &mut Ui, lang: Lang, density: Density, row: &Merged, cut: bool) {
    let p = Palette::of(ui);
    if cut {
        rows::para(ui, density, lang.t(name(row.kind)), p.text);
        rows::para(ui, density, lang.t(line(row)), p.text_2);
    }
    how(ui, lang, density, row);
    let why = match (row.none, row.more) {
        (Some(Why::Admin), _) => Some(Msg::AppWhyAdmin),
        (Some(Why::Unread), _) => Some(Msg::AppWhyUnread),
        (None, Some(Why::Admin)) => Some(Msg::AppMoreAdmin),
        (None, Some(Why::Unread)) => Some(Msg::AppMoreUnread),
        (None, None) => None,
    };
    if let Some(why) = why {
        rows::para(ui, density, lang.t(why), p.text_2);
    }
    for (path, bytes, partial) in &row.paths {
        rows::value(ui, density, lang.t(Msg::AppWhereItIs), &shown_path(path));
        if row.paths.len() > 1 {
            let size = match bytes {
                Some(b) if *partial => lang.fmt(Msg::AppAtLeast, &[("size", &fmt::bytes(lang, *b))]),
                Some(b) => fmt::bytes(lang, *b),
                None => lang.t(Msg::AppNotMeasured).into(),
            };
            rows::para(ui, density, &size, p.text_2);
        }
    }
}

/// One bar with the two measured parts: what can be freed, then what Windows needs.
fn bar(ui: &mut Ui, lang: Lang, density: Density, free: u64, needs: u64) {
    if free == 0 && needs == 0 {
        return;
    }
    let p = Palette::of(ui);
    let width = ui.available_width();
    let height = density.pick(16.0, 12.0, 10.0);
    let (whole, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let said = lang.fmt(Msg::AppSystemBar, &[("free", &fmt::bytes(lang, free)), ("needs", &fmt::bytes(lang, needs))]);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, &said));
    let gap = if free > 0 && needs > 0 { 3.0 } else { 0.0 };
    let room = width - gap;
    let share = (free as f64 / (free as f64 + needs as f64)) as f32;
    // Each part that is there is wide enough to be seen.
    let first = match (free, needs) {
        (0, _) => 0.0,
        (_, 0) => room,
        _ => (room * share).clamp(5.0, room - 5.0),
    };
    let left = whole.left();
    if free > 0 {
        let part = Rect::from_min_size(egui::pos2(left, whole.top()), vec2(first, height));
        ui.painter().rect_filled(part, 4.0, p.teal);
    }
    if needs > 0 {
        let part = Rect::from_min_size(egui::pos2(left + first + gap, whole.top()), vec2(room - first, height));
        if p.high_contrast {
            ui.painter().rect_stroke(part, 4.0, Stroke::new(1.5, p.segments[0]), StrokeKind::Inside);
        } else {
            ui.painter().rect_filled(part, 4.0, p.segments[0]);
        }
    }
    ui.add_space(density.pick(4.0, 2.0, 0.0));
}

impl Screen {
    /// System items: always report-only, each saying how to deal with it in Windows.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let window = ui.ctx().viewport_rect().size();
        let density = Density::of(window.x, window.y);
        let p = Palette::of(ui);
        let (items, open, reading) = {
            let s = core.shared.lock().unwrap();
            (s.system.items.clone(), s.system.open, s.system.reading)
        };
        let groups = items.as_ref().map(|items| groups(items));
        let all = |g: &Groups| [&g.free, &g.needs, &g.admin].into_iter().flatten().map(|r| row_figure(lang, r)).collect::<Vec<_>>();
        let figure_width = rows::figure_width(ui, density, &groups.as_ref().map(all).unwrap_or_default());

        let mut read = false;
        let mut toggled = None;
        let head = |ui: &mut Ui| match &groups {
            None => {
                let lead = lang.t(Msg::AppSystemNeverChanges);
                rows::finding(ui, density, lang.t(Msg::AppSystemQuestion), Some(lead), None, None);
                let text = lang.t(if reading { Msg::AppReading } else { Msg::AppReadSystem });
                read = ui.add_enabled(!reading, Button::new(ButtonKind::Primary, Icon::Disk, text, density)).clicked();
            }
            Some(groups) => {
                let free = sum(&groups.free);
                let title = if free == 0 {
                    lang.t(Msg::AppSystemNothingTitle).to_string()
                } else {
                    lang.fmt(Msg::AppSystemCanFreeTitle, &[("size", &fmt::bytes(lang, free))])
                };
                let text = lang.t(if reading { Msg::AppReading } else { Msg::AppReadAgain });
                let button = Button::new(ButtonKind::Quiet, Icon::Disk, text, density);
                let again = rows::finding(ui, density, &title, Some(lang.t(Msg::AppSystemLead)), None, Some((!reading, button)));
                read = again.is_some_and(|r| r.clicked());
                bar(ui, lang, density, free, sum(&groups.needs));
            }
        };
        let list = |ui: &mut Ui| {
            let Some(groups) = &groups else { return };
            for (rows_of, colour, ink, outline, title, figure) in [
                (&groups.free, p.teal, p.teal, false, Msg::AppSystemCanBeFreed, group_figure(lang, &groups.free)),
                (&groups.needs, p.segments[0], p.blue, true, Msg::AppSystemWindowsNeeds, group_figure(lang, &groups.needs)),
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
                        egui::Id::unique(("system-row", row.kind as u32)),
                        density,
                        Row {
                            icon: icon(row.kind),
                            colour: ink,
                            name: title,
                            said: title,
                            line: lang.t(line(row)),
                            figure: Some(row_figure(lang, row)),
                            figure_width,
                            share: None,
                            open: is_open,
                        },
                    );
                    if shown.response.clicked() {
                        toggled = Some((!is_open).then_some(row.kind));
                    }
                    if is_open {
                        rows::details(ui, density, &shown, |ui| opened(ui, lang, density, row, shown.cut));
                    }
                }
            }
        };
        rows::column(ui, density, "system", None, head, list);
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
