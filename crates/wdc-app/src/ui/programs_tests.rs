//! Installed programs: real sentences with singular and plural, columns that line up and what a
//! row opens to.

use std::sync::Arc;

use eframe::egui::accesskit::Role;
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::programs::{explain_command, Field, Leftover, Program, Report, Scope, View as RegistryView};
use wdc_core::rules::Class;

use crate::core::View;
use crate::testing::{hostile, shows_and_never_obeys, Fixture, Window};

fn program(name: &str, size: Option<u64>) -> Program {
    Program {
        key_name: name.into(),
        scope: Scope::User,
        view: RegistryView::X64,
        name: name.into(),
        publisher: None,
        version: None,
        install_date: None,
        reported_size_bytes: size,
        install_location: None,
        uninstall_command: None,
        quiet_uninstall_command: None,
    }
}

fn open(f: &Fixture, report: Report) -> Window {
    {
        let mut s = f.core.shared.lock().unwrap();
        s.programs.report = Some(Arc::new(report));
        s.view = View::Programs;
    }
    let mut window = Window::new(f, 1120.0, 720.0);
    window.draw();
    window
}

/// Opens the row whose name starts with `name`.
fn open_row(window: &mut Window, name: &str) {
    let row = window.widgets.iter().find(|w| w.role == Role::Button && w.text.starts_with(name));
    let at = row.unwrap_or_else(|| panic!("no row {name}: {:#?}", window.widgets)).rect.center();
    window.click_at(at);
    window.draw();
}

#[test]
fn the_programs_are_counted_in_a_sentence_in_both_languages() {
    for lang in [Lang::En, Lang::PtBr] {
        for (n, sentence) in [(1, lang.t(Msg::AppProgramsCountOne).to_string()), (2, lang.fmt(Msg::AppProgramsCount, &[("n", "2")]))] {
            let f = Fixture::new(&format!("programs-count-{n}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let programs = (0..n).map(|i| program(&format!("Demo {i}"), None)).collect();
            let window = open(&f, Report { programs, ..Default::default() });
            assert!(window.shows(&sentence), "{:#?}", window.widgets);
        }
    }
}

#[test]
fn sizes_and_names_are_in_columns() {
    let f = Fixture::new("programs-columns");
    let programs = vec![program("Demo Editor", Some(3 << 30)), program("Demo Viewer", Some(4096))];
    let window = open(&f, Report { programs, ..Default::default() });
    let name = |text: &str| window.painted.iter().find(|p| p.text == text).unwrap_or_else(|| panic!("{text} is not drawn")).ink.left();
    assert!((name("Demo Editor") - name("Demo Viewer")).abs() < 0.5);
    let (a, b) = (window.widget(&fmt::bytes(Lang::En, 3 << 30)), window.widget(&fmt::bytes(Lang::En, 4096)));
    assert!((a.rect.right() - b.rect.right()).abs() < 0.5, "{a:?} {b:?}");
}

#[test]
fn a_leftover_folder_is_a_candidate_with_no_command_line_to_run() {
    let f = Fixture::new("programs-leftover");
    let folder = r"C:\Users\demo\AppData\Roaming\Demo Player".to_string();
    let left = Leftover {
        explain: explain_command(&folder),
        folder: folder.clone(),
        program: "Demo Player".into(),
        publisher: None,
        matched: Field::Name,
        class: Class::InstallLeftover,
        candidate: true,
        actionable: false,
        note: "demonstration".into(),
    };
    let mut window = open(&f, Report { leftovers: vec![left], leftovers_checked: true, ..Default::default() });
    open_row(&mut window, "Demo Player");
    assert!(window.shows(&folder));
    assert!(window.shows(Lang::En.t(Msg::AppProgramsCandidate)));
    assert!(!window.shows("wdc "), "{:#?}", window.widgets);
}

#[test]
fn why_the_leftovers_were_not_checked_is_a_sentence_for_the_window() {
    for (unreadable, message) in [(0, Msg::AppProgramsFirstLook), (1, Msg::AppProgramsUnreadableOne), (2, Msg::AppProgramsUnreadable)] {
        let f = Fixture::new(&format!("programs-unchecked-{unreadable}"));
        let errors = (0..unreadable).map(|i| format!("demonstration key {i}")).collect();
        let report = Report { unreadable, errors, first_look: unreadable == 0, ..Default::default() };
        let mut window = open(&f, report);
        let sentence = Lang::En.fmt(message, &[("n", &unreadable.to_string())]);
        assert!(window.shows(&sentence), "{:#?}", window.widgets);
        assert!(!window.shows("(s)") && !window.shows("Run it"));
        if unreadable > 0 {
            open_row(&mut window, &unreadable.to_string());
            assert!(window.find(&sentence).is_some(), "{:#?}", window.widgets);
            assert!(window.shows("demonstration key 0"));
            assert!(!window.shows("(s)") && !window.shows("Run it"));
        }
    }
}

#[test]
fn what_the_registry_says_is_shown_and_never_obeyed() {
    let f = Fixture::new("programs-hostile");
    let demo = Program {
        publisher: Some(hostile("publisher")),
        version: Some(hostile("version")),
        install_date: Some(hostile("date")),
        uninstall_command: Some(hostile("uninstall")),
        quiet_uninstall_command: Some(hostile("quiet")),
        ..program(&hostile("program"), None)
    };
    let left = Leftover {
        explain: String::new(),
        folder: hostile("folder"),
        program: hostile("gone"),
        publisher: None,
        matched: Field::Name,
        class: Class::InstallLeftover,
        candidate: true,
        actionable: false,
        note: "demonstration".into(),
    };
    let report = Report {
        programs: vec![demo],
        leftovers: vec![left],
        leftovers_checked: true,
        errors: vec![hostile("error")],
        ..Default::default()
    };
    let mut window = open(&f, report);
    shows_and_never_obeys(&window, &["program", "publisher", "folder", "gone"]);
    open_row(&mut window, "demo-program");
    shows_and_never_obeys(&window, &["program", "publisher", "version", "date", "uninstall", "quiet"]);
    open_row(&mut window, "demo-folder");
    shows_and_never_obeys(&window, &["folder", "gone"]);
    open_row(&mut window, "1 thing");
    shows_and_never_obeys(&window, &["error"]);
}

#[test]
fn the_largest_comes_first_those_without_a_size_last_and_what_failed_above_all() {
    let f = Fixture::new("programs-order");
    let programs = vec![program("Demo b", None), program("Demo small", Some(1)), program("demo A", None), program("Demo Large", Some(9 << 30))];
    let window = open(&f, Report { programs, errors: vec!["demonstration".into()], ..Default::default() });
    let top = |name: &str| window.widgets.iter().find(|w| w.role == Role::Button && w.text.starts_with(name)).expect("a row").rect.top();
    let order = [Lang::En.t(Msg::AppProgramsFailedOne), "Demo Large", "Demo small", "demo A", "Demo b"].map(top);
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    let total = Lang::En.fmt(Msg::AppProgramsTotal, &[("n", "4"), ("size", &fmt::bytes(Lang::En, (9 << 30) + 1))]);
    assert!(window.find(&total).is_some(), "{:#?}", window.widgets);
    assert!(window.find(&Lang::En.fmt(Msg::AppProgramsNoSizeGroup, &[("n", "2")])).is_some());
}
