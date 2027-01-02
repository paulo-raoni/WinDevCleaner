//! System items: what Windows itself manages, report-only.

use std::sync::Arc;

use wdc_core::i18n::{Lang, Msg};
use wdc_core::system::{Kind, Status, SystemItem};

use super::{Keep, State};
use crate::core::{AppCore, View};
use crate::demo::{self, GIB, MIB};

pub fn states() -> Vec<State> {
    vec![
        State::new("not-read", not_read),
        State::new("items", items).size(1120.0, 900.0),
        State::new("items-small", items).size(640.0, 400.0),
        State::new("items-tiny", items).size(320.0, 200.0),
        State::new("items-open", items_open).size(1120.0, 900.0),
        State::new("items-open-focused", items).size(1120.0, 900.0).open_focused(Msg::AppItemErrorReports),
        State::new("items-hibernation", items_hibernation).size(1120.0, 900.0),
        State::new("items-open-small", items_open).size(640.0, 400.0),
        State::new("items-nothing", items_nothing),
        State::new("items-virtual", items_virtual).size(1120.0, 900.0),
        State::new("reading", reading),
    ]
}

fn not_read(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    app.shared.lock().unwrap().view = View::System;
    None
}

pub(super) fn item(kind: Kind, path: Option<&str>, bytes: Option<u64>, status: Status) -> SystemItem {
    SystemItem {
        kind,
        name: "demonstration".into(),
        path: path.map(str::to_string),
        bytes,
        items: None,
        status,
        managed_by: "demonstration".into(),
        note: None,
    }
}

pub(super) fn show(app: &Arc<AppCore>, items: Vec<SystemItem>, open: Option<Kind>) {
    demo::mark(app);
    let mut s = app.shared.lock().unwrap();
    s.system.items = Some(Arc::new(items));
    s.system.open = open;
    s.view = View::System;
}

/// Every status, with and without a path or a size; the absent hibernation file is listed
/// (hibernation is off).
fn list(hibernation: SystemItem) -> Vec<SystemItem> {
    let dumps = format!(r"{}\AppData\Local\CrashDumps", demo::HOME);
    vec![
        item(Kind::RecycleBin, None, Some(3 * GIB), Status::Measured),
        item(Kind::PageFile, Some(r"C:\pagefile.sys"), Some(8 * GIB), Status::Measured),
        item(Kind::SwapFile, Some(r"C:\swapfile.sys"), Some(256 * MIB), Status::Measured),
        hibernation,
        item(Kind::ErrorReports, Some(r"C:\ProgramData\Microsoft\Windows\WER"), Some(120 * MIB), Status::PartialNeedsAdmin),
        item(Kind::CrashDumps, Some(&dumps), Some(45 * MIB), Status::Measured),
        item(Kind::MemoryDumps, Some(r"C:\Windows\Minidump"), None, Status::NeedsAdmin),
        item(Kind::LiveKernelReports, Some(r"C:\Windows\LiveKernelReports"), None, Status::NeedsAdmin),
        item(Kind::SystemRestore, None, None, Status::NeedsAdmin),
    ]
}

pub(super) fn off() -> SystemItem {
    item(Kind::HibernationFile, Some(r"C:\hiberfil.sys"), Some(0), Status::Absent)
}

fn items(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, list(off()), None);
    None
}

fn items_open(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, list(off()), Some(Kind::ErrorReports));
    None
}

fn items_hibernation(app: &Arc<AppCore>, _: Lang) -> Keep {
    let there = item(Kind::HibernationFile, Some(r"C:\hiberfil.sys"), Some(6 * GIB), Status::Measured);
    show(app, list(there), Some(Kind::HibernationFile));
    None
}

fn items_virtual(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, list(off()), Some(Kind::PageFile));
    None
}

/// Nothing to free: what can be freed is empty, and one item could not be read.
fn items_nothing(app: &Arc<AppCore>, _: Lang) -> Keep {
    let list = vec![
        item(Kind::RecycleBin, None, Some(0), Status::Measured),
        item(Kind::PageFile, Some(r"C:\pagefile.sys"), Some(8 * GIB), Status::Measured),
        item(Kind::CrashDumps, Some(r"C:\demo\CrashDumps"), None, Status::Error),
        off(),
        item(Kind::SystemRestore, None, None, Status::NeedsAdmin),
    ];
    show(app, list, None);
    None
}

fn reading(app: &Arc<AppCore>, lang: Lang) -> Keep {
    items(app, lang);
    app.shared.lock().unwrap().system.reading = true;
    None
}
