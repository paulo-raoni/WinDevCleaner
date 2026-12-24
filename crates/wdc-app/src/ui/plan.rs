//! "Plan": the approval card when one waits, the last result and the drafted plan.

use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::approval;
use super::decide::Scroll;
use super::shared::{rule_of, RED};
use crate::core::AppCore;

#[derive(Default)]
pub(super) struct Screen {
    scroll: Scroll,
}

impl Screen {
    #[cfg(test)]
    pub(super) fn bars(&self) -> (f32, f32) {
        self.scroll.bars()
    }

    #[cfg(test)]
    pub(super) fn list_height(&self) -> f32 {
        self.scroll.height()
    }

    /// "Plan": the open request alone when one waits, else the drafted plan and the last result.
    /// `area` is the central area, which the tabs may have widened past the window.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, area: egui::Rect) {
        let card = core.shared.lock().unwrap().approval.approval.clone();
        if let Some(card) = card {
            approval::request(ui, lang, core, &mut self.scroll, card, area);
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let (draft, last) = {
                let s = core.shared.lock().unwrap();
                (s.plan.draft.clone(), s.approval.last_apply.clone())
            };
            if let Some(r) = last {
                approval::result(ui, lang, &r);
            }
            if ui.button(lang.t(Msg::AppDraftPlan)).clicked() {
                core.start_draft();
            }
            match draft {
                None => {
                    ui.label(lang.t(Msg::AppPlanNone));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(RED));
                }
                Some(Ok(d)) => {
                    if d.plan.items.is_empty() {
                        ui.label(lang.t(Msg::CliPlanEmpty));
                    } else {
                        plan_items(ui, lang, &d.plan, None);
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button(lang.t(Msg::AppApplyPlan)).clicked() {
                                core.start_human_apply(false);
                            }
                            if ui.button(lang.t(Msg::AppApplyPurgeNow)).clicked() {
                                core.start_human_apply(true);
                            }
                        });
                    }
                    if !d.not_included.is_empty() {
                        ui.separator();
                        ui.label(RichText::new(lang.t(Msg::CliPlanNotIncluded)).strong());
                        for n in d.not_included.iter().take(50) {
                            let why: Vec<String> = n.why_not.iter().map(|w| w.text(lang)).collect();
                            ui.label(RichText::new(format!("{}  —  {}", n.path, why.join("; "))).weak());
                        }
                    }
                }
            }
        });
    }
}

/// Where each row of each item was drawn: (item, row, rectangle).
pub(super) type Rows = Vec<(usize, usize, egui::Rect)>;

/// The items of a plan, each with its rule and evidence: what the person approves. The rows are
/// path; size and rule; evidence; cost.
pub(super) fn plan_items(ui: &mut egui::Ui, lang: Lang, plan: &wdc_core::plan::Plan, mut rows: Option<&mut Rows>) {
    ui.label(
        RichText::new(lang.fmt(
            Msg::CliPlanHeader,
            &[
                ("hash", plan.short_hash()),
                ("n", &plan.items.len().to_string()),
                ("size", &fmt::bytes(plan.bytes_on_disk())),
                ("freed", &fmt::bytes(plan.expected_freed_bytes())),
                ("at", &wdc_core::time::rfc3339(plan.created_at * 1000)),
            ],
        ))
        .strong(),
    );
    for (n, i) in plan.items.iter().enumerate() {
        let mut row = |index: usize, response: egui::Response| {
            if let Some(rows) = rows.as_deref_mut() {
                rows.push((n, index, response.rect));
            }
        };
        ui.add_space(4.0);
        row(0, ui.label(RichText::new(&i.path).monospace()));
        let rule = rule_of(&i.rule_id);
        let title = rule.as_ref().map(|r| r.title(lang).to_string()).unwrap_or_else(|| i.rule_id.clone());
        let size = format!(
            "{}  ·  {}  ·  {}  ·  {}",
            fmt::bytes(i.bytes_on_disk),
            lang.fmt(Msg::CliPlanFrees, &[("size", &fmt::bytes(i.expected_freed_bytes))]),
            title,
            i.class.text(lang)
        );
        row(1, ui.label(size));
        if let Some(r) = &rule {
            row(2, ui.label(RichText::new(lang.fmt(Msg::ExplainEvidence, &[("text", r.evidence(lang))])).weak()));
            row(3, ui.label(RichText::new(lang.fmt(Msg::ExplainCost, &[("text", r.cost(lang))])).weak()));
        }
    }
}
