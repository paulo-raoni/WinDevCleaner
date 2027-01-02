//! What the draft of a plan left out, in the "Details" of the plan and of the request: one row for
//! the items of one rule whose reason reads the same, closed until it is asked for its paths, and
//! a group of one with its path and reason in sight.
//!
//! The groups are made once for a draft or a snapshot and a language: its list starts them anew
//! for another one, and so they keep nothing of it alive. A line out of sight is not
//! laid out again: it keeps the height it had and stays in the accessibility tree.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Rect};

use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::NotIncluded;

use super::kit::widgets::{above_opened, cap_middle, focus_ring};
use super::kit::{Density, Icon, Palette, Text};
use super::list::{button_reached, several, toggled};
use super::shared::item_words;
use crate::core::notice::shown_path;

#[cfg(test)]
thread_local! {
    /// How many times this thread has made the groups.
    pub(crate) static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many paths this thread has laid out.
    pub(crate) static LAID: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A path, and the height it had when it was last measured: 0 where it was not.
struct Line {
    text: String,
    height: f32,
}

struct Group {
    /// The words the list's rows use for the rule; none where no rule leads the row.
    name: Option<String>,
    reason: String,
    paths: Vec<Line>,
    /// The first of its items in what was left out: what tells the group in any language.
    first: usize,
}

/// The largest first, then by name.
fn groups(lang: Lang, left_out: &[NotIncluded]) -> Vec<Group> {
    #[cfg(test)]
    BUILDS.with(|b| b.set(b.get() + 1));
    let mut out: Vec<Group> = Vec::new();
    let mut at = std::collections::HashMap::new();
    for (n, item) in left_out.iter().enumerate() {
        let name = item.rule_id.as_deref().and_then(|id| item_words(lang, id).map(|(name, _)| several(lang, id).unwrap_or(name)));
        let why: Vec<String> = item.why_not.iter().map(|w| w.text(lang)).collect();
        let reason = shown_path(&why.join("; "));
        // By what is read, so that no two groups read alike.
        let g = *at.entry((name.clone(), reason.clone())).or_insert_with(|| {
            out.push(Group { name, reason, paths: Vec::new(), first: n });
            out.len() - 1
        });
        out[g].paths.push(Line { text: shown_path(&item.path), height: 0.0 });
    }
    let named = |g: &Group| g.name.as_ref().unwrap_or(&g.reason).to_lowercase();
    out.sort_by_cached_key(|g| (std::cmp::Reverse(g.paths.len()), named(g), g.reason.to_lowercase()));
    out
}

/// `text` with its first letter a capital: a reason stands here as a sentence of its own.
fn sentence(text: &str) -> String {
    let mut rest = text.chars();
    rest.next().map(|c| c.to_uppercase().chain(rest).collect()).unwrap_or_default()
}

/// What the group's button is called: what it does, then what the row says.
fn said(lang: Lang, n: usize, name: Option<&str>, reason: &str) -> String {
    let mut said = format!("{}. {}", lang.t(Msg::AppLeftOutShow), lang.fmt(Msg::AppLeftOutGroup, &[("n", &n.to_string())]));
    for part in name.into_iter().map(str::to_string).chain([sentence(reason)]) {
        said = format!("{}. {part}", said.trim_end_matches('.'));
    }
    said
}

/// The groups of one draft or snapshot, and which of them are open.
#[derive(Default)]
pub(super) struct LeftOut {
    /// The language the groups were made in: none before they are made.
    lang: Option<Lang>,
    groups: Vec<Group>,
    /// The first item of each open group.
    open: Vec<usize>,
    /// The width and pixels per point the kept heights were measured at.
    measured: (f32, f32),
}

impl LeftOut {
    pub(super) fn draw<T>(&mut self, ui: &mut egui::Ui, lang: Lang, d: Density, of: &Arc<T>, left_out: &[NotIncluded]) {
        if left_out.is_empty() {
            return;
        }
        if self.lang != Some(lang) {
            self.groups = groups(lang, left_out);
            self.lang = Some(lang);
        }
        let p = Palette::of(ui);
        ui.add_space(8.0);
        ui.label(Text::Section.rich(d, lang.t(Msg::AppLeftOut)).color(p.text));
        let measured = (ui.available_width(), ui.ctx().pixels_per_point());
        if self.measured != measured {
            self.measured = measured;
            self.groups.iter_mut().flat_map(|g| &mut g.paths).for_each(|line| line.height = 0.0);
        }
        let id = egui::Id::unique(("left-out", Arc::as_ptr(of) as *const u8 as usize));
        let open = &mut self.open;
        for group in &mut self.groups {
            let id = id.with(group.first);
            if let [line] = group.paths.as_mut_slice() {
                // Under a hairline of its own, or it would read as part of the row above.
                super::approval::separator(ui, p.border);
                ui.add_space(2.0);
                path(ui, d, id.with("path"), line);
                ui.label(Text::Open.rich(d, group.reason.as_str()).color(p.text_3));
                continue;
            }
            let was = open.contains(&group.first);
            if header(ui, lang, d, id, group, was) {
                match was {
                    true => open.retain(|&first| first != group.first),
                    false => open.push(group.first),
                }
                ui.ctx().request_repaint();
            }
            if open.contains(&group.first) {
                // Under the row's focus ring, as what any row opens.
                ui.add_space(above_opened(d));
                for (n, line) in group.paths.iter_mut().enumerate() {
                    path(ui, d, id.with(n), line);
                }
                ui.add_space(4.0);
            }
        }
    }
}

/// One path. Out of sight it is not laid out: it takes the height it had, with its name.
///
/// In sight or not it is the first widget of a scope of its own `id`, and so has one accessibility
/// id: with another for each, a screen reader resting on it would lose its place as the list
/// scrolls.
fn path(ui: &mut egui::Ui, d: Density, id: egui::Id, line: &mut Line) {
    let colour = Palette::of(ui).text_2;
    ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
        let width = ui.available_width();
        if line.height > 0.0 && !ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, vec2(width, line.height))) {
            let (_, name) = ui.allocate_exact_size(vec2(width, line.height), egui::Sense::hover());
            name.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &line.text));
            return;
        }
        #[cfg(test)]
        LAID.with(|l| l.set(l.get() + 1));
        line.height = ui.label(Text::OpenPath.rich(d, line.text.as_str()).color(colour)).rect.height();
    });
}

/// A group's row, under a hairline: the whole of it is one button. Returns whether it is toggled.
fn header(ui: &mut egui::Ui, lang: Lang, d: Density, id: egui::Id, group: &Group, open: bool) -> bool {
    let p = Palette::of(ui);
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    super::approval::separator(ui, p.border);
    let width = ui.available_width();
    let gap: f32 = d.pick(12.0, 8.0, 6.0);
    let chevron = d.pick(16.0, 14.0, 12.0);
    let pad = d.pick(10.0, 6.0, 3.0);
    let count = lang.fmt(Msg::AppLeftOutGroup, &[("n", &group.paths.len().to_string())]);
    let count = ui.painter().layout_no_wrap(count, Text::Line.font(d), p.text);
    // Nothing is cut: the name and the reason wrap beside the count.
    let wide = (width - count.size().x - chevron - 2.0 * gap).max(40.0);
    let lay = |text: String, font: Text, colour| ui.painter().layout(text, font.font(d), colour, wide);
    let reason = sentence(&group.reason);
    let (first, second) = match &group.name {
        Some(name) => (lay(name.clone(), Text::Name, p.text), Some(lay(reason, Text::Line, p.text_2))),
        None => (lay(reason, Text::Name, p.text), None),
    };
    let under = second.as_ref().map_or(0.0, |g| g.size().y + d.pick(5.0, 3.0, 1.0));
    let height = (first.size().y + under + 2.0 * pad).ceil();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
    ui.spacing_mut().item_spacing.y = spacing;
    // There are few of these rows, and an open one may push the next far off screen: each takes
    // the Tab focus wherever it is, and comes into view with it.
    let response = button_reached(ui, id, rect, open, &said(lang, group.paths.len(), group.name.as_deref(), &group.reason), true);
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter().rect_filled(rect, d.pick(10.0, 8.0, 6.0), p.card);
        }
        let top = rect.top() + pad;
        let level = top + cap_middle(ui.painter(), Text::Name.font(d));
        let right = rect.right() - chevron - gap;
        let at = pos2(right - count.size().x, level - cap_middle(ui.painter(), Text::Line.font(d)));
        ui.painter().galley(at, count, p.text);
        if let Some(second) = second {
            ui.painter().galley(pos2(rect.left(), top + first.size().y + d.pick(5.0, 3.0, 1.0)), second, p.text_2);
        }
        ui.painter().galley(pos2(rect.left(), top), first, p.text);
        let mark = if open { Icon::ChevronDown } else { Icon::ChevronRight };
        mark.paint(ui.painter(), pos2(rect.right() - chevron / 2.0, level), chevron, p.text_3);
        focus_ring(ui, &response);
    }
    toggled(ui, &response, id, rect)
}
