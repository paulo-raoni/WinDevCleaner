//! "Plan": the open request when one waits, else the last result or the drafted plan.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, pos2, vec2, Color32, Rect, Stroke, StrokeKind};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::Draft;
use wdc_core::scan::ScanReport;

use super::approval::{self, RING, RING_FROM, TRAVEL};
use super::ask;
use super::decide::Scroll;
use super::kit::disk::{Ring, Slice};
use super::kit::palette::Tint;
use super::kit::widgets::{cap_middle, Button, Kind};
use super::kit::{self, motion, Density, Icon, Palette, Text};
use super::list;
use super::result;
use super::shared::second_click;
use crate::core::act::{actable, sum, Act};
use crate::core::notice::shown_path;
use crate::core::snapshot::Scanned;
use crate::core::{AppCore, Loaded, Running, Snapshot};

/// What the drafted plan's ring was worked out from, and what came of it.
struct Around {
    draft: Arc<Draft>,
    scan: Option<Arc<ScanReport>>,
    /// The quarantine as it was then: any change of it makes this stale.
    quarantine: u64,
    scanned: Option<Scanned>,
    held: u64,
}

/// What the drafted plan's page takes from a walk over the plan's items, made once for a draft.
/// Nothing here depends on the language, on Windows Hello, on the settings or on the time: the
/// words are made from it in each frame.
struct Planned {
    /// Held, so that another draft never comes to its address.
    draft: Arc<Draft>,
    /// What deleting right away would do.
    act: Act,
    /// The items the plan can act on, what they take on disk and what deleting them is expected
    /// to free.
    movable: usize,
    bytes: u64,
    free: u64,
    /// One slice for each of them, for a ring with no scan around it.
    slices: Vec<Slice>,
}

impl Planned {
    fn of(draft: &Arc<Draft>) -> Planned {
        let items = || actable(&draft.plan);
        Planned {
            draft: draft.clone(),
            act: Act::for_plan(&draft.plan, true),
            movable: items().count(),
            bytes: sum(items().map(|i| i.bytes_on_disk)),
            free: sum(items().map(|i| i.expected_freed_bytes)),
            slices: items().map(|i| Slice { bytes: i.bytes_on_disk, delete: false }).collect(),
        }
    }
}

/// What the last scan's ring was worked out from, and what came of it.
struct Alone {
    scan: Arc<ScanReport>,
    quarantine: u64,
    scanned: Option<Scanned>,
    held: u64,
}

#[derive(Default)]
pub(super) struct Screen {
    /// The open request's list.
    scroll: Scroll,
    /// The rows of the open request and of the drafted plan.
    request_rows: list::List,
    rows: list::List,
    /// The list of the drafted plan or of the result.
    list: Scroll,
    planned: Option<Arc<Planned>>,
    around: Option<Around>,
    /// The ring of the last scan alone.
    scanned: Option<Alone>,
    result: result::Screen,
}

/// Where each row of each item was drawn: (item, row, rectangle).
pub(super) type Rows = Vec<(usize, usize, egui::Rect)>;

/// The ring beside a page.
pub(super) struct Beside {
    pub ring: Ring,
    /// Names the slice's one journey.
    pub travels: Option<egui::Id>,
    /// Beside a sentence alone the ring takes more room.
    pub wide: bool,
    /// The seconds of that journey.
    pub secs: f64,
    /// The centre counts along with it, from one figure of bytes to another. The ring's name has
    /// the figure it ends at from the first frame.
    pub counts: Option<(u64, u64, Lang)>,
}

/// The ring's column beside a sentence alone, where nothing is planned yet.
const RING_WIDE: f32 = 456.0;

/// A page of the plan screen: the ring on the left where there is room for it, and beside it a
/// column that scrolls.
pub(super) fn page(
    ui: &mut egui::Ui,
    core: &Arc<AppCore>,
    scroll: &mut Scroll,
    id: u64,
    beside: Option<Beside>,
    column: impl FnOnce(&mut egui::Ui, Density),
) {
    let window = ui.ctx().viewport_rect().size();
    let d = Density::of(window.x, window.y);
    let area = ui.available_rect_before_wrap();
    let mut rest = area;
    if let Some(b) = beside.filter(|_| area.width() >= RING_FROM.x && area.height() + ask::taken(ui) >= RING_FROM.y) {
        let width = if b.wide { RING_WIDE } else { RING };
        let (stage, beside) = approval::ring_column(ui, area, width);
        rest.min.x = beside;
        // Without a journey, the ring is at once as it ends.
        let travel = b.travels.map_or(1.0, |id| motion::progress(ui, id, core.platform.read().motion(), b.secs));
        let mut ring = b.ring;
        if let Some((from, to, lang)) = b.counts.filter(|_| travel < 1.0) {
            ring.centre = fmt::bytes(lang, motion::count(from, to, travel));
        }
        approval::stage(ui, &ring, travel, stage);
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(rest), |ui| {
        let (inner, outer) = super::list_widths(ui);
        ui.set_max_width(outer);
        scroll.list(ui, id, |ui| {
            ui.set_max_width(inner);
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            column(ui, d);
            ui.add_space(8.0);
        });
    });
}

/// The title of a page, with no air.
pub(super) fn title(ui: &mut egui::Ui, d: Density, text: &str) {
    kit::text::title(ui, d, text, Default::default());
}

/// The air of the top of a request, a draft and a result: under the title, between the lines that
/// follow and before the list; and over the title of a request, which stands under who asks. Every
/// other title starts where each screen's does.
#[derive(Clone, Copy)]
pub(super) struct Air {
    pub above: f32,
    pub under: f32,
    pub between: f32,
    pub after: f32,
}

pub(super) fn air(ui: &egui::Ui, d: Density) -> Air {
    // A full-size window lower than the least one of 1120x720 takes less.
    let full = ui.ctx().viewport_rect().height() >= 720.0;
    let (above, under, between, after) = match d {
        Density::Regular if full => (16.0, 8.0, 4.0, 24.0),
        Density::Regular => (8.0, 4.0, 2.0, 12.0),
        Density::Compact => (4.0, 4.0, 3.0, 4.0),
        Density::Tiny => (0.0, 0.0, 0.0, 0.0),
    };
    Air { above, under, between, after }
}

/// Adds what is missing for `space` between the last thing drawn and the next.
pub(super) fn gap(ui: &mut egui::Ui, space: f32) {
    ui.add_space((space - ui.spacing().item_spacing.y).max(0.0));
}

/// The line under such a title, which says what can be undone.
pub(super) fn under_head(ui: &mut egui::Ui, d: Density, text: &str) {
    if d == Density::Tiny {
        sentence(ui, d, text);
        return;
    }
    let p = Palette::of(ui);
    gap(ui, air(ui, d).under);
    ui.add(egui::Label::new(Text::Undo.rich(d, text).color(p.text_2)).wrap());
}

/// The title of a drafted plan's page. In a full-size window "Draft another plan" stands level
/// with it at the right edge of the content, where both fit side by side; returns whether it does.
fn headed(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, heading: &str) -> bool {
    if d == Density::Regular {
        let button = Button { large: true, ..Button::new(Kind::Quiet, Icon::List, lang.t(Msg::AppDraftAnother), d) }.measure(ui, f32::INFINITY);
        let text = ui.painter().layout_no_wrap(heading.to_string(), Text::Head.font(d), Color32::PLACEHOLDER).size();
        let width = ui.available_width();
        if text.x + BESIDE_TITLE + button.x <= width {
            let room = vec2(width, text.y.max(button.y));
            // The title first, so that it is read before the button.
            ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_size(room);
                let left = vec2(width - BESIDE_TITLE - button.x, room.y);
                ui.allocate_ui_with_layout(left, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    kit::text::title(ui, d, heading, Default::default());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| another(ui, lang, core, d, true));
            });
            return true;
        }
        kit::text::title(ui, d, heading, Default::default());
        return false;
    }
    title(ui, d, heading);
    false
}

/// The least between a title and the button beside it.
const BESIDE_TITLE: f32 = 12.0;

/// A sentence under a title.
pub(super) fn sentence(ui: &mut egui::Ui, d: Density, text: &str) {
    let p = Palette::of(ui);
    ui.add(egui::Label::new(Text::Lead.rich(d, text).color(p.text_2)).wrap());
}

impl Screen {
    /// Each of the plan's pages has a title of its own.
    pub(in crate::ui) const OWNS_TITLE: bool = true;

    #[cfg(test)]
    pub(super) fn bars(&self) -> (f32, f32) {
        self.scroll.bars()
    }

    #[cfg(test)]
    pub(super) fn list_visible(&self) -> egui::Rect {
        self.scroll.visible()
    }

    #[cfg(test)]
    pub(super) fn list_height(&self) -> f32 {
        self.scroll.height()
    }

    /// "Plan": the open request alone when one waits, else the last result, else the drafted
    /// plan. `area` is where the request is drawn.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, area: egui::Rect) {
        let card = core.shared.lock().unwrap().approval.approval.as_ref().map(|a| a.card());
        if let Some(card) = card {
            approval::request(ui, lang, core, (&mut self.scroll, &mut self.request_rows), card, area);
            return;
        }
        let (drafting, draft, last, since, newer) = {
            let s = core.shared.lock().unwrap();
            let last = s.approval.last_apply.clone();
            let newer = last.as_ref().zip(s.plan.after.as_ref()).is_some_and(|(a, b)| Arc::ptr_eq(a, b));
            (s.plan.drafting > 0, s.plan.draft.clone(), last, s.approval.since.clone(), newer)
        };
        if let Some((run, secs)) = core.running() {
            let beside = still(lang, &run);
            page(ui, core, &mut self.list, 4, beside, |ui, d| running(ui, lang, core, d, &run.act, secs));
            // For the seconds: nothing moves.
            ui.ctx().request_repaint_after(Duration::from_secs(1));
            return;
        }
        if let Some(report) = last {
            self.result.show(ui, lang, core, &mut self.list, report, &since, newer);
            return;
        }
        if drafting {
            page(ui, core, &mut self.list, 1, None, |ui, d| {
                title(ui, d, lang.t(Msg::AppPlanDrafting));
                sentence(ui, d, lang.t(Msg::AppPlanDraftingDetail));
                draft_button(ui, lang, core, d, false);
            });
            return;
        }
        match draft {
            None => {
                let beside = self.scan_alone(lang, core);
                page(ui, core, &mut self.list, 2, beside, |ui, d| {
                    title(ui, d, lang.t(Msg::AppPlanNoneTitle));
                    sentence(ui, d, lang.t(Msg::AppPlanNone));
                    draft_button(ui, lang, core, d, true);
                });
            }
            Some(Err(e)) => page(ui, core, &mut self.list, 3, None, |ui, d| {
                let p = Palette::of(ui);
                title(ui, d, lang.t(Msg::AppPlanFailed));
                sentence(ui, d, lang.t(Msg::AppPlanFailedDo));
                // The engine's own words, which may be in another language, are the detail.
                ui.add(egui::Label::new(Text::Small.rich(d, shown_path(&e)).color(p.text_3)).wrap());
                draft_button(ui, lang, core, d, true);
            }),
            Some(Ok(draft)) => self.drafted(ui, lang, core, draft),
        }
    }

    fn drafted(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, draft: Arc<Draft>) {
        let planned = match &self.planned {
            Some(p) if Arc::ptr_eq(&p.draft, &draft) => p.clone(),
            _ => self.planned.insert(Arc::new(Planned::of(&draft))).clone(),
        };
        let beside = self.beside(lang, core, &planned);
        let id = Arc::as_ptr(&draft) as u64;
        self.rows.prepare(lang, 0, &draft, || approval::entries(&draft.plan, None));
        let motion = core.platform.read().motion();
        let rows = &mut self.rows;
        page(ui, core, &mut self.list, id, beside, |ui, d| {
            let plan = &draft.plan;
            if plan.items.is_empty() {
                let beside_title = headed(ui, lang, core, d, lang.t(Msg::CliPlanEmpty));
                stays(ui, lang, d, &planned, draft.not_included.len());
                if !beside_title {
                    another(ui, lang, core, d, true);
                }
            } else {
                let heading = match planned.movable {
                    0 => lang.t(Msg::AppPlanCanFreeNothing).into(),
                    _ => lang.fmt(Msg::AppPlanCanFree, &[("size", &fmt::bytes(lang, planned.free))]),
                };
                let beside_title = headed(ui, lang, core, d, &heading);
                let line = lang.t(Msg::AppPlanNothingYet);
                if beside_title {
                    under_head(ui, d, line);
                } else {
                    gap(ui, air(ui, d).under);
                    ui.horizontal_wrapped(|ui| {
                        ui.set_row_height(d.pick(28.0, 24.0, 22.0));
                        under_head(ui, d, line);
                        if d != Density::Tiny {
                            another(ui, lang, core, d, true);
                        }
                    });
                }
                stays(ui, lang, d, &planned, draft.not_included.len());
                match d {
                    Density::Tiny => ui.add_space(2.0),
                    _ => gap(ui, air(ui, d).after),
                }
                acts(ui, lang, core, d, &planned);
                // The smallest window has the two acts first.
                if d == Density::Tiny {
                    another(ui, lang, core, d, true);
                }
                ui.add_space(d.pick(8.0, 4.0, 2.0));
                let how = list::Draw { d, seen: None, enter: Some(motion), whole: false };
                approval::items(ui, rows, how);
            }
            if (!plan.items.is_empty() || !draft.not_included.is_empty()) && rows.fold(ui, d, lang.t(Msg::AppDetails)) {
                if !plan.items.is_empty() {
                    approval::paragraph(ui, lang, d, None, &count_line(lang, &planned));
                    approval::paragraph(ui, lang, d, None, lang.t(Msg::AppPlanWhole));
                }
                rows.out.draw(ui, lang, d, &draft, &draft.not_included);
            }
        });
    }

    /// The ring of the last scan, with no slice: there is no plan to say what can go.
    fn scan_alone(&mut self, lang: Lang, core: &Arc<AppCore>) -> Option<Beside> {
        let loaded = loaded(core)?;
        let quarantine = core.quarantine_version();
        if !self.scanned.as_ref().is_some_and(|a| Arc::ptr_eq(&a.scan, &loaded.report) && a.quarantine == quarantine) {
            // Once for a scan and a change of the quarantine: it reads the quarantine's list.
            let held = wdc_core::quarantine::list(core.data_dir());
            let (scanned, held) = (Snapshot::of_scan(&loaded, &held), sum(held.iter().map(|e| e.bytes_on_disk)));
            self.scanned = Some(Alone { scan: loaded.report.clone(), quarantine, scanned, held });
        }
        let alone = self.scanned.as_ref()?;
        let held = alone.held;
        let scanned = alone.scanned.clone().filter(|s| !s.parts.is_empty())?;
        let (centre, under) = (fmt::bytes(lang, scanned.bytes), lang.t(Msg::AppPlanRingScanned).to_string());
        let name = format!("{centre} {under}.");
        let ring = Ring { parts: scanned.parts, slices: vec![], held, centre, under, name, scene: super::kit::disk::Scene::Asked, large: true, ..Default::default() };
        Some(Beside { ring, travels: None, wide: true, secs: TRAVEL, counts: None })
    }

    /// The ring of what the plan can move, within the last scan where that holds all of it.
    fn beside(&mut self, lang: Lang, core: &Arc<AppCore>, planned: &Planned) -> Option<Beside> {
        let draft = &planned.draft;
        if planned.movable == 0 {
            return None;
        }
        let loaded = loaded(core);
        let scan = loaded.as_ref().map(|l| l.report.clone());
        let quarantine = core.quarantine_version();
        let same = |a: &Around| {
            Arc::ptr_eq(&a.draft, draft)
                && a.quarantine == quarantine
                && match (&a.scan, &scan) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    (a, b) => a.is_none() && b.is_none(),
                }
        };
        if !self.around.as_ref().is_some_and(same) {
            // Once for a draft, a scan and a change of the quarantine: it reads the quarantine's
            // list.
            let held = wdc_core::quarantine::list(core.data_dir());
            let snapshot = Snapshot::of(&draft.plan, None, loaded.as_ref(), &held);
            let scanned = snapshot.scanned.filter(|s| !s.parts.is_empty());
            self.around = Some(Around { draft: draft.clone(), scan: scan.clone(), quarantine, scanned, held: snapshot.held });
        }
        let scanned = self.around.as_ref().and_then(|a| a.scanned.clone());
        let held = self.around.as_ref().map_or(0, |a| a.held);
        let bytes = planned.bytes;
        let (slices, caption, scope) = match &scanned {
            Some(s) => (
                vec![Slice { bytes, delete: false }],
                lang.t(Msg::AppPlanRingCaption),
                Some(lang.fmt(Msg::AppRingOfScan, &[("size", &fmt::bytes(lang, s.bytes))])),
            ),
            None => (planned.slices.clone(), lang.t(Msg::AppRingPlanOnly), None),
        };
        // The figure of the title.
        let (centre, under) = (fmt::bytes(lang, planned.free), lang.t(Msg::AppPlanRingUnder).to_string());
        let name = [format!("{centre} {under}."), caption.to_string(), scope.clone().unwrap_or_default()].join(" ").trim_end().to_string();
        let travels = scanned.is_some().then(|| egui::Id::unique(("plan-ring", Arc::as_ptr(draft) as usize)));
        let ring = Ring { parts: scanned.map(|s| s.parts).unwrap_or_default(), slices, held, centre, under, name, scene: super::kit::disk::Scene::Asked, large: true, ..Default::default() };
        Some(Beside { ring, travels, wide: false, secs: TRAVEL, counts: None })
    }
}

/// The line that says how many items stay where they are, under a drafted plan's title.
fn stays(ui: &mut egui::Ui, lang: Lang, d: Density, planned: &Planned, left_out: usize) {
    if let Some(line) = approval::stays_said(lang, planned.draft.plan.items.len() - planned.movable + left_out) {
        let p = Palette::of(ui);
        gap(ui, air(ui, d).between);
        ui.add(egui::Label::new(Text::Lead.rich(d, line).color(p.amber)).wrap());
    }
}

/// The last scan, if there is one.
fn loaded(core: &AppCore) -> Option<Loaded> {
    let s = core.shared.lock().unwrap();
    s.space.loaded.clone()
}

fn draft_button(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, enabled: bool) {
    ui.add_space(8.0);
    if ui.add_enabled(enabled, Button { large: true, ..Button::new(Kind::Primary, Icon::List, lang.t(Msg::AppDraftPlan), d) }).clicked() {
        core.start_draft();
    }
}

/// The ring of the approved request beside its running act: as it asked, and still. Its name
/// says what is being done. A request with nothing to move had none.
fn still(lang: Lang, run: &Running) -> Option<Beside> {
    actable(&run.plan).next()?;
    let (mut ring, _, scope) = approval::ring_of(lang, &run.plan, run.purge_now, &run.snapshot, &run.act);
    let doing = lang.t(match run.act {
        Act::Move { .. } => Msg::AppRunningMove,
        _ => Msg::AppRunningDelete,
    });
    let name = [format!("{doing}. {} {}.", ring.centre, ring.under), scope.clone().unwrap_or_default()].join(" ");
    ring.name = name.trim_end().to_string();
    Some(Beside { ring, travels: None, wide: false, secs: TRAVEL, counts: None })
}

/// The page while an approved act runs: what it does, to how much, and for how long so far.
/// How far it got is not known, and no act is offered.
fn running(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, act: &Act, secs: u64) {
    let p = Palette::of(ui);
    let up_to = |freed: u64| lang.fmt(Msg::AppFreedUpTo, &[("size", &fmt::bytes(lang, freed))]);
    let (heading, items, figure, rest) = match act {
        Act::Move { items, bytes, .. } => (Msg::AppRunningMove, *items, fmt::bytes(lang, *bytes), 0),
        Act::Delete { items, freed, .. } => (Msg::AppRunningDelete, *items, up_to(*freed), 0),
        Act::DeleteSome { delete, items, freed, .. } => (Msg::AppRunningDelete, *items, up_to(*freed), items - delete),
        // No request approves these: they are the quarantine screen's.
        Act::Restore { .. } | Act::DeleteHeld { .. } => return,
    };
    title(ui, d, lang.t(heading));
    let items = match items {
        1 => lang.t(Msg::AppCardItemOne).to_string(),
        n => lang.fmt(Msg::AppCardItems, &[("n", &n.to_string())]),
    };
    sentence(ui, d, &format!("{items}  \u{b7}  {figure}"));
    if rest > 0 {
        sentence(ui, d, &approval::counted(lang, rest, Msg::AppRestMovesOne, Msg::AppRestMoves));
    }
    sentence(ui, d, lang.t(Msg::AppRunningGoesOn));
    ui.add(egui::Label::new(Text::Strong.rich(d, lang.fmt(Msg::AppChangingFor, &[("secs", &secs.to_string())])).color(p.text)).wrap());
    ui.add_space(8.0);
    another(ui, lang, core, d, false);
}

fn another(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, enabled: bool) {
    if ui.add_enabled(enabled, Button { large: true, ..Button::new(Kind::Quiet, Icon::List, lang.t(Msg::AppDraftAnother), d) }).clicked() {
        core.start_draft();
    }
}

/// One of the two acts.
struct Way {
    icon: Icon,
    ink: Color32,
    tint: Tint,
    edge: f32,
    says: String,
    /// Deleting is outlined, not filled: the two acts have one calm order.
    kind: Kind,
    name: Msg,
    short: Msg,
    enabled: bool,
    purge: bool,
}

/// The two acts apart: two cards of the same size, each with one line and its button.
fn acts(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, planned: &Planned) {
    let p = Palette::of(ui);
    if planned.movable == 0 {
        ui.add(egui::Label::new(Text::Lead.rich(d, lang.t(Msg::AppTitleNothing)).color(p.amber)).wrap());
        return;
    }
    let (moves, deletes, can_delete) = says(lang, &planned.act);
    let ways = [
        Way {
            icon: Icon::Package,
            ink: p.amber,
            tint: p.amber_card,
            edge: 1.0,
            says: moves,
            kind: Kind::Primary,
            name: Msg::AppApplyPlan,
            short: Msg::AppApplyMoveShort,
            enabled: true,
            purge: false,
        },
        Way {
            icon: Icon::Trash,
            ink: p.red,
            tint: p.red_card,
            edge: 2.0,
            says: deletes,
            kind: Kind::Outlined,
            name: Msg::AppApplyPurgeNow,
            short: Msg::AppApplyDeleteShort,
            enabled: can_delete,
            purge: true,
        },
    ];
    let gap = d.pick(12.0, 8.0, 4.0);
    let pad = d.pick(vec2(14.0, 10.0), vec2(8.0, 6.0), vec2(6.0, 4.0));
    // A full-size window has the short word on the button, a small one the act's whole name.
    let button = |w: &Way| {
        let label = if d == Density::Regular { w.short } else { w.name };
        Button { name: Some(lang.t(w.name)), large: true, ..Button::new(w.kind, w.icon, lang.t(label), d) }
    };
    // Side by side where both fit.
    let fits = |w: &Way, inner: f32| {
        let line = ui.painter().layout_no_wrap(w.says.clone(), Text::Bar.font(d), p.text).size().x + 22.0;
        line.max(button(w).measure(ui, f32::INFINITY).x) <= inner
    };
    let half = ((ui.available_width() - gap) / 2.0).floor() - 2.0 * pad.x;
    let across = if ways.iter().all(|w| fits(w, half)) { 2 } else { 1 };
    let width = ((ui.available_width() - gap * (across as f32 - 1.0)) / across as f32).floor();
    let inner = width - 2.0 * pad.x;
    let button_height = Button::base_height(d);
    let laid: Vec<_> = ways.iter().map(|w| ui.painter().layout(w.says.clone(), Text::Bar.font(d), p.text, inner - 22.0)).collect();
    let between = d.pick(8.0, 4.0, 2.0);
    let height = (laid.iter().map(|h| h.size().y).fold(0.0, f32::max) + button_height + between + 2.0 * pad.y).ceil();
    let mut laid = laid.into_iter();
    for (row, pair) in ways.chunks(across).enumerate() {
        if row > 0 {
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
        for (i, (w, line)) in pair.iter().zip(&mut laid).enumerate() {
            let card = Rect::from_min_size(pos2(rect.left() + i as f32 * (width + gap), rect.top()), vec2(width, height));
            ui.painter().rect(card, d.pick(12.0, 8.0, 6.0), w.tint.fill, Stroke::new(w.edge, w.tint.edge), StrokeKind::Inside);
            let at = card.min + pad;
            w.icon.paint(ui.painter(), pos2(at.x + 8.0, at.y + cap_middle(ui.painter(), Text::Bar.font(d))), 16.0, w.ink);
            let line_rect = Rect::from_min_size(pos2(at.x + 22.0, at.y), line.size() + vec2(1.0, 0.0));
            ui.new_child(egui::UiBuilder::new().max_rect(line_rect).layout(egui::Layout::top_down(egui::Align::Min))).add(egui::Label::new(line));
            let mut button = button(w);
            let size = button.measure(ui, inner);
            button.size = Some(size);
            let low = Rect::from_min_size(pos2(at.x, card.bottom() - pad.y - size.y), size);
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("way", w.purge)).max_rect(low));
            let response = child.add_enabled(w.enabled, button);
            if response.clicked() && !second_click(&child, &response) {
                core.start_human_apply(w.purge);
            }
        }
    }
}

/// How many items the draft holds, and how many of them no act touches.
fn count_line(lang: Lang, planned: &Planned) -> String {
    let n = planned.draft.plan.items.len();
    let stay = n - planned.movable;
    if stay == 0 {
        return match n {
            1 => lang.t(Msg::AppPlanCountOne).to_string(),
            n => lang.fmt(Msg::AppPlanCount, &[("n", &n.to_string())]),
        };
    }
    let items = match n {
        1 => lang.t(Msg::AppCardItemOne).to_string(),
        n => lang.fmt(Msg::AppCardItems, &[("n", &n.to_string())]),
    };
    match stay {
        1 => lang.fmt(Msg::AppPlanCountStaysOne, &[("items", &items)]),
        k => lang.fmt(Msg::AppPlanCountStays, &[("items", &items), ("k", &k.to_string())]),
    }
}

/// What each act would do with a plan, in the one line of its card: (move, delete, whether it
/// may delete at all). `deleting` is the act of deleting it right away.
fn says(lang: Lang, deleting: &Act) -> (String, String, bool) {
    let (deletes, can) = match *deleting {
        Act::Delete { freed, .. } => (lang.fmt(Msg::AppPlanShortDelete, &[("size", &fmt::bytes(lang, freed))]), true),
        Act::DeleteSome { delete, items, .. } => {
            (lang.fmt(Msg::AppPlanShortDeleteSome, &[("d", &delete.to_string()), ("n", &items.to_string())]), true)
        }
        _ => (lang.t(Msg::AppPlanDeleteNone).to_string(), false),
    };
    (lang.t(Msg::AppPlanShortMove).into(), deletes, can)
}

#[cfg(test)]
#[path = "plan_tests.rs"]
pub(super) mod tests;
