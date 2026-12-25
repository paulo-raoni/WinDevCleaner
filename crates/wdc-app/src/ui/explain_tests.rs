//! "Explain": each condition says in words whether it is met, and the window speaks of no
//! command line.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde_json::json;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::rules::{CondResult, Condition, Found};

use crate::core::View;
use crate::testing::{Fixture, Window};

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
