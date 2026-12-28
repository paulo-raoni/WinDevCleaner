//! The panel under the agent strip: a request that waits, a message that stays, the screens
//! that changed while the person decides and a scan that runs out of sight. It takes no space
//! when it has nothing to say.

use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::i18n::{Lang, Msg};

use super::decide::solid_scroll_bar;
use super::kit::palette::Tint;
use super::kit::widgets::{bar, Button, Kind};
use super::kit::{Density, Icon, Palette};
use super::shared::clock_text;
use crate::core::notice::{shown_name, Message, Who};
use crate::core::{AppCore, ScanProgress, View};

/// The most height the panel takes; more scrolls.
const MOST: f32 = 100.0;
/// What a request or a confirmation on screen needs below the panel: navigation, texts, buttons and 80 points of list.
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
        View::Agent => Msg::AppActivity,
        View::Settings => Msg::SettingsTitle,
    }
}

fn density(ctx: &egui::Context) -> Density {
    let window = ctx.viewport_rect().size();
    Density::of(window.x, window.y)
}

/// Whether the notices are drawn at the start of the list being decided on rather than above it:
/// in the smallest windows the list would be left too low below the panel.
pub(super) fn in_the_list(ctx: &egui::Context) -> bool {
    density(ctx) == Density::Tiny
}

/// What there is to say now.
struct Said {
    view: View,
    confirming: bool,
    waiting: bool,
    announced: Option<(Option<String>, u64)>,
    message: Option<Message>,
    more: usize,
    changed: Vec<(View, Who)>,
    scan: Option<ScanProgress>,
}

impl Said {
    fn now(core: &Arc<AppCore>) -> Said {
        let (view, waiting, confirming, message, more, changed, scan) = {
            let s = core.shared.lock().unwrap();
            let waiting = s.approval.approval.as_ref().map(|a| (a.agent.clone(), a.left_secs));
            let messages = s.notice.messages();
            // The Space screen says it itself.
            let scan = s.space.scanning.clone().filter(|_| s.view != View::Space);
            let (confirming, more) = (s.quarantine.confirm.is_some(), messages.len().saturating_sub(1));
            (s.view, waiting, confirming, messages.last().cloned(), more, s.notice.changed().to_vec(), scan)
        };
        let announced = waiting.clone().filter(|_| view != View::Plan);
        Said { view, confirming, waiting: waiting.is_some(), announced, message, more, changed, scan }
    }

    fn nothing(&self) -> bool {
        self.announced.is_none() && self.message.is_none() && self.changed.is_empty() && self.scan.is_none()
    }

    fn announce(lang: Lang, (agent, left): &(Option<String>, u64)) -> String {
        let time = clock_text(*left);
        match agent {
            Some(client) => lang.fmt(Msg::NoticeAnnounce, &[("time", &time), ("client", &shown_name(client))]),
            None => lang.fmt(Msg::NoticeAnnounceYou, &[("time", &time)]),
        }
    }

    fn changed_text(&self, lang: Lang) -> String {
        let list: Vec<String> = self.changed.iter().map(|(v, who)| format!("{} ({})", lang.t(tab(*v)), who.inline(lang))).collect();
        lang.fmt(Msg::NoticeChanged, &[("list", &list.join(", "))])
    }

    /// How many things are said.
    fn count(&self) -> usize {
        usize::from(self.announced.is_some())
            + self.message.as_ref().map_or(0, |_| 1 + self.more)
            + usize::from(!self.changed.is_empty())
            + usize::from(self.scan.is_some())
    }

    /// One bar of one line: the first thing said, its button, and how many more there are.
    fn one_line(&self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let d = density(ui.ctx());
        let p = Palette::of(ui);
        let quiet = Tint { fill: p.raised, edge: p.border };
        let amber = Tint { fill: p.amber_card.fill, edge: p.amber_card.edge };
        let more = self.count().saturating_sub(1);
        let words = |text: String| {
            move |ui: &mut egui::Ui| {
                let size = egui::vec2(ui.available_width(), ui.text_style_height(&egui::TextStyle::Body));
                ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if more > 0 {
                        let text = lang.fmt(Msg::NoticeMore, &[("n", &more.to_string())]);
                        ui.add(egui::Label::new(RichText::new(text).weak()).extend());
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        // No tooltip may lie over the list.
                        ui.add(egui::Label::new(text).truncate().show_tooltip_when_elided(false));
                    });
                });
            }
        };
        let dismiss = || Button::new(Kind::Quiet, Icon::Close, lang.t(Msg::NoticeDismiss), d);
        if let Some(announced) = &self.announced {
            let review = Button::new(Kind::Solid, Icon::List, lang.t(Msg::NoticeOpenPlan), d);
            let button = Some((egui::Id::unique("review"), review));
            if bar(ui, amber, (Icon::Clock, p.amber), button, words(Said::announce(lang, announced))).is_some_and(|r| r.clicked()) {
                core.set_view(View::Plan);
            }
        } else if let Some(m) = &self.message {
            let button = Some((egui::Id::unique(("message", m.id)), dismiss()));
            if bar(ui, quiet, (Icon::Info, p.text_2), button, words(m.text(lang))).is_some_and(|r| r.clicked()) {
                core.dismiss_message(m.id);
            }
        } else if !self.changed.is_empty() {
            let button = Some((egui::Id::unique("changed"), dismiss()));
            if bar(ui, quiet, (Icon::List, p.text_2), button, words(self.changed_text(lang))).is_some_and(|r| r.clicked()) {
                core.dismiss_changed();
            }
        } else if let Some(sp) = &self.scan {
            bar(ui, quiet, (Icon::Disk, p.text_2), None, words(super::space::scan_figures(lang, sp)));
        }
    }

    /// One bar for each thing said. Returns where their buttons are.
    fn bars(&self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) -> Vec<egui::Rect> {
        let mut buttons = Vec::new();
        let Said { announced, message, more, changed, scan, .. } = self;
        let more = *more;
        let window = ui.ctx().viewport_rect().size();
        let d = Density::of(window.x, window.y);
        let p = Palette::of(ui);
        let quiet = Tint { fill: p.raised, edge: p.border };
        let amber = Tint { fill: p.amber_card.fill, edge: p.amber_card.edge };
        if let Some(announced) = announced {
            let text = Said::announce(lang, announced);
            let review = Button::new(Kind::Solid, Icon::List, lang.t(Msg::NoticeOpenPlan), d);
            let pressed = bar(ui, amber, (Icon::Clock, p.amber), Some((egui::Id::unique("review"), review)), |ui| {
                ui.label(RichText::new(text).strong().color(p.text));
            });
            buttons.extend(pressed.as_ref().map(|r| r.rect));
            if pressed.is_some_and(|r| r.clicked()) {
                core.set_view(View::Plan);
            }
        }
        let dismiss = || Button::new(Kind::Quiet, Icon::Close, lang.t(Msg::NoticeDismiss), d);
        if let Some(m) = &message {
            let button = Some((egui::Id::unique(("message", m.id)), dismiss()));
            let pressed = bar(ui, quiet, (Icon::Info, p.text_2), button, |ui| {
                ui.label(m.text(lang));
                if more > 0 {
                    ui.label(RichText::new(lang.fmt(Msg::NoticeMore, &[("n", &more.to_string())])).weak());
                }
            });
            buttons.extend(pressed.as_ref().map(|r| r.rect));
            if pressed.is_some_and(|r| r.clicked()) {
                core.dismiss_message(m.id);
            }
        }
        if !changed.is_empty() {
            let button = Some((egui::Id::unique("changed"), dismiss()));
            let pressed = bar(ui, quiet, (Icon::List, p.text_2), button, |ui| {
                ui.label(self.changed_text(lang));
            });
            buttons.extend(pressed.as_ref().map(|r| r.rect));
            if pressed.is_some_and(|r| r.clicked()) {
                core.dismiss_changed();
            }
        }
        if let Some(sp) = &scan {
            bar(ui, quiet, (Icon::Disk, p.text_2), None, |ui| {
                ui.label(super::space::scan_figures(lang, sp));
            });
        }
        buttons
    }
}

/// Where the panel above a decision says one cut line, every text of it whole, at the end of the
/// list.
pub(super) fn said_whole(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
    if density(ui.ctx()) != Density::Compact {
        return;
    }
    let said = Said::now(core);
    if said.nothing() {
        return;
    }
    let p = Palette::of(ui);
    let d = Density::Compact;
    let mut texts = Vec::new();
    texts.extend(said.announced.as_ref().map(|a| Said::announce(lang, a)));
    let messages = core.shared.lock().unwrap().notice.messages().iter().rev().map(|m| m.text(lang)).collect::<Vec<_>>();
    texts.extend(messages);
    if !said.changed.is_empty() {
        texts.push(said.changed_text(lang));
    }
    texts.extend(said.scan.as_ref().map(|sp| super::space::scan_figures(lang, sp)));
    ui.add_space(4.0);
    for text in texts {
        ui.add(egui::Label::new(super::kit::Text::Small.rich(d, text).color(p.text_2)).wrap());
    }
}

/// The notices inside the list being decided on, where there is no room above it.
pub(super) fn listed(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
    let said = Said::now(core);
    if !said.nothing() {
        for button in said.bars(ui, lang, core) {
            super::decide::keep_whole(ui, button);
        }
        ui.add_space(4.0);
    }
}

pub(super) fn show(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
    let said = Said::now(core);
    let deciding = (said.view == View::Plan && said.waiting) || (said.view == View::Quarantine && said.confirming);
    if said.nothing() || (deciding && in_the_list(ui.ctx())) {
        return;
    }
    let line = ui.spacing().interact_size.y;
    let d = density(ui.ctx());
    let p = Palette::of(ui);
    let side = d.pick(20, 10, 6);
    let margin = egui::Margin { left: side, right: side, top: d.pick(6, 2, 2), bottom: 2 };
    let panel = egui::Panel::top("notice").frame(egui::Frame::new().fill(p.bg).inner_margin(margin)).show_separator_line(false);
    if deciding && d == Density::Compact {
        panel.show(ui, |ui| {
            said.one_line(ui, lang, core);
            #[cfg(test)]
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(BAR_TAKEN), 0.0_f32));
        });
        return;
    }
    let room = if deciding {
        (ui.available_height() - REQUEST_NEEDS).clamp(line, MOST)
    } else {
        MOST
    };
    panel.show(ui, |ui| {
        solid_scroll_bar(ui);
        let area = egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).auto_shrink([false, true]);
        #[cfg(test)]
        let outer = ui.available_width();
        let _shown = super::kit::scroll(ui, area, |ui| said.bars(ui, lang, core));
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(BAR_TAKEN), outer - _shown.inner_rect.width()));
    });
}
