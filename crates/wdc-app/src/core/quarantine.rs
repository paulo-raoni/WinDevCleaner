//! "Quarantine": what is held, restore, and a deletion that asks first and covers exactly what
//! it listed.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::Value;

use wdc_core::i18n::{Lang, Msg};
use wdc_core::presence::{PresenceError, Proof};
use wdc_core::quarantine::{self, Entry as QEntry, PurgeRefusal, PurgeReport, RestoreRefusal, PURGE_AFTER_SECS};
use wdc_core::tools;

use super::act::{built_in, Act, sum};
use super::approval::SETTLE;
use super::seen::Seen;
use super::{now_secs, AppCore, View};

/// A deletion that waits for the person: exactly the entries it would delete now.
#[derive(Clone, Debug)]
pub struct Confirm {
    /// Unique for the life of the process; a click names the confirmation it is for.
    pub id: u64,
    /// Shared with the screen, which draws from a [`ConfirmCard`].
    pub items: Arc<Vec<QEntry>>,
    /// Caches and leftovers younger than 7 days are among what may go.
    pub early: bool,
    /// Windows Hello was set up when the list was made.
    pub hello: bool,
    /// Which items have been on screen.
    pub seen: Seen,
    /// The person opened what stands under "Details".
    pub details: bool,
}

impl Confirm {
    pub fn new(id: u64, items: Arc<Vec<QEntry>>, early: bool, hello: bool) -> Confirm {
        // Path, then size and rule.
        let seen = Seen::new(items.iter().map(|_| 2));
        Confirm { id, items, early, hello, seen, details: false }
    }

    pub(crate) fn card(&self) -> ConfirmCard {
        ConfirmCard { id: self.id, items: self.items.clone(), hello: self.hello, unseen: self.seen.unseen(), total: self.seen.len(), details: self.details }
    }
}

/// What one frame of the confirmation is drawn from: shared items and counts, never a copy of
/// which rows were seen.
pub(crate) struct ConfirmCard {
    pub id: u64,
    pub items: Arc<Vec<QEntry>>,
    pub hello: bool,
    pub unseen: usize,
    pub total: usize,
    pub details: bool,
}

/// What the list of held items is drawn from: when any of it changes, its buttons move or mean
/// something else.
#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    pub items: Arc<Vec<QEntry>>,
    pub last_change: Option<Change>,
    pub hello: Option<bool>,
}

/// Where the list of held items stands on screen.
#[derive(Clone, Copy, Debug, Default)]
pub struct Place {
    /// The top of its first item, which may be above the area that shows it.
    pub top: f32,
    pub left: f32,
    pub width: f32,
    /// How far it is scrolled.
    pub offset: f32,
    /// A hash of which Restore button stands where, from the top left of the list's content.
    pub buttons: u64,
}

impl Place {
    /// No measure differs by more than 1 point, and each button stands where it did.
    #[allow(unused_mut, unused_assignments)]
    fn stood_still(&self, now: &Place) -> bool {
        let mut same_buttons = true;
        // GUARD-BEGIN(restore-still)
        same_buttons = self.buttons == now.buttons;
        // GUARD-END(restore-still)
        same_buttons
            && [(self.top, now.top), (self.left, now.left), (self.width, now.width), (self.offset, now.offset)]
                .iter()
                .all(|(a, b)| (a - b).abs() <= 1.0)
    }
}

/// What became of the latest restore or deletion.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Restored(String),
    RestoreRefused(RestoreRefusal),
    /// The item is not in the quarantine as it was listed.
    NotAsListed,
    /// The quarantine holds more than one item with the item's id.
    HeldTwice,
    NotProven(PresenceError),
    /// The thread for the change could not be started, with the system's reason.
    NotStarted(String),
    /// `left` is each listed item that was not deleted, with why.
    Deleted { deleted: usize, bytes: u64, left: Vec<(String, Left)> },
    NothingToDelete,
}

/// Why a listed item was not deleted.
#[derive(Clone, Debug, PartialEq)]
pub enum Left {
    /// It was no longer in the quarantine as listed.
    NotAsListed,
    /// The quarantine holds more than one item with its id.
    HeldTwice,
    Refused(PurgeRefusal),
}

impl Change {
    /// The result in one sentence.
    pub fn text(&self, lang: Lang) -> String {
        match self {
            Change::Restored(path) => lang.fmt(Msg::AppRestored, &[("path", path)]),
            Change::RestoreRefused(why) => lang.fmt(Msg::AppRefused, &[("why", &why.text(lang))]),
            Change::NotAsListed => lang.fmt(Msg::AppRefused, &[("why", lang.t(Msg::AppNotAsListed))]),
            Change::HeldTwice => lang.fmt(Msg::AppRefused, &[("why", lang.t(Msg::AppHeldTwice))]),
            Change::NotProven(e) => e.text(lang),
            Change::NotStarted(detail) => lang.fmt(Msg::AppNotStarted, &[("detail", detail)]),
            Change::Deleted { deleted: 0, left, .. } if left.iter().any(|(_, why)| matches!(why, Left::Refused(PurgeRefusal::DeleteFailed { .. }))) => {
                lang.t(Msg::AppNoneDeletedCompletely).into()
            }
            Change::Deleted { deleted: 0, .. } => lang.t(Msg::AppNothingDeleted).into(),
            Change::Deleted { deleted, bytes, .. } => {
                lang.fmt(Msg::AppDeleted, &[("n", &deleted.to_string()), ("size", &wdc_core::fmt::bytes(lang, *bytes))])
            }
            Change::NothingToDelete => lang.t(Msg::AppNothingToDelete).into(),
        }
    }

    /// A line for each listed item that was not deleted.
    pub fn details(&self, lang: Lang) -> Vec<String> {
        let Change::Deleted { left, .. } = self else { return Vec::new() };
        left.iter()
            .map(|(path, why)| {
                // A deletion that failed half-way may have removed part of the item.
                if let Left::Refused(PurgeRefusal::DeleteFailed { error }) = why {
                    return lang.fmt(Msg::AppDeletedInPart, &[("path", path), ("why", error)]);
                }
                let why = match why {
                    Left::NotAsListed => lang.t(Msg::AppNotAsListed).to_string(),
                    Left::HeldTwice => lang.t(Msg::AppHeldTwice).to_string(),
                    Left::Refused(w) => w.text(lang),
                };
                lang.fmt(Msg::AppNotDeleted, &[("path", path), ("why", &why)])
            })
            .collect()
    }
}

#[derive(Default)]
pub struct State {
    pub items: Option<Arc<Vec<QEntry>>>,
    pub last_change: Option<Change>,
    /// A restore or a deletion is running.
    pub busy: bool,
    /// Windows Hello is asking now.
    pub asking: bool,
    /// Windows Hello is set up, once that is known.
    pub hello: Option<bool>,
    pub confirm: Option<Confirm>,
    /// Whether the person left each group or item of the list open; one that is absent has its
    /// start state. Kept when the screen is left.
    pub open: BTreeMap<String, bool>,
    /// The confirmation being prepared.
    preparing: Option<u64>,
    /// How many changes have finished and stored their list.
    finished: u64,
    /// Goes up whenever the list kept here changes.
    version: u64,
    /// When the open confirmation was first drawn.
    drawn: Option<Instant>,
    /// The id of the latest confirmation the app opened.
    opened: u64,
    /// The list as it was last drawn, where it stood, and since when it has looked like that
    /// there. None once the screen was left or a confirmation covered it.
    pub(crate) listed: Option<(Listing, Place, Instant)>,
}

impl State {
    /// The person left the screen: nothing that was being asked there stands.
    pub(super) fn leave(&mut self) {
        // It answered a click made there, and is no news on the next visit.
        if self.last_change == Some(Change::NothingToDelete) {
            self.last_change = None;
        }
        self.preparing = None;
        self.confirm = None;
        self.listed = None;
    }

    /// A confirmation is being prepared.
    pub(crate) fn preparing(&self) -> bool {
        self.preparing.is_some()
    }

    /// A change finished elsewhere and left this list and result, for a test of what is drawn.
    #[cfg(test)]
    pub(crate) fn test_changed(&mut self, data: &std::path::Path, change: Change) {
        self.items = Some(Arc::new(wdc_core::quarantine::list(data)));
        self.last_change = Some(change);
        self.finished += 1;
    }

    /// How many changes have finished and stored their list.
    pub(crate) fn finished(&self) -> u64 {
        self.finished
    }

    /// Stores the list a change left behind.
    pub(super) fn changed(&mut self, items: Arc<Vec<QEntry>>) {
        self.finished += 1;
        self.version += 1;
        self.items = Some(items);
    }

    pub(crate) fn listing(&self) -> Listing {
        Listing { items: self.items.clone().unwrap_or_default(), last_change: self.last_change.clone(), hello: self.hello }
    }
}

/// The list as the disk held it.
pub(crate) struct Read {
    /// The changes that had finished before it was read.
    finished: u64,
    items: Vec<QEntry>,
    /// The list is what the quarantine holds: see [`told`].
    told: bool,
}

/// Whether a list is what the quarantine holds. The engine gives an empty one also for an index
/// it could not read or parse: an empty list is believed only where the index is there and is
/// itself empty. The disk is read for an empty list alone, and under no lock of the screen's.
fn told(data: &Path, items: &[QEntry]) -> bool {
    !items.is_empty()
        || std::fs::read_to_string(data.join("quarantine").join("index.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
            .is_some_and(|held| held.is_empty())
}

/// Ends the preparation `id` however it is left.
struct Preparation<'a>(&'a AppCore, u64);

impl Drop for Preparation<'_> {
    fn drop(&mut self) {
        if let Ok(mut s) = self.0.shared.lock() {
            if s.quarantine.preparing == Some(self.1) {
                s.quarantine.preparing = None;
            }
        }
    }
}

/// Frees the quarantine if the change it watches over panics. The released program ends on a
/// panic, so this holds for builds that unwind.
struct Unbusy<'a>(&'a AppCore);

impl Drop for Unbusy<'_> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        if let Ok(mut s) = self.0.shared.lock() {
            s.quarantine.busy = false;
            s.quarantine.asking = false;
        }
        self.0.ctx.request_repaint();
    }
}

/// Whether the engine would delete this entry now.
pub(crate) fn deletable(e: &QEntry, early: bool, now: u64) -> bool {
    now.saturating_sub(e.moved_at) >= PURGE_AFTER_SECS || (early && quarantine::early_purge_allowed(e, built_in()).is_ok())
}

/// Whether this entry waits the 7 days only because its list was not all on screen when it was
/// approved.
pub(crate) fn waits_unseen(e: &QEntry, now: u64) -> bool {
    now.saturating_sub(e.moved_at) < PURGE_AFTER_SECS
        && !e.explained
        && quarantine::early_purge_allowed(&QEntry { explained: true, ..e.clone() }, built_in()).is_ok()
}

/// How many entries of `held` have this id.
fn holds(held: &[QEntry], id: &str) -> usize {
    held.iter().filter(|e| e.id == id).count()
}

/// What a deletion did with each listed item. `held` is what the quarantine held when it was
/// decided which of them to delete.
fn outcome(listed: &[QEntry], held: &[QEntry], r: &PurgeReport) -> Change {
    let (mut deleted, mut bytes, mut left) = (0, 0, Vec::new());
    for l in listed {
        let why = match r.items.iter().find(|i| i.id == l.id) {
            Some(i) if i.purged => {
                deleted += 1;
                bytes += i.bytes_on_disk;
                continue;
            }
            Some(i) => i.refused.clone().map_or(Left::NotAsListed, Left::Refused),
            None if holds(held, &l.id) > 1 => Left::HeldTwice,
            None => Left::NotAsListed,
        };
        left.push((l.original.clone(), why));
    }
    Change::Deleted { deleted, bytes, left }
}

impl AppCore {
    /// Changes whenever the quarantine does, as far as this process knows: what was worked out
    /// from its list is then worked out again, and not before.
    pub(crate) fn quarantine_version(&self) -> u64 {
        self.shared.lock().unwrap().quarantine.version
    }

    pub(crate) fn refresh_quarantine(&self) {
        let read = self.read_quarantine();
        self.show_quarantine(read);
    }

    /// Reads the disk, holding no lock while it does.
    pub(crate) fn read_quarantine(&self) -> Read {
        let finished = self.shared.lock().unwrap().quarantine.finished;
        let items = quarantine::list(&self.data_dir);
        let told = told(&self.data_dir, &items);
        Read { finished, items, told }
    }

    /// Shows what was read, unless a change has finished since: it stored a newer list.
    pub(crate) fn show_quarantine(&self, read: Read) {
        {
            let mut s = self.shared.lock().unwrap();
            if s.quarantine.finished == read.finished {
                let changed = s.quarantine.items.as_deref() != Some(&read.items);
                s.quarantine.items = Some(Arc::new(read.items));
                if changed {
                    s.quarantine.version += 1;
                }
                // Not only for a list that changed: the one before it may not have been believed.
                if read.told {
                    s.quarantine_listed();
                }
            }
        }
        self.ctx.request_repaint();
    }

    /// Asks the system whether Windows Hello is set up. Never on the drawing thread.
    fn learn_hello(&self) {
        let available = self.hello_available();
        self.shared.lock().unwrap().quarantine.hello = Some(available);
        self.ctx.request_repaint();
    }

    pub(super) fn start_learning_hello(self: &Arc<Self>) {
        let me = self.clone();
        let started = std::thread::Builder::new().name("hello-check".into()).spawn(move || me.learn_hello());
        if started.is_err() {
            // Unknown counts as set up: then a click is never the proof.
            self.shared.lock().unwrap().quarantine.hello = Some(true);
        }
    }

    /// Takes the right to prepare a confirmation, and names it.
    fn begin_prepare(&self) -> Option<u64> {
        let id = self.next_approval.fetch_add(1, Ordering::SeqCst);
        let mut s = self.shared.lock().unwrap();
        let q = &mut s.quarantine;
        if q.busy || q.confirm.is_some() || q.hello.is_none() {
            return None;
        }
        q.preparing = Some(id);
        Some(id)
    }

    /// Lists what would be deleted and opens the confirmation, unless the person moved on.
    fn prepare(&self, id: u64, early: bool) {
        let _ends = Preparation(self, id);
        let hello = self.hello_available();
        let Read { finished, items: held, told } = self.read_quarantine();
        #[cfg(test)]
        self.after_read();
        let now = now_secs();
        let listed: Vec<QEntry> = held.iter().filter(|e| deletable(e, early, now)).cloned().collect();
        {
            let mut s = self.shared.lock().unwrap();
            if s.view != View::Quarantine || s.quarantine.busy || s.quarantine.preparing != Some(id) {
                return;
            }
            s.quarantine.preparing = None;
            if s.quarantine.finished == finished {
                let changed = s.quarantine.items.as_deref() != Some(&held);
                s.quarantine.items = Some(Arc::new(held));
                if changed {
                    s.quarantine.version += 1;
                }
                if told {
                    s.quarantine_listed();
                }
            }
            let q = &mut s.quarantine;
            q.hello = Some(hello);
            if listed.is_empty() {
                q.last_change = Some(Change::NothingToDelete);
            } else {
                q.last_change = None;
                q.drawn = None;
                q.opened = id;
                q.confirm = Some(Confirm::new(id, Arc::new(listed), early, hello));
            }
        }
        self.ctx.request_repaint();
    }

    /// The delete button: it asks first.
    pub(crate) fn start_delete(self: &Arc<Self>, early: bool) {
        let Some(id) = self.begin_prepare() else { return };
        let me = self.clone();
        if let Err(e) = self.spawn("quarantine", move || me.prepare(id, early)) {
            let mut s = self.shared.lock().unwrap();
            s.quarantine.preparing = None;
            s.quarantine.last_change = Some(Change::NotStarted(e.to_string()));
        }
    }

    /// The interface drew the confirmation `id` for the person.
    pub(crate) fn confirm_drawn(&self, id: u64) {
        let now = self.clock();
        let mut s = self.shared.lock().unwrap();
        if s.quarantine.confirm.as_ref().is_some_and(|c| c.id == id) {
            s.quarantine.drawn.get_or_insert(now);
        }
    }

    /// How long until a click on "Delete for good" counts for the confirmation `id`; none once
    /// it does, and for a confirmation the app did not open (the image tool).
    pub(crate) fn confirm_wait(&self, id: u64) -> Option<Duration> {
        let now = self.clock();
        let s = self.shared.lock().unwrap();
        let q = &s.quarantine;
        q.confirm.as_ref().filter(|c| c.id == id && q.opened == id)?;
        match q.drawn {
            Some(drawn) => SETTLE.checked_sub(now.saturating_duration_since(drawn)).filter(|w| !w.is_zero()),
            None => Some(SETTLE),
        }
    }

    /// The interface drew the list of held items for the person, at `place`.
    pub(crate) fn list_drawn(&self, listing: Listing, place: Place) {
        let now = self.clock();
        let mut s = self.shared.lock().unwrap();
        let q = &mut s.quarantine;
        if q.listed.as_ref().is_none_or(|(l, p, _)| *l != listing || !p.stood_still(&place)) {
            q.listed = Some((listing, place, now));
        }
    }

    /// The interface drew these rows (item, row, rectangle) of the confirmation `id` in `lang`,
    /// of which `visible` was on screen. True when the count of unseen items changed.
    pub(crate) fn confirm_rows_shown(&self, id: u64, lang: Lang, rows: &[(usize, usize, egui::Rect)], visible: egui::Rect) -> bool {
        let mut s = self.shared.lock().unwrap();
        let Some(c) = s.quarantine.confirm.as_mut().filter(|c| c.id == id) else { return false };
        let before = c.seen.unseen();
        c.seen.drawn_in(lang);
        for &(item, row, rect) in rows {
            c.seen.report(item, row, rect, visible);
        }
        c.seen.unseen() != before
    }

    pub(crate) fn cancel_delete(&self, id: u64) {
        let mut s = self.shared.lock().unwrap();
        if s.quarantine.confirm.as_ref().is_some_and(|c| c.id == id) {
            s.quarantine.confirm = None;
            s.quarantine.listed = None;
        }
        drop(s);
        self.ctx.request_repaint();
    }

    /// A change in the quarantine always goes on to ask: the answer is true.
    fn set_asking(&self, asking: bool) -> bool {
        self.shared.lock().unwrap().quarantine.asking = asking;
        self.ctx.request_repaint();
        true
    }

    /// Runs a change on its own thread and shows what became of it. The quarantine is already
    /// marked busy.
    fn run_change(self: &Arc<Self>, change: impl FnOnce(&AppCore) -> Change + Send + 'static) {
        let me = self.clone();
        let started = self.spawn("quarantine", move || {
            let _frees = Unbusy(&me);
            let done = change(&me);
            me.finish_change(done);
        });
        if let Err(e) = started {
            // Nothing changed, and this is the drawing thread: no change lock and no disk.
            let mut s = self.shared.lock().unwrap();
            s.quarantine.busy = false;
            s.quarantine.asking = false;
            s.quarantine.last_change = Some(Change::NotStarted(e.to_string()));
        }
        self.ctx.request_repaint();
    }

    fn finish_change(&self, done: Change) {
        // Held until the screen has the list, so that an older one never replaces it.
        let _one_change = self.change_lock();
        let items = Arc::new(quarantine::list(&self.data_dir));
        let told = told(&self.data_dir, &items);
        {
            let mut s = self.shared.lock().unwrap();
            s.quarantine.busy = false;
            s.quarantine.asking = false;
            s.quarantine.last_change = Some(done);
            s.quarantine.changed(items);
            if told {
                s.quarantine_listed();
            }
        }
        self.ctx.request_repaint();
    }

    /// "Delete for good" on the confirmation `id`. It counts only once the whole list has been
    /// on screen.
    #[allow(unused_mut, unused_assignments, unused_variables)]
    pub(crate) fn confirm_delete(self: &Arc<Self>, id: u64) {
        let now = self.clock();
        let lang = self.lang();
        let confirm = {
            let mut s = self.shared.lock().unwrap();
            let q = &mut s.quarantine;
            let settled = q.drawn.is_some_and(|d| now.saturating_duration_since(d) >= SETTLE);
            let Some(open) = q.confirm.as_ref().filter(|c| c.id == id) else { return };
            let seen_all = open.seen.unseen() == 0;
            let mut may_delete = true;
            // GUARD-BEGIN(purge-seen)
            may_delete = seen_all;
            // GUARD-END(purge-seen)
            if q.busy || !settled || !may_delete {
                return;
            }
            let Some(confirm) = q.confirm.take() else { return };
            q.busy = true;
            q.asking = confirm.hello;
            q.listed = None;
            confirm
        };
        let bytes = sum(confirm.items.iter().map(|e| e.bytes_on_disk));
        let message = Act::DeleteHeld { items: confirm.items.len(), bytes }.text(lang);
        let hwnd = self.foreground_window();
        self.run_change(move |me| match me.prove(hwnd, &message, !confirm.hello, |asking| me.set_asking(asking)) {
            Ok(proof) => me.delete_listed(&confirm.items, confirm.early, &proof),
            Err(e) => Change::NotProven(e),
        });
    }

    /// Deletes what was listed and is still in the quarantine exactly as listed, nothing else.
    /// The engine deletes by id, so an id the quarantine holds more than once names no one item
    /// and is left alone.
    #[allow(unused_mut, unused_assignments, unused_variables)]
    fn delete_listed(&self, listed: &[QEntry], early: bool, proof: &Proof) -> Change {
        let (held, r) = {
            let _one_change = self.change_lock();
            let held = quarantine::list(&self.data_dir);
            let mut ids: Vec<String> = held.iter().map(|e| e.id.clone()).collect();
            // GUARD-BEGIN(purge-listed)
            ids.retain(|id| listed.iter().any(|l| &l.id == id));
            // GUARD-END(purge-listed)
            // GUARD-BEGIN(purge-unchanged)
            ids.retain(|id| listed.iter().all(|l| &l.id != id || held.contains(l)));
            // GUARD-END(purge-unchanged)
            ids.retain(|id| holds(&held, id) == 1);
            let r = quarantine::purge(&self.data_dir, Some(&ids), early, now_secs(), proof);
            (held, r)
        };
        wdc_core::apply::log(&self.data_dir, "purge", &r);
        outcome(listed, &held, &r)
    }

    /// The Restore button of the entry `id`. Where the click itself is the proof, it counts only
    /// on a list that has looked the same, in the same place, for a moment.
    pub(crate) fn start_restore(self: &Arc<Self>, id: &str) {
        let now = self.clock();
        let lang = self.lang();
        let (entry, click_said) = {
            let mut s = self.shared.lock().unwrap();
            let q = &mut s.quarantine;
            let Some(hello) = q.hello else { return };
            let listing = q.listing();
            let settled = q.listed.as_ref().is_some_and(|(l, _, since)| *l == listing && now.saturating_duration_since(*since) >= SETTLE);
            if q.busy || q.confirm.is_some() || !(hello || settled) {
                return;
            }
            let Some(entry) = q.items.as_ref().and_then(|i| i.iter().find(|e| e.id == id)).cloned() else { return };
            q.busy = true;
            q.asking = hello;
            q.preparing = None;
            (entry, !hello)
        };
        let message = Act::Restore { path: entry.original.clone() }.text(lang);
        let hwnd = self.foreground_window();
        self.run_change(move |me| match me.prove(hwnd, &message, click_said, |asking| me.set_asking(asking)) {
            Ok(proof) => me.restore_listed(&entry, &proof),
            Err(e) => Change::NotProven(e),
        });
    }

    #[allow(unused_mut, unused_assignments)]
    fn restore_listed(&self, entry: &QEntry, proof: &Proof) -> Change {
        let _one_change = self.change_lock();
        let held = quarantine::list(&self.data_dir);
        // The engine restores by id: one held more than once names no one item.
        let mut once = true;
        // GUARD-BEGIN(restore-once)
        once = holds(&held, &entry.id) <= 1;
        // GUARD-END(restore-once)
        if !once {
            return Change::HeldTwice;
        }
        if !held.contains(entry) {
            return Change::NotAsListed;
        }
        let r = self.with_context(|ctx| quarantine::restore(&self.data_dir, &entry.id, ctx, proof));
        wdc_core::apply::log(&self.data_dir, "restore", &serde_json::json!({ "id": entry.id, "result": r.as_ref().map(|e| &e.original) }));
        match r {
            Ok(e) => Change::Restored(e.original),
            Err(why) => Change::RestoreRefused(why),
        }
    }

    /// The agent's `quarantine` call.
    pub(super) fn agent_quarantine(&self) -> Result<Value, String> {
        let value = tools::run_quarantine(&self.data_dir);
        self.refresh_quarantine();
        let who = self.who_is_the_agent();
        let shown = {
            let mut s = self.shared.lock().unwrap();
            s.follow(View::Quarantine, who);
            s.view == View::Quarantine
        };
        if shown {
            // This call runs on the agent's thread, so it may ask the system itself.
            self.learn_hello();
        }
        self.ctx.request_repaint();
        Ok(value)
    }
}

#[cfg(test)]
impl AppCore {
    /// The two halves of a delete button, for tests that act between them.
    pub(crate) fn test_begin_prepare(&self) -> Option<u64> {
        self.begin_prepare()
    }

    pub(crate) fn test_prepare(&self, id: u64, early: bool) {
        self.prepare(id, early);
    }
}
