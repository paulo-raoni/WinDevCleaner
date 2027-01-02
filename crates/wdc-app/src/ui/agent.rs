//! The Agent screen: what the state of the agent means, then every entry of the log, newest
//! first, in words. The strip above names the agent, its state and its last call.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{self, Color32, Ui};

use wdc_core::activity::{Entry, Status, What};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::link::DISCONNECTED_BY_HUMAN;
use wdc_core::tools;

use crate::core::notice::{shown_hash, shown_name, shown_path};
use crate::core::{AppCore, View};

use super::ask;
use super::kit::widgets::{Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use super::list::ends;
use super::shared::second_click;
use super::system::rows::{self, Figure, Row};

#[derive(Default)]
pub(super) struct Screen {
    /// The list's scroll offset and the newest entry, as last drawn.
    offset: f32,
    newest: u64,
    /// The height of the finding, where it scrolls with the list, when it was last drawn.
    finding: Option<f32>,
    /// What stood above the rows in the list, as last drawn: how to connect, and how tall that
    /// was when it was last there.
    above: f32,
    connect_height: f32,
    /// What a balloon asked while no agent was connected, with the screen it was asked on.
    asked: Option<(View, String)>,
    /// The request was copied, once an agent was there for it.
    copied: bool,
    /// The command that was copied.
    command: Option<usize>,
    /// The focus goes to the first "Copy command".
    wants_focus: bool,
    /// Of the paths on view in the last frame, those that read the same as another in a line, each
    /// with the longer end that tells it apart.
    apart: Apart,
}

/// A path of the log, whole, and the end of it a line says in place of its last two parts.
type Apart = HashMap<String, String>;

/// What tells apart the paths that would read the same among these.
fn apart(mut paths: Vec<String>) -> Apart {
    paths.sort_unstable();
    paths.dedup();
    let shorts: Vec<String> = paths.iter().map(|p| short_path(p)).collect();
    let named: Vec<(&str, &str, bool)> = shorts.iter().zip(&paths).map(|(short, path)| (short.as_str(), path.as_str(), false)).collect();
    paths.iter().zip(ends(&named)).filter_map(|(path, end)| Some((path.clone(), end?))).collect()
}

/// The agents' names and their commands: the two that README names.
const COMMANDS: [(&str, &str); 2] =
    [("Claude Code", "claude mcp add windevcleaner -- wdc mcp"), ("Codex", "codex mcp add windevcleaner -- wdc mcp")];

/// The last two parts of a path: what tells one from another in a line.
fn short_path(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    let mut parts = trimmed.rsplit(['\\', '/']);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(last), Some(before), Some(_)) => format!("{before}\\{last}"),
        _ => path.to_string(),
    }
}

/// The first folder of a scan's, and how many more there are.
fn roots(target: &str) -> (&str, usize) {
    let starts = |s: &str| s.starts_with(['\\', '/']) || s.get(1..3) == Some(":\\");
    let more = target.match_indices(", ").filter(|(at, sep)| starts(&target[at + sep.len()..])).count();
    let first = target.match_indices(", ").find(|(at, sep)| starts(&target[at + sep.len()..])).map_or(target, |(at, _)| &target[..at]);
    (first, more)
}

/// The folders of a scan in a line: the first, and how many more.
#[cfg(test)]
fn short_roots(target: &str) -> String {
    scanned(target, short_path)
}

fn scanned(target: &str, path: impl Fn(&str) -> String) -> String {
    match roots(target) {
        (first, 0) => path(first),
        (first, n) => format!("{} +{n}", path(first)),
    }
}

/// The path an entry says in its line, where it says one.
fn path_of(e: &Entry) -> Option<&str> {
    match &e.what {
        What::Call { tool, target } if tool == tools::SCAN => Some(roots(target).0),
        What::Call { tool, target } if tool == tools::TREE || tool == tools::EXPLAIN => Some(target),
        _ => None,
    }
}

/// An entry in plain words that fit any status; `short` shortens the paths in them, those it holds
/// to their longer ends.
fn plain(lang: Lang, e: &Entry, short: Option<&Apart>) -> String {
    let client = shown_name(&e.client);
    let event = |msg: Msg| lang.fmt(msg, &[("client", &client)]);
    let path = |target: &str| match short {
        Some(apart) => apart.get(target).cloned().unwrap_or_else(|| short_path(target)),
        None => target.to_string(),
    };
    let line = match &e.what {
        What::Connected => return event(Msg::AppEventConnected),
        What::Disconnected { .. } => return event(Msg::AppEventDisconnected),
        What::Paused => return event(Msg::AppEventPaused),
        What::Resumed => return event(Msg::AppEventResumed),
        What::Call { tool, target } => match tool.as_str() {
            tools::SCAN => {
                let roots = if short.is_some() { scanned(target, path) } else { target.clone() };
                lang.fmt(Msg::AppCallScan, &[("roots", &roots)])
            }
            tools::TREE => lang.fmt(Msg::AppCallTree, &[("path", &path(target))]),
            tools::DIFF => lang.t(Msg::AppCallDiff).to_string(),
            tools::SYSTEM_ITEMS => lang.t(Msg::AppCallSystem).to_string(),
            tools::PROGRAMS => lang.t(Msg::AppCallPrograms).to_string(),
            tools::EXPLAIN => lang.fmt(Msg::AppCallExplain, &[("path", &path(target))]),
            tools::PLAN => lang.t(Msg::AppCallPlan).to_string(),
            tools::QUARANTINE => lang.t(Msg::AppCallQuarantine).to_string(),
            tools::REQUEST_APPLY => lang.t(Msg::AppCallApply).to_string(),
            tools::REPLY => lang.t(Msg::AppCallReply).to_string(),
            other => format!("{other} {target}"),
        },
    };
    shown_path(&line)
}

/// Whether there is no agent, and nothing is wrong that says more: the screen then tells how to
/// connect one.
fn none_connected(core: &AppCore) -> bool {
    let link = core.control.state();
    link.client.is_none() && !link.refusing && core.shared.lock().unwrap().link_error.is_none()
}

/// What the finding says: the title, the line under it and what is wrong.
fn state(lang: Lang, core: &AppCore, asked: bool) -> (String, Option<String>, Option<String>) {
    let link = core.control.state();
    let error = core.shared.lock().unwrap().link_error.clone().map(|e| shown_path(&e));
    let say = |title: Msg| lang.t(title).to_string();
    match link.client {
        Some(_) => {
            let title = if link.paused { Msg::AppScreenPaused } else { Msg::AppScreenConnected };
            (say(title), None, error)
        }
        None if error.is_some() => (say(Msg::AppScreenLinkError), None, error),
        None if link.refusing => (say(Msg::AppScreenRefused), None, None),
        None if asked => (say(Msg::ConnectToAskTitle), None, None),
        None => (say(Msg::ConnectTitle), Some(say(Msg::AppScreenNoAgentLead)), None),
    }
}

/// What one entry shows as a row.
struct Listed<'a> {
    lang: Lang,
    density: Density,
    asked: bool,
    open: Option<u64>,
    toggled: &'a mut Option<Option<u64>>,
    apart: &'a Apart,
    /// The paths of the rows on view in this frame.
    on_view: &'a mut Vec<String>,
}

impl Listed<'_> {
    fn entry(&mut self, ui: &mut Ui, list: &mut rows::List, e: &Entry) {
        let (lang, density) = (self.lang, self.density);
        let p = Palette::of(ui);
        let (status, colour, icon) = status_of(lang, e, self.asked, &p);
        let is_open = self.open == Some(e.id);
        // Out of view only the whole form is composed, for assistive technology.
        let said = plain(lang, e, None);
        let in_view = is_open || rows::next_in_view(ui, density);
        if in_view {
            self.on_view.extend(path_of(e).map(str::to_string));
        }
        let name = if in_view { plain(lang, e, Some(self.apart)) } else { said.clone() };
        let call = matches!(e.what, What::Call { .. });
        let line = match &e.what {
            What::Call { .. } => e.result.as_deref().map(shown_path).unwrap_or_default(),
            What::Disconnected { reason } => shown_path(&gone_reason(lang, reason)),
            _ => String::new(),
        };
        let shown = rows::row(
            ui,
            list,
            egui::Id::unique(("agent-entry", e.id)),
            density,
            Row {
                icon,
                colour,
                name: &name,
                said: &said,
                line: &line,
                status: call.then_some((status, colour)),
                figure: Some(Figure::words(e.clock.clone())),
                share: None,
                open: is_open,
            },
        );
        if shown.toggled {
            *self.toggled = Some((!is_open).then_some(e.id));
        }
        if !is_open {
            return;
        }
        rows::details(ui, density, &shown, |ui| {
            // Where the target says it anyway, a cut call is not said twice.
            let targeted = matches!(&e.what, What::Call { tool, .. } if [tools::SCAN, tools::TREE, tools::EXPLAIN].contains(&tool.as_str()));
            if shown.cut && !targeted {
                rows::para(ui, density, Text::Line, &said, p.text);
            }
            let client = shown_name(&e.client);
            match &e.what {
                What::Call { tool, target } => {
                    let who = format!("{client} \u{b7} {}", shown_path(tool));
                    rows::para(ui, density, Text::Line, &who, p.text_2);
                    if tool == tools::REQUEST_APPLY {
                        rows::mono(ui, density, &format!("{} {}", lang.t(Msg::AppDetailPlan), shown_hash(target)));
                    } else if !target.is_empty() {
                        rows::mono(ui, density, &shown_path(target));
                    }
                }
                _ => {
                    rows::para(ui, density, Text::Line, &client, p.text_2);
                }
            }
            // What the row's line says whole is not said again.
            if matches!(e.what, What::Disconnected { .. }) && shown.line_cut {
                rows::para(ui, density, Text::Line, &line, p.text_2);
            }
            if let Some(result) = e.result.as_ref().filter(|_| !call || shown.line_cut) {
                rows::para(ui, density, Text::Line, &shown_path(result), p.text_2);
            }
        });
    }
}

impl Screen {
    pub(in crate::ui) const OWNS_TITLE: bool = true;

    /// Takes what a balloon of the screen `from` asked: it stays until another screen is shown.
    pub(super) fn ask(&mut self, from: View, request: String) {
        (self.asked, self.copied, self.command, self.wants_focus) = (Some((from, request)), false, None, true);
    }

    /// Another screen drops what was asked here.
    pub(super) fn leave(&mut self) {
        (self.asked, self.command, self.wants_focus) = (None, None, false);
    }

    /// Whether a request stands on this screen: it then has no balloon.
    pub(super) fn holds_request(&self) -> bool {
        self.asked.is_some()
    }

    /// Draws the screen. Returns where "Not now" takes the person back to.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) -> Option<View> {
        let window = ui.ctx().viewport_rect().size();
        let density = Density::of(window.x, window.y);
        let mut entries = core.log.entries();
        entries.reverse();
        let asked = agent_asks(core);
        let open = core.shared.lock().unwrap().agent.open;
        let none = none_connected(core);
        let connected = core.control.state().client.is_some();
        let pending = self.asked.clone();
        let (title, lead, error) = state(lang, core, pending.is_some());
        let width = rows::column_width(ui);
        let finding = (density != Density::Regular)
            .then(|| rows::finding_height(ui, density, width, &title, lead.as_deref(), error.as_deref()));

        // A list scrolled down stays still when entries arrive above what is on screen, and when a
        // finding that scrolls with it changes.
        let newest = entries.first().map_or(0, |e| e.id);
        let added = entries.iter().take_while(|e| e.id > self.newest).count();
        // What tells how to connect stands above the rows, and goes and comes with what is said.
        let above = match (none, density) {
            (true, _) => self.connect_height,
            // In a smaller window the link to the settings scrolls with the list too.
            (false, Density::Regular) => 0.0,
            (false, _) if pending.is_some() => 0.0,
            (false, _) => link_height(ui, lang, density),
        };
        let grown = self.finding.zip(finding).map_or(0.0, |(old, new)| new - old) + above - self.above;
        // Each entry adds a row under its hairline.
        let moved = added as f32 * (rows::height(ui, density) + 1.0) + grown;
        let offset = (self.newest > 0 && moved != 0.0 && self.offset > 0.0).then_some((self.offset + moved).max(0.0));
        self.newest = newest;
        self.finding = finding;

        let mut toggled = None;
        let mut back = None;
        let (longer, mut on_view) = (self.apart.clone(), Vec::new());
        let head = |ui: &mut Ui| {
            rows::finding(ui, density, &title, lead.as_deref(), error.as_deref(), None);
            // With no agent the link ends what tells how to connect one, and after a request it
            // follows the request.
            if !none && pending.is_none() {
                settings_link(ui, lang, core, density, false);
            }
        };
        let body = |ui: &mut Ui, list: &mut rows::List| {
            let p = Palette::of(ui);
            let mut listed = Listed { lang, density, asked, open, toggled: &mut toggled, apart: &longer, on_view: &mut on_view };
            let from = ui.cursor().top();
            self.above = above;
            if none {
                back = self.connect(ui, lang, core, density, pending.as_ref());
                (self.above, self.connect_height) = (ui.cursor().top() - from, ui.cursor().top() - from);
                if pending.is_some() {
                    return;
                }
            } else if let Some((from, request)) = &pending {
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = density.pick(9.0, 6.0, 4.0);
                    if connected {
                        ask::ask_box(ui, lang, density, ask::REQUEST, request, &mut self.copied, Text::Section.font(density), false);
                    } else {
                        // Refused, or the link is broken: the request waits, with no way in.
                        waiting(ui, density, request);
                        if not_now(ui, lang, density, std::mem::take(&mut self.wants_focus)) {
                            back = Some(*from);
                        }
                    }
                });
                // It ends the screen of a request that waits for a way in.
                settings_link(ui, lang, core, density, !connected);
                ui.add_space(density.pick(6.0, 4.0, 2.0));
            }
            if entries.is_empty() {
                rows::para(ui, density, Text::Line, lang.t(Msg::AppNoActivity), p.text_2);
            }
            for e in &entries {
                listed.entry(ui, list, e);
            }
        };
        // One clock for the app's run: what arrives later is just there.
        let enter = Some((egui::Id::unique("agent-enter"), core.platform.read().motion()));
        self.offset = rows::column(ui, density, "agent", offset, enter, head, body);
        // Only what is on view is looked at, and another frame is drawn only when it changes.
        let longer = apart(on_view);
        if longer != self.apart {
            self.apart = longer;
            ui.ctx().request_repaint();
        }
        if let Some(open) = toggled {
            core.shared.lock().unwrap().agent.open = open;
            ui.ctx().request_repaint();
        }
        back
    }

    /// How to connect an agent: the request that waits for one, the two steps with their
    /// commands, the way back, what an agent gets to see and the assistant's settings. Returns
    /// where "Not now" goes back to.
    fn connect(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, d: Density, pending: Option<&(View, String)>) -> Option<View> {
        let p = Palette::of(ui);
        let gap = d.pick(10.0, 6.0, 4.0);
        let line = |ui: &mut Ui, style: Text, text: &str, colour: Color32| {
            rows::para(ui, d, style, text, colour);
        };
        let mut back = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = gap;
            if let Some((_, request)) = pending {
                waiting(ui, d, request);
            }
            line(ui, Text::Line, &format!("1. {}", lang.t(Msg::ConnectRun)), p.text_2);
            self.commands(ui, lang, d);
            line(ui, Text::Line, &format!("2. {}", lang.t(Msg::ConnectReturn)), p.text_2);
            line(ui, Text::Open, lang.t(Msg::ConnectZip), p.text_2);
            if let Some((from, _)) = pending {
                if not_now(ui, lang, d, false) {
                    back = Some(*from);
                }
            }
            line(ui, Text::Open, lang.t(Msg::ConnectPrivacy), p.text_2);
            settings_link(ui, lang, core, d, true);
        });
        back
    }

    /// Each agent's name over a box as wide as the column, with its command, which can be
    /// selected, at the left and "Copy command" at the right; where the two do not fit side by
    /// side, the button goes under the command. Both boxes are laid out alike.
    fn commands(&mut self, ui: &mut Ui, lang: Lang, d: Density) {
        let p = Palette::of(ui);
        let font = command_font(d);
        let (margin, between) = (d.pick(10.0, 8.0, 6.0), 12.0);
        let copy = Button { large: true, ..Button::new(Kind::Secondary, Icon::Copy, lang.t(Msg::ConnectCopyCommand), d) };
        let button = copy.measure(ui, ui.available_width()).x;
        let wide = COMMANDS.iter().map(|c| ui.painter().layout_no_wrap(c.1.to_string(), font.clone(), p.text).size().x);
        let room = ui.available_width() - 2.0 * (margin + 1.0);
        let beside = wide.fold(0.0, f32::max) + between + button <= room;
        for (n, (agent, command)) in COMMANDS.into_iter().enumerate() {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(between, 4.0);
                let mut name = Text::OpenStrong.font(d);
                if d != Density::Tiny {
                    name.size = 14.0;
                }
                ui.add(egui::Label::new(egui::RichText::new(agent).font(name).color(p.text)).wrap());
                let frame = egui::Frame::new().stroke(egui::Stroke::new(1.0, p.border)).corner_radius(9.0);
                frame.inner_margin(margin).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let shown = |ui: &mut Ui| {
                        let mut job = egui::text::LayoutJob::simple(command.to_string(), font.clone(), p.text, ui.available_width());
                        if beside {
                            job.wrap.max_width = f32::INFINITY;
                        }
                        ui.add(egui::Label::new(job).selectable(true));
                    };
                    if beside {
                        let height = Button::base_height(d);
                        let across = egui::Layout::left_to_right(egui::Align::Center);
                        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), height), across, |ui| {
                            shown(ui);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.copy_command(ui, lang, d, n, agent, command));
                        });
                    } else {
                        shown(ui);
                        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| self.copy_command(ui, lang, d, n, agent, command));
                    }
                });
            });
        }
    }

    fn copy_command(&mut self, ui: &mut Ui, lang: Lang, d: Density, n: usize, agent: &str, command: &str) {
        let copied = self.command == Some(n);
        let text = lang.t(if copied { Msg::AskCopied } else { Msg::ConnectCopyCommand });
        let name = format!("{text} ({agent})");
        let icon = if copied { Icon::Check } else { Icon::Copy };
        let button = Button { name: Some(&name), large: true, ..Button::new(Kind::Secondary, icon, text, d) };
        let response = ui.push_id(("copy-command", n), |ui| ui.add(button)).inner;
        if n == 0 && std::mem::take(&mut self.wants_focus) {
            response.request_focus();
            ui.ctx().request_repaint();
        }
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        if response.clicked() && !second_click(ui, &response) {
            ui.ctx().copy_text(command.to_string());
            self.command = Some(n);
            ui.ctx().request_repaint();
        }
    }
}

/// A command to be typed, no smaller than 14 points above the smallest window.
fn command_font(d: Density) -> egui::FontId {
    let mut font = Text::OpenPath.font(d);
    if d != Density::Tiny {
        font.size = 14.0;
    }
    font
}

/// The request that waits for an agent, in quotes, at the size of a row's line.
fn waiting(ui: &mut Ui, d: Density, request: &str) {
    ask::card(ui, Text::Line.font(d), d, &format!("\u{201c}{request}\u{201d}"));
}

/// "Not now", with the focus if it `wants_focus`. Whether it was pressed.
fn not_now(ui: &mut Ui, lang: Lang, d: Density, wants_focus: bool) -> bool {
    let button = Button { large: true, ..Button::new(Kind::Secondary, Icon::Back, lang.t(Msg::ConnectNotNow), d) };
    let response = ui.add(button);
    if wants_focus {
        response.request_focus();
        ui.ctx().request_repaint();
    }
    if response.gained_focus() || wants_focus {
        response.scroll_to_me(None);
    }
    response.clicked() && !second_click(ui, &response)
}

/// The height the link takes in a head, its room around it.
fn link_height(ui: &Ui, lang: Lang, density: Density) -> f32 {
    let button = link_button(lang, density, false);
    density.pick(6.0, 4.0, 2.0) + button.measure(ui, ui.available_width()).y + density.pick(8.0, 4.0, 2.0)
}

/// `large` on the connecting screen, where nothing but its small print is under 14 points.
fn link_button(lang: Lang, density: Density, large: bool) -> Button<'static> {
    Button { large, ..Button::new(Kind::Quiet, Icon::Settings, lang.t(Msg::AssistSettingsLink), density) }
}

/// The link to the assistant's settings.
fn settings_link(ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, density: Density, large: bool) {
    ui.add_space(density.pick(6.0, 4.0, 2.0));
    let button = link_button(lang, density, large);
    let response = ui.add(button);
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if response.clicked() && !second_click(ui, &response) {
        ui.data_mut(|d| d.insert_temp(super::settings::assistant_wish(), true));
        core.open_settings();
    }
    ui.add_space(density.pick(8.0, 4.0, 2.0));
}

/// Whether a request of the agent is open: the person has not answered it.
pub(super) fn agent_asks(core: &AppCore) -> bool {
    core.shared.lock().unwrap().approval.approval.as_ref().is_some_and(|a| a.agent.is_some())
}

/// How a call stands, in words, colour and icon. With `asked` (see [`agent_asks`]), the agent's
/// running request to apply waits for the person; the log keeps it as running.
pub(super) fn status_of(lang: Lang, e: &Entry, asked: bool, p: &Palette) -> (&'static str, Color32, Icon) {
    let request = matches!(&e.what, What::Call { tool, .. } if tool == wdc_core::tools::REQUEST_APPLY);
    let (msg, colour, icon) = match e.status {
        Status::Running if asked && request => (Msg::AppStatusWaitingForYou, p.amber, Icon::Clock),
        Status::Running => (Msg::AppStatusRunning, p.blue, Icon::Play),
        Status::Waiting => (Msg::AppStatusWaiting, p.amber, Icon::Clock),
        Status::Done => (Msg::AppStatusDone, p.teal, Icon::Check),
        Status::Failed => (Msg::AppStatusFailed, p.red, Icon::Close),
        Status::Info => (Msg::AppStatusInfo, p.text_3, Icon::Info),
    };
    (lang.t(msg), colour, icon)
}

/// What a call did or a session went through, in a line: the paths and reasons in it come from
/// outside the app.
pub(super) fn describe(lang: Lang, e: &Entry) -> String {
    let line = match &e.what {
        What::Connected => lang.t(Msg::AppActConnected).to_string(),
        What::Disconnected { reason } => lang.fmt(Msg::AppActDisconnected, &[("reason", &gone_reason(lang, reason))]),
        What::Paused => lang.t(Msg::AppActPaused).to_string(),
        What::Resumed => lang.t(Msg::AppActResumed).to_string(),
        What::Call { tool, target } => match tool.as_str() {
            wdc_core::tools::SCAN => lang.fmt(Msg::AppActScanning, &[("roots", target)]),
            wdc_core::tools::TREE => lang.fmt(Msg::AppActTree, &[("path", target)]),
            wdc_core::tools::DIFF => lang.t(Msg::AppActDiff).to_string(),
            wdc_core::tools::SYSTEM_ITEMS => lang.t(Msg::AppActSystem).to_string(),
            wdc_core::tools::PROGRAMS => lang.t(Msg::AppActPrograms).to_string(),
            wdc_core::tools::EXPLAIN => lang.fmt(Msg::AppActExplain, &[("path", target)]),
            wdc_core::tools::PLAN => lang.t(Msg::AppActPlan).to_string(),
            wdc_core::tools::QUARANTINE => lang.t(Msg::AppActQuarantine).to_string(),
            wdc_core::tools::REQUEST_APPLY => lang.fmt(Msg::AppActRequestApply, &[("hash", &shown_hash(target))]),
            wdc_core::tools::REPLY => lang.t(Msg::AppCallReply).to_string(),
            other => format!("{other} {target}"),
        },
    };
    shown_path(&line)
}

/// Why an agent is gone, in the person's language, for the reasons the engine gives; any other
/// is shown as it came.
fn gone_reason(lang: Lang, reason: &str) -> String {
    let message = match reason {
        DISCONNECTED_BY_HUMAN => Msg::AppGoneByYou,
        CLOSED => Msg::AppGoneClosed,
        ENDED => Msg::AppGoneEnded,
        INVALID => Msg::AppGoneInvalid,
        other => return other.to_string(),
    };
    lang.t(message).to_string()
}

/// The other reasons of `wdc_core::link`'s session, which it writes in place.
const CLOSED: &str = "the agent closed the connection";
const ENDED: &str = "the agent ended the session";
const INVALID: &str = "the agent sent an invalid message";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::View;
    use crate::testing::{hostile, shows_and_never_obeys, until, Agent, Fixture, Window, AGENT};

    #[test]
    fn the_engines_reasons_are_told_in_the_persons_language_and_others_as_they_came() {
        let engine = include_str!("../../../wdc-core/src/link/mod.rs");
        for (reason, message) in [
            (DISCONNECTED_BY_HUMAN, Msg::AppGoneByYou),
            (CLOSED, Msg::AppGoneClosed),
            (ENDED, Msg::AppGoneEnded),
            (INVALID, Msg::AppGoneInvalid),
        ] {
            assert!(engine.contains(&format!("\"{reason}\"")), "the engine no longer says {reason:?}");
            for lang in [Lang::En, Lang::PtBr] {
                assert_eq!(gone_reason(lang, reason), lang.t(message));
                let entry = Entry {
                    what: What::Disconnected { reason: reason.to_string() },
                    ..entry_of("demo")
                };
                assert!(describe(lang, &entry).ends_with(lang.t(message)));
            }
        }
        assert_eq!(gone_reason(Lang::PtBr, "demo reason"), "demo reason");
    }

    /// An entry as the log makes it.
    fn entry_of(client: &str) -> Entry {
        let folder = wdc_testkit::fresh_dir("agent-reasons");
        let log = wdc_core::activity::Log::new(&folder);
        log.push(client, What::Connected, Status::Info);
        let entry = log.entries().remove(0);
        wdc_testkit::remove_tree(&folder);
        entry
    }

    #[test]
    fn a_long_client_name_or_failure_does_not_widen_the_activity_panel() {
        use wdc_core::activity::{Status, What};
        for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
            for (n, word) in [format!("x.{}", "x".repeat(400)), format!("C:\\{}", "y".repeat(400)), "z".repeat(400)].iter().enumerate() {
                let f = Fixture::new(&format!("screen-activity-{width}-{n}"));
                let mut window = Window::new(&f, width, height);
                f.core.set_view(View::Agent);
                window.draw();
                let edge = |window: &Window| window.widgets.iter().find(|w| w.role == eframe::egui::accesskit::Role::Heading).expect("the title").rect.left();
                let before = edge(&window);
                let client: String = word.chars().take(80).collect();
                let entry = f.core.log.push(&client, What::Call { tool: "tree".into(), target: "demo".into() }, Status::Running);
                f.core.log.update(entry, Status::Failed, Some(word.clone()), None);
                window.draw();
                assert!((edge(&window) - before).abs() < 0.5, "{width} {n}: the panel grew from {before} to {}", edge(&window));
                // The client and the result are whole in what the row opens to.
                f.core.shared.lock().unwrap().agent.open = Some(entry);
                window.draw();
                assert!((edge(&window) - before).abs() < 0.5, "{width} {n}: open, the panel grew to {}", edge(&window));
                let who = format!("{client} \u{b7} tree");
                assert!(window.find(&who).is_some() && window.find(word).is_some(), "{width} {n}: {:#?}", window.widgets);
                let texts: Vec<_> = window.widgets.iter().filter(|w| w.text.contains(&word[word.len() - 40..]) || w.text == who).collect();
                assert!(texts.len() >= 2, "the client and the result");
                assert!(texts.iter().all(|w| w.rect.left() >= before - 0.5 && w.rect.right() <= width), "{width} {n}: {texts:?}");
            }
        }
    }

    #[test]
    fn a_long_path_in_the_agents_activity_keeps_every_line_inside_it() {
        use wdc_core::activity::{Status, What};
        for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
            for lang in [Lang::En, Lang::PtBr] {
                for drawn_before in [false, true] {
                    let f = Fixture::new(&format!("review-activity-{width}-{}-{drawn_before}", lang.tag()));
                    *f.core.lang.lock().unwrap() = lang;
                    f.core.set_view(View::Agent);
                    // Where the list begins with an empty history.
                    let mut empty = Window::new(&f, width, height);
                    empty.draw();
                    let begins = empty.widget(lang.t(Msg::AppNoActivity)).rect.left();
                    let mut window = Window::new(&f, width, height);
                    if drawn_before {
                        window.draw();
                    }
                    let path = format!(r"C:\{}", "y".repeat(297));
                    let entry = f.core.log.push("Demo Agent", What::Call { tool: "tree".into(), target: path.clone() }, Status::Running);
                    f.core.log.update(entry, Status::Done, None, None);
                    window.draw();
                    let title = window.widgets.iter().find(|w| w.role == eframe::egui::accesskit::Role::Heading).expect("the title").rect;
                    assert!((title.left() - begins).abs() < 0.5, "{width} {lang:?} {drawn_before}: {title:?} {begins}");
                    // The list's line, under the title: the strip says the last call too.
                    let listed = |w: &&crate::testing::Widget| w.rect.top() > title.bottom() && w.text.contains(&path[path.len() - 40..]);
                    let line = window.widgets.iter().find(listed).expect("the call").rect;
                    assert!(line.left() >= begins - 0.5 && line.right() <= window.size.x, "{width} {lang:?} {drawn_before}: {line:?}");
                    let wide: Vec<_> = window.widgets.iter().filter(|w| w.rect.left() < -0.5 || w.rect.right() > width + 0.5).collect();
                    assert!(wide.is_empty(), "{width} {lang:?} {drawn_before}: {wide:?}");
                }
            }
        }
    }

    #[test]
    fn a_path_from_outside_in_the_activity_and_the_strip_is_shown_and_never_obeyed() {
        use wdc_core::tools;
        let f = Fixture::new("agent-hostile");
        f.core.set_view(View::Agent);
        let _agent = Agent::connect(&f);
        for (tool, tag) in [(tools::SCAN, "scan"), (tools::TREE, "tree"), (tools::EXPLAIN, "explain"), ("demo-tool", "other")] {
            let call = What::Call { tool: tool.into(), target: hostile(tag) };
            let entry = f.core.log.push("Demo Agent", call, Status::Running);
            f.core.log.update(entry, Status::Failed, Some(hostile(&format!("result-{tag}"))), None);
        }
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        shows_and_never_obeys(&window, &["scan", "tree", "explain", "other", "result-scan", "result-other"]);
        // The strip says the last call, on any screen.
        f.core.set_view(View::Growth);
        window.draw();
        shows_and_never_obeys(&window, &["other"]);
    }

    fn open(f: &Fixture, width: f32, height: f32) -> Window {
        f.core.set_view(View::Agent);
        let mut window = Window::new(f, width, height);
        window.draw();
        window
    }

    #[test]
    fn who_is_connected_and_in_what_state_is_said_in_words() {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("agent-states-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            // The page's one heading says the state; only no agent has a line under it.
            let says = |title: Msg, lead: Option<Msg>| {
                let window = open(&f, 1120.0, 720.0);
                assert_eq!(window.headings(), [lang.t(title)], "{:#?}", window.widgets);
                if let Some(lead) = lead {
                    assert!(window.shows(&lang.t(lead).replace('`', "")), "{title:?}: {:#?}", window.widgets);
                }
            };
            says(Msg::ConnectTitle, Some(Msg::AppScreenNoAgentLead));
            let _agent = Agent::connect(&f);
            says(Msg::AppScreenConnected, None);
            f.core.pause_agent();
            says(Msg::AppScreenPaused, None);
            f.core.shared.lock().unwrap().link_error = Some("demonstration error".into());
            says(Msg::AppScreenPaused, None);
            assert!(open(&f, 1120.0, 720.0).find("demonstration error").is_some(), "a line under the lead");
            f.core.shared.lock().unwrap().link_error = None;
            f.core.disconnect_agent();
            until("the disconnection", || f.core.control.state().client.is_none());
            says(Msg::AppScreenRefused, None);
            f.core.shared.lock().unwrap().link_error = Some("demonstration error".into());
            let window = open(&f, 1120.0, 720.0);
            assert!(window.find(lang.t(Msg::AppScreenLinkError)).is_some() && window.find("demonstration error").is_some());
        }
    }

    #[test]
    fn a_request_not_answered_reads_waiting_for_you() {
        let f = Fixture::new("agent-waiting");
        let plan = f.long_plan(1);
        let mut agent = Agent::connect(&f);
        agent.apply(&plan, false);
        f.open_id();
        f.core.decide_later();
        let window = open(&f, 1120.0, 720.0);
        assert!(window.find(Lang::En.t(Msg::AppStatusWaitingForYou)).is_some(), "{:#?}", window.widgets);
        // Its row is the newest one of the list.
        assert!(rows_named(&window, Lang::En.t(Msg::AppCallApply))[0].rect.top() < rows_named(&window, "Demo Agent connected")[0].rect.top());
        f.core.disconnect_agent();
        assert!(agent.result().is_err());
    }

    #[test]
    fn a_path_is_told_by_its_last_two_parts_and_whole_in_the_name() {
        assert_eq!(short_path(r"C:\Users\demo\pip\Cache"), r"pip\Cache");
        assert_eq!(short_path(r"C:\demo"), r"C:\demo");
        assert_eq!(short_roots(r"C:\Users\demo\a, D:\x\y\z, E:\w"), r"demo\a +2");
        assert_eq!(short_roots(r"C:\demo\one, two"), r"demo\one, two");
        let f = Fixture::new("agent-short");
        let target = r"C:\Users\demo\AppData\Local\pip\Cache";
        let id = f.core.log.push(AGENT, What::Call { tool: tools::TREE.into(), target: target.into() }, Status::Running);
        f.core.log.update(id, Status::Done, None, None);
        let window = open(&f, 1120.0, 720.0);
        assert!(window.painted.iter().any(|p| p.text == r"Look at pip\Cache"), "{:#?}", window.painted);
        let row = window.widgets.iter().find(|w| w.text.starts_with("Look at ")).expect("the row");
        assert!(row.text.contains(target), "{row:?}");
    }

    #[test]
    fn two_paths_on_view_that_read_the_same_are_told_apart_in_their_lines() {
        let f = Fixture::new("agent-twins");
        let said = [r"C:\demo\a\web\dist", r"C:\demo\b\web\dist", r"C:\demo\c\pip\Cache", r"C:\demo\c\pip\Cache"];
        for target in said {
            f.core.log.push(AGENT, What::Call { tool: tools::TREE.into(), target: target.into() }, Status::Done);
        }
        let mut window = open(&f, 1120.0, 2000.0);
        window.draw();
        for line in [r"Look at a\web\dist", r"Look at b\web\dist", r"Look at pip\Cache"] {
            assert!(window.painted.iter().any(|p| p.text == line), "{line}: {:#?}", window.painted);
        }
    }

    fn scroll(window: &mut Window, at: eframe::egui::Pos2) {
        let scroll = eframe::egui::Event::MouseWheel {
            unit: eframe::egui::MouseWheelUnit::Point,
            delta: eframe::egui::vec2(0.0, -300.0),
            phase: eframe::egui::TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        };
        window.frame(vec![eframe::egui::Event::PointerMoved(at), scroll]);
        for _ in 0..30 {
            window.frame(Vec::new());
        }
    }

    /// The rows of the list whose name starts so, top to bottom.
    fn rows_named(window: &Window, start: &str) -> Vec<crate::testing::Widget> {
        window.rows().into_iter().filter(|w| w.text.starts_with(start)).collect()
    }

    /// The rows of the list, top to bottom.
    fn rows(window: &Window) -> Vec<crate::testing::Widget> {
        let button = eframe::egui::accesskit::Role::Button;
        let mut rows: Vec<_> = window.widgets.iter().filter(|w| w.role == button && w.text.starts_with("Look at ")).cloned().collect();
        rows.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
        rows
    }

    fn folder(f: &Fixture, client: &str, n: usize) {
        let target = format!(r"C:\demo\folder-{n:02}");
        f.core.log.push(client, What::Call { tool: tools::TREE.into(), target }, Status::Done);
    }

    #[test]
    fn a_list_at_the_top_stays_at_the_top_when_an_entry_arrives() {
        let f = Fixture::new("agent-top");
        (0..30).for_each(|n| folder(&f, AGENT, n));
        let mut window = open(&f, 1120.0, 720.0);
        let before = rows(&window)[0].rect.top();
        folder(&f, AGENT, 30);
        window.draw();
        window.draw();
        let first = rows(&window)[0].clone();
        assert!(first.text.contains("folder-30") && (first.rect.top() - before).abs() < 0.5, "{first:?} {before}");
    }

    #[test]
    fn every_call_is_one_list_newest_first_with_its_status_as_a_label_and_its_clock() {
        let f = Fixture::new("agent-one-list");
        let _agent = Agent::connect(&f);
        folder(&f, AGENT, 1);
        folder(&f, "Other Agent", 2);
        folder(&f, AGENT, 2);
        let window = open(&f, 1120.0, 900.0);
        let order: Vec<String> = rows(&window).iter().map(|w| w.text.split(',').next().unwrap().to_string()).collect();
        assert_eq!(order.len(), 3, "{order:?}");
        assert!(order[0].ends_with("folder-02") && order[1].ends_with("folder-02") && order[2].ends_with("folder-01"), "{order:?}");
        // Repeated calls are not merged, and each entry has its own clock and status.
        for row in rows(&window) {
            let inside = |said: &str| window.all(said).iter().filter(|w| row.rect.contains_rect(w.rect)).count();
            assert_eq!(inside(Lang::En.t(Msg::AppStatusDone)), 1, "{row:?}: {:#?}", window.widgets);
        }
        let entries = f.core.log.entries();
        for e in &entries {
            let of_that_time = entries.iter().filter(|o| o.clock == e.clock).count();
            assert_eq!(window.all(&e.clock).len(), of_that_time, "{:#?}", window.widgets);
        }
    }

    #[test]
    fn a_row_closes_on_a_second_press_and_another_takes_its_place() {
        let f = Fixture::new("agent-open");
        folder(&f, AGENT, 1);
        folder(&f, AGENT, 2);
        let ids: Vec<u64> = f.core.log.entries().iter().map(|e| e.id).collect();
        let mut window = open(&f, 1120.0, 900.0);
        let is_open = || f.core.shared.lock().unwrap().agent.open;
        let at = |window: &Window, n: &str| rows(window).iter().find(|w| w.text.contains(n)).expect("the row").rect.center();
        let click = |window: &mut Window, n: &str| {
            let to = at(window, n);
            window.click_at(to);
            window.draw();
        };
        click(&mut window, "folder-01");
        assert_eq!(is_open(), Some(ids[0]));
        click(&mut window, "folder-02");
        assert_eq!(is_open(), Some(ids[1]), "another replaces it");
        click(&mut window, "folder-02");
        assert_eq!(is_open(), None, "a second click closes");
        let to = at(&window, "folder-01");
        window.tab_to(to);
        window.key(eframe::egui::Key::Enter);
        assert_eq!(is_open(), Some(ids[0]));
        window.key(eframe::egui::Key::Enter);
        assert_eq!(is_open(), None, "a second Enter closes");
    }

    #[test]
    fn what_is_on_screen_stays_still_when_an_entry_arrives() {
        for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (427.0, 267.0), (320.0, 200.0)] {
            let f = Fixture::new(&format!("agent-still-{width}"));
            (0..30).for_each(|n| folder(&f, AGENT, n));
            let mut window = open(&f, width, height);
            scroll(&mut window, eframe::egui::pos2(width / 2.0, height / 2.0));
            let row = rows(&window).into_iter().find(|w| w.rect.top() > height / 3.0).expect("a row on screen");
            let top = |window: &Window| rows(window).iter().find(|w| w.text == row.text).expect("the row").rect.top();
            folder(&f, AGENT, 30);
            window.draw();
            window.draw();
            assert!((top(&window) - row.rect.top()).abs() < 1.0, "{width}: {} {}", row.rect.top(), top(&window));
        }
    }

    #[test]
    fn what_is_on_screen_stays_still_when_a_link_error_appears_in_a_finding_that_scrolls() {
        for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
            let f = Fixture::new(&format!("agent-still-error-{width}"));
            (0..30).for_each(|n| folder(&f, AGENT, n));
            let mut window = open(&f, width, height);
            scroll(&mut window, eframe::egui::pos2(width / 2.0, height / 2.0));
            // Past all that the error takes away from above the rows: less than that cannot be kept still.
            scroll(&mut window, eframe::egui::pos2(width / 2.0, height / 2.0));
            let row = rows(&window).into_iter().find(|w| w.rect.top() > height / 3.0).expect("a row on screen");
            let top = |window: &Window| rows(window).iter().find(|w| w.text == row.text).expect("the row").rect.top();
            for error in [Some("demonstration error".to_string()), None] {
                f.core.shared.lock().unwrap().link_error = error.clone();
                window.draw();
                window.draw();
                assert!((top(&window) - row.rect.top()).abs() < 1.0, "{width} {error:?}: {} {}", row.rect.top(), top(&window));
            }
        }
    }

    #[test]
    fn an_open_call_says_again_only_what_its_line_cut() {
        said_once(true);
    }

    /// Its sister: with no agent connected, what tells how to connect one stands above the list.
    #[test]
    fn an_open_call_under_the_way_to_connect_says_again_only_what_its_line_cut() {
        said_once(false);
    }

    fn said_once(refused: bool) {
        for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
            let long = format!("demonstration {}end", "of a long result ".repeat(20));
            let whole = "a demonstration result";
            for (n, call, said) in [(0, true, whole), (1, true, long.as_str()), (2, false, whole), (3, false, long.as_str())] {
                let f = Fixture::new(&format!("agent-said-once-{refused}-{width}-{n}"));
                let id = if call {
                    let id = f.core.log.push(AGENT, What::Call { tool: tools::PLAN.into(), target: String::new() }, Status::Running);
                    f.core.log.update(id, Status::Done, Some(said.into()), None);
                    id
                } else {
                    f.core.log.push(AGENT, What::Disconnected { reason: said.into() }, Status::Info)
                };
                f.core.shared.lock().unwrap().agent.open = Some(id);
                // Refused, nothing stands above the list.
                if refused {
                    f.core.control.disconnect();
                }
                let mut window = open(&f, width, height);
                if !refused {
                    assert!(window.find(Lang::En.t(Msg::ConnectTitle)).is_some(), "the premise: {:#?}", window.widgets);
                    scroll(&mut window, eframe::egui::pos2(width / 2.0, height / 2.0));
                    scroll(&mut window, eframe::egui::pos2(width / 2.0, height / 2.0));
                }
                let in_tree = window.widgets.iter().filter(|w| w.text.contains(said)).count();
                if said == whole {
                    let drawn = window.painted.iter().filter(|p| p.text.contains(said)).count();
                    assert_eq!((in_tree, drawn), (1, 1), "{width} {n}: {:#?}", window.widgets);
                } else {
                    // In the row's name, and whole in what it opens to.
                    assert_eq!(in_tree, 2, "{width} {n}: {:#?}", window.widgets);
                    assert!(window.find(said).is_some(), "{width} {n}: {:#?}", window.widgets);
                }
            }
        }
    }

    #[test]
    fn a_call_cut_only_in_its_name_does_not_say_its_result_again() {
        cut_in_its_name(true);
    }

    #[test]
    fn a_call_under_the_way_to_connect_does_not_say_its_result_again() {
        cut_in_its_name(false);
    }

    fn cut_in_its_name(refused: bool) {
        let result = "a demonstration result";
        for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
            let f = Fixture::new(&format!("{refused}-agent-name-cut-{width}"));
            let target = format!(r"C:\demo\{}", "long-folder-".repeat(20));
            let id = f.core.log.push(AGENT, What::Call { tool: tools::TREE.into(), target }, Status::Running);
            f.core.log.update(id, Status::Done, Some(result.into()), None);
            f.core.shared.lock().unwrap().agent.open = Some(id);
            // Refused, nothing stands above the list.
            if refused {
                f.core.control.disconnect();
            }
            let mut window = open(&f, width, height);
            if !refused {
                assert!(window.find(Lang::En.t(Msg::ConnectTitle)).is_some(), "the premise: {:#?}", window.widgets);
                scroll(&mut window, eframe::egui::pos2(width / 2.0, height / 2.0));
                scroll(&mut window, eframe::egui::pos2(width / 2.0, height / 2.0));
            }
            // The premise: the name is cut and the line is whole.
            assert!(window.painted.iter().any(|p| p.elided && p.text.starts_with("Look at ")), "{width}: {:#?}", window.painted);
            assert!(window.painted.iter().any(|p| !p.elided && p.text.contains(result)), "{width}: {:#?}", window.painted);
            let in_tree = window.widgets.iter().filter(|w| w.text.contains(result)).count();
            let drawn = window.painted.iter().filter(|p| p.text.contains(result)).count();
            assert_eq!((in_tree, drawn), (1, 1), "{width}: {:#?}", window.widgets);
        }
    }

    #[test]
    fn a_list_longer_than_the_window_still_has_a_clock_for_every_entry() {
        let f = Fixture::new("agent-clocks");
        (0..40).for_each(|n| folder(&f, AGENT, n));
        let window = open(&f, 1120.0, 720.0);
        let mut clocks: Vec<String> = f.core.log.entries().into_iter().map(|e| e.clock).collect();
        clocks.sort();
        clocks.dedup();
        let found: usize = clocks.iter().map(|c| window.all(c).len()).sum();
        assert_eq!(found, 40, "{:#?}", window.widgets);
    }
}
