//! The approval request and the result of an apply, both drawn by the plan screen.

use std::sync::Arc;

use eframe::egui::{self, Rect, RichText};

use wdc_core::apply::ApplyReport;
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::decide::{self, Bar, Out, Scroll};
use super::plan::{plan_items, Rows};
use super::shared::{clock_text, GREEN, ORANGE, RED};
use crate::core::act::Act;
use crate::core::notice::shown_name;
use crate::core::{AppCore, Approval};

/// The open request, in all of `area` below the tabs.
pub(super) fn request(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, scroll: &mut Scroll, a: Approval, area: Rect) {
    let unseen = a.seen.unseen();
    let mut texts = vec![RichText::new(lang.fmt(Msg::AppTimeLeft, &[("time", &clock_text(a.left_secs))])).strong()];
    if unseen > 0 {
        let msg = if a.purge_now { Msg::AppUnseenDelete } else { Msg::AppUnseenMove };
        let text = lang.fmt(msg, &[("n", &unseen.to_string()), ("m", &a.seen.len().to_string())]);
        texts.push(RichText::new(text).color(ORANGE));
    }
    texts.push(RichText::new(if a.hello {
        lang.fmt(Msg::AppHelloWillShow, &[("act", &Act::for_plan(&a.plan, a.purge_now).text(lang))])
    } else {
        lang.t(Msg::AppClickApproves).to_string()
    }));
    // Not while the card only looks for Windows Hello.
    if a.busy && a.hello {
        texts.push(RichText::new(lang.t(Msg::PresenceHelloPrompt)).strong());
    }
    if let Some(e) = &a.error {
        texts.push(RichText::new(e.text(lang)).color(RED));
    }
    if let Some(detail) = &a.not_started {
        texts.push(RichText::new(lang.fmt(Msg::AppNotStarted, &[("detail", detail)])).color(RED));
    }
    let approve = RichText::new(lang.t(if a.hello { Msg::AppApproveHello } else { Msg::AppApproveClick })).strong();
    let bar = Bar {
        texts,
        yes: (approve, !a.busy && !(a.purge_now && unseen > 0)),
        // Reject waits only while Windows Hello itself asks.
        no: (RichText::new(lang.t(Msg::AppReject)), !(a.busy && a.hello)),
    };
    let mut rows: Rows = Vec::new();
    let out = decide::screen(ui, ("request", a.id), area, scroll, bar, |ui| {
        let title = match &a.agent {
            Some(client) => lang.fmt(Msg::AppApprovalTitle, &[("client", &shown_name(client))]),
            None => lang.t(Msg::AppApprovalTitleYou).to_string(),
        };
        ui.heading(RichText::new(title).color(ORANGE));
        ui.label(lang.t(if a.purge_now { Msg::CliApplyAskPurge } else { Msg::CliApplyAsk }));
        ui.separator();
        plan_items(ui, lang, &a.plan, Some(&mut rows));
    });
    if out.yes {
        core.approve(a.id);
    }
    if out.no {
        core.reject(a.id);
    }

    // What this frame put in front of the person.
    if Out::reached_the_person(ui) {
        core.request_drawn(a.id);
        if ui.input(|i| i.focused) && core.rows_shown(a.id, &rows, out.visible) {
            // The bar is laid out before the list: one more frame for the new count.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(1));
        }
    }
}

pub(super) fn result(ui: &mut egui::Ui, lang: Lang, r: &ApplyReport) {
    ui.label(RichText::new(lang.fmt(Msg::CliApplyMoved, &[("n", &r.moved.to_string()), ("size", &fmt::bytes(r.moved_bytes))])).strong().color(GREEN));
    let unexplained = r.items.iter().filter(|i| i.moved.as_ref().is_some_and(|e| !e.explained)).count();
    if unexplained > 0 {
        ui.label(RichText::new(lang.fmt(Msg::AppMovedUnexplained, &[("n", &unexplained.to_string())])).color(ORANGE));
    }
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
