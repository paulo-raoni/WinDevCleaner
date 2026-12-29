//! A deletion from the quarantine and a restore: asked first, proven, and covering exactly what
//! was listed. Over real folders, with the fake Windows Hello.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use eframe::egui::{self, Key};
use serde_json::json;
use wdc_core::apply::ApplyOptions;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::presence::{Method, Proof};
use wdc_core::quarantine::{self, Entry, PurgeRefusal};
use wdc_core::rules::{Class, RuleSet};
use wdc_testkit::guard_assert;

use crate::core::notice::{Asked, Who, Why};
use crate::core::quarantine::{deletable, waits_unseen, Change, Confirm, Left, Place};
use crate::core::{Seen, View};
use crate::screen_tests::arrows_scroll_and_keep_the_focus;
use crate::testing::{until, Agent, Fixture, Window, MENU_ENTRY, WAIT};

const DAY: u64 = 24 * 3600;

fn now() -> u64 {
    wdc_core::time::now_unix_ms() / 1000
}

/// Moves real cache folders to quarantine with the engine.
fn hold(f: &Fixture, names: &[&str], explained: bool) -> Vec<Entry> {
    let paths: Vec<PathBuf> = names.iter().map(|n| f.cache(n)).collect();
    let plan = f.plan(&paths.iter().collect::<Vec<_>>());
    let opts = ApplyOptions { purge_now: false, explained };
    let context = f.core.fake.context.lock().unwrap();
    let report = wdc_core::apply::apply(&plan, &RuleSet::built_in(), &context, &f.data, &opts, &Proof::new(Method::AppApproval), now())
        .expect("applies");
    assert_eq!(report.moved, names.len(), "{:#?}", report.items);
    report.items.into_iter().filter_map(|i| i.moved).collect()
}

/// Rewrites the index as if these entries had been moved `days` ago. The others stay as they
/// are.
fn age(f: &Fixture, these: &[Entry], days: u64) {
    let mut entries = quarantine::list(&f.data);
    for e in entries.iter_mut().filter(|e| these.iter().any(|t| t.id == e.id)) {
        e.moved_at = now() - days * DAY;
    }
    std::fs::write(f.data.join("quarantine").join("index.json"), serde_json::to_vec(&entries).unwrap()).unwrap();
}

/// Entries with nothing stored behind them: for what the screen shows.
fn listed_only(f: &Fixture, n: usize, explained: bool) {
    let entry = |i: usize| Entry {
        id: format!("d3m0d3m0-{i}"),
        plan_hash: "d3m0".into(),
        original: format!(r"C:\Users\demo\AppData\Roaming\Code\demo-cache-with-a-rather-long-name-{i:02}"),
        stored: format!(r"C:\Users\demo\AppData\Local\WinDevCleaner\quarantine\d3m0\q\{i}"),
        file_id: i.to_string(),
        is_dir: true,
        // Of no known rule: each item is a row of its own.
        rule_id: "demo-unknown".into(),
        class: Class::RegenerableCache,
        bytes_on_disk: 1_000_000,
        expected_freed_bytes: 1_000_000,
        moved_at: now() - 8 * DAY,
        explained,
    };
    quarantine::record(&f.data, &(0..n).map(entry).collect::<Vec<_>>()).unwrap();
}

/// The person opens the quarantine screen, and the app has learnt about Windows Hello.
fn open_screen(f: &Fixture) {
    f.core.shared.lock().unwrap().quarantine.hello = None;
    f.core.set_view(View::Quarantine);
    until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
    f.core.refresh_quarantine();
}

/// Rewrites the index so that no rule knows these items: each is then a row of its own.
fn apart(f: &Fixture) {
    let mut entries = quarantine::list(&f.data);
    entries.iter_mut().for_each(|e| e.rule_id = "demo-unknown".into());
    std::fs::write(f.data.join("quarantine").join("index.json"), serde_json::to_vec(&entries).unwrap()).unwrap();
}

/// The button that deletes, where Windows Hello is set up.
const WITH_HELLO: &str = "Delete for good with Windows Hello";

fn confirm(f: &Fixture) -> Option<Confirm> {
    f.core.shared.lock().unwrap().quarantine.confirm.clone()
}

fn last(f: &Fixture) -> Option<Change> {
    f.core.shared.lock().unwrap().quarantine.last_change.clone()
}

fn busy(f: &Fixture) -> bool {
    f.core.shared.lock().unwrap().quarantine.busy
}

fn done(f: &Fixture) -> Change {
    until("the change to end", || !busy(f));
    last(f).expect("a result")
}

/// Presses a delete button and waits for the confirmation.
fn ask_to_delete(f: &Fixture, early: bool) -> Confirm {
    f.core.start_delete(early);
    until("the confirmation", || confirm(f).is_some());
    confirm(f).unwrap()
}

/// Reports every row of the confirmation as shown, as the screen does when it draws it.
fn see_all(f: &Fixture, id: u64) {
    let items = confirm(f).filter(|c| c.id == id).expect("the confirmation").seen.len();
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
    let rows: Vec<_> = (0..items).flat_map(|i| [(i, 0, area), (i, 1, area)]).collect();
    f.core.confirm_rows_shown(id, Lang::En, &rows, area);
}

/// Lets the whole confirmation be on screen long enough for a click to count.
fn settle(f: &Fixture, id: u64) {
    see_all(f, id);
    f.core.confirm_drawn(id);
    f.core.fake.advance(Duration::from_millis(500));
}

/// Lets the list be on screen long enough for a click that is its own proof to count.
fn settle_list(f: &Fixture) {
    let listing = f.core.shared.lock().unwrap().quarantine.listing();
    f.core.list_drawn(listing, Place::default());
    f.core.fake.advance(Duration::from_millis(500));
}

fn held_ids(f: &Fixture) -> Vec<String> {
    quarantine::list(&f.data).into_iter().map(|e| e.id).collect()
}

#[test]
fn only_the_listed_items_are_deleted() {
    let f = Fixture::new("quarantine-listed");
    let listed = hold(&f, &["CachedData"], true);
    age(&f, &listed, 8);
    f.hello(true);
    open_screen(&f);
    let c = ask_to_delete(&f, false);
    assert_eq!(c.items.len(), 1);
    settle(&f, c.id);
    f.core.confirm_delete(c.id);
    until("the question", || !f.core.fake.messages().is_empty());
    // Another item arrives, old enough to go, while Windows Hello asks.
    let arrived = hold(&f, &["GPUCache"], true);
    age(&f, &arrived, 8);
    f.core.fake.answer(0, true);
    let change = done(&f);
    let kept = held_ids(&f) == [arrived[0].id.clone()] && PathBuf::from(&arrived[0].stored).exists();
    guard_assert!("purge-listed", kept, "an item that was not listed was deleted: {change:?}");
    assert!(!PathBuf::from(&listed[0].stored).exists());
    assert!(matches!(&change, Change::Deleted { deleted: 1, left, .. } if left.is_empty()), "{change:?}");
    let asked = f.core.fake.messages();
    assert!(asked[0].starts_with("Delete 1 item (") && asked[0].contains("quarantine for good"), "{asked:?}");
}

#[test]
fn an_item_that_changed_since_it_was_listed_stays_and_is_named() {
    let f = Fixture::new("quarantine-changed");
    let held = hold(&f, &["CachedData", "GPUCache"], true);
    age(&f, &held, 8);
    f.hello(true);
    open_screen(&f);
    let c = ask_to_delete(&f, false);
    settle(&f, c.id);
    f.core.confirm_delete(c.id);
    f.core.confirm_delete(c.id);
    until("the question", || !f.core.fake.messages().is_empty());
    // One is restored meanwhile; an agent reads the quarantine.
    let restored = c.items[0].clone();
    {
        let context = f.core.fake.context.lock().unwrap();
        quarantine::restore(&f.data, &restored.id, &context, &Proof::new(Method::AppApproval)).expect("restored");
    }
    let mut agent = Agent::connect(&f);
    agent.call("quarantine", json!({}));
    assert!(agent.result().is_ok());
    f.core.fake.answer(0, true);
    let change = done(&f);
    let Change::Deleted { deleted, left, .. } = &change else { panic!("{change:?}") };
    assert_eq!((*deleted, left.len()), (1, 1), "{change:?}");
    assert_eq!(left[0], (restored.original.clone(), Left::NotAsListed));
    assert!(change.details(Lang::En)[0].contains("no longer there as listed"));
    assert!(PathBuf::from(&restored.original).exists());
    assert_eq!(f.core.fake.messages().len(), 1, "a second click asked nothing");
}

/// Rewrites one field of the entry `id` in the index.
fn alter(f: &Fixture, id: &str, change: impl FnOnce(&mut Entry)) {
    let mut entries = quarantine::list(&f.data);
    change(entries.iter_mut().find(|e| e.id == id).expect("held"));
    std::fs::write(f.data.join("quarantine").join("index.json"), serde_json::to_vec(&entries).unwrap()).unwrap();
}

#[test]
fn an_entry_that_changes_while_windows_hello_asks_is_not_deleted() {
    let f = Fixture::new("quarantine-altered");
    let held = hold(&f, &["CachedData", "GPUCache"], true);
    age(&f, &held, 8);
    f.hello(true);
    open_screen(&f);
    let c = ask_to_delete(&f, false);
    settle(&f, c.id);
    f.core.confirm_delete(c.id);
    until("the question", || !f.core.fake.messages().is_empty());
    // Still the same stored folder and age: only the entry no longer reads as it was listed.
    let altered = c.items[0].clone();
    alter(&f, &altered.id, |e| e.bytes_on_disk += 1);
    f.core.fake.answer(0, true);
    let change = done(&f);
    let kept = held_ids(&f) == [altered.id.clone()] && PathBuf::from(&altered.stored).exists();
    guard_assert!("purge-unchanged", kept, "an item that changed since it was listed was deleted: {change:?}");
    let Change::Deleted { deleted, left, .. } = &change else { panic!("{change:?}") };
    assert_eq!((*deleted, left.as_slice()), (1, &[(altered.original.clone(), Left::NotAsListed)][..]), "{change:?}");
}

#[test]
fn an_id_the_quarantine_holds_twice_is_not_deleted_and_is_named() {
    let f = Fixture::new("quarantine-repeated");
    let held = hold(&f, &["CachedData", "GPUCache"], true);
    age(&f, &held, 8);
    f.hello(true);
    open_screen(&f);
    let c = ask_to_delete(&f, false);
    settle(&f, c.id);
    f.core.confirm_delete(c.id);
    until("the question", || !f.core.fake.messages().is_empty());
    // A second entry under the first one's id, with a stored folder of its own.
    let twice = c.items[0].clone();
    let other = hold(&f, &["Cache"], true);
    age(&f, &other, 8);
    alter(&f, &other[0].id, |e| e.id = twice.id.clone());
    f.core.fake.answer(0, true);
    let change = done(&f);
    assert!(PathBuf::from(&twice.stored).exists() && PathBuf::from(&other[0].stored).exists(), "{change:?}");
    let Change::Deleted { deleted, left, .. } = &change else { panic!("{change:?}") };
    assert_eq!((*deleted, left.as_slice()), (1, &[(twice.original.clone(), Left::HeldTwice)][..]), "{change:?}");
    for (lang, line) in [
        (Lang::En, "the quarantine holds more than one item with its id, so none was touched"),
        (Lang::PtBr, "a quarentena guarda mais de um item com o id dele, então nenhum foi alterado"),
    ] {
        let said = &change.details(lang)[0];
        assert!(said.contains(&twice.original) && said.ends_with(line), "{said}");
    }
}

#[test]
fn an_entry_that_changes_while_windows_hello_asks_is_not_restored() {
    let f = Fixture::new("quarantine-restore-altered");
    let held = hold(&f, &["CachedData"], true);
    f.hello(true);
    open_screen(&f);
    f.core.start_restore(&held[0].id);
    until("the question", || !f.core.fake.messages().is_empty());
    alter(&f, &held[0].id, |e| e.bytes_on_disk += 1);
    f.core.fake.answer(0, true);
    assert_eq!(done(&f), Change::NotAsListed);
    assert!(!PathBuf::from(&held[0].original).exists() && PathBuf::from(&held[0].stored).exists());
}

#[test]
fn an_id_the_quarantine_holds_twice_is_not_restored_and_each_row_keeps_its_button() {
    let f = Fixture::new("quarantine-restore-repeated");
    let held = hold(&f, &["CachedData", "GPUCache"], true);
    alter(&f, &held[1].id, |e| e.id = held[0].id.clone());
    apart(&f);
    f.hello(true);
    open_screen(&f);
    let mut w = Window::new(&f, 1120.0, 720.0);
    w.draw();
    let buttons = w.all(Lang::En.t(Msg::AppRestore));
    assert_eq!(buttons.len(), 2, "each row has its own button: {buttons:#?}");
    let ids = [w.tab_to(buttons[0].rect.center()), w.tab_to(buttons[1].rect.center())];
    assert_ne!(ids[0], ids[1], "the two rows share a widget id");

    w.click_at(buttons[0].rect.center());
    until("the question", || !f.core.fake.messages().is_empty());
    f.core.fake.answer(0, true);
    let change = done(&f);
    let untouched = held.iter().all(|e| PathBuf::from(&e.stored).exists() && !PathBuf::from(&e.original).exists());
    guard_assert!("restore-once", change == Change::HeldTwice && untouched, "a repeated id was restored: {change:?}");
    assert_eq!(change.text(Lang::En), "Refused: the quarantine holds more than one item with its id, so none was touched");
    assert_eq!(change.text(Lang::PtBr), "Recusado: a quarentena guarda mais de um item com o id dele, então nenhum foi alterado");
}

/// The entry `id` changes and a second one, with a stored folder of its own, takes its id.
fn change_and_repeat(f: &Fixture, id: &str) -> Entry {
    let other = hold(f, &["Cache"], true);
    age(f, &other, 8);
    alter(f, id, |e| e.bytes_on_disk += 1);
    alter(f, &other[0].id, |e| e.id = id.to_string());
    other[0].clone()
}

#[test]
fn an_item_both_changed_and_held_twice_is_said_to_be_held_twice_by_a_deletion() {
    let f = Fixture::new("quarantine-changed-repeated");
    let held = hold(&f, &["CachedData"], true);
    age(&f, &held, 8);
    f.hello(true);
    open_screen(&f);
    let c = ask_to_delete(&f, false);
    settle(&f, c.id);
    f.core.confirm_delete(c.id);
    until("the question", || !f.core.fake.messages().is_empty());
    let other = change_and_repeat(&f, &held[0].id);
    f.core.fake.answer(0, true);
    let change = done(&f);
    let Change::Deleted { deleted, left, .. } = &change else { panic!("{change:?}") };
    assert_eq!((*deleted, left.as_slice()), (0, &[(held[0].original.clone(), Left::HeldTwice)][..]), "{change:?}");
    assert!(PathBuf::from(&held[0].stored).exists() && PathBuf::from(&other.stored).exists());
}

#[test]
fn an_item_both_changed_and_held_twice_is_said_to_be_held_twice_by_a_restore() {
    let f = Fixture::new("quarantine-restore-changed-repeated");
    let held = hold(&f, &["CachedData"], true);
    f.hello(true);
    open_screen(&f);
    f.core.start_restore(&held[0].id);
    until("the question", || !f.core.fake.messages().is_empty());
    let other = change_and_repeat(&f, &held[0].id);
    f.core.fake.answer(0, true);
    assert_eq!(done(&f), Change::HeldTwice);
    assert!(PathBuf::from(&held[0].stored).exists() && PathBuf::from(&other.stored).exists());
}

#[test]
fn windows_hello_known_as_set_up_is_asked_to_restore_even_when_gone_at_the_click() {
    let f = Fixture::new("quarantine-restore-gone");
    let held = hold(&f, &["CachedData"], true);
    f.hello(true);
    open_screen(&f);
    f.hello(false);
    f.core.start_restore(&held[0].id);
    until("the question, or a change without one", || !f.core.fake.messages().is_empty() || !busy(&f));
    assert_eq!(f.core.fake.messages().len(), 1, "{:?}", last(&f));
    f.core.fake.answer(0, false);
    assert!(matches!(done(&f), Change::NotProven(_)));
    assert!(!PathBuf::from(&held[0].original).exists());
}

#[test]
fn a_young_explained_cache_is_not_offered_by_the_seven_day_button() {
    let f = Fixture::new("quarantine-young");
    hold(&f, &["CachedData"], true);
    f.hello(true);
    open_screen(&f);
    f.core.start_delete(false);
    until("the sentence or a confirmation", || last(&f).is_some() || confirm(&f).is_some());
    assert!(confirm(&f).is_none() && last(&f) == Some(Change::NothingToDelete));
    // The other button does offer it.
    assert_eq!(ask_to_delete(&f, true).items.len(), 1);
}

#[test]
fn seven_days_are_over_at_the_second_they_end() {
    let f = Fixture::new("quarantine-boundary");
    listed_only(&f, 1, false);
    // Of a rule whose items wait for their list to have been seen.
    let e = Entry { rule_id: "vscode-caches".into(), ..quarantine::list(&f.data).remove(0) };
    let ends = e.moved_at + quarantine::PURGE_AFTER_SECS;
    assert!(deletable(&e, false, ends) && !deletable(&e, false, ends - 1));
    assert!(waits_unseen(&e, ends - 1) && !waits_unseen(&e, ends));
}

#[test]
fn only_an_unexplained_item_is_said_to_wait_because_its_list_was_not_seen() {
    let f = Fixture::new("quarantine-explained");
    hold(&f, &["CachedData"], true);
    f.hello(true);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert!(!window.shows(Lang::En.t(Msg::AppWaitsUnseen)), "{:#?}", window.widgets);
}

#[test]
fn a_refused_question_deletes_nothing_and_a_missing_hello_takes_the_click() {
    let f = Fixture::new("quarantine-proof");
    let held = hold(&f, &["CachedData"], true);
    age(&f, &held, 8);
    f.hello(true);
    open_screen(&f);
    let c = ask_to_delete(&f, false);
    settle(&f, c.id);
    f.core.confirm_delete(c.id);
    until("the question", || !f.core.fake.messages().is_empty());
    f.core.fake.answer(0, false);
    assert!(matches!(done(&f), Change::NotProven(_)));
    assert_eq!(held_ids(&f).len(), 1);

    // Hello was set up when the list was made and is gone at the click: it is still asked.
    let c = ask_to_delete(&f, false);
    settle(&f, c.id);
    f.hello(false);
    f.core.confirm_delete(c.id);
    until("the question", || f.core.fake.messages().len() == 2);
    f.core.fake.answer(1, false);
    assert!(matches!(done(&f), Change::NotProven(_)));
    assert_eq!(held_ids(&f).len(), 1);

    // Not set up when the list was made, set up at the click: asked.
    let c = ask_to_delete(&f, false);
    assert!(!c.hello);
    settle(&f, c.id);
    f.hello(true);
    f.core.confirm_delete(c.id);
    until("the question", || f.core.fake.messages().len() == 3);
    f.core.fake.answer(2, false);
    assert!(matches!(done(&f), Change::NotProven(_)));
    assert_eq!(held_ids(&f).len(), 1);

    // Not set up at either time: the click is the proof.
    f.hello(false);
    let c = ask_to_delete(&f, false);
    settle(&f, c.id);
    f.core.confirm_delete(c.id);
    assert!(matches!(done(&f), Change::Deleted { deleted: 1, .. }));
    assert!(held_ids(&f).is_empty());
    assert_eq!(f.core.fake.messages().len(), 3);
}

#[test]
fn a_click_counts_only_on_the_confirmation_on_screen_long_enough() {
    let f = Fixture::new("quarantine-settle");
    listed_only(&f, 1, true);
    open_screen(&f);
    let first = ask_to_delete(&f, false);
    let untouched = |id: u64| confirm(&f).is_some_and(|c| c.id == id) && !busy(&f);
    // Every row was reported: what refuses here is the time alone.
    see_all(&f, first.id);
    f.core.confirm_delete(first.id);
    assert!(untouched(first.id), "never drawn");
    f.core.confirm_drawn(first.id);
    f.core.fake.advance(Duration::from_millis(499));
    f.core.confirm_drawn(first.id);
    f.core.confirm_delete(first.id);
    assert!(untouched(first.id), "drawn too recently");
    // Cancel does not wait.
    f.core.cancel_delete(first.id);
    assert!(confirm(&f).is_none());

    let second = ask_to_delete(&f, false);
    assert_ne!(first.id, second.id);
    settle(&f, second.id);
    f.core.cancel_delete(first.id);
    f.core.confirm_delete(first.id);
    assert!(untouched(second.id), "an earlier confirmation's click");
    assert_eq!(held_ids(&f).len(), 1);
}

#[test]
fn an_unseen_list_is_never_deleted_early_and_the_screen_says_why() {
    let f = Fixture::new("quarantine-unseen");
    let held = hold(&f, &["CachedData"], false);
    f.hello(true);
    open_screen(&f);
    f.core.start_delete(true);
    until("the sentence", || last(&f).is_some());
    assert_eq!(last(&f), Some(Change::NothingToDelete));
    assert!(confirm(&f).is_none());

    // The engine refuses it too, called directly.
    let r = quarantine::purge(&f.data, Some(&[held[0].id.clone()]), true, now(), &Proof::new(Method::AppApproval));
    assert_eq!(r.items[0].refused, Some(PurgeRefusal::NotExplained));
    assert_eq!(held_ids(&f).len(), 1);

    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert!(window.shows("Nothing to delete yet"), "{:#?}", window.widgets);
    // Why it waits is in what its row opens.
    let row = row_named(&window, "VS Code cache");
    window.click_at(row.center());
    window.draw();
    assert!(window.shows(Lang::En.t(Msg::AppWaitsUnseen)) && window.shows("Nothing to delete yet"), "{:#?}", window.widgets);
    assert!(f.core.fake.messages().is_empty());
}

#[test]
fn leaving_the_screen_cancels_the_confirmation_and_its_preparation() {
    let f = Fixture::new("quarantine-leave");
    listed_only(&f, 1, true);
    open_screen(&f);
    ask_to_delete(&f, false);
    f.core.set_view(View::Space);
    assert!(confirm(&f).is_none());

    open_screen(&f);
    let id = f.core.test_begin_prepare().expect("prepares");
    f.core.set_view(View::Space);
    f.core.set_view(View::Quarantine);
    f.core.test_prepare(id, false);
    assert!(confirm(&f).is_none(), "the preparation was cancelled");

    // A later preparation replaces an earlier one.
    let old = f.core.test_begin_prepare().expect("prepares");
    let new = f.core.test_begin_prepare().expect("prepares");
    f.core.test_prepare(old, false);
    assert!(confirm(&f).is_none());
    f.core.test_prepare(new, false);
    assert!(confirm(&f).is_some_and(|c| c.id == new));
}

#[test]
fn a_restore_names_its_act_and_changes_nothing_without_proof() {
    let f = Fixture::new("quarantine-restore");
    let held = hold(&f, &["CachedData"], true);
    let (id, original) = (held[0].id.clone(), PathBuf::from(&held[0].original));
    f.core.refresh_quarantine();
    f.core.start_restore(&id);
    assert!(!busy(&f), "nothing is known about Windows Hello yet");

    f.hello(true);
    open_screen(&f);
    f.core.start_restore(&id);
    f.core.start_restore(&id);
    f.core.start_delete(true);
    until("the question", || !f.core.fake.messages().is_empty());
    assert!(confirm(&f).is_none(), "nothing else starts while busy");
    f.core.fake.answer(0, false);
    assert!(matches!(done(&f), Change::NotProven(_)));
    assert!(!original.exists());
    let asked = f.core.fake.messages();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0], Lang::En.fmt(Msg::AppActRestore, &[("path", &held[0].original)]));

    // The screen said the click approves, and Hello is there by the click: it is asked.
    f.hello(false);
    open_screen(&f);
    f.hello(true);
    settle_list(&f);
    f.core.start_restore(&id);
    until("the question", || f.core.fake.messages().len() == 2);
    f.core.fake.answer(1, false);
    assert!(matches!(done(&f), Change::NotProven(_)));
    assert!(!original.exists());

    f.hello(false);
    open_screen(&f);
    settle_list(&f);
    f.core.start_restore(&id);
    assert_eq!(done(&f), Change::Restored(held[0].original.clone()));
    assert!(original.exists() && held_ids(&f).is_empty());
    assert_eq!(f.core.fake.messages().len(), 2);
}

#[test]
fn while_the_person_decides_or_a_change_runs_no_agent_changes_the_screen() {
    let f = Fixture::new("quarantine-held");
    let held = hold(&f, &["CachedData"], true);
    age(&f, &held, 8);
    let cache = f.cache("GPUCache");
    let plan = f.plan(&[&cache]);
    f.hello(true);
    open_screen(&f);
    let c = ask_to_delete(&f, false);
    let mut agent = Agent::connect(&f);
    let view = || f.core.shared.lock().unwrap().view;
    let calls = [("system_items", json!({})), ("diff", json!({})), ("plan", json!({ "paths": [cache.to_string_lossy()] }))];
    for (tool, args) in calls {
        agent.call(tool, args);
        let _ = agent.result();
        assert_eq!(view(), View::Quarantine, "{tool}");
    }
    assert!(!f.core.shared.lock().unwrap().notice.changed().is_empty());

    // A request that opens meanwhile does not switch either.
    agent.apply(&plan, false);
    let request = f.open_id();
    assert_eq!(view(), View::Quarantine);
    assert!(confirm(&f).is_some_and(|x| x.id == c.id));
    f.core.reject(request);
    assert!(agent.result().is_ok());

    settle(&f, c.id);
    f.core.confirm_delete(c.id);
    until("the question", || !f.core.fake.messages().is_empty());
    agent.call("system_items", json!({}));
    let _ = agent.result();
    assert_eq!(view(), View::Quarantine, "while busy");
    f.core.fake.answer(0, true);
    done(&f);
    agent.call("system_items", json!({}));
    let _ = agent.result();
    assert_eq!(view(), View::System);
}

#[test]
fn an_agent_that_shows_the_quarantine_makes_the_app_learn_about_windows_hello() {
    let f = Fixture::new("quarantine-agent-view");
    f.hello(true);
    let mut agent = Agent::connect(&f);
    agent.call("quarantine", json!({}));
    assert!(agent.result().is_ok());
    let s = f.core.shared.lock().unwrap();
    assert_eq!((s.view, s.quarantine.hello), (View::Quarantine, Some(true)));
}

fn inside(window: &Window, text: &str) -> bool {
    let w = window.widget(text);
    egui::Rect::from_min_size(egui::Pos2::ZERO, window.size).contains_rect(w.rect)
}

#[test]
fn the_small_window_keeps_the_list_and_both_answers_with_notices() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("quarantine-small-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        listed_only(&f, 48, true);
        f.hello(true);
        open_screen(&f);
        let c = ask_to_delete(&f, false);
        {
            let mut s = f.core.shared.lock().unwrap();
            s.notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
            s.follow(View::Growth, Who::You);
        }
        let mut window = Window::new(&f, 640.0, 400.0);
        window.draw();
        assert!(window.app.confirm_height() >= 80.0, "{lang:?}: {}", window.app.confirm_height());
        let (yes, no) = (lang.t(Msg::AppDeleteHello), lang.t(Msg::AppCancel));
        assert!(inside(&window, yes) && inside(&window, no), "{lang:?}: {:#?}", window.widgets);
        page_through(&f, &mut window);
        // The click counts once the half second is over.
        f.core.fake.advance(Duration::from_millis(500));
        window.draw();
        assert!(!window.widget(yes).disabled);
        let last_item = "demo-cache-with-a-rather-long-name-47";
        window.key(Key::End);
        let shown = window.widgets.iter().find(|w| w.text.ends_with(last_item)).expect("the last item");
        assert!(shown.rect.right() <= window.size.x && shown.rect.left() >= 0.0, "{lang:?}: {shown:?}");
        window.click(no);
        assert!(confirm(&f).is_none(), "Cancel closed confirmation {}", c.id);
    }
}

#[test]
fn a_double_click_on_a_delete_button_deletes_nothing() {
    let f = Fixture::new("quarantine-double");
    listed_only(&f, 1, true);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let opener = window.widget(Lang::En.t(Msg::AppDeleteReadyOne)).rect.center();
    window.click_at(opener);
    until("the confirmation", || confirm(&f).is_some());
    window.draw();
    let at = window.widget("Delete for good").rect.center();
    window.click_at(at);
    assert!(confirm(&f).is_some() && !busy(&f), "too soon to count");
    f.core.fake.advance(Duration::from_millis(500));
    window.click_at(at);
    assert!(matches!(done(&f), Change::Deleted { deleted: 1, .. }));
}

#[test]
fn the_second_click_of_a_double_click_does_not_answer_a_confirmation_that_came_under_it() {
    let f = Fixture::new("quarantine-double-confirm");
    listed_only(&f, 1, true);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    // Where the answer of a confirmation is.
    let first = ask_to_delete(&f, false);
    window.draw();
    // Left of where the screen's balloon stands under it, on the list's side.
    let answer = window.widget("Delete for good").rect;
    let at = egui::pos2(answer.left() + 20.0, answer.center().y);
    f.core.cancel_delete(first.id);
    window.draw();
    // Windows' double-click time may be longer than the half second.
    f.core.context().options_mut(|o| o.input_options.max_double_click_delay = 5.0);
    // A click there on the list, after which a confirmation comes under the pointer and is on
    // screen for the half second.
    window.wait(6.0);
    window.click_at(at);
    let c = ask_to_delete(&f, false);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.click_at(at);
    let waits = confirm(&f).is_some_and(|open| open.id == c.id) && !busy(&f);
    guard_assert!("answer-second", waits, "the second click deleted");
    window.wait(6.0);
    window.click_at(at);
    assert!(matches!(done(&f), Change::Deleted { deleted: 1, .. }));
}

#[test]
fn the_buttons_wait_for_windows_hello_and_the_screen_says_when_a_click_approves() {
    let f = Fixture::new("quarantine-hello");
    listed_only(&f, 1, true);
    f.core.refresh_quarantine();
    f.core.shared.lock().unwrap().view = View::Quarantine;
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let delete = Lang::En.t(Msg::AppDeleteReadyOne);
    assert!(window.widget(delete).disabled && window.widget("Restore").disabled);
    assert!(!window.shows("click on Restore"));
    f.core.set_view(View::Quarantine);
    until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
    window.draw();
    assert!(!window.widget(delete).disabled && !window.widget("Restore").disabled);
    assert!(window.shows(Lang::En.t(Msg::AppClickRestores)));
    assert_eq!(window.frame(Vec::new()), Duration::MAX, "nothing asks for more frames");
}

#[test]
fn a_press_on_one_button_and_a_release_on_another_changes_nothing() {
    let f = Fixture::new("quarantine-drag");
    listed_only(&f, 2, true);
    f.hello(true);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let restores = window.all("Restore");
    assert_eq!(restores.len(), 2);
    let (first, second) = (restores[0].rect.center(), restores[1].rect.center());
    window.pointer(first, true);
    window.pointer(second, false);
    window.draw();
    assert!(!busy(&f) && last(&f).is_none() && f.core.fake.messages().is_empty(), "nothing was restored");

    let a = ask_to_delete(&f, false);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    let delete = window.widget(WITH_HELLO).rect.center();
    let cancel = window.widget("Cancel").rect.center();
    let untouched = |id: u64| confirm(&f).is_some_and(|c| c.id == id) && !busy(&f);
    window.pointer(delete, true);
    window.pointer(cancel, false);
    window.draw();
    assert!(untouched(a.id), "pressed on Delete for good");
    window.pointer(cancel, true);
    window.pointer(delete, false);
    window.draw();
    assert!(untouched(a.id), "released on Delete for good");

    // Pressed on this confirmation's button, released on the next one's.
    window.pointer(delete, true);
    f.core.cancel_delete(a.id);
    let b = ask_to_delete(&f, false);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.pointer(delete, false);
    window.draw();
    assert!(untouched(b.id), "the release answered nothing");
    assert!(f.core.fake.messages().is_empty());
}

#[test]
fn a_click_that_approves_a_restore_counts_only_on_a_list_that_stood_still() {
    let f = Fixture::new("quarantine-restore-settle");
    let held = hold(&f, &["CachedData"], true);
    open_screen(&f);
    let id = held[0].id.clone();
    let untouched = || !busy(&f) && last(&f).is_none() && PathBuf::from(&held[0].stored).exists();
    f.core.start_restore(&id);
    assert!(untouched(), "never drawn");
    let listing = f.core.shared.lock().unwrap().quarantine.listing();
    f.core.list_drawn(listing.clone(), Place::default());
    f.core.fake.advance(Duration::from_millis(499));
    f.core.list_drawn(listing, Place::default());
    f.core.start_restore(&id);
    assert!(untouched(), "drawn too recently");
    // Left and opened again: it starts over.
    f.core.fake.advance(Duration::from_millis(1));
    f.core.set_view(View::Space);
    open_screen(&f);
    f.core.start_restore(&id);
    assert!(untouched(), "the screen was just opened");
    // The items changed after it was drawn.
    settle_list(&f);
    hold(&f, &["GPUCache"], true);
    f.core.refresh_quarantine();
    f.core.start_restore(&id);
    assert!(untouched(), "the list changed");
    settle_list(&f);
    f.core.start_restore(&id);
    assert_eq!(done(&f), Change::Restored(held[0].original.clone()));
}

#[test]
fn a_double_click_on_restore_restores_one_item_only() {
    let f = Fixture::new("quarantine-restore-double");
    hold(&f, &["CachedData", "GPUCache"], true);
    apart(&f);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    let at = window.all("Restore")[0].rect.center();
    window.click_at(at);
    window.click_at(at);
    done(&f);
    window.draw();
    // The second click wherever the other item's button now is.
    let topmost = window.all("Restore")[0].rect.center();
    window.click_at(topmost);
    assert!(!busy(&f));
    assert_eq!(held_ids(&f).len(), 1);
}

#[test]
fn a_second_click_on_cancel_restores_nothing() {
    let f = Fixture::new("quarantine-cancel-twice");
    listed_only(&f, 48, true);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    ask_to_delete(&f, false);
    window.draw();
    let cancel = window.widget("Cancel").rect.center();
    window.click_at(cancel);
    window.click_at(cancel);
    assert!(confirm(&f).is_none() && !busy(&f) && last(&f).is_none());
    // Nor does it on whichever Restore button the list put under the pointer.
    window.draw();
    let topmost = window.all("Restore")[0].rect.center();
    window.click_at(topmost);
    assert!(!busy(&f) && last(&f).is_none(), "{:?}", last(&f));
}

#[test]
fn the_sentence_that_a_click_approves_stays_in_the_small_window_with_the_restore_buttons() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("quarantine-sentence-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        listed_only(&f, 48, true);
        open_screen(&f);
        {
            let mut s = f.core.shared.lock().unwrap();
            s.notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
        }
        let mut window = Window::new(&f, 640.0, 400.0);
        window.draw();
        let sentence = lang.t(Msg::AppClickRestores);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
        let at_first = window.widget(sentence).rect;
        for turn in 0..40 {
            let rect = window.widget(sentence).rect;
            assert!(screen.contains_rect(rect) && rect == at_first, "{lang:?} {turn}: {rect:?}");
            window.frame(vec![
                // Over the list, which scrolls in its own area below the count and the buttons.
                egui::Event::PointerMoved(egui::pos2(at_first.center().x, window.size.y - 130.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -200.0),
                    modifiers: Default::default(),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                },
            ]);
            window.draw();
        }
        let restore = window.all(lang.t(Msg::AppRestore)).pop().expect("the last button");
        assert!(screen.contains_rect(restore.rect) && restore.rect.top() >= at_first.bottom(), "{lang:?}: {:?}", restore.rect);
    }
}

#[test]
fn a_restore_button_stays_whole_after_a_long_path() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("quarantine-button-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            listed_only(&f, 3, true);
            open_screen(&f);
            let mut window = Window::new(&f, width, height);
            window.draw();
            // The central area ends at the window's side margin.
            let edge = width - if width > 900.0 { 20.0 } else { 10.0 };
            let buttons = window.all(lang.t(Msg::AppRestore));
            assert_eq!(buttons.len(), 3);
            for b in buttons {
                assert!(b.rect.right() <= edge && b.rect.width() > b.rect.height(), "{width} {lang:?}: {:?} (edge {edge})", b.rect);
            }
        }
    }
}

#[test]
fn a_change_that_panics_leaves_the_quarantine_ready_for_the_next() {
    let f = Fixture::new("quarantine-panic");
    let held = hold(&f, &["CachedData"], true);
    open_screen(&f);
    settle_list(&f);
    // It panics with the change lock held.
    f.core.fake.breaks.store(true, Ordering::SeqCst);
    f.core.start_restore(&held[0].id);
    until("the quarantine to be free", || !busy(&f));
    assert!(last(&f).is_none() && PathBuf::from(&held[0].stored).exists());
    f.core.start_restore(&held[0].id);
    assert_eq!(done(&f), Change::Restored(held[0].original.clone()));
}

#[test]
fn an_agent_call_while_a_confirmation_is_prepared_does_not_cancel_it() {
    let f = Fixture::new("quarantine-preparing");
    listed_only(&f, 1, true);
    open_screen(&f);
    let mut agent = Agent::connect(&f);
    let id = f.core.test_begin_prepare().expect("prepares");
    agent.call("system_items", json!({}));
    let _ = agent.result();
    assert!(f.core.shared.lock().unwrap().view == View::Quarantine);
    f.core.test_prepare(id, false);
    assert!(confirm(&f).is_some_and(|c| c.id == id));
}

#[test]
fn a_preparation_that_opens_nothing_holds_the_screen_no_longer() {
    let f = Fixture::new("quarantine-prepared");
    open_screen(&f);
    let held = || f.core.shared.lock().unwrap().held();
    // Nothing to delete.
    let id = f.core.test_begin_prepare().expect("prepares");
    assert!(held());
    f.core.test_prepare(id, false);
    assert!(!held());
    // Another screen is up by the time the list is ready.
    let id = f.core.test_begin_prepare().expect("prepares");
    f.core.shared.lock().unwrap().view = View::Space;
    f.core.test_prepare(id, false);
    assert!(!held());
}

#[test]
fn a_list_read_before_a_change_finished_never_replaces_the_one_it_left() {
    let f = Fixture::new("quarantine-older");
    let held = hold(&f, &["CachedData"], true);
    open_screen(&f);
    let count = || f.core.shared.lock().unwrap().quarantine.items.as_ref().map(|i| i.len());

    // A restore finishes between the read and the store.
    let older = f.core.read_quarantine();
    settle_list(&f);
    f.core.start_restore(&held[0].id);
    assert!(matches!(done(&f), Change::Restored(_)));
    f.core.show_quarantine(older);
    assert_eq!(count(), Some(0));

    // So does an apply.
    let older = f.core.read_quarantine();
    let cache = f.cache("GPUCache");
    let plan = f.plan(&[&cache]);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    f.core.approve(id);
    assert!(agent.result().is_ok());
    f.core.show_quarantine(older);
    assert_eq!(count(), Some(1));

    // With no change in between, what was read is shown.
    hold(&f, &["Cache"], true);
    f.core.refresh_quarantine();
    assert_eq!(count(), Some(2));
}

#[test]
fn a_deletion_that_deletes_nothing_says_so_with_the_reasons() {
    for (lang, sentence) in [(Lang::En, "Nothing was deleted."), (Lang::PtBr, "Nada foi apagado.")] {
        let change = Change::Deleted { deleted: 0, bytes: 0, left: vec![("demo".into(), Left::NotAsListed)] };
        assert_eq!(change.text(lang), sentence);
        assert_eq!(change.details(lang).len(), 1);
    }
}

#[test]
fn a_thread_that_cannot_start_is_not_blamed_on_windows_hello() {
    let f = Fixture::new("quarantine-no-thread");
    let held = hold(&f, &["CachedData"], true);
    age(&f, &held, 8);
    f.hello(true);
    open_screen(&f);
    let said = Change::NotStarted("no more threads".into());
    let check = |what: &str| {
        assert_eq!(last(&f), Some(said.clone()), "{what}");
        assert!(!busy(&f) && !f.core.shared.lock().unwrap().held(), "{what}");
    };
    let c = ask_to_delete(&f, false);
    settle(&f, c.id);
    f.core.fake.no_threads.store(true, Ordering::SeqCst);
    f.core.confirm_delete(c.id);
    check("the deletion");
    f.core.start_restore(&held[0].id);
    check("the restore");
    f.core.start_delete(false);
    check("the preparation");
    assert!(!said.text(Lang::En).contains("Hello"));
    assert!(f.core.fake.messages().is_empty());

    // Nor on the approval card.
    let cache = f.cache("GPUCache");
    let plan = f.plan(&[&cache]);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    f.core.approve(id);
    let card = f.card().expect("still open");
    assert!(!card.busy && card.error.is_none() && card.not_started.is_some());
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert!(window.shows("It could not start (no more threads)") && !window.shows("did not verify"), "{:#?}", window.widgets);
    f.core.reject(id);
    assert!(agent.result().is_ok());
}

#[test]
fn nothing_to_delete_is_forgotten_when_the_person_leaves_the_screen() {
    let f = Fixture::new("quarantine-forgotten");
    open_screen(&f);
    f.core.start_delete(false);
    until("the sentence", || last(&f) == Some(Change::NothingToDelete));
    f.core.set_view(View::Space);
    assert_eq!(last(&f), None);
}

#[test]
fn the_arrow_and_page_keys_scroll_the_confirmation_and_skip_no_row() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let f = Fixture::new(&format!("quarantine-keys-{width}"));
        listed_only(&f, 48, true);
        f.hello(true);
        open_screen(&f);
        ask_to_delete(&f, false);
        let mut window = Window::new(&f, width, height);
        window.draw();
        // Each item is its path with the line of its size and rule below it. A row counts once
        // what was shown of it, over the key presses, covers it without a gap.
        let report = |window: &Window, seen: &mut Seen| {
            let mut list: Vec<_> = window.widgets.iter().filter(|w| w.text.starts_with(r"C:\") || w.text.starts_with("Unknown item")).collect();
            list.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
            assert_eq!(list.len(), 96);
            for (i, w) in list.iter().enumerate() {
                seen.report(i / 2, i % 2, w.rect, window.app.confirm_visible());
            }
        };
        for (from, key) in [(Key::Home, Key::ArrowDown), (Key::Home, Key::PageDown), (Key::End, Key::ArrowUp), (Key::End, Key::PageUp)] {
            window.key(from);
            let mut seen = Seen::new([2; 48]);
            report(&window, &mut seen);
            assert!(seen.unseen() > 0, "{width}: the list does not fit");
            let mut top = f32::NAN;
            for _ in 0..500 {
                window.key(key);
                report(&window, &mut seen);
                let now = window.widgets.iter().find(|w| w.text.ends_with("-00")).expect("the first item").rect.top();
                if now == top {
                    break;
                }
                top = now;
            }
            assert_eq!(seen.unseen(), 0, "{width} {key:?}: part of a row was skipped");
        }
    }
}

#[test]
fn up_and_down_scroll_the_confirmation_and_leave_the_focus_on_the_answer() {
    let f = Fixture::new("quarantine-arrows");
    listed_only(&f, 48, true);
    f.hello(true);
    open_screen(&f);
    let c = ask_to_delete(&f, false);
    see_all(&f, c.id);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    arrows_scroll_and_keep_the_focus(&mut window, [WITH_HELLO, "Cancel"], "name-00");
    assert!(f.core.fake.messages().is_empty());
}

#[test]
fn no_frame_is_asked_for_while_windows_hello_asks() {
    let f = Fixture::new("quarantine-still");
    let held = hold(&f, &["CachedData"], true);
    age(&f, &held, 8);
    f.hello(true);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    let asking = Lang::En.t(Msg::PresenceHelloPrompt);
    let still = |window: &mut Window, question: usize| {
        until("the question", || f.core.fake.messages().len() == question + 1);
        // Never settles while anything on screen spins.
        window.draw();
        assert!(window.shows(asking), "{:#?}", window.widgets);
        assert_eq!(window.frame(Vec::new()), Duration::MAX);
        f.core.fake.answer(question, false);
        done(&f);
        window.draw();
        assert!(!window.shows(asking));
    };
    f.core.start_restore(&held[0].id);
    still(&mut window, 0);
    let c = ask_to_delete(&f, false);
    settle(&f, c.id);
    f.core.confirm_delete(c.id);
    still(&mut window, 1);

    // The change itself spins: here it waits for another one, with the click as its proof.
    f.hello(false);
    open_screen(&f);
    window.draw();
    let other = f.core.hold_changes();
    settle_list(&f);
    f.core.start_restore(&held[0].id);
    assert_ne!(window.frame(Vec::new()), Duration::MAX);
    assert_ne!(window.frame(Vec::new()), Duration::MAX, "the spinner");
    assert!(!window.shows(asking));
    drop(other);
    assert!(matches!(done(&f), Change::Restored(_)));
}

#[test]
fn a_scroll_bar_marks_what_does_not_fit_in_a_confirmation() {
    let f = Fixture::new("quarantine-bars");
    listed_only(&f, 48, true);
    f.hello(true);
    open_screen(&f);
    ask_to_delete(&f, false);
    let mut window = Window::new(&f, 640.0, 400.0);
    window.draw();
    assert!(window.app.confirm_bars().0 > 0.0, "the list: {:?}", window.app.confirm_bars());

    // One item and one sentence fit: no bar.
    let f = Fixture::new("quarantine-no-bars");
    listed_only(&f, 1, true);
    f.hello(true);
    open_screen(&f);
    ask_to_delete(&f, false);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert_eq!(window.app.confirm_bars(), (0.0, 0.0));
}

#[test]
fn a_click_that_approves_a_restore_waits_again_when_the_list_moves() {
    let f = Fixture::new("quarantine-restore-moved");
    let held = hold(&f, &["CachedData"], true);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    let before = window.widget("Restore").rect;
    // A message arrives above the list and pushes it down.
    f.core.shared.lock().unwrap().notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
    window.draw();
    assert!(window.widget("Restore").rect.top() > before.top() + 1.0);
    window.click("Restore");
    assert!(!busy(&f) && last(&f).is_none() && PathBuf::from(&held[0].stored).exists(), "the list had just moved");
    f.core.fake.advance(Duration::from_millis(500));
    window.click("Restore");
    assert_eq!(done(&f), Change::Restored(held[0].original.clone()));
}

#[test]
fn scrolling_the_list_makes_a_click_that_approves_a_restore_wait_again() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        let f = Fixture::new(&format!("quarantine-restore-scrolled-{width}"));
        listed_only(&f, 48, true);
        open_screen(&f);
        let mut window = Window::new(&f, width, height);
        window.draw();
        f.core.fake.advance(Duration::from_millis(500));
        let buttons = window.all("Restore");
        let first = buttons[0].rect;
        window.frame(vec![
            egui::Event::PointerMoved(first.center()),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -10.0),
                modifiers: Default::default(),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ]);
        window.draw();
        let moved = window.all("Restore");
        assert!(moved[0].rect.top() < first.top() - 1.0, "{width}: the list did not scroll");
        let at = moved[0].rect.center();
        window.click_at(at);
        assert!(!busy(&f) && last(&f).is_none(), "{width}: the list had just moved: {:?}", last(&f));
        f.core.fake.advance(Duration::from_millis(500));
        window.click_at(at);
        // These entries have nothing stored: the engine's refusal shows the click counted.
        assert!(matches!(done(&f), Change::RestoreRefused(_) | Change::NotAsListed), "{width}");
    }
}

#[test]
fn a_move_of_more_than_one_point_restarts_the_wait_and_less_does_not() {
    let f = Fixture::new("quarantine-restore-place");
    let held = hold(&f, &["CachedData"], true);
    open_screen(&f);
    let listing = f.core.shared.lock().unwrap().quarantine.listing();
    let base = Place { top: 100.0, left: 10.0, width: 300.0, offset: 0.0, ..Default::default() };
    let untouched = || !busy(&f) && last(&f).is_none() && PathBuf::from(&held[0].stored).exists();
    let moved = [
        Place { top: 101.5, ..base },
        Place { left: 11.5, ..base },
        Place { width: 298.5, ..base },
        Place { offset: 1.5, ..base },
    ];
    for place in moved {
        f.core.list_drawn(listing.clone(), base);
        f.core.fake.advance(Duration::from_millis(500));
        f.core.list_drawn(listing.clone(), place);
        f.core.start_restore(&held[0].id);
        assert!(untouched(), "{place:?}");
    }
    f.core.list_drawn(listing.clone(), base);
    f.core.fake.advance(Duration::from_millis(500));
    f.core.list_drawn(listing, Place { top: 101.0, ..base });
    f.core.start_restore(&held[0].id);
    assert_eq!(done(&f), Change::Restored(held[0].original.clone()));
}

#[test]
fn a_deletion_that_failed_half_way_does_not_say_that_nothing_was_deleted() {
    let failed = Left::Refused(PurgeRefusal::DeleteFailed { error: "access denied".into() });
    let left = vec![("demo".to_string(), failed), ("other".to_string(), Left::NotAsListed)];
    for (lang, sentence, line) in [
        (Lang::En, "No item was deleted completely.", "demo: could not be deleted completely; part of it may be gone (access denied)."),
        (
            Lang::PtBr,
            "Nenhum item foi apagado por completo.",
            "demo: não foi possível apagar por completo; parte pode já ter sido apagada (access denied).",
        ),
    ] {
        let none = Change::Deleted { deleted: 0, bytes: 0, left: left.clone() };
        assert_eq!(none.text(lang), sentence);
        assert_eq!(none.details(lang)[0], line);
        assert!(none.details(lang)[1].contains("other"));
        // With some deleted whole, the count of those stands, and the line stays.
        let some = Change::Deleted { deleted: 1, bytes: 10, left: left.clone() };
        assert!(some.text(lang) != sentence && some.details(lang)[0] == line);
    }
}

#[test]
fn a_change_that_finishes_while_a_confirmation_is_prepared_is_not_lost() {
    let f = Fixture::new("quarantine-prepare-change");
    let held = hold(&f, &["CachedData"], true);
    age(&f, &held, 8);
    open_screen(&f);
    let (reached, has_read) = mpsc::channel();
    let (release, released) = mpsc::channel();
    *f.core.fake.after_read.lock().unwrap() = Some((reached, released));
    let id = f.core.test_begin_prepare().expect("prepares");
    let core = f.core.clone();
    let preparing = std::thread::spawn(move || core.test_prepare(id, false));
    has_read.recv_timeout(WAIT).expect("the quarantine was read");

    // An apply finishes between the reading and the storing.
    let cache = f.cache("GPUCache");
    let plan = f.plan(&[&cache]);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let request = f.settle();
    f.core.approve(request);
    assert!(agent.result().is_ok());
    release.send(()).unwrap();
    preparing.join().unwrap();

    let s = f.core.shared.lock().unwrap();
    assert_eq!(s.quarantine.items.as_ref().map(|i| i.len()), Some(2), "the older list replaced the newer one");
    assert!(s.quarantine.confirm.as_ref().is_some_and(|c| c.id == id && c.items.len() == 1));
}

#[test]
fn a_change_whose_thread_cannot_start_waits_for_no_lock_and_reads_no_disk() {
    let f = Fixture::new("quarantine-no-thread-still");
    let held = hold(&f, &["CachedData"], true);
    f.hello(true);
    open_screen(&f);
    hold(&f, &["GPUCache"], true);
    f.core.fake.no_threads.store(true, Ordering::SeqCst);
    // Another change holds the lock.
    let other = f.core.hold_changes();
    let core = f.core.clone();
    let id = held[0].id.clone();
    let click = std::thread::spawn(move || core.start_restore(&id));
    until("the click to return", || click.is_finished());
    drop(other);
    click.join().unwrap();
    assert!(!busy(&f));
    assert_eq!(last(&f), Some(Change::NotStarted("no more threads".into())));
    assert_eq!(f.core.shared.lock().unwrap().quarantine.items.as_ref().map(|i| i.len()), Some(1), "the list was read again");
}

/// How many items of the open confirmation were not shown yet.
fn unseen(f: &Fixture) -> usize {
    confirm(f).expect("a confirmation").seen.unseen()
}

/// Pages down, with the keyboard, until every item was shown.
fn page_through(f: &Fixture, window: &mut Window) {
    for _ in 0..200 {
        if unseen(f) == 0 {
            return;
        }
        window.key(Key::PageDown);
    }
    panic!("{} items were never shown", unseen(f));
}

#[test]
fn a_deletion_needs_its_whole_list_seen_also_past_the_button() {
    let f = Fixture::new("quarantine-purge-unseen");
    listed_only(&f, 2, true);
    f.hello(true);
    open_screen(&f);
    let c = ask_to_delete(&f, false);
    // Drawn long enough ago, and only the first item was reported.
    f.core.confirm_drawn(c.id);
    f.core.fake.advance(Duration::from_millis(500));
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
    f.core.confirm_rows_shown(c.id, Lang::En, &[(0, 0, area), (0, 1, area), (1, 0, area)], area);
    f.core.confirm_delete(c.id);
    let refused = confirm(&f).is_some_and(|x| x.id == c.id) && !busy(&f);
    // An accepted click has a question open that nothing answers yet: not waited for.
    guard_assert!("purge-seen", refused && held_ids(&f).len() == 2, "a deletion was accepted with its list not seen");
    f.core.confirm_rows_shown(c.id, Lang::En, &[(1, 1, area)], area);
    f.core.confirm_delete(c.id);
    until("the question", || !f.core.fake.messages().is_empty());
    f.core.fake.answer(0, true);
    assert!(matches!(done(&f), Change::Deleted { deleted: 2, .. }));
    assert!(held_ids(&f).is_empty());
}

#[test]
fn rows_of_a_cancelled_confirmation_leave_the_open_one_unseen() {
    let f = Fixture::new("quarantine-purge-old-rows");
    listed_only(&f, 1, true);
    open_screen(&f);
    let old = ask_to_delete(&f, false);
    f.core.cancel_delete(old.id);
    let open = ask_to_delete(&f, false);
    assert_ne!(old.id, open.id);
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
    let changed = f.core.confirm_rows_shown(old.id, Lang::En, &[(0, 0, area), (0, 1, area)], area);
    assert!(!changed && unseen(&f) == 1, "rows of a cancelled confirmation counted");
}

#[test]
fn a_long_confirmation_is_enabled_by_scrolling_it_and_deletes_with_the_keyboard_alone() {
    for (lang, key) in [(Lang::En, Key::Enter), (Lang::PtBr, Key::Space)] {
        let f = Fixture::new(&format!("quarantine-purge-long-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        listed_only(&f, 48, true);
        open_screen(&f);
        ask_to_delete(&f, false);
        let mut window = Window::new(&f, 640.0, 400.0);
        window.draw();
        // Past the half second, so that what keeps the button off is the list alone.
        f.core.fake.advance(Duration::from_millis(500));
        window.draw();
        let yes = lang.t(Msg::AppDeleteForGood);
        assert!(window.widget(yes).disabled && !window.widget(lang.t(Msg::AppCancel)).disabled);
        let sign = |n: usize| lang.fmt(Msg::AppUnseenPurge, &[("n", &n.to_string()), ("m", "48")]);
        assert!(unseen(&f) > 40);
        assert!(inside(&window, &sign(unseen(&f))), "{lang:?}: the sign follows the count: {:#?}", window.widgets);

        page_through(&f, &mut window);
        // The click counts once the half second is over.
        f.core.fake.advance(Duration::from_millis(500));
        window.draw();
        assert!(!window.widget(yes).disabled);
        assert!(!window.shows(&sign(1)) && !window.shows(&sign(0)));
        f.core.fake.advance(Duration::from_millis(500));
        window.tab_to(window.widget(yes).rect.center());
        window.key(key);
        assert!(matches!(done(&f), Change::Deleted { deleted: 48, .. }), "{lang:?}: {:?}", last(&f));
        assert!(held_ids(&f).is_empty());
    }
}

#[test]
fn nothing_of_a_confirmation_counts_as_seen_in_a_window_without_focus() {
    let f = Fixture::new("quarantine-purge-unfocused");
    listed_only(&f, 1, true);
    open_screen(&f);
    ask_to_delete(&f, false);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.focused = false;
    window.draw();
    assert_eq!(unseen(&f), 1);
    // Past the half second, so that what keeps the button off is the list alone.
    f.core.fake.advance(Duration::from_millis(500));
    window.draw();
    assert!(window.widget("Delete for good").disabled);
    window.focused = true;
    window.draw();
    assert_eq!(unseen(&f), 0);
    // The click counts once the half second is over.
    f.core.fake.advance(Duration::from_millis(500));
    window.draw();
    assert!(!window.widget("Delete for good").disabled);
}

#[test]
fn rows_of_a_confirmation_under_an_open_menu_are_not_seen() {
    let f = Fixture::new("quarantine-purge-popup");
    listed_only(&f, 1, true);
    open_screen(&f);
    ask_to_delete(&f, false);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.focused = false;
    window.draw();
    window.open_menu();
    window.draw();
    window.focused = true;
    window.draw();
    assert!(window.find(MENU_ENTRY).is_some(), "the menu is open");
    assert_eq!(unseen(&f), 1);
    window.key(Key::Escape);
    assert!(window.find(MENU_ENTRY).is_none());
    assert_eq!(unseen(&f), 0);
}

#[test]
fn rows_of_a_confirmation_under_a_tooltip_of_the_strip_are_not_seen() {
    let f = Fixture::new("quarantine-purge-tooltip");
    listed_only(&f, 48, true);
    // With an agent the strip's buttons are on, and have their tooltips.
    let _agent = Agent::connect(&f);
    open_screen(&f);
    ask_to_delete(&f, false);
    let mut window = Window::new(&f, 427.0, 267.0);
    window.focused = false;
    window.draw();
    let button = window.hover("Pause agent");
    for _ in 0..8 {
        window.key(Key::PageDown);
    }
    let tip = window.tooltip(&button);
    assert!(window.widgets.iter().any(|w| w.text.contains("long-name") && w.rect.intersects(tip)), "no row under {tip:?}: {:#?}", window.widgets);
    window.focused = true;
    window.draw();
    assert_eq!(unseen(&f), 48);
    window.frame(vec![egui::Event::PointerGone]);
    window.draw();
    assert!(unseen(&f) < 48, "{}", unseen(&f));
}

#[test]
fn a_deletion_is_asked_of_windows_hello_when_it_appears_by_the_click() {
    let f = Fixture::new("quarantine-hello-appears");
    let held = hold(&f, &["CachedData"], true);
    age(&f, &held, 8);
    open_screen(&f);
    let c = ask_to_delete(&f, false);
    assert!(!c.hello);
    settle(&f, c.id);
    f.hello(true);
    f.core.confirm_delete(c.id);
    until("the question, or a deletion without one", || !f.core.fake.messages().is_empty() || !busy(&f));
    let asked = f.core.fake.messages().len() == 1;
    if asked {
        f.core.fake.answer(0, false);
    }
    let change = done(&f);
    guard_assert!("click-proof", asked && held_ids(&f).len() == 1, "the click deleted with Windows Hello set up: {change:?}");
    assert!(matches!(change, Change::NotProven(_)), "{change:?}");
}

#[test]
fn a_press_on_delete_that_began_before_it_counts_does_not_count_when_released_after() {
    use crate::review_tests::{hold_over_the_wait, By};
    for by in [By::Mouse, By::Touch, By::Enter, By::Space] {
        let f = Fixture::new(&format!("quarantine-press-{by:?}"));
        listed_only(&f, 1, true);
        f.hello(true);
        open_screen(&f);
        let a = ask_to_delete(&f, false);
        see_all(&f, a.id);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        let at = window.widget(WITH_HELLO).rect.center();
        if matches!(by, By::Enter | By::Space) {
            window.tab_to(at);
        }
        hold_over_the_wait(&f, &mut window, by, at);
        guard_assert!("answer-press", confirm(&f).is_some_and(|c| c.id == a.id) && !busy(&f), "{by:?}: a press that began early deleted");
    }
}

#[test]
fn a_confirmation_of_one_item_is_said_in_the_singular() {
    for (lang, sign) in [(Lang::En, "The item was not shown yet."), (Lang::PtBr, "O item ainda não apareceu.")] {
        let f = Fixture::new(&format!("quarantine-one-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        listed_only(&f, 1, true);
        open_screen(&f);
        ask_to_delete(&f, false);
        let mut window = Window::new(&f, 1120.0, 720.0);
        // Nothing counts as seen without the focus, so the sign stays.
        window.focused = false;
        window.draw();
        let title = lang.fmt(Msg::AppConfirmDelete, &[("size", &wdc_core::fmt::bytes(lang, 1_000_000))]);
        for text in [title.as_str(), lang.t(Msg::AppConfirmNoUndoOne), sign] {
            assert!(window.widgets.iter().any(|w| w.text.starts_with(text)), "{lang:?}: {text}: {:#?}", window.widgets);
        }
    }
}

#[test]
fn the_smallest_confirmation_with_notices_keeps_two_lines_of_list_and_is_read_to_its_end() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("quarantine-smallest-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        listed_only(&f, 3, true);
        f.hello(true);
        open_screen(&f);
        ask_to_delete(&f, false);
        {
            let mut s = f.core.shared.lock().unwrap();
            s.notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
            s.notice.push(Who::Agent("Demo Agent".into()), Asked::Plan("d3m0".into()), Why::Busy);
            s.follow(View::Growth, Who::You);
        }
        // 640x400 enlarged to 200%.
        let mut window = Window::new(&f, 320.0, 200.0);
        window.draw();
        // Two lines of the list's text are 34 points.
        assert!(window.app.confirm_height() >= 34.0, "{lang:?}: {}", window.app.confirm_height());
        let yes = lang.t(Msg::AppDeleteHello);
        assert!(inside(&window, yes) && inside(&window, lang.t(Msg::AppCancel)), "{lang:?}: {:#?}", window.widgets);
        // The notices are there, at the start of what scrolls.
        assert!(window.find(lang.t(Msg::NoticeDismiss)).is_some(), "{lang:?}: {:#?}", window.widgets);
        page_through(&f, &mut window);
        f.core.fake.advance(Duration::from_millis(500));
        window.draw();
        assert!(!window.widget(yes).disabled, "{lang:?}");
    }
}

/// The folders the VS Code caches rule knows.
const CACHES: [&str; 5] = ["Cache", "CachedData", "CachedExtensionVSIXs", "Code Cache", "GPUCache"];

/// The row of the list whose name starts with `name`.
fn row_named(window: &Window, name: &str) -> egui::Rect {
    let row = |w: &&crate::testing::Widget| w.role == egui::accesskit::Role::Button && w.text.starts_with(name) && w.text.contains(',');
    window.widgets.iter().find(row).unwrap_or_else(|| panic!("no row {name:?} in {:#?}", window.widgets)).rect
}

fn wheel(window: &mut Window, down: f32) {
    let at = egui::pos2(window.size.x / 2.0, window.size.y * 0.6);
    window.frame(vec![
        egui::Event::PointerMoved(at),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -down),
            modifiers: Default::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        },
    ]);
    window.draw();
}

/// Whether this text is painted whole where it shows.
fn painted_whole(window: &Window, text: &str) -> bool {
    window.painted.iter().any(|p| p.text == text && p.clip.expand(0.5).contains_rect(p.ink))
}

/// Where the navigation begins.
fn nav_top(window: &Window) -> f32 {
    let tabs = window.widgets.iter().filter(|w| w.role == egui::accesskit::Role::Tab);
    tabs.map(|w| w.rect.top()).fold(window.size.y, f32::min)
}

/// Scrolls down until this text is painted whole where it shows. A text taller than what shows
/// never is: there every part of it, top to bottom without a gap, has to have shown.
fn brought_on_screen(window: &mut Window, text: &str) {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size);
    // How far down from its top a taller text has shown.
    let mut seen = 0.0_f32;
    for _ in 0..200 {
        if painted_whole(window, text) {
            return;
        }
        for p in window.painted.iter().filter(|p| p.text == text) {
            let shows = p.clip.intersect(screen).expand(0.5);
            let taller = p.ink.height() > shows.height();
            if taller && shows.x_range().contains(p.ink.left()) && shows.x_range().contains(p.ink.right()) {
                if shows.top() - p.ink.top() <= seen {
                    seen = seen.max(shows.bottom() - p.ink.top());
                }
                if seen >= p.ink.height() {
                    return;
                }
            }
        }
        wheel(window, 10.0);
    }
    panic!("{text:?} is never all shown ({seen} from its top): {:#?}", window.widgets);
}

#[test]
fn a_group_header_opens_and_closes_and_does_nothing_else() {
    let f = Fixture::new("quarantine-header");
    let held = hold(&f, &CACHES, true);
    // Five more, of no rule the app has: each is a row of its own, with its button.
    listed_only(&f, 5, true);
    f.hello(true);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    // The row of the VS Code caches starts closed: the only buttons are the other rows'.
    let title = "VS Code cache";
    let id = window.tab_to(row_named(&window, title).center());
    let mut open = false;
    for key in [None, Some(Key::Enter), Some(Key::Space), None] {
        match key {
            None => window.click_at(row_named(&window, title).center()),
            Some(key) => window.key(key),
        }
        window.draw();
        open = !open;
        assert_eq!(window.all("Restore").len(), if open { 10 } else { 5 }, "{key:?}");
        assert!(!busy(&f) && confirm(&f).is_none() && last(&f).is_none() && !f.core.shared.lock().unwrap().held(), "{key:?}");
        assert!(f.core.fake.messages().is_empty(), "{key:?}");
    }
    assert_eq!(window.focused(), Some(id), "the header keeps the focus");
    assert_eq!(quarantine::list(&f.data).len(), 10);
    assert!(held.iter().all(|e| PathBuf::from(&e.stored).exists() && !PathBuf::from(&e.original).exists()));
}

#[test]
fn a_restore_refused_because_the_folder_exists_again_says_so_with_both_paths() {
    for (lang, width, height) in [(Lang::En, 1120.0, 720.0), (Lang::PtBr, 640.0, 400.0), (Lang::En, 320.0, 200.0), (Lang::PtBr, 320.0, 200.0)] {
        let f = Fixture::new(&format!("quarantine-exists-{width}-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        let held = hold(&f, &["CachedData"], true);
        let again = f.cache("CachedData");
        std::fs::write(again.join("new.bin"), b"new").unwrap();
        open_screen(&f);
        let mut window = Window::new(&f, width, height);
        window.draw();
        f.core.fake.advance(Duration::from_millis(500));
        let restore = lang.t(Msg::AppRestore);
        for _ in 0..200 {
            let at = window.widget(restore).rect;
            if at.bottom() <= nav_top(&window) && at.top() >= 60.0 {
                break;
            }
            wheel(&mut window, 10.0);
        }
        f.core.fake.advance(Duration::from_millis(500));
        window.click(restore);
        assert!(matches!(done(&f), Change::RestoreRefused(_)), "{width} {:?}", last(&f));
        window.draw();
        assert!(window.shows(lang.t(Msg::AppExistsAgain)), "{width}: {:#?}", window.widgets);
        for path in [&held[0].original, &held[0].stored] {
            // Scrolled back up first.
            wheel(&mut window, -10_000.0);
            brought_on_screen(&mut window, path);
        }
        assert!(again.join("new.bin").exists() && PathBuf::from(&held[0].stored).join("data.bin").exists());
    }
}

#[test]
fn a_restore_gives_the_item_back_and_says_so() {
    let f = Fixture::new("quarantine-given-back");
    let held = hold(&f, &["CachedData"], true);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.click("Restore");
    assert_eq!(done(&f), Change::Restored(held[0].original.clone()));
    window.draw();
    assert!(PathBuf::from(&held[0].original).join("data.bin").exists());
    assert!(window.find("Restore").is_none(), "the row is gone");
    assert!(window.shows(&Lang::En.fmt(Msg::AppRestored, &[("path", &held[0].original)])), "{:#?}", window.widgets);
    assert!(window.shows(Lang::En.t(Msg::AppHeldEmpty)));
}

#[test]
fn a_refusal_in_a_scrolled_small_window_is_on_screen() {
    let f = Fixture::new("quarantine-refusal-top");
    hold(&f, &CACHES, true);
    for n in &CACHES {
        f.cache(n);
    }
    apart(&f);
    open_screen(&f);
    let mut window = Window::new(&f, 320.0, 200.0);
    window.draw();
    for _ in 0..100 {
        wheel(&mut window, 100.0);
    }
    f.core.fake.advance(Duration::from_millis(500));
    let below = nav_top(&window);
    let at = window.all("Restore").into_iter().map(|w| w.rect).rfind(|r| r.top() >= 60.0 && r.bottom() <= below).expect("a button").center();
    window.click_at(at);
    assert!(matches!(done(&f), Change::RestoreRefused(_)), "{:?}", last(&f));
    window.draw();
    assert!(painted_whole(&window, Lang::En.t(Msg::AppExistsAgain)), "{:#?}", window.painted);
}

#[test]
fn a_row_cut_by_the_end_of_the_list_is_not_seen_until_it_is_scrolled_whole_into_view() {
    let f = Fixture::new("quarantine-half-row");
    listed_only(&f, 12, true);
    f.hello(true);
    open_screen(&f);
    ask_to_delete(&f, false);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    // Measured without focus, so that nothing counts as seen.
    window.focused = false;
    window.draw();
    let under = window.size.y - window.app.confirm_visible().bottom();
    let last = window.widgets.iter().find(|w| w.text.ends_with("-11")).expect("the last path").rect;
    window.size.y = (last.center().y + under).round();
    window.draw();
    let visible = window.app.confirm_visible();
    let last = window.widgets.iter().find(|w| w.text.ends_with("-11")).expect("the last path").rect;
    assert!(last.top() < visible.bottom() - 2.0 && last.bottom() > visible.bottom() + 2.0, "{last:?} {visible:?}");
    window.focused = true;
    window.draw();
    f.core.fake.advance(Duration::from_millis(500));
    window.draw();
    assert_eq!(unseen(&f), 1, "only the row in half is left");
    assert!(window.widget(WITH_HELLO).disabled);
    window.key(Key::End);
    assert_eq!(unseen(&f), 0);
    f.core.fake.advance(Duration::from_millis(500));
    window.draw();
    assert!(!window.widget(WITH_HELLO).disabled);
}

#[test]
fn restore_in_an_opened_row_brings_back_that_folder_only() {
    let f = Fixture::new("quarantine-second-folder");
    let held = hold(&f, &["CachedData", "GPUCache"], true);
    f.hello(true);
    open_screen(&f);
    let mut window = Window::new(&f, 1120.0, 1400.0);
    window.draw();
    window.click_at(row_named(&window, "VS Code cache").center());
    window.draw();
    let second = window.all("Restore")[1].rect;
    // The folder whose path spans the button's middle line, however many lines it wraps to.
    let on_line = |e: &&Entry| window.widgets.iter().any(|w| w.text == e.original && w.rect.y_range().contains(second.center().y));
    let beside: Vec<&Entry> = held.iter().filter(on_line).collect();
    assert_eq!(beside.len(), 1, "one path beside the button: {:#?}", window.widgets);
    let of = beside[0].clone();
    let other = held.iter().find(|e| e.id != of.id).expect("two").clone();
    window.click_at(second.center());
    until("the question", || !f.core.fake.messages().is_empty());
    f.core.fake.answer(0, true);
    assert_eq!(done(&f), Change::Restored(of.original.clone()));
    assert!(PathBuf::from(&of.original).exists() && !PathBuf::from(&other.original).exists());
    assert_eq!(held_ids(&f), [other.id]);
}

#[test]
fn the_confirmation_in_a_narrow_window_never_parts_a_size_from_its_unit() {
    let mut parted = Vec::new();
    for freed in [3_350, 3_350_000, 33_500_000, 3_350_000_000, 33_500_000_000] {
        let f = Fixture::new(&format!("quarantine-whole-{freed}"));
        listed_only(&f, 3, true);
        let mut items = quarantine::list(&f.data);
        items.iter_mut().enumerate().for_each(|(i, e)| (e.bytes_on_disk, e.expected_freed_bytes) = (1 << 40, if i == 0 { freed } else { 0 }));
        std::fs::write(f.data.join("quarantine").join("index.json"), serde_json::to_vec(&items).unwrap()).unwrap();
        f.hello(true);
        f.core.set_view(View::Quarantine);
        until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
        f.core.refresh_quarantine();
        until("the list", || f.core.shared.lock().unwrap().quarantine.listing().items.len() == 3);
        f.core.start_delete(true);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        let mut window = Window::new(&f, 320.0, 480.0);
        window.draw();
        let less = Lang::En.fmt(Msg::ItemFreesUpTo, &[("bytes", &wdc_core::fmt::bytes(Lang::En, freed))]);
        assert!(window.widgets.iter().any(|w| w.text.ends_with(&format!("{less}."))), "{less}: {:#?}", window.widgets);
        assert!(!window.runs.iter().any(|r| r.contains('\u{a0}')), "{:?}", window.runs);
        parted.extend(window.parted_sizes());
    }
    assert!(parted.is_empty(), "{parted:?}");
}
