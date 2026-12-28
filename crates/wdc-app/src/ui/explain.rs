//! "Explain": first whether this can go, in plain words; then one row with the item, what
//! happens if it goes and its size; the rest on one click.

use std::sync::Arc;

use eframe::egui::{self, accesskit::Role, pos2, vec2, Color32, Rect, Sense, WidgetInfo};

use wdc_core::act::Forbid;
use wdc_core::explain::{Explanation, ManualSteps, WhyNot};
use wdc_core::fmt;
use wdc_core::fsops::holder_names;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::left_out_for_size;
use wdc_core::rules::{Class, CondResult, Found, Origin};

use super::decide::Scroll;
use super::item::{self, Head, Measures};
use super::kit::widgets::{cap_middle, column};
use super::kit::{self, Density, Icon, Palette, Text};
use super::list::icon_of;
use super::plan::{air, under_head};
use super::shared::item_words;
use crate::core::notice::shown_path;
use crate::core::{AppCore, View};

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

/// What stands open under the row.
#[derive(Clone, Copy, Default)]
struct Open {
    steps: bool,
}

fn open_parts(v: Verdict, e: &Explanation) -> Open {
    let keep = matches!(e.manual, Some(ManualSteps::Keep { .. }));
    Open { steps: v == Verdict::Yourself || (v == Verdict::Leave && keep) }
}

#[derive(Default)]
pub(super) struct Screen {
    scroll: Scroll,
    /// The height the empty page was last drawn with.
    empty: f32,
}

impl Screen {
    /// The verdict, or that nothing is explained, is the title.
    pub(in crate::ui) const OWNS_TITLE: bool = true;

    /// "Explain": the latest explanation, by the human's "?" or by an agent.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let (e, opened, entered) = {
            let s = core.shared.lock().unwrap();
            (s.explain.explanation.clone(), s.explain.opened.clone(), s.entered)
        };
        let window = ui.ctx().viewport_rect().size();
        let d = Density::of(window.x, window.y);
        let area = ui.available_rect_before_wrap();
        // Another explanation starts at its top, and so does the empty page opened again.
        let at = e.as_ref().map_or(entered, |e| Arc::as_ptr(e) as usize as u64);
        if d != Density::Regular {
            // In a small window a line is drawn in its own colour, or not at all.
            ui.spacing_mut().scroll.fade.strength = 0.0;
        }
        let height = &mut self.empty;
        let (inner, outer) = super::list_widths(ui);
        let scroll = &mut self.scroll;
        ui.scope(|ui| {
            ui.set_max_width(outer);
            scroll.list(ui, at, |ui| {
                ui.set_max_width(inner);
                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                match &e {
                    None => nothing(ui, lang, core, d, area, height),
                    Some(e) => {
                        let open = opened.as_ref().is_some_and(|o| Arc::ptr_eq(o, e));
                        page(ui, lang, core, d, e, open);
                        ui.add_space(8.0);
                    }
                }
            });
        });
    }
}

fn nothing(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, area: Rect, height: &mut f32) {
    let says = item::Empty {
        icon: Icon::Help,
        title: lang.t(Msg::AppExplainNoneTitle),
        line: lang.t(Msg::AppExplainNone),
        button: (Icon::Pie, lang.t(Msg::AppExplainSeeFolders)),
    };
    // The page's own width, which the scroll bar may have narrowed.
    let area = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), area.height()));
    if item::empty(ui, d, area, height, says, |_| {}) {
        core.set_view(View::Space);
    }
}

fn page(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, e: &Arc<Explanation>, open: bool) {
    let p = Palette::of(ui);
    let v = verdict(e);
    let gap = d.pick(14.0, 6.0, 4.0);
    heading(ui, d, v, lang.t(headline(v)), says(lang, v, e).as_deref());
    ui.add_space(gap);
    row(ui, lang, d, v, e);
    if !matches!(v, Verdict::Gone | Verdict::Link) {
        let m = Measures::of(d);
        let mut lines = Vec::new();
        if let Some(partial) = e.partial_line(lang) {
            lines.push(partial);
        }
        if e.expected_freed_bytes < e.bytes_on_disk {
            lines.push(lang.fmt(Msg::AppExplainFreed, &[("size", &fmt::bytes(lang, e.expected_freed_bytes))]));
        }
        for line in lines {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(m.text_x);
                ui.vertical(|ui| ui.add(egui::Label::new(Text::Line.rich(d, line).color(p.amber)).wrap()));
            });
        }
    }
    if open_parts(v, e).steps {
        ui.add_space(gap);
        let keep = v == Verdict::Leave;
        section(ui, d, lang.t(if keep { Msg::AppExplainHow } else { Msg::AppExplainManual }));
        steps(ui, lang, d, e);
    }
    ui.add_space(gap);
    details(ui, lang, core, d, v, e, open);
}

/// The verdict, with an icon that only repeats it, and under its words the sentence.
fn heading(ui: &mut egui::Ui, d: Density, v: Verdict, text: &str, said: Option<&str>) {
    let p = Palette::of(ui);
    let (icon, ink) = match v {
        Verdict::Cleanable => (Icon::Check, p.teal),
        Verdict::NotNow | Verdict::Yourself => (Icon::Alert, p.amber),
        _ => (Icon::Info, p.text_2),
    };
    let size = d.pick(34.0, 24.0, 16.0);
    if d == Density::Regular {
        ui.add_space(air(ui, d).above);
    }
    ui.horizontal_top(|ui| {
        let font = Text::Head.font(d);
        let line = ui.painter().layout_no_wrap("H".into(), font.clone(), p.text).size().y;
        let (slot, _) = ui.allocate_exact_size(vec2(size, line), Sense::hover());
        icon.paint(ui.painter(), pos2(slot.center().x, slot.top() + cap_middle(ui.painter(), font)), size, ink);
        ui.vertical(|ui| {
            kit::text::title(ui, d, text, Default::default());
            if let Some(said) = said {
                under_head(ui, d, said);
            }
        });
    });
}

/// What the answer is about, as one row: the item's name, what happens if it goes, its size and,
/// under it, its whole path.
fn row(ui: &mut egui::Ui, lang: Lang, d: Density, v: Verdict, e: &Explanation) {
    let p = Palette::of(ui);
    let gone = matches!(v, Verdict::Gone | Verdict::Link);
    // A rule from the person's file speaks in its own words.
    let local = e.rule.as_ref().filter(|r| matches!(r.origin, Origin::Local(_)));
    let words = e.rule.as_ref().and_then(|r| item_words(lang, &r.id));
    let name = match (local, &words) {
        (Some(r), _) => shown_path(r.full.title(lang)),
        (None, Some((name, _))) => name.clone(),
        (None, None) => lang.t(Msg::ItemNameUnknown).to_string(),
    };
    let line = match (&e.rule, words) {
        _ if gone => None,
        // Not where the page's own title and sentence already say that.
        (None, _) => (v != Verdict::Unknown).then(|| lang.t(Msg::AppExplainNoRule).to_string()),
        _ if cost_withheld(v, e) => Some(lang.t(Msg::AppExplainNotSafe).to_string()),
        (Some(r), words) => Some(match words.filter(|_| local.is_none()) {
            // What only moves keeps its contents.
            Some(_) if r.id == "temp-old" && v == Verdict::Cleanable => lang.t(Msg::ItemLineTempMove).to_string(),
            Some((_, line)) => line,
            None => shown_path(r.full.cost(lang)),
        }),
    };
    let head = Head {
        icon: icon_of(e.rule.as_ref().map_or("", |r| r.id.as_str())),
        name,
        end: None,
        line,
        line_is_path: false,
        size: (!gone).then(|| fmt::bytes(lang, e.bytes_on_disk)),
        steps: None,
        path: Some(shown_path(&e.item)),
        chevron: None,
        column: false,
        aside: 0.0,
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        super::approval::separator(ui, p.border);
        let laid = item::lay(ui, d, head, ui.available_width());
        let (rect, what) = ui.allocate_exact_size(vec2(ui.available_width(), laid.height), Sense::hover());
        let said = laid.said.clone();
        what.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
        laid.paint(ui, rect, None);
    });
}

/// A rule's text, its commands and paths in monospace.
fn words(ui: &mut egui::Ui, d: Density, style: Text, text: &str, colour: Color32) {
    // A rule of the person's own is text from outside.
    ui.add(egui::Label::new(kit::text::code(&shown_path(text), style.font(d), colour)).wrap());
}

fn section(ui: &mut egui::Ui, d: Density, text: &str) {
    let p = Palette::of(ui);
    ui.add(egui::Label::new(Text::Section.rich(d, text).color(p.text)).wrap());
}

/// The numbered steps of an item only the person removes, or why to keep it.
fn steps(ui: &mut egui::Ui, lang: Lang, d: Density, e: &Explanation) {
    let Some(m) = &e.manual else { return };
    let p = Palette::of(ui);
    for (n, step) in m.steps(lang).iter().enumerate() {
        ui.horizontal_top(|ui| {
            column(ui, 20.0, egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.label(Text::Line.rich(d, format!("{}.", n + 1)).color(p.text));
            });
            ui.vertical(|ui| {
                words(ui, d, Text::Line, &step.text, p.text);
                if let Some(command) = &step.command {
                    // The command to copy: monospace, selectable, never translated or run.
                    ui.add(egui::Label::new(Text::OpenPath.rich(d, shown_path(command)).color(p.text)).selectable(true).wrap());
                }
            });
        });
    }
}

/// One part of the details: its label in the column and what it holds beside it, or under it in
/// the smallest window.
fn entry(ui: &mut egui::Ui, lang: Lang, d: Density, label: Msg, inside: impl FnOnce(&mut egui::Ui)) {
    let p = Palette::of(ui);
    let label = Text::OpenStrong.rich(d, lang.t(label)).color(p.text);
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

fn details(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, v: Verdict, e: &Arc<Explanation>, open: bool) {
    if item::fold(ui, d, egui::Id::unique("explain-details"), lang.t(Msg::AppExplainDetails), open, true) {
        core.shared.lock().unwrap().explain.opened = (!open).then(|| e.clone());
        core.context().request_repaint();
    }
    if !open {
        return;
    }
    let p = Palette::of(ui);
    let gone = matches!(v, Verdict::Gone | Verdict::Link);
    let body = |ui: &mut egui::Ui, text: &str| words(ui, d, Text::Open, text, p.text);
    if let Some(r) = &e.rule {
        let full = &r.full;
        entry(ui, lang, d, Msg::AppExplainWhy, |ui| body(ui, full.evidence(lang)));
        if !gone {
            let label = if cost_withheld(v, e) { Msg::AppExplainCostWhenMet } else { Msg::AppExplainGoes };
            entry(ui, lang, d, label, |ui| body(ui, full.cost(lang)));
        }
        // Where there are manual steps, or the reason to keep it, the rule's prose says no more.
        if let Some(how) = full.instructions(lang).filter(|_| e.manual.is_none()) {
            entry(ui, lang, d, Msg::AppExplainHow, |ui| body(ui, how));
        }
    }
    if !gone {
        let undo = match v {
            Verdict::Cleanable => Msg::AppExplainRestore,
            Verdict::Yourself => Msg::AppExplainNoUndo,
            _ => Msg::AppExplainUntouched,
        };
        entry(ui, lang, d, Msg::AppExplainUndo, |ui| body(ui, lang.t(undo)));
    }
    let kind = match e.kind {
        "folder" => Some(Msg::AppExplainFolder),
        "file" => Some(Msg::AppExplainFile),
        "link" => Some(Msg::AppExplainLink),
        _ => None,
    };
    if let Some(kind) = kind {
        let files = match e.files {
            1 => lang.t(Msg::AppExplainInFile).to_string(),
            n => lang.fmt(Msg::AppExplainInFiles, &[("n", &fmt::count(lang, n))]),
        };
        let what = if gone { lang.t(kind).to_string() } else { format!("{}, {files}", lang.t(kind)) };
        entry(ui, lang, d, Msg::AppExplainWhat, |ui| body(ui, &what));
    }
    if let Some(r) = &e.rule {
        entry(ui, lang, d, Msg::AppExplainSource, |ui| words(ui, d, Text::Open, r.full.source(lang), p.text_2));
        entry(ui, lang, d, Msg::AppExplainClass, |ui| body(ui, &format!("{} \u{b7} {}", r.class.text(lang), r.action.text(lang))));
        if let Origin::Local(file) = &r.origin {
            entry(ui, lang, d, Msg::AppExplainRuleFile, |ui| body(ui, &lang.fmt(Msg::AppExplainLocalRule, &[("file", &shown_path(file))])));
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
                ui.add(egui::Label::new(Text::Open.rich(d, shown_path(&w.text(lang))).color(p.text)).wrap());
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
        ui.add(egui::Label::new(Text::Open.rich(d, shown_path(&c.found.text(lang))).color(p.text)).wrap());
    };
    ui.horizontal_top(|ui| {
        let font = Text::OpenStrong.font(d);
        let line = ui.painter().layout_no_wrap("H".into(), font.clone(), colour).size().y;
        let (slot, _) = ui.allocate_exact_size(vec2(16.0, line), Sense::hover());
        icon.paint(ui.painter(), pos2(slot.center().x, slot.top() + cap_middle(ui.painter(), font)), 14.0, colour);
        let said = |ui: &mut egui::Ui| {
            ui.label(Text::OpenStrong.rich(d, lang.t(word)).color(colour));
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
        ui.add(egui::Label::new(Text::Open.rich(d, said).color(p.text)).wrap());
        for name in &h.names {
            ui.add(egui::Label::new(Text::OpenPath.rich(d, shown_path(name)).color(p.text)).wrap());
            if h.names_outside.contains(name) {
                ui.label(Text::Open.rich(d, lang.t(Msg::AppExplainOutside)).color(p.amber));
            }
        }
    }
}

#[cfg(test)]
#[path = "explain_tests.rs"]
mod tests;
