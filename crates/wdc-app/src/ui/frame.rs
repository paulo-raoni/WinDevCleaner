//! The frame around every screen: the agent strip, the navigation and each page's title.

use std::sync::Arc;

use eframe::egui::{self, vec2, RichText};

use wdc_core::activity::{Status, What};
use wdc_core::i18n::{Lang, Msg};

use super::agent::{agent_asks, describe, status_of};
use super::kit::widgets::{cap_middle, Button, Destination, Kind};
use super::kit::{Density, Icon, Palette, Text};
use super::shared::second_click;
use super::tips::{sentence, Tips, TILE_TIP};
use crate::core::notice::shown_name;
use crate::core::{AppCore, View};

/// Under this width the strip's buttons are icons with a name.
const ICONS_UNDER: f32 = 520.0;

/// A button of the strip: with its text where there is room, else the icon alone; its name says
/// the whole of it either way.
fn strip_button<'a>(icon: Icon, text: &'a str, name: &'a str, narrow: bool, d: Density) -> Button<'a> {
    Button { name: Some(name), ..Button::new(Kind::Quiet, icon, if narrow { "" } else { text }, d) }
}

/// A line of the strip that shortens with an ellipsis; the whole of it is in its name and, unless
/// `quiet`, in its tooltip.
fn line(ui: &mut egui::Ui, text: RichText, rows: usize, quiet: bool) -> egui::Response {
    let label = egui::Label::new(text).show_tooltip_when_elided(!quiet);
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
/// controls over it, the gear of Settings, and on a request "Decide later". No gear while the
/// person decides: on a request, or on a confirmation.
pub(super) fn strip(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, on_request: bool, confirmation: bool) {
    let window = ui.ctx().viewport_rect().size();
    let d = Density::of(window.x, window.y);
    let narrow = window.x < ICONS_UNDER;
    // A request in a small window: icons alone, and nothing but a button has a tooltip.
    let small_request = on_request && d != Density::Regular;
    let icons = narrow || small_request;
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
                let button = strip_button(Icon::Back, text, text, icons, d);
                let later = show(ui, true, button).on_hover_text(text);
                if later.clicked() && !second_click(ui, &later) {
                    core.decide_later();
                }
            }
            // Taken every frame: a wish for the focus never waits for a later gear.
            let focus = ui.data_mut(|d| d.remove_temp::<bool>(gear_focus())).is_some();
            if !on_request && !confirmation {
                gear(ui, lang, core, d, focus);
            }
            ui.add_space(4.0);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                agent(ui, lang, core, d, (narrow, small_request), window.x, &p);
            });
        });
    });
}

fn gear_focus() -> egui::Id {
    egui::Id::unique("gear-focus")
}

/// The gear: it opens Settings, looks pressed while Settings is open, and closes it.
fn gear(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, focus: bool) {
    let open = core.shared.lock().unwrap().view == View::Settings;
    let name = lang.t(Msg::SettingsTitle);
    let button = Button { selected: Some(open), ..strip_button(Icon::Settings, "", name, false, d) };
    let response = show(ui, true, button).on_hover_text(name);
    if focus {
        response.request_focus();
    }
    // Neither where "Decide later" was a moment ago nor on the gear itself does the second click
    // of a double click do anything: it opens nothing and does not close what the first opened.
    let again = response.double_clicked() || response.triple_clicked();
    if response.clicked() && !again && !second_click(ui, &response) {
        if open {
            leave_settings(ui.ctx(), core);
        } else {
            core.open_settings();
        }
    }
}

/// Leaves Settings by any of its ways back, with the focus on the gear. The next frame's strip
/// takes the wish, so that where it has no gear, as on an open request, the focus is not moved.
pub(super) fn leave_settings(ctx: &egui::Context, core: &Arc<AppCore>) {
    core.close_settings();
    ctx.data_mut(|d| d.insert_temp(gear_focus(), true));
}

fn agent(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, (narrow, small_request): (bool, bool), window: f32, p: &Palette) {
    let link = core.control.state();
    let connected = link.client.is_some();
    let error = core.shared.lock().unwrap().link_error.clone();

    // The connected agent's last call, and none once it has gone: the Agent screen keeps them.
    let last = link.client.as_ref().and_then(|c| core.log.latest(|e| matches!(e.what, What::Call { .. }) && *c == e.client));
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
    // In a small window a request on screen says for itself that it is asked: a last call that
    // is only that is said by the name alone.
    let asks = small_request && agent_asks(core);
    let this_request = last.as_ref().is_some_and(|e| {
        asks && e.status == Status::Running && matches!(&e.what, What::Call { tool, .. } if tool == wdc_core::tools::REQUEST_APPLY)
    });
    // What matters most about it, under or beside the name.
    let second = if let Some(error) = &error {
        Some((lang.fmt(Msg::AppLinkUnavailable, &[("error", error)]), p.red))
    } else if link.paused {
        Some((lang.t(Msg::AppAgentPausedBanner).into(), p.amber))
    } else {
        last.as_ref().map(|e| {
            let (status, ..) = status_of(lang, e, agent_asks(core), p);
            (lang.fmt(Msg::AppLastCall, &[("call", &describe(lang, e)), ("status", status)]), p.text_2)
        })
    };

    // Only what is paused or wrong, or another call, has a second line.
    let drawn = !(this_request && error.is_none() && !link.paused);

    let mut buttons = Vec::new();
    let resume = if link.paused { (Icon::Play, Msg::AppResume, Msg::AppResumeAgent) } else { (Icon::Pause, Msg::AppPause, Msg::AppPauseAgent) };
    if connected || !link.refusing {
        buttons.push((resume.0, lang.t(resume.1), lang.t(resume.2)));
        buttons.push((Icon::Close, lang.t(Msg::AppDisconnect), lang.t(Msg::AppDisconnectAgent)));
    } else {
        buttons.push((Icon::Plug, lang.t(Msg::AppAllow), lang.t(Msg::AppAllowAgents)));
    }
    // "Allow agents" keeps its words.
    let icons = |icon: Icon| narrow || (small_request && icon != Icon::Plug);
    let taken: f32 = buttons
        .iter()
        .map(|(icon, text, name)| strip_button(*icon, text, name, icons(*icon), d).measure(ui, f32::INFINITY).x + ui.spacing().item_spacing.x)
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
            Some((text, colour)) if drawn && (!narrow || width >= SECOND_LINE_FROM) => (Some((text, colour)), None),
            other => (None, other.map(|(text, _)| text)),
        };
        let whole = unsaid.map(|text| format!("{name}. {text}"));
        let name = Text::Strong.rich(small, name).color(p.text);
        match second {
            Some((text, colour)) => {
                let row = ui.fonts_mut(|f| f.row_height(&Text::Small.font(small)));
                ui.add_space(((height - 2.0 * row - 2.0) / 2.0).max(0.0));
                let first = line(ui, name, 1, small_request);
                let below = line(ui, Text::Small.rich(small, text).color(colour), 1, small_request);
                (first, Some(below))
            }
            None => {
                let row = ui.fonts_mut(|f| f.row_height(&Text::Strong.font(small)));
                let rows = if link.refusing && !small_request { 2 } else { 1 };
                ui.add_space(((height - rows as f32 * row) / 2.0).max(0.0));
                let response = line(ui, name, rows, small_request);
                let response = match whole {
                    Some(whole) => {
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &whole));
                        if small_request {
                            response
                        } else {
                            response.on_hover_text(whole)
                        }
                    }
                    None => response,
                };
                (response, None)
            }
        }
    });
    // In the middle of both lines; with one line, level with the capitals of the name.
    // Never against the window's top edge, where the two lines fill a low strip.
    let level = match &words.inner {
        (first, Some(below)) => (first.rect.top() + below.rect.bottom()) / 2.0,
        (first, None) => first.rect.top() + cap_middle(ui.painter(), Text::Strong.font(small)),
    };
    let level = level.max(words.response.rect.top() + 9.0);
    mark.paint(ui.painter(), egui::pos2(slot.center().x, level), 16.0, colour);

    for (icon, text, name) in buttons {
        let response = show(ui, connected || icon == Icon::Plug, strip_button(icon, text, name, icons(icon), d)).on_hover_text(name);
        if response.clicked() && !second_click(ui, &response) {
            match icon {
                Icon::Play => core.resume_agent(),
                Icon::Pause => core.pause_agent(),
                Icon::Close => core.disconnect_agent(),
                _ => core.allow_agents(),
            }
        }
    }
}

/// The destinations of the navigation in their order: the screen, its icon, its name there and
/// the title of its page.
pub(super) const DESTINATIONS: [(View, Icon, Msg, Msg); 8] = [
    (View::Space, Icon::Pie, Msg::NavSpace, Msg::AppWhereIsMySpace),
    (View::Growth, Icon::Trend, Msg::NavGrowth, Msg::AppTabGrowth),
    (View::Explain, Icon::Help, Msg::NavExplain, Msg::AppTabExplain),
    (View::Plan, Icon::List, Msg::NavPlan, Msg::AppTabPlan),
    (View::Quarantine, Icon::Package, Msg::NavQuarantine, Msg::AppTabQuarantine),
    (View::System, Icon::Grid, Msg::NavSystem, Msg::AppTabSystem),
    (View::Programs, Icon::Programs, Msg::NavPrograms, Msg::AppTabPrograms),
    (View::Agent, Icon::Plug, Msg::NavAgent, Msg::AppActivity),
];

/// The title of a screen's page.
pub(super) fn title(view: View) -> Msg {
    DESTINATIONS.iter().find(|d| d.0 == view).map_or(Msg::AppTabPlan, |d| d.3)
}

pub(super) fn destination_id(view: View) -> egui::Id {
    egui::Id::unique(("destination", view as u8))
}

/// The person opens a screen from the navigation.
fn open(core: &Arc<AppCore>, view: View) {
    // Plan too: its result says what the quarantine holds, which may have changed outside.
    if matches!(view, View::Quarantine | View::Plan) {
        core.refresh_quarantine();
    }
    core.set_view(view);
}

/// The room between the navigation's dock and the window's edges where it spans the window. What
/// floats in a corner keeps the same.
pub(super) fn dock_margin(d: Density) -> f32 {
    d.pick(12.0, 6.0, 6.0)
}

/// The left and right edges of the navigation's dock in `area`, which spans the window: what
/// lines up with the dock takes them from here.
pub(super) fn dock_edges(area: egui::Rect, d: Density) -> egui::Rangef {
    // A floating panel where there is room around it.
    let width = area.width() - 2.0 * dock_margin(d);
    let width = if d == Density::Regular { width.min(900.0) } else { width };
    let left = area.center().x - width / 2.0;
    egui::Rangef::new(left, left + width)
}

/// The tile "Help" that opens the assistant, where it is drawn.
pub(super) struct Tile {
    pub open: bool,
    /// An agent is connected: a dot, and the description says so.
    pub connected: bool,
    /// The agent's replies not seen: their count stands in the dot's place.
    pub new_replies: usize,
}

/// What the person did with the navigation in this frame.
#[derive(Default)]
pub(super) struct Used {
    /// A destination was chosen.
    pub chosen: bool,
    pub tile_pressed: bool,
    /// Where the tile stands.
    pub tile: Option<egui::Rect>,
}

/// The navigation at the bottom of every screen but an open request's. Tab stops on the screen
/// in use; Left and Right go to its neighbours. On Settings none is in use, and they do both from
/// the screen Settings was opened from.
pub(super) fn navigation(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, mut view: View, tips: &mut Tips, tile: Option<Tile>) -> Used {
    let mut used = Used::default();
    // An open tip has Escape first.
    tips.escape(ui.ctx());
    // The destination Tab stops on.
    let mut stop = match view {
        View::Settings => core.shared.lock().unwrap().settings_from,
        _ => view,
    };
    let at = DESTINATIONS.iter().position(|d| d.0 == stop).unwrap_or(0);
    if ui.memory(|m| m.focused()) == Some(destination_id(stop)) {
        let count = DESTINATIONS.len();
        let step = ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                Some(1)
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                Some(count - 1)
            } else {
                None
            }
        });
        if let Some(step) = step {
            view = DESTINATIONS[(at + step) % count].0;
            stop = view;
            open(core, view);
            used.chosen = true;
            ui.memory_mut(|m| m.request_focus(destination_id(view)));
        }
    }

    let window = ui.ctx().viewport_rect().size();
    let d = Density::of(window.x, window.y);
    let (height, pad, gap) = (d.pick(50.0, 38.0, 30.0), d.pick(5.0, 3.0, 2.0), d.pick(4.0, 2.0, 2.0));
    let (above, below) = (d.pick(6.0, 4.0, 2.0), d.pick(14.0, 6.0, 2.0));
    let p = Palette::of(ui);
    egui::Panel::bottom("navigation")
        .frame(egui::Frame::new().fill(p.bg))
        .exact_size(above + height + 2.0 * pad + below)
        .resizable(false)
        .show_separator_line(false)
        .show(ui, |ui| {
            let area = ui.max_rect();
            let edges = dock_edges(area, d);
            // What each needs with its name whole, in the heavier weight.
            let needs: Vec<f32> = DESTINATIONS
                .iter()
                .map(|d_| {
                    let name = lang.t(d_.2).to_string();
                    ui.painter().layout_no_wrap(name, Destination::font(true, d), p.text).size().x.max(16.0) + 6.0
                })
                .collect();
            let mut needs = needs;
            let mut total: f32 = needs.iter().sum();
            let spaces = 2.0 * pad + gap * (DESTINATIONS.len() as f32 - 1.0);
            // The tile stands at the right in a plate of its own, and gives up its word before
            // the navigation gives up any of its names. The two plates span the dock's edges.
            let apart = d.pick(12.0, 6.0, 4.0);
            let (tile_width, tile_word) = match &tile {
                None => (0.0, false),
                Some(_) => {
                    let word = lang.t(Msg::AssistHelp).to_string();
                    let word = ui.painter().layout_no_wrap(word, Destination::font(true, d), p.text).size().x + 12.0;
                    let labelled = word.max(d.pick(86.0, 44.0, 28.0));
                    let fits = d != Density::Tiny && total <= edges.span() - labelled - apart - spaces;
                    (if fits { labelled } else { d.pick(44.0, 30.0, 28.0) }, fits)
                }
            };
            // Where the names fit without the tile and not beside it, the tile is the least a
            // target may be and each name keeps less at its sides.
            let mut tile_width = tile_width;
            if tile.is_some() && d != Density::Tiny && total <= edges.span() - spaces && total > edges.span() - tile_width - apart - spaces {
                let tight: Vec<f32> = needs.iter().map(|n| n - 4.0).collect();
                if tight.iter().sum::<f32>() <= edges.span() - 24.0 - apart - spaces {
                    tile_width = 24.0;
                    total = tight.iter().sum();
                    needs = tight;
                }
            }
            let taken = if tile.is_some() { tile_width + apart } else { 0.0 };
            let width = edges.span() - taken;
            let dock = egui::Rect::from_min_size(egui::pos2(edges.min, area.top() + above), vec2(width, height + 2.0 * pad));
            let radius = d.pick(18.0, 12.0, 10.0);
            ui.painter().rect(dock, radius, p.card, egui::Stroke::new(1.0, p.border), egui::StrokeKind::Inside);

            let room = width - spaces;
            let labelled = d != Density::Tiny && total <= room;
            let even = room / DESTINATIONS.len() as f32;
            let widths: Vec<f32> = if !labelled || needs.iter().all(|n| *n <= even) {
                vec![even; needs.len()]
            } else {
                needs.iter().map(|n| n + (room - total) / needs.len() as f32).collect()
            };

            // The destinations in a tab list of their own: the tile is none of them.
            ui.scope_builder(egui::UiBuilder::new().max_rect(dock).id_salt("destinations"), |ui| {
                ui.ctx().accesskit_node_builder(ui.unique_id(), |n| n.set_role(egui::accesskit::Role::TabList));
                let mut left = dock.left() + pad;
                for (n, (&(to, icon, name, _), width)) in DESTINATIONS.iter().zip(widths).enumerate() {
                    let rect = egui::Rect::from_min_size(egui::pos2(left, dock.top() + pad), vec2(width, height));
                    left += width + gap;
                    let destination = Destination { icon, label: lang.t(name), current: to == view, stop: to == stop, labelled, density: d };
                    let response = destination.show(ui, rect, destination_id(to));
                    let said = lang.t(sentence(n));
                    ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(said));
                    tips.item(n, &response);
                    // The arrows are the navigation's while the focus is on it.
                    if response.has_focus() {
                        let filter = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
                        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, filter));
                    }
                    if response.clicked() {
                        open(core, to);
                        used.chosen = true;
                    }
                }
            });
            if let Some(tile) = tile {
                let plate = egui::Rect::from_min_size(egui::pos2(edges.max - tile_width, dock.top()), vec2(tile_width, dock.height()));
                ui.painter().rect(plate, radius, p.card, egui::Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
                let inside = plate.shrink2(vec2(pad.min((tile_width - 24.0) / 2.0).max(0.0), pad));
                let response = help_tile(ui, lang, inside, &tile, tile_word, d);
                tips.item(TILE_TIP, &response);
                used.tile = Some(plate);
                used.tile_pressed = response.clicked() && !second_click(ui, &response);
            }
        });
    used
}

/// The tile's button: its icon over its word, or the icon alone.
fn help_tile(ui: &mut egui::Ui, lang: Lang, rect: egui::Rect, tile: &Tile, labelled: bool, d: Density) -> egui::Response {
    let p = Palette::of(ui);
    let id = super::assistant::tile_id();
    let response = ui.interact(rect, id, egui::Sense::click());
    let name = lang.t(Msg::AssistOpen);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, name));
    let mut said = lang.t(Msg::AssistHint).to_string();
    if tile.connected {
        said = format!("{said} {}", lang.t(Msg::AssistAgentConnected));
    }
    match tile.new_replies {
        0 => {}
        1 => said = format!("{said} {}", lang.t(Msg::TalkNewOne)),
        n => said = format!("{said} {}", lang.fmt(Msg::TalkNewMany, &[("n", &n.to_string())])),
    }
    ui.ctx().accesskit_node_builder(id, |n| {
        n.set_expanded(tile.open);
        n.set_description(said);
    });
    let radius = d.pick(13.0, 9.0, 8.0);
    let painter = ui.painter();
    let ink = if response.hovered() || tile.open {
        painter.rect(rect, radius, p.raised, egui::Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
        p.text
    } else {
        p.text_2
    };
    let size = d.pick(18.0, 15.0, 16.0);
    if labelled {
        let text = painter.layout_no_wrap(lang.t(Msg::AssistHelp).to_string(), Destination::font(false, d), ink);
        let gap = d.pick(4.0, 2.0, 1.0);
        let top = rect.center().y - (size + gap + text.size().y) / 2.0;
        Icon::Say.paint(painter, egui::pos2(rect.center().x, top + size / 2.0), size, ink);
        painter.galley(egui::pos2(rect.center().x - text.size().x / 2.0, top + size + gap), text, ink);
    } else {
        Icon::Say.paint(painter, rect.center(), size, ink);
    }
    if tile.new_replies > 0 {
        let count = if tile.new_replies > 9 { "9+".to_string() } else { tile.new_replies.to_string() };
        let mut font = Text::Strong.font(d);
        font.size = d.pick(14.0, 14.0, 11.0);
        let text = painter.layout_no_wrap(count, font, p.on_primary);
        let size = vec2((text.size().x + 8.0).max(text.size().y), text.size().y);
        let at = egui::Rect::from_min_size(egui::pos2(rect.right() - size.x, rect.top()), size);
        painter.rect(at, size.y / 2.0, p.primary, egui::Stroke::new(1.0, p.card), egui::StrokeKind::Outside);
        painter.galley(at.center() - text.size() / 2.0, text, p.on_primary);
    } else if tile.connected {
        let at = egui::pos2(rect.right() - d.pick(8.0, 5.0, 4.0), rect.top() + d.pick(7.0, 4.0, 3.0));
        painter.circle_filled(at, d.pick(4.5, 3.5, 3.0), p.teal);
    }
    super::kit::widgets::focus_ring(ui, &response);
    response
}
