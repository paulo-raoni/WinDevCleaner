//! The approval card and the result of an apply, both drawn by the plan screen.

use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::apply::ApplyReport;
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::Plan;

use super::plan::plan_items;
use super::shared::{GREEN, ORANGE, RED};
use crate::core::AppCore;

/// What the card shows, read under its lock: plan, purge now, the agent, Windows Hello, busy, error, request id.
pub(super) type Card = (Arc<Plan>, bool, Option<String>, bool, bool, Option<String>, u64);

pub(super) fn card(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, card: Card) {
    let (plan, purge_now, agent, hello, busy, error, id) = card;
    egui::Frame::group(ui.style()).stroke(egui::Stroke::new(2.0, ORANGE)).show(ui, |ui| {
        let title = match &agent {
            Some(a) => lang.fmt(Msg::AppApprovalTitle, &[("client", a)]),
            None => lang.t(Msg::AppApprovalTitleYou).to_string(),
        };
        ui.heading(RichText::new(title).color(ORANGE));
        ui.label(lang.t(if purge_now { Msg::CliApplyAskPurge } else { Msg::CliApplyAsk }));
        ui.separator();
        plan_items(ui, lang, &plan);
        ui.separator();
        ui.horizontal(|ui| {
            let label = lang.t(if hello { Msg::AppApproveHello } else { Msg::AppApproveClick });
            if ui.add_enabled(!busy, egui::Button::new(RichText::new(label).strong())).clicked() {
                core.approve(id);
            }
            if ui.add_enabled(!busy, egui::Button::new(lang.t(Msg::AppReject))).clicked() {
                core.reject(id);
            }
            if busy {
                ui.spinner();
                ui.label(lang.t(Msg::PresenceHelloPrompt));
            }
        });
        if let Some(e) = error {
            ui.label(RichText::new(e).color(RED));
        }
    });
    ui.add_space(8.0);
}

pub(super) fn result(ui: &mut egui::Ui, lang: Lang, r: &ApplyReport) {
    ui.label(RichText::new(lang.fmt(Msg::CliApplyMoved, &[("n", &r.moved.to_string()), ("size", &fmt::bytes(r.moved_bytes))])).strong().color(GREEN));
    for it in &r.items {
        if let Some(sk) = &it.skipped {
            ui.label(RichText::new(lang.fmt(Msg::CliSkipped, &[("path", &it.path), ("why", &sk.text(lang))])).color(ORANGE));
        }
    }
    for v in r.volumes.iter().chain(r.purge.iter().flat_map(|p| p.volumes.iter())) {
        if let (Some(b), Some(a)) = (v.free_before, v.free_after) {
            ui.label(lang.fmt(
                Msg::AppFreeSpace,
                &[("volume", &v.volume), ("before", &fmt::bytes(b)), ("after", &fmt::bytes(a))],
            ));
        }
    }
    ui.separator();
}
