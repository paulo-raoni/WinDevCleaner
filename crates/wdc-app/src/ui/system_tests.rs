//! System items: their groups, the rows the three screens share, and that nothing here acts.

use std::sync::{mpsc, Arc, PoisonError};
use std::time::Duration;

use eframe::egui::{self, accesskit::Role, Key, Shape};

use wdc_core::activity::{Status, What};
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::programs::{Field, Leftover, Program, Report, Scope, View as RegistryView};
use wdc_core::rules::Class;
use wdc_core::system::{Kind, Status as ItemStatus, SystemItem};

use super::rows::{self, Row};
use super::{groups, Merged, Why, KINDS};
use crate::core::View;
use crate::testing::{hostile, shows_and_never_obeys, Fixture, Widget, Window};
use crate::ui::kit::{fonts, Density, Icon};

const STATUSES: [ItemStatus; 5] =
    [ItemStatus::Measured, ItemStatus::Absent, ItemStatus::NeedsAdmin, ItemStatus::PartialNeedsAdmin, ItemStatus::Error];

fn item(kind: Kind, path: Option<&str>, bytes: Option<u64>, status: ItemStatus) -> SystemItem {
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

/// The group of the only kind: 0 can be freed, 1 Windows uses it, 2 an administrator sees,
/// 3 measured as nothing, which has no row.
fn only(items: &[SystemItem]) -> Option<(usize, Merged)> {
    let g = groups(items);
    let mut all: Vec<(usize, Merged)> = [g.free, g.needs, g.admin, g.nothing].into_iter().enumerate().flat_map(|(n, g)| g.into_iter().map(move |r| (n, r))).collect();
    assert!(all.len() <= 1, "{all:?}");
    all.pop()
}

#[test]
fn every_kind_and_status_has_its_group_and_figure() {
    for kind in KINDS {
        for status in STATUSES {
            for bytes in [None, Some(0), Some(7)] {
                let said = format!("{kind:?} {status:?} {bytes:?}");
                let listed = status != ItemStatus::Absent || kind == Kind::HibernationFile;
                let Some((group, row)) = only(&[item(kind, Some("demo"), bytes, status)]) else {
                    assert!(!listed, "{said}");
                    continue;
                };
                assert!(listed, "{said}");
                let figure = match status {
                    ItemStatus::Measured => bytes,
                    ItemStatus::PartialNeedsAdmin => bytes.filter(|b| *b > 0),
                    ItemStatus::Absent => Some(0),
                    ItemStatus::NeedsAdmin | ItemStatus::Error => None,
                };
                let admin = matches!(status, ItemStatus::NeedsAdmin | ItemStatus::PartialNeedsAdmin);
                assert_eq!(row.bytes, figure, "{said}");
                assert_eq!(row.none, figure.is_none().then_some(if admin { Why::Admin } else { Why::Unread }), "{said}");
                assert_eq!(row.more, (figure.is_some() && status == ItemStatus::PartialNeedsAdmin).then_some(Why::Admin), "{said}");
                let expected = if figure == Some(0) {
                    3
                } else if kind == Kind::SystemRestore || (figure.is_none() && admin) {
                    2
                } else if matches!(kind, Kind::PageFile | Kind::SwapFile | Kind::HibernationFile) {
                    1
                } else {
                    0
                };
                assert_eq!(group, expected, "{said}");
            }
        }
    }
}

#[test]
fn items_of_one_kind_are_one_row_and_the_total_never_counts_what_was_not_measured() {
    let reports = |second: ItemStatus| {
        only(&[
            item(Kind::ErrorReports, Some("a"), Some(5), ItemStatus::Measured),
            item(Kind::ErrorReports, Some("b"), Some(100), second),
        ])
        .expect("one row")
        .1
    };
    let row = reports(ItemStatus::Measured);
    assert_eq!((row.bytes, row.more, row.paths.len()), (Some(105), None, 2));
    for (status, why) in [(ItemStatus::NeedsAdmin, Why::Admin), (ItemStatus::Error, Why::Unread)] {
        let row = reports(status);
        assert_eq!((row.bytes, row.more), (Some(5), Some(why)), "{status:?}");
    }
    assert_eq!(reports(ItemStatus::PartialNeedsAdmin).bytes, Some(105));
    // Largest first, then those without a figure.
    let g = groups(&[
        item(Kind::RecycleBin, None, Some(1), ItemStatus::Measured),
        item(Kind::ErrorReports, None, None, ItemStatus::Error),
        item(Kind::CrashDumps, None, Some(9), ItemStatus::Measured),
        item(Kind::MemoryDumps, None, Some(0), ItemStatus::Measured),
    ]);
    let order: Vec<Kind> = g.free.iter().map(|r| r.kind).collect();
    assert_eq!(order, [Kind::CrashDumps, Kind::RecycleBin, Kind::ErrorReports]);
    assert_eq!(g.nothing.iter().map(|r| r.kind).collect::<Vec<_>>(), [Kind::MemoryDumps]);
    assert_eq!(super::sum(&g.free), 10);
}

fn demo_items() -> Vec<SystemItem> {
    vec![
        item(Kind::RecycleBin, None, Some(3 << 30), ItemStatus::Measured),
        item(Kind::PageFile, Some(r"C:\pagefile.sys"), Some(8 << 30), ItemStatus::Measured),
        item(Kind::SwapFile, Some(r"C:\swapfile.sys"), Some(256 << 20), ItemStatus::Measured),
        item(Kind::HibernationFile, Some(r"C:\hiberfil.sys"), Some(6 << 30), ItemStatus::Measured),
        item(Kind::ErrorReports, Some(r"C:\demo\WER"), Some(120 << 20), ItemStatus::PartialNeedsAdmin),
        item(Kind::CrashDumps, Some(r"C:\demo\CrashDumps"), None, ItemStatus::Error),
        item(Kind::MemoryDumps, Some(r"C:\demo\Minidump"), None, ItemStatus::NeedsAdmin),
        item(Kind::SystemRestore, None, None, ItemStatus::NeedsAdmin),
    ]
}

fn demo_report() -> Report {
    let program = |name: &str, size| Program {
        key_name: name.into(),
        scope: Scope::User,
        view: RegistryView::X64,
        name: name.into(),
        publisher: Some("Demo Vendor with a publisher name that is far longer than a narrow row can hold".into()),
        version: Some("1.0".into()),
        install_date: None,
        reported_size_bytes: size,
        install_location: None,
        uninstall_command: Some(r"C:\demo\uninstall.exe".into()),
        quiet_uninstall_command: None,
    };
    let left = Leftover {
        explain: String::new(),
        folder: r"C:\Users\demo\AppData\Roaming\Demo Player".into(),
        program: "Demo Player".into(),
        publisher: None,
        matched: Field::Name,
        class: Class::InstallLeftover,
        candidate: true,
        actionable: false,
        note: "demonstration".into(),
    };
    Report {
        programs: vec![
            program("Demo Editor", Some(3 << 30)),
            program("Demo program whose name is far longer than any narrow window could ever hold in one line", Some(5 << 20)),
            program("Demo Viewer", None),
        ],
        leftovers: vec![left],
        leftovers_checked: true,
        errors: vec!["demonstration".into()],
        ..Default::default()
    }
}

/// The three screens with something on each.
fn fill(f: &Fixture) {
    let mut s = f.core.shared.lock().unwrap();
    s.system.items = Some(Arc::new(demo_items()));
    s.programs.report = Some(Arc::new(demo_report()));
    drop(s);
    for n in 0..4 {
        let target = format!(r"C:\Users\demo\a-rather-long-folder-name-{n}\with-another-long-folder-name-inside-it");
        let id = f.core.log.push("Demo Agent", What::Call { tool: "tree".into(), target }, Status::Done);
        f.core.log.update(id, Status::Done, Some("demonstration".into()), None);
    }
}

/// The rows on screen, those scrolled out too, top to bottom.
fn rows_of(window: &Window) -> Vec<Widget> {
    window.rows()
}

/// The middle of each chevron painted: the kit's glyphs.
fn chevrons(window: &Window) -> Vec<f32> {
    let marks = [Icon::ChevronRight.glyph().to_string(), Icon::ChevronDown.glyph().to_string()];
    window.painted.iter().filter(|p| marks.contains(&p.text)).map(|p| p.ink.center().x).collect()
}

/// Tabs until the row whose name starts with `name` has the focus: it scrolls into view.
fn focus_row(window: &mut Window, name: &str) {
    for _ in 0..80 {
        window.key(Key::Tab);
        if on_row(window).is_some_and(|r| r.starts_with(name)) {
            return;
        }
    }
    panic!("the focus never reached {name}: {:#?}", rows_of(window));
}

/// The rows' one shape: one height, one left and one right edge, figures on one right edge, the
/// Agent's status at the text edge, chevrons on one, names on one left edge, and nothing painted
/// past a side.
fn aligned(window: &Window, said: &str) {
    let rows = rows_of(window);
    assert!(rows.len() >= 3, "{said}: {:#?}", window.widgets);
    let first = rows[0].rect;
    for r in &rows {
        assert!((r.rect.height() - first.height()).abs() < 0.5, "{said}: {r:?} {first:?}");
        assert!((r.rect.left() - first.left()).abs() < 0.5 && (r.rect.right() - first.right()).abs() < 0.5, "{said}: {r:?}");
    }
    let shape = rows::shape(Density::of(window.size.x, window.size.y));
    let (edge, text_edge) = (first.right() - shape.figure_inset(), first.left() + shape.text_x());
    // Every label inside a row is its figure, a group's ends on the same edge, or the status of a
    // call, which stands at the text edge.
    let status = [Msg::AppStatusDone, Msg::AppStatusRunning].map(|m| [Lang::En.t(m), Lang::PtBr.t(m)]).concat();
    for w in window.widgets.iter().filter(|w| w.role == Role::Label && rows.iter().any(|r| r.rect.expand(1.0).contains_rect(w.rect))) {
        if status.contains(&w.text.as_str()) {
            assert!((w.rect.left() - text_edge).abs() < 0.5, "{said}: {w:?} {text_edge}");
        } else {
            assert!((w.rect.right() - edge).abs() < 0.5, "{said}: {w:?} {edge}");
        }
    }
    let marks = chevrons(window);
    // In the smallest window the finding alone may fill the first view.
    assert!((!marks.is_empty() || window.size.y < 250.0) && marks.iter().all(|x| (x - marks[0]).abs() < 0.5), "{said}: {marks:?}");
    // Names and lines: the texts of the left half of a row, its icon's glyph apart.
    let navigation = window.widgets.iter().filter(|w| w.role == Role::Tab).map(|w| w.rect.top()).fold(f32::MAX, f32::min);
    let names: Vec<f32> = window
        .painted
        .iter()
        .filter(|p| p.ink.is_positive() && p.clip.intersects(p.ink) && p.text.chars().count() > 1 && p.ink.bottom() < navigation)
        .filter(|p| rows.iter().any(|r| r.rect.expand(1.0).contains_rect(p.ink) && p.ink.left() < r.rect.center().x))
        .map(|p| p.ink.left())
        .collect();
    assert!(!names.is_empty() || window.size.y < 250.0, "{said}: no name is drawn");
    assert!(names.iter().all(|x| (x - names[0]).abs() < 2.5), "{said}: {names:?}");
    for p in window.painted.iter().filter(|p| p.ink.is_positive() && p.clip.intersects(p.ink)) {
        assert!(p.ink.left() >= -1.0 && p.ink.right() <= window.size.x + 1.0, "{said}: past a side: {p:?}");
        assert!(p.ink.left() >= p.clip.left() - 1.0 && p.ink.right() <= p.clip.right() + 1.0, "{said}: cut: {p:?}");
    }
}

#[test]
fn rows_have_one_shape_on_the_three_screens_in_every_size_open_or_not() {
    one_shape(true, &[View::System, View::Programs, View::Agent]);
}

/// Its sister: with no agent connected, what tells how to connect one stands above the list.
#[test]
fn the_agents_rows_have_their_shape_under_the_way_to_connect() {
    one_shape(false, &[View::Agent]);
}

fn one_shape(refused: bool, views: &[View]) {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (427.0, 267.0), (320.0, 200.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("rows-shape-{refused}-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            fill(&f);
            // Refused, the Agent screen has nothing above its list.
            if refused {
                f.core.control.disconnect();
            }
            let mut window = Window::new(&f, width, height);
            for &view in views {
                f.core.set_view(view);
                let said = format!("{width} {lang:?} {view:?}");
                window.draw();
                if !refused {
                    assert!(window.find(lang.t(Msg::ConnectTitle)).is_some(), "{said}: the premise");
                    // Down to the rows: the first of them to the top of the view, so that none is
                    // left behind the strip.
                    let strip = window.widget(lang.t(Msg::SettingsTitle)).rect.bottom();
                    let by = rows_of(&window)[0].rect.top() - strip - 8.0;
                    window.frame(vec![
                        egui::Event::PointerMoved(egui::pos2(width / 2.0, height / 2.0)),
                        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -by), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Default::default() },
                    ]);
                    for _ in 0..30 {
                        window.frame(Vec::new());
                    }
                }
                aligned(&window, &said);
                let before = rows_of(&window);
                // Open the first row by the keyboard: it may be below the fold.
                let cut: Vec<String> = window.painted.iter().filter(|p| p.elided).map(|p| p.text.clone()).collect();
                let short = window.declared.clone();
                focus_row(&mut window, &before[0].text);
                window.key(Key::Enter);
                window.draw();
                aligned(&window, &format!("{said} open"));
                let after = rows_of(&window);
                assert_eq!(before.len(), after.len(), "{said}");
                assert!((before[0].rect.height() - after[0].rect.height()).abs() < 0.5, "{said}");
                assert!((before[0].rect.left() - after[0].rect.left()).abs() < 0.5, "{said}");
                assert!((before[0].rect.right() - after[0].rect.right()).abs() < 0.5, "{said}: the column moved");
                // What the open row cut is whole in what it opens to. A short form stands for the
                // whole it was declared for.
                for text in cut.iter().filter(|t| before[0].text.contains(t.as_str()) || short.iter().any(|(s, w)| s == *t && before[0].text.contains(w.as_str()))) {
                    // The agent's row names a path by its end; what it opens to says all of it.
                    let text = text.trim_start_matches("Look at ").trim_start_matches("Olhar ");
                    let whole = window.widgets.iter().any(|w| w.role == Role::Label && w.text.contains(text));
                    assert!(whole, "{said}: {text:?} is not whole in {:#?}", window.widgets);
                }
                window.key(Key::Enter);
                let s = f.core.shared.lock().unwrap();
                assert!(s.system.open.is_none() && s.programs.open.is_none() && s.agent.open.is_none(), "{said}: still open");
            }
        }
    }
}

#[test]
fn a_cut_name_is_whole_in_what_the_row_opens_to() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("rows-cut-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        fill(&f);
        f.core.set_view(View::Programs);
        let mut window = Window::new(&f, 320.0, 200.0);
        window.draw();
        let report = demo_report();
        let (name, publisher) = (report.programs[1].name.clone(), report.programs[1].publisher.clone().unwrap());
        focus_row(&mut window, &name);
        window.key(Key::Enter);
        assert!(window.find(&name).is_some() && window.find(&publisher).is_some(), "{:#?}", window.widgets);
    }
}

fn open_system(f: &Fixture, height: f32) -> Window {
    fill(f);
    f.core.set_view(View::System);
    let mut window = Window::new(f, 1120.0, height);
    window.draw();
    window
}

fn row_named(window: &Window, name: &str) -> Widget {
    window.widgets.iter().find(|w| w.role == Role::Button && w.text.starts_with(&format!("{name}, "))).unwrap_or_else(|| panic!("no row {name}")).clone()
}

#[test]
fn a_click_and_the_keyboard_open_close_and_replace_a_row() {
    let f = Fixture::new("system-open");
    let mut window = open_system(&f, 1400.0);
    let t = |m| Lang::En.t(m);
    let bin = t(Msg::AppHowRecycleBin2);
    let page = t(Msg::AppHowVirtualMemory);
    let click = |window: &mut Window, name: Msg| {
        let at = row_named(window, t(name)).rect.center();
        window.click_at(at);
        window.draw();
    };
    assert!(!window.shows(bin) && !window.shows(page));
    click(&mut window, Msg::AppItemRecycleBin);
    assert!(window.shows(bin), "{:#?}", window.widgets);
    click(&mut window, Msg::AppItemVirtualMemory);
    assert!(window.shows(page) && !window.shows(bin), "another replaces it");
    click(&mut window, Msg::AppItemVirtualMemory);
    assert!(!window.shows(page), "again closes it");
    for key in [Key::Enter, Key::Space] {
        let at = row_named(&window, t(Msg::AppItemRecycleBin)).rect.center();
        window.tab_to(at);
        window.key(key);
        assert!(window.shows(bin), "{key:?} opens");
        window.key(key);
        assert!(!window.shows(bin), "{key:?} closes");
    }
}

#[test]
fn a_row_says_whether_it_is_open() {
    for open in [false, true] {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions());
        ctx.enable_accesskit();
        let mut expanded = None;
        for _ in 0..2 {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let row = Row {
                    icon: Icon::Disk,
                    colour: egui::Color32::WHITE,
                    name: "Demo",
                    said: "Demo",
                    line: "Line",
                    status: None,
                    figure: None,
                    share: None,
                    open,
                };
                rows::row(ui, &mut rows::List::default(), egui::Id::unique("demo"), Density::Regular, row);
            });
            let update = out.platform_output.accesskit_update.as_ref().expect("accesskit is on");
            let node = update.nodes.iter().find(|(_, n)| n.label() == Some("Demo. Line")).expect("the row");
            assert_eq!(node.1.role(), Role::Button);
            expanded = node.1.is_expanded();
            out.drop_without_applying_deltas();
        }
        assert_eq!(expanded, Some(open));
    }
}

#[test]
fn a_command_is_a_text_to_select_and_no_click_does_anything_but_open_a_row() {
    let f = Fixture::new("system-inert");
    fill(&f);
    let opens = [
        (View::System, Lang::En.t(Msg::AppItemHibernation), vec!["powercfg /h /type reduced", "powercfg /h off", "powercfg /h on"]),
        (View::System, Lang::En.t(Msg::AppItemRestorePoints), vec!["vssadmin list shadowstorage"]),
        (View::Programs, "Demo Editor", vec![r"C:\demo\uninstall.exe"]),
    ];
    let mut window = Window::new(&f, 1120.0, 1600.0);
    for (view, name, commands) in opens {
        f.core.set_view(view);
        window.draw();
        let at = row_named(&window, name).rect.center();
        window.click_at(at);
        window.draw();
        let state = || {
            let s = f.core.shared.lock().unwrap();
            let items = s.system.items.as_ref().map(Arc::as_ptr);
            let report = s.programs.report.as_ref().map(Arc::as_ptr);
            (s.view, items, report, s.system.open, s.programs.open.clone(), s.system.reading, s.programs.reading)
        };
        let before = (state(), f.core.log.entries().len());
        for command in commands {
            let found = window.widget(command);
            assert_eq!(found.role, Role::Label, "{command}");
            window.click_at(found.rect.center());
            window.draw();
        }
        // Every text of what is open.
        let texts: Vec<Widget> = window.widgets.iter().filter(|w| w.role == Role::Label).cloned().collect();
        for text in texts {
            let inside_a_row = rows_of(&window).iter().any(|r| r.rect.contains(text.rect.center()));
            if !inside_a_row && text.rect.left() > 40.0 && text.rect.top() > 200.0 {
                window.click_at(text.rect.center());
                window.draw();
            }
        }
        assert_eq!((state(), f.core.log.entries().len()), before, "{name}");
    }
}

#[test]
fn a_partial_figure_is_marked_read_as_at_least_and_explained() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("system-partial-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        let mut window = open_system(&f, 1400.0);
        let size = fmt::bytes(lang, 120 << 20);
        let at_least = lang.fmt(Msg::AppAtLeast, &[("size", &size)]);
        assert!(window.find(&at_least).is_some(), "{:#?}", window.widgets);
        assert!(window.painted.iter().any(|p| p.text == format!("{size} +")));
        // A group's figure ends where the rows' figures do.
        let group = window.widget(&fmt::bytes(lang, (8u64 << 30) + (256 << 20) + (6 << 30)));
        assert!((group.rect.right() - window.widget(&at_least).rect.right()).abs() < 0.5, "{group:?}");
        // The title counts what was measured, and only that, and says that there is more.
        let free = lang.fmt(Msg::AppAtLeast, &[("size", &fmt::bytes(lang, (3u64 << 30) + (120 << 20)))]);
        assert!(window.find(&lang.fmt(Msg::AppSystemCanFreeTitle, &[("size", &free)])).is_some());
        let row = row_named(&window, lang.t(Msg::AppItemErrorReports));
        window.click_at(row.rect.center());
        window.draw();
        assert!(window.shows(lang.t(Msg::AppMoreAdmin)));
    }
}

#[test]
fn nothing_is_drawn_at_rest_with_a_row_open_or_while_reading() {
    let f = Fixture::new("rows-rest");
    fill(&f);
    for reading in [false, true] {
        {
            let mut s = f.core.shared.lock().unwrap();
            s.system.open = Some(Kind::HibernationFile);
            s.programs.open = Some(crate::core::programs::Open::Errors);
            s.agent.open = Some(1);
            s.system.reading = reading;
            s.programs.reading = reading;
        }
        for view in [View::System, View::Programs, View::Agent] {
            f.core.set_view(view);
            let mut window = Window::new(&f, 1120.0, 720.0);
            window.draw();
            assert_eq!(window.frames_until_still(), 1, "{view:?} {reading}");
            if reading && view != View::Agent {
                assert!(window.widget(Lang::En.t(Msg::AppReading)).disabled, "{view:?}");
            }
        }
    }
}

#[test]
fn one_read_at_a_time_and_it_ends_however_it_ends() {
    let f = Fixture::new("system-reading");
    let reading = || {
        let s = f.core.shared.lock().unwrap_or_else(PoisonError::into_inner);
        (s.system.reading, s.programs.reading)
    };
    let (release, held) = mpsc::channel::<()>();
    let first = f.core.read_system_items(move || {
        held.recv().unwrap();
        Vec::new()
    });
    assert!(reading().0);
    assert!(f.core.read_system_items(Vec::new).is_none(), "a second start does nothing");
    release.send(()).unwrap();
    first.expect("started").join().unwrap();
    assert!(!reading().0);

    let (release, held) = mpsc::channel::<()>();
    let first = f.core.read_programs(move || {
        held.recv().unwrap();
        Report::default()
    });
    assert!(reading().1);
    assert!(f.core.read_programs(Report::default).is_none(), "a second start does nothing");
    release.send(()).unwrap();
    first.expect("started").join().unwrap();
    assert!(!reading().1);

    let panicked = f.core.read_system_items(|| panic!("demonstration: the read fails")).expect("started");
    assert!(panicked.join().is_err());
    let panicked = f.core.read_programs(|| panic!("demonstration: the read fails")).expect("started");
    assert!(panicked.join().is_err());
    assert_eq!(reading(), (false, false));
    // Also with the lock poisoned by the read itself.
    let core = f.core.clone();
    let poisons = f.core.read_system_items(move || {
        let _held = core.shared.lock().unwrap();
        panic!("demonstration: the read fails with the lock held")
    });
    assert!(poisons.expect("started").join().is_err());
    assert_eq!(reading(), (false, false));
}

#[test]
fn a_hostile_path_is_shown_and_never_obeyed_closed_and_open() {
    let f = Fixture::new("system-hostile");
    let list = vec![item(Kind::CrashDumps, Some(&hostile("path")), Some(1), ItemStatus::Measured)];
    f.core.shared.lock().unwrap().system.items = Some(Arc::new(list));
    f.core.set_view(View::System);
    let mut window = Window::new(&f, 1120.0, 900.0);
    window.draw();
    shows_and_never_obeys(&window, &[]);
    let row = row_named(&window, Lang::En.t(Msg::AppItemCrashDumps));
    window.click_at(row.rect.center());
    window.draw();
    shows_and_never_obeys(&window, &["path"]);
}

#[test]
fn a_row_reached_by_the_keyboard_comes_into_view() {
    let f = Fixture::new("system-focus");
    fill(&f);
    f.core.set_view(View::System);
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let mut window = Window::new(&f, width, height);
        window.draw();
        let last = rows_of(&window).pop().expect("rows");
        assert!(last.rect.bottom() > height - 60.0, "the last row starts out of sight: {last:?}");
        let mut seen = false;
        for _ in 0..40 {
            window.key(Key::Tab);
            let at = window.focused().map(|id| window.rect_of(id));
            let rows = rows_of(&window);
            if let Some(at) = at.filter(|a| rows.last().is_some_and(|l| (l.rect.center() - a.center()).length() < 2.0)) {
                seen = at.bottom() <= height - 50.0;
                break;
            }
        }
        assert!(seen, "{width}: the last row is not in view");
    }
}

/// The system screen of these items, with the row of `open` open.
fn shown_items(f: &Fixture, lang: Lang, items: Vec<SystemItem>, open: Option<Kind>) -> Window {
    *f.core.lang.lock().unwrap() = lang;
    {
        let mut s = f.core.shared.lock().unwrap();
        s.system.items = Some(Arc::new(items));
        s.system.open = open;
    }
    f.core.set_view(View::System);
    let mut window = Window::new(f, 1120.0, 1400.0);
    window.draw();
    window
}

#[test]
fn the_bar_says_what_can_be_freed_then_what_windows_needs_and_spans_the_column() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("system-bar-{}", lang.tag()));
        let items = vec![
            item(Kind::RecycleBin, None, Some(3 << 30), ItemStatus::Measured),
            item(Kind::PageFile, None, Some(8 << 30), ItemStatus::Measured),
        ];
        let window = shown_items(&f, lang, items, None);
        let (free, needs) = (fmt::bytes(lang, 3 << 30), fmt::bytes(lang, 8 << 30));
        let said = match lang {
            Lang::En => format!("You can free {free}. Windows uses {needs}."),
            Lang::PtBr => format!("Dá para liberar {free}. O Windows usa {needs}."),
        };
        let bar = window.widget(&said);
        let title = window.widget(&lang.fmt(Msg::AppSystemCanFreeTitle, &[("size", &free)]));
        let again = window.widget(lang.t(Msg::AppReadAgain));
        // What is painted, not only the room taken.
        let parts: Vec<egui::Rect> = window
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if (r.rect.height() - bar.rect.height()).abs() < 0.5 && (r.rect.top() - bar.rect.top()).abs() < 0.5 => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(parts.len(), 2, "{parts:?}");
        let (left, right) = (parts[0].left(), parts[1].right());
        assert!((left - title.rect.left()).abs() < 0.5, "{parts:?} {title:?}");
        assert!((right - again.rect.right()).abs() < 0.5, "{parts:?} {again:?}");
    }
}

#[test]
fn a_kind_measured_as_nothing_has_no_row_and_is_named_under_the_list() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("system-nothing-{}", lang.tag()));
        let off = item(Kind::HibernationFile, Some(r"C:\hiberfil.sys"), Some(0), ItemStatus::Absent);
        let items = vec![
            item(Kind::RecycleBin, None, Some(0), ItemStatus::Measured),
            item(Kind::CrashDumps, Some(r"C:\demo"), Some(0), ItemStatus::Measured),
            item(Kind::ErrorReports, Some(r"C:\demo\a"), Some(5 << 20), ItemStatus::Measured),
            off,
        ];
        let window = shown_items(&f, lang, items, Some(Kind::RecycleBin));
        let names = format!("{}, {}", lang.t(Msg::AppItemRecycleBin), lang.t(Msg::AppItemCrashDumps));
        let line = format!("{} {}", lang.fmt(Msg::AppSystemEmpty, &[("names", &names)]), lang.t(Msg::AppSystemHibernationOff));
        let said = window.widget(&line);
        assert_eq!(rows_of(&window).len(), 1, "{:#?}", window.widgets);
        assert!(said.rect.top() >= rows_of(&window)[0].rect.bottom(), "under the list");
        for step in [Msg::AppHowRecycleBin1, Msg::AppHowRecycleBin2, Msg::AppHowRecycleBin3] {
            assert!(!window.shows(lang.t(step)), "{:#?}", window.widgets);
        }
    }
}

#[test]
fn a_kind_with_an_unmeasured_part_is_never_said_to_be_empty() {
    let f = Fixture::new("system-nothing-part");
    let items = vec![
        item(Kind::ErrorReports, Some(r"C:\demo\a"), Some(0), ItemStatus::Measured),
        item(Kind::ErrorReports, Some(r"C:\demo\b"), None, ItemStatus::NeedsAdmin),
    ];
    let window = shown_items(&f, Lang::En, items, Some(Kind::ErrorReports));
    assert!(window.shows(Lang::En.t(Msg::AppHowReports1)), "{:#?}", window.widgets);
    assert!(!window.shows("Empty:"), "{:#?}", window.widgets);
}

#[test]
fn the_title_says_at_least_nothing_or_nothing_measured_as_the_freeable_kinds_allow() {
    let measured = |kind, bytes| item(kind, None, bytes, ItemStatus::Measured);
    let refused = |kind| item(kind, None, None, ItemStatus::NeedsAdmin);
    let cases = |lang: Lang| {
        let size = fmt::bytes(lang, 1 << 30);
        let at_least = lang.fmt(Msg::AppAtLeast, &[("size", &size)]);
        let can = |s: &str| lang.fmt(Msg::AppSystemCanFreeTitle, &[("size", s)]);
        [
            // Restore points do not count.
            (vec![measured(Kind::RecycleBin, Some(1 << 30)), refused(Kind::SystemRestore)], can(&size), true),
            // A refused kind of a freeable sort stands in the administrator's group and counts.
            (vec![measured(Kind::RecycleBin, Some(1 << 30)), refused(Kind::MemoryDumps)], can(&at_least), true),
            (vec![measured(Kind::RecycleBin, Some(0))], lang.t(Msg::AppSystemNothingAtAll).to_string(), false),
            (vec![refused(Kind::LiveKernelReports)], lang.t(Msg::AppSystemNothingTitle).to_string(), true),
            // One part measured, of the only freeable item.
            (vec![item(Kind::ErrorReports, None, Some(1 << 30), ItemStatus::PartialNeedsAdmin)], can(&at_least), true),
        ]
    };
    for lang in [Lang::En, Lang::PtBr] {
        for (n, (items, title, lead)) in cases(lang).into_iter().enumerate() {
            let f = Fixture::new(&format!("system-title-{n}-{}", lang.tag()));
            let window = shown_items(&f, lang, items, None);
            assert_eq!(window.headings(), std::slice::from_ref(&title), "{n}");
            assert_eq!(window.find(lang.t(Msg::AppSystemLead)).is_some(), lead, "{n}: {:#?}", window.widgets);
        }
    }
}

#[test]
fn the_paging_and_the_swap_file_are_one_row_of_the_paging_files_kind() {
    let swap = || item(Kind::SwapFile, Some(r"D:\swapfile.sys"), Some(256 << 20), ItemStatus::Measured);
    let page = |status| item(Kind::PageFile, Some(r"C:\pagefile.sys"), Some(8 << 30), status);
    let (group, row) = only(&[page(ItemStatus::Measured), swap()]).expect("one row");
    assert_eq!((group, row.kind, row.bytes, row.more), (1, Kind::PageFile, Some((8 << 30) + (256 << 20)), None));
    let (_, row) = only(&[page(ItemStatus::Error), swap()]).expect("one row");
    assert_eq!((row.bytes, row.more), (Some(256 << 20), Some(Why::Unread)));
    assert_eq!(only(&[swap()]).expect("one row").1.kind, Kind::PageFile);
    let (group, row) = only(&[item(Kind::SwapFile, None, None, ItemStatus::NeedsAdmin)]).expect("one row");
    assert_eq!((group, row.none), (2, Some(Why::Admin)));

    let f = Fixture::new("system-virtual");
    let window = shown_items(&f, Lang::En, vec![page(ItemStatus::Measured), swap()], Some(Kind::PageFile));
    assert_eq!(rows_of(&window).len(), 1);
    assert!(window.shows(Lang::En.t(Msg::AppHowVirtualMemory)));
    for (path, bytes) in [(r"C:\pagefile.sys", 8u64 << 30), (r"D:\swapfile.sys", 256 << 20)] {
        let at = window.widget(path).rect;
        let size = window.widget(&fmt::bytes(Lang::En, bytes)).rect;
        assert!((size.top() - at.top()).abs() < 4.0 && size.left() >= at.right(), "{path}: {size:?} {at:?}");
    }
}

#[test]
fn each_path_of_a_merged_row_says_its_own_size() {
    let f = Fixture::new("system-merged");
    let items = vec![
        item(Kind::ErrorReports, Some(r"C:\demo\a"), Some(5 << 20), ItemStatus::Measured),
        item(Kind::ErrorReports, Some(r"C:\demo\b"), None, ItemStatus::NeedsAdmin),
        item(Kind::ErrorReports, Some(r"C:\demo\c"), Some(100 << 20), ItemStatus::PartialNeedsAdmin),
    ];
    let window = shown_items(&f, Lang::En, items, Some(Kind::ErrorReports));
    let at_least = Lang::En.fmt(Msg::AppAtLeast, &[("size", &fmt::bytes(Lang::En, 100 << 20))]);
    let sizes = [fmt::bytes(Lang::En, 5 << 20), Lang::En.t(Msg::AppNotMeasured).to_string(), at_least];
    let mut above = 0.0;
    for (path, size) in [r"C:\demo\a", r"C:\demo\b", r"C:\demo\c"].into_iter().zip(sizes) {
        let at = window.widget(path).rect;
        let own = window.all(&size).into_iter().find(|w| (w.rect.top() - at.top()).abs() < 4.0);
        let own = own.unwrap_or_else(|| panic!("no {size} beside {path}: {:#?}", window.widgets));
        assert!(at.top() > above && own.rect.left() >= at.right(), "{path}: {own:?}");
        above = at.bottom();
    }
}

#[test]
fn a_groups_figure_ends_where_the_rows_figures_do_at_every_size() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (427.0, 267.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("system-group-figure-{width}"));
        fill(&f);
        f.core.set_view(View::System);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let edge = rows_of(&window)[0].rect.right() - rows::shape(Density::of(width, height)).figure_inset();
        let needs = fmt::bytes(Lang::En, (8u64 << 30) + (256 << 20) + (6 << 30));
        let figure = window.widget(&needs);
        assert!((figure.rect.right() - edge).abs() < 0.5, "{width}: {figure:?} {edge}");
        // The group that can be freed says its total in the title alone.
        let free = Lang::En.fmt(Msg::AppAtLeast, &[("size", &fmt::bytes(Lang::En, (3u64 << 30) + (120 << 20)))]);
        assert!(window.find(&free).is_none(), "{width}: {:#?}", window.widgets);
    }
}

#[test]
fn what_a_row_opens_to_comes_into_view_and_the_row_stays_on_it() {
    // At 640x400 the details fit under the row; in the smaller window the row goes to the top.
    for (width, height, kind, name, last, fits) in [
        (640.0, 400.0, Kind::ErrorReports, Msg::AppItemErrorReports, r"C:\demo\WER", true),
        (427.0, 267.0, Kind::HibernationFile, Msg::AppItemHibernation, r"C:\hiberfil.sys", false),
    ] {
        let f = Fixture::new(&format!("system-reveal-{width}"));
        fill(&f);
        f.core.set_view(View::System);
        let mut window = Window::new(&f, width, height);
        window.draw();
        focus_row(&mut window, Lang::En.t(name));
        // The clip of the list, from a text of the row that has the focus.
        let title = window.painted.iter().find(|p| p.text == Lang::En.t(name)).expect("the row is drawn");
        let view = title.clip;
        let before = row_named(&window, Lang::En.t(name));
        window.key(Key::Enter);
        assert_eq!(f.core.shared.lock().unwrap().system.open, Some(kind));
        let row = row_named(&window, Lang::En.t(name));
        let end = window.widget(last).rect.bottom();
        assert!(row.rect.top() >= view.top() - 4.0 && row.rect.bottom() <= view.bottom() + 4.0, "{width}: {row:?} {view:?}");
        if fits {
            assert!(end <= view.bottom(), "{width}: the details end at {end}, out of {view:?}");
            assert!(row.rect.top() < before.rect.top(), "{width}: nothing had to move: {before:?}");
        } else {
            assert!(end > view.bottom() && (row.rect.top() - view.top()).abs() < 8.0, "{width}: {row:?} {view:?} {end}");
        }
        // Once: what the person scrolls away stays away.
        wheel(&mut window, row.rect.center(), 2000.0);
        let away = row_named(&window, Lang::En.t(name)).rect.top();
        assert!(away > row.rect.top() + 8.0, "{width}: the wheel does not move the list: {away} {row:?}");
        window.draw();
        window.draw();
        let stays = row_named(&window, Lang::En.t(name)).rect.top();
        assert!((stays - away).abs() < 0.5, "{width}: {away} {stays}");
    }
}

/// Turns the wheel with the pointer at `at` and lets the list come to rest.
fn wheel(window: &mut Window, at: egui::Pos2, delta: f32) {
    let turn = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, delta),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    };
    window.frame(vec![egui::Event::PointerMoved(at), turn]);
    for _ in 0..30 {
        window.frame(Vec::new());
    }
}

#[test]
fn the_wheel_beside_the_column_moves_the_list_as_over_it_and_never_from_the_navigation() {
    for (width, height, beside) in [(1120.0, 720.0, 1060.0), (1920.0, 1080.0, 1700.0)] {
        let f = Fixture::new(&format!("rows-wheel-{width}"));
        fill(&f);
        // More than a screen on each.
        let paths = (0..40).map(|n| item(Kind::ErrorReports, Some(&format!(r"C:\demo\{n}")), Some(1), ItemStatus::Measured));
        let mut report = demo_report();
        report.programs = vec![report.programs[0].clone(); 40];
        {
            let mut s = f.core.shared.lock().unwrap();
            s.system.items = Some(Arc::new(demo_items().into_iter().chain(paths).collect()));
            s.system.open = Some(Kind::ErrorReports);
            s.programs.report = Some(Arc::new(report));
        }
        for n in 0..40 {
            f.core.log.push("Demo Agent", What::Call { tool: "tree".into(), target: format!(r"C:\demo\{n}") }, Status::Done);
        }
        let mut window = Window::new(&f, width, height);
        for view in [View::System, View::Programs, View::Agent] {
            f.core.set_view(view);
            window.draw();
            // The first row of the list, wherever it went.
            let top = |window: &Window| rows_of(window)[0].rect.top();
            let row = rows_of(&window)[0].rect.center();
            let navigation = window.widgets.iter().find(|w| w.role == Role::Tab).expect("the navigation").rect.center();
            // How far a turn at `at` moves the list, from its top.
            let mut moved = |at: egui::Pos2| {
                wheel(&mut window, row, 100_000.0);
                let before = top(&window);
                wheel(&mut window, at, -100.0);
                let once = before - top(&window);
                window.draw();
                assert!((before - top(&window) - once).abs() < 0.5, "{width} {view:?}: still moving");
                once
            };
            let over = moved(row);
            assert!(over > 50.0, "{width} {view:?}: over a row {over}");
            let right = moved(egui::pos2(beside, row.y));
            assert!((right - over).abs() < 0.5, "{width} {view:?}: beside {right}, over a row {over}");
            for (said, at) in [("the navigation", navigation), ("the strip", egui::pos2(beside, 8.0))] {
                let other = moved(at);
                assert!(other == 0.0, "{width} {view:?}: from {said} {other}");
            }
        }
    }
}

/// More rows than any of the screens holds, on each of the three.
fn many(f: &Fixture) {
    let mut s = f.core.shared.lock().unwrap();
    s.system.items = Some(Arc::new(demo_items()));
    let mut report = demo_report();
    report.programs = (0..14).map(|n| Program { key_name: format!("demo-{n}"), name: format!("Demo program {n:02}"), ..report.programs[0].clone() }).collect();
    s.programs.report = Some(Arc::new(report));
    drop(s);
    for n in 0..14 {
        let id = f.core.log.push("Demo Agent", What::Call { tool: "tree".into(), target: format!(r"C:\demo\folder-{n:02}") }, Status::Done);
        f.core.log.update(id, Status::Done, None, None);
    }
}

/// Which row has the focus, by its name.
fn on_row(window: &mut Window) -> Option<String> {
    // A list scrolling to the focused row takes some frames to stand still.
    for _ in 0..12 {
        window.frame(Vec::new());
    }
    let at = window.focused().map(|id| window.rect_of(id))?;
    rows_of(window).into_iter().find(|r| (r.rect.center() - at.center()).length() < 2.0).map(|r| r.text)
}

#[test]
fn tab_and_shift_tab_walk_every_row_at_every_size() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("rows-walk-{width}"));
        many(&f);
        let mut window = Window::new(&f, width, height);
        for view in [View::System, View::Programs, View::Agent] {
            f.core.set_view(view);
            window.draw();
            let all: Vec<String> = rows_of(&window).into_iter().map(|r| r.text).collect();
            assert!(all.len() > 4, "{width} {view:?}");
            for shift in [false, true] {
                // The way back starts on the row the way down ended on.
                let mut walked: Vec<String> = on_row(&mut window).into_iter().collect();
                for _ in 0..all.len() + 30 {
                    let modifiers = egui::Modifiers { shift, ..Default::default() };
                    for pressed in [true, false] {
                        window.frame(vec![egui::Event::Key { key: Key::Tab, physical_key: None, pressed, repeat: false, modifiers }]);
                    }
                    window.draw();
                    if let Some(row) = on_row(&mut window).filter(|r| walked.last() != Some(r)) {
                        walked.push(row);
                    }
                    if walked.len() == all.len() {
                        break;
                    }
                }
                let mut wanted = all.clone();
                if shift {
                    wanted.reverse();
                }
                assert_eq!(walked, wanted, "{width} {view:?} shift {shift}");
            }
        }
    }
}

#[test]
fn a_held_key_toggles_a_row_once_and_a_row_out_of_sight_takes_none() {
    let f = Fixture::new("rows-held");
    many(&f);
    f.core.set_view(View::Programs);
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    let open = || f.core.shared.lock().unwrap().programs.open.clone();
    let key = |window: &mut Window, key, pressed| {
        window.frame(vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }]);
    };
    let name = "Demo program 00";
    focus_row(&mut window, name);
    for pressed in [Key::Enter, Key::Space] {
        let before = open();
        key(&mut window, pressed, true);
        let toggled = open();
        assert_ne!(toggled, before, "{pressed:?}");
        for _ in 0..3 {
            key(&mut window, pressed, true);
            assert_eq!(open(), toggled, "{pressed:?}: held, it toggles once");
        }
        key(&mut window, pressed, false);
    }
    // Scrolled away with the focus on it.
    f.core.shared.lock().unwrap().programs.open = None;
    window.draw();
    assert_eq!(on_row(&mut window).map(|r| r.starts_with(name)), Some(true), "it keeps the focus");
    wheel(&mut window, egui::pos2(320.0, 200.0), -10_000.0);
    assert_eq!(on_row(&mut window).map(|r| r.starts_with(name)), Some(true), "it keeps the focus");
    let row = row_named(&window, name).rect;
    assert!(row.bottom() < 0.0 || row.top() > 400.0, "{row:?}");
    window.key(Key::Enter);
    assert_eq!(open(), None, "no key for a row nobody sees");
}

#[test]
fn a_row_out_of_sight_is_a_button_for_assistive_technology_and_comes_into_view() {
    use egui::accesskit::{Action, ActionRequest, TreeId};
    let f = Fixture::new("rows-assisted");
    many(&f);
    f.core.set_view(View::Programs);
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    let id = super::super::programs::row_id_of("demo-12");
    let row = row_named(&window, "Demo program 12").rect;
    assert!(row.top() > 400.0, "{row:?}");
    let click = ActionRequest { action: Action::Click, target_tree: TreeId::ROOT, target_node: id.accesskit_id(), data: None };
    window.frame(vec![egui::Event::AccessKitActionRequest(click)]);
    window.draw();
    assert!(f.core.shared.lock().unwrap().programs.open.is_some());
    assert!(row_named(&window, "Demo program 12").rect.top() < 400.0);
}

fn moving(animations: bool) -> Option<crate::platform::Settings> {
    Some(crate::platform::Settings { animations, contrast: None, software: false })
}

/// How far under the page's title the text `said` is painted (the page itself comes in too, and
/// the two move together), and how far the bar of the System screen reaches.
fn seen(window: &Window, said: &str) -> (f32, f32) {
    // A title may join words with a no-break space, which its name leaves out.
    let top = |said: &str| window.painted.iter().find(|p| p.text.replace('\u{a0}', " ") == said).map_or(f32::NAN, |p| p.ink.top());
    let text = top(said) - top(&window.headings()[0]);
    let bar = window.widgets.iter().find(|w| w.role == Role::Image).map(|w| w.rect);
    let reach = window
        .shapes
        .iter()
        .filter_map(|s| match (&s.shape, bar) {
            (Shape::Rect(r), Some(bar)) if (r.rect.top() - bar.top()).abs() < 0.5 && (r.rect.height() - bar.height()).abs() < 0.5 => Some(r.rect.right()),
            _ => None,
        })
        .fold(0.0, f32::max);
    (text, reach)
}

#[test]
fn rows_come_in_once_for_what_is_shown_and_at_once_without_motion() {
    for animations in [true, false] {
        for (view, name) in [(View::System, "Recycle Bin"), (View::Programs, "Demo Editor"), (View::Agent, r"Look at demo\folder-03")] {
            let f = Fixture::new(&format!("rows-motion-{animations}-{view:?}"));
            fill(&f);
            for n in 3..4 {
                let id = f.core.log.push("Demo Agent", What::Call { tool: "tree".into(), target: format!(r"C:\x\demo\folder-{n:02}") }, Status::Done);
                f.core.log.update(id, Status::Done, None, None);
            }
            f.core.platform.replace(moving(animations));
            // Tall enough for the rows under what tells how to connect an agent.
            let mut window = Window::new(&f, 1120.0, 1400.0);
            window.draw();
            f.core.set_view(View::Space);
            window.draw();
            // A new content: a new clock.
            fill(&f);
            f.core.set_view(view);
            let first_delay = window.frame(Vec::new());
            let labels: Vec<String> = window.widgets.iter().map(|w| w.text.clone()).collect();
            let first = seen(&window, name);
            window.draw();
            let last = seen(&window, name);
            let ends: Vec<String> = window.widgets.iter().map(|w| w.text.clone()).collect();
            assert_eq!(labels, ends, "{view:?}: what is said is final at once");
            assert_eq!(window.frame(Vec::new()), Duration::MAX, "{view:?}: it ends");
            // Not again on opening and closing a row.
            let at = rows_of(&window)[0].rect.center();
            window.click_at(at);
            window.draw();
            window.click_at(at);
            window.draw();
            window.frame(Vec::new());
            assert!((seen(&window, name).0 - last.0).abs() < 0.5, "{view:?}: came in again");
            let moved = first.0.is_nan() || first.0 > last.0 + 1.0;
            // The Agent's clock is one for the app's run: these rows came with the first look.
            if view != View::Agent {
                assert_eq!(moved, animations, "{view:?}: {first:?} {last:?} {first_delay:?}");
            }
            if view == View::System {
                assert_eq!(first.1 + 1.0 < last.1, animations, "the bar grows: {first:?} {last:?}");
            }
        }
    }
}

#[test]
fn the_agents_rows_come_in_on_the_first_look_and_a_new_entry_is_just_there() {
    let f = Fixture::new("rows-motion-agent");
    f.core.platform.replace(moving(true));
    let push = |n: usize| {
        let id = f.core.log.push("Demo Agent", What::Call { tool: "tree".into(), target: format!(r"C:\x\demo\folder-{n:02}") }, Status::Done);
        f.core.log.update(id, Status::Done, None, None);
    };
    push(1);
    let mut window = Window::new(&f, 1120.0, 900.0);
    f.core.set_view(View::Agent);
    window.frame(Vec::new());
    let first = seen(&window, r"Look at demo\folder-01").0;
    window.draw();
    let last = seen(&window, r"Look at demo\folder-01").0;
    assert!(first.is_nan() || first > last + 1.0, "{first} {last}");
    push(2);
    window.frame(Vec::new());
    let arrived = seen(&window, r"Look at demo\folder-02").0;
    window.draw();
    assert!((seen(&window, r"Look at demo\folder-02").0 - arrived).abs() < 0.5);
}

#[test]
fn what_windows_uses_is_said_as_at_least_when_a_part_in_any_group_was_not_measured() {
    let page = item(Kind::PageFile, Some(r"C:\pagefile.sys"), Some(8 << 30), ItemStatus::Measured);
    let bin = item(Kind::RecycleBin, None, Some(3 << 30), ItemStatus::Measured);
    for lang in [Lang::En, Lang::PtBr] {
        // Refused, it stands in the administrator's group; unreadable, in the one Windows uses.
        for (n, status) in [ItemStatus::NeedsAdmin, ItemStatus::Error].into_iter().enumerate() {
            let f = Fixture::new(&format!("system-uses-{n}-{}", lang.tag()));
            let hibernation = item(Kind::HibernationFile, Some(r"C:\hiberfil.sys"), None, status);
            let window = shown_items(&f, lang, vec![bin.clone(), page.clone(), hibernation], None);
            let needs = lang.fmt(Msg::AppAtLeast, &[("size", &fmt::bytes(lang, 8 << 30))]);
            let said = lang.fmt(Msg::AppSystemBar, &[("free", &fmt::bytes(lang, 3 << 30)), ("needs", &needs)]);
            assert!(window.find(&said).is_some(), "{status:?}: {:#?}", window.widgets);
            // One row with a figure: the group says none of its own.
            assert!(window.find(&needs).is_none(), "{status:?}: {:#?}", window.widgets);
            assert_eq!(window.all(&fmt::bytes(lang, 8 << 30)).len(), 1, "{status:?}: {:#?}", window.widgets);
        }
    }
}

#[test]
fn a_group_says_its_sum_only_over_two_figures_or_more() {
    let page = item(Kind::PageFile, Some(r"C:\pagefile.sys"), Some(8 << 30), ItemStatus::Measured);
    let hibernation = |bytes, status| item(Kind::HibernationFile, Some(r"C:\hiberfil.sys"), bytes, status);
    let swap = item(Kind::SwapFile, Some(r"C:\swapfile.sys"), None, ItemStatus::Error);
    let size = fmt::bytes(Lang::En, 8 << 30);
    let both = fmt::bytes(Lang::En, (8u64 << 30) + (6 << 30));
    let at_least = Lang::En.fmt(Msg::AppAtLeast, &[("size", &both)]);

    let f = Fixture::new("system-sum-one");
    let window = shown_items(&f, Lang::En, vec![page.clone()], None);
    assert_eq!(window.all(&size).len(), 1, "the row's figure alone: {:#?}", window.widgets);
    let f = Fixture::new("system-sum-unmeasured");
    let window = shown_items(&f, Lang::En, vec![page.clone(), hibernation(None, ItemStatus::Error)], None);
    assert_eq!(window.all(&size).len(), 1, "{:#?}", window.widgets);
    // The group's head has no figure of its own, which would read as "at least".
    let head = Lang::En.fmt(Msg::AppAtLeast, &[("size", &size)]);
    assert!(window.find(&head).is_none(), "{:#?}", window.widgets);
    let f = Fixture::new("system-sum-two");
    let window = shown_items(&f, Lang::En, vec![page.clone(), hibernation(Some(6 << 30), ItemStatus::Measured)], None);
    assert!(window.find(&both).is_some(), "{:#?}", window.widgets);
    // Two figures, one of them a part: the sum says so.
    let f = Fixture::new("system-sum-part");
    let window = shown_items(&f, Lang::En, vec![page, swap, hibernation(Some(6 << 30), ItemStatus::Measured)], None);
    assert!(window.find(&at_least).is_some(), "{:#?}", window.widgets);
    assert!(window.painted.iter().any(|p| p.text == format!("{both} +")), "{:#?}", window.painted);
}

#[test]
fn no_bar_is_drawn_for_one_part_alone() {
    let free = item(Kind::RecycleBin, None, Some(3 << 30), ItemStatus::Measured);
    let needs = item(Kind::PageFile, None, Some(8 << 30), ItemStatus::Measured);
    let unread = |kind| item(kind, None, None, ItemStatus::Error);
    for (n, items, drawn) in [
        (0, vec![free.clone(), unread(Kind::PageFile)], false),
        (1, vec![unread(Kind::RecycleBin), needs.clone()], false),
        (2, vec![free, needs], true),
    ] {
        let f = Fixture::new(&format!("system-one-part-{n}"));
        let window = shown_items(&f, Lang::En, items, None);
        assert_eq!(window.widgets.iter().any(|w| w.role == Role::Image), drawn, "{n}: {:#?}", window.widgets);
    }
}

#[test]
fn a_very_small_part_of_the_bar_is_still_drawn_wide_enough_to_be_seen() {
    for (n, free, needs) in [(0, 1u64, 8u64 << 30), (1, 8 << 30, 1)] {
        let f = Fixture::new(&format!("system-bar-small-{n}"));
        let items = vec![
            item(Kind::RecycleBin, None, Some(free), ItemStatus::Measured),
            item(Kind::PageFile, None, Some(needs), ItemStatus::Measured),
        ];
        let window = shown_items(&f, Lang::En, items, None);
        let bar = window.widgets.iter().find(|w| w.role == Role::Image).expect("the bar").rect;
        let parts: Vec<egui::Rect> = window
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if (r.rect.height() - bar.height()).abs() < 0.5 && (r.rect.top() - bar.top()).abs() < 0.5 => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(parts.len(), 2, "{n}: {parts:?}");
        assert!(parts.iter().all(|p| p.width() >= 4.99), "{n}: {parts:?}");
    }
}

/// The lines the page's heading is drawn on, its no-break spaces as spaces.
fn title_lines(window: &Window) -> Vec<String> {
    let title = window.headings()[0].clone();
    let found = window.shapes.iter().find_map(|s| match &s.shape {
        Shape::Text(t) if t.galley.job.text.replace('\u{a0}', " ") == title => {
            Some(t.galley.rows.iter().map(|r| r.text().replace('\u{a0}', " ")).collect())
        }
        _ => None,
    });
    found.unwrap_or_else(|| panic!("the title {title:?} is not drawn"))
}

#[test]
fn a_title_never_breaks_between_a_sizes_number_and_its_unit() {
    for lang in [Lang::En, Lang::PtBr] {
        let mut wrapped = 0;
        for (n, bytes) in [7u64 << 20, 45 << 20, 120 << 20, 999 << 20, 3 << 30, 61 << 30, 250 << 30].into_iter().enumerate() {
            let f = Fixture::new(&format!("title-unbroken-{n}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            // Refused dumps: the longer "at least" title too.
            let mut items = vec![item(Kind::RecycleBin, None, Some(bytes), ItemStatus::Measured)];
            let size = fmt::bytes(lang, bytes);
            f.core.shared.lock().unwrap().system.items = Some(Arc::new(items.clone()));
            f.core.set_view(View::System);
            let mut window = Window::new(&f, 320.0, 200.0);
            for partial in [false, true] {
                if partial {
                    items.push(item(Kind::MemoryDumps, None, None, ItemStatus::NeedsAdmin));
                    f.core.shared.lock().unwrap().system.items = Some(Arc::new(items.clone()));
                }
                window.draw();
                let lines = title_lines(&window);
                wrapped += usize::from(lines.len() > 1);
                assert!(lines.iter().any(|l| l.contains(&size)), "{lang:?} {bytes}: {lines:?}");
            }
            for count in [1, 14, 1500] {
                let mut report = demo_report();
                report.programs = vec![Program { reported_size_bytes: Some(bytes / count as u64), ..report.programs[0].clone() }; count];
                let size = fmt::bytes(lang, report.reported_bytes_total());
                f.core.shared.lock().unwrap().programs.report = Some(Arc::new(report));
                f.core.set_view(View::Programs);
                window.draw();
                let lines = title_lines(&window);
                assert!(lines.iter().any(|l| l.contains(&size)), "{lang:?} {bytes} {count}: {lines:?}");
            }
        }
        assert!(wrapped > 0, "{lang:?}: no title ever wrapped");
    }
}

#[test]
fn the_column_stands_in_the_middle_of_a_wide_window() {
    let f = Fixture::new("rows-middle");
    fill(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    for view in [View::System, View::Programs, View::Agent] {
        f.core.set_view(view);
        window.draw();
        let row = rows_of(&window)[0].rect;
        assert!(row.left() > 100.0 && (row.left() - (window.size.x - row.right())).abs() < 1.0, "{view:?}: {row:?}");
    }
}

#[test]
fn closing_a_row_out_of_sight_by_assistive_technology_brings_it_into_view() {
    use egui::accesskit::{Action, ActionRequest, TreeId};
    let f = Fixture::new("rows-assisted-close");
    many(&f);
    f.core.set_view(View::Programs);
    let open = crate::core::programs::Open::Program(Scope::User, RegistryView::X64, "demo-12".into());
    f.core.shared.lock().unwrap().programs.open = Some(open);
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    let id = super::super::programs::row_id_of("demo-12");
    let row = row_named(&window, "Demo program 12").rect;
    assert!(row.top() > 400.0, "{row:?}");
    let click = ActionRequest { action: Action::Click, target_tree: TreeId::ROOT, target_node: id.accesskit_id(), data: None };
    window.frame(vec![egui::Event::AccessKitActionRequest(click)]);
    window.draw();
    assert!(f.core.shared.lock().unwrap().programs.open.is_none(), "closed");
    let row = row_named(&window, "Demo program 12").rect;
    assert!(row.top() >= 0.0 && row.bottom() <= 400.0, "{row:?}");
}
