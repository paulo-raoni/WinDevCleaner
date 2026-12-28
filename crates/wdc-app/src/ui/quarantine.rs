//! "Quarantine": what is held, or the confirmation of a deletion.

use std::cmp::Reverse;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, pos2, text::LayoutJob, text::TextWrapping, vec2, Color32, Rect, Sense, Stroke, StrokeKind, WidgetInfo};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::{early_purge_allowed, Entry, RestoreRefusal, PURGE_AFTER_SECS};
use wdc_core::rules::RuleSet;
use wdc_core::scan::ScanReport;

use super::approval::{RING, RING_FROM};
use super::decide::{self, Answer, Bar, Note, Out, Scroll, Tone};
use super::kit::disk::Ring;
use super::kit::widgets::{column, focus_ring, Button, Kind};
use super::kit::{self, text::TitleOptions, Density, Icon, Palette, Text};
use super::notice;
use super::plan::{sentence, title, Rows};
use super::shared::{orange, rule_of, uncovered};
use crate::core::act::{sum, Act};
use crate::core::notice::shown_path;
use crate::core::quarantine::{deletable, waits_unseen, Change, ConfirmCard, Listing, Place};
use crate::core::{AppCore, Loaded, Snapshot, View};

/// Where less than this is left under the head, the whole screen scrolls, not the list alone.
const LEAST_LIST: f32 = 80.0;
/// From this many items held, the list is grouped by rule.
const GROUP_FROM: usize = 9;

#[derive(Default)]
pub(super) struct Screen {
    scroll: Scroll,
    /// When the change under way was first drawn.
    changing: Option<f64>,
    /// The height the head of the held list was last drawn with.
    head: f32,
    /// The ring's parts, and what they were worked out from.
    around: Option<Around>,
    /// The result the whole screen was last scrolled to its top for.
    topped: Option<Change>,
    was_busy: bool,
    /// The area of the list alone, and the width its scroll bar took, when it was last drawn.
    #[cfg(test)]
    held: Option<(Rect, f32)>,
    /// Where the list stood when it was last drawn.
    #[cfg(test)]
    place: Place,
    /// What the confirmation last reported of its rows.
    #[cfg(test)]
    reported: Rows,
}

struct Around {
    scan: Arc<ScanReport>,
    items: Arc<Vec<Entry>>,
    parts: Vec<u64>,
}

/// What the screen shows of the shared state.
struct Held {
    listing: Listing,
    busy: bool,
    asking: bool,
    /// What the person left open or closed.
    open: BTreeMap<String, bool>,
    loaded: Option<Loaded>,
}

// ---------------------------------------------------------------- the model

/// The name of a row: what its rule is called.
pub(super) fn short_name(e: &Entry, lang: Lang) -> String {
    let title = rule_of(&e.rule_id).map(|r| r.title(lang).to_string()).unwrap_or_else(|| e.rule_id.clone());
    shown_path(&title)
}

fn age(e: &Entry, now: u64) -> u64 {
    now.saturating_sub(e.moved_at)
}

/// Whole days since it was moved here.
pub(super) fn days_here(e: &Entry, now: u64) -> u64 {
    age(e, now) / 86_400
}

/// The days that are left of the 7, counted as the engine counts them.
pub(super) fn days_left(e: &Entry, now: u64) -> u64 {
    PURGE_AFTER_SECS.saturating_sub(age(e, now)).div_ceil(86_400)
}

/// What may be deleted now, or what still waits.
pub(super) struct Section<'a> {
    pub now: bool,
    pub bytes: u64,
    /// Every item of the section, the largest first.
    pub items: Vec<&'a Entry>,
    pub rows: Vec<Row<'a>>,
}

pub(super) enum Row<'a> {
    Item(&'a Entry),
    Group(Group<'a>),
}

pub(super) struct Group<'a> {
    pub rule: &'a str,
    pub title: String,
    pub bytes: u64,
    pub items: Vec<&'a Entry>,
}

/// The section of what may be deleted now, then the one of what waits.
pub(super) fn arrange(held: &[Entry], lang: Lang, now: u64) -> [Section<'_>; 2] {
    let grouped = held.len() >= GROUP_FROM;
    [true, false].map(|may| {
        let mut items: Vec<&Entry> = held.iter().filter(|e| deletable(e, true, now) == may).collect();
        // Stable: equal sizes keep the index's order.
        items.sort_by_key(|e| Reverse(e.bytes_on_disk));
        let bytes = sum(items.iter().map(|e| e.bytes_on_disk));
        let rows = if grouped { grouped_rows(&items, lang) } else { items.iter().map(|&e| Row::Item(e)).collect() };
        Section { now: may, bytes, items, rows }
    })
}

/// One group for each rule, the largest first; a group of one is a plain item.
fn grouped_rows<'a>(items: &[&'a Entry], lang: Lang) -> Vec<Row<'a>> {
    let mut groups: Vec<Group<'a>> = Vec::new();
    for &e in items {
        match groups.iter_mut().find(|g| g.rule == e.rule_id) {
            Some(g) => g.items.push(e),
            None => groups.push(Group { rule: &e.rule_id, title: short_name(e, lang), bytes: 0, items: vec![e] }),
        }
    }
    for g in &mut groups {
        g.bytes = sum(g.items.iter().map(|e| e.bytes_on_disk));
    }
    groups.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.title.cmp(&b.title)));
    groups.into_iter().map(|g| if g.items.len() == 1 { Row::Item(g.items[0]) } else { Row::Group(g) }).collect()
}

/// What each of these rows, shown together, is called by its path: the last part, with as many
/// folders before it as it takes to differ from the others.
pub(super) fn path_names(items: &[&Entry]) -> Vec<String> {
    let parts: Vec<Vec<&str>> = items.iter().map(|e| e.original.split(['\\', '/']).filter(|p| !p.is_empty()).collect()).collect();
    let last = |i: usize, k: usize| parts[i][parts[i].len().saturating_sub(k)..].join("\\");
    // How many different paths have each ending; a path held twice counts once.
    let mut paths = HashSet::new();
    let mut endings: HashMap<String, usize> = HashMap::new();
    for (i, e) in items.iter().enumerate() {
        if paths.insert(e.original.to_ascii_lowercase()) {
            for k in 1..=parts[i].len() {
                *endings.entry(last(i, k).to_lowercase()).or_default() += 1;
            }
        }
    }
    (0..items.len())
        .map(|i| {
            let mut k = 1;
            while k < parts[i].len() && endings[&last(i, k).to_lowercase()] > 1 {
                k += 1;
            }
            shown_path(&last(i, k))
        })
        .collect()
}

/// The key of an item in [`crate::core::quarantine::State::open`]: an id may be held twice.
fn item_key(e: &Entry) -> String {
    format!("item\n{}\n{}", e.id, e.stored)
}

fn group_key(now: bool, rule: &str) -> String {
    format!("group\n{now}\n{rule}")
}

/// Whether this kind of item waits the 7 days even when its list was seen.
fn waits_always(e: &Entry) -> bool {
    static RULES: OnceLock<RuleSet> = OnceLock::new();
    let rules = RULES.get_or_init(RuleSet::built_in);
    early_purge_allowed(&Entry { explained: true, ..e.clone() }, rules).is_err()
}

fn days_here_text(lang: Lang, days: u64) -> String {
    match days {
        0 => lang.t(Msg::AppDaysHereToday).to_string(),
        1 => lang.t(Msg::AppDaysHereOne).to_string(),
        n => lang.fmt(Msg::AppDaysHere, &[("n", &n.to_string())]),
    }
}

fn days_left_text(lang: Lang, days: u64) -> String {
    match days {
        1 => lang.t(Msg::AppDaysLeftOne).to_string(),
        n => lang.fmt(Msg::AppDaysLeft, &[("n", &n.to_string())]),
    }
}

fn items_text(lang: Lang, n: usize) -> String {
    match n {
        1 => lang.t(Msg::AppCardItemOne).to_string(),
        n => lang.fmt(Msg::AppCardItems, &[("n", &n.to_string())]),
    }
}

// ---------------------------------------------------------------- the screen

impl Screen {
    /// Each of its states has a title of its own.
    pub(in crate::ui) const OWNS_TITLE: bool = true;

    #[cfg(test)]
    pub(super) fn bars(&self) -> (f32, f32) {
        self.scroll.bars()
    }

    #[cfg(test)]
    pub(super) fn list_height(&self) -> f32 {
        self.scroll.height()
    }

    #[cfg(test)]
    pub(super) fn list_visible(&self) -> Rect {
        self.scroll.visible()
    }

    /// "Quarantine": the open confirmation alone when one waits, else what is held. `area` is the
    /// central area, which may be wider than the window.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, area: Rect) {
        let (held, confirm) = {
            let s = core.shared.lock().unwrap();
            let q = &s.quarantine;
            let held = Held { listing: q.listing(), busy: q.busy, asking: q.asking, open: q.open.clone(), loaded: s.space.loaded.clone() };
            (held, q.confirm.as_ref().map(|c| c.card()))
        };
        // A figure that counts the seconds is the sign of a change under way: nothing spins.
        let now = ui.input(|i| i.time);
        self.changing = (held.busy && !held.asking).then(|| self.changing.unwrap_or(now));
        let changing = self.changing.map(|since| (now - since) as u64);
        if let Some(confirm) = confirm {
            self.confirmation(ui, lang, core, confirm, area);
            return;
        }
        let area = Rect::from_min_max(pos2(area.left(), ui.cursor().top()), area.max);
        self.list(ui, lang, core, held, changing, area);
    }

    /// The ring of what is held, with its caption. Without a scan it has the items alone, and
    /// with nothing held and no scan there is none.
    fn ring(&mut self, lang: Lang, held: &Held) -> Option<(Ring, &'static str)> {
        let items = &held.listing.items;
        let parts = match &held.loaded {
            Some(loaded) => {
                let same = |a: &Around| Arc::ptr_eq(&a.scan, &loaded.report) && Arc::ptr_eq(&a.items, items);
                if !self.around.as_ref().is_some_and(same) {
                    // Once for a scan and a list.
                    let parts = Snapshot::of_scan(loaded, items).map(|s| s.parts).unwrap_or_default();
                    self.around = Some(Around { scan: loaded.report.clone(), items: items.clone(), parts });
                }
                self.around.as_ref().map(|a| a.parts.clone()).unwrap_or_default()
            }
            None => Vec::new(),
        };
        if items.is_empty() && parts.is_empty() {
            return None;
        }
        let total = sum(items.iter().map(|e| e.bytes_on_disk));
        let caption = lang.t(if items.is_empty() { Msg::AppHeldRingEmpty } else { Msg::AppHeldRingCaption });
        let (centre, under) = (fmt::bytes(lang, total), lang.t(Msg::AppHeldRingUnder).to_string());
        let name = format!("{centre} {under}. {caption}");
        // What is held is the subject, and nothing of it is leaving.
        Some((Ring { parts, held: total, lit: true, centre, under, name, ..Default::default() }, caption))
    }

    fn list(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, held: Held, changing: Option<u64>, area: Rect) {
        let window = ui.ctx().viewport_rect().size();
        let d = Density::of(window.x, window.y);
        let items = held.listing.items.clone();
        let sections = arrange(&items, lang, wdc_core::time::now_unix_ms() / 1000);
        let clip = ui.clip_rect().intersect(area.expand(4.0));
        let mut right = area;
        if d == Density::Regular && area.width() >= RING_FROM.x && area.height() >= RING_FROM.y {
            if let Some((ring, caption)) = self.ring(lang, &held) {
                let stage = Rect::from_min_size(area.min, vec2(RING, area.height()));
                right.min.x = stage.right() + 28.0;
                captioned(ui, &ring, caption, stage);
            }
        }
        let hello_line = held.listing.hello == Some(false) && !items.is_empty();
        let may = sections[0].items.len();
        let going = held.asking || changing.is_some();
        let foot = d == Density::Regular && (may > 0 || going);
        let foot_height = if foot { Button::base_height(d) + 8.0 } else { 0.0 };
        let mut place = Place::default();
        ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
            ui.set_clip_rect(clip);
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            if d != Density::Regular {
                // In a small window a line is drawn in its own colour, or not at all.
                ui.spacing_mut().scroll.fade.strength = 0.0;
            }
            let bottom = right.bottom() - foot_height;
            let room = bottom - ui.cursor().top();
            let click_height = if hello_line {
                let width = right.width() - ICON_ROOM;
                decide::height_of(ui, lang.t(Msg::AppClickRestores), Text::Small.font(d), width).max(16.0) + 4.0
            } else {
                0.0
            };
            let fits = |head: f32| room - head - click_height >= LEAST_LIST;
            let alone = !items.is_empty() && fits(self.head);
            // Above everything that scrolls: it is on screen whenever a Restore button is.
            if hello_line && !alone {
                click_line(ui, lang, d);
            }
            let changed = self.topped != held.listing.last_change || (self.was_busy && !held.busy);
            let mut drawn_head = 0.0;
            let mut top = |ui: &mut egui::Ui| {
                let from = ui.cursor().top();
                head(ui, lang, core, d, &held, &sections, changing);
                let mut height = 0.0;
                if hello_line && alone {
                    let before = ui.cursor().top();
                    click_line(ui, lang, d);
                    height = ui.cursor().top() - before;
                }
                if d != Density::Tiny {
                    result_card(ui, lang, d, &held);
                }
                drawn_head = ui.cursor().top() - from - height;
            };
            let mut below = |ui: &mut egui::Ui| {
                place.top = ui.cursor().top();
                place.buttons = entries(ui, lang, core, d, &held, &sections);
                ui.add_space(4.0);
            };
            let low = Rect::from_min_max(ui.cursor().min, pos2(right.right(), bottom.max(ui.cursor().top())));
            let shown = ui
                .scope_builder(egui::UiBuilder::new().max_rect(low), |ui| {
                    let salt = if alone { "held-list" } else { "held-all" };
                    let mut scroll = egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]);
                    // A refusal is never out of sight.
                    if !alone && changed {
                        scroll = scroll.vertical_scroll_offset(0.0);
                    }
                    if alone {
                        top(ui);
                        super::kit::scroll(ui, scroll.min_scrolled_height(ui.available_height()), below)
                    } else {
                        super::kit::scroll(ui, scroll.min_scrolled_height(ui.available_height()), |ui| {
                            top(ui);
                            below(ui);
                        })
                    }
                })
                .inner;
            if !alone {
                self.topped = held.listing.last_change.clone();
            }
            place.left = shown.inner_rect.left();
            place.width = shown.inner_rect.width();
            place.offset = shown.state.unclamped_offset().y;
            #[cfg(test)]
            {
                self.held = alone.then(|| (shown.inner_rect, right.width() - shown.inner_rect.width()));
                self.place = place;
            }
            // The head was not what was expected: the next frame may lay the screen out anew.
            if !items.is_empty() && alone != fits(drawn_head) {
                ui.ctx().request_repaint_after(Duration::from_millis(1));
            }
            self.head = drawn_head;
            if foot {
                let at = Rect::from_min_max(pos2(right.left(), right.bottom() - Button::base_height(d)), right.max);
                ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
                    ui.horizontal(|ui| {
                        delete_button(ui, lang, core, d, &held, may);
                        goes_on(ui, lang, d, &held, changing);
                    });
                });
            }
        });
        self.was_busy = held.busy;
        if Out::reached_the_person(ui) {
            core.list_drawn(held.listing, place);
        }
    }

    fn confirmation(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, c: ConfirmCard, area: Rect) {
        let count = c.items.len();
        let bytes = sum(c.items.iter().map(|e| e.bytes_on_disk));
        let window = ui.ctx().viewport_rect().size();
        let density = Density::of(window.x, window.y);
        let approves = if c.hello {
            lang.fmt(Msg::AppHelloWillShow, &[("act", &Act::DeleteHeld { items: count, bytes }.text(lang))])
        } else {
            lang.t(Msg::AppClickDeletes).to_string()
        };
        // In the smallest windows what Windows Hello will show is read at the end of the list;
        // that the click itself approves stays in the bar.
        let at_the_end = c.hello && density == Density::Tiny;
        let unseen = c.unseen;
        let numbers = [("n", unseen.to_string()), ("m", c.total.to_string())];
        let numbers: Vec<(&str, &str)> = numbers.iter().map(|(k, v)| (*k, v.as_str())).collect();
        // The only item, the last one of several not yet shown, or several.
        let (msg, short) = match (c.total, unseen) {
            (1, _) => (Msg::AppUnseenDeleteForGoodOne, Msg::AppUnseenPurgeShortOne),
            (_, 1) => (Msg::AppUnseenDeleteForGoodLast, Msg::AppUnseenPurgeShortLast),
            _ => (Msg::AppUnseenPurge, Msg::AppUnseenPurgeShort),
        };
        let sign = (unseen > 0).then(|| lang.fmt(msg, &numbers));
        let sign_short = (unseen > 0 && density != Density::Regular).then(|| lang.fmt(short, &numbers));
        let notes = if at_the_end {
            Vec::new()
        } else {
            vec![Note { name: None, text: approves.clone(), icon: Some(if c.hello { Icon::Face } else { Icon::Info }), tone: Tone::Plain }]
        };
        let bar = Bar {
            density,
            large: false,
            sign_name: sign.clone().filter(|_| sign_short.is_some()),
            sign,
            sign_short,
            stand_in: Vec::new(),
            fixed: None,
            notes,
            yes: Answer { text: lang.t(Msg::AppDeleteForGood).into(), short: None, enabled: unseen == 0, kind: Kind::Danger, icon: Icon::Trash },
            no: Answer { text: lang.t(Msg::AppCancel).into(), short: None, enabled: true, kind: Kind::Neutral, icon: Icon::Close },
            wait: core.confirm_wait(c.id),
        };
        let area = Rect::from_min_max(pos2(area.left(), ui.cursor().top()), area.max);
        let mut rows: Rows = Vec::new();
        // In the smallest windows the notices scroll with the list.
        let header = notice::in_the_list(ui.ctx()).then(|| {
            let draw = Box::new(|ui: &mut egui::Ui| notice::listed(ui, lang, core));
            // As high as no window is: it always scrolls.
            decide::Header { height: f32::INFINITY, least: 80.0, draw }
        });
        let out = decide::screen(ui, ("confirm", c.id), area, &mut self.scroll, bar, header, |ui| {
            let p = Palette::of(ui);
            let one = count == 1;
            let msg = if one { Msg::AppConfirmDeleteOne } else { Msg::AppConfirmDelete };
            let whole = lang.fmt(msg, &[("n", &count.to_string()), ("size", &fmt::bytes(lang, bytes))]);
            let tiny = density == Density::Tiny;
            let title = if tiny {
                let short = if one { Msg::AppConfirmDeleteShortOne } else { Msg::AppConfirmDeleteShort };
                lang.fmt(short, &[("n", &count.to_string())])
            } else {
                whole.clone()
            };
            // The page's one heading, in every size: the screen owns its title.
            let options = TitleOptions { colour: Some(p.red), spoken: Some(&whole), ..Default::default() };
            kit::text::title(ui, density, &title, options);
            if tiny {
                ui.add(egui::Label::new(Text::Strong.rich(density, lang.t(Msg::AppHeldNoUndo)).color(p.red)).wrap());
            }
            ui.add_space(4.0);
            let sizes: Vec<_> = c
                .items
                .iter()
                .map(|e| ui.painter().layout_no_wrap(fmt::bytes(lang, e.bytes_on_disk), Text::Strong.font(density), p.text))
                .collect();
            let size_width = sizes.iter().map(|g| g.size().x).fold(0.0, f32::max);
            // The name and the path of one item stand closer than two items do.
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, (e, size)) in c.items.iter().zip(sizes).enumerate() {
                if i > 0 {
                    // In a regular window the line stands 4 points off what is above and below it.
                    let more = if density == Density::Regular { 4.0 - ui.spacing().item_spacing.y } else { 0.0 };
                    ui.add_space(more);
                    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, p.border));
                    ui.add_space(more);
                }
                let name = short_name(e, lang);
                // Never past what shows: a row beyond the list's edge would never count as seen.
                let width = ui.available_width().min(ui.clip_rect().right() - ui.cursor().left());
                let called = ui.painter().layout(name.clone(), Text::Strong.font(density), p.text, (width - size_width - 12.0).max(1.0));
                let height = called.size().y.max(size.size().y);
                let (rect, what) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                let said = format!("{}  \u{b7}  {name}", size.text());
                what.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
                ui.painter().galley(rect.min, called, p.text);
                ui.painter().galley(pos2(rect.right() - size.size().x, rect.top()), size, p.text);
                let path = ui.add(egui::Label::new(Text::Mono.rich(density, shown_path(&e.original)).color(p.text_2)).wrap());
                rows.extend([(i, 0, path.rect), (i, 1, rect)]);
            }
            if at_the_end {
                ui.add_space(4.0);
                ui.add(egui::Label::new(Text::Small.rich(density, approves.as_str()).color(p.text_2)).wrap());
            }
            notice::said_whole(ui, lang, core);
        });
        #[cfg(test)]
        {
            self.reported = rows.clone();
        }
        if out.yes {
            core.confirm_delete(c.id);
        }
        if out.no {
            core.cancel_delete(c.id);
        }
        if Out::reached_the_person(ui) {
            core.confirm_drawn(c.id);
            // Nothing under an open menu or a tooltip counts as shown.
            if uncovered(ui.ctx(), out.visible) && core.confirm_rows_shown(c.id, lang, &rows, out.visible) {
                // The bar is laid out before the list: one more frame for the new count.
                ui.ctx().request_repaint_after(Duration::from_millis(1));
            }
        }
    }
}

// ---------------------------------------------------------------- the head

/// The ring with its caption under it, the two in the middle of `stage`.
fn captioned(ui: &mut egui::Ui, data: &Ring, caption: &str, stage: Rect) {
    let p = Palette::of(ui);
    let side = (stage.width() - 16.0).min(stage.height() - 100.0);
    let room = stage.width() - 32.0;
    let text = decide::height_of(ui, caption, Text::Body.font(Density::Regular), room);
    let top = stage.top() + ((stage.height() - side - 16.0 - text) / 2.0).max(0.0);
    let at = Rect::from_min_size(pos2(stage.center().x - side / 2.0, top), vec2(side, side));
    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| kit::disk::ring(ui, side, data, 1.0));
    let below = Rect::from_min_size(pos2(stage.left() + 16.0, at.bottom() + 16.0), vec2(room, text));
    ui.scope_builder(egui::UiBuilder::new().max_rect(below), |ui| {
        ui.vertical_centered(|ui| ui.add(egui::Label::new(Text::Body.rich(Density::Regular, caption).color(p.text_2)).wrap()));
    });
}

const ICON_ROOM: f32 = 24.0;

/// That the click on Restore is the proof.
fn click_line(ui: &mut egui::Ui, lang: Lang, d: Density) {
    let p = Palette::of(ui);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (slot, _) = ui.allocate_exact_size(vec2(ICON_ROOM, 16.0), Sense::hover());
        Icon::Info.paint(ui.painter(), pos2(slot.left() + 8.0, slot.center().y), 14.0, p.text_2);
        ui.add(egui::Label::new(Text::Small.rich(d, lang.t(Msg::AppClickRestores)).color(p.text_2)).wrap());
    });
}

/// The title and the sentence; in a small window, with the delete button by the sentence.
fn head(
    ui: &mut egui::Ui,
    lang: Lang,
    core: &Arc<AppCore>,
    d: Density,
    held: &Held,
    sections: &[Section<'_>; 2],
    changing: Option<u64>,
) {
    let items = &held.listing.items;
    if items.is_empty() {
        title(ui, d, lang.t(Msg::AppHeldEmpty));
        sentence(ui, d, lang.t(Msg::AppHeldEmptyLead));
    } else {
        let bytes = sum(items.iter().map(|e| e.bytes_on_disk));
        title(ui, d, &lang.fmt(Msg::AppHeldTitle, &[("size", &fmt::bytes(lang, bytes))]));
    }
    // In the smallest window the result comes right under the title: below the delete button
    // it would be out of sight.
    if d == Density::Tiny {
        result_card(ui, lang, d, held);
    }
    if items.is_empty() {
        return;
    }
    let grouped = sections.iter().any(|s| s.rows.iter().any(|r| matches!(r, Row::Group(_))));
    let lead = if grouped {
        lang.fmt(Msg::AppHeldLeadGrouped, &[("n", &items.len().to_string())])
    } else {
        lang.t(Msg::AppHeldLead).to_string()
    };
    let may = sections[0].items.len();
    if d == Density::Regular || (may == 0 && !held.asking && changing.is_none()) {
        if d != Density::Tiny {
            sentence(ui, d, &lead);
        }
    } else {
        let wide = |ui: &egui::Ui, text: &str, font: Text| ui.painter().layout_no_wrap(text.to_string(), font.font(d), Color32::PLACEHOLDER).size().x;
        let label = delete_label(lang, may);
        let button = if may > 0 { Button::new(Kind::Outlined, Icon::Trash, &label, d).measure(ui, f32::INFINITY).x } else { 0.0 };
        let on = going_text(lang, held, changing).map_or(0.0, |t| wide(ui, &t, Text::Strong) + 8.0);
        let beside = d != Density::Tiny && wide(ui, &lead, Text::Body) + 12.0 + button + on <= ui.available_width();
        if beside {
            ui.horizontal(|ui| {
                sentence(ui, d, &lead);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    delete_button(ui, lang, core, d, held, may);
                    goes_on(ui, lang, d, held, changing);
                });
            });
        } else {
            if d != Density::Tiny {
                sentence(ui, d, &lead);
            }
            ui.horizontal_wrapped(|ui| {
                delete_button(ui, lang, core, d, held, may);
                goes_on(ui, lang, d, held, changing);
            });
        }
    }
    ui.add_space(d.pick(8.0, 4.0, 2.0));
}

fn delete_label(lang: Lang, may: usize) -> String {
    match may {
        1 => lang.t(Msg::AppDeleteReadyOne).to_string(),
        n => lang.fmt(Msg::AppDeleteReady, &[("n", &n.to_string())]),
    }
}

/// The one delete button: there when something may go now.
fn delete_button(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, held: &Held, may: usize) {
    if may == 0 {
        return;
    }
    let label = delete_label(lang, may);
    let enabled = !held.busy && held.listing.hello.is_some();
    let button = ui.add_enabled(enabled, Button::new(Kind::Outlined, Icon::Trash, &label, d));
    // Reached with the keyboard, it comes into view whole.
    if button.gained_focus() {
        ui.scroll_to_rect(button.rect.expand(4.0), None);
    }
    if button.clicked() {
        core.start_delete(true);
    }
}

fn going_text(lang: Lang, held: &Held, changing: Option<u64>) -> Option<String> {
    // While Windows Hello asks, the words alone, and no redraw.
    if held.asking {
        return Some(lang.t(Msg::PresenceHelloPrompt).to_string());
    }
    changing.map(|secs| lang.fmt(Msg::AppChangingFor, &[("secs", &secs.to_string())]))
}

/// What is going on.
fn goes_on(ui: &mut egui::Ui, lang: Lang, d: Density, held: &Held, changing: Option<u64>) {
    let Some(text) = going_text(lang, held, changing) else { return };
    let p = Palette::of(ui);
    ui.add(egui::Label::new(Text::Strong.rich(d, text).color(p.text)).wrap());
    if !held.asking {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }
}

/// The result of the latest change, when there is one.
fn result_card(ui: &mut egui::Ui, lang: Lang, d: Density, held: &Held) {
    if let Some(change) = &held.listing.last_change {
        card(ui, lang, d, held, change);
    }
}

fn card(ui: &mut egui::Ui, lang: Lang, d: Density, held: &Held, change: &Change) {
    let p = Palette::of(ui);
    let good = match change {
        Change::Restored(_) => true,
        Change::Deleted { left, .. } => left.is_empty(),
        _ => false,
    };
    let (tint, icon, ink) = if good { (p.teal_card, Icon::Check, p.teal) } else { (p.amber_card, Icon::Warning, p.amber) };
    let pad = d.pick(12, 8, 6);
    let frame = egui::Frame::new().fill(tint.fill).stroke(Stroke::new(1.0, tint.edge)).corner_radius(10.0).inner_margin(egui::Margin::same(pad));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (slot, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
            icon.paint(ui.painter(), slot.center(), 16.0, ink);
            ui.vertical(|ui| {
                let bold = |ui: &mut egui::Ui, text: &str| ui.add(egui::Label::new(Text::Strong.rich(d, text).color(p.text)).wrap());
                let Change::RestoreRefused(RestoreRefusal::OriginalExists { original, stored }) = change else {
                    bold(ui, &shown_path(&change.text(lang)));
                    return;
                };
                let is_dir = held.listing.items.iter().find(|e| &e.stored == stored).map(|e| e.is_dir);
                let what = match is_dir {
                    Some(true) => Msg::AppExistsAgain,
                    Some(false) => Msg::AppExistsAgainFile,
                    None => Msg::AppExistsAgainAny,
                };
                bold(ui, lang.t(what));
                for (label, path) in [(Msg::AppExistsAgainOld, original), (Msg::AppExistsAgainHeld, stored)] {
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(Text::Small.rich(d, lang.t(label)).color(p.text_2)).wrap());
                    ui.add(egui::Label::new(Text::Mono.rich(d, shown_path(path)).color(p.text)).wrap());
                }
                ui.add_space(4.0);
                ui.add(egui::Label::new(Text::Small.rich(d, lang.t(Msg::AppExistsAgainDo)).color(p.text)).wrap());
            });
        });
    });
    ui.add_space(d.pick(8.0, 4.0, 2.0));
}

// ---------------------------------------------------------------- the list

/// The columns of the list, the same for group rows and item rows.
struct Columns {
    d: Density,
    /// The width of the Restore button, measured for the language.
    restore: f32,
    size: f32,
    /// 0 where there is no column for the state.
    state: f32,
    gap: f32,
    /// The room of the triangle that shows a row opens, and of the tile.
    triangle: f32,
    tile: f32,
}

/// Where the columns of a row are.
struct At {
    name: egui::Rangef,
    size_right: f32,
    state: egui::Rangef,
    restore_left: f32,
}

impl Columns {
    fn new(ui: &egui::Ui, lang: Lang, d: Density) -> Columns {
        let restore = restore_button(lang, d).measure(ui, f32::INFINITY).x;
        Columns {
            d,
            restore,
            size: d.pick(84.0, 72.0, 64.0),
            state: d.pick(116.0, 0.0, 0.0),
            gap: d.pick(14.0, 10.0, 6.0),
            triangle: d.pick(16.0, 18.0, 16.0),
            tile: d.pick(46.0, 0.0, 0.0),
        }
    }

    fn at(&self, row: Rect) -> At {
        let restore_left = row.right() - self.restore;
        let size_right = restore_left - self.gap;
        let size_left = size_right - self.size;
        let state_right = size_left - self.gap;
        let state_left = state_right - self.state;
        let name_left = row.left() + self.triangle + self.tile;
        let name_right = if self.state > 0.0 { state_left } else { size_left } - self.gap;
        At {
            name: egui::Rangef::new(name_left, name_right.max(name_left)),
            size_right,
            state: egui::Rangef::new(state_left, state_right),
            restore_left,
        }
    }
}

fn restore_button(lang: Lang, d: Density) -> Button<'static> {
    let text = if d == Density::Tiny { "" } else { lang.t(Msg::AppRestore) };
    Button { name: Some(lang.t(Msg::AppRestore)), ..Button::new(Kind::Quiet, Icon::Undo, text, d) }
}

/// One line of `job`, cut with an ellipsis where it is wider than `width`.
fn one_line(ui: &egui::Ui, mut job: LayoutJob, width: f32) -> Arc<egui::Galley> {
    job.wrap = TextWrapping { max_width: width.max(1.0), max_rows: 1, break_anywhere: true, ..Default::default() };
    ui.painter().layout_job(job)
}

fn plain(ui: &egui::Ui, text: &str, font: egui::FontId, colour: Color32, width: f32) -> Arc<egui::Galley> {
    one_line(ui, LayoutJob::simple_singleline(text.to_string(), font, colour), width)
}

/// What an item's row says of its state.
enum Waits {
    MayGo,
    Days(u64),
}

/// What a row says.
struct RowText<'a> {
    name: &'a str,
    /// The pieces of the second line, each in its colour.
    second: Vec<(String, Color32)>,
    size: String,
    /// In the state column.
    waits: Option<Waits>,
    /// The tile's icon colour; `None` leaves the tile's room empty, as in an open group.
    tile: Option<Color32>,
    open: bool,
}

/// Draws a row and says whether it was clicked. `button` is whether a Restore button stands at
/// its right: then the row's click target ends before it.
fn row(ui: &mut egui::Ui, lang: Lang, cols: &Columns, key: &str, text: RowText<'_>, button: bool) -> (Rect, bool) {
    let p = Palette::of(ui);
    let d = cols.d;
    let (name_font, second_font) = (Text::Heading.font(d), Text::Small.font(d));
    let line = |ui: &egui::Ui, font: &egui::FontId| ui.painter().layout_no_wrap("H".into(), font.clone(), Color32::PLACEHOLDER).size().y;
    let lines = line(ui, &name_font) + 2.0 + line(ui, &second_font);
    let height = d.pick(52.0_f32, 44.0, 36.0).max(lines + 8.0).ceil();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let at = cols.at(rect);
    let click = if button { rect.with_max_x(at.restore_left - cols.gap / 2.0) } else { rect };
    let id = egui::Id::unique(("held-row", key));
    let response = ui.interact(click, id, Sense::click());
    // Reached with the keyboard, it comes into view whole.
    if response.gained_focus() {
        ui.scroll_to_rect(rect.expand(4.0), None);
    }
    if response.hovered() {
        ui.painter().rect_filled(click, 8.0, p.card);
    }
    focus_ring(ui, &response);

    let mut triangle = response.clone();
    triangle.rect = Rect::from_center_size(pos2(rect.left() + 7.0, rect.center().y), vec2(12.0, 12.0));
    egui::collapsing_header::paint_default_icon(ui, if text.open { 1.0 } else { 0.0 }, &triangle);
    if let Some(colour) = text.tile.filter(|_| cols.tile > 0.0) {
        let tile = Rect::from_min_size(pos2(rect.left() + cols.triangle, rect.center().y - 18.0), vec2(36.0, 36.0));
        ui.painter().rect_filled(tile, 8.0, p.raised);
        Icon::Package.paint(ui.painter(), tile.center(), 18.0, colour);
    }

    // What the row says, in the order it is read.
    let mut said = vec![text.name.to_string(), text.size.clone()];
    let width = at.name.span();
    let called = plain(ui, text.name, name_font.clone(), p.text, width);
    let mut job = LayoutJob::default();
    for (piece, colour) in &text.second {
        job.append(piece, 0.0, egui::TextFormat { font_id: second_font.clone(), color: *colour, ..Default::default() });
    }
    said.push(job.text.clone());
    let top = rect.center().y - (called.size().y + 2.0 + line(ui, &second_font)) / 2.0;
    let second_top = top + called.size().y + 2.0;
    ui.painter().galley(pos2(at.name.min, top), called, p.text);
    let second = one_line(ui, job, width);
    ui.painter().galley(pos2(at.name.min, second_top), second, p.text_2);

    let size = ui.painter().layout_no_wrap(text.size, Text::Figure.font(d), p.text);
    ui.painter().galley(pos2(at.size_right - size.size().x, rect.center().y - size.size().y / 2.0), size, p.text);

    match text.waits {
        Some(Waits::MayGo) => {
            let may = plain(ui, lang.t(Msg::AppMayGo), Text::Strong.font(d), p.teal, at.state.span());
            said.push(lang.t(Msg::AppMayGo).to_string());
            ui.painter().galley(pos2(at.state.min, rect.center().y - may.size().y / 2.0), may, p.teal);
        }
        Some(Waits::Days(left)) => {
            let words = days_left_text(lang, left);
            let galley = plain(ui, &words, second_font.clone(), p.amber, at.state.span());
            said.push(words);
            let top = rect.center().y - (galley.size().y + 4.0 + 6.0) / 2.0;
            let bar = top + galley.size().y + 4.0;
            ui.painter().galley(pos2(at.state.min, top), galley, p.amber);
            steps(ui, &p, pos2(at.state.min, bar), at.state.span(), 7_u64.saturating_sub(left));
        }
        None => {}
    }

    let name = said.join(", ");
    let open = text.open;
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    ui.ctx().accesskit_node_builder(id, |n| n.set_expanded(open));
    (rect, response.clicked())
}

/// The 7 days as 7 steps, the ones that are over filled.
fn steps(ui: &egui::Ui, p: &Palette, at: egui::Pos2, width: f32, filled: u64) {
    const APART: f32 = 3.0;
    let step = (width - 6.0 * APART) / 7.0;
    for n in 0..7_u64 {
        let rect = Rect::from_min_size(pos2(at.x + n as f32 * (step + APART), at.y), vec2(step, 6.0));
        if n < filled {
            ui.painter().rect_filled(rect, 3.0, p.amber);
        } else if p.high_contrast {
            ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, p.text), StrokeKind::Inside);
        } else {
            ui.painter().rect_filled(rect, 3.0, p.track);
        }
    }
}

/// What the list is drawn with, and the record of which Restore button stands where.
struct Drawing<'a> {
    lang: Lang,
    core: &'a Arc<AppCore>,
    held: &'a Held,
    cols: Columns,
    now: u64,
    /// The top left of the list's content.
    origin: egui::Pos2,
    buttons: DefaultHasher,
    /// How often each id and stored path was drawn: an entry held twice has two buttons.
    seen: BTreeMap<String, usize>,
}

impl Drawing<'_> {
    fn is_open(&self, key: &str, start: bool) -> bool {
        self.held.open.get(key).copied().unwrap_or(start)
    }

    fn toggle(&self, ui: &egui::Ui, key: String, open: bool) {
        self.core.shared.lock().unwrap().quarantine.open.insert(key, !open);
        ui.ctx().request_repaint();
    }

    fn line(&self, ui: &mut egui::Ui) {
        let p = Palette::of(ui);
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, p.border));
    }

    /// The row of one entry. `path_name` is what it is called by its path, and `by_rule`
    /// whether its second line then starts with the short name.
    fn item(&mut self, ui: &mut egui::Ui, e: &Entry, may: bool, path_name: Option<&str>, by_rule: bool) {
        let p = Palette::of(ui);
        let (lang, d) = (self.lang, self.cols.d);
        let key = item_key(e);
        let n = self.seen.entry(key.clone()).or_default();
        let salted = format!("{key}\n{n}");
        *n += 1;
        let open = self.is_open(&key, false);
        let short = short_name(e, lang);
        let name = path_name.filter(|s| !s.is_empty()).unwrap_or(&short);
        let here = days_here_text(lang, days_here(e, self.now));
        let left = days_left(e, self.now);
        let waits = if may { Waits::MayGo } else { Waits::Days(left) };
        let mut second = Vec::new();
        if by_rule {
            second.push((format!("{short} \u{b7} "), p.text_2));
        }
        let state = || if may { (lang.t(Msg::AppMayGo).to_string(), p.teal) } else { (days_left_text(lang, left), p.amber) };
        match d {
            Density::Regular => second.push((here.clone(), p.text_2)),
            Density::Compact => second.extend([(format!("{here} \u{b7} "), p.text_2), state()]),
            Density::Tiny => second.push(state()),
        }
        let text = RowText {
            name,
            second,
            size: fmt::bytes(lang, e.bytes_on_disk),
            waits: (d == Density::Regular).then_some(waits),
            // Inside a group the group's own row has the tile.
            tile: (path_name.is_none() || by_rule).then_some(if may { p.teal } else { p.amber }),
            open,
        };
        let (rect, clicked) = row(ui, lang, &self.cols, &salted, text, true);
        if clicked {
            self.toggle(ui, key, open);
        }

        let button = restore_button(lang, d);
        let size = button.measure(ui, f32::INFINITY);
        let at = Rect::from_min_size(pos2(self.cols.at(rect).restore_left, (rect.center().y - size.y / 2.0).round()), size);
        // Salted with the entry: a press on one row's button never restores another.
        let mut child = ui.new_child(egui::UiBuilder::new().scope_id(egui::Id::unique(("held-restore", &salted))).max_rect(at));
        let enabled = !self.held.busy && self.held.listing.hello.is_some();
        let restore = child.add_enabled(enabled, Button { size: Some(size), ..button });
        ui.ctx().accesskit_node_builder(restore.id, |node| node.set_description(name));
        // Reached with the keyboard, it comes into view.
        if restore.gained_focus() {
            restore.scroll_to_me(None);
        }
        if restore.clicked() {
            self.core.start_restore(&e.id);
        }
        let from = at.min - self.origin;
        (&e.id, &e.stored, from.x.round() as i64, from.y.round() as i64).hash(&mut self.buttons);

        if open {
            self.detail(ui, e, may, rect);
        }
    }

    fn detail(&self, ui: &mut egui::Ui, e: &Entry, may: bool, row: Rect) {
        let p = Palette::of(ui);
        let (lang, d) = (self.lang, self.cols.d);
        let indent = self.cols.at(row).name.min - row.left();
        let pair = |ui: &mut egui::Ui, label: Msg, value: LayoutJob| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(indent);
                let wide = d.pick(96.0, 96.0, 72.0);
                column(ui, wide, egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.add(egui::Label::new(Text::Small.rich(d, lang.t(label)).color(p.text_3)).wrap());
                });
                ui.add_space(8.0);
                ui.vertical(|ui| ui.add(egui::Label::new(value).wrap()));
            });
        };
        let small = |text: String| LayoutJob::simple(text, Text::Small.font(d), p.text_2, f32::INFINITY);
        let mono = |text: &str| LayoutJob::simple(shown_path(text), Text::Mono.font(d), p.text_2, f32::INFINITY);
        pair(ui, Msg::AppWasIn, mono(&e.original));
        let why = match rule_of(&e.rule_id) {
            Some(rule) => super::kit::text::code(rule.evidence(lang), Text::Small.font(d), p.text_2),
            None => small(lang.fmt(Msg::AppRuleUnknown, &[("rule", &shown_path(&e.rule_id))])),
        };
        pair(ui, Msg::AppWhy, why);
        pair(ui, Msg::AppKeptAt, mono(&e.stored));
        if d == Density::Tiny {
            pair(ui, Msg::AppHereFor, small(days_here_text(lang, days_here(e, self.now))));
        }
        if !may {
            if waits_unseen(e, self.now) {
                pair(ui, Msg::AppWaitFor, small(lang.t(Msg::AppWaitsUnseen).to_string()));
            } else if waits_always(e) {
                pair(ui, Msg::AppWaitFor, small(lang.t(Msg::AppWaitsAlways).to_string()));
            }
        }
        ui.add_space(4.0);
    }

    /// The row of a group: it opens and closes, and does nothing else.
    fn group(&mut self, ui: &mut egui::Ui, group: &Group<'_>, may: bool, only: bool) {
        let p = Palette::of(ui);
        let lang = self.lang;
        let key = group_key(may, group.rule);
        let open = self.is_open(&key, only);
        let text = RowText {
            name: &group.title,
            second: vec![(items_text(lang, group.items.len()), p.text_2)],
            size: fmt::bytes(lang, group.bytes),
            waits: None,
            tile: Some(if may { p.teal } else { p.amber }),
            open,
        };
        let (_, clicked) = row(ui, lang, &self.cols, &key, text, false);
        if clicked {
            self.toggle(ui, key, open);
        }
        if open {
            let names = path_names(&group.items);
            for (e, name) in group.items.iter().zip(&names) {
                self.line(ui);
                self.item(ui, e, may, Some(name), false);
            }
        }
    }

    fn header(&self, ui: &mut egui::Ui, section: &Section<'_>) {
        let p = Palette::of(ui);
        let d = self.cols.d;
        let text = self.lang.t(if section.now { Msg::AppSectionNow } else { Msg::AppSectionWaiting });
        let total = fmt::bytes(self.lang, section.bytes);
        let sum = ui.painter().layout_no_wrap(total.clone(), Text::Figure.font(d), p.text);
        let height = d.pick(28.0_f32, 24.0, 22.0).max(sum.size().y);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let right = self.cols.at(rect).size_right;
        let dot = if section.now { p.teal } else { p.amber };
        ui.painter().circle_filled(pos2(rect.left() + 6.0, rect.center().y), 5.0, dot);
        let from = rect.left() + 18.0;
        let called = plain(ui, text, Text::Heading.font(d), p.text, right - sum.size().x - 8.0 - from);
        let level = rect.center().y - called.size().y / 2.0;
        ui.painter().galley(pos2(from, level), called, p.text);
        ui.painter().galley(pos2(right - sum.size().x, rect.center().y - sum.size().y / 2.0), sum, p.text);
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{text}, {total}")));
    }
}

/// What the latest deletion left, then the two sections. Returns the hash of where the Restore
/// buttons stand.
fn entries(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, held: &Held, sections: &[Section<'_>; 2]) -> u64 {
    let origin = ui.cursor().min;
    for line in held.listing.last_change.iter().flat_map(|c| c.details(lang)) {
        ui.add(egui::Label::new(Text::Small.rich(d, shown_path(&line)).color(orange(ui))).wrap());
    }
    if held.listing.items.is_empty() {
        ui.add_space(8.0);
        if ui.add(Button::new(Kind::Primary, Icon::List, lang.t(Msg::AppHeldEmptyGo), d)).clicked() {
            core.set_view(View::Plan);
        }
        return 0;
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    let now = wdc_core::time::now_unix_ms() / 1000;
    let cols = Columns::new(ui, lang, d);
    let mut drawing = Drawing { lang, core, held, cols, now, origin, buttons: DefaultHasher::new(), seen: BTreeMap::new() };
    // The only group of the screen starts open.
    let groups = sections.iter().flat_map(|s| &s.rows).filter(|r| matches!(r, Row::Group(_))).count();
    // Plain rows of the same name are told apart by their paths.
    let plain_rows: Vec<&Entry> = sections.iter().flat_map(|s| &s.rows).filter_map(|r| match r {
        Row::Item(e) => Some(*e),
        Row::Group(_) => None,
    })
    .collect();
    let shorts: Vec<String> = plain_rows.iter().map(|e| short_name(e, lang)).collect();
    let mut times: HashMap<&str, usize> = HashMap::new();
    for s in &shorts {
        *times.entry(s).or_default() += 1;
    }
    let alike: Vec<&Entry> = plain_rows.iter().zip(&shorts).filter(|(_, s)| times[s.as_str()] > 1).map(|(e, _)| *e).collect();
    let alike_names = path_names(&alike);
    let mut first = true;
    for section in sections.iter().filter(|s| !s.items.is_empty()) {
        if !first {
            ui.add_space(16.0);
        }
        first = false;
        drawing.header(ui, section);
        let unseen = if section.now { 0 } else { section.items.iter().filter(|e| waits_unseen(e, now)).count() };
        if unseen > 0 {
            let text = match unseen {
                1 => lang.t(Msg::AppWaitsUnseen).to_string(),
                n => lang.fmt(Msg::AppWaitsUnseenSome, &[("n", &n.to_string())]),
            };
            ui.add(egui::Label::new(Text::Small.rich(d, text).color(Palette::of(ui).text_2)).wrap());
        }
        for (i, r) in section.rows.iter().enumerate() {
            if i > 0 {
                drawing.line(ui);
            }
            match r {
                Row::Item(e) => {
                    let name = alike.iter().position(|a| std::ptr::eq(*a, *e)).map(|at| alike_names[at].as_str());
                    drawing.item(ui, e, section.now, name, name.is_some());
                }
                Row::Group(g) => drawing.group(ui, g, section.now, groups == 1),
            }
        }
    }
    drawing.buttons.finish()
}

#[cfg(test)]
#[path = "quarantine_tests.rs"]
mod tests;
