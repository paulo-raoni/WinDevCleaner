//! The held list of the quarantine screen, as it is laid out.

use std::sync::Arc;

use eframe::egui;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::{self, Entry};
use wdc_core::rules::Class;

use crate::core::View;
use crate::testing::{until, Fixture, Window};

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
        let delete = window.widget(lang.t(Msg::AppPurgeOld)).rect;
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
        assert_eq!(window.widget(lang.t(Msg::AppPurgeOld)).rect, delete, "{lang:?}: the head moved with the list");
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
