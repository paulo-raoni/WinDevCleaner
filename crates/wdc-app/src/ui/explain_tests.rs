//! "Explain": each condition says in words whether it is met, and the window speaks of no
//! command line.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde_json::json;
use wdc_core::explain::{HardLinked, ManualSteps, WhyNot};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::rules::{CondResult, Condition, Found, Origin};

use crate::core::View;
use crate::testing::{hostile, shows_and_never_obeys, Fixture, Window};

fn condition(passed: bool) -> CondResult {
    let names = vec!["code.exe".to_string()];
    let found = if passed { Found::NotRunning { names: names.clone() } } else { Found::Running { names: names.clone() } };
    CondResult { condition: Condition::ProcessNotRunning { names }, passed, found, detail: "demonstration".into() }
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
            s.explain.explanation = Some(Arc::new(e));
            s.view = View::Explain;
        }
        let mut window = Window::new(&f, 1120.0, 900.0);
        window.draw();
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
    shows_and_never_obeys(&window, &["item", "name", "file", "command", "parent", "found", "why"]);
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
    shows_and_never_obeys(&window, &["title", "evidence", "source", "cost", "instructions"]);
}

#[test]
fn a_rule_from_the_persons_file_is_said_to_move_and_delete_nothing_in_both_languages() {
    for (lang, said) in [(Lang::En, "it only reports: nothing is moved or deleted."), (Lang::PtBr, "ela só informa: nada é movido nem apagado.")] {
        let text = lang.fmt(Msg::AppExplainLocalRule, &[("file", "demo.toml")]);
        assert!(text.ends_with(said), "{text}");
    }
}
