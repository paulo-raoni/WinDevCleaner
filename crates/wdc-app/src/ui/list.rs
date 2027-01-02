//! The list of items, in the request, the drafted plan and the result: one row for the items of
//! each kind ([`group`]), which says what they are, what happens if they go and their size. The
//! rest opens on a click. An item of no known rule stands open for good, and its row is no
//! button.
//!
//! What a request counts as seen is reported in up to four parts of each row: 0 its head; 1 its
//! folders (or its path), with the line that says it cannot be acted on; 2 why it is there; 3 what
//! removing it costs, with the rule's title and class. A closed row reports its head alone.
//!
//! A row is painted: no text of it can be selected or has a tooltip, so nothing lies over what
//! is being read.

use std::any::Any;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Rect};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::decide::{keep_focus, keep_whole};
use super::kit::widgets::{above_opened, cap_middle, focus_ring};
use super::kit::{motion, text::code, Density, Icon, Palette, Text};
use super::left_out::LeftOut;
use super::plan::Rows;
use super::shared::{editor_of, item_words, rule_of};
use crate::core::act::acts_on;
use crate::core::counted_parts;
use crate::core::group::{self, Grouped, Noun};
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
    /// Unknown where a report holds no entry of the item.
    pub is_dir: Option<bool>,
    /// Items of different outcomes are not in one row.
    pub outcome: u8,
    /// It is deleted for good, or the draft speaks of that: which sentence says it.
    pub deletes: bool,
    /// It is in a request that deletes right away, which may wait for more of its row.
    pub waits: bool,
}

/// A line of what opens under a row.
enum Part {
    /// The folder that all of the row's folders are under, said once.
    Shared(String),
    /// One of the row's folders: its path, or the rest of it under the shared one, and its size.
    Folder(String, Option<String>),
    /// A rule's words, which write commands between backticks, and the part they belong to.
    Words(usize, String),
    Amber(String),
    Path,
    /// The rule's full title and its class.
    Foot(String),
}

impl Part {
    /// The part of its row that the line belongs to.
    fn row(&self) -> usize {
        match self {
            Part::Shared(_) | Part::Folder(..) | Part::Amber(_) | Part::Path => 1,
            Part::Words(row, _) => *row,
            Part::Foot(_) => 3,
        }
    }
}

/// A row, worked out once for a plan or a result.
struct Item {
    icon: Icon,
    name: String,
    /// The end of the path that tells a single item from the others of its name.
    end: Option<String>,
    line: String,
    ink: Ink,
    size: Option<String>,
    /// The engine leaves it in place: its size is said quietly.
    stays: bool,
    /// The path of a single item.
    path: String,
    /// The path is in sight, closed or open.
    pinned: bool,
    /// Open for good: an item of no known rule.
    fixed: bool,
    /// Its folders are in sight while the row is closed: what a deletion waits for.
    stands: bool,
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
    /// The row under the list, "Details", is open.
    details: bool,
    /// What the draft left out, as "Details" holds it.
    pub(super) out: LeftOut,
}

/// How a list is drawn this frame.
pub(super) struct Draw<'a> {
    pub d: Density,
    /// Where a request's rows are reported as they are drawn, for what counts as seen.
    pub seen: Option<&'a mut Rows>,
    /// The rows come in, where motion is allowed. None on a request: all is there at once.
    pub enter: Option<bool>,
    /// The window draws whole lines only, so what is not text says where it stands.
    pub whole: bool,
}

/// The icon of an item of this rule.
pub(super) fn icon_of(rule_id: &str) -> Icon {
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
pub(super) fn one_of_many(rule_id: &str) -> bool {
    matches!(rule_id, "playwright-browsers" | "temp-old" | "nvidia-ota-artifacts")
        || matches!(editor_of(rule_id), Some((_, "obsolete-extension" | "staging-folder" | "installed-extension")))
}

/// For each (name, path, one of many), the shortest end of the path that tells it from the other
/// paths of the same name: none where the name is alone and not one of many. Sorted by their ends,
/// each path has only its two neighbours to differ from. Equal paths are given whole.
pub(super) fn ends(items: &[(&str, &str, bool)]) -> Vec<Option<String>> {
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

/// What the row of several items of this rule is called, where the singular would be wrong.
pub(super) fn several(lang: Lang, rule_id: &str) -> Option<String> {
    let (app, rest) = editor_of(rule_id).unwrap_or(("", rule_id));
    let msg = match (app.is_empty(), rest) {
        (true, "temp-old") => Msg::ItemNamesTemp,
        (true, "playwright-browsers") => Msg::ItemNamesPlaywright,
        (true, "nvidia-ota-artifacts") => Msg::ItemNamesNvidiaOta,
        (false, "obsolete-extension") => Msg::ItemNamesObsolete,
        (false, "staging-folder") => Msg::ItemNamesStaging,
        (false, "installed-extension") => Msg::ItemNamesInstalled,
        _ => return None,
    };
    Some(lang.fmt(msg, &[("app", app)]))
}

fn build(lang: Lang, entries: Vec<Entry>) -> Vec<Item> {
    let words: Vec<(String, String)> = entries
        .iter()
        .map(|e| {
            let (name, mut line) = item_words(lang, &e.rule_id).unwrap_or_else(|| {
                // What has left was touched: only that no rule knows it is said of it.
                let line = if e.left { Msg::ItemLineUnknownLeft } else { Msg::ItemLineUnknown };
                (lang.t(Msg::ItemNameUnknown).into(), lang.t(line).into())
            });
            // What only moves keeps its contents.
            if e.rule_id == "temp-old" && !e.deletes {
                line = lang.t(Msg::ItemLineTempMove).into();
            }
            (name, line)
        })
        .collect();
    let named: Vec<(&str, &str, bool)> =
        entries.iter().zip(&words).map(|(e, (name, _))| (name.as_str(), e.path.as_str(), one_of_many(&e.rule_id))).collect();
    let ends = ends(&named);
    let grouped: Vec<Grouped<'_>> = entries
        .iter()
        .map(|e| Grouped {
            rule_id: &e.rule_id,
            is_dir: e.is_dir,
            bytes: e.bytes,
            expected: e.expected,
            outcome: e.outcome,
            reason: matches!(e.says, Says::Reason(..)),
        })
        .collect();
    group::rows(&grouped)
        .into_iter()
        .map(|row| {
            let n = row.of[0];
            let e = &entries[n];
            let (name, consequence) = &words[n];
            let many = row.of.len() > 1;
            let rule = rule_of(&e.rule_id);
            let stays = !e.left && !acts_on(&e.rule_id);
            let (mut line, ink, pinned) = match &e.says {
                Says::Reason(why, ink) => (shown_path(why), *ink, true),
                // An unknown item says so before it says that it stays.
                Says::Rule if rule.is_none() => (consequence.clone(), Ink::Amber, false),
                Says::Rule if stays => (lang.t(Msg::ItemStays).into(), Ink::Amber, false),
                Says::Rule => (consequence.clone(), Ink::Muted, false),
            };
            if many {
                let msg = match row.noun {
                    Noun::Folders => Msg::ItemsFolders,
                    Noun::Files => Msg::ItemsFiles,
                    Noun::Items => Msg::ItemsMixed,
                };
                line = lang.fmt(msg, &[("n", &row.of.len().to_string())]) + &line;
            }
            let size = |b: u64| fmt::bytes(lang, b);
            let fixed = rule.is_none();
            let mut open = Vec::new();
            if fixed {
                open.push(Part::Path);
                open.push(Part::Amber(lang.fmt(Msg::AppRuleUnknown, &[("rule", &shown_path(&e.rule_id))])));
            } else {
                if !pinned {
                    let paths: Vec<&str> = row.of.iter().map(|&k| entries[k].path.as_str()).collect();
                    let paths = match group::shared_folder(&paths) {
                        Some((folder, rest)) => {
                            open.push(Part::Shared(shown_path(folder)));
                            rest
                        }
                        None => paths,
                    };
                    open.extend(paths.iter().zip(&row.of).map(|(path, &k)| Part::Folder(shown_path(path), entries[k].bytes.map(size))));
                }
                if stays {
                    open.push(Part::Amber(lang.t(Msg::AppItemCannotAct).into()));
                }
            }
            // Nothing a plan's file says of a title or a class is shown.
            if let Some(r) = rule {
                if !e.left {
                    open.push(Part::Words(2, lang.fmt(Msg::ExplainEvidence, &[("text", r.evidence(lang))])));
                    open.push(Part::Words(3, lang.fmt(Msg::ExplainCost, &[("text", r.cost(lang))])));
                    if let Some(freed) = row.expected.filter(|&b| !stays && Some(b) != row.bytes) {
                        open.push(Part::Words(3, lang.fmt(Msg::ItemFreesUpTo, &[("bytes", &size(freed))])));
                    }
                }
                open.push(Part::Foot(format!("{}  \u{b7}  {}", r.title(lang), r.class.text(lang))));
            }
            let name = many.then(|| several(lang, &e.rule_id)).flatten().unwrap_or_else(|| name.clone());
            Item {
                icon: icon_of(&e.rule_id),
                name,
                end: ends[n].as_ref().filter(|_| !many).map(|end| shown_path(end)),
                line,
                ink,
                size: row.bytes.map(size),
                stays,
                path: shown_path(&e.path),
                pinned,
                fixed,
                stands: !fixed && !pinned && counted_parts(&e.rule_id, row.of.len(), e.waits) > 1,
                open,
            }
        })
        .collect()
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
            self.details = false;
            self.out = LeftOut::default();
        }
        self.open.resize(self.items.len(), false);
        self.of = Some(((tag, of.clone()), lang));
    }

    /// How many rows it has.
    pub(super) fn len(&self) -> usize {
        self.items.len()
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
        // Open for good: no chevron, no click and no Tab stop.
        let fixed = item.fixed;
        let open = fixed || self.open[n];
        let pinned = item.pinned;
        let width = ui.available_width();
        let tile = d.pick(48.0, 38.0, 0.0);
        let icon = d.pick(22.0, 19.0, 16.0);
        let gap: f32 = d.pick(12.0, 8.0, 6.0);
        // Kept beside a row that has none, so that all the sizes end at one edge.
        let chevron = d.pick(16.0, 14.0, 12.0);
        let pad = d.pick(10.0, 7.0, 3.0);
        let under_part = 4.0;
        let text_x = if tile > 0.0 { tile } else { icon } + gap;
        let ink = match item.ink {
            Ink::Muted => p.text_2,
            Ink::Amber => p.amber,
            Ink::Red => p.red,
        };
        let lay = |ui: &egui::Ui, text: String, font: Text, colour, width: f32| ui.painter().layout(text, font.font(d), colour, width.max(1.0));
        let (size_font, size_ink) = if item.stays { (Text::Line, p.text_2) } else { (Text::Size, p.text) };
        let size = item.size.clone().map(|s| ui.painter().layout_no_wrap(s, size_font.font(d), size_ink));
        let size_width = size.as_ref().map_or(0.0, |s| s.size().x + gap);
        let text_width = (width - text_x - size_width - gap - chevron).max(40.0);
        // A name is never cut: what tells two items apart wraps whole.
        let mut names = Vec::new();
        match &item.end {
            Some(end) if d == Density::Regular => names.push(lay(ui, format!("{}: {end}", item.name), Text::Name, p.text, text_width)),
            Some(end) => {
                names.push(lay(ui, format!("{}:", item.name), Text::Name, p.text, text_width));
                names.push(lay(ui, end.clone(), Text::Name, p.text, text_width));
            }
            None => names.push(lay(ui, item.name.clone(), Text::Name, p.text, text_width)),
        }
        // The sentence may run under the size, which stands level with the name.
        let line = lay(ui, item.line.clone(), Text::Line, ink, (width - text_x - gap - chevron).max(40.0));
        let path = pinned.then(|| lay(ui, item.path.clone(), Text::OpenPath, p.text_2, width - text_x));
        let between = d.pick(5.0, 3.0, 1.0);
        let texts = names.iter().map(|g| g.size().y).sum::<f32>() + between + line.size().y;
        let head = texts.max(tile).ceil();
        // Where the texts are lower than the tile, they stand in its middle.
        let inset = ((head - texts) / 2.0).floor().max(0.0);
        let under = path.as_ref().map_or(0.0, |g| g.size().y.ceil() + 4.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, pad + head + under + pad), egui::Sense::hover());
        let top = rect.top() + pad;
        let header = Rect::from_min_size(pos2(rect.left(), top), vec2(width, head));
        let path_rect = path.as_ref().map(|g| Rect::from_min_size(pos2(rect.left() + text_x, header.bottom() + 4.0), g.size()));
        let id = egui::Id::unique(("item-row", of, n));
        let said = {
            let mut said = item.name.clone();
            if let Some(end) = &item.end {
                said = format!("{said}: {end}");
            }
            said = format!("{said}. {}", item.line.trim_end_matches('.'));
            if let Some(size) = &item.size {
                said = format!("{said}. {size}");
            }
            if pinned {
                said = format!("{said}. {}", item.path);
            }
            said
        };
        let response = if fixed {
            let response = ui.interact(rect, id, egui::Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &said));
            None
        } else {
            Some(button(ui, id, rect, open, &said))
        };
        if ui.is_rect_visible(rect) {
            if response.as_ref().is_some_and(|r| r.hovered()) {
                ui.painter().rect_filled(rect, d.pick(10.0, 8.0, 6.0), p.card);
            }
            let painter = ui.painter();
            let first = top + inset;
            let level = first + cap_middle(painter, Text::Name.font(d));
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
            let mut y = first;
            for galley in names {
                let height = galley.size().y;
                put(pos2(rect.left() + text_x, y), galley, p.text);
                y += height;
            }
            put(pos2(rect.left() + text_x, y + between), line, ink);
            let right = rect.right() - chevron - gap;
            if let Some(size) = size {
                let at = pos2(right - size.size().x, level - cap_middle(painter, size_font.font(d)));
                put(at, size, size_ink);
            }
            if let (Some(galley), Some(at)) = (path, path_rect) {
                put(at.min, galley, p.text_2);
            }
            if let Some(response) = &response {
                let mark = if open { Icon::ChevronDown } else { Icon::ChevronRight };
                mark.paint(painter, pos2(rect.right() - chevron / 2.0, level), chevron, p.text_3);
                focus_ring(ui, response);
            }
        }
        // Where each part of the row is: one rectangle around all its lines.
        let mut drawn = [Some(header), None, None, None];
        if open || item.stands {
            // Under the shared folder, the rest of each path stands in from it.
            let shared = item.open.iter().any(|p| matches!(p, Part::Shared(_)));
            if !fixed {
                ui.add_space(above_opened(d));
            }
            // Closed, a row that stands shows its folders alone.
            for (k, part) in item.open.iter().enumerate().filter(|(_, p)| open || p.row() == 1) {
                let step = if shared && matches!(part, Part::Folder(..)) { d.pick(16.0, 12.0, 8.0) } else { 0.0 };
                let wide = (width - text_x - step).max(1.0);
                // A folder's size ends where the row's own does, left of the chevron's column.
                let aside = chevron + gap;
                let size = match part {
                    Part::Folder(_, Some(size)) => Some(ui.painter().layout_no_wrap(size.clone(), Text::OpenStrong.font(d), p.text)),
                    _ => None,
                };
                let beside = size.as_ref().map_or(0.0, |s| s.size().x + gap + aside);
                let (text, job) = match part {
                    Part::Words(_, text) => (text.clone(), code(text, Text::Open.font(d), p.text_2)),
                    Part::Amber(text) => (text.clone(), code(text, Text::Open.font(d), p.amber)),
                    Part::Shared(path) | Part::Folder(path, _) => (path.clone(), plain(path, Text::OpenPath.font(d), p.text_2)),
                    Part::Path if pinned => continue,
                    Part::Path => (item.path.clone(), plain(&item.path, Text::OpenPath.font(d), p.text_2)),
                    Part::Foot(text) => (text.clone(), plain(text, Text::Open.font(d), p.text_3)),
                };
                let mut job = job;
                job.wrap.max_width = (wide - beside).max(1.0);
                let galley = ui.painter().layout_job(job);
                let high = galley.size().y.max(size.as_ref().map_or(0.0, |s| s.size().y));
                let (at, _) = ui.allocate_exact_size(vec2(width, high.ceil() + under_part), egui::Sense::hover());
                let text_at = Rect::from_min_size(pos2(at.left() + text_x + step, at.top()), galley.size());
                let size = size.map(|s| (Rect::from_min_size(pos2(at.right() - aside - s.size().x, at.top()), s.size()), s));
                let whole = size.as_ref().map_or(text_at, |(r, _)| text_at.union(*r));
                let row = &mut drawn[part.row()];
                *row = Some(row.map_or(whole, |r| r.union(whole)));
                if ui.is_rect_visible(text_at) {
                    ui.painter().galley(text_at.min, galley, p.text_2);
                }
                // The name is what is written, without the backticks of a rule's words.
                let said = text.replace('`', "");
                let line = ui.interact(text_at, id.with(k), egui::Sense::hover());
                line.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &said));
                if let Some((r, galley)) = size {
                    let said = galley.job.text.clone();
                    if ui.is_rect_visible(r) {
                        ui.painter().galley(r.min, galley, p.text);
                    }
                    let line = ui.interact(r, id.with((k, "size")), egui::Sense::hover());
                    line.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &said));
                }
            }
            ui.add_space(pad);
        }
        if let Some(rows) = how.seen.as_mut() {
            rows.extend(drawn.iter().enumerate().filter_map(|(row, rect)| rect.map(|rect| (n, row, rect))));
        }
        let Some(response) = response else { return };
        if toggled(ui, &response, id, rect) {
            self.open[n] = !self.open[n];
            ui.ctx().request_repaint();
        }
    }

    /// The row under the list, under a hairline, that opens what is said of the whole. Returns
    /// whether it is open. It is never part of what counts as seen.
    pub(super) fn fold(&mut self, ui: &mut egui::Ui, d: Density, label: &str) -> bool {
        let id = egui::Id::unique(("details-row", self.id()));
        opener(ui, d, id, label, &mut self.details)
    }
}

/// A line under a hairline that opens in place what `open` says is shown. Returns whether it is
/// open.
pub(super) fn opener(ui: &mut egui::Ui, d: Density, id: egui::Id, label: &str, open: &mut bool) -> bool {
    let p = Palette::of(ui);
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    super::approval::separator(ui, p.border);
    let galley = ui.painter().layout_no_wrap(label.to_string(), Text::Section.font(d), p.text);
    let height = (galley.size().y + 2.0 * d.pick(10.0, 6.0, 3.0)).ceil();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
    ui.spacing_mut().item_spacing.y = spacing;
    let response = button(ui, id, rect, *open, label);
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter().rect_filled(rect, d.pick(10.0, 8.0, 6.0), p.card);
        }
        let top = (rect.center().y - galley.size().y / 2.0).round();
        let level = top + cap_middle(ui.painter(), Text::Section.font(d));
        ui.painter().galley(pos2(rect.left(), top), galley, p.text);
        let chevron = d.pick(16.0, 14.0, 12.0);
        let mark = if *open { Icon::ChevronDown } else { Icon::ChevronRight };
        mark.paint(ui.painter(), pos2(rect.right() - chevron / 2.0, level), chevron, p.text_3);
        focus_ring(ui, &response);
    }
    if toggled(ui, &response, id, rect) {
        *open = !*open;
        ui.ctx().request_repaint();
    }
    if *open {
        ui.add_space(above_opened(d));
    }
    *open
}

/// A row that is a button: its name, and whether it is open.
pub(super) fn button(ui: &egui::Ui, id: egui::Id, rect: Rect, open: bool, said: &str) -> egui::Response {
    // Only a row on screen, or the one that has the focus, takes the Tab focus.
    let reached = ui.is_rect_visible(rect) || ui.memory(|m| m.has_focus(id));
    button_reached(ui, id, rect, open, said, reached)
}

/// The same, where the caller says whether the row takes the Tab focus now.
pub(super) fn button_reached(ui: &egui::Ui, id: egui::Id, rect: Rect, open: bool, said: &str, reached: bool) -> egui::Response {
    // Off screen it is still a button for assistive technology (`CLICK` alone: no Tab stop).
    let response = ui.interact(rect, id, if reached { egui::Sense::click() } else { egui::Sense::CLICK });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, said));
    ui.ctx().accesskit_node_builder(id, |node| node.set_expanded(open));
    // A small window draws no line that its list's edge would cut: the row Tab goes to is brought
    // whole into view, or its focus would be where nothing is drawn.
    let window = ui.ctx().viewport_rect().size();
    if response.gained_focus() && Density::of(window.x, window.y) != Density::Regular {
        ui.scroll_to_rect(rect.expand(4.0), None);
    }
    keep_focus(ui, &response);
    response
}

/// Whether this frame toggles the row of this response.
pub(super) fn toggled(ui: &egui::Ui, response: &egui::Response, id: egui::Id, rect: Rect) -> bool {
    if !response.clicked() {
        return false;
    }
    let visible = ui.is_rect_visible(rect);
    // A click asked by assistive technology is no key press.
    let assisted = ui.input(|i| i.has_accesskit_action_request(id, egui::accesskit::Action::Click));
    // A held key toggles once, and a row nobody sees is not toggled by a key.
    let by_key = !assisted && !response.clicked_by(egui::PointerButton::Primary);
    if by_key && !(visible && pressed_anew(ui)) {
        return false;
    }
    if assisted && !visible {
        ui.scroll_to_rect(rect, None);
    }
    true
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
    /// of no rule and one no act touches, moving and deleting, and of rows opened in a move.
    #[test]
    fn the_rows_drawn_are_the_rows_a_request_waits_for() {
        let entry = |rule: &str| Entry {
            rule_id: rule.into(),
            path: format!(r"C:\Users\demo\{rule}"),
            bytes: Some(1),
            // Not the size: what deleting frees has its own line.
            expected: Some(2),
            says: Says::Rule,
            left: false,
            is_dir: Some(true),
            outcome: 0,
            deletes: true,
            waits: false,
        };
        // Moving with the rows closed, moving with them opened, and deleting.
        for (purge_now, opened) in [(false, false), (false, true), (true, false)] {
            // The second list has nothing that may be deleted now.
            for rules in [["vscode-caches", "demo-unknown-rule", "claude-desktop-data"], ["demo-unknown-rule", "claude-desktop-data", "demo"]] {
                let ctx = egui::Context::default();
                super::super::kit::install(&ctx);
                let (mut list, mut rows) = (List::default(), Rows::new());
                let of = Arc::new(rules);
                list.prepare(Lang::En, 0, &of, || rules.iter().map(|r| Entry { waits: purge_now, ..entry(r) }).collect());
                list.open = vec![opened; rules.len()];
                let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 900.0));
                let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let out = ctx.run_ui(input, |ui| {
                    rows.clear();
                    let how = Draw { d: Density::Regular, seen: Some(&mut rows), enter: None, whole: false };
                    list.draw(ui, 0..rules.len(), how);
                });
                // Every text and where it was painted.
                let painted: Vec<(String, Rect)> = out
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Text(t) => Some((t.galley.job.text.clone(), Rect::from_min_size(t.pos, t.galley.size()))),
                        _ => None,
                    })
                    .collect();
                out.drop_without_applying_deltas();
                let drawn: Vec<(usize, usize)> = rows.iter().map(|&(n, row, _)| (n, row)).collect();
                // All the parts of a row that is open, as an item of no known rule is for good
                // (it has two); else its head, in a deletion too.
                let each = |rule: &str| match crate::core::rows_of(rule) {
                    all if opened || all == 2 => all,
                    _ => 1,
                };
                let wanted: Vec<(usize, usize)> = rules.iter().enumerate().flat_map(|(n, rule)| (0..each(rule)).map(move |row| (n, row))).collect();
                assert_eq!(drawn, wanted, "{purge_now} {opened} {rules:?}");
                assert!(rows.iter().all(|&(.., r)| r.height() > 0.0 && screen.contains_rect(r)), "{rows:?}");
                // No row's rectangle lies over another's lines.
                assert!(rows.windows(2).all(|w| w[0].2.bottom() <= w[1].2.top() + 0.5), "{rows:?}");
                if !opened {
                    continue;
                }
                // Each line under a head lies in the rectangle its row reports.
                let reported = |n: usize, row: usize| rows.iter().find(|r| (r.0, r.1) == (n, row)).map(|r| r.2);
                for (n, item) in list.items.iter().enumerate() {
                    let top = reported(n, 0).expect("a head").top();
                    let end = reported(n + 1, 0).map_or(f32::INFINITY, |r| r.top());
                    for part in &item.open {
                        let text = match part {
                            Part::Words(_, text) | Part::Amber(text) | Part::Foot(text) => text.replace('`', ""),
                            Part::Shared(path) | Part::Folder(path, _) => path.clone(),
                            Part::Path => item.path.clone(),
                        };
                        let line = painted.iter().find(|(said, at)| *said == text && at.top() >= top && at.top() < end);
                        let at = line.unwrap_or_else(|| panic!("not painted: {text}")).1;
                        let row = reported(n, part.row());
                        assert!(row.is_some_and(|r| r.expand(0.5).contains_rect(at)), "{n} {purge_now} {text}: {at:?} not in {row:?}");
                    }
                }
            }
        }
    }

    /// The ring of a focused row that is open never meets the first line of what it opened, at
    /// any density: of a list's row, of the line that opens what is said of the whole, and of a
    /// row of the System items, Programs and Agent screens.
    #[test]
    fn the_ring_of_an_open_row_does_not_meet_what_it_opened() {
        use crate::ui::system::rows::{self, Row};

        let mut failed = Vec::new();
        for d in [Density::Regular, Density::Compact, Density::Tiny] {
            for place in ["list", "opener", "rows"] {
                let ctx = egui::Context::default();
                super::super::kit::install(&ctx);
                let mut list = List::default();
                let of = Arc::new(());
                let entry = Entry {
                    rule_id: "vscode-caches".into(),
                    path: r"C:\Users\demo\cache".into(),
                    bytes: Some(1),
                    expected: None,
                    says: Says::Rule,
                    left: false,
                    is_dir: Some(true),
                    outcome: 0,
                    deletes: false,
                    waits: false,
                };
                list.prepare(Lang::En, 0, &of, || vec![entry]);
                list.open = vec![true];
                let row_id = match place {
                    "list" => egui::Id::unique(("item-row", list.id(), 0_usize)),
                    _ => egui::Id::unique("demo-row"),
                };
                let (mut row, mut wrong) = (Rect::NOTHING, None);
                for _ in 0..3 {
                    let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 900.0));
                    let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                    let mut focus = Color32::PLACEHOLDER;
                    let out = ctx.run_ui(input, |ui| {
                        focus = Palette::of(ui).focus;
                        ui.add_space(20.0);
                        ui.memory_mut(|m| m.request_focus(row_id));
                        match place {
                            "list" => list.draw(ui, 0..1, Draw { d, seen: None, enter: None, whole: false }),
                            "opener" => {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                if opener(ui, d, row_id, "Demo", &mut true) {
                                    ui.label("first line");
                                }
                            }
                            _ => {
                                let mut all = rows::List::default();
                                let demo = Row {
                                    icon: Icon::Package,
                                    colour: Color32::WHITE,
                                    name: "Demo",
                                    said: "Demo",
                                    line: "",
                                    status: None,
                                    figure: None,
                                    share: None,
                                    open: true,
                                };
                                let shown = rows::row(ui, &mut all, row_id, d, demo);
                                rows::details(ui, d, &shown, |ui| {
                                    rows::para(ui, d, Text::Line, "first line", Color32::WHITE);
                                });
                            }
                        }
                        row = ui.ctx().read_response(row_id).map_or(Rect::NOTHING, |r| r.rect);
                    });
                    let ring = out.shapes.iter().find_map(|s| match &s.shape {
                        egui::Shape::Rect(r) if r.stroke.width == 2.0 && r.stroke.color == focus => Some(r.rect),
                        _ => None,
                    });
                    // The first of the texts under the row: the row's own stand inside it.
                    let under = out.shapes.iter().filter_map(|s| match &s.shape {
                        egui::Shape::Text(t) => Some(Rect::from_min_size(t.pos, t.galley.size())),
                        _ => None,
                    });
                    let first = under.filter(|t| t.top() >= row.bottom() - 0.5).min_by(|a, b| a.top().total_cmp(&b.top()));
                    wrong = match (ring, first) {
                        (Some(ring), Some(first)) => ring.intersects(first).then(|| format!("ring {ring:?} meets {first:?}")),
                        other => Some(format!("no ring or no line: {other:?} under {row:?}")),
                    };
                    out.drop_without_applying_deltas();
                }
                failed.extend(wrong.map(|wrong| format!("{place} {d:?}: {wrong}")));
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }

    #[test]
    fn an_unknown_item_that_has_left_is_not_said_to_be_left_alone() {
        for lang in [Lang::En, Lang::PtBr] {
            for (left, line) in [(true, Msg::ItemLineUnknownLeft), (false, Msg::ItemLineUnknown)] {
                let entry = Entry { rule_id: "demo".into(), path: "demo".into(), bytes: None, expected: None, says: Says::Rule, left, is_dir: None, outcome: 0, deletes: false, waits: false };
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
            let entry = Entry { rule_id: "pip-cache".into(), path: "demo".into(), bytes: Some(1 << 30), expected: None, says: Says::Rule, left: false, is_dir: None, outcome: 0, deletes: false, waits: false };
            list.prepare(Lang::En, 0, &Arc::new(()), || vec![entry]);
            let mut levels = Vec::new();
            for _ in 0..2 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0))), ..Default::default() };
                let out = ctx.run_ui(input, |ui| list.draw(ui, 0..1, Draw { d, seen: None, enter: None, whole: false }));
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
        offset: Option<f32>,
        time: f64,
    }

    fn entry(n: usize) -> Entry {
        let path = format!(r"C:\Users\demo\item-{n:02}");
        // An outcome of its own, so that each is a row of its own.
        let outcome = n as u8;
        Entry { rule_id: "pip-cache".into(), path, bytes: Some(1), expected: Some(1), says: Says::Rule, left: false, is_dir: Some(true), outcome, deletes: false, waits: false }
    }

    impl Shown {
        fn new(n: usize) -> Shown {
            let ctx = egui::Context::default();
            super::super::kit::install(&ctx);
            ctx.enable_accesskit();
            let mut list = List::default();
            list.prepare(Lang::En, 0, &Arc::new(()), || (0..n).map(entry).collect());
            let mut shown = Shown { ctx, list, offset: None, time: 0.0 };
            shown.frame(Vec::new());
            shown
        }

        /// Draws one frame: its shapes and what assistive technology is told.
        fn frame(&mut self, events: Vec<egui::Event>) -> (Vec<egui::epaint::ClippedShape>, Option<egui::accesskit::TreeUpdate>) {
            self.time += 0.1;
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0));
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(self.time), events, ..Default::default() };
            let (list, offset) = (&mut self.list, self.offset.take());
            let out = self.ctx.run_ui(input, |ui| {
                let mut area = egui::ScrollArea::vertical();
                if let Some(offset) = offset {
                    area = area.vertical_scroll_offset(offset);
                }
                area.show(ui, |ui| {
                    let n = list.items.len();
                    list.draw(ui, 0..n, Draw { d: Density::Regular, seen: None, enter: None, whole: false });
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

    /// What each row of a moving list is painted with, over all its name's lines.
    fn painted_names(d: Density, paths: &[String]) -> Vec<String> {
        let ctx = egui::Context::default();
        super::super::kit::install(&ctx);
        let mut list = List::default();
        list.prepare(Lang::En, 0, &Arc::new(()), || {
            paths.iter().enumerate().map(|(n, path)| Entry { rule_id: "temp-old".into(), path: path.clone(), ..entry(n) }).collect()
        });
        let mut names = Vec::new();
        for _ in 0..2 {
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 4000.0));
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let out = ctx.run_ui(input, |ui| list.draw(ui, 0..paths.len(), Draw { d, seen: None, enter: None, whole: false }));
            let name = Lang::En.t(Msg::ItemNameTemp);
            names = Vec::new();
            // Row by row: a name, and in a small window the end under it, before the line.
            let mut row: Option<String> = None;
            for shape in &out.shapes {
                let egui::Shape::Text(t) = &shape.shape else { continue };
                let text = &t.galley.job.text;
                assert!(!t.galley.elided && !text.contains('\u{2026}'), "{d:?}: {text}");
                if text.starts_with(name) {
                    row = Some(text.clone());
                } else if text.starts_with(Lang::En.t(Msg::ItemLineTempMove)) {
                    names.extend(row.take());
                } else if let Some(row) = row.as_mut() {
                    row.push_str(text);
                }
            }
            out.drop_without_applying_deltas();
        }
        names
    }

    /// A rule that can move and has no sentence would be shown as an item of no known rule.
    #[test]
    fn every_rule_that_can_move_has_a_name_and_a_sentence_in_both_languages() {
        let rules = wdc_core::rules::RuleSet::built_in().rules;
        let moving: Vec<_> = rules.iter().filter(|r| acts_on(&r.id)).collect();
        assert!(moving.len() > 10);
        for r in moving {
            let [en, pt] = [Lang::En, Lang::PtBr].map(|lang| item_words(lang, &r.id).unwrap_or_else(|| panic!("no sentence for {}", r.id)));
            for text in [&en.0, &en.1, &pt.0, &pt.1] {
                assert!(!text.trim().is_empty() && !text.contains('{'), "{}: {text:?}", r.id);
            }
            assert_ne!(en.1, pt.1, "{}: one sentence for both languages", r.id);
        }
    }

    #[test]
    fn no_two_items_are_painted_with_the_same_name() {
        let long = "a-very-long-folder-name-".repeat(6);
        let paths: Vec<String> = [
            format!(r"C:\t\one-{long}"),
            format!(r"C:\t\two-{long}"),
            format!(r"C:\t\{long}-one"),
            format!(r"C:\t\{long}-two"),
            format!(r"C:\one\{long}\same"),
            format!(r"C:\two\{long}\same"),
            format!(r"C:\t\{long}Case"),
            format!(r"C:\t\{long}case"),
            format!("C:\\t\\{long}\u{202e}x"),
            format!("C:\\t\\{long}\u{202d}x"),
        ]
        .into();
        for d in [Density::Regular, Density::Compact, Density::Tiny] {
            let names = painted_names(d, &paths);
            assert_eq!(names.len(), paths.len(), "{d:?}: {names:#?}");
            let distinct: std::collections::HashSet<&String> = names.iter().collect();
            assert_eq!(distinct.len(), paths.len(), "{d:?}: {names:#?}");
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
        let mut shown = Shown::new(1);
        shown.list.open[0] = true;
        assert_eq!(shown.painted(r"C:\Users\demo\item-00"), 1);
    }

    #[test]
    fn what_deleting_frees_is_said_where_it_is_not_the_size() {
        for (expected, said) in [(1, true), (2, false)] {
            let items = build(Lang::En, vec![Entry { bytes: Some(2), expected: Some(expected), ..entry(0) }]);
            let frees = Lang::En.fmt(Msg::ItemFreesUpTo, &[("bytes", &fmt::bytes(Lang::En, expected))]);
            let found = items[0].open.iter().any(|p| matches!(p, Part::Words(_, t) if *t == frees));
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
            list.draw(ui, 0..1, Draw { d: Density::Compact, seen: None, enter: None, whole: true });
            kept = super::super::decide::kept(ui);
        });
        out.drop_without_applying_deltas();
        // Under the hairline and the row's padding.
        assert_eq!(kept, [(top + 1.0 + 7.0, top + 1.0 + 7.0 + 38.0)]);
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
