//! The frame around every screen: toolbar, agent strip and tab row.

use std::sync::Arc;

use eframe::egui::{self, vec2, RichText};

use wdc_core::activity::What;
use wdc_core::i18n::{Lang, Msg};

use super::agent::{describe, status_text};
use super::kit::widgets::{cap_middle, Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use crate::core::notice::shown_name;
use crate::core::{AppCore, View};

/// Under this width the strip's buttons are icons with a name.
const ICONS_UNDER: f32 = 520.0;

#[derive(Default)]
pub(super) struct Screen {
    /// The "Scan faster" switch: off at every start, not saved.
    scan_faster: bool,
}

impl Screen {
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("WinDevCleaner");
                ui.separator();
                let scanning = core.shared.lock().unwrap().space.scanning.is_some();
                if ui.add_enabled(!scanning, egui::Button::new(lang.t(Msg::AppScan))).clicked() {
                    core.start_human_scan(self.scan_faster);
                }
                // A box with nothing in it is seen by its outline alone.
                let own = ui.visuals().widgets.inactive.bg_stroke.color;
                ui.visuals_mut().widgets.inactive.bg_stroke.color = Palette::of(ui).outline;
                ui.checkbox(&mut self.scan_faster, lang.t(Msg::AppScanFaster))
                    .on_hover_text(lang.t(Msg::AppScanFasterHint));
                ui.visuals_mut().widgets.inactive.bg_stroke.color = own;
                ui.label(RichText::new(lang.t(Msg::AppReadOnlyNote)).weak());
            });
            ui.add_space(4.0);
        });
    }
}

/// A button of the strip: with its text where there is room, else the icon alone; its name says
/// the whole of it either way.
fn strip_button<'a>(icon: Icon, text: &'a str, name: &'a str, narrow: bool, d: Density) -> Button<'a> {
    Button { name: Some(name), ..Button::new(Kind::Quiet, icon, if narrow { "" } else { text }, d) }
}

/// A line of the strip that shortens with an ellipsis; the whole of it is in its tooltip and its
/// name.
fn line(ui: &mut egui::Ui, text: RichText, rows: usize) -> egui::Response {
    let label = egui::Label::new(text);
    ui.add(if rows == 1 { label.truncate() } else { label.wrap() })
}

/// The least width of the words that has room for a second line in a narrow window.
const SECOND_LINE_FROM: f32 = 90.0;

/// Draws a button of the strip at its own size: its text never wraps.
fn show(ui: &mut egui::Ui, enabled: bool, mut button: Button<'_>) -> egui::Response {
    button.size = Some(button.measure(ui, f32::INFINITY));
    ui.add_enabled(enabled, button)
}

/// The agent strip at the top of every screen: who is connected and what it does, the person's
/// controls over it, the theme and the language, and on a request "Decide later".
pub(super) fn strip(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, on_request: bool) {
    let window = ui.ctx().viewport_rect().size();
    let d = Density::of(window.x, window.y);
    let narrow = window.x < ICONS_UNDER;
    let p = Palette::of(ui);
    let margin = egui::Margin::symmetric(d.pick(20, 10, 6), 0);
    let panel = egui::Panel::top("agent")
        .frame(egui::Frame::new().fill(p.bg).inner_margin(margin))
        .exact_size(d.pick(44.0, 32.0, 28.0))
        .resizable(false);
    panel.show(ui, |ui| {
        let p = Palette::of(ui);
        ui.spacing_mut().item_spacing = vec2(d.pick(8.0, 6.0, 4.0), 0.0);
        let room = ui.available_size();
        ui.allocate_ui_with_layout(room, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.set_min_size(room);
            if on_request {
                let text = lang.t(Msg::AppDecideLater);
                let button = strip_button(Icon::Back, text, text, narrow, d);
                if show(ui, true, button).on_hover_text(text).clicked() {
                    core.decide_later();
                }
            }
            language(ui, lang, core, d, narrow);
            theme(ui, lang, d);
            ui.add_space(4.0);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                agent(ui, lang, core, d, narrow, window.x, &p);
            });
        });
    });
}

fn language(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, narrow: bool) {
    let in_use = match lang {
        Lang::En => "English",
        Lang::PtBr => "Português (Brasil)",
    };
    let name = lang.fmt(Msg::AppLanguageIs, &[("name", in_use)]);
    let tag = lang.tag();
    let button = show(ui, true, strip_button(Icon::Languages, tag, &name, narrow, d)).on_hover_text(&name);
    egui::Popup::menu(&button).show(|ui| {
        for (to, label) in [(Lang::En, "English"), (Lang::PtBr, "Português (Brasil)")] {
            if ui.selectable_label(lang == to, label).clicked() {
                *core.lang.lock().unwrap() = to;
            }
        }
    });
}

/// The theme follows Windows until it is changed here.
fn theme(ui: &mut egui::Ui, lang: Lang, d: Density) {
    let dark = ui.ctx().theme() == egui::Theme::Dark;
    let (icon, msg, to) = if dark { (Icon::Sun, Msg::AppThemeToLight, egui::Theme::Light) } else { (Icon::Moon, Msg::AppThemeToDark, egui::Theme::Dark) };
    let name = lang.t(msg);
    if show(ui, true, strip_button(icon, "", name, false, d)).on_hover_text(name).clicked() {
        ui.ctx().set_theme(to);
    }
}

fn agent(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, narrow: bool, window: f32, p: &Palette) {
    let link = core.control.state();
    let connected = link.client.is_some();
    let error = core.shared.lock().unwrap().link_error.clone();

    let entries = core.log.entries();
    let last = entries.iter().rev().find(|e| matches!(e.what, What::Call { .. }) && link.client.as_ref().is_none_or(|c| *c == e.client));
    let name = match &link.client {
        Some(client) => {
            let client = shown_name(client);
            if window >= 900.0 {
                lang.fmt(Msg::AppAgentConnected, &[("client", &client)])
            } else {
                client
            }
        }
        None if link.refusing => lang.t(Msg::AppAgentsRefused).into(),
        None => lang.t(Msg::AppNoAgent).into(),
    };
    // What matters most about it, under or beside the name.
    let second = if let Some(error) = &error {
        Some((lang.fmt(Msg::AppLinkUnavailable, &[("error", error)]), p.red))
    } else if link.paused {
        Some((lang.t(Msg::AppAgentPausedBanner).into(), p.amber))
    } else {
        last.map(|e| {
            let (status, _) = status_text(lang, e.status, p);
            (lang.fmt(Msg::AppLastCall, &[("call", &describe(lang, e)), ("status", status)]), p.text_2)
        })
    };

    let mut buttons = Vec::new();
    let resume = if link.paused { (Icon::Play, Msg::AppResume, Msg::AppResumeAgent) } else { (Icon::Pause, Msg::AppPause, Msg::AppPauseAgent) };
    if connected || !link.refusing {
        buttons.push((resume.0, lang.t(resume.1), lang.t(resume.2)));
        buttons.push((Icon::Close, lang.t(Msg::AppDisconnect), lang.t(Msg::AppDisconnectAgent)));
    } else {
        buttons.push((Icon::Plug, lang.t(Msg::AppAllow), lang.t(Msg::AppAllowAgents)));
    }
    let taken: f32 = buttons
        .iter()
        .map(|(icon, text, name)| strip_button(*icon, text, name, narrow, d).measure(ui, f32::INFINITY).x + ui.spacing().item_spacing.x)
        .sum();

    let (mark, colour) = match (connected, link.paused) {
        (true, false) => (Icon::Plug, p.teal),
        (true, true) => (Icon::Pause, p.amber),
        _ => (Icon::Unplug, p.text_3),
    };
    let (slot, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());

    // The words get what the buttons leave.
    let width = (ui.available_width() - taken - 8.0).max(0.0);
    let height = ui.available_height();
    let small = if d == Density::Regular { Density::Compact } else { d };
    let words = ui.allocate_ui_with_layout(vec2(width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 0.0;
        // Where there is no room for the second line, the name says it too.
        let (second, unsaid) = match second {
            Some((text, colour)) if !narrow || width >= SECOND_LINE_FROM => (Some((text, colour)), None),
            other => (None, other.map(|(text, _)| text)),
        };
        let whole = unsaid.map(|text| format!("{name}. {text}"));
        let name = Text::Strong.rich(small, name).color(p.text);
        match second {
            Some((text, colour)) => {
                let row = ui.fonts_mut(|f| f.row_height(&Text::Small.font(small)));
                ui.add_space(((height - 2.0 * row - 2.0) / 2.0).max(0.0));
                let first = line(ui, name, 1);
                line(ui, Text::Small.rich(small, text).color(colour), 1);
                first
            }
            None => {
                let row = ui.fonts_mut(|f| f.row_height(&Text::Strong.font(small)));
                let rows = if link.refusing { 2 } else { 1 };
                ui.add_space(((height - rows as f32 * row) / 2.0).max(0.0));
                let response = line(ui, name, rows);
                match whole {
                    Some(whole) => {
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &whole));
                        response.on_hover_text(whole)
                    }
                    None => response,
                }
            }
        }
    });
    // Level with the capitals of the name beside it.
    // Never against the window's top edge, where the two lines fill a low strip.
    let level = (words.inner.rect.top() + cap_middle(ui.painter(), Text::Strong.font(small))).max(words.response.rect.top() + 9.0);
    mark.paint(ui.painter(), egui::pos2(slot.center().x, level), 16.0, colour);

    for (icon, text, name) in buttons {
        let response = show(ui, connected || icon == Icon::Plug, strip_button(icon, text, name, narrow, d)).on_hover_text(name);
        if response.clicked() {
            match icon {
                Icon::Play => core.resume_agent(),
                Icon::Pause => core.pause_agent(),
                Icon::Close => core.disconnect_agent(),
                _ => core.allow_agents(),
            }
        }
    }
}

/// The row of tabs at the top of the central panel.
pub(super) fn tabs(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, view: View) {
    ui.horizontal(|ui| {
        for (v, label) in [
            (View::Space, Msg::AppWhereIsMySpace),
            (View::Growth, Msg::AppTabGrowth),
            (View::System, Msg::AppTabSystem),
            (View::Programs, Msg::AppTabPrograms),
            (View::Explain, Msg::AppTabExplain),
            (View::Plan, Msg::AppTabPlan),
            (View::Quarantine, Msg::AppTabQuarantine),
        ] {
            if ui.selectable_label(view == v, RichText::new(lang.t(label)).heading()).clicked() {
                if v == View::Quarantine {
                    core.refresh_quarantine();
                }
                core.set_view(v);
            }
        }
    });
    ui.separator();
}
