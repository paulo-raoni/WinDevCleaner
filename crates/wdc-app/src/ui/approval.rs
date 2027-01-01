//! The approval request, drawn by the plan screen, and what it shares with the drafted plan: the
//! items, what was left out and the ring.
//!
//! The request, from the top: who asks and the time left; the act and its size as the title; one
//! line about undoing it; one row for each kind of item, then "Details", which holds all that is
//! said of the whole; and the bar with the two answers. Everything is in its place on the first
//! frame: only the slice of the ring travels.

use std::borrow::Cow;
use std::borrow::Borrow;
use std::cell::Cell;
use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Rect, Stroke};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{NotIncluded, Plan, PlanItem};
use wdc_core::rules::{Class, Rule};

use super::decide::{self, Answer, Bar, Header, Note, Out, Scroll, Tone};
use super::kit::disk::{self, Ring, Slice};
use super::kit::widgets::{cap_middle, Kind};
use super::kit::{self, motion, text::code, Density, Icon, Palette, Text};
use super::list::{Draw, Entry, List, Says};
use super::plan::{air, Air, Rows};
use super::shared::{class_of, clock_text, rule_of};
use crate::core::act::{actable, acts_on, deletes_now, sum, Act};
use crate::core::group::goes_now;
use crate::core::notice::{shown_name, shown_path};
use crate::core::{AppCore, Card, Snapshot};

/// The width of the ring's column on every screen, the Space screen's too, so that the ring keeps
/// its size and place from one to the next, and the least area that has one.
pub(super) const RING: f32 = 276.0;
/// The page's widest, 900, less what rounding to whole pixels may take from it.
pub(super) const RING_FROM: egui::Vec2 = egui::Vec2::new(899.5, 480.0);
/// The half side of the ring's square over the radius of its plate, as `kit::disk` draws it: the
/// rest is the glow and the moving slice.
pub(super) const PLATE: f32 = 1.1;
/// The seconds the slice travels.
pub(super) const TRAVEL: f64 = 0.5;

/// The open request, in all of `area`.
#[allow(unused_mut, unused_assignments)]
pub(super) fn request(
    ui: &mut egui::Ui,
    lang: Lang,
    core: &Arc<AppCore>,
    (scroll, list): (&mut Scroll, &mut List),
    a: Card,
    area: Rect,
) {
    let window = ui.ctx().viewport_rect().size();
    let d = Density::of(window.x, window.y);
    let act = a.act.clone();
    let mut column = area;
    // The smaller windows' margin does not hold the list's bar.
    if d != Density::Regular {
        column.max.x -= super::kit::gutter();
    }
    if area.width() >= RING_FROM.x && area.height() >= RING_FROM.y && actable(&a.plan).next().is_some() {
        let (stage, beside) = ring_column(ui, area, RING);
        column.min.x = beside;
        ring(ui, lang, core, &a, &act, stage);
    }

    // Whether the who line of a compact window cut its sentence.
    let cut = Cell::new(false);
    let header = header(ui, lang, d, &a, &act, column.width(), &cut);
    let wait = core.click_wait(a.id);
    let bar = bar(lang, d, &a, &act, wait);
    let mut rows: Rows = Vec::new();
    // The strip names the client that asks: the smallest window says it once.
    let named = a.agent.is_some() && core.control.state().client == a.agent;
    list.prepare(lang, a.id, &a.plan, || entries(&a.plan, Some(a.purge_now)));
    let out = decide::screen(ui, ("request", a.id), column, scroll, bar, Some(header), |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
        if d == Density::Tiny {
            first_in_the_list(ui, lang, core, &a, &act, named);
        }
        // All is in its place on the first frame: no row comes in.
        let how = Draw { d, seen: Some(&mut rows), enter: None, whole: d != Density::Regular };
        items(ui, list, how);
        if may_go_early(&a, &act) {
            ui.add_space(d.pick(10.0, 6.0, 4.0));
            let p = Palette::of(ui);
            ui.add(egui::Label::new(Text::Lead.rich(d, lang.t(Msg::AppEarlyLine)).color(p.text)).wrap());
            ui.add_space(d.pick(6.0, 4.0, 2.0));
        }
        if list.fold(ui, d, lang.t(Msg::AppDetails)) {
            details(ui, lang, d, &a, &act, cut.get());
        }
        // Their whole texts are the last paragraphs: nothing old stands above the items.
        super::notice::said_whole(ui, lang, core);
        ui.add_space(4.0);
    });
    if out.yes {
        core.approve(a.id);
    }
    if out.no {
        core.reject(a.id);
    }

    // What this frame put in front of the person.
    if Out::reached_the_person(ui) {
        core.request_drawn(a.id);
        // Nothing under an open menu or a tooltip counts as shown.
        let mut clear = true;
        // GUARD-BEGIN(approval-covered)
        clear = super::shared::uncovered(ui.ctx(), out.visible);
        // GUARD-END(approval-covered)
        if clear && core.rows_shown(a.id, lang, &rows, out.visible) {
            // The bar is laid out before the list: one more frame for the new count.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(1));
        }
    }
}

/// Whether an item of this request may go before the 7 days once every row was read to its end
/// here: it moves, and the engine's own rule of early purge holds for it.
fn may_go_early(a: &Card, act: &Act) -> bool {
    !a.purge_now && matches!(act, Act::Move { .. }) && actable(&a.plan).any(|i| deletes_now(&a.plan, i))
}

/// How much of the list was not seen: the sign's first sentence. It counts rows, and calls them
/// items only where each row is one item.
fn count_sentence(lang: Lang, a: &Card) -> String {
    let each_one = a.total >= a.plan.items.len();
    let msg = match (a.total, each_one) {
        (1, true) => return lang.t(Msg::AppSignTheItem).to_string(),
        (1, false) => return lang.t(Msg::AppSignItem).to_string(),
        (_, true) => Msg::AppSignOfItems,
        (_, false) => Msg::AppSignItems,
    };
    lang.fmt(msg, &[("n", &a.unseen.to_string()), ("m", &a.total.to_string())])
}

/// The sign of a small window: its words. The smallest window without Windows Hello says here
/// that the click approves, where it can. The second text is what is written where the first
/// does not fit on one line.
fn short_sign(lang: Lang, density: Density, a: &Card, deletes: bool) -> (String, Option<String>) {
    let tiny = density == Density::Tiny;
    // The smallest window counts in fewer words; where some row is not acted on, it says that it
    // counts the plan's.
    let of_the_plan = a.total > 1 && actable(&a.plan).count() != a.plan.items.len();
    let count = match a.total {
        2.. if tiny => {
            let msg = if of_the_plan { Msg::AppSignItemsPlanTiny } else { Msg::AppSignItemsTiny };
            lang.fmt(msg, &[("n", &a.unseen.to_string()), ("m", &a.total.to_string())])
        }
        _ => count_sentence(lang, a),
    };
    let then = match (a.purge_now, deletes) {
        (false, _) if tiny && !a.hello => [Msg::AppSignThenClick; 2],
        (false, _) => [Msg::AppSignThenMove, Msg::AppSignThenMoveTiny],
        (true, true) => [Msg::AppSignThenDelete, Msg::AppSignThenDeleteTiny],
        (true, false) => [Msg::AppSignThenApprove, Msg::AppSignThenApproveTiny],
    }[usize::from(tiny)];
    // Without Windows Hello the smallest window keeps its sentence whole, on two lines if it
    // must: it is what says that the click approves.
    let shorter = match (a.purge_now, deletes) {
        (false, _) if tiny && !a.hello => None,
        (false, _) => Some(Msg::AppSignShortMove),
        (true, true) => Some(Msg::AppSignShortDelete),
        (true, false) => Some(Msg::AppSignShortApprove),
    };
    let say = |msg: Msg| format!("{count} {}", lang.t(msg));
    (say(then), shorter.filter(|_| of_the_plan || !tiny).map(say))
}

fn bar(lang: Lang, density: Density, a: &Card, act: &Act, wait: Option<std::time::Duration>) -> Bar {
    let deletes = !matches!(act, Act::Move { .. });
    let small = density != Density::Regular;
    // Why there is nothing to approve, where there is nothing.
    let nothing = match actable(&a.plan).next() {
        Some(_) => None,
        None if a.plan.items.is_empty() => Some(Msg::AppApproveEmpty),
        None => Some(Msg::AppApproveNothing),
    };
    let sign = (a.unseen > 0 && nothing.is_none()).then(|| {
        let then = match (a.purge_now, deletes) {
            // With one item that can move, what follows speaks of that one.
            (false, _) if actable(&a.plan).count() == 1 => Msg::AppSignMoveWaitsOne,
            (false, _) => Msg::AppSignMoveWaits,
            (true, true) => Msg::AppSignThenDelete,
            (true, false) => Msg::AppSignThenApprove,
        };
        format!("{} {}", count_sentence(lang, a), lang.t(then))
    });
    let (sign, sign_short, sign_name) = match sign {
        Some(whole) if small => {
            let (said, shorter) = short_sign(lang, density, a, deletes);
            (Some(said), shorter, Some(whole))
        }
        sign => (sign, None, None),
    };
    let note = |text: String, icon: Icon, tone: Tone| Note { text, name: None, icon: Some(icon), tone };
    let mut notes = Vec::new();
    if let Some(e) = &a.error {
        notes.push(note(e.text(lang), Icon::Alert, Tone::Error));
    }
    if let Some(detail) = &a.not_started {
        notes.push(note(lang.fmt(Msg::AppNotStarted, &[("detail", detail)]), Icon::Alert, Tone::Error));
    }
    // That the click itself approves, without Windows Hello.
    let mut click = None;
    // Not while the card only looks for Windows Hello: then nothing asks yet.
    if let Some(why) = nothing {
        let whole = lang.t(why).to_string();
        notes.push(match small {
            // The title says why.
            true => Note { name: Some(whole), ..note(lang.t(Msg::AppApproveOff).into(), Icon::Info, Tone::Strong) },
            false => note(whole, Icon::Info, Tone::Strong),
        });
    } else if a.busy && a.hello {
        // The smallest window has one line for it.
        let msg = if density == Density::Tiny { Msg::AppHelloNow } else { Msg::PresenceHelloPrompt };
        notes.push(note(lang.t(msg).into(), Icon::Face, Tone::Strong));
    } else if !a.hello {
        let msg = match (small, deletes) {
            (false, false) => Msg::AppClickApproves,
            (false, true) => Msg::AppClickApprovesDelete,
            (true, false) => Msg::AppNoHelloClick,
            (true, true) => Msg::AppNoHelloDelete,
        };
        click = Some(note(lang.t(msg).into(), Icon::Info, Tone::Plain));
    }
    // The smallest window has no room over the answers: what must be said stands in the sign's
    // place, or in one line under the sign while something is unseen. The line without Windows
    // Hello waits until the sign has nothing to say: in a move the sign says it, and a deletion
    // cannot be approved before that. An error then leaves that line its own.
    let mut stand_in = Vec::new();
    let mut fixed = None;
    if density == Density::Tiny {
        stand_in.extend(notes.drain(..).take(1));
        if sign.is_none() {
            stand_in.extend(click);
        }
    } else if small {
        fixed = click;
    } else {
        notes.extend(click);
    }
    let text = lang.t(match (deletes, a.hello) {
        (false, true) => Msg::AppApproveHello,
        (false, false) => Msg::AppApproveClick,
        (true, true) => Msg::AppDeleteHello,
        (true, false) => Msg::AppDeleteForGood,
    });
    let short = a.hello.then(|| lang.t(if deletes { Msg::AppDeleteForGood } else { Msg::AppApproveClick }).to_string());
    Bar {
        density,
        large: true,
        sign,
        sign_short,
        sign_name,
        stand_in,
        notes,
        fixed,
        yes: Answer {
            text: text.into(),
            short,
            enabled: nothing.is_none() && !a.busy && !(a.purge_now && a.unseen > 0),
            kind: if deletes { Kind::Danger } else { Kind::Primary },
            icon: if a.hello { Icon::Face } else { Icon::Check },
        },
        // Reject waits only while Windows Hello itself asks.
        no: Answer { text: lang.t(Msg::AppReject).into(), short: None, enabled: !(a.busy && a.hello), kind: Kind::Neutral, icon: Icon::Close },
        wait: wait.filter(|_| nothing.is_none()),
    }
}

/// What the items deleted right away take on disk, and what those that only move take.
fn sizes(a: &Card) -> (u64, u64) {
    let of = |now: bool| sum(actable(&a.plan).filter(|i| goes_now(&a.plan, a.purge_now, i) == now).map(|i| i.bytes_on_disk));
    (of(true), of(false))
}

/// The act and its size as the title, and what a title with no act needs said under it.
fn title(lang: Lang, a: &Card, act: &Act) -> (String, Option<String>) {
    if a.plan.items.is_empty() {
        return (lang.t(Msg::AppTitleEmpty).into(), None);
    }
    let size = |b: u64| fmt::bytes(lang, b);
    match act {
        Act::Move { items: 0, .. } => (lang.t(Msg::AppTitleNothing).into(), None),
        Act::Delete { bytes, .. } => (lang.fmt(Msg::AppHeadDelete, &[("size", &size(*bytes))]), None),
        Act::DeleteSome { .. } => {
            let (deleted, moved) = sizes(a);
            (lang.fmt(Msg::AppHeadSome, &[("deleted", &size(deleted)), ("moved", &size(moved))]), None)
        }
        _ => (
            lang.fmt(Msg::AppHeadMove, &[("size", &size(sum(actable(&a.plan).map(|i| i.bytes_on_disk))))]),
            a.purge_now.then(|| lang.t(Msg::AppNoneDeletableNow).to_string()),
        ),
    }
}

/// How many items stay where they are, and how many the draft left out: one line, if any.
pub(super) fn stays_line(lang: Lang, plan: &Plan, left_out: usize) -> Option<String> {
    stays_said(lang, plan.items.len() - actable(plan).count() + left_out)
}

/// The same, of `n` items that are counted already.
pub(super) fn stays_said(lang: Lang, n: usize) -> Option<String> {
    (n > 0).then(|| counted(lang, n, Msg::AppPlanStayOne, Msg::AppPlanStay))
}

/// What deleting is expected to free, where that is less than the size deleted: the header then
/// says "Frees up to", and the ring "to delete" rather than that so much leaves the disk.
fn frees_less(plan: &Plan, purge_now: bool, act: &Act) -> Option<u64> {
    let freed = match act {
        Act::Delete { freed, .. } | Act::DeleteSome { freed, .. } => *freed,
        _ => return None,
    };
    let deleted = sum(actable(plan).filter(|i| goes_now(plan, purge_now, i)).map(|i| i.bytes_on_disk));
    (freed < deleted).then_some(freed)
}

/// The lines under the title: whether it can be undone, with what deleting is expected to free
/// where that is less than the title's size, and what stays.
fn under_title(lang: Lang, p: &Palette, a: &Card, act: &Act, extra: Option<String>) -> Vec<(String, Color32, Text)> {
    let mut out: Vec<(String, Color32, Text)> = extra.map(|e| (e, p.text_2, Text::Lead)).into_iter().collect();
    let gone = |line: Msg| {
        let mut text = lang.t(line).to_string();
        if let Some(freed) = frees_less(&a.plan, a.purge_now, act) {
            text = format!("{text}. {}", lang.fmt(Msg::ItemFreesUpTo, &[("bytes", &fmt::bytes(lang, freed))]));
        }
        (text, p.red, Text::Undo)
    };
    if actable(&a.plan).next().is_some() {
        out.push(match act {
            Act::Delete { .. } => gone(Msg::AppUndoNone),
            Act::DeleteSome { .. } => gone(Msg::AppLineSomeGone),
            _ => (lang.t(Msg::AppLineMove).into(), p.text_2, Text::Undo),
        });
    }
    out.extend(stays_line(lang, &a.plan, a.snapshot.left_out.len()).map(|line| (line, p.amber, Text::Lead)));
    out
}

/// Whether the act can be undone, in the few words of the smallest window.
fn few_words(lang: Lang, p: &Palette, a: &Card, act: &Act) -> (&'static str, Color32) {
    match act {
        _ if actable(&a.plan).next().is_none() => (lang.t(Msg::AppUndoNothing), p.text_2),
        Act::Delete { .. } => (lang.t(Msg::AppUndoNone), p.red),
        Act::DeleteSome { .. } => (lang.t(Msg::AppLineSomeGone), p.red),
        _ => (lang.t(Msg::AppRowRestorable), p.text_2),
    }
}

/// What stands above the list: who asks and the time left, the title and the lines under it.
fn header<'a>(ui: &egui::Ui, lang: Lang, d: Density, a: &'a Card, act: &Act, width: f32, cut: &'a Cell<bool>) -> Header<'a> {
    let deletes = !matches!(act, Act::Move { .. });
    let (mut title, extra) = title(lang, a, act);
    if d != Density::Regular && title == lang.t(Msg::AppTitleNothing) {
        title = lang.t(Msg::AppRowTitleNothing).into();
    }
    let who_height = d.pick(28.0, 20.0, 16.0);
    // Lower than the least window, the title and its line keep the smaller type and no air, so
    // that they stay above the list.
    let low = d == Density::Compact && ui.ctx().viewport_rect().height() < 400.0;
    let icon = d.pick(34.0, if low { 22.0 } else { 24.0 }, 18.0);
    let large = kit::text::TitleOptions { low, ..Default::default() };
    let (heading, undo) = (if low { Text::Title } else { Text::Head }, if low { Text::Lead } else { Text::Undo });
    // As wide as the answers: they share both edges.
    let inner = width;
    // The smallest window gives up the icon before it gives the title a second line.
    let one_line = ui.painter().layout_no_wrap(title.clone(), heading.font(d), Color32::PLACEHOLDER).size().x;
    let marked = d != Density::Tiny || one_line <= inner - icon - 10.0;
    let beside = if marked { icon + 10.0 } else { 0.0 };
    let title_height = kit::text::title_height(ui, d, &title, inner - beside, large).max(if marked { icon } else { 0.0 });
    let p = Palette::of(ui);
    // The smallest window has one line under the title, in few words, with the time left.
    let small = d == Density::Tiny;
    let mut lines = if small { Vec::new() } else { under_title(lang, &p, a, act, extra) };
    lines.iter_mut().filter(|line| line.2 == Text::Undo).for_each(|line| line.2 = undo);
    // The lines start where the title's words do.
    let column = inner - beside;
    let air = if low { Air { above: 0.0, under: 0.0, between: 0.0, after: 4.0 } } else { air(ui, d) };
    let spaces = |n: usize| if n == 0 { 0.0 } else { air.under + air.between * (n - 1) as f32 };
    // A size is never parted from its unit: each line measured is the line painted.
    let whole: Vec<Option<String>> = lines
        .iter()
        .map(|(text, _, style)| match kit::text::whole_sizes(ui, text, style.font(d), column) {
            Cow::Owned(joined) => Some(joined),
            Cow::Borrowed(_) => None,
        })
        .collect();
    let lines_height: f32 = lines
        .iter()
        .zip(&whole)
        .map(|((text, _, style), whole)| decide::height_of(ui, whole.as_deref().unwrap_or(text), style.font(d), column))
        .sum::<f32>()
        + spaces(lines.len());
    let few = small.then(|| few_words(lang, &p, a, act));
    let top = if small { 0.0 } else { who_height };
    let below = if small { who_height + 2.0 } else { 0.0 };
    let (before, after) = (air.above, air.after);
    Header {
        height: top + before + title_height + lines_height + below + after,
        least: d.pick(80.0, 60.0, f32::MIN),
        draw: Box::new(move |ui| {
            let p = Palette::of(ui);
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let room = vec2(inner, who_height);
            if !small {
                ui.allocate_ui_with_layout(room, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.set_min_size(room);
                    who(ui, lang, d, a, cut);
                });
            }
            ui.add_space(before);
            ui.horizontal_top(|ui| {
                if marked {
                    let (r, _) = ui.allocate_exact_size(vec2(icon, title_height.min(icon * 1.3)), egui::Sense::hover());
                    let (mark, colour) = if deletes { (Icon::Trash, p.red) } else { (Icon::Package, p.amber) };
                    // Level with the capitals of the title's first line.
                    let level = r.top() + cap_middle(ui.painter(), heading.font(d));
                    mark.paint(ui.painter(), pos2(r.center().x, level), icon, colour);
                    ui.add_space(2.0);
                }
                kit::text::title(ui, d, &title, large);
            });
            for (n, (text, colour, style)) in lines.iter().enumerate() {
                ui.add_space(if n == 0 { air.under } else { air.between });
                let shown = whole[n].as_ref().map_or(Cow::Borrowed(text.as_str()), |joined| Cow::Owned(joined.clone()));
                let high = decide::height_of(ui, &shown, style.font(d), column);
                let (r, _) = ui.allocate_exact_size(vec2(inner, high), egui::Sense::hover());
                let at = egui::UiBuilder::new().max_rect(r.with_min_x(r.left() + beside)).layout(egui::Layout::top_down(egui::Align::Min));
                sized(&mut ui.new_child(at), d, *style, text, shown, *colour);
            }
            if let Some((text, colour)) = few {
                ui.allocate_ui_with_layout(room, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.set_min_size(room);
                    let left = ui.label(Text::Figure.rich(d, clock_text(a.left_secs)).color(p.text));
                    let said = time_left(lang, a.left_secs);
                    left.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &said));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        // Under the title's words, where that cuts nothing.
                        let wide = ui.painter().layout_no_wrap(text.to_string(), Text::Lead.font(d), colour).size().x;
                        if wide + beside <= ui.available_width() {
                            ui.add_space(beside);
                        }
                        ui.add(egui::Label::new(Text::Lead.rich(d, text).color(colour)).truncate());
                    });
                });
            }
            ui.add_space(after);
        }),
    }
}

/// Who asks, and on the right the time left.
fn who(ui: &mut egui::Ui, lang: Lang, d: Density, a: &Card, cut: &Cell<bool>) {
    let p = Palette::of(ui);
    if d == Density::Regular {
        ui.label(Text::Bar.rich(d, lang.t(Msg::AppTimeToDecide)).color(p.text_2));
    }
    let left = ui.label(Text::Figure.rich(d, clock_text(a.left_secs)).color(p.text));
    if d != Density::Regular {
        let said = time_left(lang, a.left_secs);
        left.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &said));
    }
    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
    let level = left.rect.top() + cap_middle(ui.painter(), Text::Figure.font(d));
    Icon::Clock.paint(ui.painter(), pos2(r.center().x, level), 16.0, p.text_2);
    ui.add_space(8.0);
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| cut.set(who_asks(ui, lang, d, a)));
}

/// The time left as a name: what the figure alone does not say.
fn time_left(lang: Lang, secs: u64) -> String {
    format!("{} {}", clock_text(secs), lang.t(Msg::AppTimeToDecide))
}

/// Who asks, as a sentence.
fn who_sentence(lang: Lang, a: &Card) -> (String, Option<String>) {
    match &a.agent {
        Some(client) => {
            let name = shown_name(client);
            (lang.fmt(Msg::AppApprovalTitle, &[("client", &name)]), Some(name))
        }
        None => (lang.t(Msg::AppApprovalTitleYou).to_string(), None),
    }
}

/// Who asks: its icon and the sentence, on one line. Returns whether the sentence was wider than
/// the room for it.
fn who_asks(ui: &mut egui::Ui, lang: Lang, d: Density, a: &Card) -> bool {
    let p = Palette::of(ui);
    let (slot, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
    let mark = if a.agent.is_some() { Icon::Plug } else { Icon::Person };
    let (text, name) = who_sentence(lang, a);
    let size = Text::Who.font(d).size;
    let format = |strong: bool| {
        let weight = if strong { Text::Who } else { Text::Bar };
        let font = egui::FontId::new(size, weight.font(d).family);
        egui::TextFormat { font_id: font, color: if strong { p.text } else { p.text_2 }, valign: egui::Align::Center, ..Default::default() }
    };
    // The agent's name stands out wherever the sentence puts it.
    let mut job = egui::text::LayoutJob::default();
    match name.as_deref().filter(|n| !n.is_empty()).and_then(|n| text.find(n).map(|at| (at, n.len()))) {
        Some((at, len)) => {
            job.append(&text[..at], 0.0, format(false));
            job.append(&text[at..at + len], 0.0, format(true));
            job.append(&text[at + len..], 0.0, format(false));
        }
        None => job.append(&text, 0.0, format(false)),
    }
    // Where it is cut, "Details" says it whole; no tooltip may lie over the list.
    let wider = ui.painter().layout_job(job.clone()).size().x > ui.available_width();
    let sentence = ui.add(egui::Label::new(job).truncate().show_tooltip_when_elided(d == Density::Regular));
    let level = sentence.rect.top() + cap_middle(ui.painter(), Text::Who.font(d));
    mark.paint(ui.painter(), pos2(slot.center().x, level), 16.0, p.text_2);
    wider
}

/// Where, from the left edge, the icon of a line of the smallest window's list is centred and its
/// words start.
const ICON_AT: f32 = 8.0;
const TEXT_AT: f32 = 22.0;

/// What the smallest window's list begins with: what the notices say, and an error that the
/// sign's place cuts.
fn first_in_the_list(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, a: &Card, act: &Act, named: bool) {
    let d = Density::Tiny;
    let p = Palette::of(ui);
    if super::notice::in_the_list(ui.ctx()) {
        super::notice::listed(ui, lang, core);
    }
    // As `bar` decides: the first of them is in the sign's place.
    let bar = bar(lang, d, a, act, None);
    let failed = a.not_started.as_ref().map(|detail| lang.fmt(Msg::AppNotStarted, &[("detail", detail)]));
    for (n, error) in a.error.iter().map(|e| e.text(lang)).chain(failed).enumerate() {
        if n == 0 && !decide::stand_in_cuts(ui, (d, true), &bar.stand_in, bar.sign.is_some(), ui.available_width()) {
            continue;
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = TEXT_AT - 16.0;
            let line = ui.fonts_mut(|f| f.row_height(&Text::Small.font(d)));
            let (slot, _) = ui.allocate_exact_size(vec2(16.0, line), egui::Sense::hover());
            let level = slot.top() + cap_middle(ui.painter(), Text::Small.font(d));
            Icon::Alert.paint(ui.painter(), pos2(slot.left() + ICON_AT, level), 14.0, p.red);
            ui.add(egui::Label::new(Text::Small.rich(d, error).color(p.red)).wrap());
        });
    }
    if !named {
        ui.horizontal(|ui| {
            who_asks(ui, lang, d, a);
        });
    }
    // The header holds the first in a few words: here each is whole, where it says more.
    let (few, _) = few_words(lang, &p, a, act);
    for (text, colour, _) in under_title(lang, &p, a, act, title(lang, a, act).1).into_iter().filter(|(text, ..)| text != few) {
        let shown = kit::text::whole_sizes(ui, &text, Text::Lead.font(d), ui.available_width());
        sized(ui, d, Text::Lead, &text, shown, colour);
    }
}

/// A wrapped line that may hold a size: painted as `shown`, named by its `text`.
fn sized(ui: &mut egui::Ui, d: Density, style: Text, text: &str, shown: Cow<'_, str>, colour: Color32) {
    let mut label = egui::Label::new(style.rich(d, shown.as_ref()).color(colour)).wrap();
    // What is copied holds no character that only joins.
    if matches!(shown, Cow::Owned(_)) {
        label = label.selectable(false);
    }
    let line = ui.add(label);
    line.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, text));
}

/// What "Details" holds of a request: what leaves, the space, what may happen and how to undo
/// it, each led by its name; then what else holds for the whole plan.
fn details(ui: &mut egui::Ui, lang: Lang, d: Density, a: &Card, act: &Act, who: bool) {
    ui.add_space(4.0);
    // Where the header does not say it whole.
    if who {
        paragraph(ui, lang, d, None, &who_sentence(lang, a).0);
    }
    for fact in facts(lang, a, act) {
        let text = if fact.detail.is_empty() { &fact.answer } else { &fact.detail };
        paragraph(ui, lang, d, Some(fact.label), text);
    }
    paragraph(ui, lang, d, None, lang.t(Msg::AppWholePlan));
    let moved = match act {
        Act::Move { items, .. } => *items,
        _ => 0,
    };
    if moved > 0 {
        let mut said = counted(lang, moved, Msg::AppDetailsSevenDaysOne, Msg::AppDetailsSevenDays);
        if may_go_early(a, act) {
            said = format!("{said} {}", lang.t(Msg::AppDetailsEarly));
        }
        paragraph(ui, lang, d, None, &said);
    }
    if a.hello && actable(&a.plan).next().is_some() {
        paragraph(ui, lang, d, None, &lang.fmt(Msg::AppHelloWillShow, &[("act", &act.text(lang))]));
    }
    paragraph(ui, lang, d, None, &lang.fmt(Msg::AppDetailsPlan, &[("hash", a.plan.short_hash())]));
    left_out(ui, lang, d, &a.snapshot.left_out);
}

/// A paragraph of what a row opens, led by its name if it has one.
pub(super) fn paragraph(ui: &mut egui::Ui, lang: Lang, d: Density, label: Option<Msg>, text: &str) {
    let p = Palette::of(ui);
    let mut job = egui::text::LayoutJob::default();
    if let Some(label) = label {
        let lead = egui::TextFormat { font_id: Text::OpenStrong.font(d), color: p.text, valign: egui::Align::Center, ..Default::default() };
        job.append(&format!("{}: ", lang.t(label)), 0.0, lead);
    }
    let body = code(text, Text::Open.font(d), p.text_2);
    for section in &body.sections {
        job.append(&body.text[section.byte_range.start.0..section.byte_range.end.0], 0.0, section.format.clone());
    }
    ui.add(egui::Label::new(job).wrap());
    ui.add_space(2.0);
}

/// One of the four answers about the request.
struct Fact {
    label: Msg,
    answer: String,
    detail: String,
}

/// A sentence about `n` things: the singular one has no number to fill in.
pub(super) fn counted(lang: Lang, n: usize, one: Msg, many: Msg) -> String {
    match n {
        1 => lang.t(one).to_string(),
        n => lang.fmt(many, &[("n", &n.to_string())]),
    }
}

fn class_count(class: Class) -> (Msg, Msg) {
    match class {
        Class::RegenerableCache => (Msg::AppCountCachesOne, Msg::AppCountCaches),
        Class::InstallLeftover => (Msg::AppCountLeftoversOne, Msg::AppCountLeftovers),
        Class::AppManaged => (Msg::AppCountAppManagedOne, Msg::AppCountAppManaged),
        Class::NeverTouch => (Msg::AppCountNeverTouchOne, Msg::AppCountNeverTouch),
    }
}

/// The counts of each class as one sentence.
fn classes<I: Borrow<PlanItem>>(lang: Lang, items: &[I]) -> String {
    let counts: Vec<String> = [Class::RegenerableCache, Class::InstallLeftover, Class::AppManaged, Class::NeverTouch]
        .into_iter()
        .filter_map(|c| {
            let count = items.iter().filter(|&i| class_of(i.borrow()) == Some(c)).count();
            let (one, many) = class_count(c);
            (count > 0).then(|| counted(lang, count, one, many))
        })
        .collect();
    match counts.split_last() {
        None => String::new(),
        Some((only, [])) => format!("{only}."),
        Some((last, first)) => format!("{}.", lang.fmt(Msg::AppListAnd, &[("first", &first.join(", ")), ("last", last)])),
    }
}

fn class_happens(class: Class) -> Msg {
    match class {
        Class::RegenerableCache => Msg::AppHappensCache,
        Class::InstallLeftover => Msg::AppHappensLeftover,
        Class::AppManaged => Msg::AppHappensAppManaged,
        Class::NeverTouch => Msg::AppHappensNeverTouch,
    }
}

/// What may happen: from the rules the items were found by. A rule this version does not know is
/// said to be unknown.
fn happens<I: Borrow<PlanItem>>(lang: Lang, items: &[I], in_list: Msg) -> (String, String, usize) {
    let rules: Vec<Option<&Rule>> = items.iter().map(|i| rule_of(&i.borrow().rule_id)).collect();
    let unknown = rules.iter().filter(|r| r.is_none()).count();
    if unknown > 0 {
        let mut detail = counted(lang, unknown, Msg::AppRuleNotKnownOne, Msg::AppRuleNotKnown);
        if unknown < items.len() {
            detail = format!("{detail} {}", lang.t(in_list));
        }
        return (counted(lang, unknown, Msg::AppHappensUnknownOne, Msg::AppHappensUnknown), detail, usize::MAX);
    }
    let class = rules.first().copied().flatten().map(|r| r.class).filter(|&c| rules.iter().flatten().all(|r| r.class == c));
    let in_list = || lang.t(in_list).to_string();
    match (class, rules.first().copied().flatten()) {
        // One rule: its own words on the cost.
        (Some(c), Some(first)) if rules.iter().flatten().all(|r| r.id == first.id) => (lang.t(class_happens(c)).into(), first.cost(lang).into(), 3),
        (Some(c), _) => (lang.t(class_happens(c)).into(), in_list(), usize::MAX),
        (None, _) => (lang.t(Msg::AppHappensSeveral).into(), in_list(), usize::MAX),
    }
}

fn facts(lang: Lang, a: &Card, act: &Act) -> [Fact; 4] {
    let items: Vec<&PlanItem> = actable(&a.plan).collect();
    let how_many = match items.len() {
        1 => lang.t(Msg::AppCardItemOne).to_string(),
        n => lang.fmt(Msg::AppCardItems, &[("n", &n.to_string())]),
    };
    let mut leaves = vec![classes(lang, &items)];
    // Those of a rule this version does not have, and those of a rule it does not move.
    let unknown = a.plan.items.iter().filter(|i| rule_of(&i.rule_id).is_none()).count();
    let kept = a.plan.items.iter().filter(|i| rule_of(&i.rule_id).is_some() && !acts_on(&i.rule_id)).count();
    if unknown > 0 {
        leaves.push(counted(lang, unknown, Msg::AppNotTouchedOne, Msg::AppNotTouched));
    }
    if kept > 0 {
        leaves.push(counted(lang, kept, Msg::AppCannotActOne, Msg::AppCannotAct));
    }
    if !a.snapshot.left_out.is_empty() {
        leaves.push(counted(lang, a.snapshot.left_out.len(), Msg::AppLeftOutCountOne, Msg::AppLeftOutCount));
    }
    leaves.retain(|part| !part.is_empty());
    let leaves = leaves.join(" ");
    let size = |b: u64| fmt::bytes(lang, b);
    let (freed, when) = match act {
        Act::Delete { freed, .. } => (lang.fmt(Msg::AppFreedUpTo, &[("size", &size(*freed))]), lang.t(Msg::AppFreedAfter).to_string()),
        Act::DeleteSome { freed, .. } => (
            lang.fmt(Msg::AppFreedUpTo, &[("size", &size(*freed))]),
            format!("{} {}", lang.t(Msg::AppFreedAfter), lang.t(Msg::AppFreedRestLater)),
        ),
        _ => (lang.t(Msg::AppFreedNow).into(), lang.fmt(Msg::AppFreedLater, &[("size", &size(sum(items.iter().map(|i| i.expected_freed_bytes))))])),
    };
    let fact = |label, answer: String, detail: String| Fact { label, answer, detail };
    // Where nothing can be moved, nothing is freed, changes or has to be undone. A rule this
    // version does not know is still said to be unknown.
    if items.is_empty() {
        let why = match unknown {
            0 => String::new(),
            n => counted(lang, n, Msg::AppRuleNotKnownOne, Msg::AppRuleNotKnown),
        };
        return [
            fact(Msg::AppCardLeaves, how_many, leaves),
            fact(Msg::AppCardSpace, lang.t(Msg::AppFreedNothing).into(), lang.t(Msg::AppFreedNothingDetail).into()),
            fact(Msg::AppCardHappens, lang.t(Msg::AppHappensNothing).into(), why),
            fact(Msg::AppCardUndo, lang.t(Msg::AppUndoNothing).into(), String::new()),
        ];
    }
    let (happens, cost, _) = happens(lang, &items, Msg::AppCostInList);
    let (undo, how) = match act {
        Act::Delete { .. } => (lang.t(Msg::AppUndoNone), lang.t(Msg::AppUndoNoneDetail).to_string()),
        Act::DeleteSome { delete, items, .. } => (
            lang.t(Msg::AppUndoNone),
            format!(
                "{} {}",
                match delete {
                    1 => lang.t(Msg::AppUndoSomeDetailOne).to_string(),
                    d => lang.fmt(Msg::AppUndoSomeDetail, &[("d", &d.to_string())]),
                },
                counted(lang, items - delete, Msg::AppUndoRestOne, Msg::AppUndoRest)
            ),
        ),
        _ => (lang.t(Msg::AppUndoMove), lang.t(Msg::AppUndoMoveDetail).to_string()),
    };
    [
        fact(Msg::AppCardLeaves, how_many, leaves),
        fact(Msg::AppCardSpace, freed, when),
        fact(Msg::AppCardHappens, happens, cost),
        fact(Msg::AppCardUndo, undo.into(), how),
    ]
}

/// The plan's items as the list takes them: of a request, whether it deletes right away; none of
/// a draft, which speaks of what deleting would do.
pub(super) fn entries(plan: &Plan, purge_now: Option<bool>) -> Vec<Entry> {
    plan.items
        .iter()
        .map(|i| {
            let now = purge_now.is_some_and(|purge| goes_now(plan, purge, i));
            Entry {
                rule_id: i.rule_id.clone(),
                path: i.path.clone(),
                bytes: Some(i.bytes_on_disk),
                expected: Some(i.expected_freed_bytes),
                says: Says::Rule,
                left: false,
                is_dir: Some(i.is_dir),
                outcome: u8::from(now),
                deletes: now || purge_now.is_none(),
                waits: purge_now == Some(true),
            }
        })
        .collect()
}

/// Every row of `list`.
pub(super) fn items(ui: &mut egui::Ui, list: &mut List, how: Draw<'_>) {
    list.draw(ui, 0..list.len(), how);
}

pub(super) fn separator(ui: &mut egui::Ui, colour: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, colour));
}

/// What the draft of this plan left out, and why.
pub(super) fn left_out(ui: &mut egui::Ui, lang: Lang, d: Density, left_out: &[NotIncluded]) {
    if left_out.is_empty() {
        return;
    }
    let p = Palette::of(ui);
    ui.add_space(8.0);
    ui.label(Text::Section.rich(d, lang.t(Msg::AppLeftOut)).color(p.text));
    for n in left_out {
        let why: Vec<String> = n.why_not.iter().map(|w| w.text(lang)).collect();
        ui.add_space(2.0);
        ui.label(Text::OpenPath.rich(d, shown_path(&n.path)).color(p.text_2));
        ui.label(Text::Open.rich(d, shown_path(&why.join("; "))).color(p.text_3));
    }
}

/// The ring and its caption, in the middle of `stage`.
fn ring(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, a: &Card, act: &Act, stage: Rect) {
    let (data, ..) = ring_of(lang, &a.plan, a.purge_now, &a.snapshot, act);
    let moves = !data.parts.is_empty();
    let travel = if moves { motion::progress(ui, egui::Id::unique(("ring", a.id)), core.platform.read().motion(), TRAVEL) } else { 0.0 };
    self::stage(ui, &data, travel, stage);
}

/// The ring of a request, with its caption and the scan it is within: what it asks for, from
/// its own snapshot.
pub(super) fn ring_of(lang: Lang, plan: &Plan, purge_now: bool, snapshot: &Snapshot, act: &Act) -> (Ring, &'static str, Option<String>) {
    let items: Vec<&PlanItem> = actable(plan).collect();
    let deleted: Vec<bool> = items.iter().map(|i| purge_now && deletes_now(plan, i)).collect();
    let bytes = |delete: bool| sum(items.iter().zip(&deleted).filter(|(_, d)| **d == delete).map(|(i, _)| i.bytes_on_disk));
    // Without a scan to compare with, the ring is the plan alone, whole and still.
    let scanned = snapshot.scanned.as_ref().filter(|s| !s.parts.is_empty());
    let slices = match scanned {
        Some(_) => [true, false].into_iter().filter(|d| deleted.contains(d)).map(|delete| Slice { bytes: bytes(delete), delete }).collect(),
        None => items.iter().zip(&deleted).map(|(i, &delete)| Slice { bytes: i.bytes_on_disk, delete }).collect(),
    };
    // The title's figure; of a deletion of some, what is deleted.
    let size = |b: u64| fmt::bytes(lang, b);
    let (centre, under, what) = match act {
        Act::Delete { bytes, .. } => (size(*bytes), Msg::AppRingLeaves, Msg::AppRingDeleteCaption),
        Act::DeleteSome { .. } => (size(bytes(true)), Msg::AppRingLeaves, Msg::AppRingSomeCaption),
        Act::Move { bytes, .. } => (size(*bytes), Msg::AppRingChanges, Msg::AppRingMoveCaption),
        _ => (size(bytes(false)), Msg::AppRingChanges, Msg::AppRingMoveCaption),
    };
    let (caption, scope) = match scanned {
        Some(s) => (lang.t(what), Some(lang.fmt(Msg::AppRingOfScan, &[("size", &fmt::bytes(lang, s.bytes))]))),
        None => (lang.t(Msg::AppRingPlanOnly), None),
    };
    let under = match frees_less(plan, purge_now, act) {
        Some(_) => Msg::AppRingToDelete,
        None => under,
    };
    let under = lang.t(under).to_string();
    let name = [format!("{centre} {under}."), caption.to_string(), scope.clone().unwrap_or_default()].join(" ").trim_end().to_string();
    let data = Ring { parts: scanned.map(|s| s.parts.clone()).unwrap_or_default(), slices, held: snapshot.held, centre, under, name, scene: disk::Scene::Asked, large: true, ..Default::default() };
    (data, caption, scope)
}

/// The side of the ring's square in a column of this size.
pub(super) fn stage_side(width: f32, height: f32) -> f32 {
    (width - 16.0).min(height - 32.0)
}

/// The room between the ring's plate and what stands beside it.
const BESIDE_RING: f32 = 28.0;

/// The ring's column of `width` at the left of `area`, and where what is beside it starts. The
/// plate starts on the area's left edge, with the glow in the window's margin. The ring keeps its
/// size, for the words in its centre to fit: where the margin is narrower than the glow, the
/// glow's faded rim passes the window's edge.
pub(super) fn ring_column(ui: &egui::Ui, area: Rect, width: f32) -> (Rect, f32) {
    let side = stage_side(width, area.height());
    let points = ui.ctx().pixels_per_point();
    let whole = |v: f32| (v * points).round() / points;
    let inset = whole((width - side / PLATE) / 2.0);
    let stage = Rect::from_min_size(area.min - vec2(inset, 0.0), vec2(width, area.height()));
    (stage, whole(area.left() + side / PLATE + BESIDE_RING))
}

/// A ring in the middle of `stage`. What its caption says is in its name.
pub(super) fn stage(ui: &mut egui::Ui, data: &Ring, travel: f32, stage: Rect) {
    let side = stage_side(stage.width(), stage.height());
    let top = stage.top() + ((stage.height() - side) / 2.0).max(0.0);
    let at = Rect::from_min_size(pos2(stage.center().x - side / 2.0, top), vec2(side, side));
    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| disk::ring(ui, side, data, travel));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(rules: &[(&str, Class)]) -> Vec<PlanItem> {
        rules
            .iter()
            .map(|&(rule, class)| PlanItem {
                path: r"C:\demo".into(),
                file_id: "1".into(),
                is_dir: true,
                large_files: vec![],
                rule_id: rule.into(),
                rule_title: String::new(),
                class,
                bytes_on_disk: 1,
                expected_freed_bytes: 1,
                files: 1,
                measured_at: 0,
            })
            .collect()
    }

    const CACHE: (&str, Class) = ("vscode-caches", Class::RegenerableCache);
    const PIP: (&str, Class) = ("pip-cache", Class::RegenerableCache);
    const LEFTOVER: (&str, Class) = ("demo-unknown", Class::InstallLeftover);
    const OBSOLETE: (&str, Class) = ("vscode-obsolete-extension", Class::InstallLeftover);

    #[test]
    fn the_requests_ring_draws_what_the_quarantine_held() {
        let plan = Plan::new(items(&[CACHE]), 0);
        let snapshot = Snapshot { left_out: vec![], scanned: None, held: 5 };
        let (ring, ..) = ring_of(Lang::En, &plan, false, &snapshot, &Act::for_plan(&plan, false));
        assert_eq!(ring.held, 5);
    }

    #[test]
    fn the_class_counted_and_spoken_of_is_the_rules_whatever_the_plan_says() {
        let listed = items(&[("vscode-caches", Class::NeverTouch), ("vscode-obsolete-extension", Class::AppManaged)]);
        assert_eq!(classes(Lang::En, &listed), "1 regenerable cache and 1 install leftover.");
        let listed = items(&[("vscode-caches", Class::InstallLeftover), ("pip-cache", Class::AppManaged)]);
        assert_eq!(happens(Lang::En, &listed, Msg::AppCostInList).0, "Some programs are slow once");
        assert_eq!(classes(Lang::En, &items(&[("demo-unknown", Class::RegenerableCache)])), "");
    }

    #[test]
    fn what_leaves_is_counted_in_a_sentence() {
        assert_eq!(classes(Lang::En, &items(&[CACHE; 3])), "3 regenerable caches.");
        assert_eq!(classes(Lang::PtBr, &items(&[CACHE; 3])), "3 caches regeneráveis.");
        let mixed = items(&[CACHE, CACHE, CACHE, CACHE, CACHE, CACHE, OBSOLETE]);
        assert_eq!(classes(Lang::En, &mixed), "6 regenerable caches and 1 install leftover.");
        assert_eq!(classes(Lang::PtBr, &mixed), "6 caches regeneráveis e 1 sobra de instalação.");
        assert_eq!(counted(Lang::En, 1, Msg::AppRestMovesOne, Msg::AppRestMoves), "The other item goes to quarantine.");
        assert_eq!(counted(Lang::En, 3, Msg::AppRestMovesOne, Msg::AppRestMoves), "The other 3 items go to quarantine.");
        assert_eq!(counted(Lang::PtBr, 1, Msg::AppRestMovesOne, Msg::AppRestMoves), "O outro item vai para a quarentena.");
    }

    #[test]
    fn one_class_has_its_sentence_and_only_several_depend_on_each_item() {
        let (answer, detail, _) = happens(Lang::En, &items(&[CACHE, PIP]), Msg::AppCostInList);
        assert_eq!((answer.as_str(), detail.as_str()), ("Some programs are slow once", "Open a row to see its cost."));
        let (answer, detail, _) = happens(Lang::En, &items(&[CACHE, CACHE]), Msg::AppCostInList);
        assert_eq!(answer, "Some programs are slow once");
        assert_eq!(detail, rule_of(CACHE.0).unwrap().cost(Lang::En));
        let several = items(&[CACHE, OBSOLETE]);
        assert_eq!(happens(Lang::En, &several, Msg::AppCostInList).0, "It depends on each item");
        assert_eq!(happens(Lang::En, &items(&[LEFTOVER]), Msg::AppCostInList).0, "The cost of 1 item is unknown");
        assert_eq!(happens(Lang::PtBr, &items(&[LEFTOVER, LEFTOVER]), Msg::AppCostInList).0, "O custo de 2 itens é desconhecido");
    }

    #[test]
    fn the_cost_of_several_rules_is_one_click_away_in_a_deletion_and_in_a_move() {
        let plan = Arc::new(wdc_core::plan::Plan::new(items(&[CACHE, PIP]), 0));
        for purge_now in [true, false] {
            let card = crate::core::Approval::new(1, plan.clone(), purge_now, None, false).card();
            let [_, _, happens, _] = facts(Lang::En, &card, &Act::for_plan(&card.plan, purge_now));
            assert_eq!(happens.detail, "Open a row to see its cost.", "{purge_now}");
        }
    }

    /// A request of two caches of two rules, to be deleted, of which nothing was shown.
    fn deletion() -> Card {
        let plan = wdc_core::plan::Plan::new(items(&[CACHE, PIP]), 0);
        crate::core::Approval::new(1, Arc::new(plan), true, None, false).card()
    }

    #[test]
    fn a_plan_with_nothing_to_move_says_that_nothing_changes() {
        for (plan, not_known) in [(vec![], None), (items(&[LEFTOVER]), Some(Msg::AppRuleNotKnownOne))] {
            let card = crate::core::Approval::new(1, Arc::new(wdc_core::plan::Plan::new(plan, 0)), false, None, false).card();
            let act = Act::for_plan(&card.plan, false);
            let [_, space, happens, undo] = facts(Lang::En, &card, &act);
            assert_eq!((space.answer.as_str(), space.detail.as_str()), ("0 GB", "Nothing leaves its place."));
            assert_eq!(happens.answer, "Nothing changes");
            assert_eq!(happens.detail, not_known.map_or("", |m| Lang::En.t(m)));
            assert_eq!(undo.answer, "Nothing to undo");
            // Only the title says that the plan is empty.
            let bar = bar(Lang::En, Density::Regular, &card, &act, None);
            assert!(!bar.notes.iter().any(|n| n.text.contains("empty")));
        }
    }

    #[test]
    fn the_sign_agrees_with_one_and_with_two_not_yet_shown() {
        let plan = wdc_core::plan::Plan::new(items(&[CACHE, PIP]), 0);
        for (purge_now, unseen) in [(false, 1), (false, 2), (true, 1), (true, 2)] {
            let mut card = crate::core::Approval::new(1, Arc::new(plan.clone()), purge_now, None, false).card();
            card.unseen = unseen;
            let sign = bar(Lang::PtBr, Density::Regular, &card, &Act::for_plan(&card.plan, purge_now), None).sign.expect("unseen");
            assert!(sign.starts_with(&format!("Falta ver {unseen} de 2 itens. ")), "{sign}");
        }
        // Two items in one row: the row is what is counted, and it is not called an item.
        let plan = wdc_core::plan::Plan::new(items(&[CACHE, CACHE]), 0);
        let card = crate::core::Approval::new(1, Arc::new(plan), false, None, false).card();
        let sign = bar(Lang::PtBr, Density::Regular, &card, &Act::for_plan(&card.plan, false), None).sign.expect("unseen");
        assert!(sign.starts_with("Falta ver a linha. "), "{sign}");
    }

    #[test]
    fn the_sign_speaks_of_the_items_moved_when_some_are_not_touched() {
        let plan = wdc_core::plan::Plan::new(items(&[CACHE, LEFTOVER]), 0);
        let card = crate::core::Approval::new(1, Arc::new(plan), false, None, false).card();
        let sign = bar(Lang::En, Density::Regular, &card, &Act::for_plan(&card.plan, false), None).sign.expect("unseen");
        assert!(sign.contains("2 of 2") && sign.contains("The item moved waits 7 days"), "{sign}");
        let mut one_left = card.clone();
        one_left.unseen = 1;
        let sign = bar(Lang::PtBr, Density::Regular, &one_left, &Act::for_plan(&card.plan, false), None).sign.expect("unseen");
        assert!(sign.contains("Falta ver 1 de 2 itens.") && sign.contains("O item movido espera 7 dias"), "{sign}");
        // With more than one that can move, the plural stands.
        let plan = wdc_core::plan::Plan::new(items(&[CACHE, CACHE, LEFTOVER]), 0);
        let card = crate::core::Approval::new(1, Arc::new(plan), false, None, false).card();
        let sign = bar(Lang::En, Density::Regular, &card, &Act::for_plan(&card.plan, false), None).sign.expect("unseen");
        assert!(sign.contains("The items moved wait 7 days"), "{sign}");
    }

    // With the built-in rules, everything that can be moved can also be deleted right away: a
    // deletion of some or none of the items is what another set of rules would give.
    fn move_of(items: usize) -> Act {
        Act::Move { items, bytes: 2, hash: "0".into() }
    }

    #[test]
    fn approve_waits_for_the_list_when_nothing_may_be_deleted_now() {
        let card = deletion();
        assert_eq!(card.unseen, 2);
        let bar = bar(Lang::En, Density::Regular, &card, &move_of(2), None);
        assert!(!bar.yes.enabled, "nothing is deleted now, and the list was not seen");
        assert_eq!(bar.yes.text, "Approve");
        assert_eq!(title(Lang::En, &card, &move_of(2)).1.as_deref(), Some(Lang::En.t(Msg::AppNoneDeletableNow)));
    }

    #[test]
    fn a_deletion_of_some_of_the_items_says_what_is_deleted_and_how_the_rest_returns() {
        let card = deletion();
        let act = Act::DeleteSome { delete: 1, items: 2, hash: "0".into(), freed: 1 };
        // The two sizes are the plan's own, of what is deleted now and of what only moves.
        assert_eq!(title(Lang::En, &card, &act).0, "Delete 2 B, move 0 B");
        let [_, freed, _, undo] = facts(Lang::En, &card, &act);
        assert!(freed.detail.ends_with(Lang::En.t(Msg::AppFreedRestLater)));
        assert_eq!(
            undo.detail,
            "1 item is deleted for good. The other one waits in the quarantine, where Restore puts it back, unless the program has created that folder again."
        );
        let act = Act::DeleteSome { delete: 1, items: 3, hash: "0".into(), freed: 1 };
        let [_, _, _, undo] = facts(Lang::PtBr, &card, &act);
        assert!(undo.detail.ends_with("a não ser que os programas já tenham criado as pastas de novo."), "{}", undo.detail);
    }

    #[test]
    fn the_smallest_window_has_nothing_over_the_answers_that_could_scroll() {
        let mut card = deletion();
        for (busy, hello) in [(false, false), (false, true), (true, true)] {
            (card.busy, card.hello) = (busy, hello);
            for unseen in [0, 2] {
                card.unseen = unseen;
                let tiny = bar(Lang::En, Density::Tiny, &card, &Act::for_plan(&card.plan, true), None);
                assert!(tiny.notes.is_empty());
                let stands = tiny.stand_in.first().map(|n| n.text.clone());
                let wanted = match (busy, hello) {
                    (true, _) => Some(Msg::AppHelloNow),
                    (false, false) if unseen == 0 => Some(Msg::AppNoHelloDelete),
                    _ => None,
                };
                assert_eq!(stands.as_deref(), wanted.map(|m| Lang::En.t(m)), "{busy} {hello} {unseen}");
            }
        }
    }
}
