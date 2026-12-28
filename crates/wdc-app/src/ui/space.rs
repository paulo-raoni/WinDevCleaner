//! "Where is my space?": the disk ring at the left and, at the right, what it says, the folders
//! largest first and what to do next. A running scan fills both, folder by folder.
//!
//! `core/space.rs` computes what is listed; this file draws it. What the kit's ring does not
//! have yet is added in one place, [`picture`].

use std::f32::consts::TAU;
use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui::{
    self, accesskit::Role, epaint, pos2, text::LayoutJob, vec2, Align, Color32, FontId, Layout, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, WidgetInfo,
};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::Entry;
use wdc_core::scan::{ScanReport, NO_PARENT};

use super::kit::disk::{self, Ring};
use super::kit::fonts::Weight;
use super::kit::widgets::{focus_ring, Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use crate::core::notice::{shown_name, shown_path};
use crate::core::space::{self, Aside, Disk, EntryKind, Item, Level, Reading, Segment};
use crate::core::{AppCore, Loaded, ScanBy, ScanProgress, View};

/// How far under the first run's words its button stands.
const UNDER_LEAD: f32 = 20.0;

/// Under this height the whole page scrolls.
const SHORT: f32 = 220.0;

/// Entries listed under "Other items" before "... and N more".
const MAX_CHILDREN: usize = 300;

/// Folders done, and folders not read yet, that a running scan lists by name.
const DONE_SHOWN: usize = 5;
const PENDING_SHOWN: usize = 2;

/// How far a row's highlight reaches left of what is in it.
const REACH: f32 = 6.0;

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
    details: bool,
    /// The details have just been opened: scroll to them.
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
    About,
}

/// One line of the list.
struct Row {
    id: egui::Id,
    name: String,
    size: String,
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
    /// Not read yet: dimmed, with an empty track.
    pending: bool,
    /// A line of words alone, with no columns.
    plain: bool,
    /// Its accessible name.
    label: String,
}

impl Row {
    fn new(id: impl std::hash::Hash + std::fmt::Debug, name: String) -> Row {
        Row {
            id: egui::Id::unique(("space-row", id)),
            label: name.clone(),
            name,
            size: String::new(),
            percent: String::new(),
            bar: None,
            colour: None,
            segment: None,
            chevron: None,
            act: None,
            indent: false,
            pending: false,
            plain: false,
        }
    }

    fn line(id: impl std::hash::Hash + std::fmt::Debug, name: String) -> Row {
        Row { plain: true, ..Row::new(id, name) }
    }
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

/// Everything one frame of the screen says.
#[derive(Default)]
struct Page {
    ring: Picture,
    caption: String,
    /// The name of the folder that "back" leads to.
    back: Option<String>,
    title: String,
    lead: String,
    /// The lead is a path: monospace, one line.
    path: bool,
    /// Where the running scan is: a path under the lead, when the order is not known.
    path_read: Option<String>,
    /// The running scan's figures: under the ring where it has a caption, else under the lead.
    figures: Option<String>,
    rows: Vec<Row>,
    /// What "About this scan" opens.
    about: Vec<String>,
    buttons: Buttons,
}

impl Screen {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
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
        self.draw(ui, lang, core, d, page);
        // A row that was to have the focus and is not in the list: nothing waits for it.
        if matches!(pending, Some(Next::Row(_))) && self.focus_next == pending {
            self.focus_next = None;
        }
    }

    /// Reads the shared state and says what this frame shows.
    fn page(&mut self, lang: Lang, core: &Arc<AppCore>) -> Page {
        let mut s = core.shared.lock().unwrap();
        if let Some(sp) = &s.space.scanning {
            return scanning_page(lang, sp, s.space.reading.as_ref());
        }
        let Some(loaded) = s.space.loaded.clone() else {
            return first_page(lang, s.space.disk.as_ref());
        };
        let default_scope = s.space.default_scope;
        let opened = space::opened(&loaded.report, default_scope);
        // A new scan starts at the top; only what happens to it later moves the view.
        if !self.known.as_ref().is_some_and(|k| Arc::ptr_eq(k, &loaded.report)) {
            self.known = Some(loaded.report.clone());
            self.seen_focus = s.space.focus_seq;
            self.go(None);
            self.open_others.clear();
            self.details = false;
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
            self.details = show.about;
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
                let size = fmt::bytes(lang, if level.doubled { report.totals.bytes_on_disk } else { level.bytes });
                page.lead = if report.cancelled {
                    lang.fmt(Msg::AppSpaceReadUntil, &[("size", &size)])
                } else {
                    let msg = if report.totals.dirs == 1 { Msg::AppSpaceReadOne } else { Msg::AppSpaceRead };
                    let mut lead = lang.fmt(msg, &[("size", &size), ("n", &fmt::count(lang, report.totals.dirs))]);
                    if !report.excluded.is_empty() {
                        lead = format!("{lead} {}", lang.t(Msg::AppSpaceNotPersonal));
                    }
                    lead
                };
                match unread.len() {
                    0 => {}
                    1 => page.lead = format!("{} {}", page.lead, lang.t(Msg::AppSpaceUnreadOne)),
                    n => page.lead = format!("{} {}", page.lead, lang.fmt(Msg::AppSpaceUnread, &[("n", &fmt::count(lang, n as u64))])),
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
                let size = fmt::bytes(lang, level.bytes);
                page.title = lang.fmt(Msg::AppSpaceHolds, &[("name", &short_of(n)), ("size", &size)]);
                page.lead = shown_path(&report.dir_path(n));
                page.path = true;
                page.buttons = Buttons::Folder(report.dir_path(n));
            }
        }

        // The ring.
        let (centre, under) = match (self.at, disk.and_then(|d| d.free.map(|free| (d.volume, free)))) {
            (Some(_), _) => (fmt::bytes(lang, level.bytes), lang.t(Msg::AppSpaceInFolder).to_string()),
            (None, Some((volume, free))) => {
                (fmt::bytes(lang, free), lang.fmt(Msg::AppSpaceFreeOn, &[("volume", &shown_path(volume_name(&volume)))]))
            }
            (None, None) => (fmt::bytes(lang, level.bytes), lang.t(Msg::AppSpaceReadWord).to_string()),
        };
        page.caption = match self.at {
            Some(n) => lang.fmt(Msg::AppSpaceInside, &[("name", &short_of(n))]),
            None if held > 0 => lang.t(Msg::AppSpaceCaption).to_string(),
            None => lang.t(Msg::AppSpaceCaptionAlone).to_string(),
        };
        page.ring = Picture::new(lang, centre, under);
        if !level.doubled {
            page.ring.parts = segments.iter().map(|s| s.bytes).collect();
            if self.at.is_none() && held > 0 {
                let share = (held as f64 / (held as f64 + level.bytes as f64)) as f32;
                page.ring.held = Some((share, lang.fmt(Msg::AppSpaceHeldName, &[("size", &fmt::bytes(lang, held))])));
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
            row.segment = Some(colour);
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
                let n = fmt::count(lang, segment.entries.len() as u64);
                let mut other = Row::new("others", lang.fmt(Msg::AppSpaceOther, &[("n", &n)]));
                other.size = fmt::bytes(lang, segment.bytes);
                (other.colour, other.segment) = (Some(i), Some(i));
                other.act = Some(Act::Others);
                other.chevron = Some(others_open);
                if level.doubled {
                    other.label = format!("{}, {}", other.name, other.size);
                } else {
                    other.percent = percent(segment.bytes, level.bytes);
                    other.bar = Some((segment.bytes as f64 / largest as f64).min(1.0) as f32);
                    other.label = format!("{}, {}, {}", other.name, other.size, other.percent);
                }
                page.ring.segments.push(segment_name(lang, &other, i, segments.len()));
                page.rows.push(other);
                if others_open {
                    let below = &level.entries[segment.entries.clone()];
                    page.rows.extend(below.iter().take(MAX_CHILDREN).enumerate().map(|(k, e)| {
                        let mut row = row(e, at + k, i);
                        (row.indent, row.segment) = (true, None);
                        row
                    }));
                    if below.len() > MAX_CHILDREN {
                        let n = fmt::count(lang, (below.len() - MAX_CHILDREN) as u64);
                        page.rows.push(Row::line("more", lang.fmt(Msg::AppMoreItems, &[("n", &n)])));
                    }
                }
            } else {
                let row = row(&level.entries[at], at, i);
                page.ring.segments.push(segment_name(lang, &row, i, segments.len()));
                page.rows.push(row);
            }
        }
        if level.doubled {
            page.ring.segments.clear();
        }
        if self.at.is_none() {
            let mut about = Row::new("about", lang.t(Msg::AppSpaceAbout).to_string());
            about.act = Some(Act::About);
            about.chevron = Some(self.details);
            page.rows.push(about);
            if self.details {
                let t = &report.totals;
                page.about.push(lang.fmt(
                    Msg::AppScanSummary,
                    &[
                        ("size", &fmt::bytes(lang, t.bytes_on_disk)),
                        ("files", &fmt::count(lang, t.files)),
                        ("dirs", &fmt::count(lang, t.dirs)),
                        ("secs", &fmt::seconds(lang, report.duration_ms)),
                    ],
                ));
                if !report.excluded.is_empty() {
                    let names: Vec<String> = report.excluded.iter().map(|p| shown_path(p)).collect();
                    page.about.push(format!("{} {}", lang.t(Msg::AppSpacePersonal), names.join(", ")));
                }
                if t.errors > 0 {
                    page.about.push(lang.fmt(Msg::AppSpacePlaces, &[("n", &fmt::count(lang, t.errors))]));
                }
                for r in &unread {
                    let mut line = shown_path(&format!("{}: {}", r.path, r.error.clone().unwrap_or_default()));
                    if r.is_link {
                        line = format!("{}: {}", shown_path(&r.path), lang.t(Msg::AppSpaceLink));
                    }
                    page.about.push(line);
                }
            }
        }
        page
    }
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
    let free = disk.and_then(|d| d.free.map(|free| (volume_name(&d.volume), free)));
    let (centre, under) = free.map_or_else(Default::default, |(volume, free)| {
        (fmt::bytes(lang, free), lang.fmt(Msg::AppSpaceFreeOn, &[("volume", &shown_path(volume))]))
    });
    Page {
        ring: Picture::new(lang, centre, under),
        title: lang.t(Msg::AppSpaceFirstTitle).into(),
        lead: lang.t(Msg::AppSpaceFirstLead).into(),
        buttons: Buttons::Scan,
        ..Default::default()
    }
}

/// The parts of a running scan's ring, and the place of each done part's colour. The parts too
/// small to be seen are joined into the first, so that the others keep their places; the last is
/// what is not read, with its share of the turn still right after the kit's least angles.
fn running_parts(done: &[u64], ready: usize, n: usize) -> (Vec<u64>, Vec<usize>) {
    let total: f64 = done.iter().map(|&b| b as f64).sum();
    if ready == 0 || ready >= n || total <= 0.0 {
        return (Vec::new(), vec![0; done.len()]);
    }
    let turn = f64::from(TAU);
    let least = f64::from(LEAST);
    let unread = turn * (n - ready) as f64 / n as f64;
    let read = turn - unread;
    let mut tiny = vec![false; done.len()];
    loop {
        let small: f64 = done.iter().zip(&tiny).filter(|(_, &t)| t).map(|(&b, _)| b as f64).sum();
        let joined = if small > 0.0 { (small / total * read).max(least) } else { 0.0 };
        let each = |b: u64| b as f64 / (total - small) * (read - joined).max(0.0);
        let mut again = false;
        for (&b, t) in done.iter().zip(&mut tiny) {
            if !*t && each(b) < least {
                (*t, again) = (true, true);
            }
        }
        if !again {
            // Angles as whole numbers, fine enough to be the kit's shares.
            let value = |angle: f64| (angle * 1e12) as u64;
            let parts = std::iter::once(value(joined))
                .chain(done.iter().zip(&tiny).map(|(&b, &t)| if t { 0 } else { value(each(b)) }))
                .chain([value(unread)])
                .collect();
            let places = tiny.iter().enumerate().map(|(i, &t)| if t { 0 } else { i + 1 }).collect();
            return (parts, places);
        }
    }
}

/// The running scan: what is done, what is being read and what comes next.
fn scanning_page(lang: Lang, sp: &ScanProgress, reading: Option<&Reading>) -> Page {
    let total = sp.progress.bytes_on_disk;
    let mut page = Page {
        ring: Picture::new(lang, fmt::bytes(lang, total), lang.t(Msg::AppSpaceReadWord).into()),
        title: lang.t(Msg::AppSpaceScanningTitle).into(),
        caption: lang.t(Msg::AppSpaceNothingChanges).into(),
        figures: Some(scan_figures(lang, sp)),
        ..Default::default()
    };
    let Some(reading) = reading.filter(|r| r.known()) else {
        let current = if sp.progress.current.is_empty() { &sp.target } else { &sp.progress.current };
        page.path_read = Some(shown_path(current));
        return page;
    };
    let (ready, n) = (reading.ready(), reading.folders.len());
    page.lead = lang.fmt(Msg::AppSpaceReady, &[("done", &fmt::count(lang, ready as u64)), ("n", &fmt::count(lang, n as u64))]);

    // What is done keeps its place, and so its colour, until the scan ends.
    let parts: Vec<_> = reading.done.iter().filter(|d| d.bytes > 0).collect();
    let sizes: Vec<u64> = parts.iter().map(|d| d.bytes).collect();
    let (ring_parts, places) = running_parts(&sizes, ready, n);
    page.ring.pending = !ring_parts.is_empty();
    page.ring.parts = ring_parts;

    let largest = sizes.iter().copied().max().unwrap_or(1).max(1);
    let figures = |mut row: Row, bytes: u64, place: Option<usize>| {
        row.size = format!("~{}", fmt::bytes(lang, bytes));
        row.label = lang.fmt(Msg::AppSpaceAboutSize, &[("name", &row.name), ("size", &fmt::bytes(lang, bytes))]);
        if let Some(place) = place {
            row.bar = Some((bytes as f64 / largest as f64) as f32);
            row.colour = Some(place);
        }
        row
    };
    if let Some(i) = reading.current() {
        let mut row = Row::new(("reading", i), shown_path(&reading.folders[i].name));
        row.size = lang.t(Msg::AppSpaceReading).into();
        row.label = format!("{}, {}", row.name, row.size);
        page.rows.push(row);
    }
    let named = parts.iter().zip(&places).rev().filter_map(|(d, &place)| d.folder.map(|f| (place, f, d.bytes)));
    let mut shown = 0;
    let mut rest = 0u64;
    for (place, folder, bytes) in named {
        if shown < DONE_SHOWN {
            shown += 1;
            let row = Row::new(("done", folder), shown_path(&reading.folders[folder].name));
            page.rows.push(figures(row, bytes, Some(place)));
        } else {
            rest = rest.saturating_add(bytes);
        }
    }
    // Folders passed between two reports are in the row of the others, and counted nowhere else.
    let mut finished = ready;
    if let Some((small, &place)) = parts.iter().zip(&places).find(|(d, _)| d.folder.is_none()) {
        let row = Row::new("small", lang.t(Msg::AppSpaceSmall).to_string());
        page.rows.push(figures(row, small.bytes, Some(place)));
        finished = reading.done.iter().filter(|d| d.folder.is_some()).count();
    }
    if finished > shown {
        let count = fmt::count(lang, (finished - shown) as u64);
        let row = Row::new("ready", lang.fmt(Msg::AppSpaceMoreReady, &[("n", &count)]));
        page.rows.push(if rest > 0 { figures(row, rest, None) } else { row });
    }
    let pending = reading.pending();
    for i in pending.clone().take(PENDING_SHOWN) {
        let mut row = Row::new(("pending", i), shown_path(&reading.folders[i].name));
        row.pending = true;
        row.label = lang.fmt(Msg::AppSpaceQueued, &[("name", &row.name)]);
        page.rows.push(row);
    }
    if pending.len() > PENDING_SHOWN {
        let count = fmt::count(lang, (pending.len() - PENDING_SHOWN) as u64);
        page.rows.push(Row::line("to-read", lang.fmt(Msg::AppSpaceMoreToRead, &[("n", &count)])));
    }
    page
}

/// The running scan's figures and who started it.
pub(super) fn scan_figures(lang: Lang, sp: &ScanProgress) -> String {
    let who = match &sp.by {
        ScanBy::Human => lang.t(Msg::AppHumanScan).to_string(),
        ScanBy::Agent(name) => shown_name(name),
    };
    let figures = [("files", fmt::count(lang, sp.progress.files)), ("size", fmt::bytes(lang, sp.progress.bytes_on_disk))];
    let figures: Vec<(&str, &str)> = figures.iter().map(|(name, value)| (*name, value.as_str())).collect();
    format!("{} ({who})", lang.fmt(Msg::AppScanning, &figures))
}

// Drawing.

/// Words in at most `rows` lines of the room's width, whole in their accessible name.
pub(super) fn words(ui: &mut Ui, font: FontId, colour: Color32, text: &str, rows: usize, centred: bool) -> egui::Response {
    let width = ui.available_width();
    let mut job = LayoutJob::simple(text.to_string(), font, colour, width);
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
pub(super) fn line(ui: &Ui, text: &str, font: FontId, colour: Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_string(), font, colour);
    job.wrap = egui::text::TextWrapping { max_width: width.max(1.0), max_rows: 1, break_anywhere: true, ..Default::default() };
    ui.painter().layout_job(job)
}

/// The chevron of a row that opens: the kit's icons do not have one yet.
pub(super) fn chevron(painter: &egui::Painter, centre: Pos2, down: bool, colour: Color32) {
    let at = |x: f32, y: f32| centre + if down { vec2(y, x) } else { vec2(x, y) };
    painter.add(Shape::line(vec![at(-2.0, -4.0), at(2.0, 0.0), at(-2.0, 4.0)], Stroke::new(1.5, colour)));
}

/// A row in `rect`, its content from `rect.left() + pad`.
fn paint_row(ui: &Ui, d: Density, rect: Rect, pad: f32, row: &Row) {
    let p = Palette::of(ui);
    let painter = ui.painter();
    let regular = d == Density::Regular;
    let (mid, right) = (rect.center().y, rect.right());
    let chip = d.pick(14.0, 10.0, 10.0);
    let gap = d.pick(14.0, 10.0, 8.0);
    let mut left = rect.left() + pad + if row.indent { chip + gap } else { 0.0 };
    let ink = if row.pending { p.text_3 } else { p.text };
    let text = |galley: Arc<egui::Galley>, x: f32, mid: f32| {
        painter.galley(pos2(x, mid - galley.size().y / 2.0), galley, ink);
    };
    if row.plain {
        let x = left + chip + gap;
        text(line(ui, &row.name, Text::Body.font(d), p.text_2, right - x), x, mid);
        return;
    }
    if let Some(colour) = row.colour {
        let square = Rect::from_center_size(pos2(left + chip / 2.0, mid), vec2(chip, chip));
        let colour = p.segments[colour % p.segments.len()];
        if p.high_contrast {
            painter.rect_stroke(square, 4.0, Stroke::new(1.0, colour), StrokeKind::Inside);
        } else {
            painter.rect_filled(square, 4.0, colour);
        }
    }
    left += chip + gap;

    let chevron_width = d.pick(20.0, 16.0, 16.0);
    if let Some(down) = row.chevron {
        chevron(painter, pos2(right - chevron_width / 2.0, mid), down, p.text_2);
    }
    let size_right = right - chevron_width - d.pick(8.0, 4.0, 4.0);
    let size_width = d.pick(84.0, 72.0, 72.0);
    let strong = Text::Strong.font(d);
    let size = line(ui, &row.size, strong.clone(), ink, size_width);
    let mut name_right = size_right - size_width;
    if regular && !row.percent.is_empty() {
        let small = line(ui, &row.percent, Text::Small.font(d), p.text_2, size_width);
        let top = mid - (size.size().y + small.size().y) / 2.0;
        painter.galley(pos2(size_right - size.size().x, top), size.clone(), ink);
        painter.galley(pos2(size_right - small.size().x, top + size.size().y), small, p.text_2);
    } else {
        text(size.clone(), size_right - size.size().x, mid);
        if !regular {
            let percent = line(ui, &row.percent, Text::Small.font(d), p.text_2, 40.0);
            text(percent.clone(), name_right - percent.size().x, mid);
            name_right -= 40.0;
        }
    }
    // The bar, where there is room for it beside the name.
    let with_bar = (regular || rect.width() - pad >= 460.0) && (row.bar.is_some() || row.pending);
    let name_width = if with_bar {
        (rect.width() * 0.3).clamp(150.0, 190.0)
    } else if row.percent.is_empty() {
        // Nothing stands between the name and the size.
        size_right - size.size().x - gap - left
    } else {
        name_right - gap - left
    };
    text(line(ui, &row.name, strong, ink, name_width), left, mid);
    if with_bar {
        let from = left + name_width + 12.0;
        let to = size_right - size_width - if regular { 12.0 } else { 52.0 };
        if to > from {
            let track = Rect::from_min_max(pos2(from, mid - 6.0), pos2(to, mid + 6.0));
            painter.rect_filled(track, 6.0, p.track);
            if let (Some(share), Some(colour)) = (row.bar, row.colour) {
                let mut filled = track;
                filled.set_width((track.width() * share).max(4.0));
                let colour = p.segments[colour % p.segments.len()];
                if p.high_contrast {
                    painter.rect_stroke(filled, 6.0, Stroke::new(1.0, colour), StrokeKind::Inside);
                } else {
                    painter.rect_filled(filled, 6.0, colour);
                }
            }
        }
    }
}

/// What the ring shows.
#[derive(Default)]
struct Picture {
    parts: Vec<u64>,
    centre: String,
    under: String,
    /// The image's accessible name.
    name: String,
    /// The share of the quarantine's ring that is filled, and its accessible name.
    held: Option<(f32, String)>,
    /// The last part is what a running scan has not done: drawn as empty.
    pending: bool,
    /// The accessible name of each part that can be chosen; none for a ring that is only seen.
    segments: Vec<String>,
}

impl Picture {
    fn new(lang: Lang, centre: String, under: String) -> Picture {
        let name = lang.fmt(Msg::AppSpaceRingName, &[("centre", &centre), ("under", &under)]);
        Picture { centre, under, name, ..Default::default() }
    }
}

/// Which segment of the ring the person is at.
#[derive(Default)]
struct Picked {
    hovered: Option<usize>,
    focused: Option<usize>,
    clicked: Option<usize>,
    /// The click was the keyboard's or assistive technology's.
    keyboard: bool,
}

// The radii, as shares of the plate's, and the angles of the parts: a copy of `ui/kit/disk.rs`,
// for what its ring does not have yet (a held ring without a moved slice, parts that can be
// chosen, an empty part).
const OUTER: f32 = 0.946;
const INNER: f32 = 0.634;
const HELD_OUTER: f32 = 0.570;
const HELD_INNER: f32 = 0.495;
const CORE: f32 = 0.43;
const ROOM: f32 = 1.1;
const LEAST: f32 = 0.05;
const GAP: f32 = 0.018;

/// The angles of each value, clockwise from the top, together a whole turn (`ui/kit/disk.rs`).
fn angles(values: &[u64]) -> Vec<(f32, f32)> {
    let total: f64 = values.iter().map(|&v| v as f64).sum();
    let shown = |v: u64| if total > 0.0 { ((v as f64 / total) as f32 * TAU).max(LEAST) } else { TAU / values.len() as f32 };
    let raw: Vec<f32> = values.iter().map(|&v| if v == 0 && total > 0.0 { 0.0 } else { shown(v) }).collect();
    let sum: f32 = raw.iter().sum();
    let mut from = 0.0;
    raw.iter()
        .map(|a| {
            let a = a * TAU / sum.max(f32::EPSILON);
            let span = (from, from + a);
            from += a;
            span
        })
        .collect()
}

fn at_angle(c: Pos2, r: f32, a: f32) -> Pos2 {
    c + r * vec2(a.sin(), -a.cos())
}

fn arc(c: Pos2, r: f32, (from, to): (f32, f32), steps: usize) -> impl DoubleEndedIterator<Item = Pos2> {
    (0..=steps).map(move |i| at_angle(c, r, from + (to - from) * i as f32 / steps as f32))
}

fn steps((from, to): (f32, f32), radius: f32) -> usize {
    (((to - from) * radius / 4.0).ceil() as usize).max(2)
}

/// The closed edge of the part of a ring between two radii and two angles.
fn edge(c: Pos2, inner: f32, outer: f32, span: (f32, f32)) -> Vec<Pos2> {
    let n = steps(span, outer);
    let mut points: Vec<Pos2> = arc(c, outer, span, n).chain(arc(c, inner, span, n).rev()).collect();
    points.push(points[0]);
    points
}

fn sector(painter: &egui::Painter, c: Pos2, inner: f32, outer: f32, span: (f32, f32), fill: Color32) {
    let n = steps(span, outer);
    let mut mesh = epaint::Mesh::default();
    for (i, (o, inside)) in arc(c, outer, span, n).zip(arc(c, inner, span, n)).enumerate() {
        mesh.colored_vertex(o, fill);
        mesh.colored_vertex(inside, fill);
        if i > 0 {
            let k = 2 * i as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k, k - 1, k + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::line(edge(c, inner, outer, span), Stroke::new(0.75, fill)));
}

fn segment_id(i: usize) -> egui::Id {
    egui::Id::unique(("space-segment", i))
}

/// The ring, the only place that draws it: the kit's image, the quarantine's arc, what a scan
/// has not done, and each part as a thing of its own, chosen by pointer, keyboard (one Tab stop,
/// moved with the arrows) or assistive technology. `marked` is the segment whose row is under
/// the pointer. The kit's motion for a scan's segments and for opening a folder goes here.
fn picture(ui: &mut Ui, side: f32, data: &Picture, current: &mut usize, marked: Option<usize>) -> Picked {
    let p = Palette::of(ui);
    let count = data.segments.len();
    let mut picked = Picked::default();
    *current = (*current).min(count.saturating_sub(1));
    let focused = ui.memory(|m| m.focused()).and_then(|id| (0..count).find(|&i| segment_id(i) == id));
    if let Some(mut at) = focused {
        let step = ui.input_mut(|i| {
            let mut key = |k| i.consume_key(egui::Modifiers::NONE, k);
            if key(egui::Key::ArrowRight) || key(egui::Key::ArrowDown) {
                Some(1)
            } else if key(egui::Key::ArrowLeft) || key(egui::Key::ArrowUp) {
                Some(count - 1)
            } else {
                None
            }
        });
        if let Some(step) = step {
            at = (at + step) % count;
            ui.memory_mut(|m| m.request_focus(segment_id(at)));
        }
        *current = at;
        picked.focused = Some(at);
    }

    // The kit's under-line is fitted into the core here: a folder's name may be long.
    let plate = side / 2.0 / ROOM;
    let small = FontId::new((side * 0.038).max(11.0), Weight::Regular.family());
    let room = plate * CORE * 1.8;
    let fits = |text: &str| ui.painter().layout_no_wrap(text.to_string(), small.clone(), p.text).size().x <= room;
    let mut under = data.under.clone();
    let mut kept = under.chars().count();
    while kept > 1 && !fits(&under) {
        kept -= 1;
        under = format!("{}...", data.under.chars().take(kept).collect::<String>());
    }
    let ring = Ring { parts: data.parts.clone(), centre: data.centre.clone(), under, name: data.name.clone(), ..Default::default() };
    let response = disk::ring(ui, side, &ring, 0.0);
    let c = response.rect.center();
    let (outer, inner) = (plate * OUTER, plate * INNER);
    let spans: Vec<(f32, f32)> = angles(&data.parts).into_iter().map(|(a, b)| (a + GAP / 2.0, (b - GAP / 2.0).max(a + GAP / 2.0))).collect();
    let painter = ui.painter().clone();
    if let Some(&span) = spans.last().filter(|_| data.pending) {
        sector(&painter, c, inner - 1.0, outer + 1.0, span, p.track);
    }
    if let Some((share, name)) = &data.held {
        let span = (0.0, (share * TAU).clamp(5.0_f32.to_radians(), TAU));
        let (held_inner, held_outer) = (plate * HELD_INNER, plate * HELD_OUTER);
        if p.high_contrast {
            painter.add(Shape::line(edge(c, held_inner, held_outer, span), Stroke::new(1.0, p.amber_fill)));
        } else {
            sector(&painter, c, held_inner, held_outer, span, p.amber_fill);
        }
        let middle = at_angle(c, (held_inner + held_outer) / 2.0, span.1 / 2.0);
        let node = ui.interact(Rect::from_center_size(middle, vec2(4.0, 4.0)), egui::Id::unique("space-held"), Sense::hover());
        node.widget_info(|| WidgetInfo::labeled(Role::Image, true, name));
    }

    let outline = |i: usize, colour: Color32| {
        if let Some(&span) = spans.get(i) {
            painter.add(Shape::line(edge(c, inner, outer, span), Stroke::new(2.0, colour)));
        }
    };
    // A node for each part; only the current one is a Tab stop.
    for (i, (name, span)) in data.segments.iter().zip(&spans).enumerate() {
        let middle = at_angle(c, (inner + outer) / 2.0, (span.0 + span.1) / 2.0);
        let sense = if i == *current { Sense::click() } else { Sense::CLICK };
        let node = ui.interact(Rect::from_center_size(middle, vec2(2.0, 2.0)), segment_id(i), sense);
        node.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        if node.has_focus() {
            let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(node.id, filter));
        }
        if node.clicked() {
            (picked.clicked, picked.keyboard) = (Some(i), !node.clicked_by(egui::PointerButton::Primary));
        }
    }
    // The pointer is on a part by its radius and angle, not by a box.
    if count > 0 {
        let hit = ui.interact(response.rect, egui::Id::unique("space-ring"), Sense::CLICK);
        let under_pointer = hit.hover_pos().or(hit.interact_pointer_pos()).and_then(|at| {
            let v = at - c;
            let angle = v.x.atan2(-v.y).rem_euclid(TAU);
            (inner..=outer).contains(&v.length()).then(|| spans.iter().take(count).position(|s| (s.0..=s.1).contains(&angle))).flatten()
        });
        picked.hovered = under_pointer;
        if hit.clicked() {
            (picked.clicked, picked.keyboard) = (under_pointer, false);
        }
        if under_pointer.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    if let Some(i) = marked.or(picked.hovered) {
        outline(i, p.text);
    }
    if let Some(i) = picked.focused {
        outline(i, p.focus);
    }
    picked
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

impl Screen {
    fn draw(&mut self, ui: &mut Ui, lang: Lang, core: &Arc<AppCore>, d: Density, mut page: Page) {
        // Escape goes back, when nothing else uses it.
        if page.back.is_some() && !egui::Popup::is_any_open(ui.ctx()) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.back(ui, true);
        }
        let area = ui.available_rect_before_wrap();
        if d == Density::Tiny || area.height() < SHORT {
            // The whole page scrolls as one, without the ring.
            let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(("space-page", self.at));
            if std::mem::take(&mut self.to_top) {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            super::kit::scroll(ui, scroll, |ui| {
                ui.set_max_width((area.width() - super::kit::gutter()).max(1.0));
                self.head(ui, lang, d, &page, true);
                if matches!(page.buttons, Buttons::Scan) {
                    ui.add_space(UNDER_LEAD - ui.spacing().item_spacing.y);
                } else {
                    ui.add_space(8.0);
                    self.rows(ui, lang, d, 0.0, &mut page);
                    ui.add_space(8.0);
                }
                self.buttons(ui, lang, core, d, &page.buttons);
                ui.add_space(4.0);
            });
            return;
        }

        let (left_width, gap) = (d.pick(380.0, 190.0, 190.0), d.pick(28.0, 14.0, 14.0));
        let right = Rect::from_min_max(pos2(area.left() + left_width + gap, area.top()), pos2(area.right(), area.bottom() - 4.0));
        let mut head = ui.new_child(UiBuilder::new().max_rect(right));
        self.head(&mut head, lang, d, &page, d != Density::Regular);
        let top = head.min_rect().bottom() + d.pick(14.0, 8.0, 8.0);
        let buttons = self.buttons_height(ui, lang, d, &page.buttons, right.width());
        // The first run has nothing to list: its button stands under the words.
        let first = matches!(page.buttons, Buttons::Scan);
        let buttons_top = if first { head.min_rect().bottom() + UNDER_LEAD } else { right.bottom() - buttons };
        let under = if buttons > 0.0 { d.pick(14.0, 8.0, 8.0) } else { 0.0 };
        let list = Rect::from_min_max(pos2(right.left() - REACH, top), pos2(right.right(), (buttons_top - under).max(top)));
        let mut list_ui = ui.new_child(UiBuilder::new().max_rect(list));
        list_ui.set_clip_rect(list.intersect(ui.clip_rect()));
        let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(("space-list", self.at));
        if std::mem::take(&mut self.to_top) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let listed = super::kit::scroll(&mut list_ui, scroll, |ui| {
            // Always beside the scroll bar, shown or not, so that the sizes stay where they are.
            ui.set_max_width((list.width() - super::kit::gutter()).max(1.0));
            self.rows(ui, lang, d, REACH, &mut page)
        })
        .inner;

        // The ring, after the list in the order of Tab.
        let regular = d == Density::Regular;
        let figures = page.figures.as_deref().filter(|_| regular);
        let under_ring: Vec<&str> = figures.into_iter().chain(Some(page.caption.as_str()).filter(|c| regular && !c.is_empty())).collect();
        let small = Text::Small.font(d);
        let caption = match under_ring.as_slice() {
            [] => 0.0,
            lines => {
                let height = |t: &&str| ui.painter().layout(t.to_string(), small.clone(), Color32::PLACEHOLDER, left_width).size().y;
                (lines.iter().map(height).sum::<f32>() + 4.0 * lines.len() as f32).max(40.0)
            }
        };
        let side = if regular { (area.height() - caption.max(40.0) - 8.0).min(370.0) } else { area.height().min(180.0) }.min(left_width).max(1.0);
        let from = area.top() + ((area.height() - side - caption) / 2.0).max(0.0);
        let square = Rect::from_min_size(pos2(area.left() + (left_width - side) / 2.0, from), vec2(side, side));
        let mut ring = ui.new_child(UiBuilder::new().max_rect(square));
        let picked = picture(&mut ring, side, &page.ring, &mut self.segment, listed.marked);
        if caption > 0.0 {
            let below = Rect::from_min_max(pos2(area.left(), square.bottom() + 4.0), pos2(area.left() + left_width, area.bottom()));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(below));
            let p = Palette::of(&ui);
            ui.spacing_mut().item_spacing.y = 4.0;
            for text in &under_ring {
                words(&mut ui, small.clone(), p.text_2, text, 3, true);
            }
        }
        let p = Palette::of(ui);
        for h in &listed.highlights {
            if Some(h.segment) == picked.hovered || Some(h.segment) == picked.focused {
                h.painter.set(h.shape, epaint::RectShape::filled(h.rect, 6.0, p.card));
            }
        }
        if let Some(i) = picked.clicked {
            self.choose(ui, i, picked.keyboard);
        }

        if buttons > 0.0 {
            let rect = Rect::from_min_max(pos2(right.left(), buttons_top), pos2(right.right(), right.bottom().max(buttons_top + buttons)));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(rect));
            self.buttons(&mut ui, lang, core, d, &page.buttons);
        }
        ui.advance_cursor_after_rect(area);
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

    /// The back button, the title, the lead and what stands under it.
    fn head(&mut self, ui: &mut Ui, lang: Lang, d: Density, page: &Page, with_figures: bool) {
        let p = Palette::of(ui);
        ui.spacing_mut().item_spacing.y = d.pick(6.0, 3.0, 3.0);
        if let Some(name) = &page.back {
            let to = lang.fmt(Msg::AppSpaceBackTo, &[("name", name)]);
            let mut button = Button { name: Some(&to), ..Button::new(Kind::Quiet, Icon::Back, name, d) };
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
        words(ui, Text::Title.font(d), p.text, &page.title, 2, false);
        if !page.lead.is_empty() {
            let (font, rows) = if page.path { (Text::Mono.font(d), 1) } else { (Text::Body.font(d), 2) };
            words(ui, font, p.text_2, &page.lead, rows, false);
        }
        if let Some(figures) = page.figures.as_ref().filter(|_| with_figures) {
            words(ui, Text::Small.font(d), p.text_2, figures, 2, false);
        }
        if let Some(path) = &page.path_read {
            words(ui, Text::Mono.font(d), p.text_2, path, 1, false);
        }
    }

    /// The list, and under "About this scan" what it opens. The kit's motion for rows that
    /// enter goes here.
    fn rows(&mut self, ui: &mut Ui, lang: Lang, d: Density, pad: f32, page: &mut Page) -> Listed {
        let p = Palette::of(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut listed = Listed::default();
        let height = d.pick(48.0, 30.0, 28.0);
        let width = ui.available_width();
        for row in &page.rows {
            let sense = match row.act {
                Some(_) => Sense::click(),
                None => Sense::hover(),
            };
            let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let response = ui.interact(rect, row.id, sense);
            let role = if row.act.is_some() { Role::Button } else { Role::Label };
            response.widget_info(|| WidgetInfo::labeled(role, true, &row.label));
            // A row that opens in place says whether it is open.
            let open = match row.act {
                Some(Act::Others) => Some(self.open_others.contains(&self.at)),
                Some(Act::About) => Some(self.details),
                Some(Act::Open(_)) | None => None,
            };
            if let Some(open) = open {
                ui.ctx().accesskit_node_builder(row.id, |n| n.set_expanded(open));
            }
            let shape = ui.painter().add(Shape::Noop);
            if response.hovered() && row.act.is_some() {
                ui.painter().set(shape, epaint::RectShape::filled(rect, 6.0, p.card));
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.hovered() {
                listed.marked = row.segment;
            }
            if let Some(segment) = row.segment {
                listed.highlights.push(Highlight { segment, painter: ui.painter().clone(), shape, rect });
            }
            ui.painter().hline(rect.left() + pad..=rect.right(), rect.bottom() - 0.5, Stroke::new(1.0, p.border));
            paint_row(ui, d, rect, pad, row);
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
            if response.clicked() {
                match row.act {
                    Some(Act::Open(n)) => {
                        self.enter(n);
                        self.focus_next = (!response.clicked_by(egui::PointerButton::Primary)).then_some(Next::Back);
                    }
                    Some(Act::Others) => {
                        if !self.open_others.remove(&self.at) {
                            self.open_others.insert(self.at);
                        }
                    }
                    Some(Act::About) => {
                        self.details = !self.details;
                        self.reveal = self.details;
                    }
                    None => {}
                }
                ui.ctx().request_repaint();
            }
        }
        if !page.about.is_empty() {
            let indent = pad + d.pick(28.0, 20.0, 18.0);
            let shown = ui
                .horizontal(|ui| {
                    ui.add_space(indent);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.add_space(6.0);
                        for text in &page.about {
                            words(ui, Text::Small.font(d), p.text, text, usize::MAX, false);
                        }
                        self.faster(ui, lang, d, Palette::of(ui).text);
                        words(ui, Text::Small.font(d), p.text_2, lang.t(Msg::AppScanFasterHint), usize::MAX, false);
                        ui.add_space(4.0);
                    });
                })
                .response;
            if std::mem::take(&mut self.reveal) {
                shown.scroll_to_me(Some(Align::BOTTOM));
            }
        }
        listed
    }

    /// The "Scan faster" box.
    fn faster(&mut self, ui: &mut Ui, lang: Lang, d: Density, ink: Color32) -> egui::Response {
        // A box with nothing in it is seen by its outline alone.
        let own = ui.visuals().widgets.inactive.bg_stroke.color;
        ui.visuals_mut().widgets.inactive.bg_stroke.color = Palette::of(ui).outline;
        let response = ui.checkbox(&mut self.scan_faster, Text::Body.rich(d, lang.t(Msg::AppScanFaster)).color(ink));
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
                (Kind::Quiet, Icon::Disk, lang.t(Msg::AppSpaceAgain)),
            ],
            Buttons::Folder(_) => vec![(Kind::Quiet, Icon::Help, lang.t(Msg::AppSpaceWhat))],
        }
    }

    /// The height they take in `width`: one line, or each on its own.
    fn buttons_height(&self, ui: &Ui, lang: Lang, d: Density, buttons: &Buttons, width: f32) -> f32 {
        let kinds = Screen::kinds(lang, buttons);
        if kinds.is_empty() {
            return 0.0;
        }
        let mut widths: Vec<f32> =
            kinds.iter().map(|(kind, icon, text)| Button::new(*kind, *icon, text, d).measure(ui, width).x).collect();
        if matches!(buttons, Buttons::Scan) {
            let font = Text::Body.font(d);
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
                let mut button = Button::new(kind, icon, text, d);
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
