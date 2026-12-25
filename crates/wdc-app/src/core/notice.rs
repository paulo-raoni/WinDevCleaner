//! What the person is told and keeps being told: a request that ended without being applied,
//! and the screens that changed while they were deciding.

use std::fmt::Write;

use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::PlanRefusal;

use super::act::Act;
use super::{AppCore, Shared, View};

/// The most messages kept.
const MOST: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    You,
    /// The agent, by the name its client reports.
    Agent(String),
}

impl From<Option<&str>> for Who {
    fn from(agent: Option<&str>) -> Who {
        agent.map_or(Who::You, |a| Who::Agent(a.to_string()))
    }
}

impl Who {
    /// Who asked, as the start of a sentence. An agent is always called one, so that no name
    /// reads as the person.
    pub(crate) fn subject(&self, lang: Lang) -> String {
        match self {
            Who::You => lang.t(Msg::NoticeYou).into(),
            Who::Agent(name) => lang.fmt(Msg::NoticeTheAgent, &[("client", &shown_name(name))]),
        }
    }

    /// Who wanted a screen, inside a sentence.
    pub(crate) fn inline(&self, lang: Lang) -> String {
        match self {
            Who::You => lang.t(Msg::NoticeByYou).into(),
            Who::Agent(name) => lang.fmt(Msg::NoticeByAgent, &[("client", &shown_name(name))]),
        }
    }
}

/// A character that could break, reorder or hide the words around it: a line break or another
/// control, or an invisible format or direction character.
fn disturbs(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// An agent's name without the characters that disturb.
pub(crate) fn shown_name(name: &str) -> String {
    name.chars().filter(|&c| !disturbs(c)).collect()
}

/// A path, a rule id or a line that holds one, from outside the app: each character that
/// disturbs is written as its code, so that it is seen and two paths never look the same.
pub(crate) fn shown_path(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if disturbs(c) {
            // Writing into a `String` cannot fail.
            let _ = write!(out, "<U+{:04X}>", u32::from(c));
        } else {
            out.push(c);
        }
    }
    out
}

/// What was asked, as a message names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Act(Act),
    /// Only the plan an agent named is known, made safe to show.
    Plan(String),
}

/// Why a request ended without being applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    Expired,
    /// The agent was disconnected.
    Withdrawn,
    Rejected,
    /// It ended so while Windows Hello was asking: its window may still be open.
    HelloOpen(Box<Why>),
    /// The plan as a whole was refused; no card opened.
    Refused(PlanRefusal),
    /// Another request was already waiting.
    Busy,
    /// The plan was not found or could not be read.
    NotFound,
    /// Approved, and the engine refused the plan.
    Failed(PlanRefusal),
    /// The thread for the request could not be started, with the system's reason.
    NotStarted(String),
}

impl Why {
    /// Why a request ended, told whether a Windows Hello window was then still open.
    pub(super) fn with_hello_window(self, open: bool) -> Why {
        if open {
            Why::HelloOpen(Box::new(self))
        } else {
            self
        }
    }

    /// The request never reached the person as a card.
    fn refused(&self) -> bool {
        matches!(self, Why::Refused(_) | Why::Busy | Why::NotFound)
    }

    fn text(&self, lang: Lang) -> String {
        match self {
            Why::Expired => lang.t(Msg::NoticeExpired).into(),
            Why::Withdrawn => lang.t(Msg::NoticeWithdrawn).into(),
            Why::Rejected => lang.t(Msg::NoticeRejected).into(),
            Why::HelloOpen(why) => format!("{} {}", why.text(lang), lang.t(Msg::NoticeHelloStillOpen)),
            Why::Refused(r) => lang.fmt(Msg::NoticeRefused, &[("why", &r.text(lang))]),
            Why::Busy => lang.t(Msg::NoticeBusy).into(),
            Why::NotFound => lang.t(Msg::NoticeNotFound).into(),
            Why::Failed(r) => lang.fmt(Msg::NoticeFailed, &[("why", &r.text(lang))]),
            Why::NotStarted(detail) => lang.fmt(Msg::AppNotStarted, &[("detail", detail)]),
        }
    }
}

/// A message about a request that ended. It stays until the person dismisses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub id: u64,
    pub who: Who,
    pub asked: Asked,
    pub why: Why,
}

impl Message {
    pub fn text(&self, lang: Lang) -> String {
        let who = self.who.subject(lang);
        // The name goes in last: nothing is filled into it.
        let asked = match &self.asked {
            Asked::Act(act) => lang.fmt(Msg::NoticeAsked, &[("act", &act.text(lang)), ("who", &who)]),
            Asked::Plan(hash) => lang.fmt(Msg::NoticeAskedPlan, &[("hash", hash), ("who", &who)]),
        };
        format!("{asked} {}", self.why.text(lang))
    }
}

#[derive(Default)]
pub struct State {
    /// Oldest first.
    messages: Vec<Message>,
    /// The screens that would have been shown, one entry each, the latest last.
    changed: Vec<(View, Who)>,
    last_id: u64,
}

impl State {
    /// Oldest first.
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn changed(&self) -> &[(View, Who)] {
        &self.changed
    }

    pub fn push(&mut self, who: Who, asked: Asked, why: Why) {
        let same = |m: &Message| m.who == who && m.asked == asked && m.why == why;
        if let Some(at) = self.messages.iter().position(same) {
            // Kept once, as the newest.
            let m = self.messages.remove(at);
            self.messages.push(m);
            return;
        }
        if self.messages.len() >= MOST {
            match self.messages.iter().position(|m| m.why.refused()) {
                Some(at) => {
                    self.messages.remove(at);
                }
                None if why.refused() => return,
                None => {
                    self.messages.remove(0);
                }
            }
        }
        self.last_id += 1;
        self.messages.push(Message { id: self.last_id, who, asked, why });
    }

    pub(crate) fn dismiss(&mut self, id: u64) {
        self.messages.retain(|m| m.id != id);
    }

    pub(crate) fn dismiss_changed(&mut self) {
        self.changed.clear();
    }
}

/// An agent's hash: its ASCII letters and digits only, no longer than the short hash.
pub(crate) fn shown_hash(hash: &str) -> String {
    hash.chars().filter(char::is_ascii_alphanumeric).take(16).collect()
}

impl Shared {
    /// The person is deciding: only they change the screen.
    pub(crate) fn held(&self) -> bool {
        let quarantine = &self.quarantine;
        self.approval.approval.is_some() || quarantine.confirm.is_some() || quarantine.preparing() || quarantine.busy
    }

    fn show_view(&mut self, view: View) {
        self.view = view;
        if view != View::Quarantine {
            self.quarantine.leave();
        }
    }

    /// A worker or an agent wants `view` shown. While the person decides it is not, and they are
    /// told instead.
    pub fn follow(&mut self, view: View, who: Who) {
        if self.held() {
            self.notice.changed.retain(|(v, _)| *v != view);
            self.notice.changed.push((view, who));
        } else {
            self.show_view(view);
        }
    }

    /// The person opens a screen: it has nothing left to tell them.
    pub(super) fn open_screen(&mut self, view: View) {
        if view == View::Plan && self.view != View::Plan && self.approval.approval.is_some() {
            self.back = Some(self.view);
        }
        if view != self.view {
            self.entered += 1;
        }
        self.show_view(view);
        self.notice.changed.retain(|(v, _)| *v != view);
    }
}

impl AppCore {
    pub(super) fn who_is_the_agent(&self) -> Who {
        Who::Agent(self.control.state().client.unwrap_or_default())
    }

    pub(super) fn leave_message(&self, who: Who, asked: Asked, why: Why) {
        self.shared.lock().unwrap().notice.push(who, asked, why);
        self.ctx.request_repaint();
    }

    pub(crate) fn dismiss_message(&self, id: u64) {
        self.shared.lock().unwrap().notice.dismiss(id);
        self.ctx.request_repaint();
    }

    pub(crate) fn dismiss_changed(&self) {
        self.shared.lock().unwrap().notice.dismiss_changed();
        self.ctx.request_repaint();
    }
}
