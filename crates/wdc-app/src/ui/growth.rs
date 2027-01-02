//! "What grew?": the difference with the scan before, as a finding and one row for each kind of
//! thing that grew or shrank. `core/growth.rs` computes what is listed; this file draws it, in the
//! language of the request's screens.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{self, accesskit::Role, pos2, vec2, Color32, Rect, Ui, WidgetInfo};

use wdc_core::diff::{Change, Diff, DiffOptions};
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::kit::text::title;
use super::kit::widgets::{above_opened, cap_middle, focus_ring, share_bar, trend, Button, Kind};
use super::kit::{motion, Density, Icon, Palette, Text};
use super::list::{button, ends, opener, several, toggled};
use super::shared::item_words;
use super::space::short;
use crate::core::growth::{date, listed, not_enough, Clock, Item, Listed};
use crate::core::notice::shown_path;
use crate::core::AppCore;

/// Under this height the whole page scrolls.
const SHORT: f32 = 220.0;

/// Rows of a group before "{n} more".
const SHOWN: usize = 6;

/// The width of a row's bar.
const BAR: f32 = 160.0;
/// The narrowest list that still draws it.
const BAR_FROM: f32 = 700.0;

/// The side of a row's tile, small enough that its mark is not lost in it.
fn tile_side(d: Density) -> f32 {
    d.pick(32.0, 28.0, 0.0)
}

/// How far a folder inside another of its row stands in.
const STEP: f32 = 16.0;

/// The groups of the list.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Group {
    Grew,
    Shrank,
    Files,
}

#[derive(Default)]
pub(super) struct Screen {
    /// The comparison the state below is about, and what is listed of it.
    known: Option<(Arc<Diff>, Arc<Listed>)>,
    /// The rows of it that read the same as another: the end of each one's path that does not.
    apart: Arc<Apart>,
    /// What its date is told by.
    clock: Clock,
    /// Which comparison this is, for the clocks of its motion.
    showing: u64,
    /// The row whose detail is open.
    open: Option<(Group, usize)>,
    /// The groups whose rows past the first ones are shown.
    more_grew: bool,
    more_shrank: bool,
    files: bool,
    /// The error whose details are open or closed, and whether they are open.
    error: Option<String>,
    details: bool,
    /// A scan was running in the last frame without a comparison.
    scanning: bool,
    /// The detail has just been opened: scroll to it.
    reveal: bool,
    /// The list starts at its top again.
    to_top: bool,
    /// The line of the list that has been brought into sight for its focus.
    followed: Option<egui::Id>,
}

/// What one frame says.
enum Page {
    /// There is nothing to compare: a title, a line and the button that scans.
    None { title: Msg, error: Option<String>, scanning: bool },
    Changes { diff: Arc<Diff>, listed: Arc<Listed> },
}

/// What the rows of one frame are drawn by.
struct Entry {
    d: Density,
    moving: bool,
    /// The width of the sizes.
    column: f32,
    /// How far the bars have grown.
    grown: f32,
    /// The clock the rows come in by.
    came: egui::Id,
    /// The next row's place among them.
    place: usize,
}

/// What a row says.
struct Said {
    name: String,
    sentence: String,
    size: String,
    /// The trend points up.
    up: bool,
    /// The bar's share of its track, and whether it is only an outline.
    bar: Option<(f32, bool)>,
    /// There is something to show under it.
    opens: bool,
    /// Its accessible name.
    label: String,
}

impl Screen {
    pub(in crate::ui) const OWNS_TITLE: bool = true;

    pub(super) fn show(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>) {
        let window = ui.ctx().viewport_rect().size();
        let d = Density::of(window.x, window.y);
        let page = self.page(core);
        let moving = core.platform.read().motion();
        // Beside the scroll bar, shown or not, so that the sizes stay where they are.
        let (inner, outer) = super::list_widths(ui);
        ui.scope(|ui| {
            let whole = d == Density::Tiny || ui.available_height() < SHORT;
            let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("growth");
            if std::mem::take(&mut self.to_top) {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            if !whole {
                ui.scope(|ui| {
                    ui.set_max_width(inner);
                    self.head(ui, lang, core, d, &page);
                });
                ui.add_space(d.pick(14.0, 8.0, 4.0));
            }
            ui.set_max_width(outer);
            super::kit::scroll(ui, scroll, |ui| {
                ui.set_max_width(inner);
                if whole {
                    self.head(ui, lang, core, d, &page);
                    ui.add_space(d.pick(14.0, 8.0, 4.0));
                }
                if let Page::Changes { diff, listed } = &page {
                    self.list(ui, lang, core, d, moving, diff, listed);
                }
                ui.add_space(4.0);
            });
        });
    }

    /// Reads the shared state and says what this frame shows.
    fn page(&mut self, core: &Arc<AppCore>) -> Page {
        let (diff, show, clock, scanning) = {
            let mut s = core.shared.lock().unwrap();
            (s.growth.diff.clone(), s.growth.show.take(), s.growth.clock, s.space.scanning.is_some())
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
                // Closed for another error, and by a new scan.
                let started = scanning && !std::mem::replace(&mut self.scanning, scanning);
                self.scanning = scanning;
                if self.error != error || started {
                    (self.error, self.details) = (error.clone(), false);
                }
                return Page::None { title, error, scanning };
            }
        };
        if !self.known.as_ref().is_some_and(|(k, _)| Arc::ptr_eq(k, &diff)) {
            let made = Arc::new(listed(&diff, core.data_dir()));
            let clock = clock.unwrap_or_else(|| Clock::at(&diff.from.created));
            let apart = Arc::new(apart(&made));
            *self = Screen { known: Some((diff.clone(), made)), apart, clock, showing: self.showing + 1, to_top: true, ..Default::default() };
        }
        let listed = self.known.as_ref().map(|k| k.1.clone()).unwrap_or_default();
        if let Some(path) = show {
            for (group, items) in [(Group::Grew, &listed.grew), (Group::Shrank, &listed.shrank), (Group::Files, &listed.files)] {
                if let Some(i) = items.iter().position(|item| item.folders.iter().any(|f| f.path == path)) {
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
        ui.spacing_mut().item_spacing.y = d.pick(6.0, 3.0, 2.0);
        match page {
            Page::None { title: said, error, scanning } => {
                title(ui, d, lang.t(*said), Default::default());
                line(ui, d, Text::Undo, p.text_2, lang.t(Msg::AppGrowthNone));
                ui.add_space(d.pick(14.0, 8.0, 4.0));
                let mut button = Button::new(Kind::Primary, Icon::Disk, lang.t(Msg::AppScan), d);
                button.large = true;
                let size = button.measure(ui, ui.available_width());
                button.size = Some(vec2(size.x.min(ui.available_width()), size.y));
                if ui.add_enabled(!scanning, button).clicked() {
                    core.start_human_scan(false);
                }
                if let Some(error) = error {
                    ui.add_space(d.pick(14.0, 8.0, 4.0));
                    let id = egui::Id::unique("growth-details");
                    if opener(ui, d, id, lang.t(Msg::AppDetails), &mut self.details) {
                        line(ui, d, Text::Open, p.text_2, &shown_path(error));
                    }
                }
            }
            Page::Changes { diff, listed } => {
                title(ui, d, &finding(lang, diff.delta_bytes), Default::default());
                // "No folder changed" only where nothing at all is listed: a large file or a count
                // of folders not shown would make it untrue.
                let rows = !listed.grew.is_empty() || !listed.shrank.is_empty();
                let under = if !rows && listed.files.is_empty() && diff.more == 0 {
                    lang.fmt(Msg::AppGrowthNothing, &[("min", &fmt::bytes(lang, diff.min_bytes))])
                } else {
                    let from = date(lang, &diff.from.created, self.clock.offset_minutes, self.clock.year);
                    lang.fmt(Msg::AppGrowthSince, &[("date", &shown_path(&from))])
                };
                line(ui, d, Text::Undo, p.text_2, &under);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn list(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, d: Density, moving: bool, diff: &Diff, listed: &Listed) {
        let p = Palette::of(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        // One width for every size, so that they and the bars line up.
        let all = listed.grew.iter().chain(&listed.shrank).chain(&listed.files);
        let column = all.fold(0.0_f32, |widest, item| {
            widest.max(ui.painter().layout_no_wrap(size_of(lang, item), Text::Size.font(d), p.text).size().x.ceil())
        });
        let grown = motion::progress(ui, egui::Id::unique(("growth-grow", self.showing)), moving, motion::GROW);
        let came = egui::Id::unique(("growth-enter", self.showing));
        let both = !listed.grew.is_empty() && !listed.shrank.is_empty();
        let mut entry = Entry { d, moving, column, grown, came, place: 0 };
        for (group, items, text) in
            [(Group::Grew, &listed.grew, Msg::AppGrowthUp), (Group::Shrank, &listed.shrank, Msg::AppGrowthDown)]
        {
            if items.is_empty() {
                continue;
            }
            if both {
                ui.add_space(d.pick(14.0, 8.0, 4.0));
                line(ui, d, Text::Section, p.text, lang.t(text));
                ui.add_space(2.0);
            }
            for (i, item) in items.iter().enumerate() {
                if i == SHOWN {
                    let mut open = if group == Group::Grew { self.more_grew } else { self.more_shrank };
                    let name = if open {
                        lang.t(Msg::AppGrowthFewer).to_string()
                    } else {
                        lang.fmt(Msg::AppGrowthHidden, &[("n", &fmt::count(lang, (items.len() - SHOWN) as u64))])
                    };
                    self.fold(ui, d, egui::Id::unique(("growth-more", group as u8)), &name, &mut open);
                    match group {
                        Group::Grew => self.more_grew = open,
                        _ => self.more_shrank = open,
                    }
                    if !open {
                        break;
                    }
                }
                self.entry(ui, lang, core, &mut entry, group, i, listed.scale, item);
            }
        }
        if !listed.files.is_empty() {
            let id = egui::Id::unique("growth-files");
            let mut open = self.files;
            self.fold(ui, d, id, lang.t(Msg::AppGrowthFiles), &mut open);
            self.files = open;
            if open {
                for (i, item) in listed.files.iter().enumerate() {
                    self.entry(ui, lang, core, &mut entry, Group::Files, i, listed.scale, item);
                }
            }
        }
        if diff.more > 0 {
            let more = match diff.more {
                1 => lang.t(Msg::AppGrowthMoreOne).to_string(),
                n => lang.fmt(Msg::AppGrowthMore, &[("n", &fmt::count(lang, n as u64))]),
            };
            super::approval::separator(ui, p.border);
            ui.add_space(d.pick(10.0, 6.0, 3.0));
            line(ui, d, Text::Line, p.text_2, &more);
        }
    }

    /// A row that comes in, and under it its detail when it is open.
    #[allow(clippy::too_many_arguments)]
    fn entry(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, how: &mut Entry, group: Group, i: usize, scale: u64, item: &Item) {
        let said = said(lang, item, scale, self.apart.get(&(group, i)).map(String::as_str));
        motion::enter(ui, how.came, how.place, how.moving, |ui| self.row(ui, how.d, how.column, how.grown, group, i, &said));
        how.place += 1;
        if self.open == Some((group, i)) {
            self.detail(ui, lang, core, how.d, item);
        }
    }

    /// Keeps what has just taken the focus in sight with a row's height on each side, so that
    /// Tab goes on to its neighbours: only what is in sight takes it.
    fn follow(&mut self, ui: &Ui, id: egui::Id, rect: Rect) {
        if !ui.memory(|m| m.has_focus(id)) {
            return;
        }
        // Once, so that the wheel stays free to move the list away from it.
        if self.followed != Some(id) {
            self.followed = Some(id);
            ui.scroll_to_rect(rect.expand2(vec2(0.0, rect.height())), None);
            ui.ctx().request_repaint();
        }
    }

    /// A line that opens in place, followed like a row.
    fn fold(&mut self, ui: &mut Ui, d: Density, id: egui::Id, label: &str, open: &mut bool) {
        let top = ui.cursor().top();
        opener(ui, d, id, label, open);
        let across = ui.max_rect().x_range();
        self.follow(ui, id, Rect::from_x_y_ranges(across, top..=ui.cursor().top()));
    }

    /// A row under a hairline: trend, name over its sentence, bar, size and chevron.
    #[allow(clippy::too_many_arguments)]
    fn row(&mut self, ui: &mut Ui, d: Density, column: f32, grown: f32, group: Group, i: usize, said: &Said) {
        let p = Palette::of(ui);
        super::approval::separator(ui, p.border);
        let width = ui.available_width();
        let tile = tile_side(d);
        let gap = d.pick(12.0_f32, 8.0, 6.0);
        let chevron = d.pick(16.0_f32, 14.0, 12.0);
        let pad = d.pick(10.0_f32, 7.0, 3.0);
        let between = d.pick(5.0_f32, 3.0, 1.0);
        let text_x = if tile > 0.0 { tile + gap } else { 0.0 };
        let size_right = width - chevron - gap;
        // The bar goes first where the assistant narrows the page.
        let bar = if d == Density::Regular && width >= BAR_FROM { BAR } else { 0.0 };
        let bar_x = size_right - column - gap - bar;
        let room = if bar > 0.0 { bar_x - gap - text_x } else { bar_x - text_x };
        let name = one(ui, &said.name, Text::Name.font(d), p.text, room);
        // The sentence may run under the bar and the size, which stand level with the name.
        let sentence = one(ui, &said.sentence, Text::Line.font(d), p.text_2, width - text_x - gap - chevron);
        let texts = name.size().y + between + sentence.size().y;
        let head = texts.max(tile).ceil();
        let (rect, _) = ui.allocate_exact_size(vec2(width, pad + head + pad), egui::Sense::hover());
        let id = egui::Id::unique(("growth-row", group as u8, i));
        let open = self.open == Some((group, i));
        let response = if said.opens {
            button(ui, id, rect, open, &said.label)
        } else {
            let response = ui.interact(rect, id, egui::Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said.label));
            response
        };
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            if said.opens && response.hovered() {
                painter.rect_filled(rect, d.pick(10.0, 8.0, 6.0), p.card);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let top = rect.top() + pad;
            let first = top + ((head - texts) / 2.0).floor().max(0.0);
            let level = first + cap_middle(painter, Text::Name.font(d));
            let colour = if said.up { p.blue } else { p.teal };
            if tile > 0.0 {
                let at = Rect::from_min_size(pos2(rect.left(), top + ((head - tile) / 2.0).floor()), vec2(tile, tile));
                painter.rect_filled(at, d.pick(10.0, 8.0, 6.0), p.raised);
                trend(painter, at.center(), said.up, colour);
            }
            let x = rect.left() + text_x;
            let under = first + name.size().y + between;
            painter.galley(pos2(x, first), name, p.text);
            painter.galley(pos2(x, under), sentence, p.text_2);
            let size = painter.layout_no_wrap(said.size.clone(), Text::Size.font(d), p.text);
            let at = pos2(rect.left() + size_right - size.size().x, level - cap_middle(painter, Text::Size.font(d)));
            painter.galley(at, size, p.text);
            if let Some((share, outlined)) = said.bar.filter(|_| bar > 0.0) {
                let track = Rect::from_min_size(pos2(rect.left() + bar_x, level - 6.0), vec2(bar, 12.0));
                share_bar(painter, &p, track, share * grown, colour, outlined);
            }
            if said.opens {
                let mark = if open { Icon::ChevronDown } else { Icon::ChevronRight };
                mark.paint(painter, pos2(rect.right() - chevron / 2.0, level), chevron, p.text_3);
            }
            focus_ring(ui, &response);
        }
        self.follow(ui, id, rect);
        if said.opens && toggled(ui, &response, id, rect) {
            self.open = (!open).then_some((group, i));
            self.reveal = !open;
            ui.ctx().request_repaint();
        }
    }

    /// What is under the open row: where its folders are, and for one folder what it held and
    /// the button that explains it.
    fn detail(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, d: Density, item: &Item) {
        let p = Palette::of(ui);
        let width = ui.available_width();
        let tile = tile_side(d);
        let gap = d.pick(12.0_f32, 8.0, 6.0);
        let text_x = if tile > 0.0 { tile + gap } else { 0.0 };
        // Where the row's own size ends.
        let aside = d.pick(16.0_f32, 14.0, 12.0) + gap;
        let base = egui::Id::unique(("growth-detail", self.showing));
        let shown = ui.scope(|ui| {
            ui.add_space(above_opened(d));
            let several = item.folders.len() > 1;
            let mut n = 0;
            let mut put = |ui: &mut Ui, step: f32, text: &str, font: egui::FontId, colour: Color32, figures: &[(String, Text)]| {
                let figures: Vec<_> = figures
                    .iter()
                    .map(|(t, style)| {
                        let colour = if *style == Text::OpenStrong { p.text } else { p.text_2 };
                        ui.painter().layout_no_wrap(t.clone(), style.font(d), colour)
                    })
                    .collect();
                let beside: f32 = figures.iter().map(|g| g.size().x + gap).sum();
                let beside = if figures.is_empty() { 0.0 } else { beside + aside };
                let wide = (width - text_x - step - beside).max(1.0);
                let galley = ui.painter().layout(text.to_string(), font, colour, wide);
                let high = figures.iter().fold(galley.size().y, |high, g| high.max(g.size().y));
                let (at, _) = ui.allocate_exact_size(vec2(width, high.ceil() + 4.0), egui::Sense::hover());
                n += 1;
                say(ui, base.with(n), pos2(at.left() + text_x + step, at.top()), galley);
                let mut right = at.right() - aside;
                for (k, figure) in figures.into_iter().enumerate().rev() {
                    right -= figure.size().x;
                    say(ui, base.with((n, k)), pos2(right, at.top()), figure);
                    right -= gap;
                }
            };
            for folder in &item.folders {
                let step = folder.depth as f32 * d.pick(STEP, STEP, STEP / 2.0);
                let mut figures = Vec::new();
                if several {
                    match folder.change {
                        Change::New => figures.push((lang.t(Msg::AppGrowthNew).to_string(), Text::Open)),
                        Change::Removed => figures.push((lang.t(Msg::AppGrowthRemoved).to_string(), Text::Open)),
                        Change::Grown | Change::Shrunk => {}
                    }
                    figures.push((fmt::signed(lang, folder.delta), Text::OpenStrong));
                }
                put(ui, step, &shown_path(&folder.path), Text::OpenPath.font(d), p.text, &figures);
                if folder.depth > 0 {
                    put(ui, step, lang.t(Msg::AppGrowthInside), Text::Open.font(d), p.text_2, &[]);
                }
            }
            let new_file = item.file && item.change == Change::New;
            if !new_file && (item.old > 0 || item.new > 0) {
                let [old, new] = [item.old, item.new].map(|b| fmt::bytes(lang, b));
                let text = lang.fmt(Msg::AppGrowthBeforeNow, &[("old", &old), ("new", &new)]);
                put(ui, 0.0, &text, Text::Open.font(d), p.text_2, &[]);
            }
            if item.holds {
                put(ui, 0.0, lang.t(Msg::AppGrowthNested), Text::Open.font(d), p.text_2, &[]);
            }
            // Of several folders none is the one; a file is no folder, and what was removed is
            // not there to be explained.
            let one = item.path().filter(|_| !several && !item.file && item.change != Change::Removed);
            if let Some(path) = one {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(text_x);
                    let mut button = Button::new(Kind::Secondary, Icon::Help, lang.t(Msg::AppSpaceWhat), d);
                    button.large = true;
                    let size = button.measure(ui, ui.available_width());
                    button.size = Some(vec2(size.x.min(ui.available_width()), size.y));
                    if ui.add(button).clicked() {
                        core.start_explain(path.to_string());
                    }
                });
            }
            ui.add_space(d.pick(10.0, 7.0, 3.0));
        });
        if std::mem::take(&mut self.reveal) {
            ui.scroll_to_rect(shown.response.rect, None);
        }
    }
}

/// A line of its own that wraps.
fn line(ui: &mut Ui, d: Density, style: Text, colour: Color32, text: &str) {
    ui.add(egui::Label::new(style.rich(d, text).color(colour)).wrap().selectable(false));
}

/// `text` on one line `width` wide, cut with an ellipsis: the row's name holds it whole.
fn one(ui: &Ui, text: &str, font: egui::FontId, colour: Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, colour);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.0));
    ui.painter().layout_job(job)
}

/// Paints a text at `at` and tells assistive technology of it.
fn say(ui: &Ui, id: egui::Id, at: egui::Pos2, galley: Arc<egui::Galley>) {
    let rect = Rect::from_min_size(at, galley.size());
    let said = galley.job.text.clone();
    let response = ui.interact(rect, id, egui::Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
    if ui.is_rect_visible(rect) {
        ui.painter().galley(at, galley, Color32::PLACEHOLDER);
    }
}

/// The last part of the path's parent, or the drive. None for a path of one part.
fn parent(path: &str) -> Option<String> {
    let (above, _) = path.trim_end_matches(['\\', '/']).rsplit_once(['\\', '/'])?;
    let above = above.trim_end_matches(['\\', '/']);
    let parent = match above.rsplit_once(['\\', '/']) {
        Some((_, last)) => last.to_string(),
        None if above.ends_with(':') => format!("{above}\\"),
        None => above.to_string(),
    };
    (!parent.is_empty()).then(|| shown_path(&parent))
}

/// For a row, by its group and place, the longer end of its path.
type Apart = HashMap<(Group, usize), String>;

/// The rows of one folder or file whose name and sentence are another's too, whatever their sizes
/// and across the three groups. The words are compared in English: which rows are alike does not
/// depend on the language.
fn apart(listed: &Listed) -> Apart {
    let (mut at, mut alike, mut paths) = (Vec::new(), Vec::new(), Vec::new());
    for (group, items) in [(Group::Grew, &listed.grew), (Group::Shrank, &listed.shrank), (Group::Files, &listed.files)] {
        for (i, item) in items.iter().enumerate() {
            let Some(path) = item.path().filter(|_| item.folders.len() == 1) else { continue };
            let said = said(Lang::En, item, listed.scale, None);
            at.push((group, i));
            alike.push(format!("{}\n{}", said.name, said.sentence));
            paths.push(path);
        }
    }
    let named: Vec<(&str, &str, bool)> = alike.iter().zip(&paths).map(|(words, path)| (words.as_str(), *path, false)).collect();
    at.into_iter().zip(ends(&named)).filter_map(|(at, end)| Some((at, end?))).collect()
}

/// What the row of a change says, its bar against the largest change `scale`. `longer` is the end
/// of its path that tells it from a row that would read the same.
fn said(lang: Lang, item: &Item, scale: u64, longer: Option<&str>) -> Said {
    let up = matches!(item.change, Change::New | Change::Grown);
    let last = item.path().map(|path| shown_path(short(path)));
    let new_file = item.file && item.change == Change::New;
    let above = longer.and_then(|end| end.rsplit_once('\\')).map(|(above, _)| {
        shown_path(&if above.ends_with(':') { format!("{above}\\") } else { above.to_string() })
    });
    let above = above.or_else(|| item.path().and_then(parent));
    let words = item.rule.as_deref().and_then(|id| item_words(lang, id).map(|(name, _)| (id, name)));
    // A message about the folder it is in, or `alone` for a path of one part.
    let within = |msg: Msg, alone: &str| match &above {
        Some(above) => lang.fmt(msg, &[("parent", above), ("folder", last.as_deref().unwrap_or_default())]),
        None => alone.to_string(),
    };
    let (name, sentence) = match (&last, words) {
        (None, _) => {
            let what = if up { Msg::AppGrowthMovedThere } else { Msg::AppGrowthLeft };
            (lang.t(Msg::AppGrowthQuarantine).to_string(), lang.t(what).to_string())
        }
        (Some(_), Some((id, name))) if item.folders.len() > 1 => {
            let msg = match item.change {
                Change::New => Msg::AppGrowthNewFolders,
                Change::Removed => Msg::AppGrowthRemovedFolders,
                Change::Grown | Change::Shrunk => Msg::AppGrowthFolders,
            };
            let n = fmt::count(lang, item.folders.len() as u64);
            (several(lang, id).unwrap_or(name), lang.fmt(msg, &[("n", &n)]))
        }
        (Some(last), Some((_, name))) => {
            let sentence = match item.change {
                Change::New => within(Msg::AppGrowthRuleNewIn, &format!("{}: {last}", lang.t(Msg::AppGrowthNewAlone))),
                Change::Removed => within(Msg::AppGrowthRuleRemovedFrom, &format!("{}: {last}", lang.t(Msg::AppGrowthRemovedAlone))),
                Change::Grown | Change::Shrunk => within(Msg::AppGrowthRuleIn, last),
            };
            (name, sentence)
        }
        (Some(last), None) => {
            let sentence = match item.change {
                _ if new_file => lang.t(Msg::AppGrowthNewFile).to_string(),
                Change::New => within(Msg::AppGrowthNewIn, lang.t(Msg::AppGrowthNewAlone)),
                Change::Removed => within(Msg::AppGrowthRemovedFrom, lang.t(Msg::AppGrowthRemovedAlone)),
                Change::Grown | Change::Shrunk => within(Msg::AppGrowthInParent, ""),
            };
            // Its sentence names no folder: the longer end stands for the name.
            (longer.filter(|_| new_file).map_or_else(|| last.clone(), shown_path), sentence)
        }
    };
    let size = size_of(lang, item);
    let mut label = vec![name.clone()];
    // Of a new large file the sentence does not say where it is.
    if new_file && longer.is_none() {
        label.extend(above.as_ref().map(|_| within(Msg::AppGrowthInParent, "")));
    }
    label.push(sentence.clone());
    match item.change {
        Change::Grown => label.push(lang.t(Msg::AppGrowthGrown).to_string()),
        Change::Shrunk => label.push(lang.t(Msg::AppGrowthShrunk).to_string()),
        Change::New | Change::Removed => {}
    }
    label.push(size.clone());
    label.retain(|part| !part.is_empty());
    let share = (item.delta.unsigned_abs() as f64 / scale.max(1) as f64) as f32;
    let bar = (!new_file).then_some((share, item.change == Change::Removed));
    // The quarantine's row has no folders: without its two sizes there is nothing under it.
    let opens = !item.folders.is_empty() || item.old > 0 || item.new > 0;
    Said { name, sentence, size, up, bar, opens, label: label.join(", ") }
}

/// The size a row says: signed, but for a file that is new among the largest, of which only its
/// size now is known.
fn size_of(lang: Lang, item: &Item) -> String {
    if item.file && item.change == Change::New {
        fmt::bytes(lang, item.new)
    } else {
        fmt::signed(lang, item.delta)
    }
}

/// The title: by how much the whole grew or shrank since the last scan.
fn finding(lang: Lang, delta: i64) -> String {
    if delta.unsigned_abs() < DiffOptions::default().min_bytes {
        return lang.t(Msg::AppGrowthTitleSame).into();
    }
    let msg = if delta > 0 { Msg::AppGrowthTitleMore } else { Msg::AppGrowthTitleLess };
    lang.fmt(msg, &[("size", &fmt::bytes(lang, delta.unsigned_abs()))])
}

#[cfg(test)]
#[path = "growth_tests.rs"]
mod tests;
