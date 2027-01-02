//! The held list of the quarantine screen, as it is laid out.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, accesskit::Role};
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::{self, Entry, RestoreRefusal};
use wdc_core::rules::Class;
use wdc_testkit::guard_assert;

use super::super::kit::widgets::cap_middle;
use super::super::kit::{Density, Icon, Text};
use super::super::shared::item_words;
use super::{arrange, days_here, days_left, rows_of, sentence_of, Section};
use crate::core::act::Act;
use crate::core::quarantine::{Change, Left};
use crate::core::View;
use crate::testing::{until, Fixture, Widget, Window, MENU_ENTRY};

/// Fills the quarantine with `n` entries and opens the screen.
fn open(f: &Fixture, n: usize) {
    let entry = |i: usize| Entry {
        id: format!("demo-{i:02}"),
        plan_hash: "demo".into(),
        original: format!(r"C:\Users\demo\AppData\Roaming\Code\demo-cache-with-a-rather-long-name-{i:02}"),
        stored: format!(r"C:\Users\demo\AppData\Local\WinDevCleaner\quarantine\demo-{i:02}"),
        file_id: "0:0".into(),
        is_dir: true,
        // Of no known rule: each item is a row of its own.
        rule_id: "demo-unknown".into(),
        class: Class::RegenerableCache,
        bytes_on_disk: 1_000_000,
        expected_freed_bytes: 1_000_000,
        // Past the 7 days: it may be deleted.
        moved_at: now() - 8 * DAY,
        explained: true,
    };
    quarantine::record(&f.data, &(0..n).map(entry).collect::<Vec<_>>()).unwrap();
    f.core.set_view(View::Quarantine);
    until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
    f.core.refresh_quarantine();
}

#[test]
fn the_held_list_scrolls_with_its_title_in_the_small_window_with_a_bar() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("quarantine-own-scroll-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        f.hello(true);
        open(&f, 12);
        let mut window = Window::new(&f, 640.0, 400.0);
        window.draw();
        let (list, bar) = window.app.quarantine.held.expect("the list has an area of its own");
        assert!(bar > 0.0, "{lang:?}: no scroll bar took room");
        let may = lang.fmt(Msg::AppDeleteReady, &[("n", "12")]);
        let delete = window.widget(&may).rect;
        assert!(list.contains_rect(delete), "{lang:?}: {delete:?} {list:?}");
        // Each button, reached with the keyboard, is whole inside the list.
        let buttons = window.all(lang.t(Msg::AppRestore));
        let first = window.tab_to(buttons[0].rect.center());
        for n in 1..buttons.len() {
            // A row, then its button.
            window.key(egui::Key::Tab);
            window.key(egui::Key::Tab);
            let at = window.rect_of(window.focused().expect("the next button"));
            let (list, _) = window.app.quarantine.held.expect("still its own area");
            assert!(list.expand(0.5).contains_rect(at), "{lang:?} {n}: {at:?} outside {list:?}");
        }
        assert_ne!(window.focused(), Some(first));
        assert!(window.find(&may).is_none_or(|w| w.rect.top() < delete.top() - 100.0), "{lang:?}: the head did not move with the list");
    }
}

#[test]
fn the_smallest_window_scrolls_the_title_with_the_list() {
    let f = Fixture::new("quarantine-whole-scroll");
    f.hello(true);
    open(&f, 3);
    let mut window = Window::new(&f, 320.0, 200.0);
    window.draw();
    let title = Lang::En.fmt(Msg::AppHeldTitle, &[("size", &fmt::bytes(Lang::En, 3_000_000))]);
    let before = window.painted.iter().find(|p| p.text == title).expect("the title").ink;
    let at = window.app.quarantine.held.expect("the list").0.center();
    window.frame(vec![
        egui::Event::PointerMoved(at),
        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -40.0), modifiers: egui::Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel },
    ]);
    window.draw();
    // Gone from the window, or higher.
    let after = window.painted.iter().find(|p| p.text == title).map(|p| p.ink.top());
    assert!(after.is_none_or(|top| top < before.top() - 1.0), "{after:?} {before:?}");
}

#[test]
fn a_confirmation_drawn_from_its_card_shares_the_items() {
    let f = Fixture::new("quarantine-card");
    open(&f, 1);
    f.core.shared.lock().unwrap().quarantine.confirm =
        Some(crate::core::quarantine::Confirm::new(1, Arc::new(Vec::new()), false, false));
    let s = f.core.shared.lock().unwrap();
    let c = s.quarantine.confirm.as_ref().unwrap();
    assert!(Arc::ptr_eq(&c.items, &c.card().items));
}

// ---------------------------------------------------------------- the model

const DAY: u64 = 24 * 3600;
const MIB: u64 = 1 << 20;

fn now() -> u64 {
    wdc_core::time::now_unix_ms() / 1000
}

/// An entry with nothing stored behind it, `age` seconds in the quarantine.
fn entry(n: usize, rule: &str, mib: u64, age: u64) -> Entry {
    Entry {
        id: format!("demo-{n}"),
        plan_hash: "demo".into(),
        original: format!(r"C:\Users\demo\AppData\Roaming\Code\demo-{rule}-{n:02}"),
        stored: format!(r"C:\Users\demo\AppData\Local\WinDevCleaner\quarantine\demo-{n}"),
        file_id: n.to_string(),
        is_dir: true,
        rule_id: rule.into(),
        class: Class::RegenerableCache,
        bytes_on_disk: mib * MIB,
        expected_freed_bytes: mib * MIB,
        moved_at: now() - age,
        explained: true,
    }
}

/// The screen over these entries, `hello` set up or not.
fn show(f: &Fixture, items: &[Entry], hello: bool) {
    quarantine::record(&f.data, items).unwrap();
    f.hello(hello);
    f.core.set_view(View::Quarantine);
    until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
    f.core.refresh_quarantine();
}

fn ids(items: &[&Entry]) -> Vec<String> {
    items.iter().map(|e| e.id.clone()).collect()
}

/// Entries of two rules, `a` of the one and `b` of the other.
fn two_rules(a: usize, b: usize) -> Vec<Entry> {
    let one = (0..a).map(|n| entry(n, "vscode-caches", 10, DAY));
    let other = (0..b).map(|n| entry(100 + n, "pip-cache", 20, DAY));
    one.chain(other).collect()
}

/// What the list calls an item of this rule.
fn named(lang: Lang, rule: &str) -> String {
    item_words(lang, rule).expect("a known rule").0
}

/// The row of the list whose name starts with `name`.
fn row_of(window: &Window, name: &str) -> Widget {
    // The highest of them: the tree's nodes come in no order of their own.
    let named = window.widgets.iter().filter(|w| w.role == Role::Button && w.text.starts_with(name) && w.text.contains(','));
    let found = named.min_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
    found.unwrap_or_else(|| panic!("no row {name:?} in {:#?}", window.widgets)).clone()
}

fn idle(f: &Fixture) -> bool {
    let s = f.core.shared.lock().unwrap();
    !s.quarantine.busy && s.quarantine.last_change.is_none() && s.quarantine.confirm.is_none()
}

fn open_keys(f: &Fixture) -> Vec<(String, bool)> {
    f.core.shared.lock().unwrap().quarantine.open.clone().into_iter().collect()
}

/// The items of a section, row after row.
fn of<'a>(section: &Section<'a>) -> Vec<&'a Entry> {
    section.rows.iter().flat_map(|r| r.items.iter().copied()).collect()
}

#[test]
fn the_sections_go_by_what_may_be_deleted_now_the_largest_first() {
    let week = quarantine::PURGE_AFTER_SECS;
    let items = [
        entry(0, "demo-unknown", 1, 1),
        entry(1, "vscode-caches", 5, 1),
        entry(2, "demo-unknown", 9, week),
        entry(3, "vscode-caches", 5, 1),
        entry(4, "demo-unknown", 3, week - 1),
        entry(5, "demo-unknown", 2, 6 * DAY + 23 * 3600),
    ];
    let at = now();
    let [may, waiting] = arrange(&items, Lang::En, at);
    assert!(may.now && !waiting.now);
    // The row of the two caches is 10 MiB, more than the 9 of the single item.
    assert_eq!(ids(&of(&may)), ["demo-1", "demo-3", "demo-2"], "equal sizes keep the index's order");
    assert_eq!(ids(&of(&waiting)), ["demo-4", "demo-5", "demo-0"]);
    assert_eq!((may.bytes, waiting.bytes), (19 * MIB, 6 * MIB));
    assert_eq!((may.rows.len(), waiting.rows.len()), (2, 3), "only items of one known rule are joined");
    let left = |n: usize| days_left(&items[n], at);
    assert_eq!((left(0), left(4), left(5), left(2)), (7, 1, 1, 0));
    assert_eq!((days_here(&items[2], at), days_here(&items[0], at)), (7, 0));
    // A clock that says it was moved tomorrow: no age.
    let future = Entry { moved_at: at + 1000, ..items[0].clone() };
    assert_eq!((days_left(&future, at), days_here(&future, at)), (7, 0));
}

#[test]
fn a_list_of_any_length_is_rows_by_kind_and_an_unknown_rule_is_its_own() {
    let mut items: Vec<Entry> = (0..2).map(|n| entry(n, "vscode-caches", 10, DAY)).collect();
    items.extend((2..4).map(|n| entry(n, "demo-unknown", 30, 8 * DAY)));
    items.push(entry(4, "uv-cache", 45, DAY));
    let [may, waiting] = arrange(&items, Lang::En, now());
    assert!(waiting.rows.is_empty());
    let said: Vec<(String, u64, usize)> = may.rows.iter().map(|r| (r.name.clone(), r.bytes / MIB, r.items.len())).collect();
    let unknown = Lang::En.t(Msg::ItemNameUnknown).to_string();
    let expected =
        [(named(Lang::En, "uv-cache"), 45, 1), (unknown.clone(), 30, 1), (unknown, 30, 1), (named(Lang::En, "vscode-caches"), 20, 2)];
    assert_eq!(said, expected);
    let ends: Vec<Option<&str>> = may.rows.iter().map(|r| r.end.as_deref()).collect();
    assert_eq!(ends, [None, Some("demo-demo-unknown-02"), Some("demo-demo-unknown-03"), None]);
}

#[test]
fn the_one_sentence_of_a_row_says_how_long() {
    let at = now();
    let week = quarantine::PURGE_AFTER_SECS;
    let item = |n, age| entry(n, "vscode-caches", 1, age);
    let said = |items: &[Entry], may| sentence_of(Lang::En, &items.iter().collect::<Vec<_>>(), may, at);
    let pt = |items: &[Entry], may| sentence_of(Lang::PtBr, &items.iter().collect::<Vec<_>>(), may, at);
    assert_eq!(said(&[item(0, 0)], true), "Less than 1 day here");
    assert_eq!(said(&[item(0, week)], true), "7 days here");
    assert_eq!(said(&[item(0, week), item(1, week)], true), "2 folders");
    assert_eq!(said(&[item(0, DAY + 60)], false), "6 days left");
    assert_eq!(said(&[item(0, week - 60)], false), "1 day left");
    assert_eq!(said(&[item(0, DAY + 60), item(1, DAY + 60)], false), "2 folders. 6 days left.");
    assert_eq!(said(&[item(0, week - 60), item(1, week - 60)], false), "2 folders. 1 day left.");
    assert_eq!(said(&[item(0, week - 60), item(1, DAY + 60)], false), "2 folders. Up to 6 days left.");
    assert_eq!(pt(&[item(0, week - 60), item(1, DAY + 60)], false), "2 pastas. Faltam até 6 dias.");
    let file = Entry { is_dir: false, ..item(2, week) };
    assert_eq!(said(&[file.clone(), file.clone()], true), "2 files");
    assert_eq!(said(&[file, item(0, week)], true), "2 items");
}

/// The rows of one known rule have no end; the others are told apart by theirs.
fn ends_of(items: &[Entry]) -> Vec<String> {
    let all: Vec<&Entry> = items.iter().collect();
    let rows = rows_of(&all, Lang::En);
    items.iter().map(|e| rows.iter().find(|r| std::ptr::eq(r.items[0], e)).unwrap().end.clone().unwrap()).collect()
}

#[test]
fn rows_of_the_same_name_are_called_by_as_much_of_their_path_as_differs() {
    let at = |path: &str| Entry { original: path.into(), ..entry(0, "demo-unknown", 1, 1) };
    let items = [
        at(r"C:\Users\demo\Browser\Default\Cache"),
        at(r"C:\Users\demo\Browser\Profile 1\Cache"),
        at(r"C:\Users\demo\Browser\Profile 1\GPUCache"),
    ];
    assert_eq!(ends_of(&items), [r"Default\Cache", r"Profile 1\Cache", "GPUCache"]);
}

#[test]
fn the_confirmation_lists_what_the_section_of_now_holds() {
    let f = Fixture::new("quarantine-now");
    let mut items = vec![
        entry(0, "vscode-caches", 1, DAY),
        entry(1, "vscode-caches", 2, DAY),
        entry(2, "demo-unknown", 3, DAY),
        entry(3, "demo-unknown", 4, 9 * DAY),
        entry(4, "vscode-caches", 5, 9 * DAY),
    ];
    items[1].explained = false;
    show(&f, &items, true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    window.click(&Lang::En.fmt(Msg::AppDeleteReady, &[("n", "3")]));
    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
    let mut listed: Vec<String> = f.core.shared.lock().unwrap().quarantine.confirm.as_ref().unwrap().items.iter().map(|e| e.id.clone()).collect();
    let mut may = ids(&of(&arrange(&items, Lang::En, now())[0]));
    listed.sort();
    may.sort();
    assert_eq!(listed, may);
    assert_eq!(listed, ["demo-0", "demo-3", "demo-4"]);
}

#[test]
fn a_click_on_a_disabled_restore_opens_nothing_and_moves_nothing() {
    let f = Fixture::new("quarantine-disabled");
    show(&f, &[entry(0, "vscode-caches", 1, DAY), entry(1, "pip-cache", 2, DAY)], true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    for unknown in [false, true] {
        {
            let mut s = f.core.shared.lock().unwrap();
            s.quarantine.hello = (!unknown).then_some(true);
            // As while Windows Hello asks: no frame each second.
            s.quarantine.busy = !unknown;
            s.quarantine.asking = !unknown;
        }
        window.draw();
        let buttons = window.all("Restore");
        assert!(buttons.len() == 2 && buttons.iter().all(|b| b.disabled), "{buttons:#?}");
        window.click_at(buttons[0].rect.center());
        window.draw();
        assert!(open_keys(&f).is_empty(), "the row was opened");
        assert_eq!(window.all("Restore")[1].rect, buttons[1].rect);
    }
}

#[test]
fn another_group_that_comes_or_goes_leaves_what_the_person_chose() {
    let f = Fixture::new("quarantine-chosen");
    let all = two_rules(5, 5);
    show(&f, &all, true);
    let (vscode, pip) = (named(Lang::En, "vscode-caches"), named(Lang::En, "pip-cache"));
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    assert!(window.all("Restore").is_empty(), "two groups start closed");
    window.click_at(row_of(&window, &vscode).rect.center());
    window.draw();
    assert_eq!(window.all("Restore").len(), 5);
    let keep = |items: &[Entry]| {
        std::fs::write(f.data.join("quarantine").join("index.json"), serde_json::to_vec(items).unwrap()).unwrap();
        f.core.refresh_quarantine();
    };
    // The other row empties.
    let one: Vec<Entry> = two_rules(9, 0);
    keep(&one);
    window.draw();
    assert_eq!(window.all("Restore").len(), 9, "still open");
    // Closed by the person, it stays closed when another arrives.
    window.click_at(row_of(&window, &vscode).rect.center());
    window.draw();
    assert!(window.all("Restore").is_empty());
    keep(&two_rules(9, 5));
    window.draw();
    assert!(window.all("Restore").is_empty(), "still closed");
    window.click_at(row_of(&window, &pip).rect.center());
    window.draw();
    assert_eq!(window.all("Restore").len(), 5);
}

/// Where the list stood when it was last drawn, without what its buttons say.
fn frame_of(window: &Window) -> (f32, f32, f32, f32) {
    let p = window.app.quarantine.place;
    (p.top, p.left, p.width, p.offset)
}

#[test]
fn a_restore_button_that_came_or_moved_under_the_pointer_waits_again() {
    // A group opens, and buttons come.
    let f = Fixture::new("quarantine-still-group");
    show(&f, &two_rules(5, 5), false);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    let before = frame_of(&window);
    let pip = named(Lang::En, "pip-cache");
    window.click_at(row_of(&window, &pip).rect.center());
    window.draw();
    assert_eq!(frame_of(&window), before, "only the buttons differ");
    window.click_at(window.all("Restore")[0].rect.center());
    let untouched = idle(&f);
    guard_assert!("restore-still", untouched, "a button that had just come restored");
    f.core.fake.advance(Duration::from_millis(500));
    window.click_at(window.all("Restore")[0].rect.center());
    until("the click to count", || !idle(&f));

    // An item's detail opens, and pushes the next row's button down.
    let f = Fixture::new("quarantine-still-detail");
    show(&f, &[entry(0, "vscode-caches", 9, DAY), entry(1, "pip-cache", 1, DAY)], false);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    let (before, second) = (frame_of(&window), window.all("Restore")[1].rect);
    window.click_at(row_of(&window, &named(Lang::En, "vscode-caches")).rect.center());
    window.draw();
    assert_eq!(frame_of(&window), before, "only the buttons differ");
    let moved = window.all("Restore")[1].rect;
    assert!(moved.top() > second.top() + 1.0, "{moved:?} {second:?}");
    window.click_at(moved.center());
    let untouched = idle(&f);
    guard_assert!("restore-still", untouched, "a button that had just moved restored");
    f.core.fake.advance(Duration::from_millis(500));
    window.click_at(moved.center());
    until("the click to count", || !idle(&f));
}

#[test]
fn forty_items_of_six_rules_are_six_rows_closed_the_largest_first() {
    let f = Fixture::new("quarantine-forty");
    let rules = ["vscode-caches", "pip-cache", "uv-cache", "edge-cache", "steam-htmlcache", "package-cache"];
    let items: Vec<Entry> = (0..40).map(|n| entry(n, rules[n % 6], 10 * (6 - (n % 6) as u64), 9 * DAY)).collect();
    show(&f, &items, true);
    let mut window = Window::new(&f, 1120.0, 1000.0);
    window.draw();
    assert!(window.all("Restore").is_empty(), "closed at first");
    assert!(window.find(Lang::En.t(Msg::AppHeldLead)).is_some());
    let [may, _] = arrange(&items, Lang::En, now());
    let titles: Vec<String> = may.rows.iter().map(|r| r.name.clone()).collect();
    assert_eq!(titles.len(), 6);
    let tops: Vec<f32> = titles.iter().map(|t| row_of(&window, t).rect.top()).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
    window.click_at(row_of(&window, &titles[0]).rect.center());
    window.draw();
    assert_eq!(window.all("Restore").len(), 7);
}

/// The right edges of the sizes painted, which must be one.
#[test]
fn sizes_end_on_one_line_and_restore_buttons_start_on_one() {
    let sizes: [(f32, f32); 5] = [(320.0, 200.0), (640.0, 400.0), (480.0, 300.0), (900.0, 600.0), (1120.0, 720.0)];
    for (width, height) in sizes {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("quarantine-columns-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            let items = [
                entry(0, "vscode-caches", 1, 9 * DAY),
                entry(1, "pip-cache", 2048, 9 * DAY),
                entry(2, "demo-unknown", 333, DAY),
                entry(3, "demo-unknown", 12, 5 * DAY),
            ];
            show(&f, &items, false);
            let mut window = Window::new(&f, width, height);
            window.draw();
            let said: Vec<String> = items.iter().map(|e| fmt::bytes(lang, e.bytes_on_disk)).collect();
            // Down the whole list: a row below the edge of a small window is not painted.
            let at = window.app.quarantine.held.expect("the list").0.center();
            let mut rights: Vec<f32> = Vec::new();
            for _ in 0..12 {
                rights.extend(window.painted.iter().filter(|p| said.contains(&p.text)).map(|p| p.ink.right()));
                let delta = egui::vec2(0.0, -height / 3.0);
                let (unit, phase, source) = (egui::MouseWheelUnit::Point, egui::TouchPhase::Move, egui::MouseWheelSource::Wheel);
                window.frame(vec![egui::Event::PointerMoved(at), egui::Event::MouseWheel { unit, delta, modifiers: Default::default(), phase, source }]);
                window.draw();
            }
            assert!(rights.len() >= 4, "{width} {lang:?}: {rights:?}");
            assert!(rights.iter().all(|r| (r - rights[0]).abs() <= 1.0), "{width} {lang:?}: {rights:?}");
            assert!(rights[0] <= width, "{width}: {rights:?}");
            let buttons = window.all(lang.t(Msg::AppRestore));
            assert!(!buttons.is_empty());
            for b in &buttons {
                assert!((b.rect.left() - buttons[0].rect.left()).abs() < 0.5 && b.rect.right() <= width, "{width} {lang:?}: {:?}", b.rect);
                assert!(b.rect.left() >= rights[0], "{width} {lang:?}: {:?} {rights:?}", b.rect);
            }
        }
    }
}

/// One frame of the window drawn here, for what `Window` does not keep of a node.
fn nodes(f: &Fixture, window: &mut Window) -> Vec<egui::accesskit::Node> {
    let ctx = f.core.context();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, window.size)),
        ..Default::default()
    };
    let out = ctx.run_ui(input, |ui| window.app.draw(ui));
    let found = out.platform_output.accesskit_update.as_ref().expect("accesskit is on").nodes.iter().map(|(_, n)| n.clone()).collect();
    out.drop_without_applying_deltas();
    found
}

#[test]
fn a_row_is_named_by_what_it_says_with_whether_it_is_open() {
    let f = Fixture::new("quarantine-named");
    show(&f, &[entry(0, "vscode-caches", 1, 9 * DAY), entry(1, "pip-cache", 2, DAY + 60)], true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let pip = named(Lang::En, "pip-cache");
    let name = format!("{pip}, 1 day here, {}", fmt::bytes(Lang::En, 2 * MIB));
    let row = |f: &Fixture, window: &mut Window| {
        let all = nodes(f, window);
        let row = all.iter().find(|n| n.label() == Some(name.as_str())).unwrap_or_else(|| panic!("{name}")).clone();
        let restore: Vec<Option<String>> =
            all.iter().filter(|n| n.label() == Some("Restore")).map(|n| n.description().map(str::to_string)).collect();
        (row.is_expanded(), restore)
    };
    let (open, described) = row(&f, &mut window);
    assert_eq!(open, Some(false));
    let vscode = named(Lang::En, "vscode-caches");
    assert_eq!(described.len(), 2);
    assert!(described.contains(&Some(pip.clone())) && described.contains(&Some(vscode)), "{described:?}");
    window.click_at(row_of(&window, &pip).rect.center());
    window.draw();
    assert_eq!(row(&f, &mut window).0, Some(true));
}

#[test]
fn nothing_asks_for_frames_at_rest() {
    for (items, open) in [(Vec::new(), false), (two_rules(1, 2), false), (two_rules(5, 5), true)] {
        let f = Fixture::new(&format!("quarantine-rest-{}-{open}", items.len()));
        show(&f, &items, true);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        if open {
            let pip = named(Lang::En, "pip-cache");
            window.click_at(row_of(&window, &pip).rect.center());
        }
        window.draw();
        for _ in 0..3 {
            assert_eq!(window.frame(Vec::new()), Duration::MAX);
        }
    }
}

#[test]
fn the_only_row_on_the_screen_starts_closed_too() {
    let f = Fixture::new("quarantine-only-group");
    show(&f, &two_rules(9, 0), true);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    assert!(window.all("Restore").is_empty());
    window.click_at(row_of(&window, &named(Lang::En, "vscode-caches")).rect.center());
    window.draw();
    assert_eq!(window.all("Restore").len(), 9);
}

#[test]
fn a_path_held_twice_in_another_case_or_ending_another_is_called_as_before() {
    let at = |path: &str| Entry { original: path.into(), ..entry(0, "demo-unknown", 1, 1) };
    let items = [
        at(r"C:\a\x\Cache"),
        at(r"C:\a\x\Cache"),
        at(r"D:\One\Temp"),
        at(r"d:\one\TEMP"),
        at(r"x\Default\Store"),
        at(r"Default\Store"),
    ];
    // Equal paths are given whole, as under a request.
    let whole = [r"C:\a\x\Cache", r"C:\a\x\Cache", r"D:\One\Temp", r"d:\one\TEMP", r"x\Default\Store", r"Default\Store"];
    assert_eq!(ends_of(&items), whole);
}

#[test]
fn what_a_confirmation_reports_of_an_item_covers_its_name_and_its_path() {
    let f = Fixture::new("quarantine-reported");
    show(&f, &[entry(0, "vscode-caches", 1, 9 * DAY), entry(1, "pip-cache", 2, 9 * DAY)], true);
    f.core.start_delete(false);
    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
    let items = f.core.shared.lock().unwrap().quarantine.confirm.as_ref().unwrap().items.clone();
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let reported = window.app.quarantine.reported.clone();
    assert_eq!(reported.len(), 2 * items.len());
    for (i, e) in items.iter().enumerate() {
        let name = named(Lang::En, &e.rule_id);
        let size = fmt::bytes(Lang::En, e.bytes_on_disk);
        for (row, texts) in [(1, vec![name, size]), (0, vec![e.original.clone()])] {
            let rect = reported.iter().find(|r| (r.0, r.1) == (i, row)).expect("reported").2;
            for text in texts {
                let inside = |p: &&crate::testing::Painted| p.text == text && rect.expand(1.0).contains_rect(p.ink);
                assert!(window.painted.iter().any(|p| inside(&p)), "item {i} row {row} {rect:?}: {text}: {:#?}", window.painted);
            }
        }
    }
}

#[test]
fn a_change_is_marked_good_only_where_nothing_listed_was_left() {
    let f = Fixture::new("quarantine-card-tone");
    show(&f, &[entry(0, "vscode-caches", 1, 9 * DAY)], true);
    let deleted = |left| Change::Deleted { deleted: 1, bytes: MIB, left };
    let cases = [
        (Change::Restored("demo".into()), true),
        (deleted(Vec::new()), true),
        (deleted(vec![("demo".into(), Left::NotAsListed)]), false),
        (Change::NotAsListed, false),
    ];
    let mut window = Window::new(&f, 1120.0, 720.0);
    for (change, good) in cases {
        f.core.shared.lock().unwrap().quarantine.last_change = Some(change.clone());
        window.draw();
        let drawn = |icon: Icon| window.painted.iter().any(|p| p.text == icon.glyph().to_string());
        assert_eq!((drawn(Icon::Check), drawn(Icon::Warning)), (good, !good), "{change:?}");
    }
}

#[test]
fn two_items_that_change_places_under_the_buttons_start_the_wait_again() {
    let f = Fixture::new("quarantine-still-swap");
    show(&f, &[entry(0, "vscode-caches", 9, DAY), entry(1, "pip-cache", 1, DAY)], false);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    let (before, buttons) = (window.app.quarantine.place, window.all("Restore"));
    let swapped = [entry(0, "vscode-caches", 1, DAY), entry(1, "pip-cache", 9, DAY)];
    std::fs::write(f.data.join("quarantine").join("index.json"), serde_json::to_vec(&swapped).unwrap()).unwrap();
    f.core.refresh_quarantine();
    window.draw();
    let after = window.app.quarantine.place;
    let rects = |b: &[Widget]| b.iter().map(|w| w.rect).collect::<Vec<_>>();
    assert_eq!(rects(&window.all("Restore")), rects(&buttons), "the buttons stand where they were");
    assert_eq!(after.offset, before.offset);
    // The list read again restarts the wait by itself; the hash has to tell it too.
    assert_ne!(after.buttons, before.buttons);
    window.click_at(buttons[0].rect.center());
    assert!(idle(&f), "a button that now restores another item counted at once");
    f.core.fake.advance(Duration::from_millis(500));
    window.click_at(buttons[0].rect.center());
    until("the click to count", || !idle(&f));
}

#[test]
fn the_same_rule_in_both_sections_opens_one_section_at_a_time() {
    let f = Fixture::new("quarantine-group-sections");
    let mut items: Vec<Entry> = (0..5).map(|n| entry(n, "vscode-caches", 10, 9 * DAY)).collect();
    items.extend((5..9).map(|n| Entry { explained: false, ..entry(n, "vscode-caches", 10, DAY) }));
    show(&f, &items, true);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    assert!(window.all("Restore").is_empty(), "two groups start closed");
    let name = named(Lang::En, "vscode-caches");
    let first = row_of(&window, &name).rect.center();
    window.click_at(first);
    window.draw();
    assert_eq!(window.all("Restore").len(), 5);
}

#[test]
fn in_the_smallest_window_the_delete_button_reached_with_the_keyboard_is_whole_on_screen() {
    let f = Fixture::new("quarantine-delete-focus");
    let items: Vec<Entry> = (0..3).map(|n| entry(n, "vscode-caches", 1, 9 * DAY)).collect();
    show(&f, &items, true);
    let mut window = Window::new(&f, 320.0, 200.0);
    window.draw();
    let label = Lang::En.fmt(Msg::AppDeleteReady, &[("n", "3")]);
    // Round the Tab order twice: the second time the list is scrolled away from the button.
    let mut reached = 0;
    for _ in 0..80 {
        window.key(egui::Key::Tab);
        let button = window.widget(&label).rect;
        if window.focused().is_some_and(|id| (window.rect_of(id).center() - button.center()).length() < 1.0) {
            reached += 1;
            let whole = window.painted.iter().any(|p| p.text == label && p.clip.expand(0.5).contains_rect(button));
            assert!(whole, "{reached}: {button:?}: {:#?}", window.painted);
            if reached == 2 {
                return;
            }
        }
    }
    panic!("the focus reached the delete button {reached} times");
}

// ---------------------------------------------------------------- the lean pattern

/// What Windows says of animations, in place of the system's answer.
fn animate(f: &Fixture, animations: bool) {
    f.core.platform.replace(Some(crate::platform::Settings { animations, contrast: None, software: false }));
}

#[test]
fn a_click_in_the_restore_column_opens_no_row_and_one_beside_it_does() {
    let f = Fixture::new("quarantine-column");
    show(&f, &[entry(0, "vscode-caches", 9, DAY), entry(1, "pip-cache", 1, DAY)], true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let row = row_of(&window, &named(Lang::En, "vscode-caches")).rect;
    let button = window.all("Restore")[0].rect;
    assert!(row.contains_rect(button), "{row:?} {button:?}");
    let gap = 12.0;
    let beside = [
        egui::pos2(button.left() - gap / 2.0 + 1.0, button.center().y),
        egui::pos2(button.right() + gap / 2.0 - 1.0, button.center().y),
        egui::pos2(button.center().x, row.top() + 2.0),
        egui::pos2(button.center().x, row.bottom() - 2.0),
    ];
    for at in beside {
        window.click_at(at);
        window.draw();
        assert!(open_keys(&f).is_empty() && idle(&f), "{at:?}");
    }
    // Pressed in the column and released on the name: nothing either.
    window.pointer(beside[2], true);
    window.pointer(egui::pos2(row.left() + 100.0, row.top() + 2.0), false);
    window.draw();
    assert!(open_keys(&f).is_empty(), "a press in the column opened the row");
    window.click_at(egui::pos2(button.left() - gap, button.center().y));
    window.draw();
    assert_eq!(open_keys(&f).len(), 1, "a click beside the column opens the row");
}

#[test]
fn every_state_has_one_heading_and_no_text_under_14_points_but_paths() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (480.0, 300.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            for state in ["empty", "held", "confirmation"] {
                let f = Fixture::new(&format!("quarantine-lean-{state}-{width}-{}", lang.tag()));
                *f.core.lang.lock().unwrap() = lang;
                let items = match state {
                    "empty" => Vec::new(),
                    _ => vec![entry(0, "vscode-caches", 9, 9 * DAY), entry(1, "vscode-caches", 8, 9 * DAY), entry(2, "pip-cache", 1, DAY)],
                };
                show(&f, &items, false);
                if state == "confirmation" {
                    f.core.start_delete(true);
                    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
                }
                let mut window = Window::new(&f, width, height);
                window.draw();
                let headings = window.widgets.iter().filter(|w| w.role == Role::Heading).count();
                assert_eq!(headings, 1, "{state} {width} {lang:?}: {:#?}", window.widgets);
                // The screen lies between the strip and the navigation.
                let tabs = window.widgets.iter().filter(|w| w.role == Role::Tab);
                let nav = tabs.map(|w| w.rect.top()).fold(height, f32::min);
                let strip = window.widgets.iter().find(|w| w.role == Role::Heading).expect("the title").rect.top();
                for clipped in &window.shapes {
                    let egui::Shape::Text(t) = &clipped.shape else { continue };
                    let at = t.visual_bounding_rect();
                    // Icons are glyphs of their own, and paths are monospace.
                    let icon = t.galley.job.text.chars().any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c));
                    if at.top() < strip || at.bottom() > nav || icon {
                        continue;
                    }
                    for section in &t.galley.job.sections {
                        let font = &section.format.font_id;
                        let small = font.family != egui::FontFamily::Monospace && font.size < 14.0;
                        assert!(!small, "{state} {width} {lang:?}: {} points: {:?}", font.size, t.galley.job.text);
                    }
                }
            }
        }
    }
}

#[test]
fn the_empty_quarantine_stands_in_the_middle_of_the_free_area() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let f = Fixture::new(&format!("quarantine-empty-{width}"));
        show(&f, &[], true);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let area = window.app.quarantine.held.expect("the area").0;
        let button = window.widget(Lang::En.t(Msg::AppHeldEmptyGo)).rect;
        let title = window.widget(Lang::En.t(Msg::AppHeldEmpty)).rect;
        let side = if height >= 600.0 { 72.0 } else { 52.0 };
        let tile = window.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if (r.rect.width() - side).abs() < 0.5 && (r.rect.height() - side).abs() < 0.5 => Some(r.rect),
            _ => None,
        });
        let tile = tile.expect("the icon tile");
        let (above, below) = (tile.top() - area.top(), area.bottom() - button.bottom());
        assert!((above - below).abs() <= 2.0, "{width}: {above} above, {below} below");
        for at in [tile, title, button] {
            assert!((at.center().x - area.center().x).abs() <= 2.0, "{width}: {at:?} {area:?}");
        }
    }
}

#[test]
fn a_confirmation_reports_exactly_what_it_paints_of_every_item_and_its_row() {
    for width in [1120.0, 640.0, 320.0] {
        let f = Fixture::new(&format!("quarantine-covers-{width}"));
        let items = [entry(0, "vscode-caches", 9, 9 * DAY), entry(1, "vscode-caches", 8, 9 * DAY), entry(2, "pip-cache", 1, 9 * DAY)];
        show(&f, &items, true);
        f.core.start_delete(false);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        let listed = f.core.shared.lock().unwrap().quarantine.confirm.as_ref().unwrap().items.clone();
        let mut window = Window::new(&f, width, 1400.0);
        window.draw();
        let reported = window.app.quarantine.reported.clone();
        assert_eq!(reported.len(), 2 * listed.len());
        for (i, e) in listed.iter().enumerate() {
            let group = e.rule_id == "vscode-caches";
            let sum = if group { 17 * MIB } else { e.bytes_on_disk };
            let head = reported.iter().find(|r| (r.0, r.1) == (i, 1)).expect("the head").2;
            let line = reported.iter().find(|r| (r.0, r.1) == (i, 0)).expect("the line").2;
            let inside = |rect: egui::Rect, text: &str| {
                window.painted.iter().any(|p| p.text == text && rect.expand(1.0).contains_rect(p.ink))
            };
            let mut head_says = vec![named(Lang::En, &e.rule_id), fmt::bytes(Lang::En, sum)];
            if group {
                head_says.push("2 folders".to_string());
            }
            for text in &head_says {
                assert!(inside(head, text), "{width} {i}: {text} not in the head {head:?}: {:#?}", window.painted);
            }
            let size = fmt::bytes(Lang::En, e.bytes_on_disk);
            // A row of several says each item's size on its line; a single one, in the head alone.
            let on_line: Vec<String> = if group { vec![e.original.clone(), size.clone()] } else { vec![e.original.clone()] };
            for text in &on_line {
                assert!(inside(line, text), "{width} {i}: {text} not in the line {line:?}: {:#?}", window.painted);
            }
            if !group {
                assert_eq!(window.painted.iter().filter(|p| p.text == size).count(), 1, "{width} {i}: {:#?}", window.painted);
                // Under the name, where other rows have their sentence.
                let at = |text: &str| window.painted.iter().find(|p| p.text == text && rect_of_item(head, line).contains(p.ink.center()));
                let (name, path) = (at(&head_says[0]).expect("the name").ink, at(&e.original).expect("the path").ink);
                assert!((name.left() - path.left()).abs() <= 2.0 && path.top() >= name.bottom() - 1.0, "{width}: {name:?} {path:?}");
            }
            assert!(!head.expand(-1.0).intersects(line), "{width}: {head:?} {line:?}");
        }
    }
    // In a small window the name of an item of no known rule and its end are two texts.
    for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("quarantine-covers-end-{width}"));
        show(&f, &[entry(0, "demo-unknown", 9, 9 * DAY)], true);
        f.core.start_delete(false);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        let mut window = Window::new(&f, width, height);
        window.draw();
        let texts = [format!("{}:", Lang::En.t(Msg::ItemNameUnknown)), "demo-demo-unknown-00".to_string()];
        // Scrolled a step at a time until both are painted.
        for _ in 0..40 {
            if texts.iter().all(|t| window.painted.iter().any(|p| &p.text == t)) {
                break;
            }
            window.key(egui::Key::ArrowDown);
        }
        let reported = window.app.quarantine.reported.clone();
        let head = reported.iter().find(|r| (r.0, r.1) == (0, 1)).expect("the head").2;
        for text in &texts {
            let inside = window.painted.iter().any(|p| &p.text == text && head.expand(1.0).contains_rect(p.ink));
            assert!(inside, "{width}: {text} not in the head {head:?}: {:#?}", window.painted);
        }
    }
}

/// What an item's two rectangles cover together.
fn rect_of_item(head: egui::Rect, line: egui::Rect) -> egui::Rect {
    head.union(line)
}

#[test]
fn a_row_head_shown_in_half_keeps_its_items_unseen() {
    let f = Fixture::new("quarantine-half-head");
    // Enough rows above the group for the cut window to stay a large one.
    let mut items: Vec<Entry> = (0..8).map(|n| entry(n, "demo-unknown", 50, 9 * DAY)).collect();
    items.extend((8..10).map(|n| entry(n, "vscode-caches", 1, 9 * DAY)));
    show(&f, &items, true);
    f.core.start_delete(false);
    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
    let unseen = || f.core.shared.lock().unwrap().quarantine.confirm.as_ref().expect("open").seen.unseen();
    let mut window = Window::new(&f, 1120.0, 2400.0);
    window.focused = false;
    window.draw();
    let group = named(Lang::En, "vscode-caches");
    let head = |window: &Window| window.painted.iter().find(|p| p.text == group).expect("the group's head").ink;
    let under = window.size.y - window.app.confirm_visible().bottom();
    window.size.y = (head(&window).center().y + under).round();
    window.draw();
    window.focused = true;
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.draw();
    assert_eq!(unseen(), 2, "both items of the row whose head is cut");
    let yes = Lang::En.t(Msg::AppDeleteHello);
    assert!(window.widget(yes).disabled);
    window.key(egui::Key::End);
    assert_eq!(unseen(), 0);
    f.core.fake.advance(Duration::from_millis(500));
    window.draw();
    assert!(!window.widget(yes).disabled);
}

#[test]
fn a_click_on_restore_while_the_rows_come_in_does_nothing() {
    let f = Fixture::new("quarantine-entering");
    let items: Vec<Entry> = (0..12).map(|n| entry(n, "demo-unknown", 12 - n as u64, DAY)).collect();
    show(&f, &items, false);
    animate(&f, true);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.frame(Vec::new());
    for _ in 0..4 {
        window.frame(Vec::new());
    }
    f.core.fake.advance(Duration::from_millis(500));
    let at = window.all("Restore")[9].rect.center();
    window.pointer(at, true);
    window.pointer(at, false);
    assert!(idle(&f), "a click while the rows came in counted");
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.click_at(window.all("Restore")[9].rect.center());
    until("the click to count", || !idle(&f));
}

#[test]
fn the_ring_travels_after_the_act_is_done_and_not_without_motion() {
    for animations in [true, false] {
        let f = Fixture::new(&format!("quarantine-travel-{animations}"));
        show(&f, &[entry(0, "vscode-caches", 9, DAY), entry(1, "pip-cache", 1, DAY)], true);
        animate(&f, animations);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        assert_eq!(window.frame(Vec::new()), Duration::MAX);
        // As a restore leaves it: the list without the item, and the result.
        std::fs::write(f.data.join("quarantine").join("index.json"), serde_json::to_vec(&[entry(1, "pip-cache", 1, DAY)]).unwrap()).unwrap();
        f.core.shared.lock().unwrap().quarantine.test_changed(&f.data, Change::Restored("demo".into()));
        let delay = window.frame(Vec::new());
        assert_eq!(window.all("Restore").len(), 1, "the list is final from the first frame");
        assert_eq!(delay != Duration::MAX, animations, "{delay:?}");
        window.draw();
        assert_eq!(window.frame(Vec::new()), Duration::MAX, "at rest");
    }
}

#[test]
fn the_keyboard_reaches_every_row_and_button_in_small_windows() {
    for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("quarantine-reach-{width}"));
        let items: Vec<Entry> = (0..4).map(|n| entry(n, "demo-unknown", 4 - n as u64, 9 * DAY)).collect();
        show(&f, &items, true);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let wanted: Vec<String> = window.widgets.iter().filter(|w| w.text.starts_with("Unknown item")).map(|w| w.text.clone()).collect();
        assert_eq!(wanted.len(), 4);
        let mut reached = std::collections::BTreeSet::new();
        for _ in 0..60 {
            window.key(egui::Key::Tab);
            let Some(id) = window.focused() else { continue };
            let at = window.rect_of(id).center();
            for w in window.widgets.iter().filter(|w| w.role == Role::Button && (w.rect.center() - at).length() < 1.0) {
                reached.insert(w.text.clone());
            }
        }
        for text in wanted.iter().map(String::as_str).chain(["Restore", "Delete 4 items…"]) {
            assert!(reached.contains(text), "{width}: {text} never focused: {reached:?}");
        }
    }
}

/// What one row is painted as, from the left and the top of its rectangle: the name, the
/// sentence's left and top, the size's top and its right from the row's right, the chevron's
/// centre the same way, the tile, and the row's height.
fn measures(window: &Window, name: &str, sentence: &str, size: &str, tile_side: f32) -> Vec<(&'static str, f32)> {
    let row = row_of_any(window, name);
    let painted = |text: &str| {
        let found = window.painted.iter().find(|p| p.text == text && row.expand(1.0).contains(p.ink.center()));
        found.unwrap_or_else(|| panic!("no {text:?} in {row:?}: {:#?}", window.painted)).ink
    };
    let (name, sentence, size) = (painted(name), painted(sentence), painted(size));
    let chevron = painted(&Icon::ChevronRight.glyph().to_string());
    let mut out = vec![
        ("name left", name.left() - row.left()),
        ("name top", name.top() - row.top()),
        ("sentence left", sentence.left() - row.left()),
        ("size top", size.top() - row.top()),
        ("chevron from the right", row.right() - chevron.center().x),
        ("chevron top", chevron.center().y - row.top()),
        ("height", row.height()),
    ];
    if tile_side > 0.0 {
        let tile = window.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if (r.rect.width() - tile_side).abs() < 0.5 && (r.rect.height() - tile_side).abs() < 0.5 => {
                Some(r.rect).filter(|t| row.expand(1.0).contains_rect(*t))
            }
            _ => None,
        });
        let tile = tile.expect("the tile");
        out.extend([("tile left", tile.left() - row.left()), ("tile top", tile.top() - row.top())]);
    }
    out
}

fn row_of_any(window: &Window, name: &str) -> egui::Rect {
    let row = window.widgets.iter().find(|w| w.role == Role::Button && w.text.starts_with(name));
    row.unwrap_or_else(|| panic!("no row {name:?} in {:#?}", window.widgets)).rect
}

#[test]
fn a_row_is_measured_as_the_row_of_a_list_at_every_density() {
    for (width, height, tile) in [(1120.0, 1000.0, 48.0), (640.0, 1400.0, 38.0), (440.0, 1400.0, 0.0)] {
        let f = Fixture::new(&format!("quarantine-measures-{width}"));
        let name = named(Lang::En, "vscode-caches");
        // The row of a drafted plan.
        let mut items = f.long_plan(1).items;
        items[0].rule_id = "vscode-caches".into();
        (items[0].bytes_on_disk, items[0].expected_freed_bytes) = (MIB, MIB);
        let draft = wdc_core::plan::Draft { plan: wdc_core::plan::Plan::new(items, 0), not_included: vec![] };
        f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(draft)));
        f.core.set_view(View::Plan);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let line = item_words(Lang::En, "vscode-caches").expect("a known rule").1;
        let size = fmt::bytes(Lang::En, MIB);
        let listed = measures(&window, &name, &line, &size, tile);
        // The row of what is held.
        show(&f, &[entry(0, "vscode-caches", 1, DAY)], true);
        window.draw();
        let held = measures(&window, &name, "1 day here", &size, tile);
        for ((what, a), (_, b)) in listed.iter().zip(&held) {
            assert!((a - b).abs() <= 1.0, "{width}: {what}: {a} under a request, {b} here");
        }
    }
}

#[test]
fn up_and_down_leave_the_focus_on_a_row() {
    let f = Fixture::new("quarantine-row-arrows");
    show(&f, &[entry(0, "vscode-caches", 9, DAY), entry(1, "pip-cache", 1, DAY)], true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let id = window.tab_to(row_of(&window, &named(Lang::En, "vscode-caches")).rect.center());
    for key in [egui::Key::ArrowDown, egui::Key::ArrowUp] {
        window.key(key);
        assert_eq!(window.focused(), Some(id), "{key:?} left the row");
    }
}

// ---------------------------------------------------------------- after the review

/// Scrolls from the top until this text is painted whole where it shows.
fn whole_on_screen(window: &mut Window, text: &str) -> bool {
    let at = egui::pos2(window.size.x / 2.0, window.size.y * 0.55);
    let scroll = |window: &mut Window, by: f32| {
        let (unit, phase, source) = (egui::MouseWheelUnit::Point, egui::TouchPhase::Move, egui::MouseWheelSource::Wheel);
        let delta = egui::vec2(0.0, by);
        window.frame(vec![egui::Event::PointerMoved(at), egui::Event::MouseWheel { unit, delta, modifiers: Default::default(), phase, source }]);
        window.draw();
    };
    scroll(window, 10_000.0);
    for _ in 0..200 {
        if window.painted.iter().any(|p| p.text == text && p.clip.expand(0.5).contains_rect(p.ink)) {
            return true;
        }
        scroll(window, -10.0);
    }
    false
}

/// Shows this result on the screen over these entries.
fn result(f: &Fixture, change: Change) {
    f.core.shared.lock().unwrap().quarantine.test_changed(&f.data, change);
}

const LONG: &str = r"C:\Users\demo\AppData\Roaming\Code\a-rather-long-folder-name-for-a-demonstration\and-another-one-under-it\cache";

#[test]
fn every_line_of_a_result_on_the_empty_page_can_be_brought_on_screen() {
    for (width, height) in [(640.0, 400.0), (480.0, 300.0), (320.0, 200.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("quarantine-empty-scroll-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            show(&f, &[], true);
            let mut window = Window::new(&f, width, height);
            let left = (0..6).map(|n| (format!(r"{LONG}-{n}"), Left::NotAsListed)).collect();
            let failed = Change::Deleted { deleted: 0, bytes: 0, left };
            let refused = Change::RestoreRefused(RestoreRefusal::OriginalExists { original: LONG.into(), stored: format!("{LONG}-held") });
            for change in [failed, refused] {
                let mut texts = change.details(lang);
                match &change {
                    Change::RestoreRefused(RestoreRefusal::OriginalExists { original, stored }) => {
                        let said = [Msg::AppExistsAgainAny, Msg::AppExistsAgainOld, Msg::AppExistsAgainHeld, Msg::AppExistsAgainDo];
                        texts.extend(said.map(|m| lang.t(m).to_string()));
                        texts.extend([original.clone(), stored.clone()]);
                    }
                    _ => texts.push(change.text(lang)),
                }
                result(&f, change);
                window.draw();
                for text in texts {
                    assert!(whole_on_screen(&mut window, &text), "{width} {lang:?}: {text:?}: {:#?}", window.painted);
                }
            }
        }
    }
}

/// The accessible descriptions of the Restore buttons.
fn descriptions(f: &Fixture, window: &mut Window, lang: Lang) -> Vec<String> {
    let all = nodes(f, window);
    let restore = all.iter().filter(|n| n.label() == Some(lang.t(Msg::AppRestore)));
    let mut said: Vec<String> = restore.filter_map(|n| n.description().map(str::to_string)).collect();
    said.sort();
    said
}

#[test]
fn restore_is_described_by_the_name_with_its_end() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("quarantine-described-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        show(&f, &[entry(0, "demo-unknown", 2, DAY), entry(1, "demo-unknown", 1, DAY)], true);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let unknown = lang.t(Msg::ItemNameUnknown);
        let expected = [format!("{unknown}: demo-demo-unknown-00"), format!("{unknown}: demo-demo-unknown-01")];
        assert_eq!(descriptions(&f, &mut window, lang), expected);
    }
}

#[test]
fn two_single_items_of_one_rule_in_two_sections_are_told_apart() {
    let waits = Entry { explained: false, ..entry(1, "vscode-caches", 1, DAY) };
    let items = [entry(0, "vscode-caches", 2, 9 * DAY), waits];
    let [may, waiting] = arrange(&items, Lang::En, now());
    let ends = [may.rows[0].end.as_deref(), waiting.rows[0].end.as_deref()];
    assert_eq!(ends, [Some("demo-vscode-caches-00"), Some("demo-vscode-caches-01")]);
    let f = Fixture::new("quarantine-sections-apart");
    show(&f, &items, true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let name = named(Lang::En, "vscode-caches");
    let expected = [format!("{name}: demo-vscode-caches-00"), format!("{name}: demo-vscode-caches-01")];
    assert_eq!(descriptions(&f, &mut window, Lang::En), expected);
    for said in &expected {
        assert!(window.painted.iter().any(|p| &p.text == said), "{said}: {:#?}", window.painted);
    }
}

/// The highest painted text that is `text`.
fn painted(window: &Window, text: &str) -> egui::Rect {
    let found = window.painted.iter().filter(|p| p.text == text).map(|p| p.ink).min_by(|a, b| a.top().total_cmp(&b.top()));
    found.unwrap_or_else(|| panic!("{text:?} is not painted: {:#?}", window.painted))
}

fn glyph(window: &Window, icon: Icon) -> egui::Rect {
    painted(window, &icon.glyph().to_string())
}

#[test]
fn the_size_restore_and_chevron_of_a_row_share_the_names_centre_line() {
    for (width, height) in [(1120.0, 1000.0), (640.0, 1400.0), (440.0, 1400.0)] {
        let f = Fixture::new(&format!("quarantine-level-{width}"));
        show(&f, &[entry(0, "vscode-caches", 1, DAY)], true);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let chevron = glyph(&window, Icon::ChevronRight).center().y;
        // The row's own size: the one furthest right, not the ring's or the title's.
        let sizes = window.painted.iter().filter(|p| p.text == fmt::bytes(Lang::En, MIB)).map(|p| p.ink);
        let size = sizes.max_by(|a, b| a.right().total_cmp(&b.right())).expect("the size");
        let button = window.all("Restore")[0].rect.center().y;
        assert!((size.center().y - chevron).abs() <= 1.5, "{width}: size {size:?}, chevron {chevron}");
        assert!((button - chevron).abs() <= 1.0, "{width}: button {button}, chevron {chevron}");
    }
    // In an opened folder's line: the first line of its path.
    let f = Fixture::new("quarantine-level-folder");
    // A path of one line.
    let short = Entry { original: r"C:\demo\one".into(), ..entry(0, "vscode-caches", 9, DAY) };
    show(&f, &[short.clone(), entry(1, "vscode-caches", 1, DAY)], true);
    let mut window = Window::new(&f, 1120.0, 1000.0);
    window.draw();
    window.click_at(row_of(&window, &named(Lang::En, "vscode-caches")).rect.center());
    window.draw();
    let path = painted(&window, &short.original).center().y;
    let size = painted(&window, &fmt::bytes(Lang::En, 9 * MIB)).center().y;
    let button = window.all("Restore")[0].rect.center().y;
    assert!((size - button).abs() <= 1.5 && (path - button).abs() <= 2.5, "path {path}, size {size}, button {button}");
}

#[test]
fn an_opened_row_of_several_says_once_how_long_they_are_here() {
    let week = quarantine::PURGE_AFTER_SECS;
    let count = |window: &Window, text: &str| window.painted.iter().filter(|p| p.text == text).count();
    let here = [
        ((9 * DAY, 12 * DAY), "Here for 9 to 12 days", "Aqui há de 9 a 12 dias"),
        ((60, 3 * DAY + 60), "Here for up to 3 days", "Aqui há até 3 dias"),
        ((60, DAY + 60), "Here for up to 1 day", "Aqui há até 1 dia"),
        ((60, 120), "Less than 1 day here", "Aqui há menos de 1 dia"),
        ((8 * DAY, 8 * DAY), "8 days here", "Aqui há 8 dias"),
    ];
    for (n, ((a, b), en, pt)) in here.into_iter().enumerate() {
        for (lang, said) in [(Lang::En, en), (Lang::PtBr, pt)] {
            let f = Fixture::new(&format!("quarantine-once-{n}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            show(&f, &[entry(0, "vscode-caches", 9, a), entry(1, "vscode-caches", 8, b)], true);
            let mut window = Window::new(&f, 1120.0, 1000.0);
            window.draw();
            window.click_at(row_of(&window, &named(lang, "vscode-caches")).rect.center());
            window.draw();
            assert_eq!(count(&window, said), 1, "{lang:?}: {said}: {:#?}", window.painted);
        }
    }
    // Waiting, all with the same days left: the closed row said it.
    let f = Fixture::new("quarantine-once-same");
    let young = |n| Entry { explained: false, ..entry(n, "vscode-caches", 1, DAY + 60) };
    show(&f, &[young(0), young(1)], true);
    let mut window = Window::new(&f, 1120.0, 1000.0);
    window.draw();
    window.click_at(row_of(&window, &named(Lang::En, "vscode-caches")).rect.center());
    window.draw();
    assert_eq!(count(&window, "1 day here"), 1);
    assert_eq!(count(&window, "6 days left"), 0, "{:#?}", window.painted);
    assert_eq!(week, 7 * DAY);
    // With different days left, each folder says its own: beside the size, else under the path.
    for (width, height, beside) in [(1120.0, 1000.0, true), (320.0, 1400.0, false)] {
        let f = Fixture::new(&format!("quarantine-once-differ-{width}"));
        // A path that leaves room for the days beside it, and one that does not.
        let folder = if beside { r"C:\demo" } else { r"C:\Users\demo\AppData\Roaming\Code\a-demo-cache" };
        let at = |n, age| Entry { explained: false, original: format!(r"{folder}\{n}"), ..entry(n, "vscode-caches", 9 - n as u64, age) };
        show(&f, &[at(0, DAY + 60), at(1, week - 60)], true);
        let mut window = Window::new(&f, width, height);
        window.draw();
        window.click_at(row_of(&window, &named(Lang::En, "vscode-caches")).rect.center());
        window.draw();
        assert_eq!((count(&window, "6 days left"), count(&window, "1 day left")), (1, 1), "{:#?}", window.painted);
        assert_eq!(count(&window, "Here for 1 to 6 days"), 1, "{:#?}", window.painted);
        let days = painted(&window, "6 days left");
        let size = painted(&window, &fmt::bytes(Lang::En, 9 * MIB));
        let path = painted(&window, &at(0, DAY).original);
        if beside {
            assert!((days.center().y - size.center().y).abs() <= 2.0 && days.right() < size.left(), "{days:?} {size:?}");
        } else {
            assert!(days.top() >= path.bottom() - 1.0, "{days:?} {path:?}");
        }
    }
}

#[test]
fn a_result_line_has_the_air_of_a_section_heading() {
    let f = Fixture::new("quarantine-result-air");
    let waits = Entry { explained: false, ..entry(1, "pip-cache", 1, DAY) };
    show(&f, &[entry(0, "vscode-caches", 9, 9 * DAY), waits], true);
    result(&f, Change::NotAsListed);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let button = window.widget(Lang::En.t(Msg::AppDeleteReadyOne)).rect;
    let line = window.widget(&Change::NotAsListed.text(Lang::En)).rect;
    let above_line = line.top() - button.bottom();
    let row = row_of(&window, &named(Lang::En, "vscode-caches")).rect;
    let heading = window.widget(&Lang::En.fmt(Msg::AppSectionWaiting, &[("size", &fmt::bytes(Lang::En, MIB))])).rect;
    let above_heading = heading.top() - row.bottom();
    assert!((above_line - above_heading).abs() <= 1.0, "{above_line} above the result, {above_heading} above a heading");
}

#[test]
fn a_refusal_has_each_path_beside_its_label_where_both_fit() {
    for (width, height, beside) in [(1120.0, 720.0, true), (320.0, 1400.0, false)] {
        let f = Fixture::new(&format!("quarantine-refusal-lean-{width}"));
        show(&f, &[entry(0, "vscode-caches", 1, DAY)], true);
        let (original, stored) = (r"C:\demo\the-old-place\of-a-cache\cache".to_string(), r"C:\demo\the-quarantine\of-a-cache\cache".to_string());
        result(&f, Change::RestoreRefused(RestoreRefusal::OriginalExists { original: original.clone(), stored: stored.clone() }));
        let mut window = Window::new(&f, width, height);
        window.draw();
        for (label, path) in [(Msg::AppExistsAgainOld, &original), (Msg::AppExistsAgainHeld, &stored)] {
            let (label, path) = (painted(&window, Lang::En.t(label)), painted(&window, path));
            if beside {
                assert!((label.center().y - path.center().y).abs() <= 4.0 && path.left() > label.right(), "{label:?} {path:?}");
            } else {
                assert!(path.top() >= label.bottom() - 1.0, "{label:?} {path:?}");
            }
        }
    }
}

#[test]
fn the_confirmations_icon_stands_on_the_middle_of_the_titles_capitals() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let f = Fixture::new(&format!("quarantine-title-icon-{width}"));
        show(&f, &[entry(0, "vscode-caches", 1, 9 * DAY)], true);
        f.core.start_delete(false);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        let mut window = Window::new(&f, width, height);
        window.draw();
        let title = Lang::En.fmt(Msg::AppConfirmDelete, &[("size", &fmt::bytes(Lang::En, MIB))]);
        let at = window.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == title => Some(t.pos.y),
            _ => None,
        });
        let d = Density::of(width, height);
        let painter = f.core.context().debug_painter();
        let level = at.expect("the title") + cap_middle(&painter, Text::Head.font(d));
        let icon = glyph(&window, Icon::Trash).center().y;
        assert!((icon - level).abs() <= 1.5, "{width}: icon {icon}, capitals {level}");
    }
}

#[test]
fn two_entries_of_one_id_open_apart() {
    // They differ by their stored paths.
    let f = Fixture::new("quarantine-one-id");
    let other = Entry { id: "demo-0".into(), ..entry(1, "pip-cache", 1, DAY) };
    show(&f, &[entry(0, "vscode-caches", 9, DAY), other], true);
    let mut window = Window::new(&f, 1120.0, 1000.0);
    window.draw();
    window.click_at(row_of(&window, &named(Lang::En, "vscode-caches")).rect.center());
    window.draw();
    let open: Vec<bool> = window.widgets.iter().filter_map(|w| w.expanded).collect();
    assert_eq!(open.iter().filter(|o| **o).count(), 1, "{:#?}", window.widgets);
}

#[test]
fn a_press_or_a_release_in_the_restore_column_alone_opens_no_row() {
    let f = Fixture::new("quarantine-column-drag");
    show(&f, &[entry(0, "vscode-caches", 9, DAY)], true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let button = window.all("Restore")[0].rect;
    let at = |left: f32| egui::pos2(button.left() - left, button.center().y);
    // 5 points left of the button is in its column, 8 points is not; 3 apart is one click.
    for (press, release) in [(5.0, 8.0), (8.0, 5.0)] {
        window.frame(vec![egui::Event::PointerMoved(at(press))]);
        window.pointer(at(press), true);
        window.pointer(at(release), false);
        window.draw();
        assert!(open_keys(&f).is_empty() && idle(&f), "pressed {press}, released {release} left of the button");
        window.wait(1.0);
    }
    window.click_at(at(8.0));
    window.draw();
    assert_eq!(open_keys(&f).len(), 1, "a click beside the column opens the row");
}

#[test]
fn what_frees_less_than_its_size_is_still_named_by_its_size_on_disk() {
    let f = Fixture::new("quarantine-frees-less");
    let less = |n, mib| Entry { expected_freed_bytes: MIB, ..entry(n, "vscode-caches", mib, 9 * DAY) };
    show(&f, &[less(0, 9), less(1, 8)], true);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    let size = fmt::bytes(Lang::En, 17 * MIB);
    let heading = Lang::En.fmt(Msg::AppSectionNow, &[("size", &size)]);
    assert!(window.widgets.iter().any(|w| w.text == heading), "{heading}: {:#?}", window.widgets);
    f.core.start_delete(true);
    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
    window.draw();
    let title = Lang::En.fmt(Msg::AppConfirmDelete, &[("size", &size)]);
    assert!(window.widgets.iter().any(|w| w.text == title), "{title}: {:#?}", window.widgets);
    let frees = Lang::En.fmt(Msg::ItemFreesUpTo, &[("bytes", &fmt::bytes(Lang::En, 2 * MIB))]);
    assert!(window.shows(&format!("{frees}.")), "{frees}: {:#?}", window.widgets);
    window.open_details(Lang::En);
    let act = Act::DeleteHeld { items: 2, bytes: 17 * MIB }.text(Lang::En);
    let asks = Lang::En.fmt(Msg::AppHelloWillShow, &[("act", &act)]);
    assert!(window.shows(&asks), "{asks}: {:#?}", window.widgets);
}

#[test]
fn what_windows_hello_will_show_stands_under_details() {
    let f = Fixture::new("quarantine-hello-words");
    show(&f, &[entry(0, "vscode-caches", 9, 9 * DAY)], true);
    f.core.start_delete(false);
    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    let act = Act::DeleteHeld { items: 1, bytes: 9 * MIB }.text(Lang::En);
    let asks = Lang::En.fmt(Msg::AppHelloWillShow, &[("act", &act)]);
    assert!(!window.shows(&asks), "closed at first");
    window.open_details(Lang::En);
    assert!(window.shows(&asks), "{asks}: {:#?}", window.widgets);
}

#[test]
fn a_waiting_row_says_once_opened_why_it_waits() {
    let f = Fixture::new("quarantine-why-waits");
    let unseen = |n| Entry { explained: false, ..entry(n, "vscode-caches", 9, DAY) };
    show(&f, &[unseen(0), unseen(1), entry(2, "demo-unknown", 1, DAY)], true);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    let some = Lang::En.fmt(Msg::AppWaitsUnseenSome, &[("n", "2")]);
    let always = Lang::En.t(Msg::AppWaitsAlways);
    for (row, said, unsaid) in [(named(Lang::En, "vscode-caches"), some.as_str(), always), (Lang::En.t(Msg::ItemNameUnknown).to_string(), always, some.as_str())] {
        window.click_at(row_of(&window, &row).rect.center());
        window.draw();
        assert!(window.shows(said) && !window.shows(unsaid), "{row}: {:#?}", window.widgets);
        window.click_at(row_of(&window, &row).rect.center());
        window.draw();
        assert!(!window.shows(said), "{row} closed");
    }
}

#[test]
fn the_lines_of_what_was_not_deleted_stand_on_the_page_held_or_empty() {
    for items in [vec![entry(0, "vscode-caches", 9, DAY)], Vec::new()] {
        let f = Fixture::new(&format!("quarantine-left-{}", items.len()));
        show(&f, &items, true);
        let change = Change::Deleted { deleted: 1, bytes: MIB, left: vec![(r"C:\demo\one".into(), Left::NotAsListed)] };
        result(&f, change.clone());
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let line = &change.details(Lang::En)[0];
        assert!(window.painted.iter().any(|p| &p.text == line), "{} held: {:#?}", items.len(), window.painted);
    }
}

#[test]
fn the_ring_does_not_travel_for_a_list_that_changed_by_itself() {
    let f = Fixture::new("quarantine-travel-itself");
    show(&f, &[entry(0, "vscode-caches", 9, DAY), entry(1, "pip-cache", 1, DAY)], true);
    result(&f, Change::Restored("demo".into()));
    animate(&f, true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.draw();
    std::fs::write(f.data.join("quarantine").join("index.json"), serde_json::to_vec(&[entry(1, "pip-cache", 1, DAY)]).unwrap()).unwrap();
    f.core.refresh_quarantine();
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert_eq!(window.all("Restore").len(), 1);
    assert_eq!(window.frame(Vec::new()), Duration::MAX, "the ring moved");
}

#[test]
fn the_seven_day_bar_has_a_step_lit_for_each_day_passed() {
    let f = Fixture::new("quarantine-steps");
    // Not explained: it waits.
    show(&f, &[Entry { explained: false, ..entry(0, "vscode-caches", 1, 2 * DAY + 60) }], true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let amber = window.ink(&Icon::Code.glyph().to_string());
    let steps: Vec<bool> = window
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Rect(r) if (r.rect.height() - 6.0).abs() < 0.1 && r.rect.width() < 20.0 => Some(r.fill == amber),
            _ => None,
        })
        .collect();
    assert_eq!(steps, [true, true, false, false, false, false, false]);
}

// ---------------------------------------------------------------- the keys

/// Whether this text is painted whole where it shows.
fn painted_whole(window: &Window, text: &str) -> bool {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
    window.painted.iter().any(|p| p.text == text && p.clip.intersect(screen).expand(0.5).contains_rect(p.ink))
}

/// Presses `key` until `text` is painted whole.
fn brought_by(window: &mut Window, key: egui::Key, text: &str) -> bool {
    (0..60).any(|_| {
        let there = painted_whole(window, text);
        if !there {
            window.key(key);
        }
        there
    })
}

/// How far the held list stands after `key`.
fn after(window: &mut Window, key: egui::Key) -> f32 {
    window.key(key);
    window.app.quarantine.place.offset
}

/// The first row focused and opened by the keyboard.
fn open_first_by_keys(window: &mut Window, name: &str) -> egui::Id {
    // Tab brings it into view, so it is looked for where it is after each press.
    for _ in 0..10 {
        window.key(egui::Key::Tab);
        let at = row_of(window, name).rect.center();
        // The row spans the list: a navigation button over where the row is out of view is not it.
        let wide = window.size.x / 2.0;
        if let Some(id) = window.focused().filter(|id| window.rect_of(*id).contains(at) && window.rect_of(*id).width() > wide) {
            window.key(egui::Key::Enter);
            return id;
        }
    }
    panic!("the focus never reached {name:?}");
}

#[test]
fn keys_alone_bring_the_end_of_an_opened_row_on_screen() {
    for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("quarantine-keys-row-{width}"));
        show(&f, &two_rules(6, 1), false);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let row = open_first_by_keys(&mut window, &named(Lang::En, "vscode-caches"));
        // The last line the row opens: the one folder all its copies are kept in.
        let last = r"C:\Users\demo\AppData\Local\WinDevCleaner\quarantine".to_string();
        assert!(!painted_whole(&window, &last), "{width}: nothing to scroll to");
        for key in [egui::Key::ArrowDown, egui::Key::PageDown] {
            window.key(egui::Key::Home);
            assert_eq!(window.app.quarantine.place.offset, 0.0, "{width} {key:?}: Home");
            let brought = brought_by(&mut window, key, &last);
            assert!(brought, "{width} {key:?}: {last:?} never whole: {:#?}", window.painted);
            assert_eq!(window.focused(), Some(row), "{width} {key:?} left the row");
        }
        // Each key by its step.
        let end = after(&mut window, egui::Key::End);
        let home = after(&mut window, egui::Key::Home);
        let down = after(&mut window, egui::Key::ArrowDown);
        let up = after(&mut window, egui::Key::ArrowUp);
        assert_eq!((home, down, up), (0.0, 30.0_f32.min(end), 0.0), "{width}");
        let page = after(&mut window, egui::Key::PageDown);
        let view = window.app.quarantine.held.expect("the list").0.height();
        assert!((page - (view * 0.8).min(end)).abs() <= 1.0, "{width}: {page} of {view}");
        assert_eq!(after(&mut window, egui::Key::PageUp), 0.0, "{width}");
    }
}

#[test]
fn keys_scroll_from_a_focused_restore_button() {
    for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("quarantine-keys-button-{width}"));
        show(&f, &two_rules(6, 1), true);
        let mut window = Window::new(&f, width, height);
        window.draw();
        open_first_by_keys(&mut window, &named(Lang::En, "vscode-caches"));
        window.key(egui::Key::Tab);
        let button = window.focused().expect("the Restore button");
        assert!(window.all("Restore").iter().any(|w| w.rect.contains(window.rect_of(button).center())), "{width}");
        let last = r"C:\Users\demo\AppData\Local\WinDevCleaner\quarantine";
        let brought = brought_by(&mut window, egui::Key::ArrowDown, last);
        assert!(brought, "{width}: {:#?}", window.painted);
        assert_eq!(window.focused(), Some(button), "{width}: an arrow left the button");
    }
}

#[test]
fn keys_alone_bring_the_last_result_line_of_the_empty_page_on_screen() {
    for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("quarantine-keys-empty-{width}"));
        show(&f, &[], true);
        let mut window = Window::new(&f, width, height);
        window.draw();
        let left = (0..6).map(|n| (format!(r"{LONG}-{n}"), Left::NotAsListed)).collect();
        let change = Change::Deleted { deleted: 0, bytes: 0, left };
        let last = change.details(Lang::En).pop().expect("a line for each");
        result(&f, change);
        window.draw();
        assert!(!painted_whole(&window, &last), "{width}: nothing to scroll to");
        for key in [egui::Key::ArrowDown, egui::Key::PageDown, egui::Key::End] {
            window.key(egui::Key::Home);
            assert!(!painted_whole(&window, &last), "{width} {key:?}: Home");
            let brought = brought_by(&mut window, key, &last);
            assert!(brought, "{width} {key:?}: {last:?} never whole: {:#?}", window.painted);
        }
        for key in [egui::Key::ArrowUp, egui::Key::PageUp] {
            window.key(egui::Key::End);
            let title = Lang::En.t(Msg::AppHeldEmpty);
            assert!(brought_by(&mut window, key, title), "{width} {key:?}: {:#?}", window.painted);
        }
    }
}

#[test]
fn a_change_scrolls_to_the_top_over_a_key() {
    let f = Fixture::new("quarantine-keys-change");
    show(&f, &[entry(0, "vscode-caches", 9, DAY), entry(1, "pip-cache", 1, DAY)], true);
    let mut window = Window::new(&f, 320.0, 200.0);
    window.draw();
    assert!(after(&mut window, egui::Key::End) > 0.0);
    result(&f, Change::NothingToDelete);
    let key = egui::Event::Key { key: egui::Key::End, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    window.frame(vec![key]);
    assert_eq!(window.app.quarantine.place.offset, 0.0);
}

#[test]
fn a_restore_that_a_key_moved_under_a_still_pointer_waits_again() {
    let f = Fixture::new("quarantine-keys-still");
    let items: Vec<Entry> = (0..8).map(|n| entry(n, "demo-unknown", 20 - n as u64, DAY)).collect();
    show(&f, &items, false);
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    // The pointer rests over no button, where the second one stands one arrow step later. A whole
    // step keeps the buttons' places in the list, so that only the list has moved.
    let at = window.all("Restore")[1].rect.center() - egui::vec2(0.0, 30.0);
    assert!(window.all("Restore").iter().all(|b| !b.rect.contains(at)));
    window.frame(vec![egui::Event::PointerMoved(at)]);
    f.core.fake.advance(Duration::from_millis(500));
    assert_eq!(after(&mut window, egui::Key::ArrowDown), 30.0);
    assert!(window.all("Restore")[1].rect.contains(at), "no button came under the pointer: {:#?}", window.all("Restore"));
    window.pointer(at, true);
    window.pointer(at, false);
    assert!(idle(&f), "a button that a key had just moved restored");
    f.core.fake.advance(Duration::from_millis(500));
    window.pointer(at, true);
    window.pointer(at, false);
    until("the click to count", || !idle(&f));
}

// ---------------------------------------------------------------- the empty page's button

/// An empty page with more under its button than the window holds.
fn empty_with_results(f: &Fixture, width: f32, height: f32) -> Window {
    show(f, &[], true);
    let mut window = Window::new(f, width, height);
    window.draw();
    left(f, "first");
    window.draw();
    window
}

/// A deletion that left six folders, told apart by `tag`.
fn left(f: &Fixture, tag: &str) {
    let left = (0..6).map(|n| (format!(r"{LONG}-{tag}-{n}"), Left::NotAsListed)).collect();
    result(f, Change::Deleted { deleted: 0, bytes: 0, left });
}

/// Where the empty page's title is, to tell how far the page is scrolled.
fn empty_top(window: &Window) -> f32 {
    window.widget(Lang::En.t(Msg::AppHeldEmpty)).rect.top()
}

#[test]
fn down_on_the_empty_pages_button_scrolls_and_leaves_the_focus_on_it() {
    for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("quarantine-empty-down-{width}"));
        let mut window = empty_with_results(&f, width, height);
        let button = window.tab_to_named(Lang::En.t(Msg::AppHeldEmptyGo));
        window.key(egui::Key::Home);
        let top = empty_top(&window);
        window.key(egui::Key::ArrowDown);
        assert_eq!(window.focused(), Some(button), "{width}: Down left the button");
        assert!(empty_top(&window) < top, "{width}: Down did not scroll");
        window.key(egui::Key::ArrowUp);
        assert_eq!(window.focused(), Some(button), "{width}: Up left the button");
        assert_eq!(empty_top(&window), top, "{width}: Up did not scroll back");
    }
}

#[test]
fn tab_brings_the_empty_pages_button_whole_on_screen_after_end() {
    for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("quarantine-empty-tab-{width}"));
        let mut window = empty_with_results(&f, width, height);
        let go = Lang::En.t(Msg::AppHeldEmptyGo);
        window.key(egui::Key::End);
        assert!(!window.button_whole(go), "{width}: the button did not leave the window");
        window.tab_to_named(go);
        assert!(window.button_whole(go), "{width}: {:#?}", window.painted);
    }
}

#[test]
fn a_screen_opened_again_starts_the_empty_page_and_the_held_list_at_their_top() {
    let f = Fixture::new("quarantine-reopen-empty");
    let mut window = empty_with_results(&f, 320.0, 200.0);
    let top = empty_top(&window);
    window.key(egui::Key::End);
    assert!(empty_top(&window) < top, "nothing to scroll");
    f.core.set_view(View::Space);
    f.core.set_view(View::Quarantine);
    window.draw();
    assert_eq!(empty_top(&window), top);

    let f = Fixture::new("quarantine-reopen-held");
    let items: Vec<Entry> = (0..8).map(|n| entry(n, "demo-unknown", 20 - n as u64, DAY)).collect();
    show(&f, &items, true);
    let mut window = Window::new(&f, 320.0, 200.0);
    window.draw();
    assert!(after(&mut window, egui::Key::End) > 0.0);
    f.core.set_view(View::Space);
    f.core.set_view(View::Quarantine);
    window.draw();
    assert_eq!(window.app.quarantine.place.offset, 0.0);
}

#[test]
fn a_change_starts_the_empty_page_at_its_top() {
    let f = Fixture::new("quarantine-change-empty");
    let mut window = empty_with_results(&f, 320.0, 200.0);
    let top = empty_top(&window);
    window.key(egui::Key::End);
    assert!(empty_top(&window) < top, "nothing to scroll");
    // As long as the last one: nothing but the change takes the page up.
    left(&f, "other");
    window.draw();
    assert_eq!(empty_top(&window), top);
}

// ---------------------------------------------------------------- sizes, names and keys

#[test]
fn the_confirmation_lists_every_size_on_disk_where_less_is_freed() {
    let f = Fixture::new("quarantine-sizes-on-disk");
    let less = |n, rule, mib| Entry { expected_freed_bytes: MIB, ..entry(n, rule, mib, 9 * DAY) };
    let items = [less(0, "vscode-caches", 9), less(1, "vscode-caches", 8), less(2, "pip-cache", 5)];
    show(&f, &items, true);
    f.core.start_delete(false);
    until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    let count = |mib: u64| {
        let size = fmt::bytes(Lang::En, mib * MIB);
        window.painted.iter().filter(|p| p.text == size).count()
    };
    // The group's sum, each of its lines, and the single item.
    assert_eq!((count(17), count(9), count(8), count(5)), (1, 1, 1, 1), "{:#?}", window.painted);
    assert_eq!((count(1), count(2)), (0, 0), "{:#?}", window.painted);
}

#[test]
fn down_leaves_the_focus_on_the_delete_button() {
    let f = Fixture::new("quarantine-delete-arrows");
    show(&f, &[entry(0, "vscode-caches", 9, 9 * DAY), entry(1, "pip-cache", 1, 9 * DAY)], true);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let button = window.tab_to_named(&Lang::En.fmt(Msg::AppDeleteReady, &[("n", "2")]));
    window.key(egui::Key::ArrowDown);
    assert_eq!(window.focused(), Some(button), "Down left the delete button");
}

#[test]
fn a_folders_restore_is_described_by_its_whole_path() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("quarantine-folder-described-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        let items = [entry(0, "vscode-caches", 9, DAY), entry(1, "vscode-caches", 1, DAY)];
        show(&f, &items, true);
        let mut window = Window::new(&f, 1120.0, 1000.0);
        window.draw();
        window.click_at(row_of(&window, &named(lang, "vscode-caches")).rect.center());
        window.draw();
        let expected: Vec<String> = items.iter().map(|e| e.original.clone()).collect();
        assert_eq!(descriptions(&f, &mut window, lang), expected);
    }
}

#[test]
fn keys_move_neither_the_held_list_nor_the_empty_page_under_an_open_menu() {
    let keys = [egui::Key::ArrowDown, egui::Key::PageDown, egui::Key::End];
    let open_menu = |window: &mut Window| {
        window.open_menu();
        window.draw();
        assert!(window.find(MENU_ENTRY).is_some(), "the menu is open");
    };
    let f = Fixture::new("quarantine-menu-held");
    let items: Vec<Entry> = (0..12).map(|n| entry(n, "demo-unknown", 20 - n as u64, DAY)).collect();
    show(&f, &items, true);
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    open_menu(&mut window);
    for key in keys {
        assert_eq!(after(&mut window, key), 0.0, "{key:?}");
        assert!(window.find(MENU_ENTRY).is_some(), "{key:?} closed the menu");
    }
    let f = Fixture::new("quarantine-menu-empty");
    let mut window = empty_with_results(&f, 640.0, 400.0);
    open_menu(&mut window);
    let top = empty_top(&window);
    for key in keys {
        window.key(key);
        assert_eq!(empty_top(&window), top, "{key:?}");
        assert!(window.find(MENU_ENTRY).is_some(), "{key:?} closed the menu");
    }
}

/// The first line of text under the row `head`, where the row's focus ring meets it.
fn ring_meets(window: &Window, head: egui::Rect) -> Option<String> {
    let focus = crate::ui::kit::Palette::dark().focus;
    let ring = window.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Rect(r) if r.stroke.width == 2.0 && r.stroke.color == focus => Some(r.rect),
        _ => None,
    });
    let ring = ring.unwrap_or_else(|| panic!("no ring: {head:?}"));
    let first = window.widgets.iter().filter(|w| w.role == Role::Label && w.rect.top() >= head.bottom() - 0.5);
    let first = first.min_by(|a, b| a.rect.top().total_cmp(&b.rect.top())).expect("a line under the row");
    ring.intersects(first.rect).then(|| format!("ring {ring:?} meets {:?} {:?}", first.text, first.rect))
}

#[test]
fn the_ring_of_an_open_row_does_not_meet_what_it_opens() {
    let mut wrong = Vec::new();
    for (width, height) in [(1120.0, 900.0), (640.0, 400.0), (320.0, 200.0)] {
        // A row of one item, which says where it was, and a row of two folders.
        for (items, rule) in [(1, "vscode-caches"), (2, "pip-cache")] {
            let f = Fixture::new(&format!("quarantine-row-air-{width}-{items}"));
            show(&f, &(0..items).map(|n| entry(n, rule, 5, DAY)).collect::<Vec<_>>(), true);
            let mut window = Window::new(&f, width, height);
            window.draw();
            let row = open_first_by_keys(&mut window, &named(Lang::En, rule));
            window.draw();
            let head = window.rect_of(row);
            wrong.extend(ring_meets(&window, head).map(|said| format!("{width} {items}: {said}")));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn idle_of(f: &Fixture) -> bool {
    !f.core.shared.lock().unwrap().quarantine.busy
}

/// The confirmation's "Details" is a row as any other, and opening it leaves the deletion as it
/// was: the list counts as seen once read through, and the button then deletes what is listed.
#[test]
fn the_ring_of_the_confirmations_details_does_not_meet_what_it_opens() {
    let mut wrong = Vec::new();
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        let f = Fixture::new(&format!("quarantine-details-air-{width}"));
        let items: Vec<Entry> = (0..40).map(|n| entry(n, "temp-old", 5, 9 * DAY)).collect();
        show(&f, &items, true);
        f.core.start_delete(false);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        let mut window = Window::new(&f, width, height);
        window.draw();
        let unseen = || f.core.shared.lock().unwrap().quarantine.confirm.as_ref().expect("open").seen.unseen();
        // The row is reached from the end of the list, which leaves its middle unread.
        window.key(egui::Key::End);
        assert!(unseen() > 0, "{width}: the whole list was on screen");
        let id = window.tab_to_named(Lang::En.t(Msg::AppDetails));
        window.key(egui::Key::Enter);
        window.draw();
        let head = window.rect_of(id);
        wrong.extend(ring_meets(&window, head).map(|said| format!("{width}: {said}")));
        // Read through from the top.
        window.key(egui::Key::Home);
        for _ in 0..80 {
            window.key(egui::Key::PageDown);
        }
        window.draw();
        assert_eq!(unseen(), 0, "{width}: the list was read to its end");
        // And the button deletes what is listed.
        let open = f.core.shared.lock().unwrap().quarantine.confirm.as_ref().expect("open").id;
        f.core.confirm_drawn(open);
        f.core.fake.advance(Duration::from_millis(500));
        f.core.confirm_delete(open);
        assert!(f.core.shared.lock().unwrap().quarantine.confirm.is_none(), "{width}: not accepted");
        until("the question", || !f.core.fake.messages().is_empty());
        f.core.fake.answer(0, true);
        until("the deletion", || f.core.shared.lock().unwrap().quarantine.finished() > 0 && idle_of(&f));
        assert!(quarantine::list(&f.data).is_empty(), "{width}");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
