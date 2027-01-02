//! The result of an apply, on the plan screen: what was moved and freed, and each item that was
//! skipped, refused by the deletion or deleted only in part, with why.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use eframe::egui::{self, vec2, Stroke};

use wdc_core::apply::ApplyReport;
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Plan, PlanItem};
use wdc_core::quarantine::{PurgeOutcome, PurgeRefusal};

use super::decide::Scroll;
use super::kit::disk::{Ring, Slice};
use super::kit::widgets::{Button, Kind};
use super::kit::{motion, Density, Icon, Palette, Text};
use super::list::{Draw, Entry, Ink, List, Says};
use super::plan::{air, gap, page, sentence, title, under_head, Beside};
use crate::core::act::sum;
use crate::core::group::{self, Grouped};
use crate::core::notice::shown_path;
use crate::core::snapshot::Scanned;
use crate::core::{AppCore, Since, Snapshot, View};

#[derive(Default)]
pub(super) struct Screen {
    /// What the ring of the latest result is drawn within, worked out when it is first shown.
    around: Option<Around>,
    /// The rows of the latest result.
    rows: List,
    /// How many items are in each group, in the order of the page, and how many rows they make.
    counts: [(usize, usize); 5],
}

struct Around {
    report: Arc<ApplyReport>,
    /// The quarantine as it was then: any change of it makes what it held stale.
    quarantine: u64,
    scanned: Option<Scanned>,
    /// What the quarantine holds that this apply did not move.
    held: u64,
}

#[cfg(test)]
thread_local! {
    /// How many times this thread has made the entries of a result.
    static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The items of the result, each in one group: what needs attention (what stayed, what the
/// deletion refused, what it deleted only in part), what was moved and what was deleted.
fn entries(lang: Lang, r: &ApplyReport, o: &Outcome) -> (Vec<Entry>, [usize; 5]) {
    let entry = |rule_id: &str, path: &str, bytes, says| Entry {
        rule_id: rule_id.into(),
        path: path.into(),
        bytes,
        expected: None,
        says,
        left: true,
        is_dir: None,
        outcome: 0,
        deletes: false,
        waits: false,
    };
    #[cfg(test)]
    BUILDS.with(|b| b.set(b.get() + 1));
    let moved: Vec<_> = r.items.iter().filter_map(|i| i.moved.as_ref()).collect();
    let rules: HashMap<&str, &str> = moved.iter().map(|e| (e.id.as_str(), e.rule_id.as_str())).collect();
    let rule_of_id = |id: &str| rules.get(id).copied().unwrap_or("");
    let deleted_ids: HashSet<&str> = o.deleted.iter().copied().collect();
    let mut out = Vec::new();
    for i in &r.items {
        if let Some(why) = &i.skipped {
            out.push(entry(&i.rule_id, &i.path, None, Says::Reason(why.text(lang), Ink::Amber)));
        }
    }
    let skipped = out.len();
    for (i, why) in &o.refused {
        out.push(entry(rule_of_id(&i.id), &i.original, Some(i.bytes_on_disk), Says::Reason(why.text(lang), Ink::Amber)));
    }
    for (i, error) in &o.partly {
        let why = lang.fmt(Msg::AppDeletedInPart, &[("path", &i.original), ("why", error)]);
        // The path is on the row already.
        let why = why.strip_prefix(&i.original).map_or(why.as_str(), |rest| rest.trim_start_matches([':', ' ']));
        out.push(entry(rule_of_id(&i.id), &i.original, Some(i.bytes_on_disk), Says::Reason(why.into(), Ink::Red)));
    }
    let attention = out.len();
    let is_dir: HashMap<&str, bool> = moved.iter().map(|e| (e.original.as_str(), e.is_dir)).collect();
    let held_back: HashSet<&str> = o.refused.iter().map(|(i, _)| i.id.as_str()).chain(o.partly.iter().map(|(i, _)| i.id.as_str())).collect();
    for e in moved.iter().filter(|e| !deleted_ids.contains(e.id.as_str()) && !held_back.contains(e.id.as_str())) {
        out.push(Entry { outcome: 1, ..entry(&e.rule_id, &e.original, Some(e.bytes_on_disk), Says::Rule) });
    }
    let kept = out.len() - attention;
    for e in moved.iter().filter(|e| deleted_ids.contains(e.id.as_str())) {
        out.push(Entry { outcome: 2, deletes: true, ..entry(&e.rule_id, &e.original, Some(e.bytes_on_disk), Says::Rule) });
    }
    out.iter_mut().for_each(|e| e.is_dir = is_dir.get(e.path.as_str()).copied());
    let deleted = out.len() - attention - kept;
    (out, [skipped, o.refused.len(), o.partly.len(), kept, deleted])
}

/// How many rows the entries of one section make.
fn rows_of_section(entries: &[Entry]) -> usize {
    let items: Vec<Grouped<'_>> = entries
        .iter()
        .map(|e| Grouped {
            rule_id: &e.rule_id,
            is_dir: e.is_dir,
            bytes: e.bytes,
            expected: e.expected,
            outcome: e.outcome,
            reason: matches!(e.says, Says::Reason(..)),
        })
        .collect();
    group::rows(&items).len()
}

/// What became of the items, from the report alone.
struct Outcome<'a> {
    /// What the deletion refused, and left whole in the quarantine.
    refused: Vec<(&'a PurgeOutcome, &'a PurgeRefusal)>,
    /// What the deletion failed on half-way: part of it may be gone.
    partly: Vec<(&'a PurgeOutcome, &'a str)>,
    /// The ids of what was deleted for good.
    deleted: Vec<&'a str>,
    /// The ids of what was moved and is no longer in the quarantine, and not for this deletion.
    gone: HashSet<&'a str>,
    /// What the quarantine holds, of this apply and of others.
    held_bytes: u64,
}

impl<'a> Outcome<'a> {
    fn of(r: &'a ApplyReport) -> Outcome<'a> {
        let mut out = Outcome { refused: vec![], partly: vec![], deleted: vec![], gone: HashSet::new(), held_bytes: r.quarantine_held_bytes };
        for i in r.purge.iter().flat_map(|p| &p.items) {
            match &i.refused {
                _ if i.purged => out.deleted.push(&i.id),
                Some(PurgeRefusal::DeleteFailed { error }) => out.partly.push((i, error)),
                Some(why) => out.refused.push((i, why)),
                None => {}
            }
        }
        out
    }

    /// As it is by now: what has left the quarantine since the apply, and what it holds.
    fn since(mut self, r: &'a ApplyReport, since: &Since) -> Outcome<'a> {
        let moved = r.items.iter().filter_map(|i| i.moved.as_ref()).map(|e| e.id.as_str());
        self.gone = moved.filter(|id| since.gone.contains(*id)).collect();
        // Whether or not any of it left: other items may have.
        if let Some(bytes) = since.bytes {
            self.held_bytes = bytes;
        }
        self
    }

    /// Whether the quarantine holds anything of what this apply moved.
    fn holds(&self, r: &ApplyReport) -> bool {
        r.moved > self.deleted.len() + self.gone.len()
    }
}

/// The large title: nothing moved is said first.
fn heading(lang: Lang, r: &ApplyReport, o: &Outcome) -> String {
    if r.moved == 0 {
        lang.t(Msg::AppResultNothing).into()
    } else if !o.deleted.is_empty() {
        lang.fmt(Msg::AppResultDeletedTitle, &[("size", &fmt::bytes(lang, r.purged_bytes.unwrap_or(0)))])
    } else {
        lang.fmt(Msg::AppResultMovedTitle, &[("size", &fmt::bytes(lang, r.moved_bytes))])
    }
}

/// How many of how many, and what that means for the disk.
fn detail(lang: Lang, r: &ApplyReport, o: &Outcome) -> String {
    let (n, m, d) = (r.moved.to_string(), r.items.len().to_string(), o.deleted.len().to_string());
    let msg = match o.deleted.len() {
        _ if r.moved == 0 => Msg::AppResultNothingDetail,
        0 if o.partly.is_empty() => one_or(r.moved, Msg::AppResultMovedDetailOne, Msg::AppResultMovedDetail),
        0 => one_or(r.moved, Msg::AppResultNoneCompletelyOne, Msg::AppResultNoneCompletely),
        deleted if deleted == r.moved => one_or(deleted, Msg::AppResultDeletedDetailOne, Msg::AppResultDeletedDetail),
        // Nothing of it stays there to take up the disk.
        _ if !o.holds(r) => Msg::AppResultMixedGoneDetail,
        _ => Msg::AppResultMixedDetail,
    };
    lang.fmt(msg, &[("n", &n), ("m", &m), ("d", &d)])
}

/// A size in the table: nothing is written one way, as the freed space writes it.
fn amount(lang: Lang, bytes: u64) -> String {
    match bytes {
        0 => lang.t(Msg::AppFreedNothing).to_string(),
        n => fmt::bytes(lang, n),
    }
}

/// The singular message for one thing.
fn one_or(n: usize, one: Msg, many: Msg) -> Msg {
    if n == 1 {
        one
    } else {
        many
    }
}

/// What a result offers first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    /// Something of this apply is held in the quarantine.
    Quarantine,
    /// Everything moved was deleted: there is more room.
    Space,
    /// Nothing moved.
    Draft,
}

fn next(r: &ApplyReport, o: &Outcome) -> Next {
    if r.moved == 0 {
        Next::Draft
    } else if o.holds(r) {
        Next::Quarantine
    } else if !o.deleted.is_empty() {
        Next::Space
    } else {
        Next::Draft
    }
}

/// The heading of what the deletion refused: it does not say "still in quarantine" once one of
/// them has left it.
fn refused_heading(o: &Outcome, n: (usize, usize), ink: egui::Color32) -> ((usize, usize), Msg, Msg, egui::Color32) {
    if o.refused.iter().any(|(i, _)| o.gone.contains(i.id.as_str())) {
        (n, Msg::AppResultNotDeletedList, Msg::AppResultNotDeletedList, ink)
    } else {
        (n, Msg::AppResultRefusedOne, Msg::AppResultRefused, ink)
    }
}

/// Each volume with its free space before the apply and after all of it.
fn volumes(r: &ApplyReport) -> Vec<(String, Option<u64>, Option<u64>)> {
    let mut out: Vec<_> = r.volumes.iter().map(|v| (v.volume.clone(), v.free_before, v.free_after)).collect();
    // A deletion measures again, later: its reading is the one after.
    for v in r.purge.iter().flat_map(|p| &p.volumes) {
        match out.iter_mut().find(|(name, ..)| name.eq_ignore_ascii_case(&v.volume)) {
            Some(known) => known.2 = v.free_after,
            None => out.push((v.volume.clone(), v.free_before, v.free_after)),
        }
    }
    out
}

/// What deleting the deleted items was expected to free, the figure their approval gave. The
/// size the report adds up is what they took on disk, which may be far more than was freed. None
/// where the report does not hold each of them.
fn expected_of_deleted(r: &ApplyReport, o: &Outcome) -> Option<u64> {
    let of = |id: &str| r.items.iter().filter_map(|i| i.moved.as_ref()).find(|e| e.id == id).map(|e| e.expected_freed_bytes);
    o.deleted.iter().try_fold(0, |all, id| of(id).map(|bytes| sum([all, bytes])))
}

/// What the result says was freed: nothing where nothing was deleted, else at most what was
/// expected. After a deletion that failed half-way it is not known.
fn freed(lang: Lang, r: &ApplyReport, o: &Outcome) -> Option<String> {
    if !o.partly.is_empty() {
        return Some(lang.t(Msg::AppResultUnknown).into());
    }
    Some(match expected_of_deleted(r, o)? {
        0 => lang.t(Msg::AppFreedNothing).into(),
        bytes => lang.fmt(Msg::AppFreedUpTo, &[("size", &fmt::bytes(lang, bytes))]),
    })
}

/// So many items, in words.
fn counted_items(lang: Lang, n: usize) -> String {
    match n {
        1 => lang.t(Msg::AppCardItemOne).to_string(),
        n => lang.fmt(Msg::AppCardItems, &[("n", &n.to_string())]),
    }
}

/// The first rows: what was deleted for good, what was deleted only in part, and what else was
/// moved. An item whose deletion stopped half-way is in neither of the other two counts, and with
/// one the moved items are not given a size: what is left of them is not known.
fn left(lang: Lang, r: &ApplyReport, o: &Outcome) -> Vec<(String, String)> {
    let row = |label: Msg, value: String| (lang.t(label).to_string(), value);
    let sized = |bytes: u64, n: usize| format!("{}  ·  {}", amount(lang, bytes), counted_items(lang, n));
    let (deleted, partly) = (o.deleted.len(), o.partly.len());
    if deleted == 0 && partly == 0 {
        return vec![row(Msg::AppResultMoved, sized(r.moved_bytes, r.moved))];
    }
    let mut rows = Vec::new();
    if deleted > 0 {
        rows.push(row(Msg::AppResultDeleted, sized(r.purged_bytes.unwrap_or(0), deleted)));
    }
    if partly > 0 {
        rows.push(row(Msg::AppResultInPart, counted_items(lang, partly)));
    }
    if let Some(rest) = r.moved.checked_sub(deleted + partly).filter(|&n| n > 0) {
        // Once some have left, "in the quarantine still" is no longer true of all of them.
        let label = if o.gone.is_empty() { Msg::AppResultNotDeleted } else { Msg::AppResultNotByPlan };
        rows.push(row(label, counted_items(lang, rest)));
    }
    rows
}

/// The table: what each row is, and its value.
fn table(lang: Lang, r: &ApplyReport, o: &Outcome) -> Vec<(String, String)> {
    let mut rows = left(lang, r, o);
    rows.extend(freed(lang, r, o).map(|value| (lang.t(Msg::AppResultFreed).to_string(), value)));
    for (volume, before, after) in volumes(r) {
        let measured = match (before, after) {
            (Some(b), Some(a)) => lang.fmt(Msg::AppResultBeforeAfter, &[("before", &fmt::bytes(lang, b)), ("after", &fmt::bytes(lang, a))]),
            _ => lang.t(Msg::AppResultNotMeasured).to_string(),
        };
        let volume = shown_path(volume.trim_end_matches('\\'));
        rows.push((lang.fmt(Msg::AppResultVolume, &[("volume", &volume)]), measured));
    }
    rows.push((lang.t(Msg::AppResultHeld).to_string(), amount(lang, o.held_bytes)));
    rows
}

/// The table of a small window: no row for what the title and the sentence say already, which
/// is where everything had one end; none that nothing was freed where nothing was deleted, nor
/// that the quarantine holds nothing where nothing was moved.
fn shown(lang: Lang, d: Density, r: &ApplyReport, o: &Outcome) -> Vec<(String, String)> {
    let mut rows = table(lang, r, o);
    if d != Density::Regular && o.partly.is_empty() {
        let freed = lang.t(Msg::AppResultFreed);
        if o.deleted.is_empty() {
            rows.retain(|(label, _)| label != freed);
        }
        if left(lang, r, o).len() == 1 {
            rows.remove(0);
        }
        if r.moved == 0 && o.held_bytes == 0 {
            let held = lang.t(Msg::AppResultHeld);
            rows.retain(|(label, _)| label != held);
        }
    }
    rows
}

impl Screen {
    /// The result `r`; `newer` says that a plan was drafted while it was on screen.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, scroll: &mut Scroll, r: Arc<ApplyReport>, since: &Since, newer: bool) {
        let o = Outcome::of(&r).since(&r, since);
        let beside = self.beside(lang, core, &r, &o);
        let counts = &mut self.counts;
        // Once for a result and a language, not on every frame.
        self.rows.prepare(lang, 0, &r, || {
            let (items, of_each) = entries(lang, &r, &o);
            let mut at = 0;
            *counts = of_each.map(|n| {
                let rows = rows_of_section(&items[at..at + n]);
                at += n;
                (n, rows)
            });
            items
        });
        let [skipped, refused, partly, moved, deleted] = self.counts;
        let motion = core.platform.read().motion();
        let list = &mut self.rows;
        page(ui, core, scroll, Arc::as_ptr(&r) as u64, beside, |ui, d| {
            let p = Palette::of(ui);
            title(ui, d, &heading(lang, &r, &o));
            // Of what is still there: what has left waits for nothing.
            let there = r.items.iter().filter_map(|i| i.moved.as_ref()).filter(|e| !o.gone.contains(e.id.as_str()));
            let unexplained = there.filter(|e| !e.explained).count();
            // Why they wait, in the words of the whole sentence.
            let why = (unexplained > 0).then(|| {
                let msg = one_or(unexplained, Msg::AppMovedUnexplainedOne, Msg::AppMovedUnexplained);
                lang.fmt(msg, &[("n", &unexplained.to_string())])
            });
            // A move alone says what can be undone, and no more: why is in "Details".
            let moved_alone = r.moved > 0 && o.deleted.is_empty() && o.partly.is_empty();
            let lead = |ui: &mut egui::Ui, text: &str| {
                gap(ui, air(ui, d).between);
                sentence(ui, d, text);
            };
            if moved_alone {
                // Only of what is still there, once some has left.
                let line = match () {
                    _ if o.gone.is_empty() => Some(Msg::AppLineMove),
                    _ if o.holds(&r) => Some(Msg::AppResultMovedKept),
                    _ => None,
                };
                if let Some(line) = line {
                    under_head(ui, d, lang.t(line));
                }
                if why.is_some() {
                    lead(ui, lang.t(Msg::AppResultWaits));
                }
                if r.moved < r.items.len() {
                    let (n, m) = (r.moved.to_string(), r.items.len().to_string());
                    lead(ui, &lang.fmt(Msg::AppResultSomeMoved, &[("n", &n), ("m", &m)]));
                }
            } else {
                under_head(ui, d, &detail(lang, &r, &o));
                if let Some(why) = &why {
                    lead(ui, why);
                }
            }
            if !o.gone.is_empty() {
                // After deletions of this result's own, those are not there either: these are
                // others.
                let (one, many) = match o.deleted.is_empty() {
                    true => (Msg::AppResultGoneOne, Msg::AppResultGone),
                    false => (Msg::AppResultGoneOtherOne, Msg::AppResultGoneOther),
                };
                lead(ui, &super::approval::counted(lang, o.gone.len(), one, many));
            }
            // The smallest window has the buttons before the table where the table is all that
            // needs reading before the lists.
            let first = d == Density::Tiny && skipped.0 + refused.0 + partly.0 == 0;
            let buttons = |ui: &mut egui::Ui| {
                // Close in a small window: three rows of the list show under them.
                ui.add_space(d.pick(air(ui, d).after - 4.0, 2.0, 2.0));
                ui.horizontal_wrapped(|ui| {
                    let next = next(&r, &o);
                    let held = o.held_bytes > 0;
                    // The one to take first, then the others.
                    let order = match next {
                        Next::Quarantine => [Next::Quarantine, Next::Draft, Next::Space],
                        Next::Space => [Next::Space, Next::Draft, Next::Quarantine],
                        Next::Draft => [Next::Draft, Next::Quarantine, Next::Space],
                    };
                    for way in order {
                        let shown = match way {
                            Next::Draft => true,
                            Next::Space => next == Next::Space,
                            Next::Quarantine => held || next == Next::Quarantine,
                        };
                        if !shown {
                            continue;
                        }
                        let (icon, msg) = match way {
                            Next::Quarantine => (Icon::Package, Msg::AppResultOpen),
                            Next::Space => (Icon::Pie, Msg::AppResultSeeSpace),
                            Next::Draft => (Icon::List, Msg::AppDraftAnother),
                        };
                        let kind = if way == next { Kind::Primary } else { Kind::Quiet };
                        let mut button = Button { large: true, ..Button::new(kind, icon, lang.t(msg), d) };
                        // All as high as the primary one.
                        button.size = Some(vec2(button.measure(ui, f32::INFINITY).x, Button::base_height(d)));
                        if ui.add(button).clicked() {
                            match way {
                                Next::Quarantine => {
                                    core.refresh_quarantine();
                                    core.set_view(View::Quarantine);
                                }
                                Next::Space => core.set_view(View::Space),
                                Next::Draft => core.start_draft(),
                            }
                        }
                    }
                    if newer && ui.add(Button { large: true, ..Button::new(Kind::Quiet, Icon::ArrowDown, lang.t(Msg::AppResultNewer), d) }).clicked() {
                        core.shared.lock().unwrap().approval.last_apply = None;
                        ui.ctx().request_repaint();
                    }
                });
            };
            if first {
                buttons(ui);
            }

            // What was freed stays in sight after a deletion; the rest of the table is in
            // "Details".
            let freed_label = lang.t(Msg::AppResultFreed);
            let mut rest = shown(lang, d, &r, &o);
            if !o.deleted.is_empty() || !o.partly.is_empty() {
                ui.add_space(d.pick(8.0, 0.0, 2.0));
                for (label, value) in rest.iter().filter(|(label, _)| label == freed_label) {
                    row(ui, d, label, value);
                }
                rest.retain(|(label, _)| label != freed_label);
            }

            let how = || Draw { d, seen: None, enter: Some(motion), whole: false };
            let attention = [
                (skipped, Msg::AppResultSkippedOne, Msg::AppResultSkipped, p.amber),
                refused_heading(&o, refused, p.amber),
                (partly, Msg::AppResultPartlyOne, Msg::AppResultPartly, p.red),
            ];
            let mut at = 0;
            for ((n, rows), one, many, ink) in attention {
                section(ui, d, lang, one_or(n, one, many), ink, n);
                list.draw(ui, at..at + rows, how());
                at += rows;
            }
            if !first {
                buttons(ui);
            }
            for ((n, rows), msg) in [(moved, Msg::AppResultListMoved), (deleted, Msg::AppResultListDeleted)] {
                section(ui, d, lang, msg, p.text, n);
                list.draw(ui, at..at + rows, how());
                at += rows;
            }
            ui.add_space(d.pick(8.0, 4.0, 2.0));
            let why = why.filter(|_| moved_alone);
            if (!rest.is_empty() || why.is_some()) && list.fold(ui, d, lang.t(Msg::AppDetails)) {
                if let Some(why) = &why {
                    super::approval::paragraph(ui, lang, d, None, why);
                }
                for (label, value) in &rest {
                    row(ui, d, label, value);
                }
            }
        });
    }

    /// The ring of what left: within the scan that was made before the apply, or alone. None when
    /// nothing moved, or when a deletion left it unknown what is still on the disk.
    fn beside(&mut self, lang: Lang, core: &Arc<AppCore>, r: &Arc<ApplyReport>, o: &Outcome) -> Option<Beside> {
        if r.moved == 0 || !o.partly.is_empty() {
            return None;
        }
        // The ring shows what is in the quarantine or was deleted: what has left it is neither.
        let moved: Vec<_> = r.items.iter().filter_map(|i| i.moved.as_ref()).filter(|e| !o.gone.contains(e.id.as_str())).collect();
        if moved.is_empty() {
            return None;
        }
        let moved_bytes = if o.gone.is_empty() { r.moved_bytes } else { sum(moved.iter().map(|e| e.bytes_on_disk)) };
        let quarantine = core.quarantine_version();
        if !self.around.as_ref().is_some_and(|a| Arc::ptr_eq(&a.report, r) && a.quarantine == quarantine) {
            let first_move = moved.iter().map(|e| e.moved_at).min().unwrap_or(0);
            // A scan started after the move no longer holds what left.
            let loaded = core
                .shared
                .lock()
                .unwrap()
                .space
                .loaded
                .as_ref()
                .filter(|l| l.report.started_unix_ms / 1000 <= first_move)
                .cloned();
            let items = moved
                .iter()
                .map(|e| PlanItem {
                    path: e.original.clone(),
                    file_id: e.file_id.clone(),
                    is_dir: e.is_dir,
                    large_files: vec![],
                    rule_id: e.rule_id.clone(),
                    rule_title: String::new(),
                    class: e.class,
                    bytes_on_disk: e.bytes_on_disk,
                    expected_freed_bytes: e.expected_freed_bytes,
                    files: 0,
                    measured_at: 0,
                })
                .collect();
            let mut held = wdc_core::quarantine::list(core.data_dir());
            // What this apply moved was not in the quarantine when the scan was made.
            held.retain(|h| !moved.iter().any(|e| e.id == h.id));
            let snapshot = Snapshot::of(&Plan::new(items, 0), None, loaded.as_ref(), &held);
            let scanned = snapshot.scanned.filter(|s| !s.parts.is_empty());
            self.around = Some(Around { report: r.clone(), quarantine, scanned, held: snapshot.held });
        }
        let scanned = self.around.as_ref().and_then(|a| a.scanned.clone());
        let held = self.around.as_ref().map_or(0, |a| a.held);
        let slices: Vec<Slice> = moved.iter().map(|e| Slice { bytes: e.bytes_on_disk, delete: o.deleted.contains(&e.id.as_str()) }).collect();
        let slices = match &scanned {
            // One slice for each way of leaving.
            Some(_) => [true, false]
                .into_iter()
                .filter(|&way| slices.iter().any(|s| s.delete == way))
                .map(|delete| Slice { bytes: sum(slices.iter().filter(|s| s.delete == delete).map(|s| s.bytes)), delete })
                .collect(),
            None => slices,
        };
        let caption = lang.t(match o.deleted.len() {
            0 => Msg::AppResultRingMoved,
            n if n == moved.len() => Msg::AppResultRingDeleted,
            _ => Msg::AppResultRingSome,
        });
        // The free space there is now, where it was measured.
        let free = volumes(r).into_iter().find_map(|(volume, before, after)| Some((volume, before, after?)));
        // Deleting, the centre counts up to it from what was free before, where both were
        // measured and there is more room.
        let counts = free
            .as_ref()
            .and_then(|(_, before, after)| before.filter(|b| !o.deleted.is_empty() && b < after).map(|b| (b, *after, lang)));
        let (centre, under) = match free {
            Some((volume, _, after)) => {
                let volume = shown_path(volume.trim_end_matches('\\'));
                (fmt::bytes(lang, after), lang.fmt(Msg::AppResultFreeOn, &[("volume", &volume)]))
            }
            None if o.deleted.is_empty() => (fmt::bytes(lang, moved_bytes), lang.t(Msg::AppRingChanges).to_string()),
            // Nothing was measured: the figure is what deleting was expected to free, at most, or
            // the size of what was deleted, and the line under it says which.
            None => {
                let (figure, under) = match freed(lang, r, o) {
                    Some(figure) => (figure, Msg::AppRingFreed),
                    None => (fmt::bytes(lang, r.purged_bytes.unwrap_or(0)), Msg::AppRingDeleted),
                };
                (figure, lang.t(under).to_string())
            }
        };
        let scope = scanned.as_ref().map(|s| lang.fmt(Msg::AppRingOfScan, &[("size", &fmt::bytes(lang, s.bytes))]));
        let name = [format!("{centre} {under}."), caption.to_string(), scope.clone().unwrap_or_default()].join(" ").trim_end().to_string();
        let travels = Some(egui::Id::unique(("result-ring", Arc::as_ptr(r) as usize)));
        let secs = if o.deleted.is_empty() { motion::MOVE } else { motion::DELETE };
        let ring = Ring { parts: scanned.map(|s| s.parts).unwrap_or_default(), slices, held, centre, under, name, scene: super::kit::disk::Scene::Done, large: true, ..Default::default() };
        Some(Beside { ring, travels, wide: false, secs, counts })
    }
}

/// One row of the table: the label at the left, the value at the right of a line of its own where
/// both do not fit.
fn row(ui: &mut egui::Ui, d: Density, label: &str, value: &str) {
    let p = Palette::of(ui);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, p.border));
    let width = ui.available_width();
    let (name, gap) = ((width * 0.34).floor(), ui.spacing().item_spacing.x);
    let lay = |text: &str, font: Text, colour, width: f32| ui.painter().layout(text.to_string(), font.font(d), colour, width.max(1.0));
    let label = lay(label, Text::Bar, p.text_2, name);
    let value = lay(value, Text::Bar, p.text, width - name - gap);
    let height = label.size().y.max(value.size().y) + d.pick(8.0, 0.0, 2.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height.ceil()), egui::Sense::hover());
    for (left, galley) in [(0.0, label), (name + gap, value)] {
        let at = egui::Rect::from_min_size(rect.min + vec2(left, d.pick(4.0, 0.0, 1.0)), galley.size() + vec2(1.0, 0.0));
        ui.new_child(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::top_down(egui::Align::Min))).add(egui::Label::new(galley));
    }
}

/// The heading of a list of items, when it has any.
fn section(ui: &mut egui::Ui, d: Density, lang: Lang, msg: Msg, ink: egui::Color32, n: usize) {
    if n == 0 {
        return;
    }
    ui.add_space(d.pick(12.0, 2.0, 2.0));
    ui.add(egui::Label::new(Text::Section.rich(d, lang.fmt(msg, &[("n", &n.to_string())])).color(ink)).wrap());
}

#[cfg(test)]
#[path = "result_tests.rs"]
mod tests;
