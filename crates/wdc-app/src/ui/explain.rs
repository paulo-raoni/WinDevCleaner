//! "Explain".

use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::shared::{green, orange, red, rule_text};
use crate::core::AppCore;

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    /// "Explain": the latest explanation, by the human's "?" or by an agent.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let e = core.shared.lock().unwrap().explain.explanation.clone();
        let Some(e) = e else {
            ui.label(lang.t(Msg::AppExplainNone));
            return;
        };
        super::kit::scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
            let kind = lang.t(match e.kind {
                "folder" => Msg::KindFolder,
                "file" => Msg::KindFile,
                "link" => Msg::KindLink,
                _ => Msg::KindMissing,
            });
            ui.label(RichText::new(lang.fmt(Msg::ExplainItem, &[("item", &e.item), ("kind", kind)])).strong().monospace());
            if e.exists {
                ui.label(e.size_line(lang));
                if let Some(partial) = e.partial_line(lang) {
                    ui.label(RichText::new(partial).color(orange(ui)));
                }
                ui.label(RichText::new(lang.fmt(Msg::ExplainFreed, &[("size", &fmt::bytes(e.expected_freed_bytes))])).strong());
            }
            for h in &e.hard_links {
                ui.label(lang.fmt(Msg::ExplainLinked, &[("size", &fmt::bytes(h.bytes_on_disk)), ("n", &h.links.to_string())]));
                for n in &h.names {
                    let out = if h.names_outside.contains(n) { format!("  {}", lang.t(Msg::ExplainOutside)) } else { String::new() };
                    ui.label(RichText::new(format!("    {n}{out}")).monospace());
                }
            }
            ui.separator();
            match &e.rule {
                None => {
                    ui.label(RichText::new(lang.t(Msg::ExplainUnknown)).color(orange(ui)));
                }
                Some(r) => {
                    let full = &r.full;
                    ui.label(
                        RichText::new(lang.fmt(
                            Msg::ExplainRule,
                            &[("title", full.title(lang)), ("class", r.class.text(lang)), ("action", r.action.text(lang))],
                        ))
                        .strong(),
                    );
                    if let wdc_core::rules::Origin::Local(file) = &r.origin {
                        ui.label(lang.fmt(Msg::ExplainLocalRuleNote, &[("file", file)]));
                    }
                    ui.label(rule_text(ui, &lang.fmt(Msg::ExplainEvidence, &[("text", full.evidence(lang))]), false));
                    ui.label(rule_text(ui, &lang.fmt(Msg::ExplainSource, &[("text", full.source(lang))]), true));
                    ui.label(rule_text(ui, &lang.fmt(Msg::ExplainCost, &[("text", full.cost(lang))]), false));
                    if let Some(how) = full.instructions(lang) {
                        ui.label(rule_text(ui, &lang.fmt(Msg::ExplainHow, &[("text", how)]), false));
                    }
                }
            }
            if let Some(m) = &e.manual {
                ui.label(RichText::new(lang.t(Msg::ExplainManualHeader)).strong());
                for (n, step) in m.steps(lang).iter().enumerate() {
                    ui.label(format!("{}. {}", n + 1, step.text));
                    if let Some(command) = &step.command {
                        // The command to copy: monospace, selectable, never translated.
                        ui.add(egui::Label::new(RichText::new(command).monospace()).selectable(true));
                    }
                }
            }
            if !e.match_conditions.is_empty() || !e.require_conditions.is_empty() {
                ui.label(RichText::new(lang.t(Msg::ExplainConditions)).strong());
                for c in e.match_conditions.iter().chain(&e.require_conditions) {
                    let color = if c.passed { green(ui) } else { red(ui) };
                    ui.label(RichText::new(format!("{} {}", if c.passed { "✔" } else { "✘" }, c.found.text(lang))).color(color));
                }
            }
            ui.separator();
            if e.actionable {
                ui.label(RichText::new(lang.t(Msg::ExplainActionable)).color(green(ui)));
            } else {
                ui.label(RichText::new(lang.t(Msg::ExplainNotActionable)).strong());
                for w in &e.why_not {
                    ui.label(format!("• {}", w.text(lang)));
                }
            }
        });
    }
}
