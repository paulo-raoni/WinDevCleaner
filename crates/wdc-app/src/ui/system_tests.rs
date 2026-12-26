//! System items: their groups, the rows the three screens share, and that nothing here acts.

use std::sync::{mpsc, Arc, PoisonError};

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

/// The group of the only row: 0 can be freed, 1 Windows needs it, 2 an administrator sees.
fn only(items: &[SystemItem]) -> Option<(usize, Merged)> {
    let g = groups(items);
    let mut all: Vec<(usize, Merged)> = [g.free, g.needs, g.admin].into_iter().enumerate().flat_map(|(n, g)| g.into_iter().map(move |r| (n, r))).collect();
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
                let expected = if kind == Kind::SystemRestore || (figure.is_none() && admin) {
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
    assert_eq!(order, [Kind::CrashDumps, Kind::RecycleBin, Kind::MemoryDumps, Kind::ErrorReports]);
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
    let mut rows: Vec<Widget> =
        window.widgets.iter().filter(|w| w.role == Role::Button && w.text.contains(". ") && w.rect.width() > 200.0).cloned().collect();
    rows.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
    rows
}

/// The middle of each chevron painted.
fn chevrons(window: &Window) -> Vec<f32> {
    let lines: Vec<[egui::Pos2; 2]> = window
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::LineSegment { points, stroke } if stroke.width == 1.5 => Some(*points),
            _ => None,
        })
        .collect();
    lines
        .chunks(2)
        .map(|c| {
            let xs = [c[0][0].x, c[0][1].x, c[1][1].x];
            (xs.iter().copied().fold(f32::MAX, f32::min) + xs.iter().copied().fold(f32::MIN, f32::max)) / 2.0
        })
        .collect()
}

/// Tabs until the row whose name starts with `name` has the focus: it scrolls into view.
fn focus_row(window: &mut Window, name: &str) {
    for _ in 0..80 {
        window.key(Key::Tab);
        let Some(at) = window.focused().map(|id| window.rect_of(id)) else { continue };
        let found = rows_of(window).into_iter().find(|r| (r.rect.center() - at.center()).length() < 2.0);
        if found.is_some_and(|r| r.text.starts_with(name)) {
            return;
        }
    }
    panic!("the focus never reached {name}");
}

/// The rows' one shape: one height, one left and one right edge, figures on one right edge,
/// chevrons on one, names on one left edge, and nothing painted past a side.
fn aligned(window: &Window, said: &str) {
    let rows = rows_of(window);
    assert!(rows.len() >= 3, "{said}: {:#?}", window.widgets);
    let first = rows[0].rect;
    for r in &rows {
        assert!((r.rect.height() - first.height()).abs() < 0.5, "{said}: {r:?} {first:?}");
        assert!((r.rect.left() - first.left()).abs() < 0.5 && (r.rect.right() - first.right()).abs() < 0.5, "{said}: {r:?}");
    }
    let edge = first.right() - rows::PAD - 24.0;
    // Every label inside a row is its figure; a group's ends on the same edge.
    for w in window.widgets.iter().filter(|w| w.role == Role::Label && rows.iter().any(|r| r.rect.expand(1.0).contains_rect(w.rect))) {
        assert!((w.rect.right() - edge).abs() < 0.5, "{said}: {w:?} {edge}");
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
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (427.0, 267.0), (320.0, 200.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("rows-shape-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            fill(&f);
            let mut window = Window::new(&f, width, height);
            for view in [View::System, View::Programs, View::Agent] {
                f.core.set_view(view);
                let said = format!("{width} {lang:?} {view:?}");
                window.draw();
                aligned(&window, &said);
                let before = rows_of(&window);
                // Open the first row by the keyboard: it may be below the fold.
                let cut: Vec<String> = window.painted.iter().filter(|p| p.elided).map(|p| p.text.clone()).collect();
                focus_row(&mut window, &before[0].text);
                window.key(Key::Enter);
                window.draw();
                aligned(&window, &format!("{said} open"));
                let after = rows_of(&window);
                assert_eq!(before.len(), after.len(), "{said}");
                assert!((before[0].rect.height() - after[0].rect.height()).abs() < 0.5, "{said}");
                assert!((before[0].rect.left() - after[0].rect.left()).abs() < 0.5, "{said}");
                assert!((before[0].rect.right() - after[0].rect.right()).abs() < 0.5, "{said}: the column moved");
                // What the open row cut is whole in what it opens to.
                for text in cut.iter().filter(|t| before[0].text.contains(t.as_str())) {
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
    let page = t(Msg::AppHowPageFile);
    let click = |window: &mut Window, name: Msg| {
        let at = row_named(window, t(name)).rect.center();
        window.click_at(at);
        window.draw();
    };
    assert!(!window.shows(bin) && !window.shows(page));
    click(&mut window, Msg::AppItemRecycleBin);
    assert!(window.shows(bin), "{:#?}", window.widgets);
    click(&mut window, Msg::AppItemPageFile);
    assert!(window.shows(page) && !window.shows(bin), "another replaces it");
    click(&mut window, Msg::AppItemPageFile);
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
                    figure: None,
                    figure_width: 60.0,
                    share: None,
                    open,
                };
                rows::row(ui, egui::Id::unique("demo"), Density::Regular, row);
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
        let group = window.widget(&lang.fmt(Msg::AppAtLeast, &[("size", &fmt::bytes(lang, (3u64 << 30) + (120 << 20)))]));
        assert!((group.rect.right() - window.widget(&at_least).rect.right()).abs() < 0.5, "{group:?}");
        // The title counts what was measured, and only that.
        let free = fmt::bytes(lang, (3u64 << 30) + (120 << 20));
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
            Lang::En => format!("You can free {free}. Windows needs {needs}."),
            Lang::PtBr => format!("Dá para liberar {free}. O Windows precisa de {needs}."),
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
fn a_kind_measured_as_nothing_has_nothing_to_do_and_no_steps() {
    let f = Fixture::new("system-nothing");
    let items = vec![item(Kind::RecycleBin, None, Some(0), ItemStatus::Measured)];
    let window = shown_items(&f, Lang::En, items, Some(Kind::RecycleBin));
    assert!(window.shows(Lang::En.t(Msg::AppNothingToDo)), "{:#?}", window.widgets);
    for step in [Msg::AppHowRecycleBin1, Msg::AppHowRecycleBin2, Msg::AppHowRecycleBin3] {
        assert!(!window.shows(Lang::En.t(step)), "{:#?}", window.widgets);
    }
}

#[test]
fn a_kind_measured_as_nothing_with_an_unmeasured_part_does_not_say_nothing_to_do() {
    let f = Fixture::new("system-nothing-part");
    let items = vec![
        item(Kind::ErrorReports, Some(r"C:\demo\a"), Some(0), ItemStatus::Measured),
        item(Kind::ErrorReports, Some(r"C:\demo\b"), None, ItemStatus::NeedsAdmin),
    ];
    let window = shown_items(&f, Lang::En, items, Some(Kind::ErrorReports));
    assert!(window.shows(Lang::En.t(Msg::AppHowReports1)), "{:#?}", window.widgets);
    assert!(!window.shows(Lang::En.t(Msg::AppNothingToDo)), "{:#?}", window.widgets);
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
        let top = window.widget(path).rect.bottom();
        let own = window.all(&size).into_iter().find(|w| w.rect.top() >= top - 0.5);
        let own = own.unwrap_or_else(|| panic!("no {size} under {path}: {:#?}", window.widgets));
        assert!(top > above && own.rect.top() - top < 12.0, "{path}: {own:?}");
        above = own.rect.top();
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
        let edge = rows_of(&window)[0].rect.right() - rows::PAD - 24.0;
        let free = Lang::En.fmt(Msg::AppAtLeast, &[("size", &fmt::bytes(Lang::En, (3u64 << 30) + (120 << 20)))]);
        let needs = fmt::bytes(Lang::En, (8u64 << 30) + (256 << 20) + (6 << 30));
        for said in [free, needs] {
            let figure = window.widget(&said);
            assert!((figure.rect.right() - edge).abs() < 0.5, "{width}: {figure:?} {edge}");
        }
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
