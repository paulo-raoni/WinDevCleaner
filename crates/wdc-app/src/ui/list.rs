//! The list of items, in the request, the drafted plan and the result: for each, a row that says
//! what it is, what happens if it goes and its size. The rest opens on a click.
//!
//! A row is one button, painted: no text of it can be selected or has a tooltip, so nothing lies
//! over what is being read. What opens is never reported as shown and is never needed to decide.

use std::any::Any;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Rect};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::decide::{keep_focus, keep_whole};
use super::kit::widgets::{cap_middle, focus_ring};
use super::kit::{motion, text::code, Density, Icon, Palette, Text};
use super::plan::Rows;
use super::shared::{editor_of, item_words, rule_of};
use crate::core::act::acts_on;
use crate::core::notice::shown_path;

/// What a row says under its name.
pub(super) enum Says {
    /// What happens if the item goes, or that it stays.
    Rule,
    /// Why it needs attention: always in sight in place of that, with the path.
    Reason(String, Ink),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Ink {
    Muted,
    Amber,
    Red,
}

/// One item as the list is given it.
pub(super) struct Entry {
    pub rule_id: String,
    pub path: String,
    pub bytes: Option<u64>,
    /// What deleting it is expected to free: said in what opens where it differs from the size.
    pub expected: Option<u64>,
    pub says: Says,
    /// It has left already: what opens is where it was, not what would happen.
    pub left: bool,
}

/// A line of what opens under a row.
enum Part {
    /// A rule's words, which write commands between backticks.
    Words(String),
    Amber(String),
    Path,
    /// The rule's full title and its class.
    Foot(String),
}

/// A row, worked out once for a plan or a result.
struct Item {
    icon: Icon,
    name: String,
    /// The end of the path that tells it from the others of its name.
    end: Option<String>,
    line: String,
    ink: Ink,
    size: Option<String>,
    path: String,
    /// The path is in sight, closed or open.
    pinned: bool,
    open: Vec<Part>,
}

/// What a list was made from, kept so that its address cannot name another.
type Of = (u64, Arc<dyn Any + Send + Sync>);

/// The rows of one list and which of them are open: of one plan or result, and no other.
#[derive(Default)]
pub(super) struct List {
    of: Option<(Of, Lang)>,
    items: Vec<Item>,
    open: Vec<bool>,
}

/// How a list is drawn this frame.
pub(super) struct Draw<'a> {
    pub d: Density,
    /// Every path is in sight from the first frame: the request deletes something right away.
    pub paths: bool,
    /// Where the rows that count as seen are reported, and how many each item has.
    pub seen: Option<(&'a mut Rows, usize)>,
    /// The rows come in, where motion is allowed. None on a request: all is there at once.
    pub enter: Option<bool>,
    /// The window draws whole lines only, so what is not text says where it stands.
    pub whole: bool,
}

/// The icon of an item of this rule.
fn icon_of(rule_id: &str) -> Icon {
    if rule_of(rule_id).is_none() {
        return Icon::Help;
    }
    match editor_of(rule_id) {
        Some((_, "caches")) => return Icon::Code,
        Some((_, "obsolete-extension" | "staging-folder" | "installed-extension")) => return Icon::Puzzle,
        _ => {}
    }
    match rule_id {
        "edge-cache" | "steam-htmlcache" | "playwright-browsers" => Icon::Globe,
        "nvidia-ota-artifacts" | "nvidia-shader-caches" => Icon::Cpu,
        "temp-old" => Icon::History,
        _ => Icon::Package,
    }
}

/// Whether an item of this rule is one of many on a disk, whose name says which it is.
fn one_of_many(rule_id: &str) -> bool {
    matches!(rule_id, "playwright-browsers" | "temp-old" | "nvidia-ota-artifacts")
        || matches!(editor_of(rule_id), Some((_, "obsolete-extension" | "staging-folder" | "installed-extension")))
}

/// For each (name, path, one of many), the shortest end of the path that tells it from the other
/// paths of the same name: none where the name is alone and not one of many. Sorted by their ends,
/// each path has only its two neighbours to differ from. Equal paths are given whole.
fn ends(items: &[(&str, &str, bool)]) -> Vec<Option<String>> {
    let parts: Vec<Vec<&str>> = items.iter().map(|(_, path, _)| path.split(['\\', '/']).filter(|p| !p.is_empty()).collect()).collect();
    // From the end, in one case: what Windows takes for one name is one name.
    let keys: Vec<Vec<String>> = parts.iter().map(|p| p.iter().rev().map(|s| s.to_lowercase()).collect()).collect();
    let mut groups: HashMap<&str, Vec<usize>> = HashMap::new();
    for (n, (name, ..)) in items.iter().enumerate() {
        groups.entry(name).or_default().push(n);
    }
    let mut out = vec![None; items.len()];
    for mut group in groups.into_values() {
        group.sort_by(|&a, &b| keys[a].cmp(&keys[b]));
        let common = |a: usize, b: usize| keys[a].iter().zip(&keys[b]).take_while(|(x, y)| x == y).count();
        for (at, &n) in group.iter().enumerate() {
            if group.len() == 1 && !items[n].2 {
                continue;
            }
            let before = at.checked_sub(1).map_or(0, |i| common(group[i], n));
            let after = group.get(at + 1).map_or(0, |&m| common(n, m));
            let long = (before.max(after) + 1).min(parts[n].len());
            out[n] = (long > 0).then(|| parts[n][parts[n].len() - long..].join("\\"));
        }
    }
    out
}

fn build(lang: Lang, entries: Vec<Entry>) -> Vec<Item> {
    let words: Vec<(String, String)> = entries
        .iter()
        .map(|e| {
            item_words(lang, &e.rule_id).unwrap_or_else(|| {
                // What has left was touched: only that no rule knows it is said of it.
                let line = if e.left { Msg::ItemLineUnknownLeft } else { Msg::ItemLineUnknown };
                (lang.t(Msg::ItemNameUnknown).into(), lang.t(line).into())
            })
        })
        .collect();
    let named: Vec<(&str, &str, bool)> =
        entries.iter().zip(&words).map(|(e, (name, _))| (name.as_str(), e.path.as_str(), one_of_many(&e.rule_id))).collect();
    let ends = ends(&named);
    entries
        .into_iter()
        .zip(words)
        .zip(ends)
        .map(|((e, (name, consequence)), end)| {
            let rule = rule_of(&e.rule_id);
            let stays = !e.left && !acts_on(&e.rule_id);
            let (line, ink, pinned) = match e.says {
                Says::Reason(why, ink) => (shown_path(&why), ink, true),
                // An unknown item says so before it says that it stays.
                Says::Rule if rule.is_none() => (consequence, Ink::Amber, false),
                Says::Rule if stays => (lang.t(Msg::ItemStays).into(), Ink::Amber, false),
                Says::Rule => (consequence, Ink::Muted, false),
            };
            let mut open = Vec::new();
            match rule {
                Some(r) if !e.left => {
                    open.push(Part::Words(lang.fmt(Msg::ExplainEvidence, &[("text", r.evidence(lang))])));
                    open.push(Part::Words(lang.fmt(Msg::ExplainCost, &[("text", r.cost(lang))])));
                    if let Some(freed) = e.expected.filter(|&b| !stays && Some(b) != e.bytes) {
                        open.push(Part::Words(lang.fmt(Msg::ItemFreesUpTo, &[("bytes", &fmt::bytes(lang, freed))])));
                    }
                    if stays {
                        open.push(Part::Amber(lang.t(Msg::AppItemCannotAct).into()));
                    }
                }
                None => {
                    open.push(Part::Amber(lang.fmt(Msg::AppRuleUnknown, &[("rule", &shown_path(&e.rule_id))])));
                    if stays {
                        open.push(Part::Amber(lang.t(Msg::AppItemNotTouched).into()));
                    }
                }
                Some(_) => {}
            }
            open.push(Part::Path);
            // Nothing a plan's file says of a title or a class is shown.
            if let Some(r) = rule {
                open.push(Part::Foot(format!("{}  \u{b7}  {}", r.title(lang), r.class.text(lang))));
            }
            Item {
                icon: icon_of(&e.rule_id),
                name,
                end: end.map(|end| shown_path(&end)),
                line,
                ink,
                size: e.bytes.map(|b| fmt::bytes(lang, b)),
                path: shown_path(&e.path),
                pinned,
                open,
            }
        })
        .collect()
}

/// `lead` and `end` on one line of `width`, `end` cut at its start with a sign where it is too
/// long. None where not even the sign and its last character fit beside `lead`.
fn cut_at_start(ui: &egui::Ui, lead: &str, end: &str, font: &egui::FontId, width: f32) -> Option<String> {
    let wide = |s: &str| ui.painter().layout_no_wrap(s.to_string(), font.clone(), Color32::PLACEHOLDER).size().x > width;
    let whole = format!("{lead}{end}");
    if !wide(&whole) {
        return Some(whole);
    }
    let starts: Vec<usize> = end.char_indices().map(|(at, _)| at).skip(1).collect();
    let cut = |at: usize| format!("{lead}\u{2026}{}", &end[at..]);
    let first = starts.partition_point(|&at| wide(&cut(at)));
    starts.get(first).map(|&at| cut(at))
}

impl List {
    /// Makes the rows of what `of` holds, once: again only for another one or another language.
    /// `tag` tells apart two lists of one thing. Nothing is open in a new one.
    pub(super) fn prepare<T: Any + Send + Sync>(&mut self, lang: Lang, tag: u64, of: &Arc<T>, entries: impl FnOnce() -> Vec<Entry>) {
        let same = self.of.as_ref().map(|((t, kept), _)| *t == tag && std::ptr::addr_eq(Arc::as_ptr(kept), Arc::as_ptr(of)));
        let same_words = self.of.as_ref().is_some_and(|(_, l)| *l == lang);
        if same == Some(true) && same_words {
            return;
        }
        self.items = build(lang, entries());
        if same != Some(true) {
            self.open = vec![false; self.items.len()];
        }
        self.open.resize(self.items.len(), false);
        self.of = Some(((tag, of.clone()), lang));
    }

    /// Names one showing of this list.
    fn id(&self) -> (u64, usize) {
        self.of.as_ref().map_or((0, 0), |((tag, kept), _)| (*tag, Arc::as_ptr(kept) as *const u8 as usize))
    }

    /// Draws the rows of `range`, each under a hairline.
    pub(super) fn draw(&mut self, ui: &mut egui::Ui, range: Range<usize>, mut how: Draw<'_>) {
        let p = Palette::of(ui);
        let of = self.id();
        let spacing = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        for n in range {
            super::approval::separator(ui, p.border);
            match how.enter {
                Some(allowed) => {
                    motion::enter(ui, egui::Id::unique(("items-enter", of)), n, allowed, |ui| self.row(ui, n, &mut how));
                }
                None => self.row(ui, n, &mut how),
            }
        }
        ui.spacing_mut().item_spacing.y = spacing;
    }

    fn row(&mut self, ui: &mut egui::Ui, n: usize, how: &mut Draw<'_>) {
        let p = Palette::of(ui);
        let d = how.d;
        let of = self.id();
        let item = &self.items[n];
        let open = self.open[n];
        let paths = how.paths || item.pinned;
        let width = ui.available_width();
        let tile = d.pick(40.0, 28.0, 0.0);
        let icon = d.pick(20.0, 16.0, 16.0);
        let gap: f32 = d.pick(12.0, 8.0, 6.0);
        let chevron = d.pick(16.0, 14.0, 12.0);
        let pad = d.pick(10.0, 6.0, 3.0);
        let text_x = if tile > 0.0 { tile } else { icon } + gap;
        let ink = match item.ink {
            Ink::Muted => p.text_2,
            Ink::Amber => p.amber,
            Ink::Red => p.red,
        };
        let lay = |ui: &egui::Ui, text: String, font: Text, colour, width: f32| ui.painter().layout(text, font.font(d), colour, width.max(1.0));
        let size = item.size.clone().map(|s| ui.painter().layout_no_wrap(s, Text::Size.font(d), p.text));
        let size_width = size.as_ref().map_or(0.0, |s| s.size().x + gap);
        let text_width = (width - text_x - size_width - gap - chevron).max(40.0);
        // Where it is far from the screen, the end of its name is not worked out: its height is
        // one line's either way.
        let near = {
            let (top, clip) = (ui.cursor().top(), ui.clip_rect());
            top < clip.bottom() + 40.0 && top > clip.top() - 200.0
        };
        let font = Text::Name.font(d);
        let mut names = Vec::new();
        match &item.end {
            Some(end) if d == Density::Regular => {
                let lead = format!("{}: ", item.name);
                let one = if near { cut_at_start(ui, &lead, end, &font, text_width) } else { Some(lead.clone()) };
                names.push(lay(ui, one.unwrap_or_else(|| format!("{lead}{end}")), Text::Name, p.text, text_width));
            }
            Some(end) => {
                names.push(lay(ui, format!("{}:", item.name), Text::Name, p.text, text_width));
                names.push(lay(ui, end.clone(), Text::Name, p.text, text_width));
            }
            None => names.push(lay(ui, item.name.clone(), Text::Name, p.text, text_width)),
        }
        let line = lay(ui, item.line.clone(), Text::Line, ink, text_width);
        let path = paths.then(|| lay(ui, item.path.clone(), Text::Mono, p.text_2, width - text_x));
        let between = 1.0;
        let texts = names.iter().map(|g| g.size().y).sum::<f32>() + between + line.size().y;
        let head = texts.max(tile).ceil();
        let under = path.as_ref().map_or(0.0, |g| g.size().y.ceil() + 4.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, pad + head + under + pad), egui::Sense::hover());
        let top = rect.top() + pad;
        let header = Rect::from_min_size(pos2(rect.left(), top), vec2(width, head));
        let path_rect = path.as_ref().map(|g| Rect::from_min_size(pos2(rect.left() + text_x, header.bottom() + 4.0), g.size()));
        if let Some((rows, each)) = how.seen.as_mut() {
            for (row, rect) in [Some(header), path_rect].into_iter().take(*each).enumerate() {
                if let Some(rect) = rect {
                    rows.push((n, row, rect));
                }
            }
        }
        let id = egui::Id::unique(("item-row", of, n));
        // Only a row on screen, or the one that has the focus, takes the Tab focus.
        let reached = ui.is_rect_visible(rect) || ui.memory(|m| m.has_focus(id));
        // Off screen it is still a button for assistive technology (`CLICK` alone: no Tab stop).
        let response = ui.interact(rect, id, if reached { egui::Sense::click() } else { egui::Sense::CLICK });
        let name = {
            let mut said = item.name.clone();
            if let Some(end) = &item.end {
                said = format!("{said}: {end}");
            }
            said = format!("{said}. {}", item.line.trim_end_matches('.'));
            if let Some(size) = &item.size {
                said = format!("{said}. {size}");
            }
            if paths {
                said = format!("{said}. {}", item.path);
            }
            said
        };
        response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, &name));
        ui.ctx().accesskit_node_builder(id, |node| node.set_expanded(open));
        keep_focus(ui, &response);
        if ui.is_rect_visible(rect) {
            if response.hovered() {
                ui.painter().rect_filled(rect, d.pick(10.0, 8.0, 6.0), p.card);
            }
            let painter = ui.painter();
            let level = top + cap_middle(painter, Text::Name.font(d));
            if tile > 0.0 {
                let at = Rect::from_min_size(pos2(rect.left(), top), vec2(tile, tile));
                painter.rect_filled(at, d.pick(10.0, 8.0, 6.0), p.raised);
                item.icon.paint(painter, at.center(), icon, p.amber);
                if how.whole {
                    keep_whole(ui, at);
                }
            } else {
                item.icon.paint(painter, pos2(rect.left() + icon / 2.0, level), icon, p.amber);
            }
            // A text that no part of shows is not painted.
            let put = |at: egui::Pos2, galley: Arc<egui::Galley>, colour| {
                if painter.clip_rect().intersects(Rect::from_min_size(at, galley.size())) {
                    painter.galley(at, galley, colour);
                }
            };
            let mut y = top;
            for galley in names {
                let height = galley.size().y;
                put(pos2(rect.left() + text_x, y), galley, p.text);
                y += height;
            }
            put(pos2(rect.left() + text_x, y + between), line, ink);
            let right = rect.right() - chevron - gap;
            if let Some(size) = size {
                let at = pos2(right - size.size().x, level - cap_middle(painter, Text::Size.font(d)));
                put(at, size, p.text);
            }
            let mark = if open { Icon::ChevronDown } else { Icon::ChevronRight };
            mark.paint(painter, pos2(rect.right() - chevron / 2.0, level), chevron, p.text_3);
            if let (Some(galley), Some(at)) = (path, path_rect) {
                put(at.min, galley, p.text_2);
            }
            focus_ring(ui, &response);
        }
        if open {
            for (k, part) in item.open.iter().enumerate() {
                let wide = (width - text_x).max(1.0);
                let (text, job) = match part {
                    Part::Words(text) => (text.clone(), code(text, Text::Small.font(d), p.text_2)),
                    Part::Amber(text) => (text.clone(), code(text, Text::Small.font(d), p.amber)),
                    Part::Path if paths => continue,
                    Part::Path => (item.path.clone(), plain(&item.path, Text::Mono.font(d), p.text_2)),
                    Part::Foot(text) => (text.clone(), plain(text, Text::Small.font(d), p.text_3)),
                };
                let mut job = job;
                job.wrap.max_width = wide;
                let galley = ui.painter().layout_job(job);
                let (at, _) = ui.allocate_exact_size(vec2(width, galley.size().y.ceil() + 4.0), egui::Sense::hover());
                let at = Rect::from_min_size(pos2(at.left() + text_x, at.top()), galley.size());
                if ui.is_rect_visible(at) {
                    ui.painter().galley(at.min, galley, p.text_2);
                }
                let part = ui.interact(at, id.with(k), egui::Sense::hover());
                // The name is what is written, without the backticks of a rule's words.
                let said = text.replace('`', "");
                part.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &said));
            }
            ui.add_space(pad);
        }
        if response.clicked() {
            let visible = ui.is_rect_visible(rect);
            // A click asked by assistive technology is no key press.
            let assisted = ui.input(|i| i.has_accesskit_action_request(id, egui::accesskit::Action::Click));
            // A held key toggles once, and a row nobody sees is not toggled by a key.
            let by_key = !assisted && !response.clicked_by(egui::PointerButton::Primary);
            if by_key && !(visible && pressed_anew(ui)) {
                return;
            }
            if assisted && !visible {
                ui.scroll_to_rect(rect, None);
            }
            self.open[n] = !open;
            ui.ctx().request_repaint();
        }
    }
}

/// Whether this frame has a press of Enter or Space that is not the repeat of a held key.
fn pressed_anew(ui: &egui::Ui) -> bool {
    ui.input(|i| {
        i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, pressed: true, repeat: false, .. }))
    })
}

/// `text` as it is, in one font.
fn plain(text: &str, font: egui::FontId, colour: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(text, 0.0, egui::TextFormat { font_id: font, color: colour, ..Default::default() });
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(items: &[(&str, &str, bool)]) -> Vec<String> {
        ends(items).into_iter().map(Option::unwrap_or_default).collect()
    }

    /// The rows the drawing reports are exactly those a request waits for: of a known item, one
    /// of no rule and one no act touches, moving and deleting.
    #[test]
    fn the_rows_drawn_are_the_rows_a_request_waits_for() {
        let entry = |rule: &str| Entry {
            rule_id: rule.into(),
            path: r"C:\Users\demo\demo".into(),
            bytes: Some(1),
            expected: Some(1),
            says: Says::Rule,
            left: false,
        };
        for purge_now in [false, true] {
            // The second list has nothing that may be deleted now.
            for rules in [["vscode-caches", "demo-unknown-rule", "claude-desktop-data"], ["demo-unknown-rule", "claude-desktop-data", "demo"]] {
                let ctx = egui::Context::default();
                super::super::kit::install(&ctx);
                let (mut list, mut rows) = (List::default(), Rows::new());
                let of = Arc::new(rules);
                list.prepare(Lang::En, 0, &of, || rules.iter().map(|r| entry(r)).collect());
                let each = crate::core::rows_per_item(purge_now);
                let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0));
                let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let out = ctx.run_ui(input, |ui| {
                    rows.clear();
                    let how = Draw { d: Density::Regular, paths: purge_now, seen: Some((&mut rows, each)), enter: None, whole: false };
                    list.draw(ui, 0..rules.len(), how);
                });
                out.drop_without_applying_deltas();
                let drawn: Vec<(usize, usize)> = rows.iter().map(|&(n, row, _)| (n, row)).collect();
                let wanted: Vec<(usize, usize)> = (0..rules.len()).flat_map(|n| (0..each).map(move |row| (n, row))).collect();
                assert_eq!(drawn, wanted, "{purge_now} {rules:?}");
                assert!(rows.iter().all(|&(.., r)| r.height() > 0.0 && screen.contains_rect(r)), "{rows:?}");
            }
        }
    }

    #[test]
    fn an_unknown_item_that_has_left_is_not_said_to_be_left_alone() {
        for lang in [Lang::En, Lang::PtBr] {
            for (left, line) in [(true, Msg::ItemLineUnknownLeft), (false, Msg::ItemLineUnknown)] {
                let entry = Entry { rule_id: "demo".into(), path: "demo".into(), bytes: None, expected: None, says: Says::Rule, left };
                let items = build(lang, vec![entry]);
                assert_eq!(items[0].line, lang.t(line), "{left}");
            }
            assert!(!lang.t(Msg::ItemLineUnknownLeft).contains(','), "{lang:?}: it says one thing");
        }
    }

    /// The size and the chevron of a row are level with the capitals of its name.
    #[test]
    fn the_size_and_the_chevron_are_level_with_the_name() {
        for d in [Density::Regular, Density::Compact, Density::Tiny] {
            let ctx = egui::Context::default();
            super::super::kit::install(&ctx);
            let mut list = List::default();
            let entry = Entry { rule_id: "pip-cache".into(), path: "demo".into(), bytes: Some(1 << 30), expected: None, says: Says::Rule, left: false };
            list.prepare(Lang::En, 0, &Arc::new(()), || vec![entry]);
            let mut levels = Vec::new();
            for _ in 0..2 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0))), ..Default::default() };
                let out = ctx.run_ui(input, |ui| list.draw(ui, 0..1, Draw { d, paths: false, seen: None, enter: None, whole: false }));
                let chevron = Icon::ChevronRight.glyph().to_string();
                // The middle of the capitals of a text where it was painted; a glyph's own middle.
                let capitals = |start: &str, style: Text| {
                    let at = out.shapes.iter().find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.job.text.starts_with(start) => Some(t.pos.y),
                        _ => None,
                    });
                    let mut middle = 0.0;
                    let measured = ctx.run_ui(egui::RawInput::default(), |ui| middle = cap_middle(ui.painter(), style.font(d)));
                    measured.drop_without_applying_deltas();
                    at.unwrap_or_else(|| panic!("{start}")) + middle
                };
                let mark = out.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == chevron => Some(t.visual_bounding_rect().center().y),
                    _ => None,
                });
                levels = vec![capitals("pip cache", Text::Name), capitals("1.00 GB", Text::Size), mark.expect("a chevron")];
                out.drop_without_applying_deltas();
            }
            assert!(levels.iter().all(|y| (y - levels[0]).abs() <= 1.0), "{d:?}: {levels:?}");
        }
    }

    #[test]
    fn a_name_carries_the_shortest_end_of_the_path_that_tells_it_apart() {
        let edge = [("Edge cache", r"C:\u\Default\Cache", false), ("Edge cache", r"C:\u\Profile 1\Cache", false)];
        assert_eq!(said(&edge), [r"Default\Cache", r"Profile 1\Cache"]);
        // Alone, only one of many says which it is.
        assert_eq!(said(&[("Edge cache", r"C:\u\Cache", false)]), [""]);
        assert_eq!(said(&[("Download", r"C:\ms\chromium-1148", true)]), ["chromium-1148"]);
        // Names of their own are not told apart.
        assert_eq!(said(&[("a", r"C:\x\c", false), ("b", r"C:\y\c", false)]), ["", ""]);
        // Three, of which two share more; case is not a difference.
        let three = [("n", r"C:\a\x\c", false), ("n", r"C:\b\X\C", false), ("n", r"C:\b\y\c", false)];
        assert_eq!(said(&three), [r"a\x\c", r"b\X\C", r"y\c"]);
    }

    #[test]
    fn equal_paths_end_with_the_whole_path_and_an_empty_one_with_nothing() {
        assert_eq!(said(&[("n", r"C:\a\b", false), ("n", r"C:\a\b", false)]), [r"C:\a\b", r"C:\a\b"]);
        assert_eq!(said(&[("n", "", true), ("n", "", false)]), ["", ""]);
    }

    #[test]
    fn two_thousand_names_of_one_rule_are_told_apart() {
        let paths: Vec<String> = (0..2000).map(|i| format!(r"C:\Users\demo\Temp\dir-{}\file-{}", i / 10, i % 10)).collect();
        let items: Vec<(&str, &str, bool)> = paths.iter().map(|p| ("t", p.as_str(), true)).collect();
        let out = said(&items);
        let distinct: std::collections::HashSet<&String> = out.iter().collect();
        assert_eq!(distinct.len(), 2000);
    }

    /// A list of `n` moving items in a window of 600x400 that scrolls, as a screen draws it.
    struct Shown {
        ctx: egui::Context,
        list: List,
        paths: bool,
        offset: Option<f32>,
        time: f64,
    }

    fn entry(n: usize) -> Entry {
        let path = format!(r"C:\Users\demo\item-{n:02}");
        Entry { rule_id: "pip-cache".into(), path, bytes: Some(1), expected: Some(1), says: Says::Rule, left: false }
    }

    impl Shown {
        fn new(n: usize) -> Shown {
            let ctx = egui::Context::default();
            super::super::kit::install(&ctx);
            ctx.enable_accesskit();
            let mut list = List::default();
            list.prepare(Lang::En, 0, &Arc::new(()), || (0..n).map(entry).collect());
            let mut shown = Shown { ctx, list, paths: false, offset: None, time: 0.0 };
            shown.frame(Vec::new());
            shown
        }

        /// Draws one frame: its shapes and what assistive technology is told.
        fn frame(&mut self, events: Vec<egui::Event>) -> (Vec<egui::epaint::ClippedShape>, Option<egui::accesskit::TreeUpdate>) {
            self.time += 0.1;
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0));
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(self.time), events, ..Default::default() };
            let (list, paths, offset) = (&mut self.list, self.paths, self.offset.take());
            let out = self.ctx.run_ui(input, |ui| {
                let mut area = egui::ScrollArea::vertical();
                if let Some(offset) = offset {
                    area = area.vertical_scroll_offset(offset);
                }
                area.show(ui, |ui| {
                    let n = list.items.len();
                    list.draw(ui, 0..n, Draw { d: Density::Regular, paths, seen: None, enter: None, whole: false });
                });
            });
            let drawn = (out.shapes.clone(), out.platform_output.accesskit_update.clone());
            out.drop_without_applying_deltas();
            drawn
        }

        fn id(&self, n: usize) -> egui::Id {
            egui::Id::unique(("item-row", self.list.id(), n))
        }

        fn key(&mut self, key: egui::Key, pressed: bool) {
            self.frame(vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }]);
        }

        fn on_screen(&self, n: usize) -> bool {
            let row = self.ctx.read_response(self.id(n)).expect("drawn").rect;
            row.bottom() > 0.0 && row.top() < 400.0
        }

        /// How many times `text` is painted on its own.
        fn painted(&mut self, text: &str) -> usize {
            let (shapes, _) = self.frame(Vec::new());
            shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == text)).count()
        }
    }

    #[test]
    fn a_new_plan_on_the_same_list_starts_with_every_row_closed() {
        let mut list = List::default();
        let (first, next) = (Arc::new(1), Arc::new(2));
        list.prepare(Lang::En, 0, &first, || vec![entry(0), entry(1)]);
        list.open = vec![true, true];
        list.prepare(Lang::En, 0, &next, || vec![entry(2), entry(3)]);
        assert_eq!(list.open, [false, false]);
    }

    #[test]
    fn an_item_of_no_known_rule_gets_the_unknown_icon() {
        // The second has the shape of an editor's rule and is none.
        for rule in ["demo-unknown-rule", "vscode-foo-caches"] {
            assert!(icon_of(rule) == Icon::Help, "{rule}");
        }
    }

    #[test]
    fn an_open_row_does_not_repeat_the_path_that_is_already_in_sight() {
        for paths in [false, true] {
            let mut shown = Shown::new(1);
            shown.paths = paths;
            shown.list.open[0] = true;
            assert_eq!(shown.painted(r"C:\Users\demo\item-00"), 1, "{paths}");
        }
    }

    #[test]
    fn what_deleting_frees_is_said_where_it_is_not_the_size() {
        for (expected, said) in [(1, true), (2, false)] {
            let items = build(Lang::En, vec![Entry { bytes: Some(2), expected: Some(expected), ..entry(0) }]);
            let frees = Lang::En.fmt(Msg::ItemFreesUpTo, &[("bytes", &fmt::bytes(Lang::En, expected))]);
            let found = items[0].open.iter().any(|p| matches!(p, Part::Words(t) if *t == frees));
            assert_eq!(found, said, "{expected}");
        }
    }

    /// An edge of a small window's list cuts no tile. The row's own glyphs happen to move such an
    /// edge above the tile as well, so what is looked at is that the row asks for it.
    #[test]
    fn a_compact_row_asks_that_its_tile_is_whole_or_absent() {
        let ctx = egui::Context::default();
        super::super::kit::install(&ctx);
        let mut list = List::default();
        list.prepare(Lang::En, 0, &Arc::new(()), || vec![entry(0)]);
        let (mut top, mut kept) = (0.0, Vec::new());
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            top = ui.cursor().top();
            list.draw(ui, 0..1, Draw { d: Density::Compact, paths: false, seen: None, enter: None, whole: true });
            kept = super::super::decide::kept(ui);
        });
        out.drop_without_applying_deltas();
        // Under the hairline and the row's padding.
        assert_eq!(kept, [(top + 1.0 + 6.0, top + 1.0 + 6.0 + 28.0)]);
    }

    #[test]
    fn a_held_enter_or_space_toggles_a_row_once() {
        for key in [egui::Key::Enter, egui::Key::Space] {
            let mut shown = Shown::new(3);
            let id = shown.id(0);
            shown.ctx.memory_mut(|m| m.request_focus(id));
            shown.frame(Vec::new());
            shown.key(key, true);
            assert!(shown.list.open[0], "{key:?}: the press opens it");
            // Pressed again and not released: egui marks each as a repeat.
            for _ in 0..3 {
                shown.key(key, true);
                assert!(shown.list.open[0], "{key:?}: held, it toggles once");
            }
            shown.key(key, false);
            shown.key(key, true);
            assert!(!shown.list.open[0], "{key:?}: pressed anew, it closes");
        }
    }

    #[test]
    fn enter_and_space_do_nothing_to_a_row_that_is_not_in_sight() {
        for key in [egui::Key::Enter, egui::Key::Space] {
            let mut shown = Shown::new(40);
            let id = shown.id(0);
            shown.ctx.memory_mut(|m| m.request_focus(id));
            shown.frame(Vec::new());
            shown.offset = Some(10_000.0);
            shown.frame(Vec::new());
            // Where a row was drawn is read one frame later.
            shown.frame(Vec::new());
            assert!(!shown.on_screen(0) && shown.ctx.memory(|m| m.has_focus(id)), "{key:?}: it left with the focus");
            shown.key(key, true);
            assert!(!shown.list.open[0], "{key:?}");
        }
    }

    #[test]
    fn a_row_off_screen_is_a_button_to_assistive_technology_and_no_tab_stop() {
        use egui::accesskit::{Action, ActionRequest, TreeId};
        let mut shown = Shown::new(40);
        let id = shown.id(30);
        let (_, update) = shown.frame(Vec::new());
        let update = update.expect("accesskit is on");
        let (_, node) = update.nodes.iter().find(|(n, _)| *n == id.accesskit_id()).expect("a node");
        assert!(node.supports_action(Action::Click) && !node.supports_action(Action::Focus), "{node:?}");
        assert!(!shown.on_screen(30));
        let click = ActionRequest { action: Action::Click, target_tree: TreeId::ROOT, target_node: id.accesskit_id(), data: None };
        shown.frame(vec![egui::Event::AccessKitActionRequest(click)]);
        assert!(shown.list.open[30], "the click opens it");
        for _ in 0..20 {
            shown.frame(Vec::new());
        }
        assert!(shown.on_screen(30), "and brings it into sight");
    }
}
