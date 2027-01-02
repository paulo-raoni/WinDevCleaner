//! "Where is my space?": the disk ring at the left and, at the right, what it says, one row for
//! each folder, the largest first, and what to do next. A running scan fills both, folder by
//! folder, and a folder keeps its colour from the scan to its result.
//!
//! `core/space.rs` computes what is listed; this file draws it, with the kit's ring.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use eframe::egui::{
    self, accesskit::Role, pos2, text::LayoutJob, vec2, Align, Color32, FontId, Layout, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
    UiBuilder, WidgetInfo,
};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::Entry;
use wdc_core::scan::{ScanReport, NO_PARENT};

use super::approval::{self, PLATE, RING};
use super::ask::{self, Balloon};
use super::kit::disk::{self, Choices, Key, Pace, Ring};
use super::kit::motion;
use super::kit::text::{shortened, TitleOptions};
use super::kit::widgets::{focus_ring, share_bar, Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use super::list;
use super::system::rows::SHARE_FROM;
use crate::core::notice::{shown_name, shown_path};
use crate::core::space::{self, Aside, Disk, EntryKind, Item, Level, Places, Reading, Remembered, Segment};
use crate::core::{AppCore, Loaded, ScanBy, ScanProgress, View};

/// How far under the first run's words its button stands.
const UNDER_LEAD: f32 = 20.0;

/// Under this height the whole page scrolls.
const SHORT: f32 = 220.0;

/// Entries listed under "Other items" before "... and N more".
const MAX_CHILDREN: usize = 300;

/// How far a row's highlight reaches left of what is in it.
const REACH: f32 = 6.0;

/// The square of the ring in a smaller window, and its column. Where the margin is narrower than
/// its glow, the square stays in the window and the plate starts a little inside the edge.
const SMALL_RING: f32 = 180.0;
const SMALL_COLUMN: f32 = 190.0;
/// What the page keeps beside the ring before the ring gives way, where the assistant narrows it:
/// at Regular the ring shrinks to the small one, at Compact it goes.
const BESIDE: f32 = 440.0;
const LEAST_WITH_RING: f32 = 460.0;
/// The narrowest ring of Regular whose centre and caption have their long words.
const WORDS_FROM: f32 = 240.0;

/// The widest a name is beside a bar, and the narrowest a bar is drawn.
const NAME_MOST: f32 = 240.0;
const BAR_LEAST: f32 = 120.0;

/// The smallest angle the ring draws a part with (`ui/kit/disk.rs`).
const LEAST: f32 = 0.05;

#[derive(Default)]
pub(super) struct Screen {
    /// The "Scan faster" switch: off at every start, not saved.
    scan_faster: bool,
    /// The scan the state below is about.
    known: Option<Arc<ScanReport>>,
    seen_focus: u64,
    /// The folder whose contents are shown; none is the top.
    at: Option<u32>,
    /// The levels whose "Other items" is open.
    open_others: HashSet<Option<u32>>,
    /// "About this scan" is open.
    about: bool,
    /// "Where it is" is open.
    where_open: bool,
    /// What has just been opened at the foot of the list is to be scrolled to.
    reveal: bool,
    /// The list starts at its top again.
    to_top: bool,
    /// The visit to this screen whose free space and quarantine were asked for.
    entered: u64,
    computed: Option<Computed>,
    /// What gets the keyboard's focus when it is next drawn.
    focus_next: Option<Next>,
    /// The segment of the ring that the keyboard is, or would be, on.
    segment: usize,
    /// Counts the results shown: the rows and bars of each come in once.
    result: u64,
    /// Counts the scans: the ring and the colours of one go on into its result.
    epoch: u64,
    /// A scan was running when this screen was last drawn.
    running: bool,
    /// The scan that runs, or ran last, was on this screen.
    watched: bool,
    /// The result that followed a scan on this screen: its top is simply there.
    still: Option<u64>,
    /// The palette's places of the top's named folders.
    places: Places,
    /// The colours of the last results, for the next scan of the same place.
    remembered: Remembered,
    /// The number and roots of the scan looked up in them, until its result is drawn.
    looked: Option<(u64, Vec<String>)>,
    /// The result's colours are to be remembered when its top is next drawn.
    unkept: bool,
    /// The colour each part of the ring was last drawn in: a leaving one keeps it.
    tones: HashMap<Key, usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    Back,
    Row(u32),
}

/// A level with what it was computed from: a scan has many folders, so it is not made again on
/// every frame.
struct Computed {
    report: Arc<ScanReport>,
    at: Option<u32>,
    default_scope: bool,
    held: Vec<Entry>,
    left: Vec<Entry>,
    folder: Option<String>,
    level: Arc<Level>,
    segments: Arc<Vec<Segment>>,
}

/// What a click on a row does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Act {
    Open(u32),
    Others,
}

/// One line of the list.
struct Row {
    id: egui::Id,
    name: String,
    /// The size, or "reading" for the folder being read.
    size: String,
    reading: bool,
    percent: String,
    /// The bar's length, from 0 to 1.
    bar: Option<f32>,
    /// The place of its segment's colour in the palette.
    colour: Option<usize>,
    /// The ring's segment it belongs to.
    segment: Option<usize>,
    /// Pointing down when what it opens is open.
    chevron: Option<bool>,
    act: Option<Act>,
    indent: bool,
    /// A line of words alone, with no columns.
    plain: bool,
    /// Its accessible name.
    label: String,
}

impl Row {
    fn new(id: impl Hash + std::fmt::Debug, name: String) -> Row {
        Row {
            id: egui::Id::unique(("space-row", id)),
            label: name.clone(),
            name,
            size: String::new(),
            reading: false,
            percent: String::new(),
            bar: None,
            colour: None,
            segment: None,
            chevron: None,
            act: None,
            indent: false,
            plain: false,
        }
    }

    fn line(id: impl Hash + std::fmt::Debug, name: String) -> Row {
        Row { plain: true, ..Row::new(id, name) }
    }
}

/// The widths of the list's columns, decided once for all its rows.
struct Columns {
    pad: f32,
    chip: f32,
    gap: f32,
    name: f32,
    percent: f32,
    size: f32,
    chevron: f32,
    bar: bool,
}

#[derive(Default)]
enum Buttons {
    #[default]
    None,
    /// The first run's Scan, with the switch beside it.
    Scan,
    /// What can be cleaned, and scan again.
    Top,
    /// What is this folder, at this path.
    Folder(String),
}

/// A line of "About this scan": words, or a path.
enum Fact {
    Words(String),
    Path(String),
}

/// What the ring shows.
struct Picture {
    /// The parts, each with its colour's place beside it.
    list: Vec<(Key, u64)>,
    tones: Vec<usize>,
    centre: String,
    /// The words under the centre's figure, and what a compact window says of them under the
    /// ring instead.
    under: String,
    beneath: String,
    /// The accessible name of each part that can be chosen; none for a ring that is only seen.
    names: Vec<String>,
    /// What the quarantine holds, its accessible name and the line under the ring, whole and
    /// compact.
    held: Option<(u64, String, String, String)>,
    pace: Pace,
}

impl Default for Picture {
    fn default() -> Picture {
        Picture {
            list: Vec::new(),
            tones: Vec::new(),
            centre: String::new(),
            under: String::new(),
            beneath: String::new(),
            names: Vec::new(),
            held: None,
            pace: Pace::Smooth,
        }
    }
}

/// Everything one frame of the screen says.
#[derive(Default)]
struct Page {
    ring: Picture,
    /// The name of the folder that "back" leads to.
    back: Option<String>,
    title: String,
    lead: String,
    /// The lead of the smallest windows, where it is shorter.
    lead_tiny: Option<String>,
    /// The ring's figure, said under the title where there is no ring.
    figure: Option<String>,
    /// The running scan's file count, and the whole sentence that names it.
    files: Option<(String, String)>,
    /// The lead is where the scan is, its order not known.
    reading: bool,
    rows: Vec<Row>,
    /// The path of the folder shown.
    path: Option<String>,
    /// What "About this scan" holds, at the top of a result.
    about: Option<Vec<Fact>>,
    buttons: Buttons,
}

impl Screen {
    pub(in crate::ui) const OWNS_TITLE: bool = true;

    /// Draws the screen, with its balloon where it has one. Returns where the balloon was, if it
    /// was pressed.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, balloon: Option<&Balloon>) -> Option<Rect> {
        let entered = core.shared.lock().unwrap().entered;
        // Never for a screen nobody opened: an image must not depend on the machine.
        if entered != self.entered && entered > 0 {
            self.entered = entered;
            core.refresh_space();
        }
        let window = ui.ctx().viewport_rect().size();
        let d = Density::of(window.x, window.y);
        let pending = self.focus_next;
        let page = self.page(lang, core);
        let pressed = self.draw(ui, lang, core, d, page, balloon);
        // A row that was to have the focus and is not in the list: nothing waits for it.
        if matches!(pending, Some(Next::Row(_))) && self.focus_next == pending {
            self.focus_next = None;
        }
        pressed
    }

    /// A scan, or a result that no scan on this screen led to, starts the colours and the ring
    /// afresh; what is remembered of its place is then taken back.
    fn afresh(&mut self) {
        self.epoch += 1;
        self.places = Places::default();
        self.looked = None;
        self.tones.clear();
    }

    /// Reads the shared state and says what this frame shows.
    fn page(&mut self, lang: Lang, core: &Arc<AppCore>) -> Page {
        let mut s = core.shared.lock().unwrap();
        if let Some(sp) = &s.space.scanning {
            if !self.running {
                self.afresh();
            }
            (self.running, self.watched) = (true, true);
            return self.scanning_page(lang, sp, s.space.reading.as_ref());
        }
        self.running = false;
        let Some(loaded) = s.space.loaded.clone() else {
            return first_page(lang, s.space.disk.as_ref());
        };
        let default_scope = s.space.default_scope;
        let opened = space::opened(&loaded.report, default_scope);
        // A new scan starts at the top; only what happens to it later moves the view.
        if !self.known.as_ref().is_some_and(|k| Arc::ptr_eq(k, &loaded.report)) {
            self.known = Some(loaded.report.clone());
            self.result += 1;
            self.still = self.watched.then_some(self.result);
            if !std::mem::take(&mut self.watched) {
                self.afresh();
            }
            // The result of the scan looked up keeps what was recalled for it: a stopped one
            // lacks some of that scan's roots. Any other looks its own up.
            if self.looked.take().is_none_or(|(scan, _)| scan != s.space.loaded_scan) {
                self.places.recall(self.remembered.of(&loaded.report));
            }
            self.seen_focus = s.space.focus_seq;
            self.go(None);
            self.open_others.clear();
            self.about = false;
            self.focus_next = None;
        } else if s.space.focus_seq != self.seen_focus {
            self.seen_focus = s.space.focus_seq;
            match s.space.focus.filter(|&n| Some(n) != opened) {
                Some(n) => self.enter(n),
                None => self.go(None),
            }
        }
        if let Some(show) = s.space.show.take() {
            self.go(show.at);
            self.about = show.about;
            if show.others {
                self.open_others.insert(show.at);
            } else {
                self.open_others.remove(&show.at);
            }
        }
        // A node that is not of this scan.
        self.at = self.at.filter(|&n| (n as usize) < loaded.report.dirs.len());

        let fresh = self.computed.as_ref().is_some_and(|c| {
            Arc::ptr_eq(&c.report, &loaded.report)
                && (c.at, c.default_scope) == (self.at, default_scope)
                && (&c.held, &c.left, &c.folder) == (&s.space.held, &s.space.left, &s.space.quarantine)
        });
        if !fresh {
            let (held, left, folder) = (s.space.held.clone(), s.space.left.clone(), s.space.quarantine.clone());
            let aside = Aside { held: &held, left: &left, folder: folder.as_deref() };
            let level = space::level(&loaded.report, &loaded.children, &loaded.real, &aside, default_scope, self.at);
            let segments = space::segments(&level);
            self.unkept = true;
            self.computed = Some(Computed {
                report: loaded.report.clone(),
                at: self.at,
                default_scope,
                held,
                left,
                folder,
                level: Arc::new(level),
                segments: Arc::new(segments),
            });
        }
        let disk = s.space.disk.clone();
        drop(s);
        // Going back to a row that is among the other items opens them.
        if let (Some(Next::Row(n)), Some(c)) = (self.focus_next, &self.computed) {
            let among = |s: &Segment| s.others && c.level.entries[s.entries.clone()].iter().any(|e| e.node == Some(n));
            if c.segments.iter().any(among) {
                self.open_others.insert(self.at);
            }
        }
        self.loaded_page(lang, &loaded, opened, disk)
    }

    fn go(&mut self, at: Option<u32>) {
        self.at = at;
        self.to_top = true;
        self.where_open = false;
    }

    /// Opens a folder: its other items start closed.
    fn enter(&mut self, folder: u32) {
        self.open_others.remove(&Some(folder));
        self.go(Some(folder));
    }

    fn loaded_page(&mut self, lang: Lang, loaded: &Loaded, opened: Option<u32>, disk: Option<Disk>) -> Page {
        let Some(computed) = &self.computed else { return Page::default() };
        let (level, segments) = (computed.level.clone(), computed.segments.clone());
        let held = computed.held.iter().fold(0u64, |sum, e| sum.saturating_add(e.bytes_on_disk));
        let report = &loaded.report;
        let short_of = |n: u32| shown_path(short(&report.dirs[n as usize].name));
        let unread: Vec<_> = report.roots.iter().filter(|r| r.node.is_none()).collect();
        let others_open = self.open_others.contains(&self.at);

        let mut page = Page::default();
        match self.at {
            None => {
                page.title = title(lang, &level, report.cancelled);
                let size = fmt::bytes(lang, level.bytes);
                page.lead = match (report.cancelled, report.excluded.is_empty()) {
                    (true, _) => lang.fmt(Msg::AppSpaceReadUntil, &[("size", &size)]),
                    (false, true) => lang.fmt(Msg::AppSpaceSizeRead, &[("size", &size)]),
                    (false, false) => lang.fmt(Msg::AppSpaceSizeReadNotPersonal, &[("size", &size)]),
                };
                let roots = match unread.len() {
                    0 => None,
                    1 => Some(lang.t(Msg::AppSpaceUnreadOne).to_string()),
                    n => Some(lang.fmt(Msg::AppSpaceUnread, &[("n", &fmt::count(lang, n as u64))])),
                };
                if let Some(roots) = roots {
                    let stop = if page.lead.ends_with('.') { "" } else { "." };
                    page.lead = format!("{}{stop} {roots}", page.lead);
                }
                page.buttons = Buttons::Top;
            }
            Some(n) => {
                let parent = Some(report.dirs[n as usize].parent).filter(|&p| p != NO_PARENT && Some(p) != opened);
                page.back = Some(match (parent, opened) {
                    (Some(p), _) => short_of(p),
                    (None, Some(o)) if report.roots.len() == unread.len() + 1 => short_of(o),
                    _ => lang.t(Msg::AppSpaceAll).to_string(),
                });
                page.title = short_of(n);
                page.figure = Some(fmt::bytes(lang, level.bytes));
                page.path = Some(shown_path(&report.dir_path(n)));
                page.buttons = Buttons::Folder(report.dir_path(n));
            }
        }

        // The ring.
        let (centre, under, beneath) = match (self.at, disk.and_then(|d| d.free.map(|free| (d.volume, free)))) {
            (Some(_), _) => (fmt::bytes(lang, level.bytes), lang.t(Msg::AppSpaceInFolder).to_string(), String::new()),
            (None, Some((volume, free))) => {
                let under = lang.fmt(Msg::AppSpaceFreeOn, &[("volume", &shown_path(volume_name(&volume)))]);
                (fmt::bytes(lang, free), under.clone(), under)
            }
            (None, None) => {
                let read = lang.t(Msg::AppSpaceReadWord).to_string();
                (fmt::bytes(lang, level.bytes), read.clone(), read)
            }
        };
        page.ring = Picture { centre, under, beneath, ..Picture::default() };

        // The colours: of the top by folder, of a folder's contents by their order.
        let opened_path = opened.map(|o| report.dir_path(o)).unwrap_or_default();
        let by_folder = |e: &Item| match e.node {
            Some(n) => space::folder_key(&report.dir_path(n)),
            None => space::files_key(&self.at.map_or_else(|| opened_path.clone(), |n| report.dir_path(n))),
        };
        let folders: Vec<String> = segments.iter().filter(|s| !s.others).map(|s| by_folder(&level.entries[s.entries.start])).collect();
        let others = segments.iter().any(|s| s.others);
        let mut tones = match self.at {
            None => self.places.assign(&folders, others),
            Some(_) => (0..folders.len()).collect(),
        };
        // A result alone is remembered, and not that of a scan that was stopped or read nothing.
        if self.at.is_none() && std::mem::take(&mut self.unkept) && !report.cancelled && !folders.is_empty() {
            self.remembered.keep(report, &self.places);
        }
        if others {
            tones.push(if self.at.is_none() { space::SEGMENTS } else { folders.len() });
        }
        if !level.doubled {
            page.ring.list = segments
                .iter()
                .enumerate()
                .map(|(i, s)| (if s.others { Key::Rest } else { part_key(&folders[i]) }, s.bytes))
                .collect();
            page.ring.tones = tones.clone();
            if self.at.is_none() && held > 0 && !page.ring.list.is_empty() {
                let size = fmt::bytes(lang, held);
                page.ring.held = Some((
                    held,
                    lang.fmt(Msg::AppSpaceHeldName, &[("size", &size)]),
                    lang.fmt(Msg::AppSpaceAmber, &[("size", &size)]),
                    lang.fmt(Msg::AppSpaceQuarantine, &[("size", &size)]),
                ));
            }
        }

        // The list.
        let largest = level.entries.first().map_or(0, |e| e.bytes).max(1);
        let row = |e: &Item, i: usize, colour: usize| {
            let name = match e.kind {
                EntryKind::Folder => shown_path(&e.name),
                EntryKind::Files => lang.t(Msg::AppSpaceLoose).to_string(),
            };
            let mut row = Row::new((e.node, i), name);
            row.size = fmt::bytes(lang, e.bytes);
            row.colour = Some(colour);
            row.act = e.node.map(Act::Open);
            row.chevron = e.node.map(|_| false);
            if let Some(n) = e.node {
                row.id = egui::Id::unique(("space-folder", n));
            }
            if level.doubled {
                row.label = format!("{}, {}", row.name, row.size);
            } else {
                row.percent = percent(e.bytes, level.bytes);
                row.bar = Some((e.bytes as f64 / largest as f64) as f32);
                row.label = format!("{}, {}, {}", row.name, row.size, row.percent);
            }
            row
        };
        for (i, segment) in segments.iter().enumerate() {
            let at = segment.entries.start;
            if segment.others {
                let said = counted(lang, segment.entries.len() as u64, Msg::AppSpaceOtherOne, Msg::AppSpaceOther);
                let mut other = Row::new("others", said);
                other.size = fmt::bytes(lang, segment.bytes);
                (other.colour, other.segment) = (Some(tones[i]), Some(i));
                other.act = Some(Act::Others);
                other.chevron = Some(others_open);
                if level.doubled {
                    other.label = format!("{}, {}", other.name, other.size);
                } else {
                    other.percent = percent(segment.bytes, level.bytes);
                    other.bar = Some((segment.bytes as f64 / largest as f64).min(1.0) as f32);
                    other.label = format!("{}, {}, {}", other.name, other.size, other.percent);
                }
                page.ring.names.push(segment_name(lang, &other, i, segments.len()));
                page.rows.push(other);
                if others_open {
                    let below = &level.entries[segment.entries.clone()];
                    page.rows.extend(below.iter().take(MAX_CHILDREN).enumerate().map(|(k, e)| {
                        let mut row = row(e, at + k, tones[i]);
                        row.indent = true;
                        row
                    }));
                    if below.len() > MAX_CHILDREN {
                        let n = fmt::count(lang, (below.len() - MAX_CHILDREN) as u64);
                        page.rows.push(Row::line("more", lang.fmt(Msg::AppMoreItems, &[("n", &n)])));
                    }
                }
            } else {
                let mut row = row(&level.entries[at], at, tones[i]);
                row.segment = Some(i);
                page.ring.names.push(segment_name(lang, &row, i, segments.len()));
                page.rows.push(row);
            }
        }
        if level.doubled {
            page.ring.names.clear();
        }
        if self.at.is_none() {
            page.about = Some(about(lang, report));
        }
        page
    }

    /// The running scan: what is being read, what is done and how much waits.
    fn scanning_page(&mut self, lang: Lang, sp: &ScanProgress, reading: Option<&Reading>) -> Page {
        let size = fmt::bytes(lang, sp.progress.bytes_on_disk);
        let read = lang.t(Msg::AppSpaceReadWord).to_string();
        let mut page = Page {
            ring: Picture {
                list: vec![(Key::Unread, 1)],
                tones: vec![0],
                centre: size.clone(),
                under: read.clone(),
                beneath: read,
                pace: Pace::Scan,
                ..Picture::default()
            },
            title: lang.t(Msg::AppSpaceScanningTitle).into(),
            figure: Some(lang.fmt(Msg::AppSpaceSizeRead, &[("size", &size)])),
            files: Some((counted(lang, sp.progress.files, Msg::AppSpaceFileOne, Msg::AppSpaceFiles), scan_figures(lang, sp))),
            ..Page::default()
        };
        // Looked up by the scan's roots, and again where they are others: a scan can follow
        // another with no frame between. Also where no order is known, for the result.
        if let Some(reading) = reading {
            match &mut self.looked {
                Some((scan, roots)) if *roots == reading.roots => *scan = reading.scan,
                looked => {
                    self.places.recall(self.remembered.of_roots(&reading.roots));
                    *looked = Some((reading.scan, reading.roots.clone()));
                }
            }
        }
        let Some(reading) = reading.filter(|r| r.known()) else {
            let current = if sp.progress.current.is_empty() { &sp.target } else { &sp.progress.current };
            page.lead = lang.fmt(Msg::AppSpaceReadingName, &[("name", &shown_path(short(current)))]);
            page.reading = true;
            return page;
        };
        let (ready, n) = (reading.ready(), reading.folders.len());
        let counts = [("done", fmt::count(lang, ready as u64)), ("n", fmt::count(lang, n as u64))];
        let counts: Vec<(&str, &str)> = counts.iter().map(|(name, value)| (*name, value.as_str())).collect();
        let (unchanged, alone) = match n {
            1 => (Msg::AppSpaceReadyUnchangedOne, Msg::AppSpaceReadyOne),
            _ => (Msg::AppSpaceReadyUnchanged, Msg::AppSpaceReady),
        };
        page.lead = lang.fmt(unchanged, &counts);
        page.lead_tiny = Some(lang.fmt(alone, &counts));

        let done = reading.list();
        let folders: Vec<String> = done.named.iter().map(|&(f, _)| reading.folders[f].key().to_string()).collect();
        let others = done.rest > 0;
        let places = self.places.assign(&folders, others);
        let named: Vec<(Key, u64)> = done.named.iter().zip(&folders).map(|(&(_, bytes), folder)| (part_key(folder), bytes)).collect();
        page.ring.list = scan_parts(&named, done.rest, ready, n);
        // Where small parts are joined and there is no row of others, their colour is no named
        // part's that is drawn.
        let drawn: Vec<usize> =
            named.iter().zip(&places).filter(|(part, _)| page.ring.list.iter().any(|p| p.0 == part.0)).map(|(_, &p)| p).collect();
        let joined = self.places.spare(&drawn);
        page.ring.tones = page
            .ring
            .list
            .iter()
            .map(|&(key, _)| match named.iter().position(|p| p.0 == key) {
                Some(i) => places[i],
                None if others => space::SEGMENTS,
                None => joined,
            })
            .collect();

        if let Some(i) = reading.current() {
            let mut row = Row::new(("reading", i), shown_path(&reading.folders[i].name));
            row.size = lang.t(Msg::AppSpaceReading).into();
            row.reading = true;
            row.label = format!("{}, {}", row.name, row.size);
            page.rows.push(row);
        }
        let largest = done.named.iter().map(|f| f.1).max().unwrap_or(done.rest).max(1);
        let figures = |mut row: Row, bytes: u64, place: usize| {
            row.size = fmt::bytes(lang, bytes);
            row.label = lang.fmt(Msg::AppSpaceAboutSize, &[("name", &row.name), ("size", &row.size)]);
            row.bar = Some((bytes as f64 / largest as f64).min(1.0) as f32);
            row.colour = Some(place);
            row
        };
        for (&(folder, bytes), &place) in done.named.iter().zip(&places) {
            let row = Row::new(("done", folder), shown_path(&reading.folders[folder].name));
            page.rows.push(figures(row, bytes, place));
        }
        if others {
            let row = Row::new("others", lang.t(Msg::AppSpaceSmall).to_string());
            page.rows.push(figures(row, done.rest, space::SEGMENTS));
        }
        let waiting = reading.pending().len();
        if waiting > 0 {
            let said = counted(lang, waiting as u64, Msg::AppSpaceStillToReadOne, Msg::AppSpaceStillToRead);
            page.rows.push(Row::line("to-read", said));
        }
        page
    }
}

/// What "About this scan" holds.
fn about(lang: Lang, report: &ScanReport) -> Vec<Fact> {
    let t = &report.totals;
    let mut facts = vec![Fact::Words(lang.fmt(
        Msg::AppScanSummary,
        &[
            ("size", &fmt::bytes(lang, t.bytes_on_disk)),
            ("files", &counted(lang, t.files, Msg::AppSpaceFileOne, Msg::AppSpaceFiles)),
            ("dirs", &counted(lang, t.dirs, Msg::AppSpaceFolderOne, Msg::AppSpaceFolders)),
            ("secs", &fmt::seconds(lang, report.duration_ms)),
        ],
    ))];
    if !report.excluded.is_empty() {
        facts.push(Fact::Words(lang.t(Msg::AppSpacePersonal).into()));
        facts.extend(report.excluded.iter().map(|p| Fact::Path(shown_path(p))));
    }
    if t.errors > 0 {
        facts.push(Fact::Words(lang.fmt(Msg::AppSpacePlaces, &[("n", &fmt::count(lang, t.errors))])));
    }
    for r in report.roots.iter().filter(|r| r.node.is_none()) {
        facts.push(Fact::Path(shown_path(&r.path)));
        facts.push(Fact::Words(match r.is_link {
            true => lang.t(Msg::AppSpaceLink).into(),
            false => shown_path(r.error.as_deref().unwrap_or_default()),
        }));
    }
    facts
}

/// The key of the ring's part of the folder known by `folder`: the same from a scan to its
/// result.
fn part_key(folder: &str) -> Key {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    folder.hash(&mut hasher);
    Key::Part(hasher.finish())
}

/// The parts of a running scan's ring: what is done as the list has it, with the parts under the
/// kit's least angle joined to the others, and what is not read, with its share of the turn.
fn scan_parts(named: &[(Key, u64)], rest: u64, ready: usize, n: usize) -> Vec<(Key, u64)> {
    let total: f64 = named.iter().map(|p| p.1 as f64).sum::<f64>() + rest as f64;
    if ready == 0 || ready >= n || total <= 0.0 {
        return vec![(Key::Unread, 1)];
    }
    let read = std::f64::consts::TAU * ready as f64 / n as f64;
    let least = total * f64::from(LEAST) / read;
    let (mut out, small): (Vec<_>, Vec<_>) = named.iter().copied().partition(|p| p.1 as f64 >= least);
    let joined = small.iter().fold(rest, |sum, p| sum.saturating_add(p.1));
    if joined > 0 {
        out.push((Key::Rest, joined.max(least.ceil() as u64)));
    }
    let drawn: f64 = out.iter().map(|p| p.1 as f64).sum();
    out.push((Key::Unread, (drawn * (n - ready) as f64 / ready as f64).round() as u64));
    out
}

/// The last part of a folder's path.
pub(super) fn short(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['\\', '/']);
    trimmed.rsplit(['\\', '/']).next().filter(|s| !s.is_empty()).unwrap_or(path)
}

/// `C:\` as `C:`.
fn volume_name(volume: &str) -> &str {
    Some(volume.trim_end_matches(['\\', '/'])).filter(|v| !v.is_empty()).unwrap_or(volume)
}

/// The share of `bytes` in `total`: never "0%" for something.
fn percent(bytes: u64, total: u64) -> String {
    let p = bytes as f64 * 100.0 / total.max(1) as f64;
    if bytes > 0 && p < 1.0 {
        "<1%".into()
    } else {
        format!("{p:.0}%")
    }
}

/// What the level's largest entries say.
fn title(lang: Lang, level: &Level, stopped: bool) -> String {
    let name = |e: &Item| shown_path(&e.name);
    let half = |bytes: u128| bytes * 2 > u128::from(level.bytes);
    let files = |e: &Item| e.kind == EntryKind::Files;
    if stopped {
        return lang.t(Msg::AppSpaceStopped).into();
    }
    if level.doubled {
        return lang.t(Msg::AppSpaceNested).into();
    }
    match level.entries.as_slice() {
        [] => lang.t(Msg::AppSpaceNothing).into(),
        [only] if !files(only) => lang.fmt(Msg::AppSpaceAllIn, &[("name", &name(only))]),
        [a, ..] if half(u128::from(a.bytes)) => match files(a) {
            true => lang.t(Msg::AppSpaceFilesMoreThanHalf).into(),
            false => lang.fmt(Msg::AppSpaceMoreThanHalf, &[("name", &name(a))]),
        },
        [a, b, ..] if half(u128::from(a.bytes) + u128::from(b.bytes)) => match (files(a), files(b)) {
            (true, _) => lang.fmt(Msg::AppSpaceAndFilesMoreThanHalf, &[("a", &name(b))]),
            (_, true) => lang.fmt(Msg::AppSpaceAndFilesMoreThanHalf, &[("a", &name(a))]),
            _ => lang.fmt(Msg::AppSpaceTwoMoreThanHalf, &[("a", &name(a)), ("b", &name(b))]),
        },
        _ => lang.t(Msg::AppSpaceSpread).into(),
    }
}

fn segment_name(lang: Lang, row: &Row, i: usize, n: usize) -> String {
    lang.fmt(
        Msg::AppSpaceSegmentName,
        &[("name", &row.name), ("size", &row.size), ("percent", &row.percent), ("i", &(i + 1).to_string()), ("n", &n.to_string())],
    )
}

fn first_page(lang: Lang, disk: Option<&Disk>) -> Page {
    let mut ring = Picture::default();
    if let Some((volume, free)) = disk.and_then(|d| d.free.map(|free| (volume_name(&d.volume), free))) {
        ring.centre = fmt::bytes(lang, free);
        ring.under = lang.fmt(Msg::AppSpaceFreeOn, &[("volume", &shown_path(volume))]);
        ring.beneath = ring.under.clone();
    }
    Page {
        ring,
        title: lang.t(Msg::AppSpaceFirstTitle).into(),
        lead: lang.t(Msg::AppSpaceFirstLead).into(),
        buttons: Buttons::Scan,
        ..Default::default()
    }
}

/// The running scan's figures and who started it.
pub(super) fn scan_figures(lang: Lang, sp: &ScanProgress) -> String {
    let who = match &sp.by {
        ScanBy::Human => lang.t(Msg::AppHumanScan).to_string(),
        ScanBy::Agent(name) => shown_name(name),
    };
    let figures = [("files", fmt::count(lang, sp.progress.files)), ("size", fmt::bytes(lang, sp.progress.bytes_on_disk))];
    let figures: Vec<(&str, &str)> = figures.iter().map(|(name, value)| (*name, value.as_str())).collect();
    let msg = if sp.progress.files == 1 { Msg::AppScanningOne } else { Msg::AppScanning };
    format!("{} ({who})", lang.fmt(msg, &figures))
}

/// `n` of a thing: `one` for a single one, else `many` with the figure.
fn counted(lang: Lang, n: u64, one: Msg, many: Msg) -> String {
    match n {
        1 => lang.t(one).to_string(),
        n => lang.fmt(many, &[("n", &fmt::count(lang, n))]),
    }
}

// Drawing.

/// Words in at most `rows` lines of the room's width, whole in their accessible name.
fn words(ui: &mut Ui, font: FontId, colour: Color32, text: &str, rows: usize, centred: bool) -> egui::Response {
    let width = ui.available_width();
    let shown = super::kit::text::whole_sizes(ui, text, font.clone(), width);
    let mut job = LayoutJob::simple(shown.into_owned(), font, colour, width);
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    if centred {
        job.halign = Align::Center;
    }
    let galley = ui.painter().layout_job(job);
    let (rect, response) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    let at = if centred { pos2(rect.center().x, rect.top()) } else { rect.min };
    ui.painter().galley(at, galley, colour);
    response
}

/// One line of `text` at most `width` wide.
fn line(ui: &Ui, text: &str, font: FontId, colour: Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_string(), font, colour);
    job.wrap = egui::text::TextWrapping { max_width: width.max(1.0), max_rows: 1, break_anywhere: true, ..Default::default() };
    ui.painter().layout_job(job)
}

/// One line with the accessible name `said`, in the middle where `centred`.
fn said_line(ui: &mut Ui, font: FontId, colour: Color32, text: &str, said: &str, centred: bool) {
    let width = ui.available_width();
    let galley = line(ui, text, font, colour, width);
    let (rect, response) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, said));
    let x = if centred { rect.center().x - galley.size().x / 2.0 } else { rect.left() };
    ui.painter().galley(pos2(x, rect.top()), galley, colour);
}

/// The widths of the list's columns in `width`.
fn columns(ui: &Ui, d: Density, width: f32, pad: f32, rows: &[Row]) -> Columns {
    let chip = d.pick(16.0, 16.0, 0.0);
    let gap = d.pick(12.0, 8.0, 6.0);
    let chevron = d.pick(16.0, 14.0, 12.0);
    let wide = |text: &str, font: Text| ui.painter().layout_no_wrap(text.to_string(), font.font(d), Color32::PLACEHOLDER).size().x.ceil();
    let columned = || rows.iter().filter(|r| !r.plain);
    let size = columned().map(|r| wide(&r.size, if r.reading { Text::Line } else { Text::Size })).fold(0.0, f32::max);
    // The smallest windows have no share of a whole.
    let percent = match d {
        Density::Tiny => 0.0,
        _ => columned().map(|r| wide(&r.percent, Text::Line)).fold(0.0, f32::max),
    };
    let left = pad + if chip > 0.0 { chip + gap } else { 0.0 };
    let right = chevron + gap + size + gap + if percent > 0.0 { percent + gap } else { 0.0 };
    let room = (width - left - right).max(1.0);
    let step = chip + gap;
    let names = columned().map(|r| wide(&r.name, Text::Name) + if r.indent { step } else { 0.0 }).fold(0.0, f32::max);
    let names = names.min(NAME_MOST);
    let bar = d == Density::Regular && width >= SHARE_FROM && rows.iter().any(|r| r.bar.is_some()) && room - names - gap >= BAR_LEAST;
    Columns { pad, chip, gap, name: if bar { names } else { room }, percent, size, chevron, bar }
}

/// A row in `rect`; its bar at `grown` of its length.
fn paint_row(ui: &Ui, d: Density, rect: Rect, cols: &Columns, row: &Row, grown: f32) {
    let p = Palette::of(ui);
    let painter = ui.painter();
    let mid = rect.center().y;
    let step = cols.chip + cols.gap;
    let start = rect.left() + cols.pad;
    let put = |galley: Arc<egui::Galley>, x: f32, ink: Color32| {
        painter.galley(pos2(x, mid - galley.size().y / 2.0), galley, ink);
    };
    if row.plain {
        let x = start + if cols.chip > 0.0 { step } else { 0.0 };
        put(line(ui, &row.name, Text::Line.font(d), p.text_2, rect.right() - x), x, p.text_2);
        return;
    }
    let indent = if row.indent { step } else { 0.0 };
    let segment = |place: usize| p.segments[place % p.segments.len()];
    if let Some(place) = row.colour.filter(|_| cols.chip > 0.0) {
        let square = Rect::from_center_size(pos2(start + indent + cols.chip / 2.0, mid), vec2(cols.chip, cols.chip));
        if p.high_contrast {
            painter.rect_stroke(square, 4.0, Stroke::new(1.0, segment(place)), StrokeKind::Inside);
        } else {
            painter.rect_filled(square, 4.0, segment(place));
        }
    }
    let left = start + indent + if cols.chip > 0.0 { step } else { 0.0 };
    let name = line(ui, &row.name, Text::Name.font(d), p.text, cols.name - indent);
    if name.elided {
        shortened(ui, &name.job.text, &row.name);
    }
    put(name, left, p.text);
    if let Some(down) = row.chevron {
        let mark = if down { Icon::ChevronDown } else { Icon::ChevronRight };
        mark.paint(painter, pos2(rect.right() - cols.chevron / 2.0, mid), cols.chevron, p.text_3);
    }
    let size_right = rect.right() - cols.chevron - cols.gap;
    let (font, ink) = if row.reading { (Text::Line, p.text_2) } else { (Text::Size, p.text) };
    let size = line(ui, &row.size, font.font(d), ink, cols.size + 1.0);
    put(size.clone(), size_right - size.size().x, ink);
    let mut before = size_right - cols.size - cols.gap;
    if cols.percent > 0.0 {
        let percent = line(ui, &row.percent, Text::Line.font(d), p.text_2, cols.percent + 1.0);
        put(percent.clone(), before - percent.size().x, p.text_2);
        before -= cols.percent + cols.gap;
    }
    if let Some((share, place)) = row.bar.zip(row.colour).filter(|_| cols.bar) {
        let from = start + step + cols.name + cols.gap;
        let track = Rect::from_min_max(pos2(from, mid - 6.0), pos2(before, mid + 6.0));
        share_bar(painter, &p, track, share * grown, segment(place), p.high_contrast);
    }
}

/// Where the rows' highlights are painted once the ring has said which one it is on.
struct Highlight {
    segment: usize,
    painter: egui::Painter,
    shape: egui::layers::ShapeIdx,
    rect: Rect,
}

#[derive(Default)]
struct Listed {
    highlights: Vec<Highlight>,
    /// The segment of the row under the pointer.
    marked: Option<usize>,
}

fn ring_id() -> egui::Id {
    egui::Id::unique("space-ring")
}

impl Screen {
    fn draw(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        core: &Arc<AppCore>,
        d: Density,
        mut page: Page,
        balloon: Option<&Balloon>,
    ) -> Option<Rect> {
        // Escape goes back, when nothing else uses it.
        if page.back.is_some() && !egui::Popup::is_any_open(ui.ctx()) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.back(ui, true);
        }
        let allowed = core.platform.read().motion();
        let whole = ui.available_rect_before_wrap();
        let mut area = whole;
        let row = ask::row_height(d);
        let (inner, outer) = super::list_widths(ui);
        if d == Density::Tiny || area.height() < SHORT {
            if balloon.is_some() {
                area.max.y -= row;
            }
            // The whole page scrolls as one, without the ring.
            let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(("space-page", self.at));
            if std::mem::take(&mut self.to_top) {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            let mut page_ui = ui.new_child(UiBuilder::new().max_rect(area));
            page_ui.set_clip_rect(area.expand2(vec2(outer, 0.0)).intersect(ui.clip_rect()));
            page_ui.set_max_width(outer);
            super::kit::scroll(&mut page_ui, scroll, |ui| {
                ui.set_max_width(inner);
                self.head(ui, lang, d, &page, false);
                if matches!(page.buttons, Buttons::Scan) {
                    ui.add_space(UNDER_LEAD - ui.spacing().item_spacing.y);
                } else {
                    ui.add_space(8.0);
                    self.rows(ui, lang, d, 0.0, allowed, &mut page);
                    ui.add_space(8.0);
                }
                self.buttons(ui, lang, core, d, &page.buttons);
                ui.add_space(4.0);
            });
            let pressed = balloon.and_then(|b| b.show_in_row(ui, lang, d, area.max.y, whole.x_range()));
            ui.advance_cursor_after_rect(whole);
            return pressed;
        }

        // The ring's plate starts on the page's left edge, and what is beside it follows. At
        // Regular it is the column of every screen with a ring.
        let regular = d == Density::Regular;
        let glow = |side: f32| side / 2.0 * (1.0 - 1.0 / PLATE);
        let ringed = regular || area.width() >= LEAST_WITH_RING;
        let ring_width = (area.width() - BESIDE).clamp(SMALL_RING, RING);
        let beside_in = |ui: &Ui, area: Rect| {
            if regular {
                approval::ring_column(ui, area, ring_width).1
            } else if !ringed {
                area.left()
            } else {
                let shift = ((SMALL_COLUMN - SMALL_RING) / 2.0 + glow(SMALL_RING)).round();
                area.left() + SMALL_COLUMN - shift + 14.0
            }
        };
        let mut beside = beside_in(ui, area);
        // The balloon shares the buttons' row where all of them fit in one; the first run's
        // button stands under its words, so there the balloon has a row of its own.
        let shares = balloon.is_some_and(|b| {
            let kinds = Screen::kinds(lang, &page.buttons);
            let room = area.right() - beside;
            let buttons: f32 = kinds
                .iter()
                .map(|(kind, icon, text)| Button { large: true, ..Button::new(*kind, *icon, text, d) }.measure(ui, room).x + 8.0)
                .sum();
            let balloon = b.size(ui, lang, d, room).x + ask::kept(d);
            !matches!(page.buttons, Buttons::Scan | Buttons::None) && buttons + 4.0 + balloon <= room
        });
        if balloon.is_some() && !shares {
            area.max.y -= row;
            beside = beside_in(ui, area);
        }
        let (tall, tail) = ask::shared(d);
        let under = if shares { tail.max(4.0) } else { 4.0 };
        let right = Rect::from_min_max(pos2(beside, area.top()), pos2(area.right(), area.bottom() - under));
        let mut head = ui.new_child(UiBuilder::new().max_rect(right));
        self.head(&mut head, lang, d, &page, ringed);
        let top = head.min_rect().bottom() + d.pick(14.0, 8.0, 8.0);
        let buttons = self.buttons_height(ui, lang, d, &page.buttons, right.width());
        // The first run has nothing to list: its button stands under the words.
        let first = matches!(page.buttons, Buttons::Scan);
        let buttons_row = if shares { buttons.max(tall) } else { buttons };
        let buttons_top = if first { head.min_rect().bottom() + UNDER_LEAD } else { right.bottom() - buttons_row };
        let under = if buttons > 0.0 { d.pick(14.0, 8.0, 8.0) } else { 0.0 };
        let past = outer - area.width();
        let list = Rect::from_min_max(pos2(right.left() - REACH, top), pos2(right.right() + past, (buttons_top - under).max(top)));
        let mut list_ui = ui.new_child(UiBuilder::new().max_rect(list));
        list_ui.set_clip_rect(list.intersect(ui.clip_rect()));
        let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(("space-list", self.at));
        if std::mem::take(&mut self.to_top) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let listed = super::kit::scroll(&mut list_ui, scroll, |ui| {
            // Always beside the scroll bar, shown or not, so that the sizes stay where they are.
            ui.set_max_width((list.width() - super::kit::gutter()).max(1.0));
            self.rows(ui, lang, d, REACH, allowed, &mut page)
        })
        .inner;

        // The ring, after the list in the order of Tab. Under it, the running scan's file count
        // where there is room, or what a compact window's centre has no room to say; and what
        // the amber arc is.
        // Where the page is too narrow there is no ring, and nothing of it.
        // A ring shrunk beside the assistant says what a small window's does.
        let small = !regular || ring_width < WORDS_FROM;
        let picked = if !ringed {
            (None, None)
        } else {
            let files = page.files.as_ref().filter(|_| regular);
            let beneath = Some(page.ring.beneath.clone()).filter(|w| small && !w.is_empty());
            let amber = page.ring.held.as_ref().map(|h| if small { h.3.clone() } else { h.2.clone() });
            let line_font = Text::Line.font(d);
            // What is written under the ring is centred on its plate, from the page's edge.
            let widest = if regular { approval::stage_side(ring_width, area.height()) } else { SMALL_RING };
            let under_ring = widest / PLATE;
            let height = |ui: &Ui, t: &str| {
                let shown = super::kit::text::whole_sizes(ui, t, line_font.clone(), under_ring).into_owned();
                ui.painter().layout(shown, line_font.clone(), Color32::PLACEHOLDER, under_ring).size().y
            };
            let caption = files.map_or(0.0, |f| height(ui, &f.0) + 4.0)
                + beneath.iter().chain(&amber).map(|words| height(ui, words) + 4.0).sum::<f32>();
            let room = if regular { area.height() - caption.max(40.0) - 8.0 } else { area.height() - caption };
            let side = widest.min(room).max(1.0);
            // At Regular the ring stands where a plan's does, unless its caption needs the room.
            let spare = area.height() - side - caption;
            let above = if regular { ((area.height() - side) / 2.0).min(spare) } else { spare / 2.0 };
            let from = area.top() + above.max(0.0);
            let square = Rect::from_min_size(pos2((area.left() - glow(side).round()).max(0.0), from), vec2(side, side));
            let mut ring = ui.new_child(UiBuilder::new().max_rect(square));
            let picked = self.picture(&mut ring, lang, if small { Density::Compact } else { d }, side, allowed, &page.ring, listed.marked);
            if caption > 0.0 {
                let wide = 2.0 * (square.center().x - area.left());
                let below = Rect::from_min_max(pos2(area.left(), square.bottom() + 4.0), pos2(area.left() + wide, area.bottom()));
                let mut ui = ui.new_child(UiBuilder::new().max_rect(below));
                let p = Palette::of(&ui);
                ui.spacing_mut().item_spacing.y = 4.0;
                if let Some((shown, said)) = files {
                    said_line(&mut ui, line_font.clone(), p.text_2, shown, said, true);
                }
                for said in beneath.iter().chain(&amber) {
                    words(&mut ui, line_font.clone(), p.text_2, said, 2, true);
                }
            }
            picked
        };
        let p = Palette::of(ui);
        for h in &listed.highlights {
            if Some(h.segment) == picked.0 {
                h.painter.set(h.shape, egui::epaint::RectShape::filled(h.rect, d.pick(10.0, 8.0, 6.0), p.card));
            }
        }
        if let Some((segment, keyboard)) = picked.1 {
            self.choose(ui, segment, keyboard);
        }

        if buttons > 0.0 {
            // In a shared row the buttons and the balloon have one middle.
            let top = buttons_top + (buttons_row - buttons) / 2.0;
            let rect = Rect::from_min_max(pos2(right.left(), top), pos2(right.right(), right.bottom().max(top + buttons)));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(rect));
            self.buttons(&mut ui, lang, core, d, &page.buttons);
        }
        // After the buttons, also in the order of Tab.
        let pressed = balloon.and_then(|b| {
            if shares {
                let middle = right.bottom() - buttons_row / 2.0;
                b.show_at(ui, lang, d, pos2(area.right(), middle), right.width())
            } else {
                b.show_in_row(ui, lang, d, area.max.y, whole.x_range())
            }
        });
        ui.advance_cursor_after_rect(whole);
        pressed
    }

    /// The ring. Returns the segment the person is at, and the one chosen with whether the
    /// keyboard chose it.
    #[allow(clippy::too_many_arguments)]
    fn picture(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        d: Density,
        side: f32,
        allowed: bool,
        data: &Picture,
        marked: Option<usize>,
    ) -> (Option<usize>, Option<(usize, bool)>) {
        // A compact centre is the figure alone: its words would touch it.
        let under = if d == Density::Regular { data.under.clone() } else { String::new() };
        let name = lang.fmt(Msg::AppSpaceRingName, &[("centre", &data.centre), ("under", &data.under)]);
        let mut ring = Ring { centre: data.centre.clone(), under, large: true, name, ..Default::default() };
        if !data.list.is_empty() {
            for (&(key, _), &tone) in data.list.iter().zip(&data.tones) {
                self.tones.insert(key, tone);
            }
            let drawn = disk::parts(ui, egui::Id::unique(("space-parts", self.epoch)), &data.list, allowed, data.pace);
            ring.tones = drawn.keys.iter().map(|k| self.tones.get(k).copied().unwrap_or(0)).collect();
            (ring.parts, ring.keys, ring.places) = (drawn.parts, drawn.keys, drawn.places);
        }
        ring.held = data.held.as_ref().map_or(0, |h| h.0);
        let choices = Choices { names: &data.names, held_name: data.held.as_ref().map(|h| h.1.as_str()), marked };
        let chosen = disk::choose(ui, ring_id(), side, &ring, 0.0, choices, &mut self.segment);
        (chosen.hovered.or(chosen.focused), chosen.clicked.map(|i| (i, chosen.keyboard)))
    }

    /// A segment of the ring was chosen.
    fn choose(&mut self, ui: &Ui, segment: usize, keyboard: bool) {
        let Some(computed) = &self.computed else { return };
        let Some(chosen) = computed.segments.get(segment) else { return };
        if chosen.others {
            self.open_others.insert(self.at);
        } else if let Some(n) = computed.level.entries[chosen.entries.start].node {
            self.enter(n);
            self.focus_next = keyboard.then_some(Next::Back);
        }
        ui.ctx().request_repaint();
    }

    fn back(&mut self, ui: &Ui, keyboard: bool) {
        let (Some(at), Some(computed)) = (self.at, &self.computed) else { return };
        let report = &computed.report;
        let opened = space::opened(report, computed.default_scope);
        let parent = Some(report.dirs[at as usize].parent).filter(|&p| p != NO_PARENT && Some(p) != opened);
        self.go(parent);
        self.focus_next = keyboard.then_some(Next::Row(at));
        ui.ctx().request_repaint();
    }

    /// The back button, the title, the line under it and, where there is no ring or no room
    /// under it, the figures.
    fn head(&mut self, ui: &mut Ui, lang: Lang, d: Density, page: &Page, with_ring: bool) {
        let p = Palette::of(ui);
        ui.spacing_mut().item_spacing.y = d.pick(6.0, 3.0, 3.0);
        if let Some(name) = &page.back {
            let to = lang.fmt(Msg::AppSpaceBackTo, &[("name", name)]);
            let mut button = Button { name: Some(&to), large: true, ..Button::new(Kind::Quiet, Icon::Back, name, d) };
            let size = button.measure(ui, ui.available_width());
            button.size = Some(vec2(size.x.min(ui.available_width()), size.y));
            let response = ui.add(button);
            if self.focus_next == Some(Next::Back) {
                response.request_focus();
                self.focus_next = None;
                ui.ctx().request_repaint();
            }
            if response.clicked() {
                self.back(ui, !response.clicked_by(egui::PointerButton::Primary));
            }
        }
        let options = TitleOptions { plain: true, max_rows: Some(2), spoken: Some(&page.title), ..Default::default() };
        super::kit::text::title(ui, d, &page.title, options);
        let font = Text::Undo.font(d);
        let line_font = Text::Line.font(d);
        if !with_ring {
            if let Some(figure) = &page.figure {
                words(ui, font.clone(), p.text_2, figure, 2, false);
            }
        }
        let by_title = page.files.as_ref().filter(|_| !with_ring || d != Density::Regular);
        match (&by_title, page.reading && d != Density::Regular) {
            // Where the scan is and its file count share one line, the count whole.
            (Some((shown, said)), true) => {
                let width = ui.available_width();
                let files = ui.painter().layout_no_wrap(shown.clone(), line_font, p.text_2);
                let name = line(ui, &page.lead, font, p.text_2, width - files.size().x - 12.0);
                let height = name.size().y.max(files.size().y);
                let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                if name.elided {
                    shortened(ui, &name.job.text, &page.lead);
                }
                for (at, galley, said, key) in [
                    (rect.left(), name, &page.lead, "space-reading"),
                    (rect.right() - files.size().x, files, said, "space-files"),
                ] {
                    let place = Rect::from_min_size(pos2(at, rect.top()), galley.size());
                    let node = ui.interact(place, egui::Id::unique(key), Sense::hover());
                    node.widget_info(|| WidgetInfo::labeled(Role::Label, true, said));
                    ui.painter().galley(place.min, galley, p.text_2);
                }
            }
            _ => {
                let lead = page.lead_tiny.as_ref().filter(|_| d == Density::Tiny).unwrap_or(&page.lead);
                if !lead.is_empty() {
                    words(ui, font, p.text_2, lead, 2, false);
                }
                if let Some((shown, said)) = by_title {
                    said_line(ui, line_font, p.text_2, shown, said, false);
                }
            }
        }
    }

    /// The list, and at its foot what opens in place.
    fn rows(&mut self, ui: &mut Ui, lang: Lang, d: Density, pad: f32, allowed: bool, page: &mut Page) -> Listed {
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut listed = Listed::default();
        let cols = columns(ui, d, ui.available_width(), pad, &page.rows);
        // While a scan runs nothing moves; after one that was watched, the result is just there.
        let level = (self.result, self.at);
        let moves = (!self.running).then_some(allowed && !(self.at.is_none() && self.still == Some(self.result)));
        let grown = match moves {
            Some(allowed) if cols.bar => motion::progress(ui, egui::Id::unique(("space-grow", level)), allowed, motion::GROW),
            _ => 1.0,
        };
        for (n, row) in page.rows.iter().enumerate() {
            match moves {
                Some(allowed) => {
                    let id = egui::Id::unique(("space-enter", level));
                    motion::enter(ui, id, n, allowed, |ui| self.row(ui, d, &cols, row, grown, &mut listed));
                }
                None => self.row(ui, d, &cols, row, grown, &mut listed),
            }
        }
        if page.path.is_some() || page.about.is_some() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    self.foot(ui, lang, d, page);
                });
            });
        }
        listed
    }

    fn row(&mut self, ui: &mut Ui, d: Density, cols: &Columns, row: &Row, grown: f32, listed: &mut Listed) {
        let p = Palette::of(ui);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), d.pick(54.0, 40.0, 32.0)), Sense::hover());
        let response = match row.act {
            Some(act) => {
                // A row that opens in place says whether it is open; a way into a folder has
                // no such state.
                let open = act == Act::Others && self.open_others.contains(&self.at);
                let response = list::button(ui, row.id, rect, open, &row.label);
                if act != Act::Others {
                    ui.ctx().accesskit_node_builder(row.id, |node| node.clear_expanded());
                }
                response
            }
            None => {
                let response = ui.interact(rect, row.id, Sense::hover());
                response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &row.label));
                response
            }
        };
        ui.painter().hline(rect.left() + cols.pad..=rect.right(), rect.top() + 0.5, Stroke::new(1.0, p.border));
        let shape = ui.painter().add(Shape::Noop);
        if response.hovered() {
            if row.act.is_some() {
                ui.painter().set(shape, egui::epaint::RectShape::filled(rect, d.pick(10.0, 8.0, 6.0), p.card));
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            listed.marked = row.segment;
        }
        if let Some(segment) = row.segment {
            listed.highlights.push(Highlight { segment, painter: ui.painter().clone(), shape, rect });
        }
        if ui.is_rect_visible(rect) {
            paint_row(ui, d, rect, cols, row, grown);
        }
        focus_ring(ui, &response);
        // Once, so that the wheel stays free to move the list away from it.
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        if let (Some(Next::Row(n)), Some(Act::Open(m))) = (self.focus_next, row.act) {
            if n == m {
                response.request_focus();
                self.focus_next = None;
                ui.ctx().request_repaint();
            }
        }
        let Some(act) = row.act else { return };
        if list::toggled(ui, &response, row.id, rect) {
            match act {
                Act::Open(n) => {
                    self.enter(n);
                    self.focus_next = (!response.clicked_by(egui::PointerButton::Primary)).then_some(Next::Back);
                }
                Act::Others => {
                    if !self.open_others.remove(&self.at) {
                        self.open_others.insert(self.at);
                    }
                }
            }
            ui.ctx().request_repaint();
        }
    }

    /// "Where it is" in a folder, "About this scan" at the top.
    fn foot(&mut self, ui: &mut Ui, lang: Lang, d: Density, page: &Page) {
        let p = Palette::of(ui);
        if let Some(path) = &page.path {
            let was = self.where_open;
            if list::opener(ui, d, egui::Id::unique("space-where"), lang.t(Msg::AppSpaceWhere), &mut self.where_open) {
                let shown = words(ui, Text::OpenPath.font(d), p.text_2, path, usize::MAX, false);
                if !was {
                    self.reveal = true;
                }
                if std::mem::take(&mut self.reveal) {
                    shown.scroll_to_me(Some(Align::BOTTOM));
                }
            }
        }
        if let Some(facts) = &page.about {
            let was = self.about;
            if list::opener(ui, d, egui::Id::unique("space-about"), lang.t(Msg::AppSpaceAbout), &mut self.about) {
                for fact in facts {
                    match fact {
                        Fact::Words(text) => words(ui, Text::Open.font(d), p.text, text, usize::MAX, false),
                        Fact::Path(path) => words(ui, Text::OpenPath.font(d), p.text_2, path, usize::MAX, false),
                    };
                }
                self.faster(ui, lang, d, p.text);
                let hint = words(ui, Text::Open.font(d), p.text_2, lang.t(Msg::AppScanFasterHint), usize::MAX, false);
                if !was {
                    self.reveal = true;
                }
                if std::mem::take(&mut self.reveal) {
                    hint.scroll_to_me(Some(Align::BOTTOM));
                }
            }
        }
    }

    /// The "Scan faster" box.
    fn faster(&mut self, ui: &mut Ui, lang: Lang, d: Density, ink: Color32) -> egui::Response {
        // A box with nothing in it is seen by its outline alone.
        let own = ui.visuals().widgets.inactive.bg_stroke.color;
        ui.visuals_mut().widgets.inactive.bg_stroke.color = Palette::of(ui).outline;
        let response = ui.checkbox(&mut self.scan_faster, Text::Line.rich(d, lang.t(Msg::AppScanFaster)).color(ink));
        ui.visuals_mut().widgets.inactive.bg_stroke.color = own;
        response
    }

    /// The buttons of the page, with their texts.
    fn kinds(lang: Lang, buttons: &Buttons) -> Vec<(Kind, Icon, &'static str)> {
        match buttons {
            Buttons::None => Vec::new(),
            Buttons::Scan => vec![(Kind::Primary, Icon::Disk, lang.t(Msg::AppScan))],
            Buttons::Top => vec![
                (Kind::Primary, Icon::List, lang.t(Msg::AppSpaceSee)),
                (Kind::Secondary, Icon::Disk, lang.t(Msg::AppSpaceAgain)),
            ],
            Buttons::Folder(_) => vec![(Kind::Secondary, Icon::Help, lang.t(Msg::AppSpaceWhat))],
        }
    }

    /// The height they take in `width`: one line, or each on its own.
    fn buttons_height(&self, ui: &Ui, lang: Lang, d: Density, buttons: &Buttons, width: f32) -> f32 {
        let kinds = Screen::kinds(lang, buttons);
        if kinds.is_empty() {
            return 0.0;
        }
        let mut widths: Vec<f32> =
            kinds.iter().map(|(kind, icon, text)| Button { large: true, ..Button::new(*kind, *icon, text, d) }.measure(ui, width).x).collect();
        if matches!(buttons, Buttons::Scan) {
            let font = Text::Line.font(d);
            let label = ui.painter().layout_no_wrap(lang.t(Msg::AppScanFaster).into(), font, Color32::PLACEHOLDER);
            widths.push(label.size().x + 26.0);
        }
        let height = Button::base_height(d);
        let all = widths.iter().sum::<f32>() + 8.0 * (widths.len() - 1) as f32;
        let lines = if all <= width { 1 } else { widths.len() };
        lines as f32 * height + (lines - 1) as f32 * 8.0
    }

    fn buttons(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, d: Density, buttons: &Buttons) {
        let height = Button::base_height(d);
        let width = ui.available_width();
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        ui.with_layout(Layout::left_to_right(Align::Center).with_main_wrap(true), |ui| {
            ui.set_row_height(height);
            for (i, (kind, icon, text)) in Screen::kinds(lang, buttons).into_iter().enumerate() {
                let mut button = Button { large: true, ..Button::new(kind, icon, text, d) };
                let size = button.measure(ui, width);
                button.size = Some(vec2(size.x.min(width), size.y.max(height)));
                if !ui.add(button).clicked() {
                    continue;
                }
                match (buttons, i) {
                    (Buttons::Scan, _) | (Buttons::Top, 1) => core.start_human_scan(self.scan_faster),
                    (Buttons::Top, _) => see_the_plan(core),
                    (Buttons::Folder(path), _) => core.start_explain(path.clone()),
                    (Buttons::None, _) => {}
                }
            }
            if matches!(buttons, Buttons::Scan) {
                let ink = Palette::of(ui).text_2;
                self.faster(ui, lang, d, ink).on_hover_text(lang.t(Msg::AppScanFasterHint));
            }
        });
    }
}

/// Opens the Plan screen, with a draft where there is nothing to show there: drafting only
/// reads.
fn see_the_plan(core: &Arc<AppCore>) {
    // As the navigation does on opening Plan.
    core.refresh_quarantine();
    let empty = {
        let s = core.shared.lock().unwrap();
        let idle = s.approval.approval.is_none() && s.approval.running.is_empty() && s.approval.last_apply.is_none();
        s.plan.draft.is_none() && s.plan.drafting == 0 && idle
    };
    core.set_view(View::Plan);
    if empty {
        core.start_draft();
    }
}

#[cfg(test)]
#[path = "space_tests.rs"]
mod tests;
