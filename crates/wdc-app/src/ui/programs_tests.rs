//! Installed programs: real sentences with singular and plural, columns that line up and what a
//! row opens to.

use std::sync::Arc;

use eframe::egui::{self, accesskit::Role};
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
    let row = window.rows().into_iter().chain(window.widgets.iter().filter(|w| w.role == Role::Button).cloned()).find(|w| w.text.starts_with(name));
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
    for (unreadable, message) in [(0, Msg::AppProgramsFirstLook), (1, Msg::AppProgramsUnreadableOne), (2, Msg::AppProgramsUnreadableOne)] {
        let f = Fixture::new(&format!("programs-unchecked-{unreadable}"));
        let errors = (0..unreadable).map(|i| format!("demonstration key {i}")).collect();
        let report = Report { unreadable, errors, first_look: unreadable == 0, ..Default::default() };
        let mut window = open(&f, report);
        let sentence = Lang::En.fmt(message, &[("n", &unreadable.to_string())]);
        assert!(window.shows(&sentence), "{:#?}", window.widgets);
        assert!(!window.shows("(s)") && !window.shows("Run it"));
        if unreadable > 0 {
            open_row(&mut window, &unreadable.to_string());
            // The row's line says why; what it opens to does not say it again.
            let row = window.rows().into_iter().find(|w| w.text.ends_with(&sentence));
            assert!(row.is_some(), "{:#?}", window.widgets);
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
    shows_and_never_obeys(&window, &["program", "publisher", "gone"]);
    open_row(&mut window, "demo-program");
    shows_and_never_obeys(&window, &["program", "publisher", "version", "date", "uninstall", "quiet"]);
    open_row(&mut window, "demo-gone");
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
    // One list: those without a size say so, under no head of their own.
    for name in ["demo A", "Demo b"] {
        assert!(window.rows().iter().any(|r| r.text == format!("{name}, {}", Lang::En.t(Msg::AppProgramsNoSize))), "{:#?}", window.widgets);
    }
    assert!(!window.shows("No size reported"), "{:#?}", window.widgets);
}

#[test]
fn a_row_closes_on_a_second_press_and_another_takes_its_place() {
    let f = Fixture::new("programs-open");
    let programs = vec![program("Demo Editor", Some(3 << 30)), program("Demo Viewer", Some(4096))];
    let mut window = open(&f, Report { programs, ..Default::default() });
    let is_open = || match f.core.shared.lock().unwrap().programs.open.clone() {
        Some(crate::core::programs::Open::Program(_, _, key)) => Some(key),
        _ => None,
    };
    open_row(&mut window, "Demo Editor");
    assert_eq!(is_open().as_deref(), Some("Demo Editor"));
    open_row(&mut window, "Demo Viewer");
    assert_eq!(is_open().as_deref(), Some("Demo Viewer"), "another replaces it");
    open_row(&mut window, "Demo Viewer");
    assert_eq!(is_open(), None, "a second click closes");
    let at = window.widgets.iter().find(|w| w.role == Role::Button && w.text.starts_with("Demo Editor")).expect("a row").rect.center();
    window.tab_to(at);
    window.key(egui::Key::Enter);
    assert_eq!(is_open().as_deref(), Some("Demo Editor"));
    window.key(egui::Key::Enter);
    assert_eq!(is_open(), None, "a second Enter closes");
}

#[test]
fn a_new_report_with_as_many_programs_is_sorted_again() {
    let f = Fixture::new("programs-resorted");
    let report = |a: u64, b: u64| Report { programs: vec![program("Demo A", Some(a)), program("Demo B", Some(b))], ..Default::default() };
    let mut window = open(&f, report(2 << 30, 1 << 20));
    let first = |window: &Window| {
        let top = |name: &str| window.widgets.iter().find(|w| w.role == Role::Button && w.text.starts_with(name)).expect("a row").rect.top();
        if top("Demo A") < top("Demo B") { "Demo A" } else { "Demo B" }
    };
    assert_eq!(first(&window), "Demo A");
    f.core.shared.lock().unwrap().programs.report = Some(Arc::new(report(1 << 20, 2 << 30)));
    window.draw();
    assert_eq!(first(&window), "Demo B");
}

#[test]
fn the_error_row_says_read_or_saved_when_more_than_keys_failed() {
    for lang in [Lang::En, Lang::PtBr] {
        for (errors, unreadable, message) in [
            (1, 0, Msg::AppProgramsNotSavedOne),
            (3, 1, Msg::AppProgramsNotSaved),
            (1, 1, Msg::AppProgramsFailedOne),
            (2, 2, Msg::AppProgramsFailed),
        ] {
            let f = Fixture::new(&format!("programs-failed-{errors}-{unreadable}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let errors_said = (0..errors).map(|i| format!("demonstration {i}")).collect();
            let window = open(&f, Report { errors: errors_said, unreadable, ..Default::default() });
            let said = lang.fmt(message, &[("n", &errors.to_string())]);
            let row = window.widgets.iter().find(|w| w.role == Role::Button && (w.text == said || w.text.starts_with(&format!("{said}."))));
            assert!(row.is_some(), "{said}: {:#?}", window.widgets);
        }
    }
}

fn left(program: &str, publisher: Option<&str>, folder: &str, matched: Field) -> Leftover {
    Leftover {
        explain: String::new(),
        folder: folder.into(),
        program: program.into(),
        publisher: publisher.map(str::to_string),
        matched,
        class: Class::InstallLeftover,
        candidate: true,
        actionable: false,
        note: "demonstration".into(),
    }
}

#[test]
fn each_uninstalled_program_is_one_row_that_says_each_reason_and_the_warning_once() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("programs-leftover-rows-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        let leftovers = vec![
            left("Demo Player", Some("Demo Vendor"), r"C:\demo\a", Field::Name),
            left("Demo Player", Some("Demo Vendor"), r"C:\demo\b", Field::Name),
            left("Demo Player", Some("Demo Vendor"), r"C:\demo\c", Field::Publisher),
            left("Demo Player", None, r"C:\demo\d", Field::Name),
        ];
        let mut window = open(&f, Report { leftovers: leftovers.clone(), leftovers_checked: true, ..Default::default() });
        let three = lang.fmt(Msg::AppProgramsLeftoverMany, &[("n", "3")]);
        let one = lang.t(Msg::AppProgramsLeftoverOne);
        let said: Vec<String> = window.rows().into_iter().map(|w| w.text).collect();
        let unmeasured = lang.t(Msg::AppNotMeasured);
        assert_eq!(said, [format!("Demo Player, {unmeasured}. {three}"), format!("Demo Player, {unmeasured}. {one}")]);
        open_row(&mut window, "Demo Player");
        let open = f.core.shared.lock().unwrap().programs.open.clone();
        assert_eq!(open, Some(crate::core::programs::Open::Leftover("Demo Player".into(), Some("Demo Vendor".into()))));
        for folder in [r"C:\demo\a", r"C:\demo\b", r"C:\demo\c"] {
            assert!(window.find(folder).is_some(), "{folder}: {:#?}", window.widgets);
        }
        assert!(window.find(r"C:\demo\d").is_none());
        // Each reason once, over its folders.
        for k in [0, 2] {
            let why = leftovers[k].why(lang);
            assert_eq!(window.all(&why).len(), 1, "{why}: {:#?}", window.widgets);
            assert!(window.widget(&why).rect.bottom() <= window.widget(&leftovers[k].folder).rect.top() + 0.5);
        }
        assert_eq!(window.all(lang.t(Msg::AppProgramsCandidate)).len(), 1);
    }
}

#[test]
fn an_install_date_is_said_in_words_and_anything_else_as_it_came() {
    let months = [
        ("Jan", "jan."),
        ("Feb", "fev."),
        ("Mar", "mar."),
        ("Apr", "abr."),
        ("May", "mai."),
        ("Jun", "jun."),
        ("Jul", "jul."),
        ("Aug", "ago."),
        ("Sep", "set."),
        ("Oct", "out."),
        ("Nov", "nov."),
        ("Dec", "dez."),
    ];
    for (n, (en, pt)) in months.iter().enumerate() {
        let raw = format!("2030-{:02}-02", n + 1);
        assert_eq!(super::date(Lang::En, &raw), format!("{en} 2, 2030"));
        assert_eq!(super::date(Lang::PtBr, &raw), format!("2 de {pt} de 2030"));
        let first = format!("2030-{:02}-01", n + 1);
        assert_eq!(super::date(Lang::En, &first), format!("{en} 1, 2030"));
        assert_eq!(super::date(Lang::PtBr, &first), format!("1º de {pt} de 2030"));
    }
    assert_eq!(super::date(Lang::En, "2028-02-29"), "Feb 29, 2028");
    // Of the years that end a century, only every fourth is a leap year.
    assert_eq!(super::date(Lang::En, "2000-02-29"), "Feb 29, 2000");
    for raw in ["", "demo", "2030-02-29", "1900-02-29", "2030-13-01", "2030-00-10", "2030-01-00", "2030-04-31", "2030-1-2", "20300102", "2030-01-02 x", "+030-01-02"] {
        for lang in [Lang::En, Lang::PtBr] {
            assert_eq!(super::date(lang, raw), raw, "{raw:?}");
        }
    }
}

#[test]
fn an_open_program_says_its_facts_on_one_line_and_the_copy_sentence_once() {
    let f = Fixture::new("programs-facts");
    let demo = Program {
        version: Some("1.0".into()),
        install_date: Some("2030-01-02".into()),
        uninstall_command: Some("demo-uninstall".into()),
        quiet_uninstall_command: Some("demo-uninstall /S".into()),
        ..program("Demo Editor", Some(1))
    };
    let mut window = open(&f, Report { programs: vec![demo], ..Default::default() });
    open_row(&mut window, "Demo Editor");
    let facts = format!("1.0 · {} · {}", Lang::En.fmt(Msg::AppProgramsInstalled, &[("date", "Jan 2, 2030")]), Lang::En.t(Msg::AppProgramsThisUser));
    assert!(window.find(&facts).is_some(), "{:#?}", window.widgets);
    assert_eq!(window.all(Lang::En.t(Msg::AppProgramsCopy)).len(), 1);
}

#[test]
fn the_lead_on_reported_sizes_is_there_only_when_a_program_has_one() {
    for (n, size) in [None, Some(1 << 20)].into_iter().enumerate() {
        let f = Fixture::new(&format!("programs-lead-{n}"));
        let programs = vec![program("Demo Editor", size), program("Demo Viewer", None)];
        let window = open(&f, Report { programs, ..Default::default() });
        assert_eq!(window.find(Lang::En.t(Msg::AppProgramsIntro)).is_some(), size.is_some(), "{:#?}", window.widgets);
    }
}

#[test]
fn the_share_bars_grow_as_the_rows_come_in() {
    let f = Fixture::new("programs-grow");
    f.core.platform.replace(Some(crate::platform::Settings { animations: true, contrast: None, software: false }));
    let programs = vec![program("Demo Editor", Some(4 << 30)), program("Demo Viewer", Some(2 << 30))];
    f.core.shared.lock().unwrap().programs.report = Some(Arc::new(Report { programs, ..Default::default() }));
    f.core.set_view(View::Programs);
    let mut window = Window::new(&f, 1120.0, 720.0);
    // The bars' track and fill are the only rects this low and rounded.
    let widths = |window: &Window| -> Vec<f32> {
        let rects = window.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Rect(r) if (r.rect.height() - 6.0).abs() < 0.1 => Some(r.rect.width()),
            _ => None,
        });
        rects.collect()
    };
    // The second program is half the first: its fill ends at half the track.
    let half = |widths: &[f32]| widths.iter().any(|w| (w - 70.0).abs() < 0.5);
    window.frame(Vec::new());
    window.frame(Vec::new());
    let first = widths(&window);
    window.draw();
    let last = widths(&window);
    assert!(half(&last), "{last:?}");
    assert!(!first.is_empty() && !half(&first), "{first:?} {last:?}");
}

#[test]
fn a_name_cut_on_its_own_is_whole_in_what_the_row_opens_to() {
    let f = Fixture::new("programs-cut-name");
    let name = "Demo program with a name far longer than the column of a small window could ever hold in one single line";
    let demo = Program { publisher: Some("Demo Vendor".into()), ..program(name, Some(1)) };
    f.core.shared.lock().unwrap().programs.report = Some(Arc::new(Report { programs: vec![demo], ..Default::default() }));
    f.core.set_view(View::Programs);
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    let line = window.painted.iter().find(|p| p.text == "Demo Vendor").expect("the line");
    assert!(!line.elided && window.painted.iter().any(|p| p.text == name && p.elided), "{:#?}", window.painted);
    assert!(window.find(name).is_none());
    open_row(&mut window, name);
    assert!(window.find(name).is_some_and(|w| w.role == Role::Label), "{:#?}", window.widgets);
}
