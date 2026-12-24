//! The panel under the agent banner: a request that waits, a message that stays and the
//! screens that changed while the person decides. It takes no space when it has nothing to say.

use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::i18n::{Lang, Msg};

use super::decide::{keep_button_whole, solid_scroll_bar};
use super::shared::{clock_text, orange};
use crate::core::notice::shown_name;
use crate::core::{AppCore, View};

/// The most height the panel takes; more scrolls.
const MOST: f32 = 100.0;
/// What a request or a confirmation on screen needs below the panel: tabs, texts, buttons and 80 points of list.
const REQUEST_NEEDS: f32 = 330.0;

/// Where a test reads the width the panel's scroll bar took.
#[cfg(test)]
pub(super) const BAR_TAKEN: &str = "notice-bar-taken";

fn tab(view: View) -> Msg {
    match view {
        View::Space => Msg::AppWhereIsMySpace,
        View::Growth => Msg::AppTabGrowth,
        View::System => Msg::AppTabSystem,
        View::Programs => Msg::AppTabPrograms,
        View::Explain => Msg::AppTabExplain,
        View::Plan => Msg::AppTabPlan,
        View::Quarantine => Msg::AppTabQuarantine,
    }
}

pub(super) fn show(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
    let (view, waiting, confirming, message, more, changed) = {
        let s = core.shared.lock().unwrap();
        let waiting = s.approval.approval.as_ref().map(|a| (a.agent.clone(), a.left_secs));
        let messages = s.notice.messages();
        (s.view, waiting, s.quarantine.confirm.is_some(), messages.last().cloned(), messages.len().saturating_sub(1), s.notice.changed().to_vec())
    };
    let announced = waiting.as_ref().filter(|_| view != View::Plan);
    if announced.is_none() && message.is_none() && changed.is_empty() {
        return;
    }
    let line = ui.spacing().interact_size.y;
    let deciding = (view == View::Plan && waiting.is_some()) || (view == View::Quarantine && confirming);
    let room = if deciding {
        (ui.available_height() - REQUEST_NEEDS).clamp(line, MOST)
    } else {
        MOST
    };
    egui::Panel::top("notice").show(ui, |ui| {
        solid_scroll_bar(ui);
        let area = egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).auto_shrink([false, true]);
        #[cfg(test)]
        let outer = ui.available_width();
        let _shown = super::kit::scroll(ui, area, |ui| {
            if let Some((agent, left)) = announced {
                ui.horizontal_wrapped(|ui| {
                    let time = clock_text(*left);
                    let text = match agent {
                        Some(client) => lang.fmt(Msg::NoticeAnnounce, &[("time", &time), ("client", &shown_name(client))]),
                        None => lang.fmt(Msg::NoticeAnnounceYou, &[("time", &time)]),
                    };
                    ui.label(RichText::new(text).strong().color(orange(ui)));
                    keep_button_whole(ui, lang.t(Msg::NoticeOpenPlan));
                    if ui.button(lang.t(Msg::NoticeOpenPlan)).clicked() {
                        core.set_view(View::Plan);
                    }
                });
            }
            if let Some(m) = &message {
                ui.horizontal_wrapped(|ui| {
                    ui.label(m.text(lang));
                    if more > 0 {
                        ui.label(RichText::new(lang.fmt(Msg::NoticeMore, &[("n", &more.to_string())])).weak());
                    }
                    keep_button_whole(ui, lang.t(Msg::NoticeDismiss));
                    if ui.push_id(m.id, |ui| ui.button(lang.t(Msg::NoticeDismiss))).inner.clicked() {
                        core.dismiss_message(m.id);
                    }
                });
            }
            if !changed.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    let list: Vec<String> = changed
                        .iter()
                        .map(|(v, who)| format!("{} ({})", lang.t(tab(*v)), who.inline(lang)))
                        .collect();
                    ui.label(lang.fmt(Msg::NoticeChanged, &[("list", &list.join(", "))]));
                    keep_button_whole(ui, lang.t(Msg::NoticeDismiss));
                    if ui.push_id("changed", |ui| ui.button(lang.t(Msg::NoticeDismiss))).inner.clicked() {
                        core.dismiss_changed();
                    }
                });
            }
        });
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(BAR_TAKEN), outer - _shown.inner_rect.width()));
    });
}
