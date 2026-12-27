//! "Quarantine": what is held, with restore and purge.

use std::sync::Arc;

use eframe::egui::{pos2, vec2, Rect};
use wdc_core::i18n::Lang;
use wdc_core::quarantine::Entry;
use wdc_core::rules::Class;

use super::{Keep, State};
use crate::core::notice::{Asked, Who, Why};
use crate::core::quarantine::{Change, Confirm};
use crate::core::{AppCore, View};
use crate::demo::{self, GIB, MIB};

pub fn states() -> Vec<State> {
    vec![
        State::new("empty", empty),
        State::new("held", held),
        State::new("held-small", held).size(640.0, 400.0),
        State::new("held-long-small", held_long).size(640.0, 400.0),
        State::new("busy", busy),
        State::new("after-change", after_change),
        State::new("confirm-hello", confirm_hello),
        State::new("confirm-click", confirm_click),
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
    confirm(app, entries(), true);
    None
}

fn confirm_click(app: &Arc<AppCore>, _: Lang) -> Keep {
    confirm(app, entries(), false);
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

/// Approved with every reason on screen.
fn explained(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut items = entries();
    items.iter_mut().for_each(|e| e.explained = true);
    show(app, items, None, false);
    None
}

fn nothing_to_delete(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, entries(), Some(Change::NothingToDelete), false);
    None
}

fn no_hello(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, entries(), None, false);
    app.shared.lock().unwrap().quarantine.hello = Some(false);
    None
}

fn show(app: &AppCore, items: Vec<Entry>, last_change: Option<Change>, busy: bool) {
    let mut s = app.shared.lock().unwrap();
    s.quarantine.items = Some(Arc::new(items));
    s.quarantine.last_change = last_change;
    s.quarantine.busy = busy;
    s.quarantine.hello = Some(true);
    s.view = View::Quarantine;
}

/// An item moved an hour ago: the view counts its days from the present time.
fn entry(n: u32, path: &str, rule: &str, bytes: u64) -> Entry {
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
        moved_at: wdc_core::time::now_unix_ms() / 1000 - 3600,
        // What a move records when the rows were left closed.
        explained: false,
    }
}

fn entries() -> Vec<Entry> {
    vec![
        entry(0, r"AppData\Local\pip\Cache", "pip-cache", 2 * GIB + 310 * MIB),
        entry(1, r"AppData\Local\uv\cache", "uv-cache", GIB + 87 * MIB),
        entry(2, r"demo-projects\build-output", "demo-unknown-rule", 412 * MIB),
    ]
}

fn empty(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    show(app, vec![], None, false);
    None
}

fn held(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, entries(), None, false);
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
