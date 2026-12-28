//! The held list of the quarantine screen, as it is laid out.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, accesskit::Role};
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::{self, Entry};
use wdc_core::rules::Class;
use wdc_testkit::guard_assert;

use super::super::kit::Icon;
use super::{arrange, days_here, days_left, path_names, short_name, Row};
use crate::core::quarantine::{Change, Left};
use crate::core::View;
use crate::testing::{until, Fixture, Widget, Window};

/// Fills the quarantine with `n` entries and opens the screen.
fn open(f: &Fixture, n: usize) {
    let entry = |i: usize| Entry {
        id: format!("demo-{i:02}"),
        plan_hash: "demo".into(),
        original: format!(r"C:\Users\demo\AppData\Roaming\Code\demo-cache-with-a-rather-long-name-{i:02}"),
        stored: format!(r"C:\Users\demo\AppData\Local\WinDevCleaner\quarantine\demo-{i:02}"),
        file_id: "0:0".into(),
        is_dir: true,
        rule_id: "vscode-caches".into(),
        class: Class::RegenerableCache,
        bytes_on_disk: 1_000_000,
        expected_freed_bytes: 1_000_000,
        moved_at: wdc_core::time::now_unix_ms() / 1000,
        explained: true,
    };
    quarantine::record(&f.data, &(0..n).map(entry).collect::<Vec<_>>()).unwrap();
    f.core.set_view(View::Quarantine);
    until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
    f.core.refresh_quarantine();
}

#[test]
fn the_held_list_scrolls_alone_in_the_small_window_with_a_bar() {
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
        assert!(delete.bottom() <= list.top(), "{lang:?}: {delete:?} {list:?}");
        // Each button, reached with the keyboard, is whole inside the list.
        let buttons = window.all(lang.t(Msg::AppRestore));
        let first = window.tab_to(buttons[0].rect.center());
        for n in 1..buttons.len() {
            window.key(egui::Key::Tab);
            let at = window.rect_of(window.focused().expect("the next button"));
            let (list, _) = window.app.quarantine.held.expect("still its own area");
            assert!(list.expand(0.5).contains_rect(at), "{lang:?} {n}: {at:?} outside {list:?}");
        }
        assert_ne!(window.focused(), Some(first));
        assert_eq!(window.widget(&may).rect, delete, "{lang:?}: the head moved with the list");
    }
}

#[test]
fn a_window_with_no_room_under_the_head_scrolls_the_whole_screen() {
    let f = Fixture::new("quarantine-whole-scroll");
    f.hello(true);
    open(&f, 3);
    let mut window = Window::new(&f, 320.0, 200.0);
    window.draw();
    assert_eq!(window.app.quarantine.held.map(|h| h.0), None);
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
    assert_eq!(ids(&may.items), ["demo-2", "demo-1", "demo-3"], "equal sizes keep the index's order");
    assert_eq!(ids(&waiting.items), ["demo-4", "demo-5", "demo-0"]);
    assert_eq!((may.bytes, waiting.bytes), (19 * MIB, 6 * MIB));
    assert!(may.rows.iter().chain(&waiting.rows).all(|r| matches!(r, Row::Item(_))), "six items have no groups");
    let left = |n: usize| days_left(&items[n], at);
    assert_eq!((left(0), left(4), left(5), left(2)), (7, 1, 1, 0));
    assert_eq!((days_here(&items[2], at), days_here(&items[0], at)), (7, 0));
    // A clock that says it was moved tomorrow: no age.
    let future = Entry { moved_at: at + 1000, ..items[0].clone() };
    assert_eq!((days_left(&future, at), days_here(&future, at)), (7, 0));
}

#[test]
fn from_the_ninth_item_the_rows_are_groups_by_rule_and_an_unknown_rule_is_its_own() {
    let mut items: Vec<Entry> = (0..4).map(|n| entry(n, "vscode-caches", 10, DAY)).collect();
    items.extend((4..7).map(|n| entry(n, "demo-unknown", 30, 8 * DAY)));
    items.push(entry(7, "uv-cache", 45, DAY));
    assert!(arrange(&items, Lang::En, now()).iter().all(|s| s.rows.iter().all(|r| matches!(r, Row::Item(_)))));
    items.push(entry(8, "pip-cache", 41, DAY));
    let [may, waiting] = arrange(&items, Lang::En, now());
    assert!(waiting.rows.is_empty());
    let said: Vec<(String, u64, usize)> = may
        .rows
        .iter()
        .map(|r| match r {
            Row::Group(g) => (g.title.clone(), g.bytes / MIB, g.items.len()),
            Row::Item(e) => (e.rule_id.clone(), e.bytes_on_disk / MIB, 1),
        })
        .collect();
    let vscode = short_name(&items[0], Lang::En);
    let unknown = "demo-unknown".to_string();
    assert_eq!(said, [(unknown, 90, 3), ("uv-cache".into(), 45, 1), ("pip-cache".into(), 41, 1), (vscode, 40, 4)]);
}

#[test]
fn rows_of_the_same_name_are_called_by_as_much_of_their_path_as_differs() {
    let at = |path: &str| Entry { original: path.into(), ..entry(0, "vscode-caches", 1, 1) };
    let items = [
        at(r"C:\Users\demo\Browser\Default\Cache"),
        at(r"C:\Users\demo\Browser\Profile 1\Cache"),
        at(r"C:\Users\demo\Browser\Profile 1\GPUCache"),
    ];
    let items: Vec<&Entry> = items.iter().collect();
    assert_eq!(path_names(&items), [r"Default\Cache", r"Profile 1\Cache", "GPUCache"]);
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
    let mut may = ids(&arrange(&items, Lang::En, now())[0].items);
    listed.sort();
    may.sort();
    assert_eq!(listed, may);
    assert_eq!(listed, ["demo-0", "demo-3", "demo-4"]);
}

#[test]
fn a_click_on_a_disabled_restore_opens_nothing_and_moves_nothing() {
    let f = Fixture::new("quarantine-disabled");
    show(&f, &[entry(0, "vscode-caches", 1, DAY), entry(1, "vscode-caches", 2, DAY)], true);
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
    let group = |lang: Lang, rule: &str| short_name(&entry(0, rule, 1, 1), lang);
    let (vscode, pip) = (group(Lang::En, "vscode-caches"), group(Lang::En, "pip-cache"));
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
    // The other group empties: nine items stay grouped.
    let one: Vec<Entry> = two_rules(9, 0);
    keep(&one);
    window.draw();
    assert_eq!(window.all("Restore").len(), 9, "still open");
    // The only group starts open; closed by the person, it stays closed when another arrives.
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
    let pip = short_name(&entry(0, "pip-cache", 1, 1), Lang::En);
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
    show(&f, &[entry(0, "vscode-caches", 9, DAY), entry(1, "vscode-caches", 1, DAY)], false);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    let (before, second) = (frame_of(&window), window.all("Restore")[1].rect);
    window.click_at(row_of(&window, "demo-vscode-caches-00").rect.center());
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
fn forty_items_of_six_rules_are_six_groups_closed_the_largest_first() {
    let f = Fixture::new("quarantine-forty");
    let rules = ["vscode-caches", "pip-cache", "uv-cache", "demo-a", "demo-b", "demo-c"];
    let items: Vec<Entry> = (0..40).map(|n| entry(n, rules[n % 6], 10 * (6 - (n % 6) as u64), 9 * DAY)).collect();
    show(&f, &items, true);
    let mut window = Window::new(&f, 1120.0, 1000.0);
    window.draw();
    assert!(window.all("Restore").is_empty(), "closed at first");
    assert!(window.find(&Lang::En.fmt(Msg::AppHeldLeadGrouped, &[("n", "40")])).is_some());
    let [may, _] = arrange(&items, Lang::En, now());
    let titles: Vec<String> = may.rows.iter().map(|r| match r {
        Row::Group(g) => g.title.clone(),
        Row::Item(e) => short_name(e, Lang::En),
    })
    .collect();
    assert_eq!(titles.len(), 6);
    let tops: Vec<f32> = titles.iter().map(|t| row_of(&window, t).rect.top()).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
    window.click_at(row_of(&window, &titles[0]).rect.center());
    window.draw();
    assert_eq!(window.all("Restore").len(), 7);
}

/// The right edges of the sizes and totals painted, which must be one.
#[test]
fn sizes_and_totals_end_on_one_line_and_restore_buttons_start_on_one() {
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
            let mut said: Vec<String> = items.iter().map(|e| fmt::bytes(lang, e.bytes_on_disk)).collect();
            said.extend(arrange(&items, lang, now()).iter().map(|s| fmt::bytes(lang, s.bytes)));
            let rights: Vec<f32> = window.painted.iter().filter(|p| said.contains(&p.text)).map(|p| p.ink.right()).collect();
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
    let pip = short_name(&entry(0, "pip-cache", 1, 1), Lang::En);
    let name = format!("{pip}, {}, 1 day here, Can be deleted", fmt::bytes(Lang::En, 2 * MIB));
    let row = |f: &Fixture, window: &mut Window| {
        let all = nodes(f, window);
        let row = all.iter().find(|n| n.label() == Some(name.as_str())).unwrap_or_else(|| panic!("{name}")).clone();
        let restore: Vec<Option<String>> =
            all.iter().filter(|n| n.label() == Some("Restore")).map(|n| n.description().map(str::to_string)).collect();
        (row.is_expanded(), restore)
    };
    let (open, described) = row(&f, &mut window);
    assert_eq!(open, Some(false));
    let vscode = short_name(&entry(0, "vscode-caches", 1, 1), Lang::En);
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
            let pip = short_name(&entry(0, "pip-cache", 1, 1), Lang::En);
            window.click_at(row_of(&window, &pip).rect.center());
        }
        window.draw();
        for _ in 0..3 {
            assert_eq!(window.frame(Vec::new()), Duration::MAX);
        }
    }
}

#[test]
fn the_only_group_on_the_screen_starts_open() {
    let f = Fixture::new("quarantine-only-group");
    show(&f, &two_rules(9, 0), true);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    assert_eq!(window.all("Restore").len(), 9);
}

#[test]
fn a_path_held_twice_in_another_case_or_ending_another_is_called_as_before() {
    let at = |path: &str| Entry { original: path.into(), ..entry(0, "vscode-caches", 1, 1) };
    let items = [
        at(r"C:\a\x\Cache"),
        at(r"C:\a\x\Cache"),
        at(r"D:\One\Temp"),
        at(r"d:\one\TEMP"),
        at(r"x\Default\Store"),
        at(r"Default\Store"),
    ];
    let items: Vec<&Entry> = items.iter().collect();
    assert_eq!(path_names(&items), ["Cache", "Cache", "Temp", "TEMP", r"x\Default\Store", r"Default\Store"]);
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
        let name = short_name(e, Lang::En);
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
    show(&f, &[entry(0, "vscode-caches", 9, DAY), entry(1, "vscode-caches", 1, DAY)], false);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    let (before, buttons) = (window.app.quarantine.place, window.all("Restore"));
    let swapped = [entry(0, "vscode-caches", 1, DAY), entry(1, "vscode-caches", 9, DAY)];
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
    let name = short_name(&items[0], Lang::En);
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
