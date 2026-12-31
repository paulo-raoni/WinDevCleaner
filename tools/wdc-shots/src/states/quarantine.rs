//! "Quarantine": what is held, with restore and purge.

use std::sync::Arc;

use eframe::egui::{pos2, vec2, Rect};
use wdc_core::i18n::Lang;
use wdc_core::quarantine::{Entry, PurgeRefusal, RestoreRefusal};
use wdc_core::rules::Class;

use super::{Keep, State};
use crate::core::notice::{Asked, Who, Why};
use crate::core::quarantine::{Change, Confirm, Left};
use crate::core::{AppCore, View};
use crate::demo::{self, GIB, MIB};

pub fn states() -> Vec<State> {
    vec![
        State::new("empty", empty),
        State::new("empty-left-small", empty_left).size(640.0, 400.0),
        State::new("empty-left-320", empty_left).size(320.0, 200.0),
        State::new("held", held),
        State::new("held-many", held_many),
        State::new("held-many-open", held_many_open),
        State::new("held-many-small", held_many).size(640.0, 400.0),
        State::new("held-detail", held_detail),
        State::new("held-320", held).size(320.0, 200.0),
        State::new("refused-exists", refused_exists),
        State::new("refused-exists-small", refused_exists).size(640.0, 400.0),
        State::new("deleted-left", deleted_left),
        State::new("held-small", held).size(640.0, 400.0),
        State::new("held-long-small", held_long).size(640.0, 400.0),
        State::new("busy", busy),
        State::new("after-change", after_change),
        State::new("confirm-hello", confirm_hello),
        State::new("confirm-click", confirm_click),
        State::new("confirm-mixed", confirm_mixed),
        State::new("confirm-small", confirm_small).size(640.0, 400.0),
        State::new("confirm-unseen-small", confirm_unseen_small).size(640.0, 400.0),
        State::new("confirm-notice-320", confirm_notice).size(320.0, 200.0),
        State::new("explained", explained),
        State::new("nothing-to-delete", nothing_to_delete),
        State::new("no-hello", no_hello),
        State::new("no-hello-small", no_hello).size(640.0, 400.0),
    ]
}

/// The open confirmation of a deletion of `items`.
fn confirm(app: &AppCore, items: Vec<Entry>, hello: bool) {
    show(app, items.clone(), None, false);
    let mut s = app.shared.lock().unwrap();
    s.quarantine.hello = Some(hello);
    s.quarantine.confirm = Some(Confirm::new(1, Arc::new(items), true, hello));
}

fn confirm_hello(app: &Arc<AppCore>, _: Lang) -> Keep {
    confirm(app, may_go(), true);
    None
}

fn confirm_click(app: &Arc<AppCore>, _: Lang) -> Keep {
    confirm(app, may_go(), false);
    None
}

/// A mixed list, two of its items of one kind: one row for both, each with its path and size.
fn confirm_mixed(app: &Arc<AppCore>, _: Lang) -> Keep {
    scanned(app);
    let mut items = may_go();
    items.push(entry(3, r"AppData\Roaming\Code\Cache", "vscode-caches", 640 * MIB));
    items.push(entry(4, r"AppData\Roaming\Code\CachedData", "vscode-caches", 96 * MIB));
    confirm(app, items, true);
    None
}

/// The long list once every row has been on screen.
fn confirm_small(app: &Arc<AppCore>, lang: Lang) -> Keep {
    confirm_unseen_small(app, lang);
    let mut s = app.shared.lock().unwrap();
    if let Some(c) = s.quarantine.confirm.as_mut() {
        let shown = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0));
        for item in 0..c.seen.len() {
            for row in 0..2 {
                c.seen.report(item, row, shown, shown);
            }
        }
    }
    None
}

fn confirm_unseen_small(app: &Arc<AppCore>, _: Lang) -> Keep {
    let item = |n| entry(n, &format!(r"AppData\Roaming\Code\demo-cache-with-a-rather-long-name-{n:02}"), "vscode-caches", 64 * MIB);
    confirm(app, (1..=48).map(item).collect(), true);
    None
}

/// The smallest window: the message of a request that ended scrolls with the list being
/// confirmed.
fn confirm_notice(app: &Arc<AppCore>, lang: Lang) -> Keep {
    confirm_unseen_small(app, lang);
    let who = Who::Agent(demo::AGENT.into());
    app.shared.lock().unwrap().notice.push(who, Asked::Plan("d3m0".into()), Why::Expired);
    None
}

/// Nothing held any more, after a deletion that left two items where they were.
fn empty_left(app: &Arc<AppCore>, _: Lang) -> Keep {
    let left = entries().into_iter().take(2).map(|e| (e.original, Left::NotAsListed)).collect();
    show(app, Vec::new(), Some(Change::Deleted { deleted: 0, bytes: 0, left }), false);
    None
}

/// Approved with every reason on screen.
fn explained(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut items = entries();
    items.iter_mut().for_each(|e| e.explained = true);
    show(app, items, None, false);
    None
}

fn nothing_to_delete(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut items = entries();
    for e in &mut items {
        e.explained = false;
        e.moved_at = now() - 2 * DAY;
    }
    show(app, items, Some(Change::NothingToDelete), false);
    None
}

fn no_hello(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, entries(), None, false);
    app.shared.lock().unwrap().quarantine.hello = Some(false);
    None
}

pub(super) fn show(app: &AppCore, items: Vec<Entry>, last_change: Option<Change>, busy: bool) {
    let mut s = app.shared.lock().unwrap();
    s.quarantine.items = Some(Arc::new(items));
    s.quarantine.last_change = last_change;
    s.quarantine.busy = busy;
    s.quarantine.hello = Some(true);
    s.view = View::Quarantine;
}

const DAY: u64 = 24 * 3600;

fn now() -> u64 {
    wdc_core::time::now_unix_ms() / 1000
}

/// An item moved an hour ago: the view counts its days from the present time.
pub(super) fn entry(n: u32, path: &str, rule: &str, bytes: u64) -> Entry {
    let id = format!("d3m0d3m0-{n}");
    Entry {
        plan_hash: "d3m0".into(),
        original: format!(r"{}\{path}", demo::HOME),
        stored: format!(r"{}\AppData\Local\WinDevCleaner\quarantine\{id}", demo::HOME),
        id,
        file_id: "0:0".into(),
        is_dir: true,
        rule_id: rule.into(),
        class: Class::RegenerableCache,
        bytes_on_disk: bytes,
        expected_freed_bytes: bytes,
        moved_at: now() - 3600,
        // What a move records when the rows were left closed.
        explained: false,
    }
}

fn entries() -> Vec<Entry> {
    vec![
        aged(8, entry(0, r"AppData\Local\pip\Cache", "pip-cache", 2 * GIB + 310 * MIB)),
        // Approved with every reason on screen: it may go before the 7 days.
        Entry { explained: true, ..entry(1, r"AppData\Local\uv\cache", "uv-cache", GIB + 87 * MIB) },
        aged(3, entry(2, r"demo-projects\build-output", "demo-unknown-rule", 412 * MIB)),
    ]
}

pub(super) fn aged(days: u64, e: Entry) -> Entry {
    Entry { moved_at: now() - days * DAY, ..e }
}

/// Of [`entries`], what may be deleted now: what a confirmation lists.
fn may_go() -> Vec<Entry> {
    entries().into_iter().take(2).collect()
}

/// 40 items of 6 rules, some still waiting.
fn many() -> Vec<Entry> {
    let rules = [
        ("edge-cache", r"AppData\Local\Microsoft\Edge\User Data\Profile {n}\Cache", 310 * MIB),
        ("playwright-browsers", r"AppData\Local\ms-playwright\demo-browser-{n}", 420 * MIB),
        ("vscode-caches", r"AppData\Roaming\Code\demo-cache-{n}", 96 * MIB),
        ("nvidia-shader-caches", r"AppData\Local\NVIDIA\demo-shaders-{n}", 140 * MIB),
        ("temp-old", r"AppData\Local\Temp\demo-old-{n}", 22 * MIB),
        ("demo-unknown-rule", r"demo-projects\demo-build-{n}", 58 * MIB),
    ];
    (0..40_u32)
        .map(|n| {
            let (rule, path, bytes) = rules[n as usize % rules.len()];
            let mut e = entry(n, &path.replace("{n}", &n.to_string()), rule, bytes + u64::from(n) * MIB);
            e.moved_at = now() - (1 + u64::from(n) % 3 * 4) * DAY;
            // Two of the rules' items were never seen: the young ones still wait.
            e.explained = n % 6 < 4;
            e
        })
        .collect()
}

/// The last scan, so that the ring has parts.
pub(super) fn scanned(app: &AppCore) {
    app.shared.lock().unwrap().space.loaded = Some(demo::Tree::new().loaded(vec![]));
}

fn empty(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    show(app, vec![], None, false);
    None
}

fn held(app: &Arc<AppCore>, _: Lang) -> Keep {
    scanned(app);
    show(app, entries(), None, false);
    None
}

fn held_many(app: &Arc<AppCore>, _: Lang) -> Keep {
    scanned(app);
    show(app, many(), None, false);
    None
}

/// Leaves open what the key names, as the screen writes it (`ui/quarantine.rs`).
fn left_open(app: &AppCore, key: String) {
    app.shared.lock().unwrap().quarantine.open.insert(key, true);
}

fn held_many_open(app: &Arc<AppCore>, lang: Lang) -> Keep {
    held_many(app, lang);
    left_open(app, "group\ntrue\nedge-cache".into());
    None
}

fn held_detail(app: &Arc<AppCore>, lang: Lang) -> Keep {
    held(app, lang);
    let e = &entries()[2];
    left_open(app, format!("item\n{}\n{}", e.id, e.stored));
    None
}

fn refused_exists(app: &Arc<AppCore>, _: Lang) -> Keep {
    scanned(app);
    let e = &entries()[1];
    let why = RestoreRefusal::OriginalExists { original: e.original.clone(), stored: e.stored.clone() };
    show(app, entries(), Some(Change::RestoreRefused(why)), false);
    None
}

fn deleted_left(app: &Arc<AppCore>, _: Lang) -> Keep {
    scanned(app);
    let why = PurgeRefusal::DeleteFailed { error: "access denied".into() };
    let left = vec![(format!(r"{}\AppData\Local\demo-cache", demo::HOME), Left::Refused(why))];
    show(app, entries(), Some(Change::Deleted { deleted: 2, bytes: 3 * GIB, left }), false);
    None
}

/// More than the smallest window shows: the list is cut at its lower edge.
fn held_long(app: &Arc<AppCore>, _: Lang) -> Keep {
    let item = |n| entry(n, &format!(r"AppData\Roaming\Code\demo-cache-with-a-rather-long-name-{n:02}"), "vscode-caches", 64 * MIB);
    show(app, (1..=12).map(item).collect(), None, false);
    None
}

fn busy(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, entries(), None, true);
    None
}

fn after_change(app: &Arc<AppCore>, _: Lang) -> Keep {
    let path = format!(r"{}\AppData\Local\demo-cache", demo::HOME);
    show(app, entries(), Some(Change::Restored(path)), false);
    None
}
