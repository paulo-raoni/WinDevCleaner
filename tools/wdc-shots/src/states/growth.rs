//! "What grew?": the comparison of two scans.

use std::sync::Arc;

use wdc_core::diff::{Change, Diff, DirChange, FileChange, Side};
use wdc_core::i18n::Lang;

use super::{Keep, State};
use crate::core::growth::Clock;
use crate::core::{AppCore, View};
use crate::demo::{self, GIB, MIB};

pub fn states() -> Vec<State> {
    vec![
        State::new("none", none),
        State::new("none-small", none).size(640.0, 400.0),
        State::new("changes", changes),
        State::new("changes-small", changes).size(640.0, 400.0),
        State::new("changes-150", changes).scaled(1.5),
        State::new("changes-200", changes).scaled(2.0),
        State::new("nothing-above-minimum", nothing),
        State::new("all-shrank", all_shrank),
        State::new("detail-open", detail_open),
        State::new("detail-open-small", detail_open).size(640.0, 400.0),
        State::new("several-open", several_open),
        State::new("several-open-small", several_open).size(640.0, 400.0),
        State::new("files-open", files_open),
        State::new("error", error),
        State::new("many", many),
        State::new("many-small", many).size(640.0, 400.0),
    ]
}

fn none(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    app.shared.lock().unwrap().view = View::Growth;
    None
}

fn show(app: &AppCore, delta_bytes: i64, dirs: Vec<DirChange>, files: Vec<FileChange>, more: usize) {
    let side = |created: &str, bytes_on_disk: u64| Side {
        snapshot: "demo".into(),
        created: created.into(),
        bytes_on_disk,
        files: 412_345,
    };
    let diff = Diff {
        from: side("2030-01-01T03:04:05Z", 57 * GIB),
        to: side("2030-01-02T03:04:05Z", 61 * GIB),
        roots: vec![demo::HOME.into()],
        delta_bytes,
        dirs,
        files,
        more,
        min_bytes: MIB,
    };
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(demo::loaded());
    s.growth.diff = Some(Ok(Arc::new(diff)));
    // The year of the demonstration's dates, so that a picture is the same in any year.
    s.growth.clock = Some(Clock { year: 2030, offset_minutes: 0 });
    s.view = View::Growth;
}

fn dir(path: &str, change: Change, old: u64, new: u64) -> DirChange {
    DirChange {
        path: format!(r"{}\{path}", demo::HOME),
        change,
        old_bytes: old,
        new_bytes: new,
        delta_bytes: new as i64 - old as i64,
        old_files: 0,
        new_files: 0,
        rule: None,
        unknown: false,
    }
}

/// A change of a folder that a built-in rule knows.
fn known(rule: &str, path: &str, change: Change, old: u64, new: u64) -> DirChange {
    DirChange { rule: Some(rule.into()), ..dir(path, change, old, new) }
}

fn file(path: &str, change: Change, old: u64, new: u64) -> FileChange {
    FileChange { path: format!(r"{}\{path}", demo::HOME), change, old_bytes: old, new_bytes: new, delta_bytes: new as i64 - old as i64 }
}

fn some_dirs() -> Vec<DirChange> {
    vec![
        dir("demo-projects", Change::Grown, 2 * GIB, 5 * GIB + 512 * MIB),
        dir(r"demo-projects\demo-build", Change::New, 0, 3 * GIB),
        known("pip-cache", r"AppData\Local\pip\Cache", Change::Grown, GIB, 3 * GIB + 120 * MIB),
        known("playwright-browsers", r"AppData\Local\ms-playwright\chromium-demo", Change::New, 0, 700 * MIB),
        known("playwright-browsers", r"AppData\Local\ms-playwright\firefox-demo", Change::New, 0, 340 * MIB),
        dir(r"AppData\Local\Yarn\Cache", Change::Grown, 200 * MIB, 1100 * MIB),
        dir(r".cargo\registry", Change::Shrunk, 2 * GIB, 2 * GIB - 640 * MIB),
        dir(r"demo-projects\demo-old", Change::Removed, 300 * MIB, 0),
    ]
}

pub(super) fn changes(app: &Arc<AppCore>, _: Lang) -> Keep {
    let files = vec![
        file(r"demo-projects\demo-build\demo.bin", Change::New, 0, GIB),
        file(r"Saved Games\demo.sav", Change::Grown, 20 * MIB, 32 * MIB),
    ];
    show(app, 6 * GIB as i64, some_dirs(), files, 7);
    None
}

fn nothing(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, -4096, vec![], vec![], 0);
    None
}

fn all_shrank(app: &Arc<AppCore>, _: Lang) -> Keep {
    let dirs = vec![
        dir(r".cargo\registry", Change::Shrunk, 3 * GIB, GIB),
        dir(r"demo-projects\demo-old", Change::Removed, 900 * MIB, 0),
        dir(r"AppData\Local\Temp", Change::Shrunk, 700 * MIB, 400 * MIB),
    ];
    show(app, -(3 * GIB as i64), dirs, vec![], 0);
    None
}

fn detail_open(app: &Arc<AppCore>, lang: Lang) -> Keep {
    changes(app, lang);
    // The folder that holds another listed one: its detail says so.
    app.shared.lock().unwrap().growth.show = Some(format!(r"{}\demo-projects", demo::HOME));
    None
}

fn several_open(app: &Arc<AppCore>, lang: Lang) -> Keep {
    changes(app, lang);
    app.shared.lock().unwrap().growth.show = Some(format!(r"{}\AppData\Local\ms-playwright\chromium-demo", demo::HOME));
    None
}

fn files_open(app: &Arc<AppCore>, lang: Lang) -> Keep {
    changes(app, lang);
    app.shared.lock().unwrap().growth.show = Some(format!(r"{}\demo-projects\demo-build\demo.bin", demo::HOME));
    None
}

fn error(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    let mut s = app.shared.lock().unwrap();
    s.growth.diff = Some(Err("demonstration: the snapshot could not be read".into()));
    s.view = View::Growth;
    None
}

fn many(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, 20 * GIB as i64, many_dirs(), vec![], 3);
    None
}

fn many_dirs() -> Vec<DirChange> {
    (0..30u64)
        .map(|i| {
            let size = (3000 - 89 * i) * MIB;
            // A folder that holds another, and two of one name.
            let path = match i {
                0 => r"demo-projects\web".into(),
                3 => r"demo-projects\web\node_modules".into(),
                6 => r"demo-projects\api\node_modules".into(),
                _ => format!(r"demo-projects\demo-folder-{:02}", i + 1),
            };
            match i % 3 {
                0 => dir(&path, Change::Grown, 100 * MIB, 100 * MIB + size),
                1 => dir(&path, Change::New, 0, size),
                _ => dir(&path, Change::Shrunk, size + 100 * MIB, 100 * MIB),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wdc_core::fmt;

    /// From 1000 to 1023 of a unit is written "1,000 MB" and the like, which reads as a mistake.
    #[test]
    fn no_size_of_the_demonstration_reads_as_a_thousand_megabytes() {
        for dirs in [some_dirs(), many_dirs()] {
            let mut sizes: Vec<u64> = dirs.iter().flat_map(|d| [d.old_bytes, d.new_bytes, d.delta_bytes.unsigned_abs()]).collect();
            // A rule's row says the sum of its folders.
            let ruled = dirs.iter().filter_map(|d| d.rule.as_deref()).map(|rule| {
                dirs.iter().filter(|d| d.rule.as_deref() == Some(rule)).map(|d| d.delta_bytes.unsigned_abs()).sum::<u64>()
            });
            sizes.extend(ruled);
            for bytes in sizes {
                assert!(!(1000 * MIB..1024 * MIB).contains(&bytes), "{}", fmt::bytes(Lang::En, bytes));
            }
        }
    }
}
