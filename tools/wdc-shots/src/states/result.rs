//! The result of an apply, on the plan screen.

use std::sync::Arc;

use wdc_core::apply::{ApplyReport, ItemOutcome, Skip};
use wdc_core::fsops::{Holder, OpError};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::presence::{Method, Proof};
use wdc_core::quarantine::{Entry, PurgeOutcome, PurgeRefusal, PurgeReport, VolumeMeasure};
use wdc_core::rules::Class;

use super::{Keep, State};
use crate::core::{AppCore, Since, View};
use crate::demo::{self, GIB, HOME, T0};

pub fn states() -> Vec<State> {
    let both = |name: &'static str, small: &'static str, fill: super::Fill| [State::new(name, fill), State::new(small, fill).size(640.0, 400.0)];
    [
        both("moved", "moved-small", moved),
        both("skipped", "skipped-small", skipped),
        both("deleted", "deleted-small", deleted),
        both("refused-partial", "refused-partial-small", refused_partial),
        both("nothing-moved", "nothing-moved-small", nothing_moved),
    ]
    .into_iter()
    .flatten()
    .chain([State::new("moved-tiny", moved).scaled(2.0)])
    .chain([
        State::new("moved-open", moved).size(1120.0, 900.0).open(Msg::ItemNamePip),
        State::new("deleted-open", deleted).size(1120.0, 900.0).open(Msg::ItemNamePip),
        State::new("refused-partial-long", refused_partial).size(1120.0, 1100.0),
        State::new("refused-partial-tiny", refused_partial).size(320.0, 900.0),
        State::new("moved-some-gone", some_gone),
        State::new("moved-some-gone-small", some_gone).size(640.0, 400.0),
        State::new("moved-held", moved).held(),
        State::new("deleted-held", deleted).held(),
    ])
    .collect()
}

fn volume(volume: &str, free_before: Option<u64>, free_after: Option<u64>) -> VolumeMeasure {
    VolumeMeasure { volume: volume.into(), free_before, free_after, expected_freed_bytes: 0 }
}

/// The demonstration plan applied: the first `moved` items moved, the others skipped.
fn report(moved: usize) -> ApplyReport {
    let plan = demo::plan();
    let items: Vec<ItemOutcome> = plan
        .items
        .iter()
        .enumerate()
        .map(|(n, i)| {
            // The engine never acts on a rule it does not know: what left has a known one.
            let known = n >= moved || i.rule_id != "demo-unknown-rule";
            let path = if known { i.path.clone() } else { format!(r"{HOME}\AppData\Roaming\Code\CachedData") };
            let rule_id = if known { i.rule_id.clone() } else { "vscode-caches".into() };
            ItemOutcome {
            path: path.clone(),
            rule_id: rule_id.clone(),
            expected_freed_bytes: i.expected_freed_bytes,
            moved: (n < moved).then(|| Entry {
                id: n.to_string(),
                plan_hash: plan.hash.clone(),
                original: path,
                stored: format!(r"C:\demo-quarantine\{n}"),
                file_id: i.file_id.clone(),
                is_dir: true,
                rule_id,
                class: Class::RegenerableCache,
                bytes_on_disk: i.bytes_on_disk,
                expected_freed_bytes: i.expected_freed_bytes,
                moved_at: T0 + 60,
                // What a move records when the rows were left closed.
                explained: false,
            }),
            skipped: (n >= moved).then(|| match n {
                0 => Skip::Missing,
                _ => Skip::HeldOpen {
                    stage: "rename",
                    error: OpError { kind: "access-denied", code: 5 },
                    holders: vec![Holder { name: "demo-editor.exe".into(), pid: 4242 }],
                },
            }),
        }})
        .collect();
    let moved_bytes = items.iter().filter_map(|i| i.moved.as_ref()).map(|e| e.bytes_on_disk).sum();
    ApplyReport {
        plan_hash: plan.hash,
        skipped: items.len() - moved,
        items,
        moved,
        moved_bytes,
        skipped_bytes: 0,
        purged_bytes: None,
        expected_freed_bytes: moved_bytes,
        volumes: vec![volume(r"C:\", Some(38 * GIB), Some(38 * GIB))],
        purge: None,
        quarantine_held_bytes: moved_bytes,
        proof: Proof::new(Method::AppApproval),
    }
}

/// The deletion of what was moved: each item with why it was not deleted, if it was not.
fn purged(mut r: ApplyReport, why: impl Fn(usize) -> Option<PurgeRefusal>) -> ApplyReport {
    // A deletion is approved with every reason on screen.
    r.items.iter_mut().filter_map(|i| i.moved.as_mut()).for_each(|e| e.explained = true);
    let items: Vec<PurgeOutcome> = r
        .items
        .iter()
        .filter_map(|i| i.moved.as_ref())
        .enumerate()
        .map(|(n, e)| {
            let refused = why(n);
            PurgeOutcome { id: e.id.clone(), original: e.original.clone(), bytes_on_disk: e.bytes_on_disk, purged: refused.is_none(), refused }
        })
        .collect();
    let bytes = items.iter().filter(|i| i.purged).map(|i| i.bytes_on_disk).sum::<u64>();
    r.purged_bytes = Some(bytes);
    r.quarantine_held_bytes -= bytes;
    let volumes = vec![volume(r"C:\", Some(38 * GIB), Some(38 * GIB + bytes))];
    r.purge = Some(PurgeReport { items, purged_bytes: bytes, volumes, quarantine_held_bytes: r.quarantine_held_bytes });
    r
}

fn show(app: &AppCore, report: ApplyReport) -> Keep {
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(demo::loaded());
    s.approval.last_apply = Some(Arc::new(report));
    s.view = View::Plan;
    None
}

fn moved(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, report(3))
}

/// A move of which one item has left the quarantine since.
fn some_gone(app: &Arc<AppCore>, _: Lang) -> Keep {
    let r = report(3);
    let there = r.items.iter().filter_map(|i| i.moved.as_ref()).skip(1).map(|e| e.bytes_on_disk).sum();
    let since = Since { gone: ["0".to_string()].into(), bytes: Some(there), ..Since::default() };
    show(app, r);
    app.shared.lock().unwrap().approval.since = Arc::new(since);
    None
}

fn skipped(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, report(2))
}

fn deleted(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, purged(report(3), |_| None))
}

/// One item deleted, one no longer what was moved, one that failed half-way: refusals one apply
/// can give together. Whether the list was seen is one answer for the whole plan.
fn refused_partial(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut r = purged(report(3), |n| match n {
        0 => None,
        1 => Some(PurgeRefusal::Changed),
        _ => Some(PurgeRefusal::DeleteFailed { error: "demonstration: access denied".into() }),
    });
    // A volume with no measure after.
    r.volumes.push(volume(r"D:\", Some(10 * GIB), None));
    show(app, r)
}

fn nothing_moved(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, report(0))
}
