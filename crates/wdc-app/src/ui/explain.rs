//! "Explain": first whether this can go, in plain words; then its size, what happens if it goes
//! and how to undo; the rest on one click.

use std::sync::Arc;

use eframe::egui::{self, accesskit::Role, pos2, text::LayoutJob, vec2, Color32, Rect, Sense, Stroke, StrokeKind, WidgetInfo};

use wdc_core::act::Forbid;
use wdc_core::explain::{Explanation, ManualSteps, WhyNot};
use wdc_core::fmt;
use wdc_core::fsops::holder_names;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::left_out_for_size;
use wdc_core::rules::{Class, CondResult, Found, Origin};

use super::decide::Scroll;
use super::kit::widgets::{cap_middle, column, focus_ring, Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use super::plan::{sentence, title};
use crate::core::notice::shown_path;
use crate::core::{AppCore, View};

/// The widest the page's column grows.
const WIDEST: f32 = 860.0;

/// What the screen says first about an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Gone,
    Link,
    Cleanable,
    Leave,
    Yourself,
    Unknown,
    Program,
    Reports,
    NotNow,
}

/// The first of these that applies, decided from the engine's data alone.
fn verdict(e: &Explanation) -> Verdict {
    let why = |f: fn(&WhyNot) -> bool| e.why_not.iter().any(f);
    let class = |c: Class| e.rule.as_ref().is_some_and(|r| r.class == c);
    if !e.exists {
        return Verdict::Gone;
    }
    if e.kind == "link" || why(|w| *w == WhyNot::IsLink) {
        return Verdict::Link;
    }
    if e.actionable {
        // A draft leaves it out when its size is not known or nothing would be freed.
        return match left_out_for_size(e.complete, e.expected_freed_bytes) {
            None => Verdict::Cleanable,
            Some(_) => Verdict::NotNow,
        };
    }
    if why(|w| matches!(w, WhyNot::NeverTouch | WhyNot::Forbidden { .. } | WhyNot::AllowedRootItself))
        || class(Class::NeverTouch)
        || matches!(e.manual, Some(ManualSteps::Keep { .. }))
    {
        return Verdict::Leave;
    }
    if matches!(e.manual, Some(ManualSteps::Remove { .. })) {
        // Its steps are offered only when being report-only is all that is said against it.
        // What such an item is for is outside the allowed roots, so that is no news either.
        let expected = |w: &WhyNot| matches!(w, WhyNot::ReportOnly | WhyNot::OutsideAllowedRoots);
        return if e.why_not.iter().all(expected) { Verdict::Yourself } else { Verdict::NotNow };
    }
    if why(|w| *w == WhyNot::NoRule) {
        return Verdict::Unknown;
    }
    if why(|w| *w == WhyNot::AppManaged) || class(Class::AppManaged) {
        return Verdict::Program;
    }
    if why(|w| matches!(w, WhyNot::LocalRule | WhyNot::ReportOnly)) {
        return Verdict::Reports;
    }
    Verdict::NotNow
}

fn headline(v: Verdict) -> Msg {
    match v {
        Verdict::Gone => Msg::AppExplainGoneTitle,
        Verdict::Link => Msg::AppExplainLinkTitle,
        Verdict::Cleanable => Msg::AppExplainCleanTitle,
        Verdict::Leave => Msg::AppExplainLeaveTitle,
        Verdict::Yourself => Msg::AppExplainYourselfTitle,
        Verdict::Unknown => Msg::AppExplainUnknownTitle,
        Verdict::Program => Msg::AppExplainProgramTitle,
        Verdict::Reports => Msg::AppExplainReportsTitle,
        Verdict::NotNow => Msg::AppExplainNotNowTitle,
    }
}

/// Why it stays: the first of these that applies.
fn leave(e: &Explanation) -> Option<Msg> {
    let forbid = e.why_not.iter().find_map(|w| match w {
        WhyNot::Forbidden { forbid } => Some(forbid),
        _ => None,
    });
    let never = e.why_not.contains(&WhyNot::NeverTouch) || e.rule.as_ref().is_some_and(|r| r.class == Class::NeverTouch);
    Some(match forbid {
        Some(Forbid::Quarantine) => Msg::AppExplainInQuarantine,
        Some(Forbid::Secrets) => Msg::AppExplainSecrets,
        Some(Forbid::GitRepository) => Msg::AppExplainGit,
        Some(Forbid::PersonalFolder | Forbid::UserProfile | Forbid::OneDrive | Forbid::MessengerData | Forbid::BrowserProfile) => {
            Msg::AppExplainPersonal
        }
        Some(Forbid::VirtualDiskOrMailbox) => Msg::AppExplainDiskFile,
        Some(Forbid::VolumeRoot) => Msg::AppExplainDrive,
        Some(Forbid::Windows | Forbid::ProgramFiles) => Msg::AppExplainSystem,
        None if never => Msg::AppExplainSystem,
        None if e.why_not.contains(&WhyNot::AllowedRootItself) => Msg::AppExplainRootItself,
        None if matches!(e.manual, Some(ManualSteps::Keep { .. })) => Msg::AppExplainUpdate,
        None => return None,
    })
}

/// The sentence for what keeps it from being cleaned now.
fn not_now(lang: Lang, e: &Explanation) -> Option<String> {
    let left_out = left_out_for_size(e.complete, e.expected_freed_bytes).filter(|_| e.actionable);
    // Report-only is no news about an item that only the person removes.
    let first = left_out.as_ref().or_else(|| e.why_not.iter().find(|w| !matches!(w, WhyNot::ReportOnly | WhyNot::LocalRule)))?;
    let open = |names: String, n: usize| {
        let msg = if n == 1 { Msg::AppExplainOpenOne } else { Msg::AppExplainOpen };
        lang.fmt(msg, &[("names", &shown_path(&names))])
    };
    let mut said = match first {
        WhyNot::ConditionNotMet { found: Found::Running { names }, .. } => open(names.join(", "), names.len()),
        WhyNot::HeldOpen { holders } => open(holder_names(holders), holders.len()),
        WhyNot::ConditionNotMet { .. } => lang.t(Msg::AppExplainCondition).into(),
        WhyNot::NotFullyReadable => lang.t(Msg::AppExplainUnread).into(),
        WhyNot::NothingToFree => lang.t(Msg::AppExplainNoGain).into(),
        WhyNot::OutsideAllowedRoots | WhyNot::ResolvesOutsideAllowedRoots { .. } => lang.t(Msg::AppExplainOutOfReach).into(),
        _ => return None,
    };
    if e.why_not.len() > 1 {
        said = format!("{said} {}", lang.fmt(Msg::AppExplainMore, &[("n", &(e.why_not.len() - 1).to_string())]));
    }
    Some(said)
}

/// The one sentence under the title, where there is one to say.
fn says(lang: Lang, v: Verdict, e: &Explanation) -> Option<String> {
    let local = e.rule.as_ref().is_some_and(|r| matches!(r.origin, Origin::Local(_)));
    let msg = match v {
        Verdict::Cleanable => Msg::AppExplainActionable,
        Verdict::Yourself => Msg::AppExplainYourself,
        Verdict::Leave => leave(e)?,
        Verdict::NotNow => return not_now(lang, e),
        Verdict::Unknown => Msg::AppExplainUnknown,
        Verdict::Program => Msg::AppExplainProgram,
        Verdict::Link => Msg::AppExplainElsewhere,
        Verdict::Reports | Verdict::Gone if local => Msg::AppExplainYourRule,
        Verdict::Reports | Verdict::Gone => return None,
    };
    Some(lang.t(msg).into())
}

/// Whether what deleting it costs cannot be told as things are: a condition of it failed.
fn cost_withheld(v: Verdict, e: &Explanation) -> bool {
    let failed = e.require_conditions.iter().any(|c| !c.passed) || e.why_not.iter().any(|w| matches!(w, WhyNot::ConditionNotMet { .. }));
    failed && (v == Verdict::NotNow || matches!(e.manual, Some(ManualSteps::Keep { .. })))
}

/// What stands open under the cards.
#[derive(Clone, Copy, Default)]
struct Open {
    steps: bool,
    instructions: bool,
}

fn open_parts(v: Verdict, e: &Explanation) -> Open {
    // Where there are manual steps, or the reason to keep it, the rule's prose says nothing more.
    let instructions = e.manual.is_none() && e.rule.as_ref().is_some_and(|r| r.full.instructions(Lang::En).is_some());
    let keep = matches!(e.manual, Some(ManualSteps::Keep { .. }));
    match v {
        Verdict::Yourself => Open { steps: true, instructions: false },
        Verdict::Leave if keep => Open { steps: true, instructions: false },
        Verdict::Leave | Verdict::Program => Open { steps: false, instructions },
        _ => Open::default(),
    }
}

#[derive(Default)]
pub(super) struct Screen {
    scroll: Scroll,
}

impl Screen {
    /// The verdict, or that nothing is explained, is the title.
    pub(in crate::ui) const OWNS_TITLE: bool = true;

    /// "Explain": the latest explanation, by the human's "?" or by an agent.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let (e, opened) = {
            let s = core.shared.lock().unwrap();
            (s.explain.explanation.clone(), s.explain.opened.clone())
        };
        let window = ui.ctx().viewport_rect().size();
        let d = Density::of(window.x, window.y);
        // Another explanation starts at its top.
        let at = e.as_ref().map_or(0, |e| Arc::as_ptr(e) as usize as u64);
        self.scroll.list(ui, at, |ui| {
            let room = ui.available_width();
            let width = if d == Density::Regular { room.min(WIDEST) } else { room };
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(((room - width) / 2.0).floor());
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                    match &e {
                        None => nothing(ui, lang, core, d),
                        Some(e) => {
                            let open = opened.as_ref().is_some_and(|o| Arc::ptr_eq(o, e));
                            page(ui, lang, core, d, e, open);
                        }
                    }
                    ui.add_space(8.0);
                });
            });
        });
    }
}

fn nothing(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density) {
    title(ui, d, lang.t(Msg::AppExplainNoneTitle));
    sentence(ui, d, lang.t(Msg::AppExplainNone));
    ui.add_space(8.0);
    if ui.add(Button::new(Kind::Primary, Icon::Pie, lang.t(Msg::AppExplainSeeFolders), d)).clicked() {
        core.set_view(View::Space);
    }
}

fn page(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, e: &Arc<Explanation>, open: bool) {
    let v = verdict(e);
    let gap = d.pick(14.0, 6.0, 4.0);
    heading(ui, d, v, lang.t(headline(v)));
    if let Some(said) = says(lang, v, e) {
        sentence(ui, d, &said);
    }
    ui.add_space(gap);
    about(ui, lang, d, e);
    if !matches!(v, Verdict::Gone | Verdict::Link) {
        ui.add_space(gap);
        cards(ui, lang, d, v, e);
    }
    let shown = open_parts(v, e);
    if shown.steps {
        ui.add_space(gap);
        let keep = v == Verdict::Leave;
        section(ui, d, lang.t(if keep { Msg::AppExplainHow } else { Msg::AppExplainManual }));
        steps(ui, lang, d, e);
    }
    if shown.instructions {
        if let Some(how) = e.rule.as_ref().and_then(|r| r.full.instructions(lang)) {
            ui.add_space(gap);
            section(ui, d, lang.t(Msg::AppExplainHow));
            words(ui, d, how, Palette::of(ui).text);
        }
    }
    details(ui, lang, core, d, v, e, open);
}

/// The verdict, with a tint and an icon that only repeat it.
fn heading(ui: &mut egui::Ui, d: Density, v: Verdict, text: &str) {
    let p = Palette::of(ui);
    let (icon, ink) = match v {
        Verdict::Cleanable => (Icon::Check, p.teal),
        Verdict::NotNow | Verdict::Yourself => (Icon::Alert, p.amber),
        _ => (Icon::Info, p.text_2),
    };
    let size = d.pick(26.0, 18.0, 15.0);
    ui.horizontal_top(|ui| {
        let font = Text::Title.font(d);
        let line = ui.painter().layout_no_wrap("H".into(), font.clone(), p.text).size().y;
        let (slot, _) = ui.allocate_exact_size(vec2(size, line), Sense::hover());
        icon.paint(ui.painter(), pos2(slot.center().x, slot.top() + cap_middle(ui.painter(), font)), size, ink);
        ui.vertical(|ui| title(ui, d, text));
    });
}

/// What the answer is about: the rule's name for it, what it is and its whole path.
fn about(ui: &mut egui::Ui, lang: Lang, d: Density, e: &Explanation) {
    let p = Palette::of(ui);
    if let Some(r) = &e.rule {
        ui.add(egui::Label::new(Text::Heading.rich(d, shown_path(r.full.title(lang))).color(p.text)).wrap());
    }
    let kind = match e.kind {
        "folder" => Some(Msg::AppExplainFolder),
        "file" => Some(Msg::AppExplainFile),
        "link" => Some(Msg::AppExplainLink),
        _ => None,
    };
    if let Some(kind) = kind {
        ui.label(Text::Small.rich(d, lang.t(kind)).color(p.text_2));
    }
    ui.add(egui::Label::new(Text::Mono.rich(d, shown_path(&e.item)).color(p.text)).wrap());
}

/// A rule's text, its commands and paths in monospace.
fn words(ui: &mut egui::Ui, d: Density, text: &str, colour: Color32) {
    // A rule of the person's own is text from outside.
    ui.add(egui::Label::new(super::kit::text::code(&shown_path(text), Text::Body.font(d), colour)).wrap());
}

fn section(ui: &mut egui::Ui, d: Density, text: &str) {
    let p = Palette::of(ui);
    ui.add(egui::Label::new(Text::Heading.rich(d, text).color(p.text)).wrap());
}

/// One of the three answers: its label and what it says, a line under a line.
struct Card {
    icon: Icon,
    label: Msg,
    lines: Vec<LayoutJob>,
}

fn answers(ui: &egui::Ui, lang: Lang, d: Density, v: Verdict, e: &Explanation) -> [Card; 3] {
    let p = Palette::of(ui);
    let line = |text: String, style: Text, colour: Color32| LayoutJob::simple(text, style.font(d), colour, f32::INFINITY);
    let mut size = vec![line(fmt::bytes(lang, e.bytes_on_disk), Text::Figure, p.text)];
    let files = match e.files {
        1 => lang.t(Msg::AppExplainInFile).to_string(),
        n => lang.fmt(Msg::AppExplainInFiles, &[("n", &fmt::count(lang, n))]),
    };
    size.push(line(files, Text::Small, p.text_2));
    if e.expected_freed_bytes != e.bytes_on_disk {
        let freed = lang.fmt(Msg::AppExplainFreed, &[("size", &fmt::bytes(lang, e.expected_freed_bytes))]);
        size.push(line(freed, Text::Body, p.amber));
    }
    if let Some(partial) = e.partial_line(lang) {
        size.push(line(partial, Text::Body, p.amber));
    }
    let goes = match &e.rule {
        None => line(lang.t(Msg::AppExplainNotKnown).into(), Text::Body, p.text),
        Some(_) if cost_withheld(v, e) => line(lang.t(Msg::AppExplainNotSafe).into(), Text::Body, p.text),
        Some(r) => super::kit::text::code(&shown_path(r.full.cost(lang)), Text::Body.font(d), p.text),
    };
    let undo = match v {
        Verdict::Cleanable => Msg::AppExplainRestore,
        Verdict::Yourself => Msg::AppExplainNoUndo,
        _ => Msg::AppExplainUntouched,
    };
    [
        Card { icon: Icon::Disk, label: Msg::AppExplainSize, lines: size },
        Card { icon: Icon::Info, label: Msg::AppExplainGoes, lines: vec![goes] },
        Card { icon: Icon::Undo, label: Msg::AppExplainUndo, lines: vec![line(lang.t(undo).into(), Text::Body, p.text)] },
    ]
}

/// The three cards: side by side and equal, or in a small window three rows of a label column and
/// the answer.
fn cards(ui: &mut egui::Ui, lang: Lang, d: Density, v: Verdict, e: &Explanation) {
    let p = Palette::of(ui);
    let row = d != Density::Regular;
    let cards = answers(ui, lang, d, v, e);
    let pad = d.pick(vec2(14.0, 12.0), vec2(10.0, 4.0), vec2(6.0, 4.0));
    let (gap, radius) = (d.pick(12.0, 4.0, 2.0), d.pick(12.0, 8.0, 6.0));
    let label_width = d.pick(0.0, 128.0, 106.0);
    let full = ui.available_width();
    let width = if row { full } else { ((full - 2.0 * gap) / 3.0).floor() };
    let inner = width - 2.0 * pad.x - label_width;
    let head = ui.painter().layout_no_wrap("H".into(), Text::Small.font(d), p.text_2).size().y;
    let above = if row { 0.0 } else { head + 8.0 };
    let tall = |lines: &[LayoutJob]| {
        let heights = lines.iter().map(|job| {
            let mut job = job.clone();
            job.wrap.max_width = inner;
            ui.painter().layout_job(job).size().y
        });
        heights.sum::<f32>() + 2.0 * (lines.len() as f32 - 1.0)
    };
    let heights: Vec<f32> = cards.iter().map(|c| (tall(&c.lines).max(head) + above + 2.0 * pad.y).ceil()).collect();
    let even = heights.iter().copied().fold(0.0, f32::max);
    let beside = (!row).then(|| ui.allocate_exact_size(vec2(full, even), Sense::hover()).0);
    for (n, (card, height)) in cards.into_iter().zip(heights).enumerate() {
        let rect = match beside {
            Some(all) => Rect::from_min_size(pos2(all.left() + n as f32 * (width + gap), all.top()), vec2(width, even)),
            None => {
                if n > 0 {
                    ui.add_space(gap - ui.spacing().item_spacing.y);
                }
                ui.allocate_exact_size(vec2(full, height), Sense::hover()).0
            }
        };
        ui.painter().rect(rect, radius, p.card, Stroke::new(1.0, p.border), StrokeKind::Inside);
        let at = rect.min + pad;
        card.icon.paint(ui.painter(), pos2(at.x + 7.0, at.y + cap_middle(ui.painter(), Text::Small.font(d))), 14.0, p.text_2);
        let label_room = if row { label_width - 22.0 } else { inner - 22.0 };
        let label = Rect::from_min_size(pos2(at.x + 22.0, at.y), vec2(label_room, head));
        let top_down = egui::Layout::top_down(egui::Align::Min);
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("card-label", n)).max_rect(label).layout(top_down));
        child.add(egui::Label::new(Text::Small.rich(d, lang.t(card.label)).color(p.text_2)));
        let body = Rect::from_min_size(at + vec2(label_width, above), vec2(inner, rect.bottom() - at.y - above));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("card", n)).max_rect(body).layout(top_down));
        child.spacing_mut().item_spacing.y = 2.0;
        for job in card.lines {
            child.add(egui::Label::new(job).wrap());
        }
    }
}

/// The numbered steps of an item only the person removes, or why to keep it.
fn steps(ui: &mut egui::Ui, lang: Lang, d: Density, e: &Explanation) {
    let Some(m) = &e.manual else { return };
    let p = Palette::of(ui);
    for (n, step) in m.steps(lang).iter().enumerate() {
        ui.horizontal_top(|ui| {
            column(ui, 20.0, egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.label(Text::Body.rich(d, format!("{}.", n + 1)).color(p.text));
            });
            ui.vertical(|ui| {
                words(ui, d, &step.text, p.text);
                if let Some(command) = &step.command {
                    // The command to copy: monospace, selectable, never translated or run.
                    ui.add(egui::Label::new(Text::Mono.rich(d, shown_path(command)).color(p.text)).selectable(true).wrap());
                }
            });
        });
    }
}

/// One part of the details: its label in the column and what it holds beside it, or under it in
/// the smallest window.
fn entry(ui: &mut egui::Ui, lang: Lang, d: Density, label: Msg, inside: impl FnOnce(&mut egui::Ui)) {
    let p = Palette::of(ui);
    let label = Text::Small.rich(d, lang.t(label)).color(p.text_2);
    ui.add_space(d.pick(8.0, 6.0, 4.0));
    if d == Density::Tiny {
        ui.add(egui::Label::new(label).wrap());
        inside(ui);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        column(ui, d.pick(170.0, 130.0, 88.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.add(egui::Label::new(label).wrap());
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            inside(ui)
        });
    });
}

/// The row that opens and closes the details: one Tab stop, a button that says whether it is open.
fn toggle(ui: &mut egui::Ui, lang: Lang, d: Density, open: bool) -> egui::Response {
    let p = Palette::of(ui);
    let text = ui.painter().layout_no_wrap(lang.t(Msg::AppExplainDetails).into(), Text::Strong.font(d), p.text);
    let (rect, response) = ui.allocate_exact_size(vec2(22.0 + text.size().x + 6.0, d.pick(28.0, 24.0, 22.0)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), lang.t(Msg::AppExplainDetails)));
    ui.ctx().accesskit_node_builder(response.id, |n| n.set_expanded(open));
    let mut triangle = response.clone();
    triangle.rect = Rect::from_center_size(pos2(rect.left() + 9.0, rect.center().y), vec2(12.0, 12.0));
    egui::collapsing_header::paint_default_icon(ui, if open { 1.0 } else { 0.0 }, &triangle);
    ui.painter().galley(pos2(rect.left() + 22.0, rect.center().y - text.size().y / 2.0), text, p.text);
    // Reached with the keyboard, it comes into view whole.
    if response.gained_focus() {
        ui.scroll_to_rect(rect.expand(4.0), None);
    }
    // Up and Down scroll the page: they never take the focus off this row. Tab does.
    if response.has_focus() {
        let filter = egui::EventFilter { vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, filter));
    }
    focus_ring(ui, &response);
    response
}

fn details(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, v: Verdict, e: &Arc<Explanation>, open: bool) {
    ui.add_space(d.pick(14.0, 6.0, 4.0));
    if toggle(ui, lang, d, open).clicked() {
        core.shared.lock().unwrap().explain.opened = (!open).then(|| e.clone());
        core.context().request_repaint();
    }
    if !open {
        return;
    }
    let p = Palette::of(ui);
    let shown = open_parts(v, e);
    if let Some(r) = &e.rule {
        let full = &r.full;
        entry(ui, lang, d, Msg::AppExplainWhy, |ui| words(ui, d, full.evidence(lang), p.text));
        if cost_withheld(v, e) {
            entry(ui, lang, d, Msg::AppExplainCostWhenMet, |ui| words(ui, d, full.cost(lang), p.text));
        }
        if let Some(how) = full.instructions(lang).filter(|_| !shown.instructions && e.manual.is_none()) {
            entry(ui, lang, d, Msg::AppExplainHow, |ui| words(ui, d, how, p.text));
        }
    }
    if let Some(r) = &e.rule {
        entry(ui, lang, d, Msg::AppExplainSource, |ui| words(ui, d, r.full.source(lang), p.text_2));
        entry(ui, lang, d, Msg::AppExplainClass, |ui| {
            words(ui, d, &format!("{} \u{b7} {}", r.class.text(lang), r.action.text(lang)), p.text);
        });
        if let Origin::Local(file) = &r.origin {
            entry(ui, lang, d, Msg::AppExplainRuleFile, |ui| {
                words(ui, d, &lang.fmt(Msg::AppExplainLocalRule, &[("file", &shown_path(file))]), p.text);
            });
        }
    }
    let all: Vec<&CondResult> = e.match_conditions.iter().chain(&e.require_conditions).collect();
    if !all.is_empty() {
        entry(ui, lang, d, Msg::AppExplainConditions, |ui| {
            for c in all {
                condition(ui, lang, d, c);
            }
        });
    }
    if !e.why_not.is_empty() {
        entry(ui, lang, d, Msg::AppExplainReasons, |ui| {
            for w in &e.why_not {
                ui.add(egui::Label::new(Text::Body.rich(d, shown_path(&w.text(lang))).color(p.text)).wrap());
            }
        });
    }
    if !e.hard_links.is_empty() {
        entry(ui, lang, d, Msg::AppExplainLinks, |ui| hard_links(ui, lang, d, e));
    }
}

/// A condition: a check mark or a cross, the same in words, and what was found.
fn condition(ui: &mut egui::Ui, lang: Lang, d: Density, c: &CondResult) {
    let p = Palette::of(ui);
    let (icon, word, colour) =
        if c.passed { (Icon::Check, Msg::AppExplainMet, p.teal) } else { (Icon::Close, Msg::AppExplainNotMet, p.red) };
    let found = |ui: &mut egui::Ui| {
        ui.add(egui::Label::new(Text::Body.rich(d, shown_path(&c.found.text(lang))).color(p.text)).wrap());
    };
    ui.horizontal_top(|ui| {
        let font = Text::Strong.font(d);
        let line = ui.painter().layout_no_wrap("H".into(), font.clone(), colour).size().y;
        let (slot, _) = ui.allocate_exact_size(vec2(16.0, line), Sense::hover());
        icon.paint(ui.painter(), pos2(slot.center().x, slot.top() + cap_middle(ui.painter(), font)), 14.0, colour);
        let said = |ui: &mut egui::Ui| {
            ui.label(Text::Strong.rich(d, lang.t(word)).color(colour));
        };
        if d == Density::Tiny {
            ui.vertical(|ui| {
                said(ui);
                found(ui);
            });
        } else {
            column(ui, d.pick(104.0, 92.0, 80.0), egui::Layout::top_down(egui::Align::Min), said);
            ui.vertical(found);
        }
    });
}

/// The files inside with more than one name, and which of the names are elsewhere.
fn hard_links(ui: &mut egui::Ui, lang: Lang, d: Density, e: &Explanation) {
    let p = Palette::of(ui);
    for h in &e.hard_links {
        let said = lang.fmt(Msg::AppExplainLinked, &[("size", &fmt::bytes(lang, h.bytes_on_disk)), ("n", &h.links.to_string())]);
        ui.add(egui::Label::new(Text::Body.rich(d, said).color(p.text)).wrap());
        for name in &h.names {
            ui.add(egui::Label::new(Text::Mono.rich(d, shown_path(name)).color(p.text)).wrap());
            if h.names_outside.contains(name) {
                ui.label(Text::Small.rich(d, lang.t(Msg::AppExplainOutside)).color(p.amber));
            }
        }
    }
}

#[cfg(test)]
#[path = "explain_tests.rs"]
mod tests;
