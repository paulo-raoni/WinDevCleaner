//! What the person is told and keeps being told: a request that ended without being applied,
//! and the screens that changed while they were deciding.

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

/// Why a request ended without being applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    Expired,
    /// The agent was disconnected.
    Withdrawn,
    Rejected,
    /// The plan as a whole was refused; no card opened.
    Refused(PlanRefusal),
    /// Another request was already waiting.
    Busy,
    /// The plan was not found or could not be read.
    NotFound,
    /// Approved, and the engine refused the plan.
    Failed(PlanRefusal),
}

impl Why {
    /// The request never reached the person as a card.
    fn refused(&self) -> bool {
        matches!(self, Why::Refused(_) | Why::Busy | Why::NotFound)
    }

    fn text(&self, lang: Lang) -> String {
        match self {
            Why::Expired => lang.t(Msg::NoticeExpired).into(),
            Why::Withdrawn => lang.t(Msg::NoticeWithdrawn).into(),
            Why::Rejected => lang.t(Msg::NoticeRejected).into(),
            Why::Refused(r) => lang.fmt(Msg::NoticeRefused, &[("why", &r.text(lang))]),
            Why::Busy => lang.t(Msg::NoticeBusy).into(),
            Why::NotFound => lang.t(Msg::NoticeNotFound).into(),
            Why::Failed(r) => lang.fmt(Msg::NoticeFailed, &[("why", &r.text(lang))]),
        }
    }
}

/// A message about a request that ended. It stays until the person dismisses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub id: u64,
    pub who: Who,
    pub act: Option<Act>,
    /// The plan an agent named, made safe to show.
    pub hash: Option<String>,
    pub why: Why,
}

impl Message {
    pub fn text(&self, lang: Lang) -> String {
        let who = match &self.who {
            Who::You => lang.t(Msg::NoticeYou),
            Who::Agent(name) => name,
        };
        let asked = match (&self.act, &self.hash) {
            (Some(act), _) => lang.fmt(Msg::NoticeAsked, &[("who", who), ("act", &act.text(lang))]),
            (None, Some(hash)) => lang.fmt(Msg::NoticeAskedPlan, &[("who", who), ("hash", hash)]),
            (None, None) => String::new(),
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

    pub fn push(&mut self, who: Who, act: Option<Act>, hash: Option<String>, why: Why) {
        let same = |m: &Message| m.who == who && m.act == act && m.hash == hash && m.why == why;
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
        self.messages.push(Message { id: self.last_id, who, act, hash, why });
    }

    pub(crate) fn dismiss(&mut self, id: u64) {
        self.messages.retain(|m| m.id != id);
    }

    pub(crate) fn dismiss_changed(&mut self) {
        self.changed.clear();
    }
}

/// An agent's hash, without control characters and no longer than the short hash.
pub(crate) fn shown_hash(hash: &str) -> String {
    hash.chars().filter(|c| !c.is_control()).take(16).collect()
}

impl Shared {
    /// The person is deciding: only they change the screen.
    pub(crate) fn held(&self) -> bool {
        self.approval.approval.is_some() || self.quarantine.confirm.is_some() || self.quarantine.busy
    }

    fn show_view(&mut self, view: View) {
        self.view = view;
        if view != View::Quarantine {
            self.quarantine.leave();
        }
    }

    /// A worker or an agent wants `view` shown. While the person decides it is not, and they are
    /// told instead.
    pub(crate) fn follow(&mut self, view: View, who: Who) {
        if self.held() {
            self.notice.changed.retain(|(v, _)| *v != view);
            self.notice.changed.push((view, who));
        } else {
            self.show_view(view);
        }
    }

    /// The person opens a screen: it has nothing left to tell them.
    pub(super) fn open_screen(&mut self, view: View) {
        self.show_view(view);
        self.notice.changed.retain(|(v, _)| *v != view);
    }
}

impl AppCore {
    pub(super) fn who_is_the_agent(&self) -> Who {
        Who::Agent(self.control.state().client.unwrap_or_default())
    }

    pub(super) fn leave_message(&self, who: Who, act: Option<Act>, hash: Option<&str>, why: Why) {
        self.shared.lock().unwrap().notice.push(who, act, hash.map(shown_hash), why);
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
