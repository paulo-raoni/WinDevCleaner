//! "Plan": the approval card when one waits, the last result and the drafted plan.

use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::approval;
use super::shared::{rule_of, RED};
use crate::core::AppCore;

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    /// "Plan": the approval card when one waits, else the drafted plan and the last result.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let card = {
                let s = core.shared.lock().unwrap();
                s.approval.approval.as_ref().map(|a| (a.plan.clone(), a.purge_now, a.agent.clone(), a.hello, a.busy, a.error.clone(), a.id))
            };
            if let Some(card) = card {
                approval::card(ui, lang, core, card);
            }

            let (draft, last, busy) = {
                let s = core.shared.lock().unwrap();
                (s.plan.draft.clone(), s.approval.last_apply.clone(), s.approval.approval.is_some())
            };
            if let Some(r) = last {
                approval::result(ui, lang, &r);
            }
            if !busy && ui.button(lang.t(Msg::AppDraftPlan)).clicked() {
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
                        plan_items(ui, lang, &d.plan);
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.add_enabled(!busy, egui::Button::new(lang.t(Msg::AppApplyPlan))).clicked() {
                                core.start_human_apply(false);
                            }
                            if ui.add_enabled(!busy, egui::Button::new(lang.t(Msg::AppApplyPurgeNow))).clicked() {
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

/// The items of a plan, each with its rule and evidence: what the person approves.
pub(super) fn plan_items(ui: &mut egui::Ui, lang: Lang, plan: &wdc_core::plan::Plan) {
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
    for i in &plan.items {
        ui.add_space(4.0);
        ui.label(RichText::new(&i.path).monospace());
        let rule = rule_of(&i.rule_id);
        let title = rule.as_ref().map(|r| r.title(lang).to_string()).unwrap_or_else(|| i.rule_id.clone());
        ui.label(format!(
            "{}  ·  {}  ·  {}  ·  {}",
            fmt::bytes(i.bytes_on_disk),
            lang.fmt(Msg::CliPlanFrees, &[("size", &fmt::bytes(i.expected_freed_bytes))]),
            title,
            i.class.text(lang)
        ));
        if let Some(r) = &rule {
            ui.label(RichText::new(lang.fmt(Msg::ExplainEvidence, &[("text", r.evidence(lang))])).weak());
            ui.label(RichText::new(lang.fmt(Msg::ExplainCost, &[("text", r.cost(lang))])).weak());
        }
    }
}
