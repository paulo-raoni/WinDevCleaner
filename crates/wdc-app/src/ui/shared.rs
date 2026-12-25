//! The colours and the lookup that several screens use.

use std::sync::OnceLock;

use eframe::egui::{self, Color32};

use super::kit::Palette;

/// What went well.
pub(super) fn green(ui: &egui::Ui) -> Color32 {
    Palette::of(ui).teal
}

/// What needs the person's attention.
pub(super) fn orange(ui: &egui::Ui) -> Color32 {
    Palette::of(ui).amber
}

/// What failed.
pub(super) fn red(ui: &egui::Ui) -> Color32 {
    Palette::of(ui).red
}

/// The built-in rule with this id. Read once: a list of items asks for one per item, each frame.
pub(super) fn rule_of(id: &str) -> Option<&'static wdc_core::rules::Rule> {
    static RULES: OnceLock<Vec<wdc_core::rules::Rule>> = OnceLock::new();
    RULES.get_or_init(|| wdc_core::rules::RuleSet::built_in().rules).iter().find(|r| r.id == id)
}

/// Seconds as minutes and seconds, such as 4:59.
pub(super) fn clock_text(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// A rule's text in the window's own font, its commands and paths in monospace.
pub(super) fn rule_text(ui: &egui::Ui, text: &str, weak: bool) -> egui::text::LayoutJob {
    let colour = if weak { ui.visuals().weak_text_color() } else { ui.visuals().text_color() };
    super::kit::text::code(text, egui::TextStyle::Body.resolve(ui.style()), colour)
}
