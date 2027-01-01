//! Installed programs and the folders an uninstall left behind.

use std::sync::Arc;

use wdc_core::i18n::Lang;
use wdc_core::programs::{explain_command, Field, Leftover, Program, Report, Scope, View as RegistryView};
use wdc_core::rules::Class;

use super::{Keep, State};
use crate::core::programs::Open;
use crate::core::{AppCore, View};
use crate::demo::{self, GIB, MIB};

pub fn states() -> Vec<State> {
    vec![
        State::new("not-read", not_read),
        State::new("list-with-leftovers", with_leftovers).size(1120.0, 900.0),
        State::new("list-small", with_leftovers).size(640.0, 400.0),
        State::new("none", none),
        State::new("first-look", first_look).size(1120.0, 900.0),
        State::new("read-errors", read_errors).size(1120.0, 900.0),
        State::new("list-open", list_open).size(1120.0, 900.0),
        State::new("leftover-open", leftover_open).size(1120.0, 900.0),
        State::new("many", many).size(1120.0, 900.0),
        State::new("many-small", many).size(640.0, 400.0),
    ]
}

fn not_read(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    app.shared.lock().unwrap().view = View::Programs;
    None
}

pub(super) fn show(app: &AppCore, report: Report) {
    let mut s = app.shared.lock().unwrap();
    s.programs.report = Some(Arc::new(report));
    s.view = View::Programs;
}

pub(super) fn program(name: &str, scope: Scope) -> Program {
    Program {
        key_name: name.into(),
        scope,
        view: RegistryView::X64,
        name: name.into(),
        publisher: None,
        version: None,
        install_date: None,
        reported_size_bytes: None,
        install_location: None,
        uninstall_command: None,
        quiet_uninstall_command: None,
    }
}

/// One program with everything Windows may say of it, one with almost nothing.
fn programs() -> Vec<Program> {
    let mut editor = program("Demo Editor", Scope::User);
    editor.publisher = Some("Demo Vendor".into());
    editor.version = Some("1.2.3".into());
    editor.install_date = Some("2030-01-02".into());
    editor.reported_size_bytes = Some(GIB + 200 * MIB);
    let uninstall = format!(r#""{}\AppData\Local\Programs\Demo Editor\uninstall.exe""#, demo::HOME);
    editor.quiet_uninstall_command = Some(format!("{uninstall} /S"));
    editor.uninstall_command = Some(uninstall);
    vec![editor, program("Demo Viewer", Scope::Machine)]
}

pub(super) fn leftover(folder: &str, matched: Field) -> Leftover {
    let folder = format!(r"{}\AppData\Roaming\{folder}", demo::HOME);
    Leftover {
        explain: explain_command(&folder),
        folder,
        program: "Demo Player".into(),
        publisher: Some("Demo Vendor".into()),
        matched,
        class: Class::InstallLeftover,
        candidate: true,
        actionable: false,
        note: "demonstration".into(),
    }
}

fn with_leftovers(app: &Arc<AppCore>, _: Lang) -> Keep {
    let leftovers = vec![leftover("Demo Player", Field::Name), leftover("Demo Vendor", Field::Publisher)];
    show(app, Report { programs: programs(), leftovers, leftovers_checked: true, ..Default::default() });
    None
}

/// No program and no leftover.
fn none(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    show(app, Report { leftovers_checked: true, ..Default::default() });
    None
}

/// Nothing to compare with yet: the note says the leftovers were not checked.
fn first_look(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, Report { programs: programs(), first_look: true, ..Default::default() });
    None
}

fn read_errors(app: &Arc<AppCore>, _: Lang) -> Keep {
    let errors = vec![
        r"demonstration: HKCU\...\Uninstall\Demo Editor: access is denied".into(),
        r"demonstration: HKLM\...\Uninstall: access is denied".into(),
    ];
    show(app, Report { programs: programs(), unreadable: 2, errors, ..Default::default() });
    None
}

/// The row of the first program open, with its commands.
fn list_open(app: &Arc<AppCore>, lang: Lang) -> Keep {
    with_leftovers(app, lang);
    app.shared.lock().unwrap().programs.open = Some(Open::Program(Scope::User, RegistryView::X64, "Demo Editor".into()));
    None
}

/// The row of the uninstalled program open, with its folders.
fn leftover_open(app: &Arc<AppCore>, lang: Lang) -> Keep {
    with_leftovers(app, lang);
    app.shared.lock().unwrap().programs.open = Some(Open::Leftover("Demo Player".into(), Some("Demo Vendor".into())));
    None
}

/// Twelve programs of varied sizes, two of them without one.
fn many(app: &Arc<AppCore>, _: Lang) -> Keep {
    let names = [
        "Editor", "Viewer", "Player", "Compiler", "Terminal", "Archiver", "Browser", "Designer", "Debugger", "Notebook", "Recorder", "Scanner",
    ];
    let sizes = [2048, 180, 940, 5200, 12, 45, 610, 3300, 88, 7];
    let programs = names
        .iter()
        .enumerate()
        .map(|(n, name)| {
            let mut p = program(&format!("Demo {name}"), if n % 3 == 0 { Scope::Machine } else { Scope::User });
            p.publisher = (n % 4 != 3).then(|| "Demo Vendor".into());
            p.reported_size_bytes = sizes.get(n).map(|mib| mib * MIB);
            p
        })
        .collect();
    show(app, Report { programs, leftovers_checked: true, ..Default::default() });
    None
}
