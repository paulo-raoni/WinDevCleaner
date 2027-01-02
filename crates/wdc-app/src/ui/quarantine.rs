//! "Quarantine": what is held, or the confirmation of a deletion.

use std::cmp::Reverse;
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, pos2, text::LayoutJob, vec2, Rect, Sense, WidgetInfo};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::{early_purge_allowed, Entry, RestoreRefusal, PURGE_AFTER_SECS};
use wdc_core::rules::RuleSet;
use wdc_core::scan::ScanReport;

use super::approval::{self, RING, RING_FROM};
use super::ask;
use super::decide::{self, keep_focus, keep_whole, Answer, Bar, Note, Out, Scroll, Tone};
use super::item::{self, Head, Measures};
use super::kit::disk::{self, Ring, Scene, Slice};
use super::kit::widgets::{above_opened, column, Button, Kind};
use super::kit::{self, motion, Density, Icon, Palette, Text};
use super::list::{ends, icon_of, one_of_many, several, toggled};
use super::notice;
use super::plan::{self, Rows};
use super::shared::{item_words, orange, rule_of, second_click, uncovered};
use crate::core::act::{sum, Act};
use crate::core::group::{self, Grouped};
use crate::core::notice::shown_path;
use crate::core::quarantine::{deletable, waits_unseen, Change, ConfirmCard, Listing, Place};
use crate::core::{AppCore, Loaded, Snapshot, View};

#[derive(Default)]
pub(super) struct Screen {
    scroll: Scroll,
    /// The keyboard's place in the held list, and in the empty page.
    over_held: Scroll,
    over_empty: Scroll,
    /// When the change under way was first drawn.
    changing: Option<f64>,
    /// The ring's parts, and what they were worked out from.
    around: Option<Around>,
    /// The result the list was last scrolled to its top for.
    topped: Option<Change>,
    was_busy: bool,
    /// Where the pointer was last pressed.
    pressed: Option<egui::Pos2>,
    /// The listing last drawn.
    last: Option<Drawn>,
    /// What left the quarantine while the person looked, for the ring.
    journey: Option<Journey>,
    /// The height the empty page was last drawn with.
    empty: f32,
    /// The area of the list, and the width its scroll bar took, when it was last drawn.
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

/// What was last drawn of the held list.
struct Drawn {
    listing: Listing,
    finished: u64,
    entered: u64,
}

/// The ring from what was held to what is held, after a change made here.
#[derive(Clone, Copy)]
struct Journey {
    /// Names its one clock.
    change: u64,
    scene: Scene,
    from: u64,
    to: u64,
}

/// What the screen shows of the shared state.
struct Held {
    listing: Listing,
    busy: bool,
    asking: bool,
    /// What the person left open or closed.
    open: BTreeMap<String, bool>,
    loaded: Option<Loaded>,
    finished: u64,
    entered: u64,
}

// ---------------------------------------------------------------- the model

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

/// One row: the items of one kind, the largest first.
pub(super) struct Row<'a> {
    pub name: String,
    /// The end of a single item's path, where its name alone does not tell which it is.
    pub end: Option<String>,
    pub bytes: u64,
    pub items: Vec<&'a Entry>,
}

/// The rows of these items, the largest first and equal ones by name.
pub(super) fn rows_of<'a>(items: &[&'a Entry], lang: Lang) -> Vec<Row<'a>> {
    rows_with(items, lang, &ends_among(items, lang))
}

/// What an item of this rule is called.
fn name_of(lang: Lang, rule: &str) -> String {
    item_words(lang, rule).map_or_else(|| lang.t(Msg::ItemNameUnknown).to_string(), |(name, _)| name)
}

/// For each item, the end of its path that tells it from the others of its name among these.
fn ends_among(items: &[&Entry], lang: Lang) -> Vec<Option<String>> {
    let words: Vec<String> = items.iter().map(|e| name_of(lang, &e.rule_id)).collect();
    let named: Vec<(&str, &str, bool)> = items
        .iter()
        .zip(&words)
        // An item of no known rule always says which it is.
        .map(|(e, name)| (name.as_str(), e.original.as_str(), rule_of(&e.rule_id).is_none() || one_of_many(&e.rule_id)))
        .collect();
    ends(&named)
}

/// The rows of these items, a single one called by its end of `ends`.
fn rows_with<'a>(items: &[&'a Entry], lang: Lang, ends: &[Option<String>]) -> Vec<Row<'a>> {
    let grouped: Vec<Grouped<'_>> = items
        .iter()
        .map(|e| Grouped {
            rule_id: &e.rule_id,
            is_dir: Some(e.is_dir),
            bytes: Some(e.bytes_on_disk),
            expected: Some(e.expected_freed_bytes),
            outcome: 0,
            reason: false,
        })
        .collect();
    let mut rows: Vec<Row<'a>> = group::rows(&grouped)
        .into_iter()
        .map(|g| {
            let n = g.of[0];
            let many = g.of.len() > 1;
            let mut of: Vec<&Entry> = g.of.iter().map(|&k| items[k]).collect();
            // Stable: equal sizes keep the index's order.
            of.sort_by_key(|e| Reverse(e.bytes_on_disk));
            let name = many.then(|| several(lang, &items[n].rule_id)).flatten().unwrap_or_else(|| name_of(lang, &items[n].rule_id));
            let end = ends[n].as_ref().filter(|_| !many).map(|end| shown_path(end));
            Row { name, end, bytes: sum(of.iter().map(|e| e.bytes_on_disk)), items: of }
        })
        .collect();
    rows.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| (&a.name, &a.end).cmp(&(&b.name, &b.end))));
    rows
}

/// What may be deleted now, or what still waits.
pub(super) struct Section<'a> {
    pub now: bool,
    pub bytes: u64,
    pub rows: Vec<Row<'a>>,
}

/// The section of what may be deleted now, then the one of what waits.
pub(super) fn arrange(held: &[Entry], lang: Lang, now: u64) -> [Section<'_>; 2] {
    // The ends are worked out over all that is held: two single items of one name are told apart
    // also where one is in each section.
    let all: Vec<&Entry> = held.iter().collect();
    let ends = ends_among(&all, lang);
    [true, false].map(|may| {
        let (items, ends): (Vec<&Entry>, Vec<Option<String>>) =
            all.iter().zip(&ends).filter(|(e, _)| deletable(e, true, now) == may).map(|(e, end)| (*e, end.clone())).unzip();
        let bytes = sum(items.iter().map(|e| e.bytes_on_disk));
        Section { now: may, bytes, rows: rows_with(&items, lang, &ends) }
    })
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

/// How long the items of one row have been here, from the latest to arrive to the first.
fn days_range_text(lang: Lang, from: u64, to: u64) -> String {
    match (from, to) {
        (a, b) if a == b => days_here_text(lang, a),
        (0, 1) => lang.t(Msg::AppDaysHereUpToOne).to_string(),
        (0, b) => lang.fmt(Msg::AppDaysHereUpTo, &[("b", &b.to_string())]),
        (a, b) => lang.fmt(Msg::AppDaysHereRange, &[("a", &a.to_string()), ("b", &b.to_string())]),
    }
}

fn days_left_text(lang: Lang, days: u64) -> String {
    match days {
        1 => lang.t(Msg::AppDaysLeftOne).to_string(),
        n => lang.fmt(Msg::AppDaysLeft, &[("n", &n.to_string())]),
    }
}

/// How many folders, files or items a row of several holds.
fn count_text(lang: Lang, items: &[&Entry]) -> String {
    let msg = match (items.iter().all(|e| e.is_dir), items.iter().all(|e| !e.is_dir)) {
        (true, _) => Msg::ItemsFolders,
        (_, true) => Msg::ItemsFiles,
        _ => Msg::ItemsMixed,
    };
    lang.fmt(msg, &[("n", &items.len().to_string())]).trim_end().trim_end_matches('.').to_string()
}

/// The one sentence of a row.
fn sentence_of(lang: Lang, items: &[&Entry], may: bool, now: u64) -> String {
    match (may, items) {
        (true, [e]) => days_here_text(lang, days_here(e, now)),
        (true, _) => count_text(lang, items),
        (false, [e]) => days_left_text(lang, days_left(e, now)),
        (false, _) => {
            let most = items.iter().map(|e| days_left(e, now)).max().unwrap_or(0);
            let left = if items.iter().all(|e| days_left(e, now) == most) {
                format!("{}.", days_left_text(lang, most))
            } else {
                lang.fmt(Msg::AppDaysUpTo, &[("d", &most.to_string())])
            };
            format!("{}. {left}", count_text(lang, items))
        }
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
            let held = Held {
                listing: q.listing(),
                busy: q.busy,
                asking: q.asking,
                open: q.open.clone(),
                loaded: s.space.loaded.clone(),
                finished: q.finished(),
                entered: s.entered,
            };
            (held, q.confirm.as_ref().map(|c| c.card()))
        };
        // A figure that counts the seconds is the sign of a change under way: nothing spins.
        let now = ui.input(|i| i.time);
        self.changing = (held.busy && !held.asking).then(|| self.changing.unwrap_or(now));
        let changing = self.changing.map(|since| (now - since) as u64);
        let area = Rect::from_min_max(pos2(area.left(), ui.cursor().top()), area.max);
        match confirm {
            Some(confirm) => self.confirmation(ui, lang, core, confirm, &held, area),
            None => self.list(ui, lang, core, held, changing, area),
        }
    }

    /// The parts of the last scan around these items; none without a scan.
    fn parts(&mut self, held: &Held) -> Vec<u64> {
        let items = &held.listing.items;
        let Some(loaded) = &held.loaded else { return Vec::new() };
        let same = |a: &Around| Arc::ptr_eq(&a.scan, &loaded.report) && Arc::ptr_eq(&a.items, items);
        if !self.around.as_ref().is_some_and(same) {
            // Once for a scan and a list.
            let parts = Snapshot::of_scan(loaded, items).map(|s| s.parts).unwrap_or_default();
            self.around = Some(Around { scan: loaded.report.clone(), items: items.clone(), parts });
        }
        self.around.as_ref().map(|a| a.parts.clone()).unwrap_or_default()
    }

    /// Notes what the list is drawn from, and whether the ring has somewhere to go.
    fn follow(&mut self, held: &Held) {
        let total = |l: &Listing| sum(l.items.iter().map(|e| e.bytes_on_disk));
        match &self.last {
            Some(last) if last.entered == held.entered => {
                if last.listing.items != held.listing.items || last.listing.last_change != held.listing.last_change {
                    let scene = match held.listing.last_change {
                        Some(Change::Restored(_)) => Some(Scene::Restored),
                        Some(Change::Deleted { deleted, .. }) if deleted > 0 => Some(Scene::Purged),
                        _ => None,
                    };
                    let (from, to) = (total(&last.listing), total(&held.listing));
                    // Never for a list that changed by itself.
                    let ours = last.finished != held.finished && to < from && !held.listing.items.is_empty();
                    self.journey = scene.filter(|_| ours).map(|scene| Journey { change: held.finished, scene, from, to });
                }
            }
            _ => self.journey = None,
        }
        self.last = Some(Drawn { listing: held.listing.clone(), finished: held.finished, entered: held.entered });
    }

    /// The ring of what is held, in `stage`.
    fn ring(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, held: &Held, stage: Rect) {
        let total = sum(held.listing.items.iter().map(|e| e.bytes_on_disk));
        let under = lang.t(Msg::AppHeldRingUnder).to_string();
        let name = format!("{} {under}. {}", fmt::bytes(lang, total), lang.t(Msg::AppHeldRingCaption));
        // What is held is the subject.
        let parts = self.parts(held);
        let mut ring = Ring { parts, held: total, lit: true, centre: fmt::bytes(lang, total), under, name, large: true, ..Default::default() };
        let mut t = 0.0;
        if let Some(j) = self.journey {
            let allowed = core.platform.read().motion();
            let secs = if j.scene == Scene::Purged { motion::PURGE } else { motion::RESTORE };
            t = motion::progress(ui, egui::Id::unique(("held-journey", j.change)), allowed, secs);
            ring.slices = vec![Slice { bytes: j.from - j.to, delete: j.scene == Scene::Purged }];
            ring.scene = j.scene;
            if t < 1.0 {
                ring.centre = fmt::bytes(lang, motion::count(j.from, j.to, t));
            }
        }
        approval::stage(ui, &ring, t, stage);
    }

    fn list(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, held: Held, changing: Option<u64>, area: Rect) {
        let window = ui.ctx().viewport_rect().size();
        let d = Density::of(window.x, window.y);
        let items = held.listing.items.clone();
        // Opened again: not the listing this screen last drew since it was entered.
        let opened = self.last.as_ref().is_none_or(|l| l.entered != held.entered);
        self.follow(&held);
        ui.input(|i| {
            for e in &i.events {
                if let egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } = e {
                    self.pressed = Some(*pos);
                }
            }
        });
        // The rows come in once for each time the screen is opened.
        let allowed = held.entered > 0 && core.platform.read().motion();
        let enter = egui::Id::unique(("held-enter", held.entered));
        let all_in = motion::ENTER + motion::STAGGERED as f64 * motion::STAGGER;
        let rows_in = motion::progress(ui, enter, allowed, all_in) >= 1.0;
        // The list's bar stands beside the page, in the window's margin.
        let clip = ui.clip_rect().intersect(area.expand(4.0).with_max_x(area.right() + super::kit::gutter()));
        let mut place = Place::default();
        // Where the held list shows.
        let mut over = Rect::NOTHING;
        // A screen opened again, a new result or the end of a change is shown from the top.
        let changed = opened || self.topped != held.listing.last_change || (self.was_busy && !held.busy);
        self.topped = held.listing.last_change.clone();
        if items.is_empty() {
            #[cfg(test)]
            {
                self.held = Some((area, 0.0));
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                ui.set_clip_rect(clip);
                whole_lines(ui, d);
                let scroll = egui::ScrollArea::vertical().id_salt("held-empty").auto_shrink([false, false]);
                let mut keys = std::mem::take(&mut self.over_empty);
                keys.area(ui, scroll.min_scrolled_height(area.height()), changed, |ui| {
                    let page = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), area.height()));
                    self.nothing(ui, lang, core, d, &held, page);
                });
                self.over_empty = keys;
            });
        } else {
            let mut right = area;
            if d == Density::Regular && area.width() >= RING_FROM.x && area.height() + ask::taken(ui) >= RING_FROM.y {
                let (stage, beside) = approval::ring_column(ui, area, RING);
                right.min.x = beside;
                self.ring(ui, lang, core, &held, stage);
            }
            let now = wdc_core::time::now_unix_ms() / 1000;
            let sections = arrange(&items, lang, now);
            ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
                ui.set_clip_rect(clip);
                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                whole_lines(ui, d);
                let (inner, outer) = super::list_widths(ui);
                ui.set_max_width(inner);
                // Above everything that scrolls: it is on screen whenever a Restore button is.
                if held.listing.hello == Some(false) {
                    click_line(ui, lang, d);
                }
                let mut low = ui.available_rect_before_wrap();
                low.max.x = low.left() + outer;
                let shown = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(low), |ui| {
                        let scroll = egui::ScrollArea::vertical().id_salt("held").auto_shrink([false, false]);
                        let height = ui.available_height();
                        // A refusal is never out of sight: a change wins over a key.
                        self.over_held.area(ui, scroll.min_scrolled_height(height), changed, |ui| {
                            ui.set_max_width(inner);
                            let may: usize = sections[0].rows.iter().map(|r| r.items.len()).sum();
                            head(ui, lang, core, d, &held, may, changing);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            place.top = ui.cursor().top();
                            // Where the page is this narrow the button is its icon, and the names
                            // keep their words whole.
                            let bare = d == Density::Tiny || ui.available_width() < BARE_UNDER;
                            let restore = restore_button(lang, d, bare).measure(ui, f32::INFINITY);
                            let mut drawing = Drawing {
                                lang,
                                core,
                                held: &held,
                                d,
                                restore,
                                bare,
                                now,
                                origin: ui.cursor().min,
                                buttons: DefaultHasher::new(),
                                seen: BTreeMap::new(),
                                pressed: self.pressed,
                                enter: (enter, allowed),
                                index: 0,
                            };
                            drawing.sections(ui, &sections);
                            place.buttons = drawing.buttons.finish();
                            ui.add_space(8.0);
                        })
                    })
                    .inner;
                over = shown.inner_rect;
                place.left = shown.inner_rect.left();
                place.width = shown.inner_rect.width();
                place.offset = shown.state.unclamped_offset().y;
                #[cfg(test)]
                {
                    self.held = Some((shown.inner_rect, outer - shown.inner_rect.width()));
                    self.place = place;
                }
            });
        }
        self.was_busy = held.busy;
        // While the assistant lies over the list, nothing of it counts as standing: the half
        // second starts when it is uncovered.
        #[allow(unused_mut, unused_assignments)]
        let mut covered = false;
        // GUARD-BEGIN(restore-covered)
        covered = super::assistant::covers(ui.ctx(), over);
        if covered {
            core.shared.lock().unwrap().quarantine.listed = None;
        }
        // GUARD-END(restore-covered)
        // While the rows come in, nothing of the list counts as standing.
        if rows_in && Out::reached_the_person(ui) && !covered {
            core.list_drawn(held.listing, place);
        }
    }

    /// Nothing held: said in the middle of the page, with the result of what left last.
    fn nothing(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, held: &Held, area: Rect) {
        let says = item::Empty {
            icon: Icon::Package,
            title: lang.t(Msg::AppHeldEmpty),
            line: lang.t(Msg::AppHeldEmptyLead),
            button: (Icon::List, lang.t(Msg::AppHeldEmptyGo)),
        };
        let go = item::empty(ui, d, area, &mut self.empty, says, |ui| {
            // Nothing is added, not even room, where no change left a result.
            if held.listing.last_change.is_none() {
                return;
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                result_line(ui, lang, d, held);
                left_lines(ui, lang, d, held);
            });
        });
        if go {
            core.set_view(View::Plan);
        }
    }

    fn confirmation(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, c: ConfirmCard, held: &Held, mut area: Rect) {
        let count = c.items.len();
        let bytes = sum(c.items.iter().map(|e| e.bytes_on_disk));
        let freed = sum(c.items.iter().map(|e| e.expected_freed_bytes));
        let window = ui.ctx().viewport_rect().size();
        let density = Density::of(window.x, window.y);
        let approves = lang.fmt(Msg::AppHelloWillShow, &[("act", &Act::DeleteHeld { items: count, bytes }.text(lang))]);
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
        // That the click itself approves always stays in the bar.
        let notes = if c.hello {
            Vec::new()
        } else {
            vec![Note { name: None, text: lang.t(Msg::AppClickDeletes).to_string(), icon: Some(Icon::Info), tone: Tone::Plain }]
        };
        let yes = if c.hello { Msg::AppDeleteHello } else { Msg::AppDeleteForGood };
        let bar = Bar {
            density,
            large: true,
            sign_name: sign.clone().filter(|_| sign_short.is_some()),
            sign,
            sign_short,
            stand_in: Vec::new(),
            fixed: None,
            notes,
            yes: Answer {
                text: lang.t(yes).into(),
                short: c.hello.then(|| lang.t(Msg::AppDeleteForGood).into()),
                enabled: unseen == 0,
                kind: Kind::Danger,
                icon: Icon::Trash,
            },
            no: Answer { text: lang.t(Msg::AppCancel).into(), short: None, enabled: true, kind: Kind::Neutral, icon: Icon::Close },
            wait: core.confirm_wait(c.id),
        };
        if density == Density::Regular && area.width() >= RING_FROM.x && area.height() >= RING_FROM.y {
            let (stage, beside) = approval::ring_column(ui, area, RING);
            area.min.x = beside;
            let total = sum(held.listing.items.iter().map(|e| e.bytes_on_disk));
            let (centre, under) = (fmt::bytes(lang, bytes), lang.t(Msg::AppConfirmRingUnder).to_string());
            let ring = Ring {
                parts: self.parts(held),
                slices: vec![Slice { bytes, delete: true }],
                held: total.saturating_sub(bytes),
                lit: true,
                name: format!("{centre} {under}."),
                centre,
                under,
                large: true,
                scene: disk::Scene::Purged,
                ..Default::default()
            };
            // Nothing moves here: what goes is still there.
            approval::stage(ui, &ring, 0.0, stage);
        }
        let heading = lang.fmt(Msg::AppConfirmDelete, &[("size", &fmt::bytes(lang, bytes))]);
        let mut warns = match count {
            1 => lang.t(Msg::AppConfirmNoUndoOne).to_string(),
            n => lang.fmt(Msg::AppConfirmNoUndo, &[("n", &n.to_string())]),
        };
        if freed < bytes {
            warns = format!("{warns} {}.", lang.fmt(Msg::ItemFreesUpTo, &[("bytes", &fmt::bytes(lang, freed))]));
        }
        // The smaller windows' margin does not hold the list's bar.
        if density != Density::Regular {
            area.max.x -= super::kit::gutter();
        }
        // In the smallest windows the notices scroll with the list, and the title after them.
        let header = confirm_header(ui, lang, core, density, heading, warns, area.width());
        let mut rows: Rows = Vec::new();
        let mut fold = false;
        let out = decide::screen(ui, ("confirm", c.id), area, &mut self.scroll, bar, Some(header), |ui| {
            listed(ui, lang, density, &c.items, &mut rows);
            if c.hello {
                fold = item::fold(ui, density, egui::Id::unique(("confirm-details", c.id)), lang.t(Msg::AppDetails), c.details, false);
                if c.details {
                    // Under the row's focus ring, as what any row opens.
                    ui.add_space(above_opened(density));
                    approval::paragraph(ui, lang, density, None, &approves);
                }
            }
            notice::said_whole(ui, lang, core);
        });
        if fold {
            if let Some(open) = core.shared.lock().unwrap().quarantine.confirm.as_mut().filter(|o| o.id == c.id) {
                open.details = !c.details;
            }
            ui.ctx().request_repaint();
        }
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

// ---------------------------------------------------------------- the confirmation

/// The confirmation's one heading: the red trash icon with what is deleted, and in red under it
/// that there is no undoing it.
fn confirm_header<'a>(
    ui: &egui::Ui,
    lang: Lang,
    core: &'a Arc<AppCore>,
    d: Density,
    heading: String,
    warns: String,
    width: f32,
) -> decide::Header<'a> {
    let icon = d.pick(34.0, 24.0, 18.0);
    let beside = icon + 10.0;
    let under = if d == Density::Tiny { Text::Lead } else { Text::Undo };
    let air = plan::air(ui, d);
    let title = kit::text::title_height(ui, d, &heading, width - beside, Default::default()).max(icon);
    // A size is never parted from its unit: the line measured is the line painted.
    let whole = match kit::text::whole_sizes(ui, &warns, under.font(d), width - beside) {
        std::borrow::Cow::Owned(joined) => Some(joined),
        std::borrow::Cow::Borrowed(_) => None,
    };
    let line = decide::height_of(ui, whole.as_deref().unwrap_or(&warns), under.font(d), width - beside);
    let listed = notice::in_the_list(ui.ctx());
    // As high as no window is where the notices come with it: it then always scrolls.
    let height = if listed { f32::INFINITY } else { title + air.under + line + air.after };
    let draw = Box::new(move |ui: &mut egui::Ui| {
        let p = Palette::of(ui);
        if listed {
            notice::listed(ui, lang, core);
        }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
            ui.horizontal_top(|ui| {
                let (slot, _) = ui.allocate_exact_size(vec2(icon, icon), Sense::hover());
                // Level with the capitals of the title's first line.
                let level = slot.top() + kit::widgets::cap_middle(ui.painter(), Text::Head.font(d));
                Icon::Trash.paint(ui.painter(), pos2(slot.center().x, level), icon, p.red);
                ui.vertical(|ui| {
                    kit::text::title(ui, d, &heading, Default::default());
                    ui.add_space(air.under);
                    let shown = whole.as_deref().unwrap_or(&warns);
                    let mut label = egui::Label::new(under.rich(d, shown).color(p.red)).wrap();
                    // What is copied holds no character that only joins.
                    if whole.is_some() {
                        label = label.selectable(false);
                    }
                    ui.add(label).widget_info(|| WidgetInfo::labeled(Role::Label, true, &warns));
                });
            });
            ui.add_space(air.after);
        });
    });
    decide::Header { height, least: d.pick(80.0, 60.0, 80.0), draw }
}

/// One row for each kind, always open: under its head, every item's whole path and size. Reports,
/// for each item by its place in the confirmation, its own line (0) and its row's head (1).
fn listed(ui: &mut egui::Ui, lang: Lang, d: Density, items: &[Entry], rows: &mut Rows) {
    let p = Palette::of(ui);
    let m = Measures::of(d);
    let all: Vec<&Entry> = items.iter().collect();
    let at = |e: &Entry| items.iter().position(|o| std::ptr::eq(o, e)).unwrap_or_default();
    ui.spacing_mut().item_spacing.y = 0.0;
    for (n, row) in rows_of(&all, lang).into_iter().enumerate() {
        approval::separator(ui, p.border);
        // Never past what shows: a row beyond the list's edge would never count as seen.
        let width = ui.available_width().min(ui.clip_rect().right() - ui.cursor().left());
        // A single item's path stands under its name, and its size is the head's.
        let single = (row.items.len() == 1).then(|| row.items[0]);
        let head = Head {
            icon: icon_of(&row.items[0].rule_id),
            name: row.name,
            end: row.end,
            line: Some(single.map_or_else(|| count_text(lang, &row.items), |e| shown_path(&e.original))),
            line_is_path: single.is_some(),
            size: Some(fmt::bytes(lang, row.bytes)),
            steps: None,
            path: None,
            chevron: None,
            column: false,
            aside: 0.0,
        };
        let laid = item::lay(ui, d, head, width);
        let (rect, what) = ui.allocate_exact_size(vec2(width, laid.height), Sense::hover());
        let said = laid.said.clone();
        what.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
        let header = match single {
            Some(_) => laid.name_and_size(ui.painter(), rect),
            None => laid.header(rect),
        };
        let path = laid.line_at(rect).filter(|_| single.is_some());
        if let Some(tile) = laid.tile(rect).filter(|_| d != Density::Regular) {
            keep_whole(ui, tile);
        }
        laid.paint(ui, rect, None);
        rows.extend(row.items.iter().map(|e| (at(e), 1, header)));
        if let (Some(e), Some(path)) = (single, path) {
            let said = shown_path(&e.original);
            let label = ui.interact(path, egui::Id::unique(("confirm-line", n, 0, 0)), Sense::hover());
            label.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
            rows.push((at(e), 0, path));
        }
        for (k, e) in row.items.iter().enumerate().filter(|_| single.is_none()) {
            let size = ui.painter().layout_no_wrap(fmt::bytes(lang, e.bytes_on_disk), Text::Line.font(d), p.text);
            let wide = (width - m.text_x - size.size().x - m.gap).max(1.0);
            let path = ui.painter().layout(shown_path(&e.original), Text::OpenPath.font(d), p.text_2, wide);
            let high = path.size().y.max(size.size().y).ceil();
            let (line, _) = ui.allocate_exact_size(vec2(width, high + 4.0), Sense::hover());
            let path_at = Rect::from_min_size(pos2(line.left() + m.text_x, line.top()), path.size());
            let size_at = Rect::from_min_size(pos2(line.right() - size.size().x, line.top()), size.size());
            for (part, at, galley) in [(0, path_at, path), (1, size_at, size)] {
                let said = galley.job.text.clone();
                let label = ui.interact(at, egui::Id::unique(("confirm-line", n, k, part)), Sense::hover());
                label.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
                if ui.is_rect_visible(at) {
                    ui.painter().galley(at.min, galley, p.text);
                }
            }
            rows.push((at(e), 0, path_at.union(size_at)));
        }
        ui.add_space(m.pad);
    }
}

// ---------------------------------------------------------------- the head

/// The air a section heading has above it.
fn section_air(d: Density) -> f32 {
    d.pick(16.0, 10.0, 6.0)
}

/// In a small window a line is drawn in its own colour, or not at all.
fn whole_lines(ui: &mut egui::Ui, d: Density) {
    if d != Density::Regular {
        ui.spacing_mut().scroll.fade.strength = 0.0;
    }
}

/// That the click on Restore is the proof.
fn click_line(ui: &mut egui::Ui, lang: Lang, d: Density) {
    const ICON_ROOM: f32 = 24.0;
    let p = Palette::of(ui);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (slot, _) = ui.allocate_exact_size(vec2(ICON_ROOM, 16.0), Sense::hover());
        Icon::Info.paint(ui.painter(), pos2(slot.left() + 8.0, slot.center().y), 14.0, p.text_2);
        ui.add(egui::Label::new(Text::Line.rich(d, lang.t(Msg::AppClickRestores)).color(p.text_2)).wrap());
    });
}

/// The title, the sentence, the delete button where something may go now, and what became of the
/// latest change.
fn head(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, held: &Held, may: usize, changing: Option<u64>) {
    let bytes = sum(held.listing.items.iter().map(|e| e.bytes_on_disk));
    plan::title(ui, d, &lang.fmt(Msg::AppHeldTitle, &[("size", &fmt::bytes(lang, bytes))]));
    plan::under_head(ui, d, lang.t(Msg::AppHeldLead));
    // In the smallest window the result comes first: below the button it would be out of sight.
    if d == Density::Tiny {
        result_line(ui, lang, d, held);
    }
    if may > 0 || held.asking || changing.is_some() {
        ui.add_space(d.pick(8.0, 4.0, 2.0));
        ui.horizontal_wrapped(|ui| {
            delete_button(ui, lang, core, d, held, may);
            goes_on(ui, lang, d, held, changing);
        });
    }
    if d != Density::Tiny {
        result_line(ui, lang, d, held);
    }
    left_lines(ui, lang, d, held);
    ui.add_space(d.pick(12.0, 6.0, 2.0));
}

/// The one delete button: there when something may go now.
fn delete_button(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density, held: &Held, may: usize) {
    let label = match may {
        0 => return,
        1 => lang.t(Msg::AppDeleteReadyOne).to_string(),
        n => lang.fmt(Msg::AppDeleteReady, &[("n", &n.to_string())]),
    };
    let enabled = !held.busy && held.listing.hello.is_some();
    let button = ui.add_enabled(enabled, Button { large: true, ..Button::new(Kind::Outlined, Icon::Trash, &label, d) });
    // Reached with the keyboard, it comes into view whole.
    if button.gained_focus() {
        ui.scroll_to_rect(button.rect.expand(4.0), None);
    }
    keep_focus(ui, &button);
    if button.clicked() && !second_click(ui, &button) {
        core.start_delete(true);
    }
}

/// What is going on.
fn goes_on(ui: &mut egui::Ui, lang: Lang, d: Density, held: &Held, changing: Option<u64>) {
    // While Windows Hello asks, the words alone, and no redraw.
    let text = if held.asking {
        Some(lang.t(Msg::PresenceHelloPrompt).to_string())
    } else {
        changing.map(|secs| lang.fmt(Msg::AppChangingFor, &[("secs", &secs.to_string())]))
    };
    let Some(text) = text else { return };
    let p = Palette::of(ui);
    ui.add(egui::Label::new(Text::Line.rich(d, text).color(p.text)).wrap());
    if !held.asking {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }
}

/// The result of the latest change, when there is one: an icon and one sentence. A restore that
/// was refused because the folder exists again keeps both paths and what to do in sight.
fn result_line(ui: &mut egui::Ui, lang: Lang, d: Density, held: &Held) {
    let Some(change) = &held.listing.last_change else { return };
    let p = Palette::of(ui);
    let good = match change {
        Change::Restored(_) => true,
        Change::Deleted { left, .. } => left.is_empty(),
        _ => false,
    };
    let (icon, ink) = if good { (Icon::Check, p.teal) } else { (Icon::Warning, p.amber) };
    let m = Measures::of(d);
    plan::gap(ui, section_air(d));
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let font = Text::Line.font(d);
        let high = ui.painter().layout_no_wrap("H".into(), font.clone(), p.text).size().y;
        let wide = if m.tile > 0.0 { m.tile } else { 16.0 };
        let (slot, _) = ui.allocate_exact_size(vec2(wide, high), Sense::hover());
        icon.paint(ui.painter(), pos2(slot.center().x, slot.top() + kit::widgets::cap_middle(ui.painter(), font)), d.pick(22.0, 19.0, 14.0), ink);
        ui.add_space(m.gap);
        ui.vertical(|ui| {
            let line = |ui: &mut egui::Ui, text: &str, colour| ui.add(egui::Label::new(Text::Line.rich(d, text).color(colour)).wrap());
            let Change::RestoreRefused(RestoreRefusal::OriginalExists { original, stored }) = change else {
                line(ui, &shown_path(&change.text(lang)), p.text);
                return;
            };
            let is_dir = held.listing.items.iter().find(|e| &e.stored == stored).map(|e| e.is_dir);
            let what = match is_dir {
                Some(true) => Msg::AppExistsAgain,
                Some(false) => Msg::AppExistsAgainFile,
                None => Msg::AppExistsAgainAny,
            };
            line(ui, lang.t(what), p.text);
            // Each path beside its label where both fit on one line, else under it.
            for (label, path) in [(Msg::AppExistsAgainOld, original), (Msg::AppExistsAgainHeld, stored)] {
                ui.add_space(4.0);
                let (label, path) = (lang.t(label), shown_path(path));
                let width = |text: &str, font: Text| ui.painter().layout_no_wrap(text.to_string(), font.font(d), p.text).size().x;
                let held_path = Text::OpenPath.rich(d, path.as_str()).color(p.text);
                if width(label, Text::Line) + m.gap + width(&path, Text::OpenPath) <= ui.available_width() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = m.gap;
                        ui.add(egui::Label::new(Text::Line.rich(d, label).color(p.text_2)).extend());
                        ui.add(egui::Label::new(held_path).extend());
                    });
                } else {
                    line(ui, label, p.text_2);
                    ui.add(egui::Label::new(held_path).wrap());
                }
            }
            ui.add_space(4.0);
            line(ui, lang.t(Msg::AppExistsAgainDo), p.text);
        });
    });
    ui.add_space(d.pick(8.0, 4.0, 2.0));
}

/// What a deletion left, a line for each.
fn left_lines(ui: &mut egui::Ui, lang: Lang, d: Density, held: &Held) {
    for line in held.listing.last_change.iter().flat_map(|c| c.details(lang)) {
        ui.add(egui::Label::new(Text::Line.rich(d, shown_path(&line)).color(orange(ui))).wrap());
    }
}

// ---------------------------------------------------------------- the list

/// The narrowest list whose Restore buttons have their word.
const BARE_UNDER: f32 = 400.0;

fn restore_button(lang: Lang, d: Density, bare: bool) -> Button<'static> {
    let text = if bare { "" } else { lang.t(Msg::AppRestore) };
    Button { name: Some(lang.t(Msg::AppRestore)), large: true, ..Button::new(Kind::Quiet, Icon::Undo, text, d) }
}

/// What the list is drawn with, and the record of which Restore button stands where.
struct Drawing<'a> {
    lang: Lang,
    core: &'a Arc<AppCore>,
    held: &'a Held,
    d: Density,
    /// The size of a Restore button, measured for the language.
    restore: egui::Vec2,
    /// It is its icon alone.
    bare: bool,
    now: u64,
    /// The top left of the list's content.
    origin: egui::Pos2,
    buttons: DefaultHasher,
    /// How often each id and stored path was drawn: an entry held twice has two buttons.
    seen: BTreeMap<String, usize>,
    pressed: Option<egui::Pos2>,
    /// The clock of the rows coming in, and whether they may.
    enter: (egui::Id, bool),
    index: usize,
}

impl Drawing<'_> {
    fn sections(&mut self, ui: &mut egui::Ui, sections: &[Section<'_>; 2]) {
        let p = Palette::of(ui);
        let (lang, d) = (self.lang, self.d);
        let mut first = true;
        for section in sections.iter().filter(|s| !s.rows.is_empty()) {
            if !first {
                ui.add_space(section_air(d));
            }
            first = false;
            let msg = if section.now { Msg::AppSectionNow } else { Msg::AppSectionWaiting };
            let text = lang.fmt(msg, &[("size", &fmt::bytes(lang, section.bytes))]);
            ui.add(egui::Label::new(Text::Section.rich(d, text).color(p.text)).wrap());
            ui.add_space(d.pick(6.0, 4.0, 2.0));
            for row in &section.rows {
                let (enter, allowed) = self.enter;
                let index = self.index;
                self.index += 1;
                motion::enter(ui, enter, index, allowed, |ui| {
                    approval::separator(ui, p.border);
                    self.row(ui, row, section.now);
                });
            }
        }
    }

    fn row(&mut self, ui: &mut egui::Ui, row: &Row<'_>, may: bool) {
        let (lang, d) = (self.lang, self.d);
        let m = Measures::of(d);
        let one = (row.items.len() == 1).then(|| row.items[0]);
        let first = row.items[0];
        let key = match one {
            Some(e) => item_key(e),
            None => group_key(may, &first.rule_id),
        };
        let n = self.seen.entry(key.clone()).or_default();
        let salted = format!("{key}\n{n}");
        *n += 1;
        let open = self.held.open.get(&key).copied().unwrap_or(false);
        let head = Head {
            icon: icon_of(&first.rule_id),
            name: row.name.clone(),
            end: row.end.clone(),
            line: Some(sentence_of(lang, &row.items, may, self.now)),
            line_is_path: false,
            size: Some(fmt::bytes(lang, row.bytes)),
            steps: one.filter(|_| !may).map(|e| 7_u64.saturating_sub(days_left(e, self.now))),
            path: None,
            chevron: Some(open),
            column: true,
            aside: self.restore.x,
        };
        let laid = item::lay(ui, d, head, ui.available_width());
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), laid.height), Sense::hover());
        let id = egui::Id::unique(("held-row", &salted));
        let response = item::target(ui, id, rect, open, &laid.said);
        let at = laid.button_at(ui.painter(), rect, self.restore);
        laid.paint(ui, rect, Some(&response));
        // A click meant for the Restore button, also a disabled one, is not the row's. Keys and
        // assistive technology aim at the row itself.
        let column = |pos: egui::Pos2| pos.x >= at.left() - m.gap / 2.0 && pos.x <= at.right() + m.gap / 2.0;
        let aimed = one.is_some()
            && response.clicked_by(egui::PointerButton::Primary)
            && (self.pressed.is_some_and(column) || response.interact_pointer_pos().is_some_and(column));
        if !aimed && toggled(ui, &response, id, rect) {
            self.core.shared.lock().unwrap().quarantine.open.insert(key, !open);
            ui.ctx().request_repaint();
        }
        if let Some(e) = one {
            let called = row.end.as_ref().map_or_else(|| row.name.clone(), |end| format!("{}: {end}", row.name));
            self.restore(ui, e, at, &salted, &called);
        }
        if open {
            self.opened(ui, row, may);
        }
    }

    /// The Restore button of `e` at `at`, called by `description`.
    fn restore(&mut self, ui: &mut egui::Ui, e: &Entry, at: Rect, salted: &str, description: &str) {
        let button = restore_button(self.lang, self.d, self.bare);
        // Salted with the entry: a press on one row's button never restores another.
        let mut child = ui.new_child(egui::UiBuilder::new().scope_id(egui::Id::unique(("held-restore", salted))).max_rect(at));
        let enabled = !self.held.busy && self.held.listing.hello.is_some();
        let restore = child.add_enabled(enabled, Button { size: Some(at.size()), ..button });
        ui.ctx().accesskit_node_builder(restore.id, |node| node.set_description(description));
        // Reached with the keyboard, it comes into view.
        if restore.gained_focus() {
            restore.scroll_to_me(None);
        }
        // Up and Down scroll the list: they never take the focus off a button. Tab does.
        keep_focus(ui, &restore);
        // A press on a button the assistant lies over does nothing.
        #[allow(unused_mut, unused_assignments)]
        let mut covered = false;
        // GUARD-BEGIN(restore-under)
        covered = super::assistant::covers(ui.ctx(), restore.rect);
        // GUARD-END(restore-under)
        if restore.clicked() && !second_click(ui, &restore) && !covered {
            self.core.start_restore(&e.id);
        }
        let from = at.min - self.origin;
        (&e.id, &e.stored, from.x.round() as i64, from.y.round() as i64).hash(&mut self.buttons);
    }

    /// What opens under a row, in line with its name.
    fn opened(&mut self, ui: &mut egui::Ui, row: &Row<'_>, may: bool) {
        let p = Palette::of(ui);
        let (lang, d) = (self.lang, self.d);
        let m = Measures::of(d);
        let first = row.items[0];
        let one = (row.items.len() == 1).then_some(first);
        let text = |ui: &mut egui::Ui, job: LayoutJob| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(m.text_x);
                ui.vertical(|ui| ui.add(egui::Label::new(job).wrap()));
            });
            ui.add_space(4.0);
        };
        let pair = |ui: &mut egui::Ui, label: Msg, value: LayoutJob| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(m.text_x);
                column(ui, d.pick(100.0, 96.0, 72.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.add(egui::Label::new(Text::OpenStrong.rich(d, lang.t(label)).color(p.text)).wrap());
                });
                ui.add_space(8.0);
                ui.vertical(|ui| ui.add(egui::Label::new(value).wrap()));
            });
            ui.add_space(4.0);
        };
        ui.add_space(above_opened(d));
        let plain = |text: String| LayoutJob::simple(text, Text::Open.font(d), p.text_2, f32::INFINITY);
        let mono = |text: &str| LayoutJob::simple(shown_path(text), Text::OpenPath.font(d), p.text_2, f32::INFINITY);
        match one {
            Some(e) => {
                // Not where the name ends with all of it.
                if row.end.as_ref() != Some(&shown_path(&e.original)) {
                    pair(ui, Msg::AppWasIn, mono(&e.original));
                }
                if !may {
                    text(ui, plain(days_here_text(lang, days_here(e, self.now))));
                }
            }
            None => {
                // Only where the days left differ does each folder say its own.
                let left = days_left(first, self.now);
                let each = !may && row.items.iter().any(|e| days_left(e, self.now) != left);
                for e in &row.items {
                    self.folder(ui, e, each);
                }
                let here = row.items.iter().map(|e| days_here(e, self.now));
                let (from, to) = here.fold((u64::MAX, 0), |(a, b), n| (a.min(n), b.max(n)));
                text(ui, plain(days_range_text(lang, from, to)));
            }
        }
        if !may {
            let unseen = row.items.iter().filter(|e| waits_unseen(e, self.now)).count();
            let why = match unseen {
                0 => row.items.iter().any(|e| waits_always(e)).then(|| lang.t(Msg::AppWaitsAlways).to_string()),
                1 if one.is_some() => Some(lang.t(Msg::AppWaitsUnseen).to_string()),
                1 => Some(lang.t(Msg::AppWaitsUnseenOneOf).to_string()),
                n => Some(lang.fmt(Msg::AppWaitsUnseenSome, &[("n", &n.to_string())])),
            };
            if let Some(why) = why {
                pair(ui, Msg::AppWaitFor, plain(why));
            }
        }
        let why = match rule_of(&first.rule_id) {
            Some(rule) => kit::text::code(rule.evidence(lang), Text::Open.font(d), p.text_2),
            None => plain(lang.fmt(Msg::AppRuleUnknown, &[("rule", &shown_path(&first.rule_id))])),
        };
        pair(ui, Msg::AppWhy, why);
        match one {
            Some(e) => pair(ui, Msg::AppKeptAt, mono(&e.stored)),
            None => {
                let stored: Vec<&str> = row.items.iter().map(|e| e.stored.as_str()).collect();
                match group::shared_folder(&stored) {
                    Some((folder, _)) => pair(ui, Msg::AppKeptAt, mono(folder)),
                    None => stored.iter().for_each(|path| pair(ui, Msg::AppKeptAt, mono(path))),
                }
            }
        }
        ui.add_space(m.pad);
    }

    /// The line of one folder of a row of several: its path, its size and its Restore, and with
    /// `left` the days it still waits, beside the size where they fit, else under the path.
    fn folder(&mut self, ui: &mut egui::Ui, e: &Entry, left: bool) {
        let p = Palette::of(ui);
        let (lang, d) = (self.lang, self.d);
        let m = Measures::of(d);
        let key = item_key(e);
        let n = self.seen.entry(key.clone()).or_default();
        let salted = format!("{key}\n{n}");
        *n += 1;
        let width = ui.available_width();
        let size = ui.painter().layout_no_wrap(fmt::bytes(lang, e.bytes_on_disk), Text::Line.font(d), p.text);
        // The button and the sizes keep the columns of the rows.
        let button_left = width - m.gap - m.chevron - self.restore.x;
        let size_left = button_left - m.gap - size.size().x;
        let room = size_left - m.gap - m.text_x;
        let days = left.then(|| ui.painter().layout_no_wrap(days_left_text(lang, days_left(e, self.now)), Text::Line.font(d), p.text_2));
        let shown = shown_path(&e.original);
        let one_line = ui.painter().layout_no_wrap(shown.clone(), Text::OpenPath.font(d), p.text_2).size().x;
        let beside = days.as_ref().is_some_and(|g| one_line + m.gap + g.size().x <= room);
        let taken = days.as_ref().filter(|_| beside).map_or(0.0, |g| g.size().x + m.gap);
        let path = ui.painter().layout(shown, Text::OpenPath.font(d), p.text_2, (room - taken).max(40.0));
        // Size and button stand on the centre line of the path's first line.
        let middle = kit::widgets::cap_middle(ui.painter(), Text::OpenPath.font(d));
        let line_middle = kit::widgets::cap_middle(ui.painter(), Text::Line.font(d));
        let over = (self.restore.y / 2.0 - middle).max(0.0).ceil();
        let under = days.as_ref().filter(|_| !beside).map_or(0.0, |g| 2.0 + g.size().y);
        let high = (over + (path.size().y + under).max(middle + self.restore.y / 2.0)).ceil();
        let (rect, _) = ui.allocate_exact_size(vec2(width, high + 8.0), Sense::hover());
        let (left, top) = (rect.left() + m.text_x, rect.top() + over);
        let level = top + middle;
        let path_at = Rect::from_min_size(pos2(left, top), path.size());
        let size_at = Rect::from_min_size(pos2(rect.left() + size_left, level - line_middle), size.size());
        let days = days.map(|g| {
            let at = if beside {
                pos2(size_at.left() - m.gap - g.size().x, level - line_middle)
            } else {
                pos2(left, path_at.bottom() + 2.0)
            };
            (1, Rect::from_min_size(at, g.size()), g)
        });
        for (part, at, galley) in [Some((0, path_at, path)), days, Some((2, size_at, size))].into_iter().flatten() {
            let said = galley.job.text.clone();
            let label = ui.interact(at, egui::Id::unique(("held-folder", &salted, part)), Sense::hover());
            label.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
            if ui.is_rect_visible(at) {
                ui.painter().galley(at.min, galley, p.text);
            }
        }
        let at = Rect::from_min_size(pos2(rect.left() + button_left, (level - self.restore.y / 2.0).round()), self.restore);
        self.restore(ui, e, at, &salted, &shown_path(&e.original));
    }
}

#[cfg(test)]
#[path = "quarantine_tests.rs"]
mod tests;
