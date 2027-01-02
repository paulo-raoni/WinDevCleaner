//! The approval request, the person's answer to it, and the apply that follows.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::Value;

use wdc_core::apply::ApplyReport;
use wdc_core::i18n::Lang;
use wdc_core::plan::{Plan, PlanRefusal};
use wdc_core::presence::{PresenceError, Proof};
use wdc_core::quarantine::{self, PurgeRefusal};
use wdc_core::rules::RuleSet;
use wdc_core::tools;

use super::act::{built_in, sum, Act};
use super::group;
use super::notice::{shown_hash, Asked, Who, Why};
use super::seen::Seen;
use super::snapshot::Snapshot;
use super::{now_secs, AppCore, Shared, View};

/// The person's answer on the approval card.
pub enum Decision {
    Approve(Proof),
    Reject,
}

/// An accepted answer, with whether every item's reason had been on screen when it was given.
pub(super) struct Answer {
    decision: Decision,
    explained: bool,
}

/// How a request stopped waiting.
pub(super) enum Ended {
    Answered(Answer),
    Expired,
    /// The agent that asked was disconnected.
    Withdrawn,
}

/// What became of an approved request.
enum Applied {
    Done(Arc<ApplyReport>),
    Withdrawn,
    Refused(PlanRefusal),
}

/// A plan waiting for the person's approval (plan, sections 4.6 and 7).
#[derive(Clone)]
pub struct Approval {
    /// Unique for the life of the process; an answer names the request it is for.
    pub id: u64,
    pub plan: Arc<Plan>,
    pub purge_now: bool,
    /// What approving does, made from `plan` and `purge_now`: [`Approval::ask`] changes the three
    /// together.
    pub act: Act,
    /// The agent that asked, or None when the person started it.
    pub agent: Option<String>,
    /// Windows Hello is set up: the card approves with it, else with the click itself. It turns
    /// true when Windows Hello is found set up at the click on Approve.
    pub hello: bool,
    /// An Approve is being answered: by Windows Hello, or by the check for it.
    pub busy: bool,
    pub error: Option<PresenceError>,
    /// Why the thread that answers an Approve could not be started.
    pub not_started: Option<String>,
    /// Whole seconds left to answer, rounded up.
    pub left_secs: u64,
    /// Which rows of the list have been on screen.
    pub seen: Seen,
    /// What the card shows besides the plan, as it was when the request opened.
    pub snapshot: Arc<Snapshot>,
    /// Draw the half second in which Approve does not count, where no request is behind the
    /// card (the image tool).
    pub half_second: bool,
}

/// What one frame of the card is drawn from: shared data and counts, never a copy of which rows
/// were seen.
#[derive(Clone)]
pub(crate) struct Card {
    pub id: u64,
    pub plan: Arc<Plan>,
    pub purge_now: bool,
    pub act: Act,
    pub agent: Option<String>,
    pub hello: bool,
    pub busy: bool,
    pub error: Option<PresenceError>,
    pub not_started: Option<String>,
    pub left_secs: u64,
    pub unseen: usize,
    pub total: usize,
    pub snapshot: Arc<Snapshot>,
}

/// How many rows an item of this rule has: 0 its name, line and size; 1 its path, with the line
/// that says why it is not acted on or that no rule has it; and for a rule this version has, 2 why it is there and 3 what
/// removing it costs, with the rule's title and class.
pub(crate) fn rows_of(rule_id: &str) -> usize {
    if built_in().rules.iter().any(|r| r.id == rule_id) {
        4
    } else {
        2
    }
}

/// What counts as seen of a row of `items` items of this rule, from its first part on: the one
/// place that says it, which the list draws by. A row counts by its head, whose sentence says
/// what it is. In a request that deletes right away, a row that stands open counts whole (an item
/// of no known rule), and old temporary items, of which only the names say what goes, count their
/// head and their folders, which then stand open.
#[allow(unused_variables)]
pub(crate) fn counted_parts(rule_id: &str, items: usize, purge_now: bool) -> usize {
    let mut parts = 1;
    // Two parts is an item of no known rule.
    if purge_now && rows_of(rule_id) == 2 {
        parts = 2;
    }
    // GUARD-BEGIN(approval-temp-names)
    if purge_now && rule_id == "temp-old" && items > 1 {
        parts = 2;
    }
    // GUARD-END(approval-temp-names)
    parts
}

/// Nothing of `plan` seen yet: one entry per row of its list.
fn unseen_of(plan: &Plan, purge_now: bool) -> Seen {
    let groups = group::of_plan(plan, purge_now);
    let rule = |g: &group::Group| plan.items[g.of[0]].rule_id.as_str();
    let parts: Vec<usize> = groups.iter().map(|g| rows_of(rule(g))).collect();
    let counted = groups.iter().map(|g| counted_parts(rule(g), g.of.len(), purge_now)).collect();
    Seen::new(parts).counting_each(counted)
}

impl Approval {
    pub fn new(id: u64, plan: Arc<Plan>, purge_now: bool, agent: Option<String>, hello: bool) -> Approval {
        let seen = unseen_of(&plan, purge_now);
        let snapshot = Arc::default();
        let act = Act::for_plan(&plan, purge_now);
        Approval { id, plan, purge_now, act, agent, hello, busy: false, error: None, not_started: None, left_secs: 300, seen, snapshot, half_second: false }
    }

    /// Changes what is asked, where a card is made up (the image tool and the tests): the act is
    /// made again with it.
    pub fn ask(&mut self, plan: Arc<Plan>, purge_now: bool) {
        self.seen = unseen_of(&plan, purge_now);
        self.act = Act::for_plan(&plan, purge_now);
        self.plan = plan;
        self.purge_now = purge_now;
    }

    pub(crate) fn card(&self) -> Card {
        Card {
            id: self.id,
            plan: self.plan.clone(),
            purge_now: self.purge_now,
            act: self.act.clone(),
            agent: self.agent.clone(),
            hello: self.hello,
            busy: self.busy,
            error: self.error.clone(),
            not_started: self.not_started.clone(),
            left_secs: self.left_secs,
            unseen: self.seen.unseen(),
            total: self.seen.len(),
            snapshot: self.snapshot.clone(),
        }
    }
}

/// The open request, as far as deciding it goes.
struct Open {
    id: u64,
    answer: mpsc::Sender<Answer>,
    deadline: Instant,
    /// When the request was first drawn.
    drawn: Option<Instant>,
    /// Whether every row of every item had been on screen at the latest click on Approve.
    explained: bool,
    /// Windows Hello was asked about this request and has not answered. Shared with the
    /// waiter, which reads it however the request ends.
    hello_open: Arc<AtomicBool>,
}

/// A request that has opened and waits for its answer.
pub(super) struct Waiting {
    pub(super) id: u64,
    /// The card's act, for the messages about the request once it is over.
    act: Act,
    answers: mpsc::Receiver<Answer>,
    deadline: Instant,
    hello_open: Arc<AtomicBool>,
}

/// An approved request whose act has not ended.
#[derive(Clone, Debug)]
pub struct Running {
    /// The request that approved it.
    pub id: u64,
    pub act: Act,
    /// When the answer was accepted.
    pub since: Instant,
    /// What the request's ring was drawn from: its plan, its choice and its own snapshot.
    pub plan: Arc<Plan>,
    pub purge_now: bool,
    pub snapshot: Arc<Snapshot>,
}

/// Ends the running act `id` however the request that approved it is left.
struct Over<'a>(&'a AppCore, u64);

impl Drop for Over<'_> {
    fn drop(&mut self) {
        if let Ok(mut s) = self.0.shared.lock() {
            s.approval.running.retain(|r| r.id != self.1);
        }
        self.0.ctx.request_repaint();
    }
}

#[derive(Default)]
pub struct State {
    pub approval: Option<Approval>,
    /// The approved acts that have not ended, in the order they were approved.
    pub running: Vec<Running>,
    /// Goes with `approval`, under the same lock.
    open: Option<Open>,
    pub last_apply: Option<Arc<ApplyReport>>,
    /// What became since of what `last_apply` moved. Shared with the screen, which draws it.
    pub since: Arc<Since>,
}

/// What the quarantine still holds of the latest result, as far as the app's latest list says.
/// An id the quarantine was never seen to hold counts as held.
#[derive(Clone, Debug, Default)]
pub struct Since {
    /// What the apply moved and the quarantine held right after it.
    pub held: HashSet<String>,
    /// Those of `held` that the latest list no longer has: restored or deleted since, which of
    /// the two is not known.
    pub gone: HashSet<String>,
    /// What the quarantine holds in that list, once one came after the apply's own.
    pub bytes: Option<u64>,
}

impl Since {
    /// Right after an apply that left `report`, with the quarantine's list as it was then.
    fn apply(report: &ApplyReport, listed: &[quarantine::Entry]) -> Since {
        let moved: HashSet<&str> = report.items.iter().filter_map(|i| i.moved.as_ref()).map(|e| e.id.as_str()).collect();
        let held = listed.iter().filter(|e| moved.contains(e.id.as_str())).map(|e| e.id.clone()).collect();
        Since { held, ..Since::default() }
    }
}

/// Whether the apply deleted something for good, or may have: a deletion that failed half-way.
fn deleted_some(report: &ApplyReport) -> bool {
    let mut items = report.purge.iter().flat_map(|p| &p.items);
    items.any(|i| i.purged || matches!(i.refused, Some(PurgeRefusal::DeleteFailed { .. })))
}

impl Shared {
    /// The app stored a list of the quarantine that it believes: notes what it holds, and what of
    /// the latest result it no longer holds. No disk is read: the list is the one just stored.
    pub(super) fn quarantine_listed(&mut self) {
        let Some(items) = self.quarantine.items.clone() else { return };
        // Also for a result with nothing of its own held: it says what the quarantine holds.
        if self.approval.last_apply.is_none() {
            return;
        }
        let listed: HashSet<&str> = items.iter().map(|e| e.id.as_str()).collect();
        let since = Arc::make_mut(&mut self.approval.since);
        since.gone = since.held.iter().filter(|id| !listed.contains(id.as_str())).cloned().collect();
        since.bytes = Some(sum(items.iter().map(|e| e.bytes_on_disk)));
        self.retire_result();
    }

    /// A result with nothing left of what it moved, and nothing deleted for good, says nothing
    /// true any more: it goes, and with it the draft that was carried out, which is not one still
    /// to do. Not while a request waits.
    fn retire_result(&mut self) {
        if self.approval.approval.is_some() {
            return;
        }
        let Some(report) = &self.approval.last_apply else { return };
        let mut moved = report.items.iter().filter_map(|i| i.moved.as_ref()).peekable();
        let all_gone = moved.peek().is_some() && moved.all(|e| self.approval.since.gone.contains(&e.id));
        if !all_gone || deleted_some(report) {
            return;
        }
        if matches!(&self.plan.draft, Some(Ok(draft)) if draft.plan.hash == report.plan_hash) {
            self.plan.draft = None;
        }
        self.approval.last_apply = None;
    }
}

/// How long after a request is first drawn an Approve counts.
pub(super) const SETTLE: Duration = Duration::from_millis(500);
/// How often a waiting request looks at the clock and at the agent.
const TICK: Duration = Duration::from_millis(250);

fn whole_secs(left: Duration) -> u64 {
    left.as_millis().div_ceil(1000) as u64
}

/// Whether an answer given at `now` is in time.
#[allow(unused_mut, unused_assignments, unused_variables)]
fn in_time(now: Instant, deadline: Instant) -> bool {
    let mut ok = true;
    // GUARD-BEGIN(approval-deadline)
    ok = now < deadline;
    // GUARD-END(approval-deadline)
    ok
}

/// Whether the waiter `waiter` writes the time it has left on the card of the request `card`.
#[allow(unused_mut, unused_assignments, unused_variables)]
fn writes_time(card: u64, waiter: u64) -> bool {
    let mut own = true;
    // GUARD-BEGIN(approval-own-time)
    own = card == waiter;
    // GUARD-END(approval-own-time)
    own
}

/// Whether the waiter `waiter`, ending, clears the open request `open`.
#[allow(unused_mut, unused_assignments, unused_variables)]
fn clears(open: u64, waiter: u64) -> bool {
    let mut own = true;
    // GUARD-BEGIN(approval-own-card)
    own = open == waiter;
    // GUARD-END(approval-own-card)
    own
}

impl AppCore {
    /// Opens the card, unless another request is open.
    pub(super) fn open_request(&self, plan: Arc<Plan>, purge_now: bool, agent: Option<String>) -> Option<Waiting> {
        let id = self.next_approval.fetch_add(1, Ordering::SeqCst);
        let hello = self.hello_available();
        let timeout = self.approval_timeout();
        let mut card = Approval::new(id, plan, purge_now, agent, hello);
        card.left_secs = whole_secs(timeout);
        let (draft, loaded) = {
            let s = self.shared.lock().unwrap();
            let draft = s.plan.draft.as_ref().and_then(|d| d.as_ref().ok()).cloned();
            (draft, s.space.loaded.clone())
        };
        let held = quarantine::list(&self.data_dir);
        card.snapshot = Arc::new(Snapshot::of(&card.plan, draft.as_deref(), loaded.as_ref(), &held));
        let who = Who::from(card.agent.as_deref());
        let act = card.act.clone();
        let (answer, answers) = mpsc::channel();
        let hello_open = Arc::new(AtomicBool::new(false));
        let deadline = self.clock() + timeout;
        {
            let mut s = self.shared.lock().unwrap();
            if s.approval.open.is_some() {
                return None;
            }
            // Where "Decide later" goes back to.
            s.back = (!s.held() && s.view != View::Plan).then_some(s.view);
            // Before the card is there: opening it is not stopped by the request itself.
            s.follow(View::Plan, who);
            s.approval.approval = Some(card);
            s.approval.open = Some(Open { id, answer, deadline, drawn: None, explained: false, hello_open: hello_open.clone() });
        }
        self.ask_attention();
        self.ctx.request_repaint();
        Some(Waiting { id, act, answers, deadline, hello_open })
    }

    /// Waits for the person, the time-out, or the agent leaving.
    pub(super) fn wait_request(&self, w: Waiting, cancel: Option<&AtomicBool>) -> Ended {
        let cancelled = || cancel.is_some_and(|c| c.load(Ordering::SeqCst));
        let mut accepted = None;
        loop {
            let now = self.clock();
            if cancelled() || now >= w.deadline {
                break;
            }
            let left = w.deadline - now;
            let mut changed = false;
            if let Some(a) = self.shared.lock().unwrap().approval.approval.as_mut().filter(|a| writes_time(a.id, w.id)) {
                changed = a.left_secs != whole_secs(left);
                a.left_secs = whole_secs(left);
            }
            if changed {
                // One frame: an immediate repaint request would draw two.
                self.ctx.request_repaint_after(Duration::from_millis(1));
            }
            match w.answers.recv_timeout(left.min(TICK)) {
                Ok(a) => {
                    accepted = Some(a);
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        let closed = {
            let mut s = self.shared.lock().unwrap();
            let still_open = s.approval.open.as_ref().is_some_and(|o| clears(o.id, w.id));
            if still_open {
                s.approval.open = None;
                s.approval.approval = None;
                // What waited for the request to close.
                s.retire_result();
            }
            still_open
        };
        if closed {
            self.ask_attention();
            self.ctx.request_repaint();
        }
        // An answer may have been accepted while this thread stopped waiting.
        match accepted.or_else(|| w.answers.try_recv().ok()) {
            Some(a) if matches!(a.decision, Decision::Approve(_)) && cancelled() => Ended::Withdrawn,
            Some(a) => Ended::Answered(a),
            None if cancelled() => Ended::Withdrawn,
            None => Ended::Expired,
        }
    }

    /// Asks for the person's eyes in the taskbar while a request is open, and stops asking when
    /// none is. A minimised window draws nothing, but it still runs this.
    fn ask_attention(&self) {
        // Deciding and sending go together: a request that ends while another opens cannot
        // leave the taskbar in the older state.
        let _latest = self.attention.lock().unwrap();
        let open = self.shared.lock().unwrap().approval.open.is_some();
        let kind = if open { egui::UserAttentionType::Critical } else { egui::UserAttentionType::Reset };
        self.ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(kind));
        self.ctx.request_repaint_after(Duration::from_millis(1));
    }

    /// The open approval request with this id, or none when that request is no longer open.
    #[allow(unused_mut, unused_assignments, unused_variables)]
    fn open_approval(s: &mut Shared, id: u64) -> Option<&mut Approval> {
        let mut ok = true;
        // GUARD-BEGIN(approval-request)
        ok = s.approval.approval.as_ref().is_some_and(|a| a.id == id);
        // GUARD-END(approval-request)
        if ok {
            s.approval.approval.as_mut()
        } else {
            None
        }
    }

    /// The approved act that has not ended, the latest approved, and for how many seconds it
    /// has been running.
    pub(crate) fn running(&self) -> Option<(Running, u64)> {
        let now = self.clock();
        let s = self.shared.lock().unwrap();
        s.approval.running.last().map(|r| (r.clone(), now.saturating_duration_since(r.since).as_secs()))
    }

    /// The interface drew the request `id` for the person.
    pub(crate) fn request_drawn(&self, id: u64) {
        let now = self.clock();
        if let Some(o) = self.shared.lock().unwrap().approval.open.as_mut().filter(|o| o.id == id) {
            o.drawn.get_or_insert(now);
        }
    }

    /// How long until a click on Approve counts for the request `id`; none once it does.
    pub(crate) fn click_wait(&self, id: u64) -> Option<Duration> {
        let now = self.clock();
        let s = self.shared.lock().unwrap();
        match s.approval.open.as_ref().filter(|o| o.id == id) {
            Some(open) => match open.drawn {
                Some(drawn) => SETTLE.checked_sub(now.saturating_duration_since(drawn)).filter(|w| !w.is_zero()),
                None => Some(SETTLE),
            },
            None => s.approval.approval.as_ref().filter(|a| a.id == id && a.half_second).map(|_| SETTLE),
        }
    }

    /// The person leaves the open request for later: it keeps waiting, and they are back where
    /// they were before it.
    pub(crate) fn decide_later(self: &Arc<Self>) {
        let back = self.shared.lock().unwrap().back.take().unwrap_or(View::Space);
        if back == View::Quarantine {
            self.refresh_quarantine();
        }
        self.set_view(back);
    }

    /// The interface drew these rows (item, row, rectangle) of the request `id` in `lang`, of
    /// which `visible` was on screen. True when the count of unseen items changed.
    pub(crate) fn rows_shown(&self, id: u64, lang: Lang, rows: &[(usize, usize, egui::Rect)], visible: egui::Rect) -> bool {
        let mut s = self.shared.lock().unwrap();
        let Some(a) = Self::open_approval(&mut s, id) else { return false };
        let before = a.seen.unseen();
        a.seen.drawn_in(lang);
        for &(item, row, rect) in rows {
            a.seen.report(item, row, rect, visible);
        }
        a.seen.unseen() != before
    }

    /// The card's Approve button. Where the card says that the click approves, Windows Hello is
    /// looked for again first, and asked if it is there by now.
    #[allow(unused_mut, unused_assignments)]
    pub(crate) fn approve(self: &Arc<Self>, id: u64) {
        let now = self.clock();
        let lang = self.lang();
        let (click_said, act) = {
            let mut s = self.shared.lock().unwrap();
            let Some(a) = Self::open_approval(&mut s, id) else { return };
            let (busy, hello, purge_now, seen_all) = (a.busy, a.hello, a.purge_now, a.seen.unseen() == 0);
            // The engine has one flag for the whole plan. Deleting, the short sentence of each row
            // is the explanation, and no click approves before each was seen; moving, one reason
            // not on screen holds all.
            let every_reason = if purge_now { seen_all } else { a.seen.all() };
            let act = a.act.clone();
            let Some(open) = s.approval.open.as_mut() else { return };
            let settled = open.drawn.is_some_and(|d| now.saturating_duration_since(d) >= SETTLE);
            let mut may_delete = true;
            // GUARD-BEGIN(approval-delete-seen)
            may_delete = !purge_now || seen_all;
            // GUARD-END(approval-delete-seen)
            if busy || !settled || !may_delete || !in_time(now, open.deadline) {
                return;
            }
            open.explained = every_reason;
            if let Some(a) = s.approval.approval.as_mut() {
                a.error = None;
                a.not_started = None;
                a.busy = true;
            }
            (!hello, act)
        };
        self.ctx.request_repaint();
        let message = act.text(lang);
        let hwnd = self.foreground_window();
        let me = self.clone();
        // On its own thread: asking the system is not for the thread that draws.
        let started = self.spawn("hello", move || {
            let answer = me.prove(hwnd, &message, click_said, |asking| !asking || me.hello_asks(id));
            me.hello_answered(id, answer);
        });
        if let Err(e) = started {
            if let Some(a) = Self::open_approval(&mut self.shared.lock().unwrap(), id) {
                a.busy = false;
                a.not_started = Some(e.to_string());
            }
            self.ctx.request_repaint();
        }
    }

    /// Windows Hello is about to ask about the request `id`: its card says so. False when that
    /// request is no longer open, and then it is not to ask.
    fn hello_asks(&self, id: u64) -> bool {
        let open = {
            let mut s = self.shared.lock().unwrap();
            let open = Self::open_approval(&mut s, id).map(|a| a.hello = true).is_some();
            if let Some(o) = s.approval.open.as_ref().filter(|_| open) {
                o.hello_open.store(true, Ordering::SeqCst);
            }
            open
        };
        self.ctx.request_repaint();
        open
    }

    /// The proof, or why there is none, for the request `id`.
    fn hello_answered(&self, id: u64, answer: Result<Proof, PresenceError>) {
        // No window is left open on a request that is still waiting. One that ended before
        // this answer keeps what it was told.
        if let Some(o) = self.shared.lock().unwrap().approval.open.as_ref().filter(|o| o.id == id) {
            o.hello_open.store(false, Ordering::SeqCst);
        }
        match answer {
            Ok(p) => self.accept(id, Decision::Approve(p)),
            Err(e) => {
                let mut s = self.shared.lock().unwrap();
                if let Some(a) = Self::open_approval(&mut s, id) {
                    a.busy = false;
                    a.error = Some(e);
                }
                drop(s);
                self.ctx.request_repaint();
            }
        }
    }

    pub(crate) fn reject(&self, id: u64) {
        self.accept(id, Decision::Reject);
    }

    /// Takes an answer to the request `id`, only while that request is the open one and in
    /// time. Card and request go away with it, so nothing else can answer.
    #[allow(unused_mut, unused_assignments, unused_variables)]
    fn accept(&self, id: u64, decision: Decision) {
        let now = self.clock();
        {
            let mut s = self.shared.lock().unwrap();
            let Some(open) = s.approval.open.as_ref() else { return };
            let mut ok = true;
            // GUARD-BEGIN(approval-answer)
            ok = open.id == id;
            // GUARD-END(approval-answer)
            if !ok || !in_time(now, open.deadline) {
                return;
            }
            let Some(open) = s.approval.open.take() else { return };
            let card = s.approval.approval.take();
            if let (Decision::Approve(_), Some(card)) = (&decision, card) {
                let Approval { plan, purge_now, act, snapshot, .. } = card;
                s.approval.running.push(Running { id: open.id, act, since: now, plan, purge_now, snapshot });
                // What an earlier approval did is not to be read as what this one does.
                s.approval.last_apply = None;
            }
            // What waited for the request to close.
            s.retire_result();
            let _ = open.answer.send(Answer { decision, explained: open.explained });
        }
        self.ask_attention();
        self.ctx.request_repaint();
    }

    #[allow(unused_mut, unused_assignments, unused_variables)]
    fn run_apply(&self, id: u64, plan: &Plan, purge_now: bool, explained: bool, proof: &Proof, cancel: Option<&AtomicBool>) -> Applied {
        let _background = wdc_core::background::ThreadBackground::enter();
        let mut shown = true;
        // GUARD-BEGIN(approval-explained)
        shown = explained;
        // GUARD-END(approval-explained)
        let opts = wdc_core::apply::ApplyOptions { purge_now, explained: shown };
        let rules = RuleSet::built_in();
        #[cfg(test)]
        self.fake.waiting_for_change.store(true, Ordering::SeqCst);
        // Held until the screen has the new list, so that an older one never replaces it.
        let _one_change = self.change_lock();
        // The agent may have left while this waited for another change to finish.
        // GUARD-BEGIN(approval-cancel)
        if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
            return Applied::Withdrawn;
        }
        // GUARD-END(approval-cancel)
        let now = now_secs();
        let r = self.with_context(|ctx| wdc_core::apply::apply(plan, &rules, ctx, &self.data_dir, &opts, proof, now));
        let r = match r {
            Ok(report) => Applied::Done(Arc::new(report)),
            Err(refused) => Applied::Refused(refused.0),
        };
        #[cfg(test)]
        self.after_read();
        let held = Arc::new(quarantine::list(&self.data_dir));
        {
            let mut s = self.shared.lock().unwrap();
            // With the result on the screen, the act is over.
            s.approval.running.retain(|running| running.id != id);
            if let Applied::Done(rep) = &r {
                s.approval.last_apply = Some(rep.clone());
                s.approval.since = Arc::new(Since::apply(rep, &held));
                s.space.moved(rep);
            }
            s.quarantine.changed(held);
        }
        self.ctx.request_repaint();
        r
    }

    /// The person's "Move to quarantine" on the drafted plan: the same card, then apply.
    pub(crate) fn start_human_apply(self: &Arc<Self>, purge_now: bool) {
        let plan = match self.shared.lock().unwrap().plan.draft.as_ref() {
            Some(Ok(d)) => Arc::new(d.plan.clone()),
            _ => return,
        };
        let me = self.clone();
        let act = Act::for_plan(&plan, purge_now);
        if let Err(e) = self.spawn("apply", move || me.human_apply(plan, purge_now)) {
            self.leave_message(Who::You, Asked::Act(act), Why::NotStarted(e.to_string()));
        }
    }

    fn human_apply(&self, plan: Arc<Plan>, purge_now: bool) {
        let note = |act: Act, why| self.leave_message(Who::You, Asked::Act(act), why);
        let Some(w) = self.open_request(plan.clone(), purge_now, None) else {
            note(Act::for_plan(&plan, purge_now), Why::Busy);
            return;
        };
        let (id, act, hello_open) = (w.id, w.act.clone(), w.hello_open.clone());
        let _over = Over(self, id);
        let ended = self.wait_request(w, None);
        // However it ended, a Windows Hello window still open is spoken of.
        let note = |why: Why| note(act.clone(), why.with_hello_window(hello_open.load(Ordering::SeqCst)));
        match ended {
            Ended::Answered(Answer { decision: Decision::Approve(proof), explained, .. }) => {
                if let Applied::Refused(r) = self.run_apply(id, &plan, purge_now, explained, &proof, None) {
                    note(Why::Failed(r));
                }
            }
            Ended::Answered(Answer { decision: Decision::Reject, .. }) => note(Why::Rejected),
            Ended::Expired => note(Why::Expired),
            Ended::Withdrawn => note(Why::Withdrawn),
        }
    }

    /// The agent's `request_apply` call.
    pub(super) fn agent_request_apply(&self, args: &Value, cancel: &AtomicBool) -> Result<Value, String> {
        let (hash, purge_now) = tools::parse_request_apply_args(args)?;
        let client = self.control.state().client.unwrap_or_default();
        let who = Who::Agent(client.clone());
        let plan = match Plan::find_in(&self.data_dir, &hash) {
            Ok(p) => p,
            Err(e) => {
                self.leave_message(who, Asked::Plan(shown_hash(&hash)), Why::NotFound);
                return Err(e);
            }
        };
        let note = |act: Act, why| self.leave_message(who.clone(), Asked::Act(act), why);
        if let Some(r) = plan.refusal(now_secs()) {
            let result = serde_json::json!({ "status": "refused", "reason": &r, "changed": false });
            note(Act::for_plan(&plan, purge_now), Why::Refused(r));
            return Ok(result);
        }
        let plan = Arc::new(plan);
        let timed_out = || Ok(serde_json::json!({ "status": "timed-out", "changed": false }));
        let Some(w) = self.open_request(plan.clone(), purge_now, Some(client)) else {
            note(Act::for_plan(&plan, purge_now), Why::Busy);
            return Err("another approval is already waiting for the person".into());
        };
        // The agent waits here while the person decides on the card.
        let (id, act, hello_open) = (w.id, w.act.clone(), w.hello_open.clone());
        let _over = Over(self, id);
        let ended = self.wait_request(w, Some(cancel));
        let note = |why: Why| note(act.clone(), why.with_hello_window(hello_open.load(Ordering::SeqCst)));
        match ended {
            Ended::Answered(Answer { decision: Decision::Approve(proof), explained, .. }) => {
                match self.run_apply(id, &plan, purge_now, explained, &proof, Some(cancel)) {
                    Applied::Done(report) => Ok(serde_json::json!({
                        "status": "approved",
                        "changed": report.moved > 0,
                        "moved": report.moved,
                        "moved_bytes": report.moved_bytes,
                        "skipped": report.skipped,
                        "skipped_bytes": report.skipped_bytes,
                        "purged_bytes": report.purged_bytes,
                        "report": report.as_ref(),
                    })),
                    Applied::Withdrawn => {
                        note(Why::Withdrawn);
                        timed_out()
                    }
                    Applied::Refused(r) => {
                        let error = r.text(self.lang());
                        note(Why::Failed(r));
                        Err(error)
                    }
                }
            }
            Ended::Answered(Answer { decision: Decision::Reject, .. }) => {
                note(Why::Rejected);
                Ok(serde_json::json!({ "status": "rejected", "changed": false }))
            }
            Ended::Expired => {
                note(Why::Expired);
                timed_out()
            }
            Ended::Withdrawn => {
                note(Why::Withdrawn);
                timed_out()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::thread::JoinHandle;

    use eframe::egui;
    use wdc_core::presence::Method;
    use wdc_testkit::{fresh_dir, guard_assert, remove_tree};

    use super::*;

    /// How long a test waits for another thread before it gives up.
    const WAIT: Duration = Duration::from_secs(60);

    /// A request waiting on its own thread, as `ask_approval` leaves it.
    struct Request {
        id: u64,
        cancel: Arc<AtomicBool>,
        thread: JoinHandle<Result<Option<Decision>, String>>,
    }

    impl Request {
        fn open(core: &Arc<AppCore>) -> Request {
            let cancel = Arc::new(AtomicBool::new(false));
            let (me, stop) = (core.clone(), cancel.clone());
            let thread = std::thread::spawn(move || {
                let w = me.open_request(Arc::new(Plan::new(Vec::new(), 0)), false, None).ok_or("another request is open")?;
                Ok(match me.wait_request(w, Some(&stop)) {
                    Ended::Answered(a) => Some(a.decision),
                    Ended::Expired | Ended::Withdrawn => None,
                })
            });
            let deadline = Instant::now() + WAIT;
            loop {
                if let Some(id) = core.shared.lock().unwrap().approval.approval.as_ref().map(|a| a.id) {
                    return Request { id, cancel, thread };
                }
                if Instant::now() >= deadline || thread.is_finished() {
                    cancel.store(true, Ordering::SeqCst);
                    let _ = thread.join();
                    panic!("the approval request never opened");
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        /// Ends the request as an agent leaving does, and returns what it had received.
        fn end(self) -> Option<Decision> {
            self.cancel.store(true, Ordering::SeqCst);
            self.thread.join().expect("request thread").expect("request")
        }

        /// Returns what the request received. An accepted answer takes the card away before
        /// the call that gave it returns: then the thread ends by itself, however long it takes.
        /// A request whose card is still there got none, and is ended.
        fn received(self, core: &AppCore) -> Option<Decision> {
            let open = core.shared.lock().unwrap().approval.approval.as_ref().is_some_and(|a| a.id == self.id);
            if open {
                self.end()
            } else {
                self.thread.join().expect("request thread").expect("request")
            }
        }
    }

    fn app(name: &str) -> (Arc<AppCore>, PathBuf) {
        let dir = fresh_dir(name);
        (Arc::new(AppCore::new(egui::Context::default(), dir.clone(), Lang::En)), dir)
    }

    fn proof() -> Proof {
        Proof::new(Method::WindowsHello)
    }

    #[test]
    fn a_deletion_needs_the_head_of_each_row_and_an_unknown_item_whole() {
        let item = |rule: &str| wdc_core::plan::PlanItem {
            path: format!("demo-{rule}"),
            file_id: "1".into(),
            is_dir: true,
            large_files: vec![],
            rule_id: rule.into(),
            rule_title: String::new(),
            class: wdc_core::rules::Class::RegenerableCache,
            bytes_on_disk: 1,
            expected_freed_bytes: 1,
            files: 1,
            measured_at: 0,
        };
        // Two rows of one item each and one of two, and an unknown item with its two parts.
        let rules = ["pip-cache", "uv-cache", "pip-cache", "demo-unknown-rule"];
        let plan = Arc::new(Plan::new(rules.into_iter().map(item).collect(), 0));
        let at = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1.0, 1.0));
        let needed = [(0, 0), (1, 0), (2, 0), (2, 1)];
        for missing in needed {
            let mut seen = Approval::new(1, plan.clone(), true, None, false).seen;
            assert_eq!(seen.len(), 3, "the two pip items are one row");
            needed.into_iter().filter(|&part| part != missing).for_each(|(row, part)| seen.report(row, part, at, at));
            assert_eq!(seen.unseen(), 1, "{missing:?}");
            seen.report(missing.0, missing.1, at, at);
            // The folders, the reason and the cost of a known row were never shown.
            assert_eq!(seen.unseen(), 0, "{missing:?}");
            assert!(!seen.all());
        }
        // A move counts the heads alone, the unknown item's too.
        let mut seen = Approval::new(1, plan, false, None, false).seen;
        (0..3).for_each(|row| seen.report(row, 0, at, at));
        assert_eq!(seen.unseen(), 0);
        assert!(!seen.all());
    }

    #[test]
    fn a_known_row_counts_by_its_head_and_every_part_of_it_is_needed_to_explain_a_move() {
        let item = wdc_core::plan::PlanItem {
            path: "demo".into(),
            file_id: "1".into(),
            is_dir: true,
            large_files: vec![],
            rule_id: "pip-cache".into(),
            rule_title: String::new(),
            class: wdc_core::rules::Class::RegenerableCache,
            bytes_on_disk: 1,
            expected_freed_bytes: 1,
            files: 1,
            measured_at: 0,
        };
        let plan = Arc::new(Plan::new(vec![item], 0));
        let at = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1.0, 1.0));
        assert_eq!(rows_of("pip-cache"), 4);
        for missing in 0..4 {
            for purge_now in [false, true] {
                let mut seen = Approval::new(1, plan.clone(), purge_now, None, false).seen;
                (0..4).filter(|&row| row != missing).for_each(|row| seen.report(0, row, at, at));
                assert_eq!(seen.unseen(), usize::from(missing == 0), "{missing} {purge_now}");
                assert!(!seen.all(), "{missing} {purge_now}");
            }
        }
    }

    #[test]
    fn only_two_or_more_temporary_items_in_a_deletion_wait_for_their_names() {
        let item = wdc_core::plan::PlanItem {
            path: "demo".into(),
            file_id: "1".into(),
            is_dir: true,
            large_files: vec![],
            rule_id: "temp-old".into(),
            rule_title: String::new(),
            class: wdc_core::rules::Class::RegenerableCache,
            bytes_on_disk: 1,
            expected_freed_bytes: 1,
            files: 1,
            measured_at: 0,
        };
        let at = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1.0, 1.0));
        for (items, purge_now, unseen) in [(1, true, 0), (2, true, 1), (12, true, 1), (2, false, 0)] {
            let plan = Arc::new(Plan::new(vec![item.clone(); items], 0));
            let mut seen = Approval::new(1, plan, purge_now, None, false).seen;
            seen.report(0, 0, at, at);
            assert_eq!(seen.unseen(), unseen, "{items} {purge_now}");
            seen.report(0, 1, at, at);
            assert_eq!(seen.unseen(), 0, "{items} {purge_now}");
        }
    }

    #[test]
    fn a_change_of_language_on_a_request_starts_a_row_shown_in_part_again() {
        let (core, dir) = app("approval-language");
        let item = wdc_core::plan::PlanItem {
            path: "demo".into(),
            file_id: "1".into(),
            is_dir: true,
            large_files: vec![],
            rule_id: "pip-cache".into(),
            rule_title: String::new(),
            class: wdc_core::rules::Class::RegenerableCache,
            bytes_on_disk: 1,
            expected_freed_bytes: 1,
            files: 1,
            measured_at: 0,
        };
        let w = core.open_request(Arc::new(Plan::new(vec![item], 0)), false, None).expect("opens");
        let rect = |y: f32| egui::Rect::from_min_size(egui::pos2(0.0, y), egui::vec2(100.0, 40.0));
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 100.0));
        let unseen = || core.shared.lock().unwrap().approval.approval.as_ref().map(|a| a.seen.unseen());
        // The top half in one language, the bottom half in the other.
        core.rows_shown(w.id, Lang::En, &[(0, 0, rect(80.0))], window);
        core.rows_shown(w.id, Lang::PtBr, &[(0, 0, rect(-20.0))], window);
        let halves = unseen();
        core.rows_shown(w.id, Lang::PtBr, &[(0, 0, rect(80.0))], window);
        let whole = unseen();
        remove_tree(&dir);
        assert_eq!(halves, Some(1), "half of each text was taken for the row");
        assert_eq!(whole, Some(0));
    }

    #[test]
    fn a_late_answer_never_approves_another_request() {
        let (core, dir) = app("approval-answer");
        let a = Request::open(&core);
        let old = a.id;
        let unanswered = a.end();

        let b = Request::open(&core);
        let new = b.id;
        core.hello_answered(old, Ok(proof()));
        core.reject(old);
        let late = b.received(&core);

        let c = Request::open(&core);
        core.hello_answered(c.id, Ok(proof()));
        let own = c.received(&core);
        remove_tree(&dir);

        guard_assert!("approval-answer", late.is_none(), "an answer to an earlier request reached the open one");
        assert!(unanswered.is_none());
        assert_ne!(old, new);
        assert!(matches!(own, Some(Decision::Approve(_))), "an answer to the open request is received");
    }

    #[test]
    fn a_late_failure_or_click_never_touches_another_request() {
        let (core, dir) = app("approval-request");
        let a = Request::open(&core);
        let old = a.id;
        a.end();

        let b = Request::open(&core);
        // Drawn long enough ago for a click to count on it.
        core.request_drawn(b.id);
        core.fake.advance(Duration::from_secs(1));
        let state = || core.shared.lock().unwrap().approval.approval.as_ref().map(|a| (a.busy, a.error.clone()));
        let set = |busy: bool, error: Option<PresenceError>| {
            if let Some(a) = core.shared.lock().unwrap().approval.approval.as_mut() {
                a.busy = busy;
                a.error = error;
            }
        };
        set(true, None);
        core.hello_answered(old, Err(PresenceError::Canceled));
        let after_failure = state();
        // A click clears the error of the request it is for, so one set here shows a touch.
        set(false, Some(PresenceError::NoInput));
        core.approve(old);
        let after_click = state();
        let decision = b.received(&core);
        remove_tree(&dir);

        guard_assert!("approval-request", after_failure == Some((true, None)), "a late failure changed the open request: {after_failure:?}");
        guard_assert!("approval-request", after_click == Some((false, Some(PresenceError::NoInput))), "a late click changed the open request: {after_click:?}");
        assert!(decision.is_none());
    }

    #[test]
    fn an_answer_after_the_deadline_is_not_taken_even_before_the_waiter_wakes() {
        let (core, dir) = app("approval-deadline");
        // Opened and not waited on: nothing closes it but the answer.
        let w = core.open_request(Arc::new(Plan::new(Vec::new(), 0)), false, None).expect("opens");
        core.fake.advance(Duration::from_secs(300));
        core.reject(w.id);
        core.hello_answered(w.id, Ok(proof()));
        let taken = w.answers.try_recv().is_ok();
        let open = core.shared.lock().unwrap().approval.approval.is_some();
        remove_tree(&dir);
        guard_assert!("approval-deadline", !taken && open, "a late answer was taken");
    }

    /// A request A, answered but not yet waited for, and a request B opened 100 s later.
    fn answered_then_another(core: &AppCore) -> (Waiting, Waiting) {
        let open = || core.open_request(Arc::new(Plan::new(Vec::new(), 0)), false, None).expect("opens");
        let a = open();
        core.reject(a.id);
        core.fake.advance(Duration::from_secs(100));
        (a, open())
    }

    #[test]
    fn a_request_that_ends_leaves_another_requests_card_open() {
        let (core, dir) = app("approval-own-card");
        let (a, b) = answered_then_another(&core);
        let ended = core.wait_request(a, None);
        let (card, open) = {
            let s = core.shared.lock().unwrap();
            (s.approval.approval.as_ref().map(|c| c.id), s.approval.open.as_ref().map(|o| o.id))
        };
        core.reject(b.id);
        let received = matches!(b.answers.try_recv(), Ok(Answer { decision: Decision::Reject, .. }));
        remove_tree(&dir);
        guard_assert!("approval-own-card", card == Some(b.id) && open == Some(b.id) && received, "an ending request closed another: card {card:?}, open {open:?}, answer received {received}");
        assert!(matches!(ended, Ended::Answered(Answer { decision: Decision::Reject, .. })), "A returns its own answer");
    }

    #[test]
    fn a_waiter_writes_its_time_left_only_on_its_own_card() {
        let (core, dir) = app("approval-own-time");
        let (a, _b) = answered_then_another(&core);
        let left = || core.shared.lock().unwrap().approval.approval.as_ref().map(|c| c.left_secs);
        let before = left();
        let ended = core.wait_request(a, None);
        let after = left();
        remove_tree(&dir);
        guard_assert!("approval-own-time", after == before, "another request's time left went from {before:?} to {after:?}");
        assert_eq!(before, Some(300));
        assert!(matches!(ended, Ended::Answered(Answer { decision: Decision::Reject, .. })), "A returns its own answer");
    }
}
