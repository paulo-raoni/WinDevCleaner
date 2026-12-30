//! The assistant: beside every screen, with an answer open, moved, docked, in small windows and
//! its section of Settings.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use eframe::egui::Color32;
use serde_json::json;
use wdc_app::platform::{Settings, SystemColors};
use wdc_core::activity::{Status, What};
use wdc_core::i18n::{Lang, Msg};
use wdc_core::link::AgentHandler;
use wdc_core::tools;

use super::{Keep, State};
use crate::core::{AppCore, Approval};
use crate::demo::{self, Agent};

const OPEN: &[Msg] = &[Msg::AssistOpen];
const ANSWER: &[Msg] = &[Msg::AssistOpen, Msg::AssistQScan];
const MOVED: &[Msg] = &[Msg::AssistOpen, Msg::AssistMove, Msg::AssistCentre];
const MENU: &[Msg] = &[Msg::AssistOpen, Msg::AssistMove];
const DOCKED: &[Msg] = &[Msg::AssistOpen, Msg::AssistDock];
const ASK_SPACE: &[Msg] = &[Msg::AskDoSpace];
const COPIED: &[Msg] = &[Msg::AskDoSpace, Msg::AskCopy];
const IN_PANEL: &[Msg] = &[Msg::AssistOpen, Msg::AskDoSpace];

/// The state `from` of another screen, under a name of its own.
fn of(states: Vec<State>, from: &str, name: &'static str) -> State {
    let mut state = states.into_iter().find(|s| s.name == from).expect("a state of that name");
    state.name = name;
    state
}

/// One of Windows' dark high contrast themes, whichever theme the image is of.
fn contrast(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let c = SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(26, 235, 255),
        highlight_text: Color32::BLACK,
        hotlight: Color32::YELLOW,
        gray_text: Color32::from_rgb(63, 242, 63),
    };
    app.platform.replace(Some(Settings { animations: false, contrast: Some(c), software: false }));
    (super::space::states().into_iter().find(|s| s.name == "loaded").expect("a state of that name").fill)(app, lang)
}

const TALK_DOCKED: &[Msg] = &[Msg::AssistOpen, Msg::AssistDock];

/// The loaded Space screen.
fn loaded(app: &Arc<AppCore>, lang: Lang) -> Keep {
    (super::space::states().into_iter().find(|s| s.name == "loaded").expect("a state of that name").fill)(app, lang)
}

/// The agent waits for a message.
fn listen(app: &AppCore) {
    app.wait_asked(&json!({ "do": "ask" })).expect("the demo agent asks");
}

/// The agent's wait ended at its time: it still counts as listening for a while.
fn returned(app: &AppCore) {
    app.wait_asked(&json!({ "do": "end" })).expect("the demo agent's wait ends");
}

fn reply(app: &AppCore, text: &str) {
    app.call(tools::REPLY, &json!({ "text": text }), &AtomicBool::new(false)).expect("the demo agent replies");
}

/// The words of the demonstration conversation.
fn words(lang: Lang) -> [&'static str; 4] {
    match lang {
        Lang::En => [
            "What takes the most room?",
            "The caches of the demonstration editor. I can draft a plan that moves them to quarantine; nothing changes until you approve it in the app.",
            "Draft it, please.",
            "Are you still there?",
        ],
        Lang::PtBr => [
            "O que ocupa mais espaço?",
            "Os caches do editor de demonstração. Posso montar um plano para movê-los para a quarentena; nada muda até você aprovar no app.",
            "Pode montar o plano.",
            "Você ainda está aí?",
        ],
    }
}

/// A connected agent that listened, was asked and answered.
fn talked(app: &Arc<AppCore>, lang: Lang) -> Agent {
    loaded(app, lang);
    let agent = demo::connect_agent(app);
    let [asked, answer, ..] = words(lang);
    listen(app);
    app.write_to_agent(asked).expect("written");
    listen(app);
    reply(app, answer);
    agent
}

fn never(app: &Arc<AppCore>, lang: Lang) -> Keep {
    loaded(app, lang);
    Some(demo::connect_agent(app))
}

fn listening(app: &Arc<AppCore>, lang: Lang) -> Keep {
    loaded(app, lang);
    let agent = demo::connect_agent(app);
    returned(app);
    Some(agent)
}

fn conversation(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let agent = talked(app, lang);
    returned(app);
    Some(agent)
}

fn working(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let agent = talked(app, lang);
    app.write_to_agent(words(lang)[2]).expect("written");
    listen(app);
    Some(agent)
}

/// The one state that needs time to pass: an ask with nothing heard after it for over 5 s.
/// No reply here: one would count the agent as working for half a minute.
fn stopped(app: &Arc<AppCore>, lang: Lang) -> Keep {
    loaded(app, lang);
    let agent = demo::connect_agent(app);
    listen(app);
    app.write_to_agent(words(lang)[0]).expect("written");
    listen(app);
    listen(app);
    std::thread::sleep(std::time::Duration::from_millis(5200));
    app.write_to_agent(words(lang)[3]).expect("written");
    Some(agent)
}

fn paused(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let agent = talked(app, lang);
    app.pause_agent();
    app.write_to_agent(words(lang)[2]).expect("written");
    returned(app);
    Some(agent)
}

/// A message of a session that ended, with another agent connected and listening.
fn not_delivered(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let agent = talked(app, lang);
    app.write_to_agent(words(lang)[2]).expect("written");
    drop(agent);
    demo::wait("the first agent to leave", || app.conversation().name.is_none());
    let agent = demo::connect_agent_as(app, "Second Demo Agent");
    returned(app);
    Some(agent)
}

/// What the person was typing when the agent's request arrived.
fn draft(lang: Lang) -> &'static str {
    words(lang)[2]
}

/// The agent asks to move the demonstration plan, as the approval card's states show it.
fn request_arrives(app: &Arc<AppCore>, _: Lang) {
    let plan = Arc::new(demo::plan());
    let call = What::Call { tool: tools::REQUEST_APPLY.into(), target: plan.short_hash().into() };
    app.log.push(demo::AGENT, call, Status::Running);
    let mut approval = Approval::new(1, plan, false, Some(demo::AGENT.into()), true);
    approval.left_secs = 272;
    super::approval::card(app, approval);
}

/// A message of several lines and a long reply that looks like a button and a link: plain text.
fn long(app: &Arc<AppCore>, lang: Lang) -> Keep {
    loaded(app, lang);
    let agent = demo::connect_agent(app);
    listen(app);
    let (asked, answer) = match lang {
        Lang::En => (
            "This is a demonstration.\nLook at the caches of the demonstration editor,\nsay what a plan would move,\nand change nothing.",
            "This is a demonstration with invented data, to show how a long answer reads in the panel. The caches of the demonstration editor are the largest group here, followed by the download cache of a package manager and the build output of a demonstration project. A plan would move the first two to quarantine, where they stay until you delete them, and would leave the build output alone because no rule knows it. Nothing happens until you approve the request in the app's own card. Words such as [Approve] or an address such as https://example.invalid/demo are only text here: they are not a button and not a link, and pressing them does nothing at all. If you want the plan, write it here, and I will draft it and ask.",
        ),
        Lang::PtBr => (
            "Isto é uma demonstração.\nOlhe os caches do editor de demonstração,\ndiga o que um plano moveria\ne não mude nada.",
            "Isto é uma demonstração com dados inventados, para mostrar como uma resposta longa aparece no painel. Os caches do editor de demonstração são o maior grupo aqui, seguidos do cache de downloads de um gerenciador de pacotes e da saída de compilação de um projeto de demonstração. Um plano moveria os dois primeiros para a quarentena, onde ficam até você apagá-los, e deixaria a saída de compilação como está, porque nenhuma regra a conhece. Nada acontece até você aprovar o pedido no cartão do próprio app. Palavras como [Approve] ou um endereço como https://example.invalid/demo são só texto aqui: não são botão nem link, e clicar neles não faz nada. Se quiser o plano, escreva aqui, e eu o monto e peço.",
        ),
    };
    app.write_to_agent(asked).expect("written");
    listen(app);
    reply(app, answer);
    returned(app);
    Some(agent)
}

fn talk_contrast(app: &Arc<AppCore>, lang: Lang) -> Keep {
    let keep = conversation(app, lang);
    let c = SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(26, 235, 255),
        highlight_text: Color32::BLACK,
        hotlight: Color32::YELLOW,
        gray_text: Color32::from_rgb(63, 242, 63),
    };
    app.platform.replace(Some(Settings { animations: false, contrast: Some(c), software: false }));
    keep
}

/// The conversation with the agent in the panel.
fn talk() -> Vec<State> {
    let at = |name, fill, width, height| State::new(name, fill).size(width, height).press(OPEN);
    let regular = |name, fill| at(name, fill, 1120.0, 720.0);
    vec![
        State::new("talk-count", conversation),
        State::new("talk-count-tiny", conversation).size(320.0, 200.0),
        regular("talk-never", never),
        regular("talk-listening", listening),
        regular("talk-conversation", conversation),
        regular("talk-working", working),
        regular("talk-stopped", stopped),
        regular("talk-paused", paused),
        regular("talk-not-delivered", not_delivered),
        State::new("talk-request", conversation).press(IN_PANEL),
        regular("talk-docked", conversation).press(TALK_DOCKED),
        regular("talk-high-contrast", talk_contrast),
        regular("talk-long", long),
        regular("talk-request-arrived", conversation).arrival(draft, request_arrives),
        at("talk-request-arrived-small", conversation, 640.0, 400.0).arrival(draft, request_arrives),
        at("talk-least", conversation, 900.0, 600.0),
        at("talk-small", conversation, 640.0, 400.0),
        at("talk-small-stopped", stopped, 640.0, 400.0),
        at("talk-small-never", never, 640.0, 400.0),
        State::new("talk-small-request", conversation).size(640.0, 400.0).press(IN_PANEL),
        at("talk-fill", conversation, 480.0, 300.0),
        at("talk-tiny", conversation, 320.0, 200.0),
        at("talk-tiny-never", never, 320.0, 200.0),
        at("talk-tiny-not-delivered", not_delivered, 320.0, 200.0),
    ]
}

/// The loaded Space screen with the tile hidden.
fn hidden(app: &Arc<AppCore>, lang: Lang) -> Keep {
    app.set_assistant_shown(false);
    (super::space::states().into_iter().find(|s| s.name == "loaded").expect("a state of that name").fill)(app, lang)
}

/// The balloons and the request ready to paste: with no agent the way to connect one, with an
/// agent the box in the panel.
fn balloons() -> Vec<State> {
    let space = |name| of(super::space::states(), "loaded", name);
    let growth = |name| of(super::growth::states(), "changes", name);
    let explain = |name| of(super::explain::states(), "actionable", name);
    let plan = |name| of(super::plan::states(), "drafted", name);
    let quarantine = |name| of(super::quarantine::states(), "held-many", name);
    let system = |name| of(super::system::states(), "items", name);
    let programs = |name| of(super::programs::states(), "list-with-leftovers", name);
    let nav = |name| of(super::agent::states(), "no-activity", name);
    let at = |state: State, width, height| state.size(width, height);
    let regular = |state: State| at(state, 1120.0, 720.0);
    let small = |state: State| at(state, 640.0, 400.0);
    vec![
        regular(space("connect-space")).press(ASK_SPACE),
        regular(growth("connect-growth")).press(&[Msg::AskDoGrowth]),
        regular(explain("connect-explain")).press(&[Msg::AskDoExplain]),
        regular(plan("connect-plan")).press(&[Msg::AskDoPlan]),
        regular(quarantine("connect-quarantine")).press(&[Msg::AskDoQuarantine]),
        regular(system("connect-system")).press(&[Msg::AskDoSystem]).above(),
        regular(programs("connect-programs")).press(&[Msg::AskDoPrograms]),
        regular(nav("connect-nav")),
        at(nav("connect-nav-least"), 900.0, 600.0),
        small(nav("connect-nav-small")),
        at(space("connect-space-least"), 900.0, 600.0).press(ASK_SPACE),
        small(space("connect-space-small")).press(ASK_SPACE),
        small(explain("connect-explain-small")).press(&[Msg::AskDoExplain]),
        at(space("connect-tiny"), 320.0, 200.0).press(&[Msg::AssistOpen, Msg::AskDoSpace]),
        regular(space("connect-then-connected")).press(ASK_SPACE).late_agent(),
        small(space("connect-then-connected-small")).press(ASK_SPACE).late_agent(),
        regular(State::new("connect-high-contrast", contrast)).press(ASK_SPACE),
        regular(space("balloon-space-connected")).agent(),
        small(space("balloon-space-small")),
        small(explain("balloon-explain-small")),
        small(plan("balloon-plan-small")),
        small(quarantine("balloon-quarantine-small")),
        regular(State::new("balloon-high-contrast", contrast)),
        regular(State::new("balloon-tile-hidden", hidden)),
        regular(space("ask-space")).press(ASK_SPACE).agent(),
        regular(space("ask-space-copied")).press(COPIED).agent(),
        regular(explain("ask-explain")).press(&[Msg::AskDoExplain]).agent(),
        regular(quarantine("ask-quarantine")).press(&[Msg::AskDoQuarantine]).agent(),
        regular(system("ask-system")).press(&[Msg::AskDoSystem]).agent(),
        regular(space("ask-in-panel")).press(IN_PANEL).agent(),
        regular(space("ask-docked")).press(&[Msg::AskDoSpace, Msg::AssistDock]).agent(),
        small(explain("ask-explain-small")).press(&[Msg::AskDoExplain]).agent(),
        at(space("ask-fill"), 480.0, 300.0).press(IN_PANEL).agent(),
        regular(State::new("ask-high-contrast", contrast)).press(ASK_SPACE).agent(),
        regular(space("flight-to-tile")).agent().flight(Msg::AskDoSpace, 0.1),
        regular(space("flight-to-agent")).flight(Msg::AskDoSpace, 0.1),
    ]
}

pub fn states() -> Vec<State> {
    let space = |name| of(super::space::states(), "loaded", name);
    let growth = |name| of(super::growth::states(), "changes", name);
    let explain = |name| of(super::explain::states(), "actionable", name);
    let plan = |name| of(super::plan::states(), "drafted", name);
    let quarantine = |name| of(super::quarantine::states(), "held-many", name);
    let system = |name| of(super::system::states(), "items", name);
    let programs = |name| of(super::programs::states(), "list-with-leftovers", name);
    let agent = |name| of(super::agent::states(), "connected", name);
    let settings = |name| of(super::settings::states(), "open", name);
    let at = |state: State, width, height| state.size(width, height);
    let regular = |state: State| at(state, 1120.0, 720.0);
    vec![
        regular(space("space")).press(OPEN),
        regular(growth("growth")).press(OPEN),
        regular(explain("explain")).press(OPEN),
        regular(plan("plan")).press(OPEN),
        regular(quarantine("quarantine")).press(OPEN),
        regular(system("system")).press(OPEN),
        regular(programs("programs")).press(OPEN),
        regular(agent("agent")).press(OPEN),
        regular(settings("settings")).press(OPEN),
        regular(space("space-answer")).press(ANSWER),
        State::new("high-contrast", contrast).press(ANSWER),
        regular(space("space-moved")).press(MOVED),
        regular(space("space-menu")).press(MENU),
        regular(space("space-docked")).press(DOCKED),
        regular(growth("growth-docked")).press(DOCKED),
        regular(explain("explain-docked")).press(DOCKED),
        regular(plan("plan-docked")).press(DOCKED),
        regular(quarantine("quarantine-docked")).press(DOCKED),
        regular(system("system-docked")).press(DOCKED),
        regular(programs("programs-docked")).press(DOCKED),
        regular(agent("agent-docked")).press(DOCKED),
        regular(settings("settings-docked")).press(DOCKED),
        at(space("space-regular-least"), 900.0, 600.0).press(OPEN),
        at(plan("plan-regular-least"), 900.0, 600.0).press(OPEN),
        at(quarantine("quarantine-regular-least"), 900.0, 600.0).press(OPEN),
        at(programs("programs-regular-least"), 900.0, 600.0).press(DOCKED),
        at(space("space-small"), 640.0, 400.0).press(OPEN),
        at(growth("growth-small"), 640.0, 400.0).press(OPEN),
        at(explain("explain-small"), 640.0, 400.0).press(OPEN),
        at(plan("plan-small"), 640.0, 400.0).press(OPEN),
        at(quarantine("quarantine-small"), 640.0, 400.0).press(OPEN),
        at(system("system-small"), 640.0, 400.0).press(OPEN),
        at(programs("programs-small"), 640.0, 400.0).press(OPEN),
        at(agent("agent-small"), 640.0, 400.0).press(OPEN),
        at(settings("settings-small"), 640.0, 400.0).press(OPEN),
        at(space("space-small-docked"), 640.0, 400.0).press(DOCKED),
        at(space("space-fill"), 480.0, 300.0).press(ANSWER),
        at(space("space-tiny"), 320.0, 200.0).press(OPEN),
        at(space("space-tile-small"), 480.0, 300.0),
        at(space("space-tile-tiny"), 320.0, 200.0),
        at(settings("settings-section"), 1120.0, 900.0),
        at(agent("agent-link"), 640.0, 400.0).press(&[Msg::AssistSettingsLink]),
    ]
    .into_iter()
    .chain(balloons())
    .chain(talk())
    .collect()
}
