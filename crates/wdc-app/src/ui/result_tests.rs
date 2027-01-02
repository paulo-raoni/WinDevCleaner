//! The result of an apply: what it says first, its table, and each item that did not leave as
//! asked, with why.

use std::sync::Arc;
use std::time::Duration;

use wdc_core::apply::{ApplyReport, ItemOutcome, Skip};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::presence::{Method, Proof};
use wdc_core::quarantine::{Entry, PurgeOutcome, PurgeRefusal, PurgeReport, VolumeMeasure};
use wdc_core::rules::Class;

use super::{detail, heading, next, table, Next, Outcome};
use crate::core::{Since, View};
use crate::platform::Settings;
use crate::testing::{Fixture, Window};
use crate::ui::kit::{motion, Palette};
use crate::ui::plan::tests::{nothing_is_cut_at_a_side, read_through, scan_of_demo};

const MIB: u64 = 1 << 20;

fn path(n: usize) -> String {
    format!(r"C:\Users\demo\AppData\demo-item-{n:02}")
}

fn entry(n: usize) -> Entry {
    Entry {
        id: n.to_string(),
        plan_hash: "demo".into(),
        original: path(n),
        stored: format!(r"C:\q\{n}"),
        file_id: n.to_string(),
        is_dir: true,
        rule_id: "vscode-caches".into(),
        class: Class::RegenerableCache,
        bytes_on_disk: MIB,
        expected_freed_bytes: MIB,
        moved_at: 1000,
        explained: true,
    }
}

fn volume(volume: &str, free_before: Option<u64>, free_after: Option<u64>) -> VolumeMeasure {
    VolumeMeasure { volume: volume.into(), free_before, free_after, expected_freed_bytes: 0 }
}

/// A report of `moved` items moved and `skipped` more that were missing.
fn report(moved: usize, skipped: usize) -> ApplyReport {
    let item = |n: usize| ItemOutcome {
        path: path(n),
        rule_id: "vscode-caches".into(),
        expected_freed_bytes: MIB,
        moved: (n < moved).then(|| entry(n)),
        skipped: (n >= moved).then_some(Skip::Missing),
    };
    ApplyReport {
        plan_hash: "demo".into(),
        items: (0..moved + skipped).map(item).collect(),
        moved,
        skipped,
        moved_bytes: moved as u64 * MIB,
        skipped_bytes: skipped as u64 * MIB,
        purged_bytes: None,
        expected_freed_bytes: moved as u64 * MIB,
        volumes: vec![volume(r"C:\", Some(100 * MIB), Some(100 * MIB)), volume(r"D:\", Some(10 * MIB), None)],
        purge: None,
        quarantine_held_bytes: moved as u64 * MIB,
        proof: Proof::new(Method::AppApproval),
    }
}

/// The deletion of the moved items: each with why it was not deleted, if it was not.
fn purged(mut r: ApplyReport, refused: Vec<Option<PurgeRefusal>>) -> ApplyReport {
    let items: Vec<PurgeOutcome> = refused
        .into_iter()
        .enumerate()
        .map(|(n, refused)| PurgeOutcome { id: n.to_string(), original: path(n), bytes_on_disk: MIB, purged: refused.is_none(), refused })
        .collect();
    let bytes = items.iter().filter(|i| i.purged).count() as u64 * MIB;
    let volumes = vec![volume(r"C:\", Some(100 * MIB), Some(100 * MIB + bytes))];
    r.purged_bytes = Some(bytes);
    r.purge = Some(PurgeReport { items, purged_bytes: bytes, volumes, quarantine_held_bytes: 0 });
    r
}

fn failed() -> Option<PurgeRefusal> {
    Some(PurgeRefusal::DeleteFailed { error: "demonstration: access denied".into() })
}

fn value(rows: &[(String, String)], label: &str) -> String {
    rows.iter().find(|r| r.0 == label).unwrap_or_else(|| panic!("{label}: {rows:?}")).1.clone()
}

fn says(r: &ApplyReport) -> (String, String, Vec<(String, String)>) {
    let o = Outcome::of(r);
    (heading(Lang::En, r, &o), detail(Lang::En, r, &o), table(Lang::En, r, &o))
}

#[test]
fn a_move_says_how_many_of_how_many_and_that_it_freed_nothing() {
    let (title, sentence, rows) = says(&report(2, 1));
    assert_eq!(title, "2.00 MB moved");
    assert_eq!(sentence, "Items moved to quarantine: 2 of 3. Moving did not free space: they still take up the disk.");
    assert_eq!(value(&rows, "Moved"), "2.00 MB  ·  2 items");
    assert_eq!(value(&rows, "Freed now"), "0 GB");
    assert_eq!(value(&rows, "Free on C:"), "before 100 MB, after 100 MB");
    assert_eq!(value(&rows, "Free on D:"), "not measured");
    assert_eq!(value(&rows, "Held in quarantine"), "2.00 MB");
}

#[test]
fn nothing_moved_is_said_first() {
    let (title, sentence, _) = says(&report(0, 2));
    assert_eq!(title, "Nothing was moved");
    assert!(sentence.starts_with("Items moved to quarantine: 0 of 2."), "{sentence}");
}

#[test]
fn a_partial_deletion_reads_neither_as_deleted_nor_as_nothing_deleted() {
    let (title, sentence, rows) = says(&purged(report(2, 0), vec![None, None]));
    assert_eq!(title, "2.00 MB deleted for good");
    assert_eq!(sentence, "Items deleted for good: 2 of 2. They cannot be restored.");
    assert_eq!(value(&rows, "Freed now"), "Up to 2.00 MB");
    assert_eq!(value(&rows, "Free on C:"), "before 100 MB, after 102 MB");

    let (title, sentence, rows) = says(&purged(report(1, 0), vec![failed()]));
    assert_eq!(title, "1.00 MB moved");
    assert_eq!(sentence, "Items moved to quarantine: 1 of 1. It was not deleted completely.");
    assert_eq!(value(&rows, "Freed now"), "Unknown");

    let (title, sentence, rows) = says(&purged(report(2, 0), vec![None, failed()]));
    assert_eq!(title, "1.00 MB deleted for good");
    assert!(sentence.contains("Of those, deleted for good: 1."), "{sentence}");
    assert_eq!(value(&rows, "Freed now"), "Unknown");
}

#[test]
fn everything_moved_was_deleted_reads_so_when_another_item_was_skipped() {
    let r = purged(report(2, 1), vec![None, None]);
    let (title, sentence, _) = says(&r);
    assert_eq!(title, "2.00 MB deleted for good");
    assert_eq!(sentence, Lang::En.fmt(Msg::AppResultDeletedDetail, &[("d", "2"), ("n", "2"), ("m", "3")]));
    assert!(next(&r, &Outcome::of(&r)) == Next::Space);
}

#[test]
fn each_item_skipped_refused_or_half_deleted_is_named_with_its_reason() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let f = Fixture::new(&format!("result-items-{width}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            // Twelve items moved: four deleted, four refused, four failed; twelve more skipped.
            let why = |n: usize| match n / 4 {
                0 => None,
                1 => Some(PurgeRefusal::NotExplained),
                _ => failed(),
            };
            let r = purged(report(12, 12), (0..12).map(why).collect());
            f.core.shared.lock().unwrap().approval.last_apply = Some(Arc::new(r));
            f.core.set_view(View::Plan);
            let mut window = Window::new(&f, width, height);
            window.draw();
            let read = read_through(&mut window);
            let has = |text: &str| read.iter().any(|t| t == text);
            for n in 4..8 {
                assert!(has(&path(n)), "{width} {lang:?}: refused {n}");
            }
            // The path on its line, as the others, and below it why, without the path again.
            let line = lang.fmt(Msg::AppDeletedInPart, &[("path", "#"), ("why", "demonstration: access denied")]);
            let why_partly = line.strip_prefix("#: ").expect("the message begins with the path");
            for n in 8..12 {
                assert!(has(&path(n)), "{width} {lang:?}: half-deleted {n}: {read:#?}");
            }
            assert!(has(why_partly), "{width} {lang:?}: {read:#?}");
            assert!(!read.iter().any(|t| t.starts_with(&format!("{}:", path(8)))), "{width} {lang:?}: the path twice");
            for n in 12..24 {
                assert!(has(&path(n)), "{width} {lang:?}: skipped {n}");
            }
            assert!(has(&Skip::Missing.text(lang)) && has(&PurgeRefusal::NotExplained.text(lang)), "{width} {lang:?}");
            for (msg, n) in [(Msg::AppResultSkipped, "12"), (Msg::AppResultRefused, "4"), (Msg::AppResultPartly, "4")] {
                assert!(has(&lang.fmt(msg, &[("n", n)])), "{width} {lang:?} {msg:?}");
            }
            for msg in [Msg::AppResultOpen, Msg::AppDraftAnother] {
                assert!(has(lang.t(msg)), "{width} {lang:?} {msg:?}");
            }
            nothing_is_cut_at_a_side(&window, &format!("{width} {lang:?}"));
        }
    }
}

#[test]
fn a_list_not_all_seen_waits_and_the_quarantine_opens() {
    let f = Fixture::new("result-unseen");
    let mut r = report(2, 0);
    r.items[0].moved.as_mut().unwrap().explained = false;
    f.core.shared.lock().unwrap().approval.last_apply = Some(Arc::new(r));
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    // In sight, how long it waits; why, in "Details".
    assert!(window.find(Lang::En.t(Msg::AppResultWaits)).is_some() && !window.shows("the item moved waits 7 days"), "{:#?}", window.widgets);
    window.open_details(Lang::En);
    assert!(window.shows("the item moved waits 7 days"), "{:#?}", window.widgets);
    window.key(eframe::egui::Key::Home);
    window.click(Lang::En.t(Msg::AppResultOpen));
    assert!(f.core.shared.lock().unwrap().view == View::Quarantine);
}

#[test]
fn the_result_stays_until_the_person_drafts_again() {
    let f = Fixture::new("result-stays");
    let r = Arc::new(report(1, 0));
    f.core.shared.lock().unwrap().approval.last_apply = Some(r.clone());
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    let newer = Lang::En.t(Msg::AppResultNewer);
    assert!(window.find(newer).is_none());
    // An agent drafted since: the result stays, and leads to that plan.
    {
        let mut s = f.core.shared.lock().unwrap();
        s.plan.draft = Some(Err("demonstration: newer".into()));
        s.plan.after = Some(r);
    }
    window.draw();
    assert!(window.find("1.00 MB moved").is_some(), "{:#?}", window.widgets);
    window.click(newer);
    window.draw();
    assert!(window.find("demonstration: newer").is_some(), "{:#?}", window.widgets);

    f.core.shared.lock().unwrap().approval.last_apply = Some(Arc::new(report(1, 0)));
    window.draw();
    window.click(Lang::En.t(Msg::AppDraftAnother));
    let s = f.core.shared.lock().unwrap();
    assert!(s.approval.last_apply.is_none());
}

#[test]
fn the_ring_of_a_result_moves_once_and_then_no_frame_is_drawn() {
    for (name, animations) in [("on", true), ("reduced", false)] {
        let f = Fixture::new(&format!("result-motion-{name}"));
        scan_of_demo(&f);
        f.core.platform.replace(Some(Settings { animations, contrast: None, software: false }));
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        f.core.shared.lock().unwrap().approval.last_apply = Some(Arc::new(report(2, 0)));
        f.core.set_view(View::Plan);
        let frames = window.frames_until_still();
        assert_eq!(frames > 3, animations, "{name}: {frames}");
        assert!(window.widgets.iter().any(|w| w.text.starts_with("100 MB free on C:")), "{:#?}", window.widgets);
        for _ in 0..3 {
            assert_eq!(window.frame(Vec::new()), Duration::MAX, "{name}");
        }
    }
}

/// A result on the plan screen, drawn.
fn drawn(name: &str, r: ApplyReport) -> (Fixture, Window) {
    let f = Fixture::new(name);
    scan_of_demo(&f);
    f.core.shared.lock().unwrap().approval.last_apply = Some(Arc::new(r));
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 720.0);
    window.draw();
    assert_eq!(window.headings().len(), 1, "{:?}", window.headings());
    (f, window)
}

#[test]
fn a_deleted_old_temporary_item_is_said_not_to_come_back() {
    let mut r = report(1, 0);
    r.items[0].moved.as_mut().expect("moved").rule_id = "temp-old".into();
    let (_f, window) = drawn("result-temp-deleted", purged(r, vec![None]));
    let rows = window.rows();
    assert_eq!(rows.len(), 1, "{rows:#?}");
    assert!(rows[0].text.contains(Lang::En.t(Msg::ItemLineTemp)), "{rows:#?}");
    assert!(rows[0].text.contains("The contents do not come back."), "{rows:#?}");
    assert!(!rows[0].text.contains(Lang::En.t(Msg::ItemLineTempMove)), "{rows:#?}");
}

#[test]
fn the_ring_says_and_shows_what_is_after_a_move_a_deletion_and_a_partial_one() {
    let ring = |name: &str, r: ApplyReport| {
        let f = Fixture::new(name);
        scan_of_demo(&f);
        let r = Arc::new(r);
        let o = Outcome::of(&r);
        super::Screen::default().beside(Lang::En, &f.core, &r, &o).map(|b| b.ring)
    };
    for (name, r, deleted, said) in [
        ("moved", report(2, 0), vec![false], Msg::AppResultRingMoved),
        ("deleted", purged(report(2, 0), vec![None, None]), vec![true], Msg::AppResultRingDeleted),
        ("some", purged(report(2, 0), vec![None, Some(PurgeRefusal::NotExplained)]), vec![true, false], Msg::AppResultRingSome),
    ] {
        let data = ring(&format!("result-ring-{name}"), r.clone()).expect("a ring");
        assert_eq!(data.scene, super::super::kit::disk::Scene::Done, "{name}: what is, not what was asked");
        assert_eq!(data.slices.iter().map(|s| s.delete).collect::<Vec<_>>(), deleted, "{name}");
        assert!(data.name.contains(Lang::En.t(said)), "{name}: {}", data.name);
        let (_f, window) = drawn(&format!("result-ring-drawn-{name}"), r);
        assert!(window.find(&data.name).is_some(), "{name}: {:#?}", window.widgets);
    }
    // The centre counts only where something was deleted and the free space measured grew, and
    // the slice takes the time of its act.
    let moves = |name: &str, r: ApplyReport| {
        let f = Fixture::new(&format!("result-counts-{name}"));
        scan_of_demo(&f);
        let r = Arc::new(r);
        let b = super::Screen::default().beside(Lang::En, &f.core, &r, &Outcome::of(&r)).expect("a ring");
        (b.counts.map(|(from, to, _)| (from, to)), b.secs)
    };
    assert_eq!(moves("moved", report(2, 0)), (None, motion::MOVE));
    // A move frees nothing: not counted also where there is more room afterwards.
    let mut roomier = report(2, 0);
    roomier.volumes[0].free_after = Some(101 * MIB);
    assert_eq!(moves("moved-roomier", roomier), (None, motion::MOVE));
    assert_eq!(moves("deleted", purged(report(2, 0), vec![None, None])), (Some((100 * MIB, 102 * MIB)), motion::DELETE));
    let mut unmeasured = purged(report(2, 0), vec![None, None]);
    unmeasured.purge.as_mut().unwrap().volumes[0].free_after = None;
    assert_eq!(moves("unmeasured", unmeasured), (None, motion::DELETE));
    assert!(ring("result-ring-partly", purged(report(2, 0), vec![None, failed()])).is_none(), "partly deleted: no ring");
    assert!(ring("result-ring-nothing", report(0, 2)).is_none());
}

#[test]
fn the_primary_button_follows_the_outcome() {
    let p = Palette::dark();
    let en = |m| Lang::En.t(m);
    let (open, space, draft) = (en(Msg::AppResultOpen), en(Msg::AppResultSeeSpace), en(Msg::AppDraftAnother));
    let cases = [
        ("moved", report(2, 0), open),
        ("some", purged(report(2, 0), vec![None, Some(PurgeRefusal::NotExplained)]), open),
        ("partly", purged(report(1, 0), vec![failed()]), open),
        ("deleted", purged(report(2, 0), vec![None, None]), space),
        ("nothing", report(0, 2), draft),
    ];
    for (name, mut r, primary) in cases {
        // Nothing is held after a deletion of all of it, nor where nothing moved.
        if primary != open {
            r.quarantine_held_bytes = 0;
        }
        let (f, mut window) = drawn(&format!("result-primary-{name}"), r);
        let filled: Vec<_> = [open, space, draft].into_iter().filter(|b| window.find(b).is_some() && window.boxed(b).0 == p.primary).collect();
        assert_eq!(filled, [primary], "{name}");
        assert_eq!(window.find(open).is_some(), primary == open, "{name}: an empty quarantine is not offered");
        assert_eq!(window.find(space).is_some(), primary == space, "{name}");
        assert!(window.find(draft).is_some(), "{name}");
        if primary == space {
            window.click(space);
            assert!(f.core.shared.lock().unwrap().view == View::Space);
        }
    }
    // Something from before is held: the quarantine is still there to open, not first.
    let (_f, window) = drawn("result-primary-held", report(0, 2).held(MIB));
    assert_eq!(window.boxed(draft).0, p.primary);
    assert_ne!(window.boxed(open).0, p.primary);
}

trait Held {
    fn held(self, bytes: u64) -> ApplyReport;
}

impl Held for ApplyReport {
    fn held(mut self, bytes: u64) -> ApplyReport {
        self.quarantine_held_bytes = bytes;
        self
    }
}

#[test]
fn one_and_two_are_each_said_in_their_own_form() {
    let sentence = |r: &ApplyReport| says(r).1;
    assert!(sentence(&report(1, 0)).ends_with("it still takes up the disk."));
    assert!(sentence(&report(2, 0)).ends_with("they still take up the disk."));
    assert!(sentence(&purged(report(1, 0), vec![None])).ends_with("It cannot be restored."));
    assert!(sentence(&purged(report(2, 0), vec![None, None])).ends_with("They cannot be restored."));
    assert!(sentence(&purged(report(1, 0), vec![failed()])).ends_with("It was not deleted completely."));
    assert!(sentence(&purged(report(2, 0), vec![failed(), failed()])).ends_with("None of them was deleted completely."));
    for (n, heading, unexplained) in [
        (1, "Ficou onde estava: 1", "o item movido espera 7 dias"),
        (2, "Ficaram onde estavam: 2", "os 2 itens movidos esperam 7 dias"),
    ] {
        let f = Fixture::new(&format!("result-counts-{n}"));
        *f.core.lang.lock().unwrap() = Lang::PtBr;
        let mut r = report(n, n);
        r.items.iter_mut().filter_map(|i| i.moved.as_mut()).for_each(|e| e.explained = false);
        f.core.shared.lock().unwrap().approval.last_apply = Some(Arc::new(r));
        f.core.set_view(View::Plan);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        assert!(window.find(heading).is_some(), "{:#?}", window.widgets);
        assert!(window.find(Lang::PtBr.t(Msg::AppResultWaits)).is_some() && !window.shows(unexplained), "{:#?}", window.widgets);
        window.open_details(Lang::PtBr);
        assert!(window.shows(unexplained), "{:#?}", window.widgets);
    }
}

#[test]
fn the_same_zero_is_written_one_way_in_the_table() {
    let (_, _, rows) = says(&report(0, 2).held(0));
    for label in ["Freed now", "Held in quarantine"] {
        assert_eq!(value(&rows, label), "0 GB");
    }
    assert!(value(&rows, "Moved").starts_with("0 GB  "), "{rows:?}");
}

/// A deleted item that takes 4 MB and whose deletion is expected to free 8 KB: its data has
/// another name elsewhere. The sizes of the report are sizes on disk.
fn linked(refused: Vec<Option<PurgeRefusal>>) -> ApplyReport {
    let mut r = report(refused.len(), 0);
    for i in &mut r.items {
        i.expected_freed_bytes = 8 << 10;
        let e = i.moved.as_mut().expect("moved");
        (e.bytes_on_disk, e.expected_freed_bytes) = (4 * MIB, 8 << 10);
    }
    let mut r = purged(r, refused);
    let p = r.purge.as_mut().expect("purged");
    p.items.iter_mut().for_each(|i| i.bytes_on_disk = 4 * MIB);
    p.purged_bytes = p.items.iter().filter(|i| i.purged).count() as u64 * 4 * MIB;
    r.purged_bytes = Some(p.purged_bytes);
    r
}

#[test]
fn freed_now_is_what_deleting_was_expected_to_free_and_never_the_size_deleted() {
    let (title, _, rows) = says(&linked(vec![None, None]));
    assert_eq!(title, "8.00 MB deleted for good", "the title speaks of the size deleted");
    assert_eq!(value(&rows, "Freed now"), "Up to 16.0 KB");
    // Only what was deleted is added up.
    let (_, _, rows) = says(&linked(vec![None, Some(PurgeRefusal::NotExplained)]));
    assert_eq!(value(&rows, "Freed now"), "Up to 8.00 KB");
    // Half a deletion leaves it unknown.
    let (_, _, rows) = says(&linked(vec![None, failed()]));
    assert_eq!(value(&rows, "Freed now"), "Unknown");
    // A deleted item the report does not hold has no figure: the free space alone is told.
    let mut r = linked(vec![None, None]);
    r.items[1].moved = None;
    let (_, _, rows) = says(&r);
    assert!(rows.iter().all(|row| row.0 != "Freed now") && rows.iter().any(|row| row.0 == "Free on C:"), "{rows:?}");

    // The ring says the same where no free space was measured.
    let mut r = linked(vec![None, None]);
    r.volumes.clear();
    r.purge.as_mut().unwrap().volumes.clear();
    let f = Fixture::new("result-ring-unmeasured");
    let r = Arc::new(r);
    let o = Outcome::of(&r);
    let ring = super::Screen::default().beside(Lang::En, &f.core, &r, &o).expect("a ring").ring;
    assert_eq!((ring.centre.as_str(), ring.under.as_str()), ("Up to 16.0 KB", "freed"));
}

#[test]
fn a_deletion_failed_half_way_with_nothing_measured_says_nowhere_that_the_unknown_left_the_disk() {
    for refused in [vec![failed()], vec![None, failed()]] {
        let mut r = purged(report(refused.len(), 0), refused);
        r.volumes.clear();
        r.purge.as_mut().expect("a deletion").volumes.clear();
        let (_, window) = drawn(&format!("result-unmeasured-{}", r.moved), r);
        assert!(window.find("Unknown").is_some(), "{:#?}", window.widgets);
        assert!(!window.shows(Lang::En.t(Msg::AppRingLeaves)), "{:#?}", window.widgets);
        for under in [Msg::AppRingFreed, Msg::AppRingDeleted] {
            let said = format!("Unknown {}", Lang::En.t(under));
            assert!(!window.shows(&said), "{said}: {:#?}", window.widgets);
        }
        assert!(!window.widgets.iter().any(|w| w.role == eframe::egui::accesskit::Role::Image), "{:#?}", window.widgets);
    }
}

#[test]
fn the_first_row_says_deleted_for_what_was_deleted_and_moved_for_the_rest() {
    let refused = || Some(PurgeRefusal::NotExplained);
    for (lang, moved, deleted, in_part, not_deleted, one, two) in [
        (Lang::En, "Moved", "Deleted", "Deleted in part", "Moved, not deleted", "1 item", "2 items"),
        (Lang::PtBr, "Movido", "Apagado", "Apagado em parte", "Movido, não apagado", "1 item", "2 itens"),
    ] {
        let size = |n: u64| wdc_core::fmt::bytes(lang, n * MIB);
        // The rows before the freed space.
        let first = |r: ApplyReport| {
            let o = Outcome::of(&r);
            let rows = table(lang, &r, &o);
            let until = rows.iter().position(|row| row.0 == lang.t(Msg::AppResultFreed)).expect("freed now");
            rows[..until].to_vec()
        };
        let row = |label: &str, value: String| (label.to_string(), value);
        let gone = || row(deleted, format!("{}  ·  {one}", size(1)));
        let all = first(purged(report(2, 1), vec![None, None]));
        assert_eq!(all, [row(deleted, format!("{}  ·  {two}", size(2)))]);
        let some = first(purged(report(2, 0), vec![None, refused()]));
        assert_eq!(some, [gone(), row(not_deleted, one.to_string())]);
        let some = first(purged(report(2, 0), vec![None, failed()]));
        assert_eq!(some, [gone(), row(in_part, one.to_string())]);
        let some = first(purged(report(3, 0), vec![None, refused(), failed()]));
        assert_eq!(some, [gone(), row(in_part, one.to_string()), row(not_deleted, one.to_string())]);
        // None deleted completely: no row gives the moved items a size.
        assert_eq!(first(purged(report(1, 0), vec![failed()])), [row(in_part, one.to_string())]);
        assert_eq!(first(purged(report(2, 0), vec![failed(), failed()])), [row(in_part, two.to_string())]);
        let some = first(purged(report(2, 0), vec![refused(), failed()]));
        assert_eq!(some, [row(in_part, one.to_string()), row(not_deleted, one.to_string())]);
        assert_eq!(first(purged(report(2, 0), vec![refused(), refused()])), [row(moved, format!("{}  ·  {two}", size(2)))]);
        assert_eq!(first(report(2, 0)), [row(moved, format!("{}  ·  {two}", size(2)))]);
    }
}

#[test]
fn each_item_is_under_one_heading_and_what_needs_attention_comes_first() {
    for lang in [Lang::En, Lang::PtBr] {
        let outcome = |name: &str, r: ApplyReport| {
            let f = Fixture::new(&format!("result-groups-{name}-{}", lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            f.core.shared.lock().unwrap().approval.last_apply = Some(Arc::new(r));
            f.core.set_view(View::Plan);
            let mut window = Window::new(&f, 1120.0, 1400.0);
            window.draw();
            (f, window)
        };
        let (_f, window) = outcome("moved", report(3, 0));
        assert!(window.find(&lang.fmt(Msg::AppResultListMoved, &[("n", "3")])).is_some(), "{:#?}", window.widgets);

        let (_f, window) = outcome("mixed", purged(report(4, 0), vec![None, None, Some(PurgeRefusal::NotExplained), failed()]));
        let top = |text: String| window.widget(&text).rect.top();
        let attention = top(lang.fmt(Msg::AppResultRefusedOne, &[("n", "1")]));
        let buttons = top(lang.t(Msg::AppDraftAnother).to_string());
        let deleted = top(lang.fmt(Msg::AppResultListDeleted, &[("n", "2")]));
        assert!(attention < buttons && buttons < deleted, "{attention} {buttons} {deleted}");
        assert!(window.find(&lang.fmt(Msg::AppResultListMoved, &[("n", "0")])).is_none());
        // Four rows, one for each item.
        assert_eq!(window.widgets.iter().filter(|w| w.expanded.is_some()).count(), 4, "{:#?}", window.widgets);
    }
}

#[test]
fn the_centre_counts_up_after_a_deletion_only_where_motion_is_allowed() {
    for animations in [true, false] {
        let f = Fixture::new(&format!("result-count-frames-{animations}"));
        scan_of_demo(&f);
        f.core.platform.replace(Some(Settings { animations, contrast: None, software: false }));
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        f.core.shared.lock().unwrap().approval.last_apply = Some(Arc::new(purged(report(2, 0), vec![None, None])));
        f.core.set_view(View::Plan);
        // Every figure the centre shows: it is painted on its own.
        let mut said = Vec::new();
        for _ in 0..30 {
            window.frame(Vec::new());
            said.extend(window.painted.iter().filter(|p| p.text.ends_with(" MB") && p.text.starts_with("10") && p.text.len() == 6).map(|p| p.text.clone()));
        }
        said.dedup();
        assert_eq!(said.last().map(String::as_str), Some("102 MB"), "{animations}: {said:?}");
        assert_eq!(said.len() > 1, animations, "{said:?}");
        // The name says the final figure from the first frame, and nothing moves after.
        assert_eq!(window.frame(Vec::new()), Duration::MAX, "{animations}");
    }
}

/// Moves one new cache of this fixture into its quarantine.
fn quarantined(f: &Fixture, name: &str) -> ApplyReport {
    f.hello(true);
    let cache = f.cache(name);
    let plan = f.plan(&[&cache]);
    let context = f.core.fake.context.lock().unwrap();
    let opts = wdc_core::apply::ApplyOptions { purge_now: false, explained: true };
    let proof = Proof::new(Method::AppApproval);
    let rules = wdc_core::rules::RuleSet::built_in();
    let now = wdc_core::time::now_unix_ms() / 1000;
    let report = wdc_core::apply::apply(&plan, &rules, &context, &f.data, &opts, &proof, now).expect("applies");
    assert_eq!(report.moved, 1);
    report
}

fn held_of(screen: &mut super::Screen, f: &Fixture, r: &Arc<ApplyReport>) -> u64 {
    screen.beside(Lang::En, &f.core, r, &Outcome::of(r)).expect("a ring").ring.held
}

fn moved_bytes(r: &ApplyReport) -> u64 {
    r.items.iter().filter_map(|i| i.moved.as_ref()).map(|e| e.bytes_on_disk).sum()
}

#[test]
fn what_this_apply_moved_is_not_counted_again_in_what_is_held() {
    let f = Fixture::new("result-held-own");
    let earlier = moved_bytes(&quarantined(&f, "CachedData"));
    let r = Arc::new(quarantined(&f, "GPUCache"));
    assert!(earlier > 0);
    assert_eq!(held_of(&mut super::Screen::default(), &f, &r), earlier);
}

#[test]
fn what_the_result_says_is_held_follows_a_change_of_the_quarantine() {
    let f = Fixture::new("result-held-change");
    let r = Arc::new(quarantined(&f, "CachedData"));
    f.core.refresh_quarantine();
    let mut screen = super::Screen::default();
    assert_eq!(held_of(&mut screen, &f, &r), 0);
    let later = moved_bytes(&quarantined(&f, "GPUCache"));
    f.core.refresh_quarantine();
    assert_eq!(held_of(&mut screen, &f, &r), later);
}

#[test]
fn the_results_list_is_made_once_and_not_on_every_frame() {
    let (_f, mut window) = drawn("result-built-once", report(3, 1));
    let built = super::BUILDS.with(|b| b.get());
    assert!(built > 0);
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert_eq!(super::BUILDS.with(|b| b.get()), built);
}

/// A deletion that refused two of three, one of which has left the quarantine since: nothing
/// says of it that it is still there.
#[test]
fn what_has_left_the_quarantine_is_not_said_to_be_there() {
    let mut r = purged(report(3, 0), vec![None, Some(PurgeRefusal::Changed), Some(PurgeRefusal::Changed)]);
    r.items.iter_mut().filter_map(|i| i.moved.as_mut()).for_each(|e| e.explained = false);
    let r = Arc::new(r);
    for lang in [Lang::En, Lang::PtBr] {
        for (gone, next_is) in [(&["1"][..], Next::Quarantine), (&["1", "2"][..], Next::Space)] {
            let since = Since { held: Default::default(), gone: gone.iter().map(|id| id.to_string()).collect(), bytes: Some((2 - gone.len() as u64) * MIB) };
            let o = Outcome::of(&r).since(&r, &since);
            assert!(next(&r, &o) == next_is, "{gone:?}");
            let still = detail(lang, &r, &o) == lang.fmt(Msg::AppResultMixedDetail, &[("n", "3"), ("m", "3"), ("d", "1")]);
            assert_eq!(still, gone.len() == 1, "{gone:?}: {}", detail(lang, &r, &o));
            // The ring has a slice for what is held or was deleted, and none for what left.
            let ring = super::Screen::default().beside(lang, &Fixture::new("result-gone-ring").core, &r, &o).expect("a ring").ring;
            assert_eq!(ring.slices.len(), 3 - gone.len(), "{gone:?}");
            let f = Fixture::new(&format!("result-gone-{}-{}", gone.len(), lang.tag()));
            *f.core.lang.lock().unwrap() = lang;
            {
                let mut s = f.core.shared.lock().unwrap();
                s.approval.last_apply = Some(r.clone());
                s.approval.since = Arc::new(since);
            }
            f.core.set_view(View::Plan);
            let mut window = Window::new(&f, 1120.0, 900.0);
            window.draw();
            let said = format!("{lang:?} {gone:?}: {:#?}", window.widgets);
            assert!(window.find(&lang.fmt(Msg::AppResultNotDeletedList, &[("n", "2")])).is_some(), "{said}");
            assert!(window.find(&lang.fmt(Msg::AppResultRefused, &[("n", "2")])).is_none(), "{said}");
            assert_eq!(window.find(lang.t(Msg::AppResultOpen)).is_some(), gone.len() == 1, "{said}");
            // Only what is still moved and held is said to wait.
            let waits = lang.fmt(Msg::AppMovedUnexplained, &[("n", &(3 - gone.len()).to_string())]);
            assert!(window.find(&waits).is_some() || (gone.len() == 2 && window.find(lang.t(Msg::AppMovedUnexplainedOne)).is_some()), "{said}");
        }
    }
}

/// The Plan screen with the result `r`, of which `gone` has left the quarantine since, and its
/// details open.
fn since_drawn(lang: Lang, r: &Arc<ApplyReport>, gone: &[&str]) -> Window {
    let f = Fixture::new(&format!("result-since-{}-{}-{}", lang.tag(), r.purge.is_some(), gone.len()));
    *f.core.lang.lock().unwrap() = lang;
    {
        let mut s = f.core.shared.lock().unwrap();
        s.approval.last_apply = Some(r.clone());
        let gone = gone.iter().map(|id| id.to_string()).collect();
        s.approval.since = Arc::new(Since { held: Default::default(), gone, bytes: Some(MIB) });
    }
    f.core.set_view(View::Plan);
    let mut window = Window::new(&f, 1120.0, 900.0);
    window.draw();
    window
}

#[test]
fn what_is_said_of_a_move_is_said_of_what_is_still_there() {
    let r = Arc::new(report(3, 0));
    for lang in [Lang::En, Lang::PtBr] {
        for gone in [&[][..], &["0"][..]] {
            let window = since_drawn(lang, &r, gone);
            let said = format!("{lang:?} {gone:?}: {:#?}", window.widgets);
            let (all, kept) = (window.find(lang.t(Msg::AppLineMove)), window.find(lang.t(Msg::AppResultMovedKept)));
            assert_eq!((all.is_some(), kept.is_some()), (gone.is_empty(), !gone.is_empty()), "{said}");
        }
    }
}

/// After a deletion, what was deleted is not in the quarantine either: what else has left it is
/// said to be other items. Without one, nothing is "other".
#[test]
fn what_left_besides_a_deletion_is_said_to_be_others() {
    let deleted = Arc::new(purged(report(3, 0), vec![None, Some(PurgeRefusal::Changed), Some(PurgeRefusal::Changed)]));
    let alone = Arc::new(report(3, 0));
    for (lang, after, without) in [
        (
            Lang::En,
            ["1 other item is no longer in quarantine.", "2 other items are no longer in quarantine."],
            ["1 item is no longer in quarantine.", "2 items are no longer in quarantine."],
        ),
        (
            Lang::PtBr,
            ["Outro item não está mais na quarentena.", "Outros 2 itens não estão mais na quarentena."],
            ["1 item não está mais na quarentena.", "2 itens não estão mais na quarentena."],
        ),
    ] {
        for (r, said) in [(&deleted, after), (&alone, without)] {
            for (gone, sentence) in [&["1"][..], &["1", "2"][..]].into_iter().zip(said) {
                let window = since_drawn(lang, r, gone);
                assert!(window.find(sentence).is_some(), "{lang:?} {gone:?} {sentence}: {:#?}", window.widgets);
            }
        }
    }
}

#[test]
fn what_was_not_deleted_is_said_of_the_plan_once_some_of_it_left() {
    let refused = vec![None, Some(PurgeRefusal::Changed), Some(PurgeRefusal::Changed)];
    let r = purged(report(3, 0), refused);
    for (lang, by_plan, list) in [
        (Lang::En, "Not deleted by this plan", "Not deleted by this plan: 2"),
        (Lang::PtBr, "Não apagado por este plano", "Não apagados por este plano: 2"),
    ] {
        for gone in [&[][..], &["1"][..]] {
            let since = Since { held: Default::default(), gone: gone.iter().map(|id| id.to_string()).collect(), bytes: None };
            let rows = table(lang, &r, &Outcome::of(&r).since(&r, &since));
            let label = if gone.is_empty() { lang.t(Msg::AppResultNotDeleted) } else { by_plan };
            assert!(rows.iter().any(|(l, _)| l == label), "{lang:?} {gone:?}: {rows:?}");
        }
        assert_eq!(lang.fmt(Msg::AppResultNotDeletedList, &[("n", "2")]), list);
    }
}

#[test]
fn what_is_held_is_what_the_latest_list_says_also_where_nothing_of_this_result_left() {
    for r in [report(2, 0), report(0, 2)] {
        for lang in [Lang::En, Lang::PtBr] {
            let since = Since { held: Default::default(), gone: Default::default(), bytes: Some(5 * MIB) };
            let rows = table(lang, &r, &Outcome::of(&r).since(&r, &since));
            assert_eq!(value(&rows, lang.t(Msg::AppResultHeld)), wdc_core::fmt::bytes(lang, 5 * MIB), "{} moved", r.moved);
        }
    }
}
