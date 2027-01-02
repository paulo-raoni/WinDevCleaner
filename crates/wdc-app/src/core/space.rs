//! The scan and the tree of where the space is.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

use wdc_core::apply::ApplyReport;
use wdc_core::fsops;
use wdc_core::quarantine::{self, Entry, VOLUME_FOLDER};
use wdc_core::rules::{canon, native};
use wdc_core::scan::{Progress, ScanReport, DEDUP_THRESHOLD, NO_PARENT};
use wdc_core::tools;

use super::notice::Who;
use super::{AppCore, View};

/// Threads of a scan started with the "Scan faster" switch.
const FASTER_JOBS: usize = wdc_core::scan::MAX_JOBS;

/// The least time between two redraws that a scan's progress asks for: with the frame egui
/// takes off the wait, at most 4 a second.
const PROGRESS_REDRAW: Duration = Duration::from_millis(270);

/// Who started the scan in progress.
#[derive(Clone, Debug, PartialEq)]
pub enum ScanBy {
    Human,
    Agent(String),
}

#[derive(Clone, Debug)]
pub struct ScanProgress {
    pub by: ScanBy,
    pub target: String,
    pub progress: Progress,
}

/// The latest scan and the index the tree view needs.
#[derive(Clone)]
pub struct Loaded {
    pub report: Arc<ScanReport>,
    pub children: Arc<Vec<Vec<u32>>>,
    /// The real path of each of the report's roots, in their order, where it was found: a root
    /// is named as it was asked, which may be a short name or go through a link.
    pub real: Arc<Vec<Option<String>>>,
}

/// The real, long path of a scanned root, without the verbatim prefix Windows gives it. None
/// when it cannot be found, and then the root has the given name alone.
fn real_path(given: &str) -> Option<String> {
    let real = std::fs::canonicalize(wdc_core::rules::native(&whole(given))).ok()?;
    Some(plain(&real.to_string_lossy()))
}

/// A drive written alone, with its separator: `C:` is to Windows the folder last current on
/// that drive. A precaution: a report's root is absolute already.
fn whole(given: &str) -> String {
    if given.ends_with(':') {
        format!("{given}\\")
    } else {
        given.to_string()
    }
}

/// `\\?\C:\dir` as `C:\dir`, and `\\?\UNC\server\share` as `\\server\share`.
fn plain(path: &str) -> String {
    match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_string(),
    }
}

#[derive(Default)]
pub struct State {
    pub loaded: Option<Loaded>,
    pub scanning: Option<ScanProgress>,
    /// Folder the view should show, and a counter so the view knows it changed. When an agent
    /// looks at a folder, the view follows it.
    pub focus: Option<u32>,
    pub focus_seq: u64,
    /// The loaded scan was of the default read scope.
    pub default_scope: bool,
    /// The volume of the first scanned folder and its free space, as last asked.
    pub disk: Option<Disk>,
    /// What the quarantine held when last asked.
    pub held: Vec<Entry>,
    /// What was moved after the loaded scan and has not come back: it is taken out of the scan.
    pub left: Vec<Entry>,
    /// The tool's quarantine folder in the data folder.
    pub quarantine: Option<String>,
    /// How far the running scan is, folder by folder.
    pub reading: Option<Reading>,
    /// Counts the scans started, and the number of the one that gave the loaded result: the
    /// screen tells by it whether a result is of the scan it watched.
    pub scans: u64,
    pub loaded_scan: u64,
    /// What the screen should show, taken once: a folder opened and the small ones listed.
    pub show: Option<Show>,
}

/// The same move of the same item.
fn same(a: &Entry, b: &Entry) -> bool {
    a.id == b.id && a.moved_at == b.moved_at
}

impl State {
    /// Keeps what an ended apply moved out of the scan, so that it stays out after a purge.
    pub fn moved(&mut self, report: &ApplyReport) {
        for e in report.items.iter().filter_map(|i| i.moved.as_ref()) {
            if !self.left.iter().any(|l| same(l, e)) {
                self.left.push(e.clone());
            }
        }
    }

    /// Takes what was worked out from `known` as what has left, with what was recorded since.
    fn keep_left(&mut self, mut left: Vec<Entry>, known: &[Entry], started_unix_ms: u64) {
        let since = self.left.iter().filter(|e| !known.iter().any(|k| same(k, e)));
        let since: Vec<Entry> = since.filter(|e| e.moved_at.saturating_mul(1000) >= started_unix_ms).cloned().collect();
        left.extend(since.into_iter().filter(|e| !left.iter().any(|l| same(l, e))).collect::<Vec<_>>());
        self.left = left;
    }
}

/// A view the screen should show, when something other than a click on it decides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Show {
    /// The folder whose contents are shown; none is the top.
    pub at: Option<u32>,
    /// The "Other items" row is open.
    pub others: bool,
    /// "About this scan" is open.
    pub about: bool,
}

/// A volume, such as `C:\`, and its free space, where it can be told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    pub volume: String,
    pub free: Option<u64>,
}

fn disk_of(path: &std::path::Path) -> Option<Disk> {
    let volume = fsops::volume_root(path)?;
    let free = fsops::free_space(&native(&volume));
    Some(Disk { volume, free })
}

/// What was moved after a scan that started at `started_unix_ms` and is still away: `known` and
/// what is `held`, without what has come back to where it was. It looks at the disk for what is
/// no longer held: only the very item (a restore is a rename and keeps its file ID) has come back,
/// so a folder that its program made again is still away, and so is what cannot be asked.
fn left_after(started_unix_ms: u64, known: Vec<Entry>, held: &[Entry]) -> Vec<Entry> {
    let mut left = known;
    for e in held {
        if !left.iter().any(|l| same(l, e)) {
            left.push(e.clone());
        }
    }
    left.retain(|e| {
        e.moved_at.saturating_mul(1000) >= started_unix_ms
            && (held.iter().any(|h| same(h, e)) || fsops::file_id(&native(&e.original)).as_ref() != Some(&e.file_id))
    });
    left
}

/// What the disk was asked for, to be kept by the screen.
struct Asked {
    disk: Option<Disk>,
    held: Vec<Entry>,
    left: Vec<Entry>,
    /// What was known to have left when the disk was asked.
    known: Vec<Entry>,
    /// The start of the scan that was loaded then.
    started: Option<u64>,
}

impl AppCore {
    /// Runs a scan on the calling thread, in background mode for this thread only, and shows
    /// its result in the window.
    pub(crate) fn scan(&self, by: ScanBy, args: &tools::ScanArgs, cancel: Option<&AtomicBool>) -> Value {
        let _one_at_a_time = self.scan_lock.lock().unwrap();
        let _background = wdc_core::background::ThreadBackground::enter();
        let number = self.announce(by.clone(), args.target.clone(), || Reading::of(args));
        let mut on_progress = |p: &Progress| self.scan_progress(p);
        let (report, summary) = tools::run_scan(args, &self.data_dir, Some(&mut on_progress), cancel);
        let children = report.children_index();
        // Here, on the scan's own thread and with nothing locked: it asks the disk.
        let real = report.roots.iter().map(|r| real_path(&r.path)).collect();
        let first = report.roots.first().map(|r| native(&r.path)).unwrap_or_else(|| self.data_dir.clone());
        let disk = disk_of(&first);
        let held = quarantine::list(&self.data_dir);
        let known = self.shared.lock().unwrap().space.left.clone();
        let left = left_after(report.started_unix_ms, known.clone(), &held);
        let folder = self.data_dir.join("quarantine").to_string_lossy().into_owned();
        // What grew since the previous scan of the same folders, ready in the growth view.
        let diff = tools::run_diff(&self.data_dir, wdc_core::diff::DiffOptions::default()).map(Arc::new);
        {
            let mut s = self.shared.lock().unwrap();
            s.space.scanning = None;
            s.space.reading = None;
            s.space.loaded_scan = number;
            s.space.default_scope = args.default_scope;
            s.space.disk = disk;
            s.space.held = held;
            s.space.keep_left(left, &known, report.started_unix_ms);
            s.space.quarantine = Some(folder);
            s.space.show = None;
            let who = match &by {
                ScanBy::Human => Who::You,
                ScanBy::Agent(client) => Who::Agent(client.clone()),
            };
            s.follow(View::Space, who);
            s.growth.scan_finished(diff);
            s.system.scan_finished(&summary);
            s.space.focus = report.roots.iter().find_map(|r| r.node);
            s.space.focus_seq += 1;
            s.space.loaded = Some(Loaded { report: Arc::new(report), children: Arc::new(children), real: Arc::new(real) });
        }
        self.ctx.request_repaint();
        summary
    }

    /// Says that a scan runs, and then lists its folders: listing takes a while, and a second
    /// click in that while must find the scan running. The list is asked before the walk starts,
    /// so that its reports can be told apart folder by folder. Gives the scan's number.
    fn announce(&self, by: ScanBy, target: String, list: impl FnOnce() -> Reading) -> u64 {
        let number = {
            let mut s = self.shared.lock().unwrap();
            s.space.scanning = Some(ScanProgress { by, target, progress: Progress::default() });
            s.space.reading = None;
            s.space.scans += 1;
            s.space.scans
        };
        self.ctx.request_repaint();
        let mut reading = list();
        reading.scan = number;
        self.shared.lock().unwrap().space.reading = Some(reading);
        number
    }

    /// Keeps the figures of the running scan, and asks for the redraw that shows the latest
    /// ones: a later report before it asks for nothing more.
    pub(crate) fn scan_progress(&self, progress: &Progress) {
        {
            let mut s = self.shared.lock().unwrap();
            if let Some(sp) = s.space.scanning.as_mut() {
                sp.progress = progress.clone();
            }
            if let Some(reading) = s.space.reading.as_mut() {
                reading.progress(progress);
            }
        }
        self.ctx.request_repaint_after(PROGRESS_REDRAW);
    }

    /// Asks the disk for what the Space screen shows besides the scan: the free space, what the
    /// quarantine holds and what has left since the scan. Not for every frame.
    pub(crate) fn refresh_space(&self) {
        let asked = self.ask_space();
        self.keep_space(asked);
    }

    fn ask_space(&self) -> Asked {
        let (first, started, known) = {
            let mut s = self.shared.lock().unwrap();
            if let Some(apply) = s.approval.last_apply.clone() {
                s.space.moved(&apply);
            }
            let report = s.space.loaded.as_ref().map(|l| l.report.clone());
            let first = report.as_ref().and_then(|r| r.roots.first()).map(|r| native(&r.path));
            (first, report.map(|r| r.started_unix_ms), s.space.left.clone())
        };
        let disk = disk_of(first.as_deref().unwrap_or(&self.data_dir));
        let held = quarantine::list(&self.data_dir);
        let left = started.map_or_else(Vec::new, |t| left_after(t, known.clone(), &held));
        Asked { disk, held, left, known, started }
    }

    fn keep_space(&self, asked: Asked) {
        let mut s = self.shared.lock().unwrap();
        s.space.disk = asked.disk;
        s.space.held = asked.held;
        // A scan that finished meanwhile has its own.
        if s.space.loaded.as_ref().map(|l| l.report.started_unix_ms) == asked.started {
            s.space.keep_left(asked.left, &asked.known, asked.started.unwrap_or(0));
        }
        s.space.quarantine = Some(self.data_dir.join("quarantine").to_string_lossy().into_owned());
    }

    /// Starts a scan of the default read scope for the human (the Scan button). With `faster`
    /// (the "Scan faster" switch) the scan walks with [`FASTER_JOBS`] threads, each in
    /// background mode, and returns the same report.
    pub(crate) fn start_human_scan(self: &Arc<Self>, faster: bool) {
        if self.shared.lock().unwrap().space.scanning.is_some() {
            return;
        }
        let me = self.clone();
        std::thread::Builder::new()
            .name("scan".into())
            .spawn(move || {
                if let Ok(mut args) = tools::parse_scan_args(&Value::Null) {
                    if faster {
                        args.options.jobs = FASTER_JOBS;
                    }
                    me.scan(ScanBy::Human, &args, None);
                }
            })
            .ok();
    }

    /// The agent's `scan` call.
    pub(super) fn agent_scan(&self, args: &Value, cancel: &AtomicBool) -> Result<Value, String> {
        let parsed = tools::parse_scan_args(args)?;
        let client = self.control.state().client.unwrap_or_default();
        Ok(self.scan(ScanBy::Agent(client), &parsed, Some(cancel)))
    }

    /// The agent's `tree` call.
    pub(super) fn agent_tree(&self, args: &Value) -> Result<Value, String> {
        let (path, limit) = tools::parse_tree_args(args)?;
        let who = self.who_is_the_agent();
        let mut s = self.shared.lock().unwrap();
        let result = {
            let report = s.space.loaded.as_ref().map(|l| l.report.clone());
            tools::run_tree(report.as_deref(), &path, limit)
        };
        if result.is_ok() && s.held() {
            // The person is deciding: the tree stays where it is, and they are told.
            s.follow(View::Space, who);
        } else if result.is_ok() {
            // The view follows the agent to the folder it is looking at.
            let node = s.space.loaded.as_ref().and_then(|l| l.report.find_dir(&path));
            s.space.focus = node;
            s.space.focus_seq += 1;
        }
        drop(s);
        self.ctx.request_repaint();
        result
    }
}

// What the screen lists.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Folder,
    /// The files a folder holds itself.
    Files,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The folder's node; none for the loose files.
    pub node: Option<u32>,
    /// The folder's name; empty for the loose files.
    pub name: String,
    pub bytes: u64,
    pub kind: EntryKind,
}

/// The contents of one folder, or the top, as the screen lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Level {
    /// The largest first, ties by name. None is empty.
    pub entries: Vec<Item>,
    /// The sum of the entries.
    pub bytes: u64,
    /// Scanned folders are equal or inside one another: small files are counted twice, so there
    /// are no shares.
    pub doubled: bool,
}

/// What is taken out of a scan: the quarantine's folder and what was moved into it.
#[derive(Clone, Copy, Default)]
pub struct Aside<'a> {
    pub held: &'a [Entry],
    pub left: &'a [Entry],
    /// The quarantine folder in the data folder.
    pub folder: Option<&'a str>,
}

/// A path for comparing: one separator, no trailing one, one case.
fn key(path: &str) -> String {
    canon(path).replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// Whether `path` is `folder` or lies inside it; both as [`key`] writes them.
fn within(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

/// The names each scanned root goes by.
fn root_names<'a>(report: &'a ScanReport, real: &'a [Option<String>]) -> impl Iterator<Item = (u32, Vec<String>)> + 'a {
    report.roots.iter().enumerate().filter_map(move |(n, r)| {
        let names = std::iter::once(r.path.as_str()).chain(real.get(n).and_then(Option::as_deref));
        r.node.map(|node| (node, names.map(key).collect()))
    })
}

/// The node of the folder at `path` in each scanned root that holds it by one of its names:
/// roots inside one another each have their own copy of it.
fn nodes_at<'a>(
    report: &'a ScanReport,
    children: &'a [Vec<u32>],
    real: &'a [Option<String>],
    path: &str,
) -> impl Iterator<Item = u32> + 'a {
    let path = key(path);
    root_names(report, real).filter_map(move |(root, names)| {
        names.iter().filter(|name| within(&path, name)).find_map(|name| {
            path[name.len()..].split('\\').filter(|part| !part.is_empty()).try_fold(root, |node, part| {
                children[node as usize].iter().copied().find(|&c| report.dirs[c as usize].name.to_lowercase() == part)
            })
        })
    })
}

/// Whether two scanned roots are one folder or one lies inside the other, by any of their names.
fn doubled(report: &ScanReport, real: &[Option<String>]) -> bool {
    let roots: Vec<_> = root_names(report, real).collect();
    roots.iter().enumerate().any(|(i, (_, a))| {
        roots[i + 1..].iter().any(|(_, b)| a.iter().any(|a| b.iter().any(|b| within(a, b) || within(b, a))))
    })
}

/// The root whose folders stand at the top beside the other roots: the only one that could be
/// read, or the person's profile, which the default read scope lists first.
pub fn opened(report: &ScanReport, default_scope: bool) -> Option<u32> {
    let mut read = report.roots.iter().filter_map(|r| r.node);
    if let (Some(only), None) = (read.next(), read.next()) {
        return Some(only);
    }
    report.roots.first()?.node.filter(|_| default_scope)
}

/// How much of each folder is not the scan's to show.
#[derive(Default)]
struct Less {
    bytes: HashMap<u32, u64>,
    /// Folders taken out whole, with all below them.
    gone: HashSet<u32>,
}

impl Less {
    fn of(&self, report: &ScanReport, n: u32) -> u64 {
        report.dirs[n as usize].bytes.saturating_sub(self.bytes.get(&n).copied().unwrap_or(0))
    }

    /// Takes `bytes` out of a folder and of every folder that holds it.
    fn take(&mut self, report: &ScanReport, mut n: u32, bytes: u64) {
        while n != NO_PARENT {
            let less = self.bytes.entry(n).or_default();
            *less = less.saturating_add(bytes);
            n = report.dirs[n as usize].parent;
        }
    }

    fn inside_gone(&self, report: &ScanReport, mut n: u32) -> bool {
        while n != NO_PARENT {
            if self.gone.contains(&n) {
                return true;
            }
            n = report.dirs[n as usize].parent;
        }
        false
    }
}

fn parent_of(path: &str) -> &str {
    path.rsplit_once('\\').map_or("", |(parent, _)| parent)
}

/// The quarantine folder of an item stored at `stored`, when it is written as the tool writes
/// it: an index that says otherwise takes no folder of the scan out.
fn quarantine_of(stored: &str) -> Option<&str> {
    let q = parent_of(stored);
    let folder = parent_of(parent_of(q));
    let name = folder.rsplit('\\').next()?;
    (q.ends_with("\\q") && (name == "quarantine" || name == VOLUME_FOLDER)).then_some(folder)
}

fn less(report: &ScanReport, children: &[Vec<u32>], real: &[Option<String>], aside: &Aside) -> Less {
    let mut out = Less::default();
    let entries: Vec<&Entry> = aside.held.iter().chain(aside.left.iter().filter(|e| !aside.held.contains(e))).collect();
    // The quarantine folders the scan walked: the data folder's, those the entries are stored
    // in (`<folder>\<plan>\q\<n>`) and the one at the top of a drive.
    let mut folders: Vec<String> = aside.folder.map(key).into_iter().collect();
    folders.extend(entries.iter().filter_map(|e| quarantine_of(&key(&e.stored)).map(str::to_string)));
    folders.extend(
        report.roots.iter().map(|r| key(&r.path)).filter(|r| r.ends_with(':')).map(|drive| format!("{drive}\\{VOLUME_FOLDER}")),
    );
    let mut nodes: Vec<u32> = folders.iter().filter(|f| !f.is_empty()).flat_map(|f| nodes_at(report, children, real, f)).collect();
    // The outer ones first: a parent has the smaller index.
    nodes.sort_unstable();
    nodes.dedup();
    for n in nodes {
        if !out.inside_gone(report, n) {
            let bytes = out.of(report, n);
            out.take(report, n, bytes);
            out.gone.insert(n);
        }
    }
    // What was moved after the scan: counted where it was, each move for what it held when it
    // was made. The inner of two first, so that the outer, which held less by then, is taken
    // without what had already gone from it.
    let mut moved: Vec<&Entry> = entries
        .into_iter()
        .filter(|e| e.moved_at.saturating_mul(1000) >= report.started_unix_ms)
        .filter(|e| {
            let stored = key(&e.stored);
            let seen = if e.is_dir { stored.as_str() } else { parent_of(&stored) };
            nodes_at(report, children, real, seen).next().is_none()
        })
        .collect();
    moved.sort_by_key(|e| std::cmp::Reverse(key(&e.original)));
    for e in moved {
        let original = key(&e.original);
        let at = if e.is_dir { original.as_str() } else { parent_of(&original) };
        // Out of every copy of where it was, each capped by what that copy holds. A large file
        // was counted in the first copy alone (the scan's one count for a file).
        let copies = if !e.is_dir && e.bytes_on_disk >= DEDUP_THRESHOLD { 1 } else { usize::MAX };
        for n in nodes_at(report, children, real, at).take(copies) {
            if out.inside_gone(report, n) {
                continue;
            }
            // Never more than the folder holds; of a file, than the folder holds itself.
            let holds = if e.is_dir { out.of(report, n) } else { files_of(report, children, &out, n) };
            let bytes = e.bytes_on_disk.min(holds);
            out.take(report, n, bytes);
            if e.is_dir && out.of(report, n) == 0 {
                out.gone.insert(n);
            }
        }
    }
    out
}

/// What a folder holds in files of its own.
fn files_of(report: &ScanReport, children: &[Vec<u32>], less: &Less, n: u32) -> u64 {
    let below = children[n as usize].iter().fold(0u64, |sum, &c| sum.saturating_add(less.of(report, c)));
    less.of(report, n).saturating_sub(below)
}

/// The top (`at` none) or the contents of a folder, without the quarantine, the largest first.
pub fn level(
    report: &ScanReport,
    children: &[Vec<u32>],
    real: &[Option<String>],
    aside: &Aside,
    default_scope: bool,
    at: Option<u32>,
) -> Level {
    let less = less(report, children, real, aside);
    let folder = |n: u32| Item { node: Some(n), name: report.dirs[n as usize].name.clone(), bytes: less.of(report, n), kind: EntryKind::Folder };
    let mut entries = Vec::new();
    let opened = opened(report, default_scope);
    match at.or(opened) {
        Some(n) if at.is_none() || !less.inside_gone(report, n) => {
            entries.extend(children[n as usize].iter().map(|&c| folder(c)));
            let files = files_of(report, children, &less, n);
            entries.push(Item { node: None, name: String::new(), bytes: files, kind: EntryKind::Files });
        }
        _ => {}
    }
    if at.is_none() {
        entries.extend(report.roots.iter().filter_map(|r| r.node).filter(|&n| Some(n) != opened).map(folder));
    }
    entries.retain(|e| e.bytes > 0);
    entries.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    let bytes = entries.iter().fold(0u64, |sum, e| sum.saturating_add(e.bytes));
    Level { entries, bytes, doubled: doubled(report, real) }
}

/// The most entries with a segment of their own.
pub const SEGMENTS: usize = 5;

/// A part of the ring: one entry, or the last one that holds all the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub bytes: u64,
    pub entries: Range<usize>,
    pub others: bool,
}

/// The ring's parts: the first entries of at least a hundredth of the level each, at most
/// [`SEGMENTS`], and all the others together. A single other stands alone.
pub fn segments(level: &Level) -> Vec<Segment> {
    let small = |bytes: u64| u128::from(bytes) * 100 < u128::from(level.bytes);
    let n = level.entries.len();
    let mut own = level.entries.iter().take(SEGMENTS).take_while(|e| !small(e.bytes)).count();
    if n - own == 1 {
        own = n;
    }
    let mut out: Vec<Segment> =
        level.entries[..own].iter().enumerate().map(|(i, e)| Segment { bytes: e.bytes, entries: i..i + 1, others: false }).collect();
    if own < n {
        let bytes = level.entries[own..].iter().fold(0u64, |sum, e| sum.saturating_add(e.bytes));
        out.push(Segment { bytes, entries: own..n, others: true });
    }
    out
}

// Colours.

/// The places of the palette: one for each named part, and the last for the others.
pub const PLACES: usize = SEGMENTS + 1;

/// What a folder is known by from a running scan to its result: its path, case and separators
/// aside.
pub fn folder_key(path: &str) -> String {
    key(path)
}

/// What the loose files of the folder at `path` are known by: no folder is called so.
pub fn files_key(path: &str) -> String {
    format!("{}|files", key(path))
}

/// The places of the palette that the named parts of the top have, by folder: one keeps its
/// place for as long as it is named, and has the one of the last result of the same place back.
#[derive(Clone, Debug, Default)]
pub struct Places {
    held: HashMap<String, usize>,
    /// What the last result of this place had.
    recalled: HashMap<String, usize>,
}

impl Places {
    /// Takes the places that [`Remembered`] has for what is now scanned or shown.
    pub fn recall(&mut self, recalled: HashMap<String, usize>) {
        self.recalled = recalled;
    }

    /// The place of each of `named`, at most [`PLACES`] of them. With `others` the last place is
    /// theirs, and no named one has it: the one exception to a folder keeping its colour. One
    /// that had it takes a free one while there are others, and has it back when there are none,
    /// unless a result with others was remembered meanwhile: that keeps the place it took.
    pub fn assign(&mut self, named: &[String], others: bool) -> Vec<usize> {
        let limit = if others { SEGMENTS } else { PLACES };
        self.held.retain(|folder, &mut place| place < limit && named.contains(folder));
        // A remembered folder takes its own place, from a newcomer that had it while it was
        // not shown.
        for folder in named {
            if let Some(&place) = self.recalled.get(folder).filter(|&&p| p < limit) {
                self.held.retain(|_, p| *p != place);
                self.held.insert(folder.clone(), place);
            }
        }
        named
            .iter()
            .map(|folder| {
                if let Some(&place) = self.held.get(folder) {
                    return place;
                }
                // A newcomer takes one that no remembered folder has, while there is one.
                let place = (0..limit)
                    .filter(|p| !self.held.values().any(|v| v == p))
                    .min_by_key(|p| self.recalled.values().any(|v| v == p))
                    .unwrap_or(0);
                self.held.insert(folder.clone(), place);
                place
            })
            .collect()
    }

    /// The place whose colour the joined small parts of a ring with no others take: the highest
    /// not `drawn` that no remembered folder has, or that folder would change it on arriving.
    /// Where every one not drawn is remembered, the highest not drawn.
    pub fn spare(&self, drawn: &[usize]) -> usize {
        (0..PLACES)
            .rev()
            .filter(|p| !drawn.contains(p))
            .min_by_key(|p| self.recalled.values().any(|v| v == p))
            .unwrap_or(SEGMENTS)
    }
}

/// How many places scanned have their colours remembered.
const REMEMBERED: usize = 4;

/// The colours of the last result of each of the last places scanned, the newest first: a place
/// is its roots. In memory only.
#[derive(Default)]
pub struct Remembered(Vec<(Vec<String>, HashMap<String, usize>)>);

impl Remembered {
    /// Keeps what a result's top has; the oldest place goes.
    pub fn keep(&mut self, report: &ScanReport, places: &Places) {
        let roots = root_keys(report);
        self.0.retain(|(of, _)| *of != roots);
        self.0.insert(0, (roots, places.held.clone()));
        self.0.truncate(REMEMBERED);
    }

    /// What a result's place had.
    pub fn of(&self, report: &ScanReport) -> HashMap<String, usize> {
        self.of_roots(&root_keys(report))
    }

    /// What the place with exactly these roots had, as [`Reading`] and a report's roots are keyed.
    pub fn of_roots(&self, roots: &[String]) -> HashMap<String, usize> {
        self.0.iter().find(|(of, _)| of == roots).map(|(_, places)| places.clone()).unwrap_or_default()
    }
}

fn root_keys(report: &ScanReport) -> Vec<String> {
    report.roots.iter().map(|r| key(&r.path)).collect()
}

// The running scan, folder by folder.

/// A top folder of the running scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Top {
    pub name: String,
    path: String,
}

impl Top {
    /// What it is known by, as [`folder_key`] writes it.
    pub fn key(&self) -> &str {
        &self.path
    }
}

/// What a running scan has finished, as its result would list it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadList {
    /// The folders with a row of their own, the largest first, and what each holds.
    pub named: Vec<(usize, u64)>,
    /// What all the others hold together.
    pub rest: u64,
}

/// What a finished part of the running scan holds: a folder, or the small folders that passed
/// between two reports, told apart from none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Done {
    pub folder: Option<usize>,
    pub bytes: u64,
}

/// How far the running scan is. One thread walks the folders one after the other, in the order
/// they are listed, and each report holds all that was counted before the folder it names. The
/// figures are approximate.
#[derive(Clone, Debug, Default)]
pub struct Reading {
    /// The roots of the scan, keyed as its report's are: the place it is of.
    pub(crate) roots: Vec<String>,
    /// The scan's number (`State::scans`).
    pub(crate) scan: u64,
    /// The top folders in walk order.
    pub folders: Vec<Top>,
    /// The order is known: with several threads it is not.
    ordered: bool,
    /// The folder being read.
    at: Option<usize>,
    /// The total when the folder being read was first seen, and at its latest report.
    first: u64,
    last: u64,
    /// What is finished, in the order it finished.
    pub done: Vec<Done>,
}

impl Reading {
    /// `folders` are names and paths, in walk order. Their parents stand for the roots, which
    /// [`Reading::of`] knows and sets itself.
    pub fn new(folders: Vec<(String, String)>, ordered: bool) -> Reading {
        let folders: Vec<Top> = folders.into_iter().map(|(name, path)| Top { name, path: key(&path) }).collect();
        let mut roots: Vec<String> = Vec::new();
        for parent in folders.iter().map(|f| parent_of(&f.path)) {
            if !roots.iter().any(|r| r == parent) {
                roots.push(parent.to_string());
            }
        }
        Reading { roots, folders, ordered, ..Default::default() }
    }

    /// The same scan with its roots given, as a test of several roots needs.
    #[cfg(test)]
    pub fn rooted(mut self, roots: &[&str]) -> Reading {
        self.roots = roots.iter().map(|r| key(r)).collect();
        self
    }

    /// The top folders of a scan about to start: those of the opened root, one level, and the
    /// other roots as themselves. None where they cannot be read. The roots are written as the
    /// report will write them: absolute, then keyed.
    fn of(args: &tools::ScanArgs) -> Reading {
        let roots = &args.options.roots;
        let excluded: Vec<String> = args.options.excluded.iter().map(|e| key(&e.to_string_lossy())).collect();
        let absolute: Vec<_> = roots.iter().map(|r| std::path::absolute(r).unwrap_or_else(|_| r.clone())).collect();
        let keys: Vec<String> = absolute.iter().map(|r| key(&r.to_string_lossy())).collect();
        let mut folders = Vec::new();
        for (n, root) in absolute.iter().enumerate() {
            let display = root.to_string_lossy().into_owned();
            if n > 0 || (roots.len() > 1 && !args.default_scope) {
                folders.push((display.clone(), display));
                continue;
            }
            let Ok(listing) = std::fs::read_dir(root) else { return Reading { roots: keys, ..Default::default() } };
            for entry in listing.flatten() {
                // A link is not a folder here: it is not followed.
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    let path = entry.path().to_string_lossy().into_owned();
                    if !excluded.contains(&key(&path)) {
                        folders.push((entry.file_name().to_string_lossy().into_owned(), path));
                    }
                }
            }
        }
        Reading { roots: keys, ..Reading::new(folders, args.options.jobs <= 1) }
    }

    /// Whether folders can be said to be done.
    pub fn known(&self) -> bool {
        self.ordered && !self.folders.is_empty()
    }

    pub fn progress(&mut self, p: &Progress) {
        if !self.known() {
            return;
        }
        let current = key(&p.current);
        let Some(i) = self.folders.iter().position(|f| within(&current, &f.path)) else { return };
        let total = p.bytes_on_disk;
        match self.at {
            Some(a) if i < a => return,
            Some(a) if i == a => {
                self.last = total;
                return;
            }
            Some(a) => {
                // Where folders passed unseen, only what the latest report of this one had
                // counted is surely its own.
                let skipped = i > a + 1;
                let end = if skipped { self.last } else { total };
                self.done.push(Done { folder: Some(a), bytes: end.saturating_sub(self.first) });
                if skipped {
                    self.small(total.saturating_sub(self.last));
                }
            }
            None if i > 0 => self.small(total),
            None => {}
        }
        self.at = Some(i);
        self.first = total;
        self.last = total;
    }

    fn small(&mut self, bytes: u64) {
        if bytes == 0 {
            return;
        }
        match self.done.iter_mut().find(|d| d.folder.is_none()) {
            Some(d) => d.bytes = d.bytes.saturating_add(bytes),
            None => self.done.push(Done { folder: None, bytes }),
        }
    }

    /// What is done by the rule of [`segments`]: the first [`SEGMENTS`] folders of at least a
    /// hundredth of what is done, and all the others together. A single other stands alone.
    pub fn list(&self) -> ReadList {
        let mut folders: Vec<(usize, u64)> =
            self.done.iter().filter(|d| d.bytes > 0).filter_map(|d| d.folder.map(|f| (f, d.bytes))).collect();
        folders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| self.folders[a.0].name.cmp(&self.folders[b.0].name)));
        let small = self.done.iter().filter(|d| d.folder.is_none()).fold(0u64, |sum, d| sum.saturating_add(d.bytes));
        let total = folders.iter().fold(small, |sum, f| sum.saturating_add(f.1));
        let large = |f: &&(usize, u64)| u128::from(f.1) * 100 >= u128::from(total);
        let mut own = folders.iter().take(SEGMENTS).take_while(large).count();
        if folders.len() - own == 1 && small == 0 {
            own = folders.len();
        }
        let rest = folders.split_off(own).iter().fold(small, |sum, f| sum.saturating_add(f.1));
        ReadList { named: folders, rest }
    }

    /// The folder being read.
    pub fn current(&self) -> Option<usize> {
        self.at
    }

    /// How many folders are done: those before the one being read.
    pub fn ready(&self) -> usize {
        self.at.unwrap_or(0)
    }

    /// The folders not read yet.
    pub fn pending(&self) -> Range<usize> {
        self.at.map_or(0, |a| a + 1)..self.folders.len()
    }
}

#[cfg(test)]
mod tests {
    use wdc_core::rules::Class;
    use wdc_core::scan::{scan, DirNode, RootReport, ScanOptions, Totals};

    use super::*;

    #[test]
    fn a_drive_alone_is_asked_of_the_disk_as_its_root() {
        assert_eq!(whole("C:"), r"C:\");
        assert_eq!(whole(r"C:\Users"), r"C:\Users");
    }

    #[test]
    fn a_real_path_is_written_without_the_verbatim_prefix() {
        assert_eq!(plain(r"\\?\C:\Users\demo"), r"C:\Users\demo");
        assert_eq!(plain(r"\\?\UNC\server\share\demo"), r"\\server\share\demo");
        assert_eq!(plain("/home/demo"), "/home/demo");
        assert_eq!(real_path("/demo/no/such/folder"), None);
    }

    const HOME: &str = r"C:\Users\demo";
    const HELD: &str = r"C:\Users\demo\AppData\Local\WinDevCleaner\quarantine";

    fn dir(name: &str, parent: u32, bytes: u64) -> DirNode {
        DirNode { name: name.into(), parent, depth: 0, bytes, files: 1, own_bytes: 0, own_files: 0 }
    }

    /// Two roots: a profile of 100 (10 in files of its own) with a quarantine of 20 and a
    /// folder of code of 30, and ProgramData of 40.
    fn report() -> ScanReport {
        let dirs = vec![
            dir(HOME, NO_PARENT, 100),
            dir("AppData", 0, 60),
            dir("Local", 1, 50),
            dir("WinDevCleaner", 2, 20),
            dir("quarantine", 3, 20),
            dir("code", 0, 30),
            dir("out", 5, 12),
            dir(r"C:\ProgramData", NO_PARENT, 40),
        ];
        let root = |path: &str, node| RootReport { path: path.into(), node: Some(node), bytes_on_disk: 0, files: 0, is_link: false, error: None };
        ScanReport {
            started_unix_ms: 1_000_000,
            duration_ms: 0,
            roots: vec![root(HOME, 0), root(r"C:\ProgramData", 7)],
            totals: Totals { bytes_on_disk: 140, ..Default::default() },
            dirs,
            top_files: vec![],
            links: vec![],
            errors: vec![],
            excluded: vec![],
            cancelled: false,
            large_files: vec![],
        }
    }

    fn entry(original: &str, stored: &str, bytes: u64, is_dir: bool, moved_at: u64) -> Entry {
        Entry {
            id: original.into(),
            plan_hash: "demo".into(),
            original: original.into(),
            stored: stored.into(),
            file_id: "1".into(),
            is_dir,
            rule_id: "vscode-caches".into(),
            class: Class::RegenerableCache,
            bytes_on_disk: bytes,
            expected_freed_bytes: bytes,
            moved_at,
            explained: true,
        }
    }

    const ELSEWHERE: &str = r"D:\.wdc-quarantine\demo\q\1";

    /// The level at `at` with these held, and every level's sum checked against its entries.
    fn at(r: &ScanReport, held: &[Entry], at: Option<u32>) -> Level {
        let children = r.children_index();
        let aside = Aside { held, left: &[], folder: Some(HELD) };
        let out = level(r, &children, &[], &aside, true, at);
        assert_eq!(out.bytes, out.entries.iter().map(|e| e.bytes).sum::<u64>());
        out
    }

    fn named(level: &Level) -> Vec<(&str, u64)> {
        level.entries.iter().map(|e| (e.name.as_str(), e.bytes)).collect()
    }

    #[test]
    fn the_entries_add_up_to_the_scan_less_the_quarantine_at_every_level() {
        let r = report();
        // The quarantine the scan walked.
        let top = at(&r, &[], None);
        assert_eq!(top.bytes, 140 - 20);
        assert_eq!(named(&top), vec![("AppData", 40), (r"C:\ProgramData", 40), ("code", 30), ("", 10)]);
        assert_eq!(named(&at(&r, &[], Some(1))), vec![("Local", 30), ("", 10)]);
        assert_eq!(named(&at(&r, &[], Some(2))), vec![("", 30)]);
        assert_eq!(at(&r, &[], Some(4)).bytes, 0);

        // Moved after the scan: taken out where it was, once, with what is inside it.
        let code = format!(r"{HOME}\code");
        let after = [entry(&code, ELSEWHERE, 30, true, 2000), entry(&format!(r"{code}\out"), ELSEWHERE, 12, true, 2000)];
        assert_eq!(at(&r, &after, None).bytes, 140 - 20 - 30);
        assert_eq!(at(&r, &after, Some(5)).bytes, 0);
        // What was inside was moved first: the folder held 18 when it followed.
        let in_turn = [entry(&code, ELSEWHERE, 18, true, 2001), entry(&format!(r"{code}\out"), ELSEWHERE, 12, true, 2000)];
        assert_eq!(at(&r, &in_turn, None).bytes, 90);
        // A file directly in it first: nothing of the folder is left.
        let file_first = [entry(&code, ELSEWHERE, 18, true, 2001), entry(&format!(r"{code}\big.bin"), ELSEWHERE, 12, false, 2000)];
        let top = at(&r, &file_first, None);
        assert_eq!(top.bytes, 90);
        assert!(!named(&top).iter().any(|e| e.0 == "code"), "{top:?}");
        // A folder in it first: the folder is gone, with its other child.
        let mut other = r.clone();
        other.dirs.push(dir("other", 5, 6));
        let top = at(&other, &in_turn, None);
        assert_eq!(top.bytes, 90);
        assert_eq!(at(&other, &in_turn, Some(5)).entries, vec![]);
        // One path moved twice: both.
        let mut again = entry(&code, ELSEWHERE, 8, true, 3000);
        again.id.push('2');
        assert_eq!(at(&r, &[entry(&code, ELSEWHERE, 10, true, 2000), again], None).bytes, 120 - 18);
        // A part of a folder, by the name the quarantine holds.
        let part = [entry(&format!(r"{code}\out"), ELSEWHERE, 12, true, 2000)];
        assert_eq!(at(&r, &part, None).bytes, 140 - 20 - 12);
        assert_eq!(at(&r, &part, Some(5)).bytes, 18);
        // Stored where the scan saw it: counted there alone.
        let seen = [entry(&code, &format!(r"{HELD}\demo\q\1"), 30, true, 2000)];
        let mut with_stored = r.clone();
        with_stored.dirs.extend([dir("demo", 4, 20), dir("q", 8, 20), dir("1", 9, 20)]);
        assert_eq!(at(&with_stored, &seen, None).bytes, 120);
        // The folder an entry is stored in is known by it, without being told.
        let children = with_stored.children_index();
        let aside = Aside { held: &seen, ..Default::default() };
        assert_eq!(level(&with_stored, &children, &[], &aside, true, None).bytes, 120);
        // One not written as the tool writes it takes nothing out.
        let odd = [entry(&code, &format!(r"{HOME}\AppData\Local\a\b\c"), 30, true, 500)];
        let aside = Aside { held: &odd, ..Default::default() };
        assert_eq!(level(&with_stored, &children, &[], &aside, true, None).bytes, 140);
        // Moved before the scan, stored outside it, and the folder made again.
        assert_eq!(at(&r, &[entry(&code, ELSEWHERE, 30, true, 500)], None).bytes, 120);
        // A file, and more than the folder holds: never more than it has.
        let file = [entry(&format!(r"{HOME}\big.bin"), ELSEWHERE, 1000, false, 2000)];
        assert_eq!(at(&r, &file, None).bytes, 110);
        assert_eq!(at(&r, &[entry(&code, ELSEWHERE, 1000, true, 2000)], None).bytes, 90);
        // A folder the scan never saw takes nothing.
        assert_eq!(at(&r, &[entry(&format!(r"{HOME}\new"), ELSEWHERE, 9, true, 2000)], None).bytes, 120);
    }

    #[test]
    fn what_left_goes_out_of_every_root_that_holds_it() {
        let appdata = format!(r"{HOME}\AppData");
        let cache = format!(r"{appdata}\cache");
        // The profile of 100 and, inside it, AppData of 60 scanned as a root of its own.
        for swapped in [false, true] {
            let mut r = report();
            r.dirs = vec![
                dir(HOME, NO_PARENT, 100),
                dir("AppData", 0, 60),
                dir("cache", 1, 25),
                dir(&appdata, NO_PARENT, 60),
                dir("cache", 3, 25),
            ];
            r.roots[1].path = appdata.clone();
            r.roots[0].node = Some(0);
            r.roots[1].node = Some(3);
            if swapped {
                r.roots.swap(0, 1);
            }
            let children = r.children_index();
            // A real name that says the same as the asked one takes nothing twice.
            let real = [Some(r.roots[0].path.clone()), None];
            let left = [entry(&cache, ELSEWHERE, 25, true, 2000)];
            let aside = Aside { left: &left, ..Default::default() };
            let of = |at| level(&r, &children, &real, &aside, false, at);
            assert_eq!(named(&of(None)), vec![(HOME, 75), (appdata.as_str(), 35)], "{swapped}");
            assert_eq!(of(None).bytes, 110);
            assert_eq!(named(&of(Some(1))), vec![("", 35)], "{swapped}");
            assert_eq!(named(&of(Some(3))), vec![("", 35)], "{swapped}");
            // A small file was counted in each copy and leaves each once, though a root goes by
            // two names that say the same.
            let file = [entry(&format!(r"{cache}\a.bin"), ELSEWHERE, 5, false, 2000)];
            let aside = Aside { left: &file, ..Default::default() };
            let top = level(&r, &children, &real, &aside, false, None);
            assert_eq!(named(&top), vec![(HOME, 95), (appdata.as_str(), 55)], "{swapped}");
            // The quarantine folder too.
            let aside = Aside { folder: Some(&cache), ..Default::default() };
            let top = level(&r, &children, &real, &aside, false, None);
            assert_eq!(named(&top), vec![(HOME, 75), (appdata.as_str(), 35)], "{swapped}");
        }
    }

    #[test]
    fn a_large_file_leaves_the_one_copy_that_counted_it() {
        const SMALL: u64 = 500 * 1024;
        // Well above the size the scan counts once from, and exactly that size.
        for big in [3 * DEDUP_THRESHOLD, DEDUP_THRESHOLD] {
            for swapped in [false, true] {
                let base = wdc_testkit::fresh_dir(&format!("space-once-{big}-{swapped}"));
                let temp = base.join("temp");
                std::fs::create_dir(&temp).unwrap();
                std::fs::write(temp.join("big.bin"), vec![7u8; big as usize]).unwrap();
                for n in 0..3 {
                    std::fs::write(temp.join(format!("small-{n}.bin")), vec![7u8; SMALL as usize]).unwrap();
                }
                let mut roots = vec![base.clone(), temp.clone()];
                if swapped {
                    roots.reverse();
                }
                let report = scan(&ScanOptions { roots, ..Default::default() }, None, None);
                wdc_testkit::remove_tree(&base);
                let size = report.top_files.iter().map(|f| f.bytes_on_disk).max().unwrap();
                assert_eq!(size, big, "the size on disk is the one written");
                let original = temp.join("big.bin").to_string_lossy().into_owned();
                let moved_at = report.started_unix_ms / 1000 + 1;
                let left = [entry(&original, ELSEWHERE, size, false, moved_at)];
                let children = report.children_index();
                let aside = Aside { left: &left, ..Default::default() };
                let top = level(&report, &children, &[], &aside, false, None);
                let held: Vec<u64> = top.entries.iter().map(|e| e.bytes).collect();
                assert_eq!(held, [3 * SMALL, 3 * SMALL], "{big} {swapped}: {top:?}");
            }
        }
    }

    #[test]
    fn a_file_takes_no_more_than_its_folders_own_files() {
        let file = [entry(&format!(r"{HOME}\code\big.bin"), ELSEWHERE, 1000, false, 2000)];
        let top = at(&report(), &file, None);
        assert_eq!(top.bytes, 120 - 18);
        assert!(named(&top).contains(&("code", 12)), "{top:?}");
    }

    #[test]
    fn what_is_inside_something_already_gone_is_not_taken_again() {
        let mut r = report();
        // The quarantine of 20 holds a folder of 15, and in it another quarantine of 5.
        r.dirs.extend([dir("demo", 4, 15), dir("quarantine", 8, 5)]);
        assert_eq!(at(&r, &[], Some(4)).entries, vec![]);
        assert_eq!(at(&r, &[], Some(8)).entries, vec![]);
        assert_eq!(at(&r, &[], None).bytes, 120);
        // Held in the inner one since before the scan: its folder is known by that.
        let held = [entry(r"D:\demo", &format!(r"{HELD}\demo\quarantine\p\q\1"), 5, true, 500)];
        assert_eq!(at(&r, &held, None).bytes, 120);
        // Moved after the scan out of a folder inside the quarantine.
        let inside = [entry(&format!(r"{HELD}\demo"), ELSEWHERE, 15, true, 2000)];
        assert_eq!(at(&r, &inside, None).bytes, 120);
    }

    #[test]
    fn several_roots_of_another_scope_stand_each_for_itself_and_nested_ones_have_no_shares() {
        let r = report();
        let children = r.children_index();
        let top = level(&r, &children, &[], &Aside::default(), false, None);
        assert_eq!(named(&top), vec![(HOME, 100), (r"C:\ProgramData", 40)]);
        assert!(!top.doubled);
        // By the asked name, and by the real one, in either order.
        for (path, real) in [(format!(r"{HOME}\code"), None), (r"E:\alias".to_string(), Some(format!(r"{HOME}\code")))] {
            for first in [false, true] {
                let mut r = report();
                r.roots[1].path = path.clone();
                if first {
                    r.roots.swap(0, 1);
                }
                let mut reals = vec![None, real.clone()];
                if first {
                    reals.swap(0, 1);
                }
                assert!(level(&r, &children, &reals, &Aside::default(), false, None).doubled, "{path} {first}");
            }
        }
        // Children larger than their folder: no panic, and the sum is that of the entries.
        let mut odd = report();
        odd.dirs[0].bytes = 1;
        assert_eq!(at(&odd, &[], None).bytes, at(&odd, &[], None).entries.iter().map(|e| e.bytes).sum::<u64>());
    }

    #[test]
    fn the_parts_cover_every_entry_once_and_a_small_one_stands_alone_or_with_the_others() {
        let of = |sizes: &[u64]| {
            let entries: Vec<Item> =
                sizes.iter().map(|&b| Item { node: None, name: b.to_string(), bytes: b, kind: EntryKind::Folder }).collect();
            let level = Level { bytes: sizes.iter().sum(), entries, doubled: false };
            let parts = segments(&level);
            let covered: Vec<usize> = parts.iter().flat_map(|p| p.entries.clone()).collect();
            assert_eq!(covered, (0..sizes.len()).collect::<Vec<_>>(), "{sizes:?}");
            assert_eq!(parts.iter().map(|p| p.bytes).sum::<u64>(), level.bytes);
            for (i, p) in parts.iter().enumerate() {
                assert!(p.others || i + 1 == parts.len() || p.bytes * 100 >= level.bytes, "{sizes:?}: {p:?}");
            }
            parts.iter().map(|p| (p.entries.len(), p.others)).collect::<Vec<_>>()
        };
        assert_eq!(of(&[]), vec![]);
        assert_eq!(of(&[50, 20, 10, 8, 6, 4, 2]), vec![(1, false), (1, false), (1, false), (1, false), (1, false), (2, true)]);
        assert_eq!(of(&[50, 20, 10, 8, 6, 4]).len(), 6, "a single other stands alone");
        assert_eq!(of(&[1000, 5, 4]), vec![(1, false), (2, true)]);
        assert_eq!(of(&[1000, 5]), vec![(1, false), (1, false)]);
        // Exactly a hundredth has its own.
        assert_eq!(of(&[98, 1, 1]), vec![(1, false), (1, false), (1, false)]);
    }

    #[test]
    fn a_named_folder_keeps_its_place_and_none_is_shared() {
        let names = |of: &[&str]| of.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let apart = |places: &[usize]| places.iter().collect::<HashSet<_>>().len() == places.len();
        let mut places = Places::default();
        // One is named first and keeps its place when a larger one passes it.
        assert_eq!(places.assign(&names(&["a"]), false), [0]);
        assert_eq!(places.assign(&names(&["b", "a"]), false), [1, 0]);
        // Six named and no others: the sixth takes the last place.
        let six = names(&["b", "a", "c", "d", "e", "f"]);
        assert_eq!(places.assign(&six, false), [1, 0, 2, 3, 4, 5]);
        // Seven: five named, and the last place is the others'.
        let five = places.assign(&names(&["f", "a", "c", "d", "e"]), true);
        assert!(apart(&five) && five.iter().all(|&p| p < SEGMENTS), "{five:?}");
        // The one that fell among the others gave its place back.
        assert_eq!(five, [1, 0, 2, 3, 4]);
        // And back to six.
        let back = places.assign(&six, false);
        assert!(apart(&back), "{back:?}");
        assert_eq!(back, [5, 0, 2, 3, 4, 1]);
    }

    #[test]
    fn the_colours_of_the_last_places_alone_are_remembered() {
        let root = |path: &str| RootReport { path: path.into(), node: Some(0), bytes_on_disk: 0, files: 0, is_link: false, error: None };
        let at = |path: &str| ScanReport { roots: vec![root(path)], ..report() };
        let mut places = Places::default();
        places.assign(&["demo".to_string()], false);
        let mut remembered = Remembered::default();
        for n in 0..4 {
            remembered.keep(&at(&format!(r"C:\demo-{n}")), &places);
        }
        // The same place again takes no room of another.
        remembered.keep(&at(r"C:\demo-3"), &places);
        assert_eq!(remembered.0.len(), 4);
        assert!(!remembered.of(&at(r"C:\demo-0")).is_empty());
        remembered.keep(&at(r"C:\demo-4"), &places);
        assert_eq!(remembered.0.len(), 4, "no larger than its bound");
        assert!(remembered.of(&at(r"C:\demo-0")).is_empty(), "the oldest goes");
        assert!(!remembered.of(&at(r"C:\demo-1")).is_empty());
    }

    #[test]
    fn a_scan_lists_what_is_done_as_its_result_will() {
        let folders = (0..8).map(|i| (format!("demo-{i}"), format!(r"C:\Users\demo\demo-{i}"))).collect();
        let mut reading = Reading::new(folders, true);
        let done = |folder, bytes| Done { folder, bytes };
        // Five of at least a hundredth, the largest first, and the rest together.
        reading.done = vec![done(Some(0), 10), done(Some(1), 30), done(Some(2), 20), done(Some(3), 40), done(Some(4), 50), done(Some(5), 60), done(Some(6), 5)];
        let list = reading.list();
        assert_eq!(list.named, [(5, 60), (4, 50), (3, 40), (1, 30), (2, 20)]);
        assert_eq!(list.rest, 15);
        // A single other folder stands alone.
        reading.done.truncate(6);
        assert_eq!((reading.list().named.len(), reading.list().rest), (6, 0));
        // With what passed between two reports it is one of the others.
        reading.done.push(done(None, 1));
        assert_eq!((reading.list().named.len(), reading.list().rest), (5, 11));
        // Under a hundredth of what is done, none has a name.
        reading.done = vec![done(Some(0), 1000), done(Some(1), 9), done(Some(2), 9)];
        assert_eq!((reading.list().named, reading.list().rest), (vec![(0, 1000)], 18));
    }

    fn reading(ordered: bool) -> Reading {
        let folders = ["a", "b", "c", "d", "e"].map(|n| (n.to_string(), format!(r"C:\Users\demo\{n}")));
        let mut folders = folders.to_vec();
        folders.push((r"C:\ProgramData".into(), r"C:\ProgramData".into()));
        Reading::new(folders, ordered)
    }

    /// One report; `highest` is the largest total given so far.
    fn step(r: &mut Reading, highest: &mut u64, current: &str, total: u64) {
        r.progress(&Progress { dirs: 1, files: 1, bytes_on_disk: total, current: current.into() });
        *highest = total.max(*highest);
        let done: u64 = r.done.iter().map(|d| d.bytes).sum();
        assert!(done <= *highest, "{done} of {highest}");
    }

    fn done(r: &Reading) -> Vec<(Option<usize>, u64)> {
        r.done.iter().map(|d| (d.folder, d.bytes)).collect()
    }

    #[test]
    fn a_folder_is_done_when_the_next_is_seen_and_skipped_ones_get_no_figure() {
        let mut r = reading(true);
        let mut high = 0;
        // The root's own listing is in no folder.
        step(&mut r, &mut high, r"C:\Users\demo", 1);
        assert_eq!((r.current(), r.ready()), (None, 0));
        step(&mut r, &mut high, r"c:\users\DEMO\a", 2);
        step(&mut r, &mut high, r"C:\Users\demo\a\deep", 30);
        step(&mut r, &mut high, r"C:\Users\demo\b", 40);
        assert_eq!((r.current(), r.ready(), done(&r)), (Some(1), 1, vec![(Some(0), 38)]));
        // Unknown, and backwards: nothing changes.
        step(&mut r, &mut high, r"D:\elsewhere", 50);
        step(&mut r, &mut high, r"C:\Users\demo\a", 55);
        assert_eq!((r.current(), done(&r).len()), (Some(1), 1));
        step(&mut r, &mut high, r"C:\Users\demo\b\x", 60);
        // c is passed between two reports: b has what was surely its own, the rest is small.
        step(&mut r, &mut high, r"C:\Users\demo\d", 75);
        assert_eq!(done(&r), vec![(Some(0), 38), (Some(1), 20), (None, 15)]);
        // Skipped again: the small ones keep their place. The other root is a folder too.
        step(&mut r, &mut high, r"C:\ProgramData\x", 90);
        assert_eq!(done(&r), vec![(Some(0), 38), (Some(1), 20), (None, 30), (Some(3), 0)]);
        assert_eq!((r.ready(), r.pending().len()), (5, 0));
        // A first report that is already past some folders.
        let mut r = reading(true);
        let mut high = 0;
        step(&mut r, &mut high, r"C:\Users\demo\c", 9);
        assert_eq!((r.ready(), done(&r)), (2, vec![(None, 9)]));
    }

    #[test]
    fn with_several_threads_or_no_list_nothing_is_said_to_be_done() {
        let mut r = reading(false);
        let mut high = 0;
        step(&mut r, &mut high, r"C:\Users\demo\c", 9);
        assert!(!r.known() && r.current().is_none() && r.done.is_empty());
        assert!(!Reading::new(Vec::new(), true).known());
    }

    #[test]
    fn the_roots_of_a_scan_are_written_as_its_report_writes_them() {
        let base = std::env::temp_dir().join(format!("wdc-roots-{}", std::process::id()));
        std::fs::create_dir_all(base.join("a")).unwrap();
        // Several roots, one with a trailing separator, and a relative one.
        let slashed = format!("{}{}", base.to_string_lossy(), std::path::MAIN_SEPARATOR);
        let roots = [slashed, base.join("a").to_string_lossy().into_owned(), "src".into()];
        let args = tools::parse_scan_args(&serde_json::json!({ "roots": roots })).unwrap();
        let reading = Reading::of(&args);
        assert_eq!(reading.roots.len(), 3);
        assert_eq!(reading.roots, root_keys(&scan(&args.options, None, None)));
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn what_left_after_the_scan_stays_out_until_it_is_back() {
        let dir = std::env::temp_dir().join(format!("wdc-left-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (back, again, aside) = (dir.join("back"), dir.join("again"), dir.join("aside"));
        for file in [&back, &again, &aside] {
            std::fs::write(file, b"x").unwrap();
        }
        let item = |path: &std::path::Path, id_of: &std::path::Path, moved_at| {
            let mut e = entry(&path.to_string_lossy(), ELSEWHERE, 1, true, moved_at);
            e.file_id = fsops::file_id(id_of).unwrap_or_else(|| "none".into());
            e
        };
        let gone = item(&dir.join("gone"), &aside, 2000);
        let restored = item(&back, &back, 2000);
        // Deleted, and its program made it again: what is there now is another item.
        let remade = item(&again, &aside, 2000);
        let before = item(&dir.join("before"), &aside, 500);
        // Held, then purged; purged right away; restored; moved before the scan.
        let held = left_after(1_000_000, Vec::new(), std::slice::from_ref(&gone));
        assert_eq!(held, vec![gone.clone()]);
        assert_eq!(left_after(1_000_000, held, &[]), vec![gone.clone()]);
        assert_eq!(left_after(1_000_000, vec![restored.clone()], &[]), vec![], "restored");
        assert_eq!(left_after(1_000_000, vec![remade.clone()], &[]), vec![remade], "a folder made again is not it");
        // Still held: not restored, whatever is at its place.
        assert_eq!(left_after(1_000_000, Vec::new(), std::slice::from_ref(&restored)), vec![restored]);
        assert_eq!(left_after(1_000_000, vec![before.clone()], std::slice::from_ref(&before)), vec![]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn applied(entries: &[Entry]) -> ApplyReport {
        use wdc_core::apply::ItemOutcome;
        let items: Vec<ItemOutcome> = entries
            .iter()
            .map(|e| ItemOutcome {
                path: e.original.clone(),
                rule_id: e.rule_id.clone(),
                expected_freed_bytes: 0,
                moved: Some(e.clone()),
                skipped: None,
            })
            .collect();
        ApplyReport {
            plan_hash: "demo".into(),
            moved: items.len(),
            items,
            skipped: 0,
            moved_bytes: 0,
            skipped_bytes: 0,
            purged_bytes: None,
            expected_freed_bytes: 0,
            volumes: vec![],
            purge: None,
            quarantine_held_bytes: 0,
            proof: wdc_core::presence::Proof::new(wdc_core::presence::Method::AppApproval),
        }
    }

    #[test]
    fn what_an_apply_moved_is_kept_once_for_each_move() {
        let one = entry(r"C:\demo\a", ELSEWHERE, 1, true, 2000);
        let later = entry(r"C:\demo\a", ELSEWHERE, 1, true, 3000);
        let mut state = State::default();
        state.moved(&applied(std::slice::from_ref(&one)));
        state.moved(&applied(&[one.clone(), later.clone()]));
        assert_eq!(state.left, vec![one, later]);
    }

    #[test]
    fn what_the_last_apply_moved_stays_out_though_it_was_purged() {
        let f = crate::testing::Fixture::new("space-applied");
        let mut report = report();
        report.started_unix_ms = 1_000_000;
        let children = Arc::new(report.children_index());
        let gone = entry(&f.base.join("demo-gone").to_string_lossy(), ELSEWHERE, 1, true, 2000);
        {
            let mut s = f.core.shared.lock().unwrap();
            s.space.loaded = Some(Loaded { report: Arc::new(report), children, real: Default::default() });
            s.approval.last_apply = Some(Arc::new(applied(std::slice::from_ref(&gone))));
        }
        // The quarantine holds nothing of it any more.
        f.core.refresh_space();
        assert_eq!(f.core.shared.lock().unwrap().space.left, vec![gone]);
    }

    #[test]
    fn what_was_moved_before_the_loaded_scan_started_is_not_kept() {
        let before = entry(r"C:\demo\before", ELSEWHERE, 1, true, 999);
        let after = entry(r"C:\demo\after", ELSEWHERE, 1, true, 1000);
        let mut state = State { left: vec![before, after.clone()], ..Default::default() };
        state.keep_left(Vec::new(), &[], 1_000_000);
        assert_eq!(state.left, vec![after]);
    }

    #[test]
    fn a_scan_that_ends_keeps_what_an_apply_moved_while_it_ran() {
        let f = crate::testing::Fixture::new("space-during-scan");
        let scanned = f.base.join("scanned");
        std::fs::create_dir_all(&scanned).unwrap();
        // Moved and then purged: the quarantine holds nothing of it.
        let gone = entry(&f.base.join("demo-gone").to_string_lossy(), ELSEWHERE, 1, true, wdc_core::time::now_unix_ms() / 1000 + 60);
        let (core, moved) = (Arc::downgrade(&f.core), applied(std::slice::from_ref(&gone)));
        // The first redraw the scan asks for comes once it is said to run.
        f.core.ctx.set_request_repaint_callback(move |_| {
            if let Some(core) = core.upgrade() {
                let mut s = core.shared.lock().unwrap();
                if s.space.scanning.is_some() {
                    s.space.moved(&moved);
                }
            }
        });
        let args = tools::parse_scan_args(&serde_json::json!({ "roots": [scanned.to_string_lossy()] })).unwrap();
        f.core.scan(ScanBy::Human, &args, None);
        let s = f.core.shared.lock().unwrap();
        assert!(s.space.loaded.is_some() && s.space.held.is_empty());
        assert_eq!(s.space.left, vec![gone]);
    }

    #[test]
    fn what_the_last_apply_moved_joins_what_had_left_already() {
        let f = crate::testing::Fixture::new("space-applied-more");
        let mut report = report();
        report.started_unix_ms = 1_000_000;
        let children = Arc::new(report.children_index());
        let first = entry(&f.base.join("demo-first").to_string_lossy(), ELSEWHERE, 1, true, 2000);
        let second = entry(&f.base.join("demo-second").to_string_lossy(), ELSEWHERE, 1, true, 3000);
        {
            let mut s = f.core.shared.lock().unwrap();
            s.space.loaded = Some(Loaded { report: Arc::new(report), children, real: Default::default() });
            s.space.left = vec![first.clone()];
            s.approval.last_apply = Some(Arc::new(applied(std::slice::from_ref(&second))));
        }
        f.core.refresh_space();
        assert_eq!(f.core.shared.lock().unwrap().space.left, vec![first, second]);
    }

    /// The person approves a plan of one cache, deleted right away: gone from the quarantine too.
    fn delete_by_approval(f: &crate::testing::Fixture) -> Entry {
        f.hello(true);
        let plan = f.plan(&[&f.cache("CachedData")]);
        let mut agent = crate::testing::Agent::connect(f);
        agent.apply(&plan, true);
        let id = f.settle();
        // What may be deleted right away must have been on the screen.
        crate::testing::Window::new(f, 1120.0, 2400.0).draw();
        f.core.approve(id);
        crate::testing::until("the question", || !f.core.fake.messages().is_empty());
        f.core.fake.answer(0, true);
        agent.result().unwrap();
        let mut s = f.core.shared.lock().unwrap();
        // Cleared, as "Draft another" does, before the Space screen is ever opened.
        let report = s.approval.last_apply.take().expect("an apply");
        assert_eq!(report.purged_bytes, Some(report.moved_bytes), "{report:?}");
        assert!(quarantine::list(&f.data).is_empty(), "nothing of it is held");
        report.items[0].moved.clone().expect("moved")
    }

    #[test]
    fn what_was_deleted_right_away_is_not_counted_though_its_result_was_dismissed() {
        let f = crate::testing::Fixture::new("space-deleted");
        let home = f.base.join("u");
        f.cache("CachedData");
        let args = tools::parse_scan_args(&serde_json::json!({ "roots": [home.to_string_lossy()] })).unwrap();
        f.core.scan(ScanBy::Human, &args, None);
        // Started well before the move, whose time is kept in whole seconds.
        let top = || {
            let s = f.core.shared.lock().unwrap();
            let l = s.space.loaded.as_ref().unwrap();
            let aside = Aside { held: &s.space.held, left: &s.space.left, folder: s.space.quarantine.as_deref() };
            level(&l.report, &l.children, &l.real, &aside, false, None).bytes
        };
        {
            let mut s = f.core.shared.lock().unwrap();
            Arc::make_mut(&mut s.space.loaded.as_mut().unwrap().report).started_unix_ms -= 2000;
        }
        let before = top();
        let gone = delete_by_approval(&f);
        f.core.refresh_space();
        assert!(gone.bytes_on_disk > 0);
        assert_eq!(top(), before - gone.bytes_on_disk);
    }

    #[test]
    fn what_an_apply_deleted_while_a_scan_runs_stays_out_when_it_ends() {
        let f = crate::testing::Fixture::new("space-deleted-scanning");
        let started = wdc_core::time::now_unix_ms() - 2000;
        let mut gone = None;
        // The folders are listed while the scan is said to run, with nothing locked.
        f.core.announce(ScanBy::Human, "demo".into(), || {
            gone = Some(delete_by_approval(&f));
            reading(true)
        });
        let mut s = f.core.shared.lock().unwrap();
        assert!(s.space.scanning.is_some());
        // What the end of that scan does with what was recorded since it asked.
        s.space.keep_left(Vec::new(), &[], started);
        assert_eq!(s.space.left, vec![gone.unwrap()]);
    }

    #[test]
    fn a_scan_is_said_to_run_before_its_folders_are_listed() {
        let f = crate::testing::Fixture::new("space-announce");
        f.core.announce(ScanBy::Human, "demo".into(), || {
            assert!(f.core.shared.lock().unwrap().space.scanning.is_some(), "a second click finds no scan");
            reading(true)
        });
        assert!(f.core.shared.lock().unwrap().space.reading.is_some());
    }

    #[test]
    fn a_result_has_the_number_its_scans_folders_had() {
        let f = crate::testing::Fixture::new("space-numbers");
        let folder = f.base.join("u");
        std::fs::create_dir_all(&folder).unwrap();
        let args = serde_json::json!({ "roots": [folder.to_string_lossy()] });
        for number in 1..=2 {
            f.core.call_tool("scan", &args, &AtomicBool::new(false)).unwrap();
            assert_eq!(f.core.shared.lock().unwrap().space.loaded_scan, number);
        }
        f.core.announce(ScanBy::Human, "demo".into(), || reading(true));
        let s = f.core.shared.lock().unwrap();
        assert_eq!((s.space.reading.as_ref().unwrap().scan, s.space.loaded_scan), (3, 2));
    }

    #[test]
    fn what_was_asked_of_the_disk_for_an_older_scan_does_not_replace_a_newer_ones() {
        let f = crate::testing::Fixture::new("space-older");
        let loaded = |started| {
            let mut report = report();
            report.started_unix_ms = started;
            let children = Arc::new(report.children_index());
            Loaded { report: Arc::new(report), children, real: Default::default() }
        };
        {
            let mut s = f.core.shared.lock().unwrap();
            s.space.loaded = Some(loaded(1_000_000));
            s.space.left = vec![entry(r"C:\demo\older", ELSEWHERE, 1, true, 2000)];
        }
        let asked = f.core.ask_space();
        let newer = entry(r"C:\demo\newer", ELSEWHERE, 1, true, 5000);
        {
            let mut s = f.core.shared.lock().unwrap();
            s.space.loaded = Some(loaded(4_000_000));
            s.space.left = vec![newer.clone()];
        }
        f.core.keep_space(asked);
        assert_eq!(f.core.shared.lock().unwrap().space.left, vec![newer.clone()]);
        // What an apply records while the disk is asked is kept.
        let asked = f.core.ask_space();
        let since = entry(r"C:\demo\since", ELSEWHERE, 1, true, 6000);
        f.core.shared.lock().unwrap().space.moved(&applied(std::slice::from_ref(&since)));
        f.core.keep_space(asked);
        assert_eq!(f.core.shared.lock().unwrap().space.left, vec![newer, since]);
    }

    #[test]
    fn the_top_folders_of_a_scan_are_read_before_it_starts() {
        let base = std::env::temp_dir().join(format!("wdc-tops-{}", std::process::id()));
        for folder in ["a", "kept-out", "b"] {
            std::fs::create_dir_all(base.join(folder).join("below")).unwrap();
        }
        std::fs::write(base.join("file.txt"), b"x").unwrap();
        let mut args = tools::parse_scan_args(&serde_json::json!({ "roots": [base.to_string_lossy()] })).unwrap();
        args.options.excluded = vec![base.join("kept-out")];
        let reading = Reading::of(&args);
        let mut names: Vec<&str> = reading.folders.iter().map(|f| f.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!((names, reading.known()), (vec!["a", "b"], true));
        args.options.jobs = 4;
        assert!(!Reading::of(&args).known());
        args.options.roots = vec![base.join("none")];
        assert!(Reading::of(&args).folders.is_empty());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
