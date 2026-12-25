//! "Plan": the open request when one waits, else the last result or the drafted plan.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Rect, Stroke, StrokeKind};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Draft, Plan};
use wdc_core::scan::ScanReport;

use super::approval::{self, RING, RING_FROM, TRAVEL};
use super::decide::Scroll;
use super::kit::disk::{Ring, Slice};
use super::kit::palette::Tint;
use super::kit::widgets::{cap_middle, Button, Kind};
use super::kit::{motion, Density, Icon, Palette, Text};
use super::result;
use crate::core::act::{actable, on_disk, sum, Act};
use crate::core::notice::shown_path;
use crate::core::snapshot::Scanned;
use crate::core::{AppCore, Loaded, Snapshot};

/// What the drafted plan's ring was worked out from, and what came of it.
struct Around {
    draft: Arc<Draft>,
    scan: Option<Arc<ScanReport>>,
    scanned: Option<Scanned>,
}

#[derive(Default)]
pub(super) struct Screen {
    /// The open request's list.
    scroll: Scroll,
    /// The list of the drafted plan or of the result.
    list: Scroll,
    around: Option<Around>,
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
}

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
        let stage = Rect::from_min_size(area.min, vec2(RING, area.height()));
        rest.min.x = stage.right() + 28.0;
        let travel = b.travels.map_or(0.0, |id| motion::progress(ui, id, core.platform.read().motion(), TRAVEL));
        approval::stage(ui, &b.ring, &b.caption, b.scope, travel, stage);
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
    let p = Palette::of(ui);
    ui.add(egui::Label::new(Text::Title.rich(d, text).color(p.text)).wrap());
}

/// A sentence under a title.
pub(super) fn sentence(ui: &mut egui::Ui, d: Density, text: &str) {
    let p = Palette::of(ui);
    ui.add(egui::Label::new(Text::Body.rich(d, text).color(p.text_2)).wrap());
}

impl Screen {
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
            approval::request(ui, lang, core, &mut self.scroll, card, area);
            return;
        }
        let (drafting, draft, last, newer) = {
            let s = core.shared.lock().unwrap();
            let last = s.approval.last_apply.clone();
            let newer = last.as_ref().zip(s.plan.after.as_ref()).is_some_and(|(a, b)| Arc::ptr_eq(a, b));
            (s.plan.drafting > 0, s.plan.draft.clone(), last, newer)
        };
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
            None => page(ui, core, &mut self.list, 2, None, |ui, d| {
                title(ui, d, lang.t(Msg::AppPlanNoneTitle));
                sentence(ui, d, lang.t(Msg::AppPlanNone));
                draft_button(ui, lang, core, d, true);
            }),
            Some(Err(e)) => page(ui, core, &mut self.list, 3, None, |ui, d| {
                let p = Palette::of(ui);
                title(ui, d, lang.t(Msg::AppPlanFailed));
                ui.add(egui::Label::new(Text::Body.rich(d, shown_path(&e)).color(p.red)).wrap());
                sentence(ui, d, lang.t(Msg::AppPlanFailedDo));
                draft_button(ui, lang, core, d, true);
            }),
            Some(Ok(draft)) => self.drafted(ui, lang, core, draft),
        }
    }

    fn drafted(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, draft: Arc<Draft>) {
        let beside = self.beside(lang, core, &draft);
        let id = Arc::as_ptr(&draft) as u64;
        page(ui, core, &mut self.list, id, beside, |ui, d| {
            let plan = &draft.plan;
            if plan.items.is_empty() {
                title(ui, d, lang.t(Msg::CliPlanEmpty));
                another(ui, lang, core, d);
            } else {
                let n = plan.items.len();
                title(ui, d, &lang.fmt(Msg::AppPlanIn, &[("size", &fmt::bytes(on_disk(plan)))]));
                ui.horizontal_wrapped(|ui| {
                    ui.set_row_height(d.pick(28.0, 24.0, 22.0));
                    let count = match n {
                        1 => lang.t(Msg::AppPlanCountOne).to_string(),
                        n => lang.fmt(Msg::AppPlanCount, &[("n", &n.to_string())]),
                    };
                    sentence(ui, d, &count);
                    another(ui, lang, core, d);
                });
                ui.add_space(d.pick(8.0, 4.0, 2.0));
                acts(ui, lang, core, d, plan);
                approval::items(ui, lang, d, plan, Msg::AppPlanWhole, &mut Vec::new());
            }
            approval::left_out(ui, lang, d, &draft.not_included);
        });
    }

    /// The ring of what the plan can move, within the last scan where that holds all of it.
    fn beside(&mut self, lang: Lang, core: &Arc<AppCore>, draft: &Arc<Draft>) -> Option<Beside> {
        let items: Vec<_> = actable(&draft.plan).collect();
        if items.is_empty() {
            return None;
        }
        let loaded = core
            .shared
            .lock()
            .unwrap()
            .space
            .loaded
            .as_ref()
            .map(|l| Loaded { report: l.report.clone(), children: l.children.clone() });
        let scan = loaded.as_ref().map(|l| l.report.clone());
        let same = |a: &Around| {
            Arc::ptr_eq(&a.draft, draft)
                && match (&a.scan, &scan) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    (a, b) => a.is_none() && b.is_none(),
                }
        };
        if !self.around.as_ref().is_some_and(same) {
            // Once for a draft and a scan: it reads the quarantine's list.
            let held = wdc_core::quarantine::list(core.data_dir());
            let scanned = Snapshot::of(&draft.plan, None, loaded.as_ref(), &held).scanned.filter(|s| !s.parts.is_empty());
            self.around = Some(Around { draft: draft.clone(), scan: scan.clone(), scanned });
        }
        let scanned = self.around.as_ref().and_then(|a| a.scanned.clone());
        let bytes = sum(items.iter().map(|i| i.bytes_on_disk));
        let (slices, caption, scope) = match &scanned {
            Some(s) => (
                vec![Slice { bytes, delete: false }],
                lang.t(Msg::AppPlanRingCaption),
                Some(lang.fmt(Msg::AppRingOfScan, &[("size", &fmt::bytes(s.bytes))])),
            ),
            None => (items.iter().map(|i| Slice { bytes: i.bytes_on_disk, delete: false }).collect(), lang.t(Msg::AppRingPlanOnly), None),
        };
        let (centre, under) = (fmt::bytes(bytes), lang.t(Msg::AppPlanRingUnder).to_string());
        let name = [format!("{centre} {under}."), caption.to_string(), scope.clone().unwrap_or_default()].join(" ").trim_end().to_string();
        let travels = scanned.is_some().then(|| egui::Id::unique(("plan-ring", Arc::as_ptr(draft) as usize)));
        let ring = Ring { parts: scanned.map(|s| s.parts).unwrap_or_default(), slices, centre, under, name };
        Some(Beside { ring, caption: caption.to_string(), scope, travels })
    }
}

fn draft_button(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, enabled: bool) {
    ui.add_space(8.0);
    if ui.add_enabled(enabled, Button::new(Kind::Primary, Icon::List, lang.t(Msg::AppDraftPlan), d)).clicked() {
        core.start_draft();
    }
}

fn another(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density) {
    if ui.add(Button::new(Kind::Quiet, Icon::List, lang.t(Msg::AppDraftAnother), d)).clicked() {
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
    kind: Kind,
    button: Msg,
    name: Msg,
    enabled: bool,
    purge: bool,
}

/// What each act would do with this plan, in the words of its card: (move, delete).
fn says(lang: Lang, plan: &Plan) -> (String, String, bool) {
    let size = |b: u64| fmt::bytes(b);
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
            (format!("{}{stay}", lang.fmt(Msg::AppPlanDeleteSomeDetail, &numbers)), true)
        }
        _ => (lang.t(Msg::AppPlanDeleteNone).to_string(), false),
    };
    (moves, deletes, can)
}

/// The two acts apart: two cards of the same size, each with its button.
fn acts(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, plan: &Plan) {
    let p = Palette::of(ui);
    if actable(plan).next().is_none() {
        ui.add(egui::Label::new(Text::Strong.rich(d, lang.t(Msg::AppTitleNothing)).color(p.amber)).wrap());
        return;
    }
    let (moves, deletes, can_delete) = says(lang, plan);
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
    let across = if ui.available_width() >= 420.0 { 2 } else { 1 };
    let width = ((ui.available_width() - gap * (across as f32 - 1.0)) / across as f32).floor();
    let inner = width - 2.0 * pad.x;
    let button_height = Button::base_height(d);
    let laid: Vec<_> = ways
        .iter()
        .map(|w| {
            let heading = ui.painter().layout(lang.t(w.title).to_string(), Text::Heading.font(d), p.text, inner - 22.0);
            let says = ui.painter().layout(w.says.clone(), Text::Small.font(d), p.text_2, inner);
            (heading, says)
        })
        .collect();
    let between = d.pick(8.0, 4.0, 2.0);
    let height = laid.iter().map(|(h, s)| h.size().y + s.size().y).fold(0.0, f32::max) + button_height + 2.0 * between + 2.0 * pad.y;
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
            let says_rect = Rect::from_min_size(pos2(at.x, heading_rect.bottom() + between), vec2(inner, says.size().y));
            put(heading_rect, heading);
            put(says_rect, says);
            let mut button = Button { name: Some(lang.t(w.name)), ..Button::new(w.kind, w.icon, lang.t(w.button), d) };
            let size = button.measure(ui, inner);
            button.size = Some(size);
            let low = Rect::from_min_size(pos2(at.x, card.bottom() - pad.y - size.y), size);
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("way", w.purge)).max_rect(low));
            if child.add_enabled(w.enabled, button).clicked() {
                core.start_human_apply(w.purge);
            }
        }
    }
}

#[cfg(test)]
#[path = "plan_tests.rs"]
pub(super) mod tests;
