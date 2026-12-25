//! "What grew?": the comparison of two scans.

use std::sync::Arc;

use wdc_core::diff::{Change, Diff, DirChange, FileChange, Side};
use wdc_core::i18n::Lang;

use super::{Keep, State};
use crate::core::{AppCore, View};
use crate::demo::{self, GIB, MIB};

pub fn states() -> Vec<State> {
    vec![State::new("none", none), State::new("changes", changes), State::new("nothing-above-minimum", nothing), State::new("changes-small", changes).size(640.0, 400.0)]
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
    s.view = View::Growth;
}

fn dir(path: &str, change: Change, delta_bytes: i64) -> DirChange {
    DirChange {
        path: format!(r"{}\{path}", demo::HOME),
        change,
        old_bytes: 0,
        new_bytes: 0,
        delta_bytes,
        old_files: 0,
        new_files: 0,
        rule: None,
        unknown: false,
    }
}

fn changes(app: &Arc<AppCore>, _: Lang) -> Keep {
    let gib = GIB as i64;
    let mib = MIB as i64;
    let dirs = vec![
        dir(r"demo-projects\demo-build", Change::New, 3 * gib),
        dir(r"AppData\Local\pip\Cache", Change::Grown, 2 * gib + 120 * mib),
        dir(r".cargo\registry", Change::Shrunk, -(640 * mib)),
        dir(r"demo-projects\demo-old", Change::Removed, -(300 * mib)),
    ];
    let file = |path: &str, change, delta_bytes| FileChange {
        path: format!(r"{}\{path}", demo::HOME),
        change,
        old_bytes: 0,
        new_bytes: 0,
        delta_bytes,
    };
    let files = vec![
        file(r"demo-projects\demo-build\demo.bin", Change::New, gib),
        file(r"Saved Games\demo.sav", Change::Shrunk, -(12 * mib)),
    ];
    show(app, 4 * gib, dirs, files, 7);
    None
}

fn nothing(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, -4096, vec![], vec![], 0);
    None
}
