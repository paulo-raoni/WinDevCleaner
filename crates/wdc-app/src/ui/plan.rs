//! "Plan": the open request when one waits, else the last result or the drafted plan.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, pos2, vec2, Color32, Rect, Stroke, StrokeKind};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Draft, Plan};
use wdc_core::scan::ScanReport;

use super::approval::{self, RING, RING_FROM, TRAVEL};
use super::decide::Scroll;
use super::kit::disk::{Ring, Slice};
use super::kit::palette::Tint;
use super::kit::widgets::{cap_middle, focus_ring, middle, Button, Kind};
use super::kit::{self, motion, Density, Icon, Palette, Text};
use super::list;
use super::result;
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
    around: Option<Around>,
    /// The ring of the last scan alone.
    scanned: Option<Alone>,
    result: result::Screen,
}

/// Where each row of each item was drawn: (item, row, rectangle).
pub(super) type Rows = Vec<(usize, usize, egui::Rect)>;

/// The ring beside a page, with what is written under it.
pub(super) struct Beside {
    pub ring: Ring,
    pub caption: String,
    pub scope: Option<String>,
    /// Names the slice's one journey.
    pub travels: Option<egui::Id>,
    /// Beside a short text the ring takes more room.
    pub wide: bool,
    /// The seconds of that journey.
    pub secs: f64,
    /// The centre counts along with it, from one figure of bytes to another. The ring's name has
    /// the figure it ends at from the first frame.
    pub counts: Option<(u64, u64, Lang)>,
}

/// The widest the ring's column grows beside a short text, and its share of the area.
const RING_WIDE: f32 = 456.0;
const RING_SHARE: f32 = 0.43;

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
    if let Some(b) = beside.filter(|_| area.width() >= RING_FROM.x && area.height() >= RING_FROM.y) {
        let width = if b.wide { (area.width() * RING_SHARE).clamp(RING, RING_WIDE) } else { RING };
        let stage = Rect::from_min_size(area.min, vec2(width, area.height()));
        rest.min.x = stage.right() + 28.0;
        // Without a journey, the ring is at once as it ends.
        let travel = b.travels.map_or(1.0, |id| motion::progress(ui, id, core.platform.read().motion(), b.secs));
        let mut ring = b.ring;
        if let Some((from, to, lang)) = b.counts.filter(|_| travel < 1.0) {
            ring.centre = fmt::bytes(lang, motion::count(from, to, travel));
        }
        approval::stage(ui, &ring, &b.caption, b.scope, travel, stage);
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(rest), |ui| {
        scroll.list(ui, id, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            column(ui, d);
            ui.add_space(8.0);
        });
    });
}

/// The large title of a page.
pub(super) fn title(ui: &mut egui::Ui, d: Density, text: &str) {
    kit::text::title(ui, d, text, Default::default());
}

/// A sentence under a title.
pub(super) fn sentence(ui: &mut egui::Ui, d: Density, text: &str) {
    let p = Palette::of(ui);
    ui.add(egui::Label::new(Text::Body.rich(d, text).color(p.text_2)).wrap());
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
        let (drafting, draft, last, newer) = {
            let s = core.shared.lock().unwrap();
            let last = s.approval.last_apply.clone();
            let newer = last.as_ref().zip(s.plan.after.as_ref()).is_some_and(|(a, b)| Arc::ptr_eq(a, b));
            (s.plan.drafting > 0, s.plan.draft.clone(), last, newer)
        };
        if let Some((run, secs)) = core.running() {
            let beside = still(lang, &run);
            page(ui, core, &mut self.list, 4, beside, |ui, d| running(ui, lang, core, d, &run.act, secs));
            // For the seconds: nothing moves.
            ui.ctx().request_repaint_after(Duration::from_secs(1));
            return;
        }
        if let Some(report) = last {
            self.result.show(ui, lang, core, &mut self.list, report, newer);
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
        let beside = self.beside(lang, core, &draft);
        let id = Arc::as_ptr(&draft) as u64;
        self.rows.prepare(lang, 0, &draft, || approval::entries(&draft.plan));
        let motion = core.platform.read().motion();
        let rows = &mut self.rows;
        page(ui, core, &mut self.list, id, beside, |ui, d| {
            let plan = &draft.plan;
            if plan.items.is_empty() {
                title(ui, d, lang.t(Msg::CliPlanEmpty));
                another(ui, lang, core, d, true);
            } else {
                let heading = match actable(plan).next() {
                    Some(_) => lang.fmt(Msg::AppPlanCanFree, &[("size", &fmt::bytes(lang, can_free(plan)))]),
                    None => lang.t(Msg::AppPlanCanFreeNothing).into(),
                };
                title(ui, d, &heading);
                ui.horizontal_wrapped(|ui| {
                    ui.set_row_height(d.pick(28.0, 24.0, 22.0));
                    let count = count_line(lang, d, plan);
                    sentence(ui, d, &count);
                    if d != Density::Tiny {
                        another(ui, lang, core, d, true);
                    }
                });
                ui.add_space(d.pick(8.0, 4.0, 2.0));
                acts(ui, lang, core, d, plan);
                // The smallest window has the two acts first.
                if d == Density::Tiny {
                    another(ui, lang, core, d, true);
                }
                let how = list::Draw { d, paths: false, seen: None, enter: Some(motion), whole: false };
                approval::items(ui, lang, d, rows, plan.items.len(), Msg::AppPlanWhole, how);
            }
            approval::left_out(ui, lang, d, &draft.not_included);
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
        let ring = Ring { parts: scanned.parts, slices: vec![], held, centre, under, name, scene: super::kit::disk::Scene::Asked, ..Default::default() };
        Some(Beside { ring, caption: String::new(), scope: None, travels: None, wide: true, secs: TRAVEL, counts: None })
    }

    /// The ring of what the plan can move, within the last scan where that holds all of it.
    fn beside(&mut self, lang: Lang, core: &Arc<AppCore>, draft: &Arc<Draft>) -> Option<Beside> {
        let items: Vec<_> = actable(&draft.plan).collect();
        if items.is_empty() {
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
        let bytes = sum(items.iter().map(|i| i.bytes_on_disk));
        let (slices, caption, scope) = match &scanned {
            Some(s) => (
                vec![Slice { bytes, delete: false }],
                lang.t(Msg::AppPlanRingCaption),
                Some(lang.fmt(Msg::AppRingOfScan, &[("size", &fmt::bytes(lang, s.bytes))])),
            ),
            None => (items.iter().map(|i| Slice { bytes: i.bytes_on_disk, delete: false }).collect(), lang.t(Msg::AppRingPlanOnly), None),
        };
        // The figure of the title.
        let (centre, under) = (fmt::bytes(lang, can_free(&draft.plan)), lang.t(Msg::AppPlanRingUnder).to_string());
        let name = [format!("{centre} {under}."), caption.to_string(), scope.clone().unwrap_or_default()].join(" ").trim_end().to_string();
        let travels = scanned.is_some().then(|| egui::Id::unique(("plan-ring", Arc::as_ptr(draft) as usize)));
        let ring = Ring { parts: scanned.map(|s| s.parts).unwrap_or_default(), slices, held, centre, under, name, scene: super::kit::disk::Scene::Asked, ..Default::default() };
        Some(Beside { ring, caption: caption.to_string(), scope, travels, wide: false, secs: TRAVEL, counts: None })
    }
}

/// What deleting what the plan can act on is expected to free.
fn can_free(plan: &Plan) -> u64 {
    sum(actable(plan).map(|i| i.expected_freed_bytes))
}

/// The last scan, if there is one.
fn loaded(core: &AppCore) -> Option<Loaded> {
    let s = core.shared.lock().unwrap();
    s.space.loaded.clone()
}

fn draft_button(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, enabled: bool) {
    ui.add_space(8.0);
    if ui.add_enabled(enabled, Button::new(Kind::Primary, Icon::List, lang.t(Msg::AppDraftPlan), d)).clicked() {
        core.start_draft();
    }
}

/// The ring of the approved request beside its running act: as it asked, and still. Its name
/// says what is being done. A request with nothing to move had none.
fn still(lang: Lang, run: &Running) -> Option<Beside> {
    actable(&run.plan).next()?;
    let (mut ring, caption, scope) = approval::ring_of(lang, &run.plan, run.purge_now, &run.snapshot, &run.act);
    let doing = lang.t(match run.act {
        Act::Move { .. } => Msg::AppRunningMove,
        _ => Msg::AppRunningDelete,
    });
    let name = [format!("{doing}. {} {}.", ring.centre, ring.under), scope.clone().unwrap_or_default()].join(" ");
    ring.name = name.trim_end().to_string();
    Some(Beside { ring, caption: caption.to_string(), scope, travels: None, wide: true, secs: TRAVEL, counts: None })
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
    if ui.add_enabled(enabled, Button::new(Kind::Quiet, Icon::List, lang.t(Msg::AppDraftAnother), d)).clicked() {
        core.start_draft();
    }
}

/// One of the two acts.
struct Way {
    icon: Icon,
    ink: Color32,
    tint: Tint,
    edge: f32,
    title: Msg,
    says: String,
    /// Deleting is outlined, not filled: the two acts have one calm order.
    kind: Kind,
    button: Msg,
    name: Msg,
    enabled: bool,
    purge: bool,
}

/// What each act would do with this plan, in the words of its card: (move, delete).
fn says(lang: Lang, plan: &Plan) -> (String, String, bool) {
    let size = |b: u64| fmt::bytes(lang, b);
    // What neither act touches.
    let stay = match plan.items.len() - actable(plan).count() {
        0 => String::new(),
        1 => format!(" {}", lang.t(Msg::AppPlanStayOne)),
        n => format!(" {}", lang.fmt(Msg::AppPlanStay, &[("n", &n.to_string())])),
    };
    let moves = format!("{}{stay}", lang.t(Msg::AppPlanMoveDetail));
    let (deletes, can) = match Act::for_plan(plan, true) {
        Act::Delete { freed, .. } => (format!("{}{stay}", lang.fmt(Msg::AppPlanDeleteDetail, &[("size", &size(freed))])), true),
        Act::DeleteSome { delete, items, freed, .. } => {
            let numbers = [("d", delete.to_string()), ("n", items.to_string()), ("size", size(freed))];
            let numbers: Vec<(&str, &str)> = numbers.iter().map(|(k, v)| (*k, v.as_str())).collect();
            let msg = if items - delete == 1 { Msg::AppPlanDeleteSomeOneDetail } else { Msg::AppPlanDeleteSomeDetail };
            (format!("{}{stay}", lang.fmt(msg, &numbers)), true)
        }
        _ => (lang.t(Msg::AppPlanDeleteNone).to_string(), false),
    };
    (moves, deletes, can)
}

/// How many items the draft holds. A small window says here how many of them no act touches,
/// which the cards of a full-size one say each.
fn count_line(lang: Lang, d: Density, plan: &Plan) -> String {
    let n = plan.items.len();
    let stay = n - actable(plan).count();
    if d == Density::Regular || stay == 0 {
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

/// What each act would do with this plan, in the one line of a small window's card.
fn short_says(lang: Lang, plan: &Plan) -> (String, String) {
    let deletes = match Act::for_plan(plan, true) {
        Act::Delete { freed, .. } => lang.fmt(Msg::AppPlanShortDelete, &[("size", &fmt::bytes(lang, freed))]),
        Act::DeleteSome { delete, items, .. } => {
            lang.fmt(Msg::AppPlanShortDeleteSome, &[("d", &delete.to_string()), ("n", &items.to_string())])
        }
        _ => lang.t(Msg::AppPlanDeleteNone).to_string(),
    };
    (lang.t(Msg::AppPlanShortMove).into(), deletes)
}

/// The two acts apart: two cards of the same size, each with its button.
fn acts(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, plan: &Plan) {
    let p = Palette::of(ui);
    if actable(plan).next().is_none() {
        ui.add(egui::Label::new(Text::Strong.rich(d, lang.t(Msg::AppTitleNothing)).color(p.amber)).wrap());
        return;
    }
    let small = d != Density::Regular;
    let (mut moves, mut deletes, can_delete) = says(lang, plan);
    if small {
        (moves, deletes) = short_says(lang, plan);
    }
    let ways = [
        Way {
            icon: Icon::Package,
            ink: p.amber,
            tint: p.amber_card,
            edge: 1.0,
            title: Msg::AppPlanMove,
            says: moves,
            kind: Kind::Primary,
            button: Msg::AppApplyMoveShort,
            name: Msg::AppApplyPlan,
            enabled: true,
            purge: false,
        },
        Way {
            icon: Icon::Trash,
            ink: p.red,
            tint: p.red_card,
            edge: 2.0,
            title: Msg::AppPlanDelete,
            says: deletes,
            kind: Kind::Danger,
            button: Msg::AppApplyDeleteShort,
            name: Msg::AppApplyPurgeNow,
            enabled: can_delete,
            purge: true,
        },
    ];
    let gap = d.pick(12.0, 8.0, 4.0);
    let pad = d.pick(vec2(14.0, 12.0), vec2(8.0, 6.0), vec2(6.0, 4.0));
    // In a small window a card says one line, with its icon, over a button with the act's whole
    // name: side by side where both fit.
    let label = |w: &Way| lang.t(if small { w.name } else { w.button });
    let fits = |w: &Way, inner: f32| {
        let line = ui.painter().layout_no_wrap(w.says.clone(), Text::Strong.font(d), p.text).size().x + 22.0;
        let button = Button::new(w.kind, w.icon, label(w), d).measure(ui, f32::INFINITY).x;
        line.max(button) <= inner
    };
    let half = ((ui.available_width() - gap) / 2.0).floor() - 2.0 * pad.x;
    let side_by_side = if small { ways.iter().all(|w| fits(w, half)) } else { ui.available_width() >= 420.0 };
    let across = if side_by_side { 2 } else { 1 };
    let width = ((ui.available_width() - gap * (across as f32 - 1.0)) / across as f32).floor();
    let inner = width - 2.0 * pad.x;
    let button_height = Button::base_height(d);
    let laid: Vec<_> = ways
        .iter()
        .map(|w| {
            // A small window's one line stands where the heading does.
            let (heading, font) = if small { (w.says.as_str(), Text::Strong) } else { (lang.t(w.title), Text::Heading) };
            let heading = ui.painter().layout(heading.to_string(), font.font(d), p.text, inner - 22.0);
            let says = (!small).then(|| ui.painter().layout(w.says.clone(), Text::Small.font(d), p.text_2, inner));
            (heading, says)
        })
        .collect();
    let between = d.pick(8.0, 4.0, 2.0);
    let says_height = |s: &Option<Arc<egui::Galley>>| s.as_ref().map_or(0.0, |s| s.size().y + between);
    let height = laid.iter().map(|(h, s)| h.size().y + says_height(s)).fold(0.0, f32::max) + button_height + between + 2.0 * pad.y;
    let height = height.ceil();
    let mut laid = laid.into_iter();
    for (row, pair) in ways.chunks(across).enumerate() {
        if row > 0 {
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
        for (i, (w, (heading, says))) in pair.iter().zip(&mut laid).enumerate() {
            let card = Rect::from_min_size(pos2(rect.left() + i as f32 * (width + gap), rect.top()), vec2(width, height));
            ui.painter().rect(card, d.pick(12.0, 8.0, 6.0), w.tint.fill, Stroke::new(w.edge, w.tint.edge), StrokeKind::Inside);
            let at = card.min + pad;
            w.icon.paint(ui.painter(), pos2(at.x + 8.0, at.y + cap_middle(ui.painter(), Text::Heading.font(d))), 16.0, w.ink);
            let mut put = |rect: Rect, galley: Arc<egui::Galley>| {
                ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min))).add(egui::Label::new(galley));
            };
            let heading_rect = Rect::from_min_size(pos2(at.x + 22.0, at.y), heading.size() + vec2(1.0, 0.0));
            put(heading_rect, heading);
            if let Some(says) = says {
                put(Rect::from_min_size(pos2(at.x, heading_rect.bottom() + between), vec2(inner, says.size().y)), says);
            }
            let mut button = Button { name: Some(lang.t(w.name)), ..Button::new(w.kind, w.icon, label(w), d) };
            let size = button.measure(ui, inner);
            button.size = Some(size);
            let low = Rect::from_min_size(pos2(at.x, card.bottom() - pad.y - size.y), size);
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("way", w.purge)).max_rect(low));
            let response = if w.purge { child.add_enabled(w.enabled, Outlined(button)) } else { child.add_enabled(w.enabled, button) };
            if response.clicked() {
                core.start_human_apply(w.purge);
            }
        }
    }
}

/// The kit's button, outlined in the danger colour with danger text and nothing filled: it sits
/// on the red card, whose fill is what its text is read against. Its size is the kit's.
struct Outlined<'a>(Button<'a>);

impl egui::Widget for Outlined<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        const ICON: f32 = 16.0;
        const GAP: f32 = 8.0;
        let b = self.0;
        let p = Palette::of(ui);
        let size = b.size.unwrap_or_else(|| b.measure(ui, ui.available_width()));
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, ui.is_enabled(), b.name.unwrap_or(b.text)));
        if !ui.is_rect_visible(rect) {
            return response;
        }
        // Hovered or pressed, the outline is heavier and the focus colour.
        let hovered = response.hovered() && ui.is_enabled();
        let edge = if hovered { Stroke::new(2.0, p.focus) } else { Stroke::new(1.5, p.red) };
        let painter = ui.painter();
        painter.rect(rect, 8.0, Color32::TRANSPARENT, edge, StrokeKind::Inside);
        let font = Text::Strong.font(b.density);
        // As much room as `measure` left beside the icon.
        let text = painter.layout(b.text.to_string(), font.clone(), p.red, (rect.width() - ICON - 2.0 * GAP).max(1.0));
        let left = rect.center().x - (ICON + GAP + text.size().x) / 2.0;
        let top = rect.center().y - text.size().y / 2.0;
        b.icon.paint(painter, pos2(left + ICON / 2.0, top + middle(painter, font, text.size().y)), ICON, p.red);
        painter.galley(pos2(left + ICON + GAP, top), text, p.red);
        focus_ring(ui, &response);
        response
    }
}

#[cfg(test)]
#[path = "plan_tests.rs"]
pub(super) mod tests;
