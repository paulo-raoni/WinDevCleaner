//! "Explain".

use std::sync::Arc;

use eframe::egui::{self, vec2, Align, Color32, Layout};

use wdc_core::explain::{Explanation, RuleInfo};
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::rules::{CondResult, Origin};

use super::kit::{Density, Icon, Palette, Text};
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
        let window = ui.ctx().viewport_rect().size();
        let density = Density::of(window.x, window.y);
        super::kit::scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
            item(ui, lang, density, &e);
            ui.separator();
            match &e.rule {
                None => {
                    let amber = Palette::of(ui).amber;
                    ui.label(Text::Body.rich(density, lang.t(Msg::AppExplainUnknown)).color(amber));
                }
                Some(r) => rule(ui, lang, density, r),
            }
            manual(ui, lang, density, &e);
            conditions(ui, lang, density, &e);
            ui.separator();
            verdict(ui, lang, density, &e);
        });
    }
}

/// What was asked about: its path, what it is, its size and what deleting it would free.
fn item(ui: &mut egui::Ui, lang: Lang, density: Density, e: &Explanation) {
    let p = Palette::of(ui);
    let kind = lang.t(match e.kind {
        "folder" => Msg::AppExplainFolder,
        "file" => Msg::AppExplainFile,
        "link" => Msg::AppExplainLink,
        _ => Msg::AppExplainMissing,
    });
    ui.add(egui::Label::new(Text::Mono.rich(density, &e.item).strong()).wrap());
    ui.label(Text::Small.rich(density, kind).color(p.text_2));
    if e.exists {
        ui.label(e.size_line(lang));
        if let Some(partial) = e.partial_line(lang) {
            ui.label(Text::Body.rich(density, partial).color(p.amber));
        }
        let freed = lang.fmt(Msg::AppExplainFreed, &[("size", &fmt::bytes(e.expected_freed_bytes))]);
        ui.label(Text::Strong.rich(density, freed));
    }
    for h in &e.hard_links {
        ui.add_space(4.0);
        ui.label(lang.fmt(Msg::AppExplainLinked, &[("size", &fmt::bytes(h.bytes_on_disk)), ("n", &h.links.to_string())]));
        for n in &h.names {
            ui.indent(n, |ui| {
                ui.add(egui::Label::new(Text::Mono.rich(density, n)).wrap());
                if h.names_outside.contains(n) {
                    ui.label(Text::Small.rich(density, lang.t(Msg::AppExplainOutside)).color(p.amber));
                }
            });
        }
    }
}

/// The rule that knows the item, its texts in one column beside their names.
fn rule(ui: &mut egui::Ui, lang: Lang, density: Density, r: &RuleInfo) {
    let p = Palette::of(ui);
    let full = &r.full;
    ui.label(Text::Heading.rich(density, lang.fmt(Msg::AppExplainRule, &[("title", full.title(lang))])));
    let kind = lang.fmt(Msg::AppExplainRuleKind, &[("class", r.class.text(lang)), ("action", r.action.text(lang))]);
    ui.label(Text::Small.rich(density, kind).color(p.text_2));
    if let Origin::Local(file) = &r.origin {
        ui.label(lang.fmt(Msg::AppExplainLocalRule, &[("file", file)]));
    }
    ui.add_space(8.0);
    let mut texts = vec![
        (Msg::AppExplainWhy, full.evidence(lang), p.text),
        (Msg::AppExplainSource, full.source(lang), p.text_3),
        (Msg::AppExplainCost, full.cost(lang), p.text),
    ];
    if let Some(how) = full.instructions(lang) {
        texts.push((Msg::AppExplainHow, how, p.text));
    }
    for (name, text, colour) in texts {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let column = vec2(density.pick(144.0, 112.0, 80.0), 0.0);
            ui.allocate_ui_with_layout(column, Layout::top_down(Align::Min), |ui| {
                ui.set_width(column.x);
                ui.label(Text::Small.rich(density, lang.t(name)).color(p.text_3));
            });
            ui.vertical(|ui| words(ui, density, text, colour));
        });
        ui.add_space(4.0);
    }
}

/// A rule's text, its commands and paths in monospace.
fn words(ui: &mut egui::Ui, density: Density, text: &str, colour: Color32) {
    ui.add(egui::Label::new(super::kit::text::code(text, Text::Body.font(density), colour)).wrap());
}

/// The numbered steps of an item only the person removes.
fn manual(ui: &mut egui::Ui, lang: Lang, density: Density, e: &Explanation) {
    let Some(m) = &e.manual else { return };
    let p = Palette::of(ui);
    ui.add_space(8.0);
    ui.label(Text::Heading.rich(density, lang.t(Msg::AppExplainManual)));
    for (n, step) in m.steps(lang).iter().enumerate() {
        ui.horizontal_top(|ui| {
            let column = vec2(20.0, 0.0);
            ui.allocate_ui_with_layout(column, Layout::right_to_left(Align::Min), |ui| {
                ui.set_min_width(column.x);
                ui.label(format!("{}.", n + 1));
            });
            ui.vertical(|ui| {
                words(ui, density, &step.text, p.text);
                if let Some(command) = &step.command {
                    // The command to copy: monospace, selectable, never translated.
                    ui.add(egui::Label::new(Text::Mono.rich(density, command)).selectable(true).wrap());
                }
            });
        });
    }
}

/// Each condition of the rule: a check mark or a cross, the same in words, and what was found.
fn conditions(ui: &mut egui::Ui, lang: Lang, density: Density, e: &Explanation) {
    let all: Vec<&CondResult> = e.match_conditions.iter().chain(&e.require_conditions).collect();
    if all.is_empty() {
        return;
    }
    let p = Palette::of(ui);
    ui.add_space(8.0);
    ui.label(Text::Heading.rich(density, lang.t(Msg::AppExplainConditions)));
    for c in all {
        let (icon, word, colour) = if c.passed {
            (Icon::Check, Msg::AppExplainMet, p.teal)
        } else {
            (Icon::Close, Msg::AppExplainNotMet, p.red)
        };
        ui.horizontal_top(|ui| {
            let line = Text::Body.font(density).size;
            let (slot, _) = ui.allocate_exact_size(vec2(16.0, line + 4.0), egui::Sense::hover());
            icon.paint(ui.painter(), slot.center(), 16.0, colour);
            let column = vec2(density.pick(104.0, 92.0, 80.0), 0.0);
            ui.allocate_ui_with_layout(column, Layout::top_down(Align::Min), |ui| {
                ui.set_width(column.x);
                ui.label(Text::Strong.rich(density, lang.t(word)).color(colour));
            });
            ui.vertical(|ui| ui.add(egui::Label::new(Text::Body.rich(density, c.found.text(lang))).wrap()));
        });
    }
}

/// Whether a plan can include the item, and if not, why.
fn verdict(ui: &mut egui::Ui, lang: Lang, density: Density, e: &Explanation) {
    let p = Palette::of(ui);
    if e.actionable {
        ui.label(Text::Strong.rich(density, lang.t(Msg::AppExplainActionable)).color(p.teal));
        return;
    }
    ui.label(Text::Strong.rich(density, lang.t(Msg::AppExplainNotActionable)));
    for w in &e.why_not {
        ui.label(format!("• {}", w.text(lang)));
    }
}

#[cfg(test)]
#[path = "explain_tests.rs"]
mod tests;
