//! "What grew?": the difference with the scan before, as a finding and the folders that grew and
//! shrank, one short line each. `core/growth.rs` computes what is listed; this file draws it, in
//! the language of the Space screen.

use std::sync::Arc;

use eframe::egui::{
    self, accesskit::Role, epaint, pos2, vec2, Color32, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo,
};

use wdc_core::diff::{Change, Diff, DiffOptions};
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::kit::widgets::{focus_ring, Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use super::space::{chevron, line, short, words};
use crate::core::growth::{listed, not_enough, Item, Listed};
use crate::core::notice::shown_path;
use crate::core::AppCore;

/// The widest the column gets.
const WIDEST: f32 = 860.0;

/// Under this height the whole page scrolls.
const SHORT: f32 = 220.0;

/// Rows of a group before "{n} more".
const SHOWN: usize = 6;

/// How far a row's highlight reaches left of what is in it.
const REACH: f32 = 6.0;

/// The least room in which there is a bar outside the Regular density.
const BAR_FROM: f32 = 460.0;

/// Under this room for a name, its tag goes below it.
const NAME_LEAST: f32 = 90.0;

/// The least of a row's parent folder that reads.
const PLACE_LEAST: f32 = 60.0;

/// The width of a row's mark.
const MARK: f32 = 14.0;

/// The groups of the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Group {
    Grew,
    Shrank,
    Files,
}

#[derive(Default)]
pub(super) struct Screen {
    /// The comparison the state below is about, and what is listed of it.
    known: Option<(Arc<Diff>, Arc<Listed>)>,
    /// The row whose detail is open.
    open: Option<(Group, usize)>,
    /// The groups whose rows past the first ones are shown.
    more_grew: bool,
    more_shrank: bool,
    files: bool,
    /// The detail has just been opened: scroll to it.
    reveal: bool,
    /// The list starts at its top again.
    to_top: bool,
}

/// What one frame says.
enum Page {
    /// There is nothing to compare: a title, perhaps why, and the button that scans.
    None { title: Msg, error: Option<String>, scanning: bool },
    Changes { diff: Arc<Diff>, listed: Arc<Listed> },
}

/// What a click on a line that opens something does.
#[derive(Clone, Copy)]
enum Act {
    Detail(Group, usize),
    More(Group),
    Files,
}

/// One line of the list.
struct Row {
    id: egui::Id,
    name: String,
    tag: Option<&'static str>,
    /// The folder it is in, as the row says it.
    place: Option<String>,
    /// Empty on a line that only opens more.
    size: String,
    /// The mark points up; none for a line that only opens more.
    up: Option<bool>,
    /// The bar's share of its track, and whether it is only an outline.
    bar: Option<(f32, bool)>,
    open: bool,
    indent: bool,
    act: Act,
    /// Its accessible name.
    label: String,
}

impl Screen {
    pub(super) fn show(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>) {
        let window = ui.ctx().viewport_rect().size();
        let d = Density::of(window.x, window.y);
        let page = self.page(core);

        let area = ui.available_rect_before_wrap();
        let width = area.width().min(WIDEST);
        let column = Rect::from_min_size(pos2(area.left() + (area.width() - width) / 2.0, area.top()), vec2(width, area.height()));
        // Beside the scroll bar, shown or not, so that the sizes stay where they are.
        let inner = (width - super::kit::gutter()).max(1.0);
        let whole = d == Density::Tiny || area.height() < SHORT;
        let mut body = ui.new_child(UiBuilder::new().max_rect(column));
        let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("growth");
        if std::mem::take(&mut self.to_top) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        if whole {
            super::kit::scroll(&mut body, scroll, |ui| {
                ui.set_max_width(inner);
                self.head(ui, lang, core, d, &page);
                if let Page::Changes { diff, listed } = &page {
                    ui.add_space(4.0);
                    self.list(ui, lang, core, d, 0.0, diff, listed);
                }
                ui.add_space(4.0);
            });
        } else {
            let mut head = body.new_child(UiBuilder::new().max_rect(Rect::from_min_size(column.min, vec2(inner, column.height()))));
            self.head(&mut head, lang, core, d, &page);
            if let Page::Changes { diff, listed } = &page {
                let top = head.min_rect().bottom() + d.pick(10.0, 6.0, 6.0);
                let rect = Rect::from_min_max(pos2(column.left() - REACH, top), pos2(column.right(), (column.bottom() - 4.0).max(top)));
                let mut ui = body.new_child(UiBuilder::new().max_rect(rect));
                ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                super::kit::scroll(&mut ui, scroll, |ui| {
                    ui.set_max_width((rect.width() - super::kit::gutter()).max(1.0));
                    self.list(ui, lang, core, d, REACH, diff, listed);
                });
            }
        }
        ui.advance_cursor_after_rect(area);
    }

    /// Reads the shared state and says what this frame shows.
    fn page(&mut self, core: &Arc<AppCore>) -> Page {
        let (diff, show, scanning) = {
            let mut s = core.shared.lock().unwrap();
            (s.growth.diff.clone(), s.growth.show.take(), s.space.scanning.is_some())
        };
        let diff = match diff {
            Some(Ok(diff)) => diff,
            other => {
                self.known = None;
                let (title, error) = match other {
                    Some(Err(e)) if not_enough(&e) => (Msg::AppGrowthTitleFirst, None),
                    Some(Err(e)) => (Msg::AppGrowthTitleError, Some(e)),
                    _ => (Msg::AppGrowthTitleScan, None),
                };
                return Page::None { title, error, scanning };
            }
        };
        if !self.known.as_ref().is_some_and(|(k, _)| Arc::ptr_eq(k, &diff)) {
            let made = Arc::new(listed(&diff, core.data_dir()));
            *self = Screen { known: Some((diff.clone(), made)), to_top: true, ..Default::default() };
        }
        let listed = self.known.as_ref().map(|k| k.1.clone()).unwrap_or_default();
        if let Some(path) = show {
            for (group, items) in [(Group::Grew, &listed.grew), (Group::Shrank, &listed.shrank), (Group::Files, &listed.files)] {
                if let Some(i) = items.iter().position(|item| item.path.as_ref() == Some(&path)) {
                    self.open = Some((group, i));
                    self.files |= group == Group::Files;
                    self.more_grew |= group == Group::Grew && i >= SHOWN;
                    self.more_shrank |= group == Group::Shrank && i >= SHOWN;
                    self.reveal = true;
                    break;
                }
            }
        }
        Page::Changes { diff, listed }
    }

    /// The finding and the line under it; without a comparison, the button that scans too.
    fn head(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, d: Density, page: &Page) {
        let p = Palette::of(ui);
        ui.spacing_mut().item_spacing.y = d.pick(6.0, 3.0, 3.0);
        match page {
            Page::None { title, error, scanning } => {
                words(ui, Text::Title.font(d), p.text, lang.t(*title), 2, false);
                words(ui, Text::Body.font(d), p.text_2, lang.t(Msg::AppGrowthNone), 3, false);
                if let Some(error) = error {
                    words(ui, Text::Small.font(d), p.text_2, &shown_path(error), 4, false);
                }
                ui.add_space(d.pick(10.0, 6.0, 4.0));
                let mut button = Button::new(Kind::Primary, Icon::Disk, lang.t(Msg::AppScan), d);
                let size = button.measure(ui, ui.available_width());
                button.size = Some(vec2(size.x.min(ui.available_width()), size.y));
                if ui.add_enabled(!scanning, button).clicked() {
                    core.start_human_scan(false);
                }
            }
            Page::Changes { diff, listed } => {
                words(ui, Text::Title.font(d), p.text, &title(lang, diff.delta_bytes), 2, false);
                words(ui, Text::Body.font(d), p.text_2, &lead(lang, diff, listed), 2, false);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn list(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, d: Density, pad: f32, diff: &Diff, listed: &Listed) {
        let p = Palette::of(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        // One width for every size, so that they and the bars line up.
        let sizes = listed.grew.iter().chain(&listed.shrank).chain(&listed.files).map(size_of);
        let column = sizes.fold(d.pick(84.0, 72.0, 72.0), |widest: f32, size| {
            widest.max(ui.painter().layout_no_wrap(size, Text::Strong.font(d), p.text).size().x.ceil())
        });
        let heading = |ui: &mut Ui, text: &str| {
            ui.add_space(d.pick(12.0, 6.0, 6.0));
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| words(ui, Text::Strong.font(d), p.text, text, 1, false));
            });
            ui.add_space(2.0);
        };
        for (group, items, text) in
            [(Group::Grew, &listed.grew, Msg::AppGrowthUp), (Group::Shrank, &listed.shrank, Msg::AppGrowthDown)]
        {
            if items.is_empty() {
                continue;
            }
            heading(ui, lang.t(text));
            let all = if group == Group::Grew { self.more_grew } else { self.more_shrank };
            for (i, item) in items.iter().enumerate() {
                if i == SHOWN {
                    let name = if all {
                        lang.t(Msg::AppGrowthFewer).to_string()
                    } else {
                        lang.fmt(Msg::AppGrowthHidden, &[("n", &fmt::count((items.len() - SHOWN) as u64))])
                    };
                    let id = egui::Id::unique(("growth-more", group as u8));
                    self.row(ui, d, pad, column, opener(id, name, all, Act::More(group)));
                    if !all {
                        break;
                    }
                }
                self.item(ui, lang, core, d, pad, column, listed.scale, group, i, item);
            }
        }
        if diff.more > 0 {
            let more = match diff.more {
                1 => lang.t(Msg::AppGrowthMoreOne).to_string(),
                n => lang.fmt(Msg::AppGrowthMore, &[("n", &fmt::count(n as u64))]),
            };
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| words(ui, Text::Small.font(d), p.text_2, &more, 3, false));
            });
        }
        if !listed.files.is_empty() {
            ui.add_space(d.pick(12.0, 6.0, 6.0));
            let id = egui::Id::unique("growth-files");
            let name = lang.t(Msg::AppGrowthFiles).to_string();
            self.row(ui, d, pad, column, opener(id, name, self.files, Act::Files));
            if self.files {
                for (i, item) in listed.files.iter().enumerate() {
                    self.item(ui, lang, core, d, pad, column, listed.scale, Group::Files, i, item);
                }
            }
        }
    }

    /// One change, and under it its detail when it is open.
    #[allow(clippy::too_many_arguments)]
    fn item(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        core: &Arc<AppCore>,
        d: Density,
        pad: f32,
        column: f32,
        scale: u64,
        group: Group,
        i: usize,
        item: &Item,
    ) {
        let p = Palette::of(ui);
        let file = item.file;
        let new_file = file && item.change == Change::New;
        let name = match &item.path {
            Some(path) => shown_path(short(path)),
            None => lang.t(Msg::AppGrowthQuarantine).to_string(),
        };
        let (tag, what) = match item.change {
            Change::New if file => (Some(lang.t(Msg::AppGrowthNewFile)), Msg::AppGrowthNewFile),
            Change::New => (Some(lang.t(Msg::AppGrowthNew)), Msg::AppGrowthNew),
            Change::Grown => (None, Msg::AppGrowthGrown),
            Change::Shrunk => (None, Msg::AppGrowthShrunk),
            Change::Removed => (Some(lang.t(Msg::AppGrowthRemoved)), Msg::AppGrowthRemoved),
        };
        let size = size_of(item);
        let place = item.path.as_deref().and_then(|path| place(lang, path));
        let called = match &place {
            Some(place) => format!("{name}, {place}"),
            None => name.clone(),
        };
        let open = self.open == Some((group, i));
        let row = Row {
            id: egui::Id::unique(("growth-row", group as u8, i)),
            label: format!("{called}, {}, {size}", lang.t(what)),
            name,
            tag,
            place,
            size,
            up: Some(group != Group::Shrank),
            bar: (!new_file).then(|| ((item.delta.unsigned_abs() as f64 / scale.max(1) as f64) as f32, item.change == Change::Removed)),
            open,
            indent: file,
            act: Act::Detail(group, i),
        };
        self.row(ui, d, pad, column, row);
        if !open {
            return;
        }
        let shown = ui
            .horizontal(|ui| {
                ui.add_space(pad + MARK + d.pick(14.0, 10.0, 8.0) + if file { MARK } else { 0.0 });
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.add_space(6.0);
                    if let Some(path) = &item.path {
                        words(ui, Text::Mono.font(d), p.text, &shown_path(path), usize::MAX, false);
                    }
                    if !new_file && (item.old > 0 || item.new > 0) {
                        let figures = [("old", fmt::bytes(item.old)), ("new", fmt::bytes(item.new))];
                        let text = lang.fmt(Msg::AppGrowthBeforeNow, &[(figures[0].0, &figures[0].1), (figures[1].0, &figures[1].1)]);
                        words(ui, Text::Body.font(d), p.text_2, &text, 2, false);
                    }
                    if item.holds {
                        words(ui, Text::Small.font(d), p.text_2, lang.t(Msg::AppGrowthNested), 3, false);
                    }
                    // A file is not a folder, and what was removed is not there to be explained.
                    if let Some(path) = item.path.as_ref().filter(|_| !file && item.change != Change::Removed) {
                        let mut button = Button::new(Kind::Quiet, Icon::Help, lang.t(Msg::AppSpaceWhat), d);
                        let size = button.measure(ui, ui.available_width());
                        button.size = Some(vec2(size.x.min(ui.available_width()), size.y.max(Button::base_height(d))));
                        if ui.add(button).clicked() {
                            core.start_explain(path.clone());
                        }
                    }
                    ui.add_space(8.0);
                });
            })
            .response;
        if std::mem::take(&mut self.reveal) {
            shown.scroll_to_me(None);
        }
    }

    /// A line of the list: allocates it, draws it and does what a click on it asks.
    fn row(&mut self, ui: &mut Ui, d: Density, pad: f32, column: f32, row: Row) {
        let p = Palette::of(ui);
        let width = ui.available_width();
        let gap = d.pick(14.0, 10.0, 8.0);
        let chevron_width = d.pick(20.0, 16.0, 16.0);
        let strong = Text::Strong.font(d);
        let small = Text::Small.font(d);
        // The columns, from the row's left: the name's starts after the mark.
        let name_from = pad + MARK + gap;
        let size_right = width - chevron_width - d.pick(8.0, 4.0, 4.0);
        let with_bar = d == Density::Regular || width - pad >= BAR_FROM;
        let name_end = if row.size.is_empty() {
            size_right
        } else if with_bar && row.bar.is_some() {
            name_from + (width * 0.3).clamp(150.0, 260.0)
        } else {
            size_right - column - gap
        };
        let indent = if row.indent { MARK } else { 0.0 };
        let room = (name_end - name_from - indent).max(1.0);
        // The parent goes where the tag does, after it, and never takes from the name.
        let lead = row.tag.map_or(0.0, |t| line(ui, &format!("{t} \u{b7} "), small.clone(), p.text_2, f32::INFINITY).size().x);
        let placed = row.place.as_deref().filter(|_| room >= lead + PLACE_LEAST).map(|place| match row.tag {
            Some(tag) => format!("{tag} \u{b7} {place}"),
            None => place.to_string(),
        });
        let (name, tag, below) = match placed {
            Some(text) => {
                let name = line(ui, &row.name, strong.clone(), p.text, room);
                let left = room - name.size().x - 6.0;
                let full = line(ui, &text, small.clone(), p.text_2, f32::INFINITY).size().x;
                let below = left < full.min(lead + PLACE_LEAST);
                let tag = line(ui, &text, small, p.text_2, if below { room } else { left });
                (name, Some(tag), below)
            }
            None => {
                let tag = row.tag.map(|t| line(ui, t, small, p.text_2, room));
                let beside = tag.as_ref().map_or(0.0, |t| t.size().x + 6.0);
                let below = tag.is_some() && room - beside < NAME_LEAST;
                let name = line(ui, &row.name, strong.clone(), p.text, if below { room } else { room - beside });
                (name, tag, below)
            }
        };
        let stacked = if below { name.size().y + tag.as_ref().map_or(0.0, |t| t.size().y) + 6.0 } else { 0.0 };
        let height = d.pick(48.0_f32, 30.0, 28.0).max(stacked);

        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let response = ui.interact(rect, row.id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &row.label));
        ui.ctx().accesskit_node_builder(row.id, |n| n.set_expanded(row.open));
        let painter = ui.painter();
        if response.hovered() {
            painter.add(epaint::RectShape::filled(rect, 6.0, p.card));
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        painter.hline(rect.left() + pad..=rect.right(), rect.bottom() - 0.5, Stroke::new(1.0, p.border));
        let mid = rect.center().y;
        let put = |galley: Arc<egui::Galley>, x: f32, mid: f32| {
            painter.galley(pos2(x, mid - galley.size().y / 2.0), galley, p.text);
        };
        if let Some(up) = row.up {
            mark(painter, pos2(rect.left() + pad + indent + MARK / 2.0, mid), up, if up { p.blue } else { p.teal });
        }
        let x = rect.left() + name_from + indent;
        match tag {
            Some(tag) if below => {
                let top = mid - (name.size().y + tag.size().y) / 2.0;
                let under = top + name.size().y;
                painter.galley(pos2(x, top), name, p.text);
                painter.galley(pos2(x, under), tag, p.text_2);
            }
            tag => {
                let after = x + name.size().x + 6.0;
                put(name, x, mid);
                if let Some(tag) = tag {
                    put(tag, after, mid);
                }
            }
        }
        if !row.size.is_empty() {
            let size = line(ui, &row.size, strong, p.text, column);
            let at = rect.left() + size_right - size.size().x;
            put(size, at, mid);
        }
        chevron(painter, pos2(rect.right() - chevron_width / 2.0, mid), row.open, p.text_2);
        if let (Some((share, outlined)), true, Some(up)) = (row.bar, with_bar, row.up) {
            let from = rect.left() + name_end + 12.0;
            let to = rect.left() + size_right - column - 12.0;
            if to > from {
                let track = Rect::from_min_max(pos2(from, mid - 6.0), pos2(to, mid + 6.0));
                painter.rect_filled(track, 6.0, p.track);
                let mut filled = track;
                filled.set_width((track.width() * share.min(1.0)).max(4.0));
                let colour = if up { p.blue } else { p.teal };
                if outlined {
                    painter.rect_stroke(filled, 6.0, Stroke::new(1.5, colour), StrokeKind::Inside);
                } else {
                    painter.rect_filled(filled, 6.0, colour);
                }
            }
        }
        focus_ring(ui, &response);
        // Once, so that the wheel stays free to move the list away from it.
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        if response.clicked() {
            match row.act {
                Act::Detail(group, i) => {
                    self.open = (self.open != Some((group, i))).then_some((group, i));
                    self.reveal = self.open.is_some();
                }
                Act::More(Group::Grew) => self.more_grew = !self.more_grew,
                Act::More(_) => self.more_shrank = !self.more_shrank,
                Act::Files => self.files = !self.files,
            }
            ui.ctx().request_repaint();
        }
    }
}

/// The folder a path is in, as a row says it: its parent's last part, or the drive. None for a
/// path of one part.
fn place(lang: Lang, path: &str) -> Option<String> {
    let (above, _) = path.trim_end_matches(['\\', '/']).rsplit_once(['\\', '/'])?;
    let above = above.trim_end_matches(['\\', '/']);
    let parent = match above.rsplit_once(['\\', '/']) {
        Some((_, last)) => last.to_string(),
        None if above.ends_with(':') => format!("{above}\\"),
        None => above.to_string(),
    };
    (!parent.is_empty()).then(|| lang.fmt(Msg::AppGrowthIn, &[("name", &shown_path(&parent))]))
}

/// A line that only opens more lines.
fn opener(id: egui::Id, name: String, open: bool, act: Act) -> Row {
    Row { id, label: name.clone(), name, tag: None, place: None, size: String::new(), up: None, bar: None, open, indent: false, act }
}

/// The triangle that says which way a row went.
fn mark(painter: &egui::Painter, centre: egui::Pos2, up: bool, colour: Color32) {
    let tip = if up { -4.0 } else { 4.0 };
    let points = vec![centre + vec2(0.0, tip), centre + vec2(5.0, -tip), centre + vec2(-5.0, -tip)];
    painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
}

/// The size a row says: signed, but for a file that is new among the largest, of which only its
/// size now is known.
fn size_of(item: &Item) -> String {
    if item.file && item.change == Change::New {
        fmt::bytes(item.new)
    } else {
        signed(item.delta)
    }
}

fn title(lang: Lang, delta: i64) -> String {
    if delta.unsigned_abs() < DiffOptions::default().min_bytes {
        return lang.t(Msg::AppGrowthTitleSame).into();
    }
    let msg = if delta > 0 { Msg::AppGrowthTitleMore } else { Msg::AppGrowthTitleLess };
    lang.fmt(msg, &[("size", &fmt::bytes(delta.unsigned_abs()))])
}

fn lead(lang: Lang, diff: &Diff, listed: &Listed) -> String {
    if listed.grew.is_empty() && listed.shrank.is_empty() {
        return lang.fmt(Msg::AppGrowthNothing, &[("min", &fmt::bytes(diff.min_bytes))]);
    }
    let since = lang.fmt(Msg::AppGrowthSince, &[("from", &when(&diff.from.created))]);
    match listed.grew.iter().find_map(|i| i.path.as_deref()) {
        Some(path) => {
            let mut name = shown_path(short(path));
            if let Some(place) = place(lang, path) {
                name = format!("{name}, {place},");
            }
            format!("{since} {}", lang.fmt(Msg::AppGrowthMost, &[("name", &name)]))
        }
        None => since,
    }
}

/// A snapshot's time, `2030-01-02T03:04:05Z`, as `2030-01-02 03:04 UTC`.
fn when(created: &str) -> String {
    match (created.get(..10), created.get(11..16)) {
        (Some(day), Some(time)) if created.ends_with('Z') => format!("{day} {time} UTC"),
        _ => created.to_string(),
    }
}

/// The sign is always written; the minus is the fonts' own.
fn signed(delta: i64) -> String {
    let sign = if delta < 0 { "\u{2212}" } else { "+" };
    format!("{sign}{}", fmt::bytes(delta.unsigned_abs()))
}

#[cfg(test)]
#[path = "growth_tests.rs"]
mod tests;
