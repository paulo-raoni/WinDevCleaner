//! The units people read: every screen with a size on it, in both languages, writes GB, MB and
//! KB with the separators of its language, and so does what Windows Hello is asked with.

use std::sync::Arc;

use serde_json::json;
use wdc_core::diff::{Change, Diff, DirChange, FileChange, Side};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::link::AgentHandler;
use wdc_core::plan::{Draft, Plan};
use wdc_core::programs::{Program, Report, Scope, View as RegistryView};
use wdc_core::quarantine::{self, Entry};
use wdc_core::rules::Class;
use wdc_core::scan::{DirNode, RootReport, ScanReport, Totals, NO_PARENT};
use wdc_core::system::{Kind, Status, SystemItem};

use crate::core::space::{Loaded, Show};
use crate::core::View;
use crate::testing::{until, Agent, Fixture, Window};

const GB: u64 = 1024 * 1024 * 1024;
/// A size with decimals in every screen that takes made-up data.
const SIZE: u64 = 3 * GB / 2;

fn said(lang: Lang, en: &'static str, pt: &'static str) -> &'static str {
    match lang {
        Lang::En => en,
        Lang::PtBr => pt,
    }
}

fn fixture(name: &str, lang: Lang) -> Fixture {
    let f = Fixture::new(&format!("units-{name}-{}", lang.tag()));
    *f.core.lang.lock().unwrap() = lang;
    f
}

/// The first size in `text` written with a unit of another spelling, or, in Portuguese, with a
/// decimal point. A `.` before exactly three digits separates thousands.
fn wrong(lang: Lang, text: &str) -> Option<String> {
    if ["KiB", "MiB", "GiB", "TiB"].iter().any(|u| text.contains(u)) {
        return Some(text.to_string());
    }
    if lang == Lang::En {
        return None;
    }
    [" KB", " MB", " GB", " TB"].iter().flat_map(|unit| text.match_indices(unit)).find_map(|(at, _)| {
        let before = &text[..at];
        let start = before.rfind(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8));
        let number = &before[start..];
        let whole = number.split(',').next().unwrap_or_default();
        whole.split('.').skip(1).any(|group| group.len() != 3).then(|| text.to_string())
    })
}

/// Draws the window and holds every text of it to the units; `expected` must be among them.
fn check(f: &Fixture, lang: Lang, screen: &str, expected: &[&str]) {
    let mut window = Window::new(f, 1120.0, 2400.0);
    window.draw();
    let texts: Vec<&str> = window.widgets.iter().map(|w| w.text.as_str()).chain(window.painted.iter().map(|p| p.text.as_str())).collect();
    let bad: Vec<String> = texts.iter().filter_map(|t| wrong(lang, t)).collect();
    assert!(bad.is_empty(), "{screen} {lang:?}: {bad:#?}");
    for part in expected {
        assert!(texts.iter().any(|t| t.contains(part)), "{screen} {lang:?}: no {part:?} in {texts:#?}");
    }
}

fn space(f: &Fixture) {
    let dir = |name: &str, parent, bytes| DirNode { name: name.into(), parent, depth: 0, bytes, files: 1234, own_bytes: 0, own_files: 0 };
    let report = ScanReport {
        started_unix_ms: 0,
        duration_ms: 12_345,
        roots: vec![RootReport { path: r"C:\Users\demo".into(), node: Some(0), bytes_on_disk: SIZE, files: 1_234_567, is_link: false, error: None }],
        totals: Totals { bytes_on_disk: SIZE, files: 1_234_567, dirs: 2000, ..Default::default() },
        dirs: vec![dir(r"C:\Users\demo", NO_PARENT, SIZE), dir("AppData", 0, SIZE / 2)],
        top_files: vec![],
        links: vec![],
        errors: vec![],
        excluded: vec![],
        cancelled: false,
        large_files: vec![],
    };
    let children = Arc::new(report.children_index());
    f.core.shared.lock().unwrap().space.loaded = Some(Loaded { report: Arc::new(report), children, real: Default::default() });
    f.core.shared.lock().unwrap().space.show = Some(Show { about: true, ..Default::default() });
}

#[test]
fn the_screens_with_made_up_data_write_sizes_and_figures_in_their_language() {
    for lang in [Lang::En, Lang::PtBr] {
        let size = said(lang, "1.50 GB", "1,50 GB");

        let f = fixture("space", lang);
        space(&f);
        f.core.set_view(View::Space);
        check(&f, lang, "space", &[size, said(lang, "1,234,567", "1.234.567"), said(lang, "12.3", "12,3")]);

        let f = fixture("growth", lang);
        let side = || Side { snapshot: "demo".into(), created: "2030-01-01T03:04:05Z".into(), bytes_on_disk: 1, files: 1 };
        let change = |path: &str, delta_bytes: i64| DirChange {
            path: path.into(),
            change: Change::Grown,
            old_bytes: 0,
            new_bytes: 0,
            delta_bytes,
            old_files: 0,
            new_files: 0,
            rule: None,
            unknown: false,
        };
        let diff = Diff {
            from: side(),
            to: side(),
            roots: vec![],
            delta_bytes: SIZE as i64,
            dirs: vec![change("demo-up", SIZE as i64), change("demo-dir", -(SIZE as i64))],
            files: Vec::<FileChange>::new(),
            more: 0,
            min_bytes: SIZE,
        };
        f.core.shared.lock().unwrap().growth.diff = Some(Ok(Arc::new(diff)));
        f.core.set_view(View::Growth);
        check(&f, lang, "growth", &[said(lang, "+1.50 GB", "+1,50 GB"), said(lang, "-1.50 GB", "-1,50 GB")]);

        let f = fixture("system", lang);
        let item = SystemItem {
            kind: Kind::HibernationFile,
            name: String::new(),
            path: None,
            bytes: Some(SIZE),
            items: None,
            status: Status::Measured,
            managed_by: String::new(),
            note: None,
        };
        f.core.shared.lock().unwrap().system.items = Some(Arc::new(vec![item]));
        f.core.set_view(View::System);
        check(&f, lang, "system", &[size]);

        let f = fixture("programs", lang);
        let program = Program {
            key_name: "demo".into(),
            scope: Scope::User,
            view: RegistryView::X64,
            name: "Demo".into(),
            publisher: None,
            version: None,
            install_date: None,
            reported_size_bytes: Some(SIZE),
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
        };
        f.core.shared.lock().unwrap().programs.report = Some(Arc::new(Report { programs: vec![program], ..Default::default() }));
        f.core.set_view(View::Programs);
        check(&f, lang, "programs", &[size]);

        let f = fixture("explain", lang);
        let cache = f.cache("explained");
        f.core.call_tool("explain", &json!({ "path": cache.to_string_lossy() }), &Default::default()).unwrap();
        {
            let mut s = f.core.shared.lock().unwrap();
            let mut e = (**s.explain.explanation.as_ref().unwrap()).clone();
            (e.bytes_on_disk, e.expected_freed_bytes, e.files) = (SIZE, SIZE, 1234);
            let e = Arc::new(e);
            // The number of files is under Details.
            s.explain.opened = Some(e.clone());
            s.explain.explanation = Some(e);
            s.view = View::Explain;
        }
        check(&f, lang, "explain", &[size, said(lang, "1,234", "1.234")]);

        let f = fixture("plan", lang);
        let mut items = f.long_plan(2).items;
        items.iter_mut().for_each(|i| (i.bytes_on_disk, i.expected_freed_bytes) = (SIZE / 2, SIZE / 2));
        space(&f);
        f.core.shared.lock().unwrap().plan.draft = Some(Ok(Arc::new(Draft { plan: Plan::new(items, 0), not_included: vec![] })));
        f.core.set_view(View::Plan);
        check(&f, lang, "plan", &[size]);

        let f = fixture("quarantine", lang);
        let held = Entry {
            id: "demo-1".into(),
            plan_hash: "0".repeat(64),
            original: r"C:\demo".into(),
            stored: r"C:\demo".into(),
            file_id: "1".into(),
            is_dir: true,
            rule_id: "vscode-caches".into(),
            class: Class::RegenerableCache,
            bytes_on_disk: SIZE,
            expected_freed_bytes: SIZE,
            moved_at: 0,
            explained: true,
        };
        quarantine::record(&f.data, &[held]).unwrap();
        f.core.set_view(View::Quarantine);
        until("Windows Hello's availability", || f.core.shared.lock().unwrap().quarantine.hello.is_some());
        f.core.refresh_quarantine();
        until("the list", || !f.core.shared.lock().unwrap().quarantine.listing().items.is_empty());
        check(&f, lang, "quarantine", &[size]);
        f.core.start_delete(false);
        until("the confirmation", || f.core.shared.lock().unwrap().quarantine.confirm.is_some());
        check(&f, lang, "confirmation", &[size]);

        let f = fixture("agent", lang);
        for result in [json!({ "delta_bytes": SIZE }), json!({ "expected_freed_bytes": SIZE }), json!({ "totals": { "bytes_on_disk": SIZE, "files": 1234 } })] {
            let entry = f.core.call_started("demo", "diff", &json!({}), false);
            f.core.call_finished(entry, &Ok(result));
        }
        f.core.set_view(View::Agent);
        check(&f, lang, "agent", &[said(lang, "+1.50 GB", "+1,50 GB"), size, said(lang, "1,234", "1.234")]);
    }
}

#[test]
fn a_request_and_its_result_write_sizes_in_their_language() {
    for lang in [Lang::En, Lang::PtBr] {
        for purge_now in [false, true] {
            let f = fixture(&format!("request-{purge_now}"), lang);
            f.hello(true);
            let plan = f.plan(&[&f.cache("CachedData"), &f.cache("GPUCache")]);
            let size = wdc_core::fmt::bytes(lang, plan.bytes_on_disk());
            assert!(size.contains(said(lang, ".", ",")), "the fixture's size has decimals: {size}");
            let mut agent = Agent::connect(&f);
            agent.apply(&plan, purge_now);
            let id = f.settle();
            check(&f, lang, "request", &[&size]);
            f.core.approve(id);
            until("the question", || !f.core.fake.messages().is_empty());
            f.core.fake.answer(0, true);
            agent.result().unwrap();
            until("the result", || f.core.shared.lock().unwrap().approval.last_apply.is_some() && f.card().is_none());
            f.core.set_view(View::Plan);
            check(&f, lang, "result", &[&size]);
        }
    }
}

#[test]
fn windows_hello_is_asked_in_portuguese_with_a_decimal_comma() {
    let f = fixture("hello", Lang::PtBr);
    f.hello(true);
    let plan = f.long_plan(2);
    let mut agent = Agent::connect(&f);
    agent.apply(&plan, false);
    let id = f.settle();
    f.core.approve(id);
    until("the question", || !f.core.fake.messages().is_empty());
    let message = f.core.fake.messages().remove(0);
    let hash = plan.short_hash();
    let expected = Lang::PtBr.fmt(Msg::CliApplyWhat, &[("n", "2"), ("size", "1,91 MB"), ("hash", hash)]);
    assert_eq!(message, expected);
    f.core.fake.answer(0, false);
    f.core.disconnect_agent();
    assert!(agent.result().is_err());
}
