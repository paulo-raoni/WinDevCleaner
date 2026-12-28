//! System items: what Windows itself manages, report-only.

use std::sync::Arc;

use wdc_core::i18n::Lang;
use wdc_core::system::{Kind, Status, SystemItem};

use super::{Keep, State};
use crate::core::{AppCore, View};
use crate::demo::{self, GIB, MIB};

pub fn states() -> Vec<State> {
    vec![State::new("not-read", not_read), State::new("items", items).size(1120.0, 900.0), State::new("items-small", items).size(640.0, 400.0)]
}

fn not_read(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    app.shared.lock().unwrap().view = View::System;
    None
}

fn item(kind: Kind, path: Option<&str>, bytes: Option<u64>, status: Status) -> SystemItem {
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

/// Every status, with and without a path or a size; the absent hibernation file is listed
/// (hibernation is off) and the other absent item is not.
fn items(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    let dumps = format!(r"{}\AppData\Local\CrashDumps", demo::HOME);
    let list = vec![
        item(Kind::RecycleBin, None, Some(3 * GIB), Status::Measured),
        item(Kind::PageFile, Some(r"C:\pagefile.sys"), Some(8 * GIB), Status::Measured),
        item(Kind::SwapFile, Some(r"C:\swapfile.sys"), None, Status::Measured),
        item(Kind::HibernationFile, Some(r"C:\hiberfil.sys"), Some(0), Status::Absent),
        item(Kind::ErrorReports, Some(r"C:\ProgramData\Microsoft\Windows\WER"), Some(120 * MIB), Status::PartialNeedsAdmin),
        item(Kind::CrashDumps, Some(&dumps), Some(45 * MIB), Status::Measured),
        item(Kind::MemoryDumps, Some(r"C:\Windows\Minidump"), None, Status::NeedsAdmin),
        item(Kind::LiveKernelReports, Some(r"C:\Windows\LiveKernelReports"), None, Status::Error),
        item(Kind::SystemRestore, None, None, Status::Absent),
    ];
    let mut s = app.shared.lock().unwrap();
    s.system.items = Some(Arc::new(list));
    s.view = View::System;
    None
}
