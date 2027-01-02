//! "Explain": each condition says in words whether it is met, and the window speaks of no
//! command line.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use eframe::egui;
use serde_json::json;
use wdc_core::act::{Forbid, Verdict as Scope};
use wdc_core::explain::{Explanation, HardLinked, ManualSteps, RuleInfo, WhyNot};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::rules::{Class, CondResult, Condition, Context, Found, Origin, RuleSet};

use super::super::shared::item_words;
use super::{headline, leave, says, verdict, Verdict};

use crate::core::notice::{Asked, Who, Why};
use crate::core::View;
use crate::testing::{hostile, shows_and_never_obeys, Fixture, Window};

fn condition(passed: bool) -> CondResult {
    let names = vec!["code.exe".to_string()];
    let found = if passed { Found::NotRunning { names: names.clone() } } else { Found::Running { names: names.clone() } };
    CondResult { condition: Condition::ProcessNotRunning { names }, passed, found, detail: "demonstration".into() }
}

fn open_details(window: &mut Window, lang: Lang) {
    window.click(lang.t(Msg::AppExplainDetails));
    window.draw();
}

#[test]
fn conditions_say_in_words_whether_they_are_met() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("explain-conditions-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        let cache = f.cache("explained");
        f.core.call_tool("explain", &json!({ "path": cache.to_string_lossy() }), &AtomicBool::new(false)).unwrap();
        {
            let mut s = f.core.shared.lock().unwrap();
            let mut e = (**s.explain.explanation.as_ref().unwrap()).clone();
            e.match_conditions = vec![condition(true)];
            e.require_conditions = vec![condition(false)];
            e.actionable = true;
            // The scan can read 0 blocks while a new file is flushed: the sentence must not hinge on that.
            (e.complete, e.expected_freed_bytes) = (true, 5000);
            s.explain.explanation = Some(Arc::new(e));
            s.view = View::Explain;
        }
        let mut window = Window::new(&f, 1120.0, 900.0);
        window.draw();
        open_details(&mut window, lang);
        let (met, not_met) = (window.widget(lang.t(Msg::AppExplainMet)), window.widget(lang.t(Msg::AppExplainNotMet)));
        assert_eq!(met.rect.left(), not_met.rect.left());
        assert!(window.shows(lang.t(Msg::AppExplainActionable)));
        assert!(!window.shows("wdc "), "{:#?}", window.widgets);
        // The mark and the cross are the icon font's, not characters of the text.
        assert!(!window.painted.iter().any(|p| p.text.contains(['✔', '✘'])));
    }
}

#[test]
fn a_path_from_outside_on_explain_is_shown_and_never_obeyed() {
    let f = Fixture::new("explain-hostile");
    let cache = f.cache("explained");
    f.core.call_tool("explain", &json!({ "path": cache.to_string_lossy() }), &AtomicBool::new(false)).unwrap();
    {
        let mut s = f.core.shared.lock().unwrap();
        let mut e = (**s.explain.explanation.as_ref().unwrap()).clone();
        e.item = hostile("item");
        e.hard_links = vec![HardLinked {
            path: String::new(),
            bytes_on_disk: 1,
            links: 2,
            names: vec![hostile("name")],
            names_outside: vec![],
        }];
        e.rule.as_mut().expect("a rule").origin = Origin::Local(hostile("file"));
        e.manual = Some(ManualSteps::Remove { command: hostile("command"), parent: hostile("parent") });
        let found = Found::Listed { file: hostile("found") };
        e.match_conditions = vec![CondResult { found, ..condition(true) }];
        e.require_conditions = vec![];
        e.actionable = false;
        e.why_not = vec![WhyNot::ResolvesOutsideAllowedRoots { final_path: hostile("why") }];
        s.explain.explanation = Some(Arc::new(e));
        s.view = View::Explain;
    }
    let mut window = Window::new(&f, 1120.0, 2400.0);
    window.draw();
    open_details(&mut window, Lang::En);
    shows_and_never_obeys(&window, &["item", "name", "file", "found", "why"]);
    // The command and its parent are on screen only for an item that is the person's to remove.
    let mut e = (**f.core.shared.lock().unwrap().explain.explanation.as_ref().unwrap()).clone();
    e.why_not = vec![WhyNot::ReportOnly];
    show(&f, &mut window, e);
    shows_and_never_obeys(&window, &["command", "parent"]);
}

#[test]
fn the_texts_of_a_local_rule_are_shown_and_never_obeyed() {
    let f = Fixture::new("explain-hostile-rule");
    let cache = f.cache("explained");
    f.core.call_tool("explain", &json!({ "path": cache.to_string_lossy() }), &AtomicBool::new(false)).unwrap();
    {
        let mut s = f.core.shared.lock().unwrap();
        let mut e = (**s.explain.explanation.as_ref().unwrap()).clone();
        let r = e.rule.as_mut().expect("a rule");
        r.origin = Origin::Local("demo.toml".into());
        r.full.title = hostile("title");
        r.full.evidence = hostile("evidence");
        r.full.source = hostile("source");
        r.full.cost = hostile("cost");
        r.full.instructions = Some(hostile("instructions"));
        s.explain.explanation = Some(Arc::new(e));
        s.view = View::Explain;
    }
    let mut window = Window::new(&f, 1120.0, 2400.0);
    window.draw();
    open_details(&mut window, Lang::En);
    shows_and_never_obeys(&window, &["title", "evidence", "source", "cost", "instructions"]);
}

#[test]
fn a_rule_from_the_persons_file_is_said_to_move_and_delete_nothing_in_both_languages() {
    for (lang, said) in [(Lang::En, "it only reports: nothing is moved or deleted."), (Lang::PtBr, "ela só informa: nada é movido nem apagado.")] {
        let text = lang.fmt(Msg::AppExplainLocalRule, &[("file", "demo.toml")]);
        assert!(text.ends_with(said), "{text}");
    }
}

/// A folder that could be cleaned, with nothing said against it.
fn folder() -> Explanation {
    let path = r"C:\Users\demo\AppData\Local\pip\Cache".to_string();
    Explanation {
        path: path.clone(),
        exists: true,
        kind: "folder",
        final_path: Some(path.clone()),
        item: path.clone(),
        bytes_on_disk: 2 << 30,
        logical_bytes: 2 << 30,
        files: 12_345,
        errors: 0,
        complete: true,
        first_error_kind: None,
        expected_freed_bytes: 2 << 30,
        hard_links: vec![],
        large_files: vec![],
        rule: Some(rule("pip-cache")),
        unknown: false,
        match_conditions: vec![],
        require_conditions: vec![],
        running_owners: vec![],
        act_scope: Scope { allowed_root: None, is_allowed_root: false, inside_allowed_root: true, checked_path: path, forbidden: None },
        actionable: true,
        why_not: vec![],
        manual: None,
        manual_steps: None,
    }
}

fn rule(id: &str) -> RuleInfo {
    let full = RuleSet::built_in().rules.into_iter().find(|r| r.id == id).expect("a built-in rule");
    RuleInfo {
        id: full.id.clone(),
        title: full.title.clone(),
        class: full.class,
        action: full.action,
        origin: full.origin.clone(),
        evidence: full.evidence.clone(),
        source: full.source.clone(),
        cost: full.cost.clone(),
        instructions: full.instructions.clone(),
        last_verified: full.last_verified.clone(),
        full,
    }
}

/// The folder with these reasons against it.
fn against(why_not: Vec<WhyNot>) -> Explanation {
    Explanation { actionable: false, why_not, ..folder() }
}

fn remove() -> ManualSteps {
    ManualSteps::Remove { command: "Remove-Item demo-command".into(), parent: r"C:\demo".into() }
}

fn running() -> WhyNot {
    let c = condition(false);
    WhyNot::ConditionNotMet { condition: c.condition, found: c.found }
}

fn forbidden(forbid: Forbid) -> WhyNot {
    WhyNot::Forbidden { forbid }
}

/// Every row of the table, and where two of them meet.
fn cases() -> Vec<(&'static str, Explanation, Verdict)> {
    let classed = |class, why_not| {
        let mut e = against(why_not);
        e.rule.as_mut().unwrap().class = class;
        e
    };
    let manual = |why_not, m| Explanation { manual: Some(m), ..against(why_not) };
    let keep = ManualSteps::Keep { found: Found::NoDate };
    vec![
        ("gone", Explanation { exists: false, kind: "missing", ..against(vec![WhyNot::Missing, WhyNot::NoRule]) }, Verdict::Gone),
        ("cleanable", folder(), Verdict::Cleanable),
        ("actionable, nothing to free", Explanation { expected_freed_bytes: 0, ..folder() }, Verdict::NotNow),
        ("actionable, not fully read", Explanation { complete: false, errors: 1, ..folder() }, Verdict::NotNow),
        ("never touch", against(vec![WhyNot::NeverTouch]), Verdict::Leave),
        ("never touch and report only", classed(Class::NeverTouch, vec![WhyNot::ReportOnly, WhyNot::NeverTouch]), Verdict::Leave),
        ("the root itself", against(vec![WhyNot::AllowedRootItself]), Verdict::Leave),
        ("no rule and forbidden", Explanation { rule: None, ..against(vec![WhyNot::NoRule, forbidden(Forbid::Secrets)]) }, Verdict::Leave),
        ("kept by hand", manual(vec![WhyNot::ReportOnly, running()], keep), Verdict::Leave),
        ("a link", Explanation { kind: "link", ..against(vec![WhyNot::IsLink]) }, Verdict::Link),
        ("a link with steps", Explanation { kind: "link", ..manual(vec![WhyNot::ReportOnly, WhyNot::IsLink], remove()) }, Verdict::Link),
        ("a link to a forbidden place", against(vec![WhyNot::IsLink, forbidden(Forbid::Windows)]), Verdict::Link),
        ("removed by hand", manual(vec![WhyNot::ReportOnly], remove()), Verdict::Yourself),
        ("removed by hand, outside the roots", manual(vec![WhyNot::ReportOnly, WhyNot::OutsideAllowedRoots], remove()), Verdict::Yourself),
        (
            "by hand, resolves outside the roots",
            manual(vec![WhyNot::ReportOnly, WhyNot::ResolvesOutsideAllowedRoots { final_path: r"D:\demo".into() }], remove()),
            Verdict::NotNow,
        ),
        ("by hand, a condition not met", manual(vec![WhyNot::ReportOnly, running()], remove()), Verdict::NotNow),
        ("by hand, forbidden", manual(vec![WhyNot::ReportOnly, forbidden(Forbid::GitRepository)], remove()), Verdict::Leave),
        ("no rule", Explanation { rule: None, ..against(vec![WhyNot::NoRule]) }, Verdict::Unknown),
        ("app managed", against(vec![WhyNot::AppManaged]), Verdict::Program),
        ("app managed class", classed(Class::AppManaged, vec![WhyNot::ReportOnly]), Verdict::Program),
        ("local rule", against(vec![WhyNot::LocalRule]), Verdict::Reports),
        ("report only", against(vec![WhyNot::ReportOnly]), Verdict::Reports),
        ("condition", against(vec![running()]), Verdict::NotNow),
        ("no reason", against(vec![]), Verdict::NotNow),
    ]
}

#[test]
fn the_verdict_is_the_first_row_that_applies() {
    for (name, e, expected) in cases() {
        assert_eq!(verdict(&e), expected, "{name}");
    }
}

/// Puts another explanation on the window's screen.
fn show(f: &Fixture, window: &mut Window, e: Explanation) {
    {
        let mut s = f.core.shared.lock().unwrap();
        s.explain.explanation = Some(Arc::new(e));
        s.view = View::Explain;
    }
    window.draw();
}

fn open(name: &str, lang: Lang, e: Explanation, width: f32, height: f32) -> (Fixture, Window) {
    let f = Fixture::new(name);
    *f.core.lang.lock().unwrap() = lang;
    let mut window = Window::new(&f, width, height);
    show(&f, &mut window, e);
    (f, window)
}

#[test]
fn the_title_says_the_verdict_in_both_languages() {
    for lang in [Lang::En, Lang::PtBr] {
        let (f, mut window) = open(&format!("explain-verdict-{}", lang.tag()), lang, folder(), 1120.0, 720.0);
        for (name, e, expected) in cases() {
            show(&f, &mut window, e);
            assert!(window.shows(lang.t(headline(expected))), "{name}: {:#?}", window.widgets);
            // No step or command is on screen unless the item is the person's to remove.
            if expected != Verdict::Yourself {
                assert!(!window.shows("demo-command"), "{name}: {:#?}", window.widgets);
            }
        }
    }
}

#[test]
fn no_removal_step_is_offered_under_another_verdict() {
    let mut wrong = Vec::new();
    for lang in [Lang::En, Lang::PtBr] {
        let (f, mut window) = open(&format!("explain-steps-{}", lang.tag()), lang, folder(), 1120.0, 2400.0);
        for (name, e, expected) in cases() {
            // A label only the open details have.
            let proof = lang.t(if e.rule.is_some() { Msg::AppExplainSource } else { Msg::AppExplainReasons });
            // A rule's own prose may say to delete: none of it under manual steps.
            let mut e = e;
            let manual = e.manual.is_some();
            if let Some(r) = e.rule.as_mut().filter(|_| manual) {
                r.full.instructions = Some("demo-prose: delete it".into());
                r.full.instructions_pt_br = Some("demo-prose: apague".into());
            }
            show(&f, &mut window, e);
            open_details(&mut window, lang);
            if manual && window.shows("demo-prose") {
                wrong.push(format!("{name} {}: prose shown", lang.tag()));
            }
            if !window.widgets.iter().any(|w| w.text == proof) {
                wrong.push(format!("{name} {}: details not open", lang.tag()));
            }
            if window.shows("demo-command") != (expected == Verdict::Yourself) {
                wrong.push(format!("{name} {}: command shown: {}", lang.tag(), window.shows("demo-command")));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn each_reason_to_leave_it_has_its_own_sentence() {
    for (forbid, msg) in [
        (Forbid::VolumeRoot, Msg::AppExplainDrive),
        (Forbid::Windows, Msg::AppExplainSystem),
        (Forbid::ProgramFiles, Msg::AppExplainSystem),
        (Forbid::UserProfile, Msg::AppExplainPersonal),
        (Forbid::PersonalFolder, Msg::AppExplainPersonal),
        (Forbid::OneDrive, Msg::AppExplainPersonal),
        (Forbid::Secrets, Msg::AppExplainSecrets),
        (Forbid::VirtualDiskOrMailbox, Msg::AppExplainDiskFile),
        (Forbid::MessengerData, Msg::AppExplainPersonal),
        (Forbid::BrowserProfile, Msg::AppExplainPersonal),
        (Forbid::Quarantine, Msg::AppExplainInQuarantine),
        (Forbid::GitRepository, Msg::AppExplainGit),
    ] {
        assert_eq!(leave(&against(vec![forbidden(forbid.clone())])), Some(msg), "{forbid:?}");
    }
}

#[test]
fn what_keeps_it_from_being_cleaned_now_is_said_and_the_rest_counted() {
    let said = says(Lang::En, Verdict::NotNow, &against(vec![running(), WhyNot::NothingToFree])).unwrap();
    assert_eq!(said, "code.exe is open. Close it and explain again. 1 more under Details.");
    let empty = Explanation { expected_freed_bytes: 0, ..folder() };
    assert_eq!(says(Lang::En, Verdict::NotNow, &empty).unwrap(), "Deleting it would free nothing.");
}

#[test]
fn details_start_closed_and_another_explanation_starts_closed_again() {
    let mut e = against(vec![WhyNot::ReportOnly]);
    let why = e.rule.as_ref().unwrap().full.source.clone();
    let (f, mut window) = open("explain-details", Lang::En, e.clone(), 1120.0, 1600.0);
    assert!(!window.shows(&why), "{:#?}", window.widgets);
    open_details(&mut window, Lang::En);
    assert!(window.shows(&why), "{:#?}", window.widgets);
    e.files = 2;
    f.core.shared.lock().unwrap().explain.explanation = Some(Arc::new(e));
    window.draw();
    assert!(!window.shows(&why), "{:#?}", window.widgets);
}

#[test]
fn the_keyboard_opens_the_details() {
    let (f, mut window) = open("explain-keyboard", Lang::En, folder(), 1120.0, 720.0);
    let at = window.widget("Details");
    assert_eq!(at.role, egui::accesskit::Role::Button);
    window.tab_to(at.rect.center());
    window.key(egui::Key::Enter);
    assert!(f.core.shared.lock().unwrap().explain.opened.is_some());
    assert!(window.shows(Lang::En.t(Msg::AppExplainWhy)), "{:#?}", window.widgets);
}

#[test]
fn the_size_card_says_it_frees_less_when_it_does() {
    let said = Lang::En.fmt(Msg::AppExplainFreed, &[("size", &wdc_core::fmt::bytes(Lang::En, 1 << 30))]);
    let (_f, window) = open("explain-freed-all", Lang::En, folder(), 1120.0, 720.0);
    assert!(!window.shows("would free"), "{:#?}", window.widgets);
    let e = Explanation { expected_freed_bytes: 1 << 30, ..folder() };
    let (_f, window) = open("explain-freed-less", Lang::En, e, 1120.0, 720.0);
    assert!(window.shows(&said), "{:#?}", window.widgets);
}

#[test]
fn nothing_lies_outside_the_window_and_the_first_page_has_the_verdict_and_the_size() {
    for (width, height) in [(320.0, 200.0), (640.0, 400.0), (1120.0, 720.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let fixture = format!("explain-fits-{width}-{}", lang.tag());
            let (f, mut window) = open(&fixture, lang, folder(), width, height);
            for (name, e, expected) in cases() {
                let size = wdc_core::fmt::bytes(lang, e.bytes_on_disk);
                show(&f, &mut window, e);
                if width == 640.0 {
                    let mut first = vec![lang.t(headline(expected)).to_string()];
                    if !matches!(expected, Verdict::Gone | Verdict::Link) {
                        first.push(size);
                    }
                    for text in first {
                        let p = window.painted.iter().find(|p| p.text == text);
                        let p = p.unwrap_or_else(|| panic!("{name}: {text}: {:#?}", window.painted));
                        assert!(p.clip.expand(1.0).contains_rect(p.ink), "{name} {}: {p:?}", lang.tag());
                    }
                }
                for open in [false, true] {
                    if open {
                        let mut s = f.core.shared.lock().unwrap();
                        s.explain.opened = s.explain.explanation.clone();
                        drop(s);
                        window.draw();
                    }
                    for p in window.painted.iter().filter(|p| p.clip.intersects(p.ink)) {
                        assert!(p.ink.left() >= -0.5 && p.ink.right() <= width + 0.5, "{name} {width}: {p:?}");
                        assert!(p.ink.right() <= p.clip.right() + 1.0, "{name} {width} {}: cut {p:?}", lang.tag());
                    }
                }
            }
        }
    }
}

#[test]
fn explain_draws_nothing_at_rest() {
    let (_f, mut window) = open("explain-rest", Lang::En, folder(), 1120.0, 720.0);
    assert_eq!(window.frames_until_still(), 1);
    open_details(&mut window, Lang::En);
    assert_eq!(window.frames_until_still(), 1);
}

#[test]
fn with_nothing_explained_a_button_opens_the_folders() {
    for lang in [Lang::En, Lang::PtBr] {
        let f = Fixture::new(&format!("explain-none-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        f.core.shared.lock().unwrap().view = View::Explain;
        let mut window = Window::new(&f, 640.0, 400.0);
        window.draw();
        assert!(window.shows(lang.t(Msg::AppExplainNoneTitle)));
        window.click(lang.t(Msg::AppExplainSeeFolders));
        assert!(f.core.shared.lock().unwrap().view == View::Space);
    }
}

/// The explanation the engine gives of a driver package older than the installed driver.
fn older_artifact(base: &std::path::Path) -> Explanation {
    // The real long path: the runner's TEMP has a short name, and explain compares with the
    // path Windows resolves.
    let real = std::fs::canonicalize(base).unwrap().to_string_lossy().into_owned();
    let base = std::path::PathBuf::from(real.strip_prefix(r"\\?\").unwrap_or(&real));
    let text = |p: std::path::PathBuf| p.to_string_lossy().into_owned();
    let env = [
        ("USERPROFILE", text(base.join("u"))),
        ("APPDATA", text(base.join("u").join("AppData").join("Roaming"))),
        ("LOCALAPPDATA", text(base.join("u").join("AppData").join("Local"))),
        ("TEMP", text(base.join("u").join("AppData").join("Local").join("Temp"))),
        ("ProgramData", text(base.join("ProgramData"))),
    ];
    let env = env.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    // Windows writes NVIDIA 560.94 as 32.0.15.6094.
    let ctx = Context::new(env, Some(Default::default()), Some("32.0.15.6094".into()));
    let ota = base.join("ProgramData").join("NVIDIA Corporation").join("NVIDIA app").join("UpdateFramework").join("ota-artifacts");
    let item = ota.join("NVIDIA-552.22-dch");
    std::fs::create_dir_all(&item).unwrap();
    std::fs::write(item.join("setup.exe"), vec![7u8; 1 << 20]).unwrap();
    wdc_core::explain::explain(&text(item), &RuleSet::built_in(), &ctx, None)
}

#[test]
fn an_older_driver_package_as_the_engine_explains_it_is_the_persons_to_delete() {
    let f = Fixture::new("explain-real-steps");
    let e = older_artifact(&f.base);
    assert_eq!(e.why_not, [WhyNot::ReportOnly, WhyNot::OutsideAllowedRoots]);
    assert_eq!(verdict(&e), Verdict::Yourself);
    let mut window = Window::new(&f, 1120.0, 2400.0);
    show(&f, &mut window, e);
    assert!(window.shows(Lang::En.t(Msg::AppExplainYourselfTitle)), "{:#?}", window.widgets);
    assert!(window.shows("Remove-Item -LiteralPath"), "{:#?}", window.widgets);
}

/// Presses Tab until the row that opens the details has the focus.
fn tab_to_details(window: &mut Window, lang: Lang, name: &str) -> egui::Id {
    for _ in 0..40 {
        window.key(egui::Key::Tab);
        let Some(id) = window.focused() else { continue };
        let row = window.widget(lang.t(Msg::AppExplainDetails)).rect;
        if (window.rect_of(id).center() - row.center()).length() < 1.0 {
            return id;
        }
    }
    panic!("{name}: the focus never reached the details");
}

/// Whether the text painted as `text` shows whole, and so does `rect` around it.
fn shows_whole(window: &Window, text: &str, rect: Option<egui::Rect>) -> bool {
    window.painted.iter().any(|p| p.text == text && p.clip.expand(0.5).contains_rect(rect.unwrap_or(p.ink)))
}

#[test]
fn the_details_row_reached_with_the_keyboard_is_whole_on_screen() {
    let mut wrong = Vec::new();
    for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            for (n, (name, e, _)) in cases().into_iter().enumerate() {
                let fixture = format!("explain-tab-{width}-{}-{n}", lang.tag());
                let (_f, mut window) = open(&fixture, lang, e, width, height);
                tab_to_details(&mut window, lang, name);
                let row = window.widget(lang.t(Msg::AppExplainDetails)).rect;
                if !shows_whole(&window, lang.t(Msg::AppExplainDetails), Some(row)) {
                    wrong.push(format!("{name} {width} {}: {row:?}", lang.tag()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_keys_bring_the_last_line_of_the_details_on_screen() {
    let mut wrong = Vec::new();
    for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
        for (n, (name, e, _)) in cases().into_iter().enumerate() {
            let Some(last) = e.why_not.last().map(|w| w.text(Lang::En)) else { continue };
            let (f, mut window) = open(&format!("explain-end-{width}-{n}"), Lang::En, e, width, height);
            {
                let mut s = f.core.shared.lock().unwrap();
                s.explain.opened = s.explain.explanation.clone();
            }
            window.draw();
            window.key(egui::Key::End);
            if !shows_whole(&window, &last, None) {
                wrong.push(format!("{name} {width}: {last}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn up_and_down_scroll_the_page_and_leave_the_focus_on_the_details_row() {
    for (width, height) in [(640.0, 400.0), (320.0, 200.0)] {
        let e = against(vec![running(), WhyNot::NothingToFree]);
        let (f, mut window) = open(&format!("explain-arrows-{width}"), Lang::En, e.clone(), width, height);
        let row = tab_to_details(&mut window, Lang::En, "arrows");
        window.key(egui::Key::Enter);
        let at = |window: &Window| window.widget("Details").rect.top();
        let start = at(&window);
        for _ in 0..3 {
            window.key(egui::Key::ArrowDown);
            assert_eq!(window.focused(), Some(row), "{width}: Down left the row");
        }
        assert!(at(&window) < start, "{width}: Down did not scroll");
        for _ in 0..3 {
            window.key(egui::Key::ArrowUp);
            assert_eq!(window.focused(), Some(row), "{width}: Up left the row");
        }
        assert_eq!(at(&window), start, "{width}: Up did not scroll back");
        // Another explanation starts at its top.
        window.key(egui::Key::End);
        assert!(at(&window) < start);
        let title = Lang::En.t(Msg::AppExplainNotNowTitle);
        assert!(!shows_whole(&window, title, None), "{width}: still at the top");
        show(&f, &mut window, e);
        assert!(shows_whole(&window, title, None), "{width}: {:#?}", window.painted);
    }
}

#[test]
fn what_deleting_costs_is_withheld_while_a_condition_is_not_met() {
    let cost = rule("pip-cache").full.cost.clone();
    let unsure = Lang::En.t(Msg::AppExplainNotSafe);
    // The row says the short words of what happens, and Details the rule's cost in full.
    let short = item_words(Lang::En, "pip-cache").expect("a built-in rule").1;
    let (_f, mut window) = open("explain-cost-met", Lang::En, folder(), 1120.0, 1400.0);
    let painted = |window: &Window, text: &str| window.painted.iter().any(|p| p.text == text);
    assert!(painted(&window, &short) && !window.shows(unsure), "{:#?}", window.painted);
    open_details(&mut window, Lang::En);
    assert!(painted(&window, &cost.replace('`', "")) && !window.shows(unsure), "{cost}: {:#?}", window.painted);
    let (_f, window) = open("explain-cost-unmet", Lang::En, against(vec![running()]), 1120.0, 720.0);
    assert!(painted(&window, unsure) && !window.shows(&cost) && !painted(&window, &short), "{:#?}", window.painted);
}

#[test]
fn each_verdict_has_one_row_with_what_is_true_of_it() {
    let pip = item_words(Lang::En, "pip-cache").expect("a built-in rule");
    let unknown = Lang::En.t(Msg::ItemNameUnknown);
    let size = wdc_core::fmt::bytes(Lang::En, folder().bytes_on_disk);
    let mut gone = folder();
    gone.exists = false;
    let mut link = folder();
    link.kind = "link";
    let mut unruled = folder();
    (unruled.rule, unruled.actionable) = (None, false);
    let cases = [
        ("cleanable", folder(), pip.0.clone(), Some(pip.1.clone()), true),
        ("gone", gone, pip.0.clone(), None, false),
        ("link", link, pip.0.clone(), None, false),
        ("unknown", unruled, unknown.to_string(), Some(Lang::En.t(Msg::AppExplainNoRule).to_string()), true),
    ];
    for (case, e, name, line, sized) in cases {
        let path = e.item.clone();
        let (_f, window) = open(&format!("explain-row-{case}"), Lang::En, e, 1120.0, 900.0);
        let painted = |text: &str| window.painted.iter().any(|p| p.text == text);
        assert!(painted(&name) && painted(&path), "{case}: {:#?}", window.painted);
        assert_eq!(painted(&size), sized, "{case}: {:#?}", window.painted);
        match line {
            Some(line) => assert!(painted(&line), "{case}: {:#?}", window.painted),
            None => assert!(!painted(&pip.1), "{case}: {:#?}", window.painted),
        }
        assert_eq!(window.widgets.iter().filter(|w| w.role == egui::accesskit::Role::Heading).count(), 1, "{case}");
    }
}

#[test]
fn a_cleanable_old_temporary_item_is_said_to_move() {
    let e = Explanation { rule: Some(rule("temp-old")), ..folder() };
    let (_f, window) = open("explain-temp", Lang::En, e, 1120.0, 900.0);
    let painted = |m| window.painted.iter().any(|p| p.text == Lang::En.t(m));
    assert!(painted(Msg::ItemLineTempMove) && !painted(Msg::ItemLineTemp), "{:#?}", window.painted);
}

#[test]
fn the_sentence_starts_where_the_titles_text_does() {
    for (width, height) in [(1120.0, 720.0), (640.0, 400.0), (320.0, 200.0)] {
        for lang in [Lang::En, Lang::PtBr] {
            let (_f, window) = open(&format!("explain-under-{width}-{}", lang.tag()), lang, folder(), width, height);
            let left = |m| window.painted.iter().find(|p| p.text == lang.t(m)).unwrap_or_else(|| panic!("{:#?}", window.painted)).ink.left();
            let (title, said) = (left(Msg::AppExplainCleanTitle), left(Msg::AppExplainActionable));
            assert!((title - said).abs() <= 2.0, "{width} {lang:?}: title {title}, sentence {said}");
        }
    }
}

#[test]
fn an_item_of_no_rule_is_said_so_once() {
    let unruled = |why_not| Explanation { rule: None, ..against(why_not) };
    for lang in [Lang::En, Lang::PtBr] {
        let line = lang.t(Msg::AppExplainNoRule);
        // The page's title and sentence say that the app does not know it.
        let (f, mut window) = open(&format!("explain-norule-{}", lang.tag()), lang, unruled(vec![WhyNot::NoRule]), 1120.0, 900.0);
        assert!(!window.painted.iter().any(|p| p.text == line), "{:#?}", window.painted);
        show(&f, &mut window, unruled(vec![WhyNot::NoRule, forbidden(Forbid::Secrets)]));
        assert!(window.painted.iter().any(|p| p.text == line), "{:#?}", window.painted);
    }
}

/// The page with nothing explained, in a window it does not fit: the smallest, with a notice.
fn nothing_explained(name: &str, lang: Lang) -> (Fixture, Window) {
    let f = Fixture::new(name);
    *f.core.lang.lock().unwrap() = lang;
    f.core.shared.lock().unwrap().notice.push(Who::You, Asked::Plan("d3m0".into()), Why::Expired);
    f.core.set_view(View::Explain);
    let mut window = Window::new(&f, 320.0, 200.0);
    window.draw();
    (f, window)
}

#[test]
fn down_on_the_empty_pages_button_scrolls_and_leaves_the_focus_on_it() {
    for lang in [Lang::En, Lang::PtBr] {
        let (_f, mut window) = nothing_explained(&format!("explain-none-down-{}", lang.tag()), lang);
        let title = lang.t(Msg::AppExplainNoneTitle);
        let button = window.tab_to_named(lang.t(Msg::AppExplainSeeFolders));
        window.key(egui::Key::Home);
        let top = window.widget(title).rect.top();
        window.key(egui::Key::ArrowDown);
        assert_eq!(window.focused(), Some(button), "{lang:?}: Down left the button");
        assert!(window.widget(title).rect.top() < top, "{lang:?}: Down did not scroll");
        window.key(egui::Key::ArrowUp);
        assert_eq!(window.focused(), Some(button), "{lang:?}: Up left the button");
    }
}

#[test]
fn tab_brings_the_empty_pages_button_whole_on_screen() {
    for lang in [Lang::En, Lang::PtBr] {
        let (_f, mut window) = nothing_explained(&format!("explain-none-tab-{}", lang.tag()), lang);
        let go = lang.t(Msg::AppExplainSeeFolders);
        // The button is the last thing of the page: End shows it, and only Home leaves it below.
        window.key(egui::Key::End);
        window.key(egui::Key::Home);
        assert!(!window.button_whole(go), "{lang:?}: nothing to scroll to");
        window.tab_to_named(go);
        assert!(window.button_whole(go), "{lang:?}: {:#?}", window.painted);
    }
}

#[test]
fn the_empty_page_opened_again_starts_at_its_top() {
    let (f, mut window) = nothing_explained("explain-none-reopen", Lang::En);
    let title = Lang::En.t(Msg::AppExplainNoneTitle);
    let top = window.widget(title).rect.top();
    window.key(egui::Key::End);
    assert!(window.widget(title).rect.top() < top, "nothing to scroll");
    f.core.set_view(View::Space);
    f.core.set_view(View::Explain);
    window.draw();
    assert_eq!(window.widget(title).rect.top(), top);
}

#[test]
fn the_empty_state_names_the_control_that_explains_and_the_screen_it_is_on() {
    for lang in [Lang::En, Lang::PtBr] {
        let said = lang.t(Msg::AppExplainNone);
        for name in [lang.t(Msg::AppSpaceWhat), lang.t(Msg::NavSpace)] {
            assert!(said.contains(name), "{lang:?}: {said:?} does not name {name:?}");
        }
        let f = Fixture::new(&format!("explain-none-{}", lang.tag()));
        *f.core.lang.lock().unwrap() = lang;
        f.core.set_view(View::Explain);
        let mut window = Window::new(&f, 1120.0, 720.0);
        window.draw();
        assert!(window.shows(said), "{lang:?}: {:#?}", window.widgets);
    }
}
