//! "Plan": the drafted plan, with what was left out.

use std::sync::Arc;
use std::time::{Duration, Instant};

use wdc_core::explain::WhyNot;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{Draft, NotIncluded, Plan};

use super::{Keep, State};
use crate::core::act::Act;
use crate::core::{AppCore, Running, Snapshot, View};
use crate::demo;

pub fn states() -> Vec<State> {
    vec![
        State::new("none", none),
        State::new("none-small", none).size(640.0, 400.0),
        State::new("none-scanned", none_scanned),
        State::new("none-scanned-small", none_scanned).size(640.0, 400.0),
        State::new("drafting", drafting),
        State::new("drafting-small", drafting).size(640.0, 400.0),
        State::new("drafted", drafted),
        State::new("drafted-small", drafted).size(640.0, 400.0),
        State::new("drafted-tiny", drafted).scaled(2.0),
        State::new("left-out", left_out).size(1120.0, 900.0),
        State::new("left-out-many", left_out_many).size(1120.0, 1400.0),
        State::new("left-out-many-first", left_out_many),
        State::new("left-out-many-small", left_out_many).size(640.0, 400.0),
        State::new("left-out-rules", left_out_rules).size(1120.0, 900.0).open(Msg::AppDetails),
        State::new("left-out-rules-small", left_out_rules).size(640.0, 400.0).open(Msg::AppDetails),
        // One group open, the largest: its name is the first that offers its paths.
        State::new("left-out-group-open", left_out_rules).open(Msg::AppDetails).then_open(Msg::AppLeftOutShow).reveal(Msg::AppLeftOut),
        State::new("nothing-to-clean", nothing_to_clean),
        State::new("applying", applying),
        State::new("applying-small", applying).size(640.0, 400.0),
        State::new("error", error),
        State::new("error-small", error).size(640.0, 400.0),
        State::new("open", drafted).size(1120.0, 900.0).open(Msg::ItemNameUv),
        State::new("open-focused", drafted).size(1120.0, 900.0).open_focused(Msg::ItemNameUv),
        State::new("open-small", drafted).size(640.0, 800.0).open(Msg::ItemNameUv),
        State::new("open-tiny", drafted).size(320.0, 900.0).open(Msg::ItemNameUv),
        State::new("many", many).size(1120.0, 1000.0),
        State::new("many-tiny", many).size(320.0, 1000.0),
        State::new("held", drafted).held(),
        State::new("held-scan-alone", none_scanned).held(),
    ]
}

fn none(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    app.shared.lock().unwrap().view = View::Plan;
    None
}

/// No plan, with a scan loaded.
fn none_scanned(app: &Arc<AppCore>, lang: Lang) -> Keep {
    none(app, lang);
    app.shared.lock().unwrap().space.loaded = Some(demo::loaded());
    None
}

fn drafting(app: &Arc<AppCore>, lang: Lang) -> Keep {
    none(app, lang);
    app.shared.lock().unwrap().plan.drafting = 1;
    None
}

fn show(app: &AppCore, draft: Result<Draft, String>) {
    let mut s = app.shared.lock().unwrap();
    s.space.loaded = Some(demo::loaded());
    s.plan.draft = Some(draft.map(Arc::new));
    s.view = View::Plan;
}

fn out(path: &str, why_not: Vec<WhyNot>) -> NotIncluded {
    NotIncluded { path: format!(r"{}\{path}", demo::HOME), rule_id: None, why_not }
}

fn reasons() -> Vec<NotIncluded> {
    vec![
        out(r".vscode\extensions\demo.editor-2.0.0", vec![WhyNot::ReportOnly, WhyNot::AppManaged]),
        out(r"demo-projects\demo-link", vec![WhyNot::IsLink]),
        out(r"AppData\Local\demo-cache", vec![WhyNot::NothingToFree]),
    ]
}

fn drafted(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, Ok(Draft { plan: demo::plan(), not_included: vec![] }));
    None
}

fn many(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, Ok(Draft { plan: demo::many_plan(), not_included: vec![] }));
    None
}

fn left_out(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, Ok(Draft { plan: demo::plan(), not_included: reasons() }));
    None
}

/// More items left out than the view lists.
fn left_out_many(app: &Arc<AppCore>, _: Lang) -> Keep {
    let many = (0..52).map(|i| out(&format!(r"demo-projects\demo-project-{i:02}"), vec![WhyNot::NoRule])).collect();
    show(app, Ok(Draft { plan: demo::plan(), not_included: many }));
    None
}

/// Many items left out, of several rules and of none.
pub(super) fn of_several_rules() -> Vec<NotIncluded> {
    let of = |n: usize, rule: Option<&str>, path: &str, why: WhyNot| {
        let item = |i| NotIncluded { rule_id: rule.map(Into::into), ..out(&format!("{path}-{i:02}"), vec![why.clone()]) };
        (0..n).map(item).collect::<Vec<_>>()
    };
    [
        of(34, Some("temp-old"), r"AppData\Local\Temp\demo-unpack", WhyNot::NothingToFree),
        of(21, Some("vscode-obsolete-extension"), r".vscode\extensions\demo.helper", WhyNot::NotFullyReadable),
        of(12, None, r"demo-projects\demo-project", WhyNot::NoRule),
        of(3, Some("playwright-browsers"), r"AppData\Local\ms-playwright\chromium", WhyNot::NothingToFree),
        of(1, None, r"demo-projects\demo-link", WhyNot::IsLink),
    ]
    .concat()
}

fn left_out_rules(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, Ok(Draft { plan: demo::plan(), not_included: of_several_rules() }));
    None
}

fn nothing_to_clean(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, Ok(Draft { plan: Plan::new(vec![], demo::T0), not_included: reasons() }));
    None
}

/// An approved deletion that has not ended.
fn applying(app: &Arc<AppCore>, lang: Lang) -> Keep {
    drafted(app, lang);
    let plan = demo::plan();
    let act = Act::for_plan(&plan, true);
    // What the request's card held when it was approved.
    let snapshot = Arc::new(Snapshot::of(&plan, None, Some(&demo::loaded()), &[]));
    let plan = Arc::new(plan);
    // It starts later than any image is taken, so the seconds it says are always 0: a start that
    // has passed would count the machine's own time.
    let since = Instant::now() + Duration::from_secs(3600);
    app.shared.lock().unwrap().approval.running = vec![Running { id: 1, act, since, plan, purge_now: true, snapshot }];
    None
}

fn error(app: &Arc<AppCore>, _: Lang) -> Keep {
    show(app, Err("demonstration: the plan could not be saved".into()));
    None
}
