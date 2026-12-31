//! States only `gallery` draws, where no state of a screen shows it at its best: a whole list in
//! sight, a request with few words, a conversation that fits. They are not in [`super::all`], so
//! `render` draws what it drew before them.

use std::sync::Arc;

use wdc_core::activity::Status;
use wdc_core::explain::Explanation;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::programs::{Field, Report, Scope};
use wdc_core::system::{Kind, Status as SystemStatus};
use wdc_core::tools;

use super::{agent, approval, assistant, explain, growth, programs, quarantine, result, system, Keep, State};
use crate::core::AppCore;
use crate::demo::{self, GIB, HOME, MIB};

const OPEN: &[Msg] = &[Msg::AssistOpen, Msg::AssistDock];
const OPEN_ONLY: &[Msg] = &[Msg::AssistOpen];

/// The changes of the demonstration, few enough to be all in sight.
pub fn growth() -> State {
    State::new("gallery-growth", |app, lang| {
        let keep = growth::changes(app, lang);
        let mut s = app.shared.lock().unwrap();
        if let Some(Ok(diff)) = s.growth.diff.as_mut() {
            let diff = Arc::make_mut(diff);
            diff.dirs.retain(|d| !d.path.ends_with("demo-old") && !d.path.ends_with(r"Yarn\Cache"));
            diff.files.clear();
            diff.more = 0;
        }
        keep
    })
}

/// An explanation with its details open, short enough to be all in sight.
pub fn explained() -> State {
    State::new("gallery-explain", |app, _| {
        let mut e: Explanation = explain::known(r"AppData\Local\uv\cache", "uv-cache");
        e.require_conditions = vec![explain::condition(true, explain::not_running())];
        e.actionable = true;
        // The size the plan and the quarantine give the same cache.
        (e.bytes_on_disk, e.logical_bytes, e.expected_freed_bytes) = (GIB + 87 * MIB, GIB, GIB + 87 * MIB);
        explain::show(app, e);
        let mut s = app.shared.lock().unwrap();
        s.explain.opened = s.explain.explanation.clone();
        None
    })
}

/// A drafted plan of three items, each by a rule the app knows.
pub fn plan() -> State {
    State::new("gallery-plan", |app, _| {
        let draft = wdc_core::plan::Draft { plan: approval::known_plan(), not_included: vec![] };
        let mut s = app.shared.lock().unwrap();
        s.space.loaded = Some(demo::loaded());
        s.plan.draft = Some(Ok(Arc::new(draft)));
        s.view = crate::core::View::Plan;
        None
    })
}

/// The result of a move, with the free space the Space screen gives: a move frees none.
pub fn moved() -> State {
    State::new("gallery-result", |app, lang| {
        let moved = result::states().into_iter().find(|s| s.name == "moved").expect("a state of that name");
        let keep = (moved.fill)(app, lang);
        if let Some(report) = app.shared.lock().unwrap().approval.last_apply.as_mut() {
            for volume in &mut Arc::make_mut(report).volumes {
                (volume.free_before, volume.free_after) = (Some(52 * GIB + 614 * MIB), Some(52 * GIB + 614 * MIB));
            }
        }
        keep
    })
}

/// The system items that fit, one of each group.
pub fn system_items() -> State {
    State::new("gallery-system", |app, _| {
        let items = vec![
            system::item(Kind::RecycleBin, None, Some(3 * GIB), SystemStatus::Measured),
            system::item(Kind::PageFile, Some(r"C:\pagefile.sys"), Some(8 * GIB), SystemStatus::Measured),
            system::item(Kind::ErrorReports, Some(r"C:\ProgramData\Microsoft\Windows\WER"), Some(120 * MIB), SystemStatus::Measured),
            system::item(Kind::SystemRestore, None, None, SystemStatus::NeedsAdmin),
            system::off(),
        ];
        system::show(app, items, None);
        None
    })
}

/// A handful of programs with their sizes, and what an uninstalled one left.
pub fn installed() -> State {
    State::new("gallery-programs", |app, _| {
        let list = [("Demo Compiler", 5200), ("Demo Designer", 3300), ("Demo Editor", 1224), ("Demo Viewer", 180)];
        let programs = list
            .iter()
            .map(|(name, mib)| {
                let mut p = programs::program(name, Scope::User);
                p.publisher = Some("Demo Vendor".into());
                p.reported_size_bytes = Some(mib * MIB);
                p
            })
            .collect();
        let leftovers = vec![programs::leftover("Demo Player", Field::Name)];
        programs::show(app, Report { programs, leftovers, leftovers_checked: true, ..Default::default() });
        None
    })
}

/// A connected agent and what it did, all of it in sight.
pub fn agent_at_work() -> State {
    State::new("gallery-agent", |app, lang| {
        agent::no_activity(app, lang);
        let connection = demo::connect_agent(app);
        let read = lang.fmt(
            Msg::AppActScanResult,
            &[("size", &wdc_core::fmt::bytes(lang, 61 * GIB)), ("files", &wdc_core::fmt::count(lang, 412_345))],
        );
        agent::call(app, tools::SCAN, HOME, Status::Done, Some(read));
        agent::call(app, tools::TREE, &format!(r"{HOME}\demo-projects"), Status::Done, None);
        agent::call(app, tools::EXPLAIN, &format!(r"{HOME}\AppData\Local\pip\Cache"), Status::Done, None);
        agent::call(app, tools::PLAN, "", Status::Done, None);
        agent::call(app, tools::QUARANTINE, "", Status::Done, Some(wdc_core::fmt::bytes(lang, 34 * GIB / 10)));
        Some(connection)
    })
}

/// What is in quarantine: two items that may go now and one still waiting, each by a rule the
/// app knows (an item of no known rule is never moved).
pub fn held_three() -> State {
    State::new("gallery-quarantine-three", |app, _| {
        quarantine::scanned(app);
        let mut items = held();
        items.push(quarantine::aged(3, quarantine::entry(2, r"AppData\Roaming\Code\CachedData", "vscode-caches", 412 * MIB)));
        quarantine::show(app, items, None, false);
        None
    })
}

fn held() -> Vec<wdc_core::quarantine::Entry> {
    vec![
        quarantine::aged(8, quarantine::entry(0, r"AppData\Local\pip\Cache", "pip-cache", 2 * GIB + 310 * MIB)),
        wdc_core::quarantine::Entry { explained: true, ..quarantine::entry(1, r"AppData\Local\uv\cache", "uv-cache", GIB + 87 * MIB) },
    ]
}

/// Two items in quarantine, both of which may go now.
pub fn held_two() -> State {
    State::new("gallery-quarantine", |app, _| {
        quarantine::scanned(app);
        let items = held();
        quarantine::show(app, items, None, false);
        None
    })
}

fn talk(app: &Arc<AppCore>, lang: Lang, turns: &[(&str, &str)]) -> Keep {
    assistant::loaded(app, lang);
    let agent = demo::connect_agent(app);
    assistant::listen(app);
    for (asked, answered) in turns {
        app.write_to_agent(asked).expect("written");
        assistant::listen(app);
        assistant::reply(app, answered);
    }
    assistant::returned(app);
    Some(agent)
}

fn long_talk(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let turns = match lang {
        Lang::En => [
            (
                "What takes the most room?",
                "In this demonstration scan AppData holds 38.0 GB of the 61.0 GB read. I can draft a plan for the rebuildable caches in it.",
            ),
            (
                "Can I get it back afterwards?",
                "From the quarantine, yes. A deletion for good cannot be undone. Nothing changes until you approve it in the app.",
            ),
        ],
        Lang::PtBr => [
            (
                "O que ocupa mais espaço?",
                "Nesta análise de demonstração, a pasta AppData tem 38,0 GB dos 61,0 GB lidos. Posso montar um plano com os caches que se refazem.",
            ),
            (
                "Dá para recuperar depois?",
                "Da quarentena, sim. Excluir de vez não tem volta. Nada muda até você aprovar no app.",
            ),
        ],
    };
    talk(app, lang, &turns)
}

fn short_talk(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let turns = match lang {
        Lang::En => [("What takes the most room?", "AppData: 38.0 GB of the 61.0 GB read.")],
        Lang::PtBr => [("O que ocupa mais espaço?", "AppData: 38,0 GB dos 61,0 GB lidos.")],
    };
    talk(app, lang, &turns)
}

/// The conversation with the agent, a question and an answer twice, docked beside the screen.
pub fn conversation() -> State {
    State::new("gallery-conversation", long_talk).press(OPEN).unfocus()
}

/// One question and one answer, short enough for a small window.
pub fn conversation_small() -> State {
    State::new("gallery-conversation-small", short_talk).press(OPEN_ONLY).unfocus()
}
