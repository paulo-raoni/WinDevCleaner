//! The panel under the agent banner: a request that waits, a message that stays and the
//! screens that changed while the person decides. It takes no space when it has nothing to say.

use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::i18n::{Lang, Msg};

use super::shared::{clock_text, ORANGE};
use crate::core::notice::Who;
use crate::core::{AppCore, View};

/// The most height the panel takes; more scrolls.
const MOST: f32 = 100.0;
/// What a request or a confirmation on screen needs below the panel: tabs, texts, buttons and 80 points of list.
const REQUEST_NEEDS: f32 = 330.0;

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
        egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).auto_shrink([false, true]).show(ui, |ui| {
            if let Some((agent, left)) = announced {
                ui.horizontal_wrapped(|ui| {
                    let time = clock_text(*left);
                    let text = match agent {
                        Some(client) => lang.fmt(Msg::NoticeAnnounce, &[("client", client), ("time", &time)]),
                        None => lang.fmt(Msg::NoticeAnnounceYou, &[("time", &time)]),
                    };
                    ui.label(RichText::new(text).strong().color(ORANGE));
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
                    if ui.push_id(m.id, |ui| ui.button(lang.t(Msg::NoticeDismiss))).inner.clicked() {
                        core.dismiss_message(m.id);
                    }
                });
            }
            if !changed.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    let list: Vec<String> = changed
                        .iter()
                        .map(|(v, who)| {
                            let who = match who {
                                Who::You => lang.t(Msg::NoticeByYou),
                                Who::Agent(name) => name,
                            };
                            format!("{} ({who})", lang.t(tab(*v)))
                        })
                        .collect();
                    ui.label(lang.fmt(Msg::NoticeChanged, &[("list", &list.join(", "))]));
                    if ui.push_id("changed", |ui| ui.button(lang.t(Msg::NoticeDismiss))).inner.clicked() {
                        core.dismiss_changed();
                    }
                });
            }
        });
    });
}
