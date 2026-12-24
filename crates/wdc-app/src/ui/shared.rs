//! The colours and the lookup that several screens use.

use std::sync::OnceLock;

use eframe::egui::Color32;

pub(super) const GREEN: Color32 = Color32::from_rgb(0x27, 0xae, 0x60);
pub(super) const ORANGE: Color32 = Color32::from_rgb(0xd9, 0x8c, 0x00);
pub(super) const RED: Color32 = Color32::from_rgb(0xeb, 0x57, 0x57);

/// The built-in rule with this id. Read once: a list of items asks for one per item, each frame.
pub(super) fn rule_of(id: &str) -> Option<wdc_core::rules::Rule> {
    static RULES: OnceLock<Vec<wdc_core::rules::Rule>> = OnceLock::new();
    RULES.get_or_init(|| wdc_core::rules::RuleSet::built_in().rules).iter().find(|r| r.id == id).cloned()
}

/// Seconds as minutes and seconds, such as 4:59.
pub(super) fn clock_text(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}
