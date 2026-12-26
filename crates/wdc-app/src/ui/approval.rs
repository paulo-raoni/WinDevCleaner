//! The approval request, drawn by the plan screen, and what it shares with the drafted plan: the
//! items, what was left out and the ring.
//!
//! The request, from the top: who asks and the time left; the act as the title; what leaves, what
//! it frees, what may happen and how to undo it; the items, each with its evidence; and the bar
//! with the two answers. Everything is in its place on the first frame: only the slice of the
//! ring travels.
//!
//! A small window shows fewer things, not the same things smaller: a row for each answer instead
//! of its card, what else the cards say under "Details" at the end of the list and, in the
//! smallest, the title and one line about undoing above one list that holds everything else.

use std::borrow::Borrow;
use std::cell::Cell;
use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Rect, Stroke, StrokeKind};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::{NotIncluded, Plan, PlanItem};
use wdc_core::rules::{Class, Rule};

use super::decide::{self, Answer, Bar, Header, Note, Out, Scroll, Spill, Tone};
use super::kit::disk::{self, Ring, Slice};
use super::kit::palette::Tint;
use super::kit::widgets::{cap_middle, Kind};
use super::kit::{motion, text::code, Density, Icon, Palette, Text};
use super::plan::Rows;
use super::shared::{class_of, clock_text, rule_of};
use crate::core::act::{actable, acts_on, deletes_now, sum, Act};
use crate::core::notice::{shown_name, shown_path};
use crate::core::{AppCore, Card, Snapshot};

/// The width of the ring's column, and the least area that has one.
pub(super) const RING: f32 = 340.0;
pub(super) const RING_FROM: egui::Vec2 = egui::Vec2::new(900.0, 480.0);
/// The seconds the slice travels.
pub(super) const TRAVEL: f64 = 0.5;

/// The open request, in all of `area`.
#[allow(unused_mut, unused_assignments)]
pub(super) fn request(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, scroll: &mut Scroll, a: Card, area: Rect) {
    let window = ui.ctx().viewport_rect().size();
    let d = Density::of(window.x, window.y);
    let act = a.act.clone();
    let mut column = area;
    if area.width() >= RING_FROM.x && area.height() >= RING_FROM.y && actable(&a.plan).next().is_some() {
        let stage = Rect::from_min_size(area.min, vec2(RING, area.height()));
        column.min.x = stage.right() + 28.0;
        ring(ui, lang, core, &a, &act, stage);
    }

    // Whether the who line of a compact window cut its sentence.
    let cut = Cell::new(false);
    // The strip names the client that asks: the smallest window says it once.
    let named = a.agent.is_some() && core.control.state().client == a.agent;
    let header = header(ui, lang, d, &a, &act, column.width(), &cut);
    let wait = core.click_wait(a.id);
    let bar = bar(lang, d, &a, &act, wait);
    let mut rows: Rows = Vec::new();
    let out = decide::screen(ui, ("request", a.id), column, scroll, bar, Some(header), |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
        match d {
            Density::Regular => cards(ui, lang, d, &a, &act),
            Density::Compact => {}
            Density::Tiny => first_in_the_list(ui, lang, core, &a, &act, named),
        }
        items(ui, lang, d, &a.plan, Msg::AppWholePlan, &mut rows);
        left_out(ui, lang, d, &a.snapshot.left_out);
        if d != Density::Regular {
            let who = match d {
                Density::Tiny => named,
                _ => cut.get(),
            };
            details(ui, lang, d, &a, &act, who);
        }
        // Their whole texts are the last paragraphs of Details: nothing old stands above the items.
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
        if clear && core.rows_shown(a.id, &rows, out.visible) {
            // The bar is laid out before the list: one more frame for the new count.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(1));
        }
    }
}

/// The sign of a small window: its words, and today's whole sentence is its name. The smallest
/// window without Windows Hello says here that the click approves, where it can. The second text
/// is what is written where the first, which says "in the plan", does not fit on one line.
fn short_sign(lang: Lang, density: Density, a: &Card, deletes: bool) -> (String, Option<String>) {
    let tiny = density == Density::Tiny;
    // Where the title counts fewer than the plan holds, the sign says which it counts.
    let of_the_plan = a.total > 1 && a.total != actable(&a.plan).count();
    let count = match a.total {
        1 => lang.t(Msg::AppSignItem).to_string(),
        total => {
            let msg = match (of_the_plan, tiny) {
                (false, false) => Msg::AppSignItems,
                (false, true) => Msg::AppSignItemsTiny,
                (true, false) => Msg::AppSignItemsPlan,
                (true, true) => Msg::AppSignItemsPlanTiny,
            };
            lang.fmt(msg, &[("n", &a.unseen.to_string()), ("m", &total.to_string())])
        }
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
    (say(then), shorter.filter(|_| of_the_plan).map(say))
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
        // The only item of the plan, the last one of several not yet shown, or several.
        // With one item that can move among several, what follows speaks of that one.
        let moved = match actable(&a.plan).count() {
            1 => [Msg::AppUnseenMoveOne, Msg::AppUnseenMoveOfOneLast, Msg::AppUnseenMoveOfOne],
            _ => [Msg::AppUnseenMoveOne, Msg::AppUnseenMoveLast, Msg::AppUnseenMove],
        };
        let msg = match (a.purge_now, deletes) {
            (false, _) => moved,
            (true, false) => [Msg::AppUnseenDeleteOne, Msg::AppUnseenDeleteLast, Msg::AppUnseenDelete],
            (true, true) => [Msg::AppUnseenDeleteForGoodOne, Msg::AppUnseenDeleteForGoodLast, Msg::AppUnseenDeleteForGood],
        }[match (a.total, a.unseen) {
            (1, _) => 0,
            (_, 1) => 1,
            _ => 2,
        }];
        lang.fmt(msg, &[("n", &a.unseen.to_string()), ("m", &a.total.to_string())])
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
    } else if a.hello {
        if !small {
            notes.push(note(lang.fmt(Msg::AppHelloWillShow, &[("act", &act.text(lang))]), Icon::Face, Tone::Plain));
        }
    } else {
        let msg = match (small, deletes) {
            (false, false) => Msg::AppClickApproves,
            (false, true) => Msg::AppClickApprovesDelete,
            (true, false) => Msg::AppNoHelloClick,
            (true, true) => Msg::AppNoHelloDelete,
        };
        click = Some(note(lang.t(msg).into(), Icon::Info, Tone::Plain));
    }
    // The smallest window has no room over the answers: what must be said takes the sign's
    // place, and the line without Windows Hello only once the sign has nothing to say. An error
    // there leaves that line its own.
    let mut stand_in = Vec::new();
    let mut fixed = None;
    if density == Density::Tiny {
        if !notes.is_empty() {
            stand_in.extend(notes.drain(..1));
            stand_in.extend(click);
        } else if sign.is_none() {
            stand_in.extend(click);
        }
        notes.clear();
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

/// The act as the title, and what it needs said under it.
fn title(lang: Lang, a: &Card, act: &Act) -> (String, Option<String>) {
    if a.plan.items.is_empty() {
        return (lang.t(Msg::AppTitleEmpty).into(), None);
    }
    match act {
        Act::Move { items: 0, .. } => (lang.t(Msg::AppTitleNothing).into(), None),
        Act::Delete { items: 1, .. } => (lang.t(Msg::AppTitleDeleteOne).into(), None),
        Act::Delete { items, .. } => (lang.fmt(Msg::AppTitleDelete, &[("n", &items.to_string())]), None),
        Act::DeleteSome { delete, items, .. } => (
            lang.fmt(Msg::AppTitleDeleteSome, &[("d", &delete.to_string()), ("n", &items.to_string())]),
            Some(counted(lang, items - delete, Msg::AppRestMovesOne, Msg::AppRestMoves)),
        ),
        _ => (
            match actable(&a.plan).count() {
                1 => lang.t(Msg::AppTitleMoveOne).into(),
                n => lang.fmt(Msg::AppTitleMove, &[("n", &n.to_string())]),
            },
            a.purge_now.then(|| lang.t(Msg::AppNoneDeletableNow).to_string()),
        ),
    }
}

/// Where, from the left edge, the icons of the rows of a small window are centred and their
/// words start.
const ICON_AT: f32 = 8.0;
const TEXT_AT: f32 = 22.0;
/// The height of a row of a small window, and of the smallest one's key line.
const ROW: f32 = 19.0;
const KEY_LINE: f32 = 17.0;
/// The least the list keeps under a small window's header with all its rows.
const LEAST_UNDER_ROWS: f32 = 72.0;

/// What stands above the list. Regular: the who line, the title and what the title needs said
/// under it. Compact: the who line, the title and the rows, of which the second and third go
/// into the list where it would be too low. Tiny: the title and the key line alone.
fn header<'a>(ui: &egui::Ui, lang: Lang, d: Density, a: &'a Card, act: &Act, width: f32, cut: &'a Cell<bool>) -> Header<'a> {
    let deletes = !matches!(act, Act::Move { .. });
    let (mut title, mut extra) = title(lang, a, act);
    if d != Density::Regular {
        // The rows say what the sentence under the title would.
        extra = None;
        if title == lang.t(Msg::AppTitleNothing) {
            title = lang.t(Msg::AppRowTitleNothing).into();
        }
    }
    let who_height = d.pick(28.0, 20.0, 16.0);
    let icon = d.pick(30.0, 22.0, 18.0);
    // As wide as the cards and the answers: they share both edges.
    let inner = width;
    // The smallest window gives up the icon before it gives the title a second line.
    let one_line = ui.painter().layout_no_wrap(title.clone(), Text::Title.font(d), Color32::PLACEHOLDER).size().x;
    let marked = d != Density::Tiny || one_line <= inner - icon - 10.0;
    let beside = if marked { icon + 10.0 } else { 0.0 };
    let title_height = decide::height_of(ui, &title, Text::Title.font(d), inner - beside).max(if marked { icon } else { 0.0 });
    let extra_height = extra.as_ref().map_or(0.0, |e| decide::height_of(ui, e, Text::Small.font(d), inner) + 2.0);
    let (before, after) = (d.pick(4.0, 2.0, 1.0), d.pick(12.0, 4.0, 2.0));
    let p = Palette::of(ui);
    let rows = (d == Density::Compact).then(|| rows(lang, &p, a, act));
    let (undo, space, happens, exception) = match rows {
        Some([undo, space, happens, exception]) => (undo, space, happens, exception),
        None => (None, None, None, None),
    };
    let spilled = [&space, &happens].iter().filter(|r| r.is_some()).count() as f32 * ROW;
    let kept = [&undo, &exception].iter().filter(|r| r.is_some()).count() as f32 * ROW;
    let key = (d == Density::Tiny).then(|| key_line(lang, &p, a, act));
    let top = if d == Density::Tiny { 0.0 } else { who_height };
    let below = match d {
        Density::Regular => 0.0,
        Density::Compact => kept + spilled + 2.0,
        Density::Tiny => KEY_LINE,
    };
    let height = top + before + title_height + extra_height + after + below;
    let least = match d {
        Density::Regular => 80.0,
        Density::Compact => LEAST_UNDER_ROWS,
        // Fixed, however low the list.
        Density::Tiny => f32::MIN,
    };
    let spill = (d == Density::Compact).then(|| {
        let (space, happens) = (space.clone(), happens.clone());
        Spill {
            height: spilled,
            draw: Box::new(move |ui: &mut egui::Ui| {
                for row in space.iter().chain(&happens) {
                    short_row(ui, lang, d, row);
                }
            }),
        }
    });
    Header {
        height,
        least,
        spill,
        draw: Box::new(move |ui, all| {
            let p = Palette::of(ui);
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            if d != Density::Tiny {
                let room = vec2(inner, who_height);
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
                    let level = r.top() + cap_middle(ui.painter(), Text::Title.font(d));
                    mark.paint(ui.painter(), pos2(r.center().x, level), icon, colour);
                    ui.add_space(2.0);
                }
                ui.add(egui::Label::new(Text::Title.rich(d, &title).color(p.text)).wrap());
            });
            if let Some(e) = &extra {
                ui.add_space(2.0);
                ui.add(egui::Label::new(Text::Small.rich(d, e).color(p.text_2)).wrap());
            }
            ui.add_space(after);
            for row in undo.iter().chain(space.iter().filter(|_| all)).chain(happens.iter().filter(|_| all)).chain(&exception) {
                short_row(ui, lang, d, row);
            }
            if let Some(key) = &key {
                draw_key_line(ui, lang, d, key, a.left_secs);
            }
        }),
    }
}

/// Who asks, and on the right the time left; in a full-size window the plan too.
fn who(ui: &mut egui::Ui, lang: Lang, d: Density, a: &Card, cut: &Cell<bool>) {
    let p = Palette::of(ui);
    let time = |ui: &mut egui::Ui, text: Text, value: String, colour| ui.label(text.rich(d, value).color(colour));
    if d == Density::Regular {
        time(ui, Text::Small, lang.t(Msg::AppTimeToDecide).into(), p.text_2);
    }
    let left = time(ui, Text::Figure, clock_text(a.left_secs), p.text);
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

/// Who asks: its icon and the sentence; in a full-size window the plan after it, where it fits.
/// Returns whether the sentence was wider than the room for it.
fn who_asks(ui: &mut egui::Ui, lang: Lang, d: Density, a: &Card) -> bool {
    let p = Palette::of(ui);
    // In a small window the words start where the rows' do.
    if d != Density::Regular {
        ui.spacing_mut().item_spacing.x = TEXT_AT - 16.0;
    }
    let (slot, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
    let mark = if a.agent.is_some() { Icon::Plug } else { Icon::Person };
    let (text, name) = who_sentence(lang, a);
    let size = Text::Heading.font(d).size;
    let format = |strong: bool| {
        let weight = if strong { Text::Heading } else { Text::Body };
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
    let hash = lang.fmt(Msg::AppPlanHash, &[("hash", a.plan.short_hash())]);
    let font = Text::Small.font(d);
    let hash_width = ui.painter().layout_no_wrap(hash.clone(), font, Color32::PLACEHOLDER).size().x;
    // Where the sentence would be cut, the plan is left to what Windows Hello shows.
    let whole = ui.painter().layout_job(job.clone()).size().x;
    let show_hash = d == Density::Regular && whole + hash_width + 8.0 <= ui.available_width();
    let wider = whole > ui.available_width();
    let label = egui::Label::new(job);
    // In the list it wraps; no tooltip may lie over the list of a small window.
    let sentence = ui.add(match d {
        Density::Regular => label.truncate(),
        Density::Compact => label.truncate().show_tooltip_when_elided(false),
        Density::Tiny => label.wrap(),
    });
    let level = sentence.rect.top() + cap_middle(ui.painter(), Text::Heading.font(d));
    mark.paint(ui.painter(), pos2(slot.center().x, level), 16.0, p.text_2);
    if show_hash {
        ui.label(Text::Small.rich(d, hash).color(p.text_3));
    }
    wider
}

/// One line about the request in a small window: an icon, what counts in the weight of a figure
/// and what may shorten after it.
#[derive(Clone)]
struct Row {
    icon: Icon,
    /// The colour of the icon and of the bold part.
    ink: (Color32, Color32),
    bold: String,
    rest: Option<String>,
    /// The label of the full-size card that says it at length.
    label: Msg,
}

/// The rows: how to undo, the space, what may happen and, for an exception only, what is not
/// done as asked.
fn rows(lang: Lang, p: &Palette, a: &Card, act: &Act) -> [Option<Row>; 4] {
    let items = actable(&a.plan).count();
    let [_, _, happens, _] = facts(lang, p, a, act);
    let row = |icon, ink, bold: String, rest: Option<String>, label| Some(Row { icon, ink, bold, rest, label });
    let (plain, red) = ((p.text_2, p.text), (p.red, p.red));
    let text = |msg: Msg| lang.t(msg).to_string();
    let undo = match act {
        _ if items == 0 => row(Icon::Undo, plain, text(Msg::AppUndoNothing), None, Msg::AppCardUndo),
        Act::Delete { .. } => row(Icon::Warning, red, text(Msg::AppRowUndoNone), None, Msg::AppCardUndo),
        Act::DeleteSome { delete, items, .. } => row(
            Icon::Warning,
            red,
            lang.fmt(Msg::AppRowUndoSome, &[("d", &delete.to_string()), ("n", &items.to_string())]),
            Some(text(if items - delete == 1 { Msg::AppRowUndoSomeRestOne } else { Msg::AppRowUndoSomeRest })),
            Msg::AppCardUndo,
        ),
        _ => row(Icon::Undo, (p.teal, p.teal), text(Msg::AppRowRestorable), Some(text(Msg::AppRowRestorableHow)), Msg::AppCardUndo),
    };
    let space = match act {
        _ if items == 0 => None,
        Act::Delete { freed, .. } | Act::DeleteSome { freed, .. } => {
            let bold = lang.fmt(Msg::AppRowFreedUpTo, &[("size", &fmt::bytes(lang, *freed))]);
            row(Icon::Trash, (p.red, p.text), bold, None, Msg::AppCardSpace)
        }
        _ => {
            let size = fmt::bytes(lang, sum(actable(&a.plan).map(|i| i.expected_freed_bytes)));
            let rest = lang.fmt(Msg::AppRowFreedLater, &[("size", &size)]);
            row(Icon::Disk, plain, text(Msg::AppRowFreedNone), Some(rest), Msg::AppCardSpace)
        }
    };
    let happens = (items > 0).then_some(Row { icon: Icon::Info, ink: plain, bold: happens.answer, rest: None, label: Msg::AppCardHappens });
    let amber = (p.amber, p.amber);
    let kept = a.plan.items.len() - items;
    let exception = if a.purge_now && items > 0 && matches!(act, Act::Move { .. }) {
        row(Icon::Alert, amber, text(Msg::AppRowNoneNow), Some(text(Msg::AppRowAllMove)), Msg::AppCardLeaves)
    } else {
        match kept {
            0 => None,
            1 => row(Icon::Alert, amber, text(Msg::AppRowNotTouchedOne), Some(text(Msg::AppRowSeeListOne)), Msg::AppCardLeaves),
            n => {
                let bold = lang.fmt(Msg::AppRowNotTouched, &[("n", &n.to_string())]);
                row(Icon::Alert, amber, bold, Some(text(Msg::AppRowSeeList)), Msg::AppCardLeaves)
            }
        }
    };
    [undo, space, happens, exception]
}

/// A row, one line without a box. It is one thing with one name; the part that may shorten has
/// no tooltip, which would lie over the list.
fn short_row(ui: &mut egui::Ui, lang: Lang, d: Density, row: &Row) {
    let p = Palette::of(ui);
    let width = ui.available_width();
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), egui::Sense::hover());
    ui.spacing_mut().item_spacing.y = spacing;
    let bold = ui.painter().layout_no_wrap(row.bold.clone(), Text::Figure.font(d), row.ink.1);
    let top = (rect.center().y - bold.size().y / 2.0).round();
    let level = top + cap_middle(ui.painter(), Text::Figure.font(d));
    row.icon.paint(ui.painter(), pos2(rect.left() + ICON_AT, level), 14.0, row.ink.0);
    let left = rect.left() + TEXT_AT;
    // The space before the dot is the one after it: both are of the regular part.
    let after = left + bold.size().x;
    ui.painter().galley(pos2(left, top), bold, row.ink.1);
    if let Some(rest) = &row.rest {
        let mut job = egui::text::LayoutJob::simple_singleline(format!(" \u{b7} {rest}"), Text::Small.font(d), p.text_2);
        job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - after).max(0.0));
        let rest = ui.painter().layout_job(job);
        ui.painter().galley(pos2(after, level - cap_middle(ui.painter(), Text::Small.font(d))), rest, p.text_2);
    }
    let rest = row.rest.as_ref().map_or_else(String::new, |r| format!(" \u{b7} {r}"));
    let name = format!("{}: {}{rest}", lang.t(row.label), row.bold);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &name));
}

/// The smallest window's one line about the request: the icon and colour of the undo row.
struct Key {
    icon: Icon,
    ink: (Color32, Color32),
    text: String,
}

fn key_line(lang: Lang, p: &Palette, a: &Card, act: &Act) -> Key {
    let [undo, ..] = rows(lang, p, a, act);
    let undo = undo.expect("the undo row is always there");
    let items = actable(&a.plan).count();
    let text = match act {
        _ if items == 0 => undo.bold,
        Act::Delete { freed, .. } => lang.fmt(Msg::AppKeyDelete, &[("size", &fmt::bytes(lang, *freed))]),
        Act::DeleteSome { .. } => undo.bold,
        _ => lang.t(Msg::AppKeyMove).into(),
    };
    Key { icon: undo.icon, ink: undo.ink, text }
}

/// The key line, never cut, and at its right the clock and the time left.
fn draw_key_line(ui: &mut egui::Ui, lang: Lang, d: Density, key: &Key, secs: u64) {
    let p = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), KEY_LINE), egui::Sense::hover());
    let text = ui.painter().layout_no_wrap(key.text.clone(), Text::Strong.font(d), key.ink.1);
    let top = (rect.center().y - text.size().y / 2.0).round();
    let level = top + cap_middle(ui.painter(), Text::Strong.font(d));
    key.icon.paint(ui.painter(), pos2(rect.left() + ICON_AT, level), 13.0, key.ink.0);
    let at = egui::Rect::from_min_size(pos2(rect.left() + TEXT_AT, top), text.size());
    ui.painter().galley(at.min, text, key.ink.1);
    let time = ui.painter().layout_no_wrap(clock_text(secs), Text::Strong.font(d), p.text);
    let clock = egui::Rect::from_min_size(pos2(rect.right() - time.size().x, top), time.size());
    Icon::Clock.paint(ui.painter(), pos2(clock.left() - 9.0, level), 13.0, p.text_2);
    ui.painter().galley(clock.min, time, p.text);
    for (at, id, name) in [(at, "key-line", key.text.clone()), (clock, "time-left", time_left(lang, secs))] {
        let response = ui.interact(at, ui.unique_id().with(id), egui::Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &name));
    }
}

/// What the smallest window's list begins with: what the notices say, an error that the sign's
/// place cuts, who asks where the strip does not say it and the rows the key line does not say.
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
        if n == 0 && !decide::stand_in_cuts(ui, d, &bar.stand_in, ui.available_width()) {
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
        // As high as the rows under it, and as close.
        let spacing = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        let room = vec2(ui.available_width(), ROW);
        ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_size(room);
            who_asks(ui, lang, d, a);
        });
        ui.spacing_mut().item_spacing.y = spacing;
    }
    let [_, space, happens, exception] = rows(lang, &p, a, act);
    // The key line says a deletion's space whole, and that a move frees nothing now.
    let space = space.filter(|_| !matches!(act, Act::Delete { .. })).map(|row| match act {
        Act::Move { .. } => {
            let size = fmt::bytes(lang, sum(actable(&a.plan).map(|i| i.expected_freed_bytes)));
            Row { bold: lang.fmt(Msg::AppRowFreedLaterAlone, &[("size", &size)]), rest: None, ..row }
        }
        _ => row,
    });
    for row in exception.iter().chain(&happens).chain(&space) {
        short_row(ui, lang, d, row);
    }
}

/// What the first view of a small window does not say, in the full-size cards' own sentences,
/// each led by its card's label; then what Windows Hello will show, or else the plan.
fn details(ui: &mut egui::Ui, lang: Lang, d: Density, a: &Card, act: &Act, who: bool) {
    let p = Palette::of(ui);
    ui.add_space(8.0);
    separator(ui, p.border);
    ui.add_space(4.0);
    ui.label(Text::Heading.rich(d, lang.t(Msg::AppDetails)).color(p.text));
    let paragraph = |ui: &mut egui::Ui, label: Option<Msg>, text: &str| {
        let mut job = egui::text::LayoutJob::default();
        if let Some(label) = label {
            let lead = egui::TextFormat { font_id: Text::Strong.font(d), color: p.text, valign: egui::Align::Center, ..Default::default() };
            job.append(&format!("{}: ", lang.t(label)), 0.0, lead);
        }
        let body = code(text, Text::Small.font(d), p.text_2);
        for section in &body.sections {
            job.append(&body.text[section.byte_range.start.0..section.byte_range.end.0], 0.0, section.format.clone());
        }
        ui.add(egui::Label::new(job).wrap());
    };
    // Where the first view does not say it whole.
    if who {
        paragraph(ui, None, &who_sentence(lang, a).0);
    }
    for fact in facts(lang, &p, a, act) {
        if !fact.detail.is_empty() {
            paragraph(ui, Some(fact.label), &fact.detail);
        }
    }
    let moves = matches!(act, Act::Move { items, .. } if *items > 0);
    if moves {
        paragraph(ui, None, lang.t(Msg::AppDetailsSevenDays));
    }
    let asks = a.hello && actable(&a.plan).next().is_some();
    let last = if asks {
        lang.fmt(Msg::AppHelloWillShow, &[("act", &act.text(lang))])
    } else {
        lang.fmt(Msg::AppDetailsPlan, &[("hash", a.plan.short_hash())])
    };
    paragraph(ui, None, &last);
}

/// One of the four answers about the request.
struct Fact {
    icon: Icon,
    label: Msg,
    answer: String,
    detail: String,
    /// The most lines of the detail; the whole text is then elsewhere.
    lines: usize,
    tint: Option<(Tint, Color32)>,
    edge: f32,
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
fn happens<I: Borrow<PlanItem>>(lang: Lang, items: &[I]) -> (String, String, usize) {
    let rules: Vec<Option<&Rule>> = items.iter().map(|i| rule_of(&i.borrow().rule_id)).collect();
    let unknown = rules.iter().filter(|r| r.is_none()).count();
    if unknown > 0 {
        let mut detail = counted(lang, unknown, Msg::AppRuleNotKnownOne, Msg::AppRuleNotKnown);
        if unknown < items.len() {
            detail = format!("{detail} {}", lang.t(Msg::AppCostInList));
        }
        return (counted(lang, unknown, Msg::AppHappensUnknownOne, Msg::AppHappensUnknown), detail, usize::MAX);
    }
    let class = rules.first().copied().flatten().map(|r| r.class).filter(|&c| rules.iter().flatten().all(|r| r.class == c));
    let in_list = || lang.t(Msg::AppCostInList).to_string();
    match (class, rules.first().copied().flatten()) {
        // One rule: its own words on the cost.
        (Some(c), Some(first)) if rules.iter().flatten().all(|r| r.id == first.id) => (lang.t(class_happens(c)).into(), first.cost(lang).into(), 3),
        (Some(c), _) => (lang.t(class_happens(c)).into(), in_list(), usize::MAX),
        (None, _) => (lang.t(Msg::AppHappensSeveral).into(), in_list(), usize::MAX),
    }
}

fn facts(lang: Lang, p: &Palette, a: &Card, act: &Act) -> [Fact; 4] {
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
    let plain = |icon, label, answer: String, detail: String| Fact { icon, label, answer, detail, lines: usize::MAX, tint: None, edge: 1.0 };
    // Where nothing can be moved, nothing is freed, changes or has to be undone. A rule this
    // version does not know is still said to be unknown.
    if items.is_empty() {
        let why = match unknown {
            0 => String::new(),
            n => counted(lang, n, Msg::AppRuleNotKnownOne, Msg::AppRuleNotKnown),
        };
        return [
            plain(Icon::List, Msg::AppCardLeaves, how_many, leaves),
            plain(Icon::Disk, Msg::AppCardSpace, lang.t(Msg::AppFreedNothing).into(), lang.t(Msg::AppFreedNothingDetail).into()),
            plain(Icon::Info, Msg::AppCardHappens, lang.t(Msg::AppHappensNothing).into(), why),
            plain(Icon::Undo, Msg::AppCardUndo, lang.t(Msg::AppUndoNothing).into(), String::new()),
        ];
    }
    let (happens, cost, lines) = happens(lang, &items);
    let red = Some((p.red_card, p.red));
    let (undo, how, tint, edge) = match act {
        Act::Delete { .. } => (lang.t(Msg::AppUndoNone), lang.t(Msg::AppUndoNoneDetail).to_string(), red, 2.0),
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
            red,
            2.0,
        ),
        _ => (lang.t(Msg::AppUndoMove), lang.t(Msg::AppUndoMoveDetail).to_string(), Some((p.teal_card, p.teal)), 1.0),
    };
    let deletes = !matches!(act, Act::Move { .. });
    [
        plain(Icon::List, Msg::AppCardLeaves, how_many, leaves),
        Fact {
            tint: red.filter(|_| deletes),
            edge: if deletes { 2.0 } else { 1.0 },
            ..plain(if deletes { Icon::Trash } else { Icon::Disk }, Msg::AppCardSpace, freed, when)
        },
        Fact { lines, ..plain(Icon::Info, Msg::AppCardHappens, happens, cost) },
        Fact { tint, edge, ..plain(if deletes { Icon::Warning } else { Icon::Undo }, Msg::AppCardUndo, undo.into(), how) },
    ]
}

fn galley(ui: &egui::Ui, text: &str, font: egui::FontId, colour: Color32, width: f32, lines: usize) -> Arc<egui::Galley> {
    let mut job = code(text, font, colour);
    job.wrap.max_width = width;
    job.wrap.max_rows = lines;
    ui.painter().layout_job(job)
}

/// A label at the left edge of `rect`, leaving the cursor where it is; `Ui::put` would centre it.
fn put_left(ui: &mut egui::Ui, rect: Rect, label: egui::Label) {
    ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min))).add(label);
}

/// The four answers, two by two.
fn cards(ui: &mut egui::Ui, lang: Lang, d: Density, a: &Card, act: &Act) {
    let p = Palette::of(ui);
    let facts = facts(lang, &p, a, act);
    let gap = d.pick(12.0, 6.0, 4.0);
    let pad = d.pick(vec2(14.0, 10.0), vec2(8.0, 5.0), vec2(6.0, 4.0));
    let across = if ui.available_width() >= 420.0 { 2 } else { 1 };
    let width = ((ui.available_width() - gap * (across as f32 - 1.0)) / across as f32).floor();
    let inner = width - 2.0 * pad.x;
    let label_height = d.pick(18.0, 15.0, 14.0);
    for row in facts.chunks(across) {
        let laid: Vec<_> = row
            .iter()
            .map(|f| {
                let answer = galley(ui, &f.answer, Text::Figure.font(d), p.text, inner, usize::MAX);
                let detail = galley(ui, &f.detail, Text::Small.font(d), p.text_2, inner, f.lines);
                (answer, detail)
            })
            .collect();
        let height = laid.iter().map(|(a, t)| a.size().y + t.size().y).fold(0.0, f32::max) + label_height + 2.0 * pad.y + 4.0;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height.ceil()), egui::Sense::hover());
        for (i, (f, (answer, detail))) in row.iter().zip(laid).enumerate() {
            let mut card = Rect::from_min_size(pos2(rect.left() + i as f32 * (width + gap), rect.top()), vec2(width, height.ceil()));
            // The last one of a row ends where the list does.
            if i + 1 == across {
                card.max.x = rect.right();
            }
            let (fill, edge) = f.tint.map_or((p.card, p.border), |(t, _)| (t.fill, t.edge));
            let radius = d.pick(12.0, 8.0, 6.0);
            ui.painter().rect(card, radius, fill, Stroke::new(f.edge, edge), StrokeKind::Inside);
            let mut at = card.min + pad;
            let own = f.tint.map_or(p.text_3, |(_, c)| c);
            f.icon.paint(ui.painter(), pos2(at.x + 7.0, at.y + cap_middle(ui.painter(), Text::Small.font(d))), 14.0, own);
            let label = Rect::from_min_size(pos2(at.x + 20.0, at.y), vec2(inner - 20.0, label_height));
            put_left(ui, label, egui::Label::new(Text::Small.rich(d, lang.t(f.label)).color(p.text_3)).truncate());
            at.y += label_height + 2.0;
            for g in [answer, detail] {
                let r = Rect::from_min_size(at, vec2(inner, g.size().y));
                put_left(ui, r, egui::Label::new(g));
                at.y = r.bottom() + 2.0;
            }
        }
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
}

/// Under this width an item's class goes under its name.
const COLUMNS_FROM: f32 = 460.0;
/// Between the columns of an item.
const COLUMN_GAP: f32 = 16.0;

/// What an item's row says of its class.
fn class_text(lang: Lang, i: &PlanItem) -> &'static str {
    class_of(i).map_or_else(|| lang.t(Msg::AppClassNotKnown), |c| c.text(lang))
}

/// The widths of the class and size columns: the widest of each in the plan.
fn columns(ui: &egui::Ui, lang: Lang, d: Density, items: &[PlanItem]) -> (f32, f32) {
    let width = |text: String, font: Text| ui.painter().layout_no_wrap(text, font.font(d), Color32::PLACEHOLDER).size().x.ceil();
    items.iter().fold((0.0, 0.0), |(class, size), i| {
        (width(class_text(lang, i).to_string(), Text::Small).max(class), width(fmt::bytes(lang, i.bytes_on_disk), Text::Strong).max(size))
    })
}

/// The first row of an item: its name, and its class and size in their columns. Returns all of it.
fn head(ui: &mut egui::Ui, lang: Lang, d: Density, (name, i): (&str, &PlanItem), (class_column, size_column): (f32, f32)) -> egui::Response {
    let p = Palette::of(ui);
    let width = ui.available_width();
    let wide = width >= COLUMNS_FROM;
    let taken = size_column + COLUMN_GAP + if wide { class_column + COLUMN_GAP } else { 0.0 };
    let lay = |text: &str, font: Text, colour, width: f32| ui.painter().layout(text.to_string(), font.font(d), colour, width.max(1.0));
    let name = lay(name, Text::Strong, p.text, width - taken);
    let class = lay(class_text(lang, i), Text::Small, p.text_3, if wide { class_column + 1.0 } else { width - taken });
    let size = lay(&fmt::bytes(lang, i.bytes_on_disk), Text::Strong, p.text, size_column + 1.0);
    // Beside the name, the class is level with its letters; else it is under it.
    let drop = if wide { cap_middle(ui.painter(), Text::Strong.font(d)) - cap_middle(ui.painter(), Text::Small.font(d)) } else { name.size().y };
    let height = name.size().y.max(drop + class.size().y).max(size.size().y);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height.ceil()), egui::Sense::hover());
    let right = rect.right() - size_column - COLUMN_GAP;
    let places = [
        rect.min,
        pos2(if wide { right - class.size().x } else { rect.left() }, rect.top() + drop),
        pos2(rect.right() - size.size().x, rect.top()),
    ];
    for (at, galley) in places.into_iter().zip([name, class, size]) {
        put_left(ui, Rect::from_min_size(at, galley.size()), egui::Label::new(galley));
    }
    response
}

/// Every item, its evidence open, under a heading with what `whole` says of the answer. The rows
/// reported as shown are the name, class and size, the path, and for a known rule its evidence and
/// its cost.
pub(super) fn items(ui: &mut egui::Ui, lang: Lang, d: Density, plan: &Plan, whole: Msg, rows: &mut Rows) {
    let p = Palette::of(ui);
    // The smallest window's request has the heading alone, its name saying the rest, and close
    // under the rows, so that the first item shows with it.
    let close = d == Density::Tiny && whole == Msg::AppWholePlan;
    if close {
        ui.add_space(2.0);
        let heading = ui.label(Text::Heading.rich(d, lang.t(Msg::AppItemsHeading)).color(p.text));
        let name = format!("{}. {}", lang.t(Msg::AppItemsHeading), lang.t(whole));
        heading.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &name));
    } else {
        ui.add_space(d.pick(4.0, 2.0, 1.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(Text::Heading.rich(d, lang.t(Msg::AppItemsHeading)).color(p.text));
            ui.add_space(8.0);
            ui.label(Text::Small.rich(d, lang.t(whole)).color(p.text_2));
        });
    }
    let widths = columns(ui, lang, d, &plan.items);
    for (n, i) in plan.items.iter().enumerate() {
        let first = close && n == 0;
        if !first {
            ui.add_space(d.pick(6.0, 4.0, 3.0));
        }
        separator(ui, p.border);
        if !first {
            ui.add_space(d.pick(4.0, 2.0, 1.0));
        }
        let rule = rule_of(&i.rule_id);
        let name = rule.map(|r| r.title(lang).to_string()).unwrap_or_else(|| lang.fmt(Msg::AppRuleUnknown, &[("rule", &shown_path(&i.rule_id))]));
        let mut row = |index: usize, response: egui::Response| rows.push((n, index, response.rect));
        row(0, head(ui, lang, d, (&name, i), widths));
        let mut path = ui.label(Text::Mono.rich(d, shown_path(&i.path)).color(p.text_2));
        if !acts_on(&i.rule_id) {
            // Read with the path: the two are one row.
            let msg = if rule.is_some() { Msg::AppItemCannotAct } else { Msg::AppItemNotTouched };
            path.rect = path.rect.union(ui.label(Text::Small.rich(d, lang.t(msg)).color(p.amber)).rect);
        }
        row(1, path);
        if let Some(r) = rule {
            let text = |ui: &mut egui::Ui, msg: Msg, text: &str, colour| {
                ui.add(egui::Label::new(code(&lang.fmt(msg, &[("text", text)]), Text::Small.font(d), colour)).wrap())
            };
            row(2, text(ui, Msg::ExplainEvidence, r.evidence(lang), p.text_2));
            row(3, text(ui, Msg::ExplainCost, r.cost(lang), p.text_3));
        }
    }
}

fn separator(ui: &mut egui::Ui, colour: Color32) {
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
    separator(ui, p.border);
    ui.add_space(4.0);
    ui.label(Text::Heading.rich(d, lang.t(Msg::AppLeftOut)).color(p.text));
    for n in left_out {
        let why: Vec<String> = n.why_not.iter().map(|w| w.text(lang)).collect();
        ui.add_space(2.0);
        ui.label(Text::Mono.rich(d, shown_path(&n.path)).color(p.text_2));
        ui.label(Text::Small.rich(d, shown_path(&why.join("; "))).color(p.text_3));
    }
}

/// The ring and its caption, in the middle of `stage`.
fn ring(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, a: &Card, act: &Act, stage: Rect) {
    let (data, caption, scope) = ring_of(lang, &a.plan, a.purge_now, &a.snapshot, act);
    let moves = !data.parts.is_empty();
    let travel = if moves { motion::progress(ui, egui::Id::unique(("ring", a.id)), core.platform.read().motion(), TRAVEL) } else { 0.0 };
    self::stage(ui, &data, caption, scope, travel, stage);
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
    // Deleting, the figure of the card: what is expected to be freed.
    let up_to = |freed: u64| lang.fmt(Msg::AppFreedUpTo, &[("size", &fmt::bytes(lang, freed))]);
    let (centre, under, what) = match act {
        Act::Delete { freed, .. } => (up_to(*freed), Msg::AppRingLeaves, Msg::AppRingDeleteCaption),
        Act::DeleteSome { freed, .. } => (up_to(*freed), Msg::AppRingLeaves, Msg::AppRingSomeCaption),
        Act::Move { bytes, .. } => (fmt::bytes(lang, *bytes), Msg::AppRingChanges, Msg::AppRingMoveCaption),
        _ => (fmt::bytes(lang, bytes(false)), Msg::AppRingChanges, Msg::AppRingMoveCaption),
    };
    let (caption, scope) = match scanned {
        Some(s) => (lang.t(what), Some(lang.fmt(Msg::AppRingOfScan, &[("size", &fmt::bytes(lang, s.bytes))]))),
        None => (lang.t(Msg::AppRingPlanOnly), None),
    };
    let under = lang.t(under).to_string();
    let name = [format!("{centre} {under}."), caption.to_string(), scope.clone().unwrap_or_default()].join(" ").trim_end().to_string();
    let data = Ring { parts: scanned.map(|s| s.parts.clone()).unwrap_or_default(), tones: vec![], slices, held: 0, centre, under, name, scene: disk::Scene::Asked };
    (data, caption, scope)
}

/// A ring and its caption, in the middle of `stage`.
pub(super) fn stage(ui: &mut egui::Ui, data: &Ring, caption: &str, scope: Option<String>, travel: f32, stage: Rect) {
    let p = Palette::of(ui);
    let side = (stage.width() - 16.0).min(stage.height() - 100.0);
    let room = stage.width() - 32.0;
    let text = decide::height_of(ui, caption, Text::Body.font(Density::Regular), room);
    let under = scope.as_ref().map_or(0.0, |s| decide::height_of(ui, s, Text::Small.font(Density::Regular), room) + 4.0);
    let top = stage.top() + ((stage.height() - side - 16.0 - text - under) / 2.0).max(0.0);
    let at = Rect::from_min_size(pos2(stage.center().x - side / 2.0, top), vec2(side, side));
    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| disk::ring(ui, side, data, travel));
    let below = Rect::from_min_size(pos2(stage.left() + 16.0, at.bottom() + 16.0), vec2(room, text + under));
    ui.scope_builder(egui::UiBuilder::new().max_rect(below), |ui| {
        ui.vertical_centered(|ui| {
            ui.add(egui::Label::new(Text::Body.rich(Density::Regular, caption).color(p.text_2)).wrap());
            if let Some(scope) = scope {
                ui.add(egui::Label::new(Text::Small.rich(Density::Regular, scope).color(p.text_3)).wrap());
            }
        });
    });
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
    fn the_class_counted_and_spoken_of_is_the_rules_whatever_the_plan_says() {
        let listed = items(&[("vscode-caches", Class::NeverTouch), ("vscode-obsolete-extension", Class::AppManaged)]);
        assert_eq!(classes(Lang::En, &listed), "1 regenerable cache and 1 install leftover.");
        let listed = items(&[("vscode-caches", Class::InstallLeftover), ("pip-cache", Class::AppManaged)]);
        assert_eq!(happens(Lang::En, &listed).0, "Some programs are slow once");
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
        let (answer, detail, _) = happens(Lang::En, &items(&[CACHE, PIP]));
        assert_eq!((answer.as_str(), detail.as_str()), ("Some programs are slow once", "The cost of each item is in the list."));
        let (answer, detail, _) = happens(Lang::En, &items(&[CACHE, CACHE]));
        assert_eq!(answer, "Some programs are slow once");
        assert_eq!(detail, rule_of(CACHE.0).unwrap().cost(Lang::En));
        let several = items(&[CACHE, OBSOLETE]);
        assert_eq!(happens(Lang::En, &several).0, "It depends on each item");
        assert_eq!(happens(Lang::En, &items(&[LEFTOVER])).0, "The cost of 1 item is unknown");
        assert_eq!(happens(Lang::PtBr, &items(&[LEFTOVER, LEFTOVER])).0, "O custo de 2 itens é desconhecido");
    }

    /// A request of two caches, to be deleted, of which nothing was shown.
    fn deletion() -> Card {
        let plan = wdc_core::plan::Plan::new(items(&[CACHE, CACHE]), 0);
        crate::core::Approval::new(1, Arc::new(plan), true, None, false).card()
    }

    #[test]
    fn a_plan_with_nothing_to_move_says_that_nothing_changes() {
        for (plan, not_known) in [(vec![], None), (items(&[LEFTOVER]), Some(Msg::AppRuleNotKnownOne))] {
            let card = crate::core::Approval::new(1, Arc::new(wdc_core::plan::Plan::new(plan, 0)), false, None, false).card();
            let act = Act::for_plan(&card.plan, false);
            let [_, space, happens, undo] = facts(Lang::En, &Palette::dark(), &card, &act);
            assert_eq!((space.answer.as_str(), space.detail.as_str()), ("0 GB", "Nothing leaves its place."));
            assert_eq!(happens.answer, "Nothing changes");
            assert_eq!(happens.detail, not_known.map_or("", |m| Lang::En.t(m)));
            assert_eq!(undo.answer, "Nothing to undo");
            assert!(undo.tint.is_none() && undo.edge == 1.0, "not the card of Restore");
            // Only the title says that the plan is empty.
            let bar = bar(Lang::En, Density::Regular, &card, &act, None);
            assert!(!bar.notes.iter().any(|n| n.text.contains("empty")));
        }
    }

    #[test]
    fn the_sign_agrees_with_one_and_with_two_not_yet_shown() {
        let plan = wdc_core::plan::Plan::new(items(&[CACHE, CACHE]), 0);
        for (purge_now, unseen, verb) in [(false, 1, "ainda não apareceu."), (false, 2, "ainda não apareceram."), (true, 1, "ainda não apareceu."), (true, 2, "ainda não apareceram.")] {
            let mut card = crate::core::Approval::new(1, Arc::new(plan.clone()), purge_now, None, false).card();
            card.unseen = unseen;
            let sign = bar(Lang::PtBr, Density::Regular, &card, &Act::for_plan(&card.plan, purge_now), None).sign.expect("unseen");
            assert!(sign.starts_with(&format!("{unseen} de 2 itens {verb}")), "{sign}");
        }
    }

    #[test]
    fn the_sign_speaks_of_the_items_moved_when_some_are_not_touched() {
        let plan = wdc_core::plan::Plan::new(items(&[CACHE, LEFTOVER]), 0);
        let card = crate::core::Approval::new(1, Arc::new(plan), false, None, false).card();
        let sign = bar(Lang::En, Density::Regular, &card, &Act::for_plan(&card.plan, false), None).sign.expect("unseen");
        assert!(sign.contains("2 of 2") && sign.contains("the item moved waits 7 days"), "{sign}");
        let mut one_left = card.clone();
        one_left.unseen = 1;
        let sign = bar(Lang::PtBr, Density::Regular, &one_left, &Act::for_plan(&card.plan, false), None).sign.expect("unseen");
        assert!(sign.contains("1 de 2 itens ainda não apareceu.") && sign.contains("o item movido espera 7 dias"), "{sign}");
        // With more than one that can move, the plural stands.
        let plan = wdc_core::plan::Plan::new(items(&[CACHE, CACHE, LEFTOVER]), 0);
        let card = crate::core::Approval::new(1, Arc::new(plan), false, None, false).card();
        let sign = bar(Lang::En, Density::Regular, &card, &Act::for_plan(&card.plan, false), None).sign.expect("unseen");
        assert!(sign.contains("the items moved wait 7 days"), "{sign}");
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
        assert_eq!(title(Lang::En, &card, &act).0, "Delete 1 of 2 items for good");
        let [_, freed, _, undo] = facts(Lang::En, &Palette::dark(), &card, &act);
        assert!(freed.detail.ends_with(Lang::En.t(Msg::AppFreedRestLater)));
        assert_eq!(
            undo.detail,
            "1 item is deleted for good. The other one waits in the quarantine, where Restore puts it back, unless the program has created that folder again."
        );
        let act = Act::DeleteSome { delete: 1, items: 3, hash: "0".into(), freed: 1 };
        let [_, _, _, undo] = facts(Lang::PtBr, &Palette::dark(), &card, &act);
        assert!(undo.detail.ends_with("a não ser que os programas já tenham criado as pastas de novo."), "{}", undo.detail);
    }

    /// The bold and the other part of each row.
    fn said(lang: Lang, card: &Card, act: &Act) -> [Option<String>; 4] {
        rows(lang, &Palette::dark(), card, act)
            .map(|row| row.map(|r| r.rest.map_or(r.bold.clone(), |rest| format!("{} / {rest}", r.bold))))
    }

    #[test]
    fn the_rows_say_a_deletion_of_some_and_a_deletion_asked_that_may_not_be_made() {
        let card = deletion();
        let act = Act::DeleteSome { delete: 1, items: 2, hash: "0".into(), freed: 1 };
        let [undo, space, _, exception] = said(Lang::En, &card, &act);
        assert_eq!(undo.as_deref(), Some("1 of 2 items cannot be undone / the other one goes to quarantine"));
        assert_eq!(space.as_deref(), Some("Up to 1 B freed"));
        assert_eq!(exception, None);
        let act = Act::DeleteSome { delete: 1, items: 3, hash: "0".into(), freed: 1 };
        assert_eq!(said(Lang::PtBr, &card, &act)[0].as_deref(), Some("Não dá para desfazer 1 de 3 itens / os outros vão para a quarentena"));

        let [undo, _, _, exception] = said(Lang::En, &card, &move_of(2));
        assert_eq!(undo.as_deref(), Some("Can be restored / nothing is deleted by itself"));
        assert_eq!(exception.as_deref(), Some("None may be deleted now / they all go to quarantine"));
        let small = bar(Lang::En, Density::Compact, &card, &move_of(2), None);
        assert_eq!(small.sign.as_deref(), Some("2 of 2 items not seen yet. Scroll through them all to approve."));
        let tiny = bar(Lang::PtBr, Density::Tiny, &card, &move_of(2), None);
        assert_eq!(tiny.sign.as_deref(), Some("Falta ver 2 de 2. Role tudo para aprovar."));
        assert_eq!(tiny.sign_name, bar(Lang::PtBr, Density::Regular, &card, &move_of(2), None).sign);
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
