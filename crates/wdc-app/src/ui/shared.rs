//! The colours and the lookup that several screens use.

use eframe::egui::Color32;

pub(super) const GREEN: Color32 = Color32::from_rgb(0x27, 0xae, 0x60);
pub(super) const ORANGE: Color32 = Color32::from_rgb(0xd9, 0x8c, 0x00);
pub(super) const RED: Color32 = Color32::from_rgb(0xeb, 0x57, 0x57);

pub(super) fn rule_of(id: &str) -> Option<wdc_core::rules::Rule> {
    wdc_core::rules::RuleSet::built_in().rules.into_iter().find(|r| r.id == id)
}
