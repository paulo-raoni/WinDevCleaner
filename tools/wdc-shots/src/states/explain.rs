//! "Explain": why a path is here and what deleting it would free.

use std::sync::Arc;

use wdc_core::act::{Forbid, Verdict};
use wdc_core::explain::{Explanation, HardLinked, ManualSteps, RuleInfo, WhyNot};
use wdc_core::i18n::Lang;
use wdc_core::rules::{CondResult, Condition, Found, Origin, RuleSet};

use super::{Fill, Keep, State};
use crate::core::{AppCore, View};
use crate::demo::{self, GIB, MIB};

pub fn states() -> Vec<State> {
    vec![
        State::new("none", none),
        State::new("actionable", actionable),
        State::new("actionable-details", |app, lang| opened(app, lang, actionable)).size(1120.0, 800.0),
        State::new("actionable-small", actionable).size(640.0, 400.0),
        State::new("actionable-320", actionable).scaled(2.0),
        State::new("conditions-failed", conditions_failed),
        State::new("conditions-failed-small", conditions_failed).size(640.0, 400.0),
        State::new("report-only", report_only),
        State::new("never-touch", never_touch),
        State::new("unknown", unknown),
        State::new("missing", missing),
        State::new("link", link),
        State::new("hard-links", hard_links),
        State::new("hard-links-details", |app, lang| opened(app, lang, hard_links)),
        State::new("partial", partial),
        State::new("manual-steps", manual_steps),
        State::new("local-rule", local_rule),
    ]
}

/// The same state with its details open.
fn opened(app: &Arc<AppCore>, lang: Lang, fill: Fill) -> Keep {
    let keep = fill(app, lang);
    let mut s = app.shared.lock().unwrap();
    s.explain.opened = s.explain.explanation.clone();
    keep
}

fn never_touch(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = folder(r"demo-projects\demo-repository");
    e.why_not = vec![WhyNot::NoRule, WhyNot::Forbidden { forbid: Forbid::GitRepository }];
    show(app, e);
    None
}

fn none(app: &Arc<AppCore>, _: Lang) -> Keep {
    demo::mark(app);
    app.shared.lock().unwrap().view = View::Explain;
    None
}

pub(super) fn show(app: &AppCore, e: Explanation) {
    let mut s = app.shared.lock().unwrap();
    s.explain.explanation = Some(Arc::new(e));
    s.view = View::Explain;
}

/// A folder that exists, known by no rule, with nothing said against it yet.
fn folder(path: &str) -> Explanation {
    let path = format!(r"{}\{path}", demo::HOME);
    Explanation {
        path: path.clone(),
        exists: true,
        kind: "folder",
        final_path: Some(path.clone()),
        item: path.clone(),
        bytes_on_disk: 2 * GIB + 310 * MIB,
        logical_bytes: 2 * GIB,
        files: 12_345,
        errors: 0,
        complete: true,
        first_error_kind: None,
        expected_freed_bytes: 2 * GIB + 310 * MIB,
        hard_links: vec![],
        large_files: vec![],
        rule: None,
        unknown: true,
        match_conditions: vec![],
        require_conditions: vec![],
        running_owners: vec![],
        act_scope: Verdict {
            allowed_root: Some(demo::HOME.into()),
            is_allowed_root: false,
            inside_allowed_root: true,
            checked_path: path,
            forbidden: None,
        },
        actionable: false,
        why_not: vec![],
        manual: None,
        manual_steps: None,
    }
}

/// The built-in rule `id`, as an explanation carries it.
fn rule(id: &str, origin: Origin) -> RuleInfo {
    let mut full = RuleSet::built_in().rules.into_iter().find(|r| r.id == id).expect("a built-in rule");
    full.origin = origin.clone();
    RuleInfo {
        id: full.id.clone(),
        title: full.title.clone(),
        class: full.class,
        action: full.action,
        origin,
        evidence: full.evidence.clone(),
        source: full.source.clone(),
        cost: full.cost.clone(),
        instructions: full.instructions(Lang::En).map(str::to_string),
        last_verified: full.last_verified.clone(),
        full,
    }
}

/// An item of the rule `id`.
pub(super) fn known(path: &str, id: &str) -> Explanation {
    let mut e = folder(path);
    e.rule = Some(rule(id, Origin::BuiltIn));
    e.unknown = false;
    e
}

/// A condition of the rule as the demonstration finds it: met, with what the rule names.
fn met(condition: &Condition) -> CondResult {
    let file = |f: &str| f.rsplit('\\').next().unwrap_or(f).to_string();
    let found = match condition {
        Condition::ProcessNotRunning { names } => Found::NotRunning { names: names.clone() },
        Condition::ListedInFile { file: f, .. } => Found::Listed { file: file(f) },
        Condition::NotReferencedBy { file: f, .. } => Found::NotReferenced { file: file(f) },
        Condition::DriverVersionNotNewer { .. } => Found::DriverOlder { artifact: "000.00".into(), installed: "000.01".into() },
        other => panic!("no demonstration for {other:?}"),
    };
    CondResult { condition: condition.clone(), passed: true, found, detail: "demonstration".into() }
}

/// Gives `e` every condition of its rule, each of them met.
pub(super) fn all_met(e: &mut Explanation) {
    let rule = &e.rule.as_ref().expect("an item of a rule").full;
    e.match_conditions = rule.matches.iter().map(met).collect();
    e.require_conditions = rule.require.iter().map(met).collect();
}

fn actionable(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = known(r"AppData\Local\pip\Cache", "pip-cache");
    all_met(&mut e);
    e.actionable = true;
    show(app, e);
    None
}

fn conditions_failed(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = known(r".vscode\extensions\demo.editor-1.0.0", "vscode-obsolete-extension");
    all_met(&mut e);
    // The editor is open: the one condition about running programs is not met.
    let failed = e
        .require_conditions
        .iter_mut()
        .find(|c| matches!(c.condition, Condition::ProcessNotRunning { .. }))
        .expect("the rule asks that the editor is closed");
    let Condition::ProcessNotRunning { names } = &failed.condition else { unreachable!() };
    failed.found = Found::Running { names: names.clone() };
    failed.passed = false;
    e.why_not = vec![WhyNot::ConditionNotMet { condition: failed.condition.clone(), found: failed.found.clone() }];
    show(app, e);
    None
}

fn report_only(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = known(r".vscode\extensions\demo.editor-2.0.0", "vscode-installed-extension");
    e.why_not = vec![WhyNot::ReportOnly, WhyNot::AppManaged];
    show(app, e);
    None
}

fn unknown(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = folder(r"demo-projects\demo-data");
    e.why_not = vec![WhyNot::NoRule];
    show(app, e);
    None
}

fn missing(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = folder(r"demo-projects\demo-gone");
    e.exists = false;
    e.kind = "missing";
    e.why_not = vec![WhyNot::Missing, WhyNot::NoRule];
    show(app, e);
    None
}

fn link(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = folder(r"demo-projects\demo-link");
    e.kind = "link";
    e.bytes_on_disk = 0;
    e.files = 0;
    e.expected_freed_bytes = 0;
    e.why_not = vec![WhyNot::IsLink];
    show(app, e);
    None
}

fn hard_links(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = folder(r"demo-projects\demo-package.bin");
    e.kind = "file";
    e.files = 1;
    e.bytes_on_disk = 640 * MIB;
    e.expected_freed_bytes = 0;
    let inside = e.item.clone();
    let outside = format!(r"{}\demo-projects\demo-copy\demo-package.bin", demo::HOME);
    e.hard_links = vec![HardLinked {
        path: inside.clone(),
        bytes_on_disk: 640 * MIB,
        links: 2,
        names: vec![inside, outside.clone()],
        names_outside: vec![outside],
    }];
    e.why_not = vec![WhyNot::NoRule, WhyNot::NothingToFree];
    show(app, e);
    None
}

fn partial(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = known(r"AppData\Local\uv\cache", "uv-cache");
    all_met(&mut e);
    e.errors = 3;
    e.complete = false;
    e.why_not = vec![WhyNot::NotFullyReadable];
    show(app, e);
    None
}

fn manual_steps(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = known(r"demo-ota-artifacts\demo-000.00", "nvidia-ota-artifacts");
    let parent = format!(r"{}\demo-ota-artifacts", demo::HOME);
    all_met(&mut e);
    let command = format!("Remove-Item -LiteralPath '{}' -Recurse -Force", e.item);
    e.manual = Some(ManualSteps::Remove { command, parent });
    // What the engine says of such an artifact: its folder is outside every allowed root.
    e.act_scope.allowed_root = None;
    e.act_scope.inside_allowed_root = false;
    e.why_not = vec![WhyNot::ReportOnly, WhyNot::OutsideAllowedRoots];
    show(app, e);
    None
}

fn local_rule(app: &Arc<AppCore>, _: Lang) -> Keep {
    let mut e = folder(r"demo-projects\demo-output");
    let file = format!(r"{}\AppData\Local\WinDevCleaner\rules\demo.toml", demo::HOME);
    let mut info = rule("pip-cache", Origin::Local(file));
    info.full.title = "Demo build output".into();
    info.full.title_pt_br = "Saída de compilação de demonstração".into();
    info.full.evidence = "Demonstration rule: the folder holds build output.".into();
    info.full.evidence_pt_br = "Regra de demonstração: a pasta guarda saída de compilação.".into();
    info.full.source = "Demonstration data.".into();
    info.full.source_pt_br = "Dados de demonstração.".into();
    info.full.cost = "The next build takes longer.".into();
    info.full.cost_pt_br = "A próxima compilação demora mais.".into();
    info.full.instructions = None;
    info.full.instructions_pt_br = None;
    info.instructions = None;
    info.action = wdc_core::rules::Action::ReportOnly;
    e.rule = Some(info);
    e.unknown = false;
    e.why_not = vec![WhyNot::LocalRule];
    show(app, e);
    None
}
