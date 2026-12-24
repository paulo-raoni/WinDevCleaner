//! The approval request and the result of an apply, both drawn by the plan screen.
//!
//! The request, from the top: who asks and the time left; the act as the title; what leaves, what
//! it frees, what may happen and how to undo it; the items, each with its evidence; and the bar
//! with the two answers. Everything is in its place on the first frame: only the slice of the
//! ring travels.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Stroke, StrokeKind};

use wdc_core::apply::ApplyReport;
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::plan::PlanItem;
use wdc_core::rules::{Class, Rule};

use super::decide::{self, Answer, Bar, Header, Note, Out, Scroll, Tone};
use super::kit::disk::{self, Ring, Slice};
use super::kit::palette::Tint;
use super::kit::widgets::Kind;
use super::kit::{motion, Density, Icon, Palette, Text};
use super::plan::Rows;
use super::shared::{clock_text, green, orange, rule_of};
use crate::core::act::{deletes_now, Act};
use crate::core::notice::shown_name;
use crate::core::{AppCore, Card};

/// The width of the ring's column, and the least area that has one.
const RING: f32 = 340.0;
const RING_FROM: egui::Vec2 = egui::Vec2::new(900.0, 480.0);
/// The seconds the slice travels.
const TRAVEL: f64 = 0.5;

/// The open request, in all of `area`.
pub(super) fn request(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, scroll: &mut Scroll, a: Card, area: Rect) {
    let window = ui.ctx().viewport_rect().size();
    let d = Density::of(window.x, window.y);
    let act = Act::for_plan(&a.plan, a.purge_now);
    let mut column = area;
    if area.width() >= RING_FROM.x && area.height() >= RING_FROM.y {
        let stage = Rect::from_min_size(area.min, vec2(RING, area.height()));
        column.min.x = stage.right() + 28.0;
        ring(ui, lang, core, &a, &act, stage);
    }

    let header = header(ui, lang, d, &a, &act, column.width());
    let wait = core.click_wait(a.id);
    let bar = bar(lang, d, &a, &act, wait);
    let mut rows: Rows = Vec::new();
    let out = decide::screen(ui, ("request", a.id), column, scroll, bar, Some(header), |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
        cards(ui, lang, d, &a, &act);
        items(ui, lang, d, &a, &mut rows);
        left_out(ui, lang, d, &a);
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
        if ui.input(|i| i.focused) && core.rows_shown(a.id, &rows, out.visible) {
            // The bar is laid out before the list: one more frame for the new count.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(1));
        }
    }
}

fn bar(lang: Lang, density: Density, a: &Card, act: &Act, wait: Option<std::time::Duration>) -> Bar {
    let deletes = !matches!(act, Act::Move { .. });
    let sign = (a.unseen > 0).then(|| {
        let msg = match (a.purge_now, deletes) {
            (false, _) => Msg::AppUnseenMove,
            (true, false) => Msg::AppUnseenDelete,
            (true, true) => Msg::AppUnseenDeleteForGood,
        };
        lang.fmt(msg, &[("n", &a.unseen.to_string()), ("m", &a.total.to_string())])
    });
    let mut notes = Vec::new();
    if let Some(e) = &a.error {
        notes.push(Note { text: e.text(lang), icon: Some(Icon::Alert), tone: Tone::Error });
    }
    if let Some(detail) = &a.not_started {
        notes.push(Note { text: lang.fmt(Msg::AppNotStarted, &[("detail", detail)]), icon: Some(Icon::Alert), tone: Tone::Error });
    }
    // Not while the card only looks for Windows Hello: then nothing asks yet.
    if a.busy && a.hello {
        notes.push(Note { text: lang.t(Msg::PresenceHelloPrompt).into(), icon: Some(Icon::Face), tone: Tone::Strong });
    } else if a.hello {
        notes.push(Note { text: lang.fmt(Msg::AppHelloWillShow, &[("act", &act.text(lang))]), icon: Some(Icon::Face), tone: Tone::Plain });
    } else {
        let msg = if deletes { Msg::AppClickApprovesDelete } else { Msg::AppClickApproves };
        notes.push(Note { text: lang.t(msg).into(), icon: Some(Icon::Info), tone: Tone::Plain });
    }
    let text = lang.t(match (deletes, a.hello) {
        (false, true) => Msg::AppApproveHello,
        (false, false) => Msg::AppApproveClick,
        (true, true) => Msg::AppDeleteHello,
        (true, false) => Msg::AppDeleteForGood,
    });
    Bar {
        density,
        sign,
        notes,
        yes: Answer {
            text: text.into(),
            enabled: !a.busy && !(a.purge_now && a.unseen > 0),
            kind: if deletes { Kind::Danger } else { Kind::Primary },
            icon: if a.hello { Icon::Face } else { Icon::Check },
        },
        // Reject waits only while Windows Hello itself asks.
        no: Answer { text: lang.t(Msg::AppReject).into(), enabled: !(a.busy && a.hello), kind: Kind::Neutral, icon: Icon::Close },
        wait,
    }
}

/// The who line, the title and what the title needs said under it.
fn header<'a>(ui: &egui::Ui, lang: Lang, d: Density, a: &'a Card, act: &Act, width: f32) -> Header<'a> {
    let deletes = !matches!(act, Act::Move { .. });
    let (title, extra) = match act {
        Act::Delete { items: 1, .. } => (lang.t(Msg::AppTitleDeleteOne).into(), None),
        Act::Delete { items, .. } => (lang.fmt(Msg::AppTitleDelete, &[("n", &items.to_string())]), None),
        Act::DeleteSome { delete, items, .. } => (
            lang.fmt(Msg::AppTitleDeleteSome, &[("d", &delete.to_string()), ("n", &items.to_string())]),
            Some(lang.fmt(Msg::AppRestMoves, &[("n", &(items - delete).to_string())])),
        ),
        _ => (
            match a.plan.items.len() {
                1 => lang.t(Msg::AppTitleMoveOne).into(),
                n => lang.fmt(Msg::AppTitleMove, &[("n", &n.to_string())]),
            },
            a.purge_now.then(|| lang.t(Msg::AppNoneDeletableNow).to_string()),
        ),
    };
    let who_height = d.pick(28.0, 20.0, 16.0);
    let icon = d.pick(30.0, 22.0, 18.0);
    let inner = width - d.pick(12.0, 8.0, 6.0);
    let title_height = decide::height_of(ui, &title, Text::Title.font(d), inner - icon - 10.0).max(icon);
    let extra_height = extra.as_ref().map_or(0.0, |e| decide::height_of(ui, e, Text::Small.font(d), inner) + 2.0);
    let (before, after) = (d.pick(4.0, 2.0, 1.0), d.pick(12.0, 6.0, 3.0));
    let height = who_height + before + title_height + extra_height + after;
    let least = if d == Density::Tiny { 60.0 } else { 80.0 };
    Header {
        height,
        least,
        draw: Box::new(move |ui| {
            let p = Palette::of(ui);
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let room = vec2(inner, who_height);
            ui.allocate_ui_with_layout(room, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_min_size(room);
                who(ui, lang, d, a);
            });
            ui.add_space(before);
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(icon, title_height.min(icon * 1.3)), egui::Sense::hover());
                let (mark, colour) = if deletes { (Icon::Trash, p.red) } else { (Icon::Package, p.amber) };
                mark.paint(ui.painter(), r.center(), icon, colour);
                ui.add_space(2.0);
                ui.add(egui::Label::new(Text::Title.rich(d, &title).color(p.text)).wrap());
            });
            if let Some(e) = &extra {
                ui.add_space(2.0);
                ui.add(egui::Label::new(Text::Small.rich(d, e).color(p.text_2)).wrap());
            }
            ui.add_space(after);
        }),
    }
}

/// Who asks, the plan, and on the right the time left.
fn who(ui: &mut egui::Ui, lang: Lang, d: Density, a: &Card) {
    let p = Palette::of(ui);
    let time = |ui: &mut egui::Ui, text: Text, value: String, colour| ui.label(text.rich(d, value).color(colour));
    // The smallest window has the clock and the time alone.
    if d != Density::Tiny {
        time(ui, Text::Small, lang.t(Msg::AppTimeToDecide).into(), p.text_2);
    }
    time(ui, Text::Figure, clock_text(a.left_secs), p.text);
    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
    Icon::Clock.paint(ui.painter(), r.center(), 16.0, p.text_2);
    ui.add_space(8.0);
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
        let mark = if a.agent.is_some() { Icon::Plug } else { Icon::Person };
        mark.paint(ui.painter(), r.center(), 16.0, p.text_2);
        let (text, name) = match &a.agent {
            Some(client) => {
                let name = shown_name(client);
                (lang.fmt(Msg::AppApprovalTitle, &[("client", &name)]), Some(name))
            }
            None => (lang.t(Msg::AppApprovalTitleYou).to_string(), None),
        };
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
        let show_hash = d != Density::Tiny && whole + hash_width + 8.0 <= ui.available_width();
        ui.add(egui::Label::new(job).truncate());
        if show_hash {
            ui.label(Text::Small.rich(d, hash).color(p.text_3));
        }
    });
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

fn class_count(class: Class) -> Msg {
    match class {
        Class::RegenerableCache => Msg::AppCountCaches,
        Class::InstallLeftover => Msg::AppCountLeftovers,
        Class::AppManaged => Msg::AppCountAppManaged,
        Class::NeverTouch => Msg::AppCountNeverTouch,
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
fn happens(lang: Lang, items: &[PlanItem]) -> (String, String, usize) {
    let rules: Vec<Option<Rule>> = items.iter().map(|i| rule_of(&i.rule_id)).collect();
    let unknown = rules.iter().filter(|r| r.is_none()).count();
    if unknown > 0 {
        let mut detail = lang.t(Msg::AppRuleNotKnown).to_string();
        if unknown < items.len() {
            detail = format!("{detail} {}", lang.t(Msg::AppCostInList));
        }
        return (lang.fmt(Msg::AppHappensUnknown, &[("n", &unknown.to_string())]), detail, usize::MAX);
    }
    let mut known = rules.iter().flatten();
    match known.next() {
        Some(first) if known.all(|r| r.id == first.id) => (lang.t(class_happens(items[0].class)).into(), first.cost(lang).into(), 3),
        _ => (lang.t(Msg::AppHappensSeveral).into(), lang.t(Msg::AppCostInList).into(), usize::MAX),
    }
}

fn facts(lang: Lang, p: &Palette, a: &Card, act: &Act) -> [Fact; 4] {
    let items = &a.plan.items;
    let how_many = match items.len() {
        1 => lang.t(Msg::AppCardItemOne).to_string(),
        n => lang.fmt(Msg::AppCardItems, &[("n", &n.to_string())]),
    };
    let counts: Vec<String> = [Class::RegenerableCache, Class::InstallLeftover, Class::AppManaged, Class::NeverTouch]
        .into_iter()
        .filter_map(|c| {
            let count = items.iter().filter(|i| i.class == c).count();
            (count > 0).then(|| lang.fmt(class_count(c), &[("n", &count.to_string())]))
        })
        .collect();
    let mut leaves = if counts.is_empty() { String::new() } else { format!("{}.", counts.join(". ")) };
    if !a.snapshot.left_out.is_empty() {
        let more = lang.fmt(Msg::AppLeftOutCount, &[("n", &a.snapshot.left_out.len().to_string())]);
        leaves = format!("{leaves} {more}");
    }
    let size = |b: u64| fmt::bytes(b);
    let (freed, when) = match act {
        Act::Delete { freed, .. } => (lang.fmt(Msg::AppFreedUpTo, &[("size", &size(*freed))]), lang.t(Msg::AppFreedAfter).to_string()),
        Act::DeleteSome { freed, .. } => (
            lang.fmt(Msg::AppFreedUpTo, &[("size", &size(*freed))]),
            format!("{} {}", lang.t(Msg::AppFreedAfter), lang.t(Msg::AppFreedRestLater)),
        ),
        _ => (lang.t(Msg::AppFreedNow).into(), lang.fmt(Msg::AppFreedLater, &[("size", &size(a.plan.expected_freed_bytes()))])),
    };
    let (happens, cost, lines) = happens(lang, items);
    let red = Some((p.red_card, p.red));
    let (undo, how, tint, edge) = match act {
        Act::Delete { .. } => (lang.t(Msg::AppUndoNone), lang.t(Msg::AppUndoNoneDetail).to_string(), red, 2.0),
        Act::DeleteSome { delete, items, .. } => (
            lang.t(Msg::AppUndoNone),
            lang.fmt(Msg::AppUndoSomeDetail, &[("d", &delete.to_string()), ("n", &(items - delete).to_string())]),
            red,
            2.0,
        ),
        _ => (lang.t(Msg::AppUndoMove), lang.t(Msg::AppUndoMoveDetail).to_string(), Some((p.teal_card, p.teal)), 1.0),
    };
    let deletes = !matches!(act, Act::Move { .. });
    let plain = |icon, label, answer: String, detail: String| Fact { icon, label, answer, detail, lines: usize::MAX, tint: None, edge: 1.0 };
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
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, colour, width);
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
            let card = Rect::from_min_size(pos2(rect.left() + i as f32 * (width + gap), rect.top()), vec2(width, height.ceil()));
            let (fill, edge) = f.tint.map_or((p.card, p.border), |(t, _)| (t.fill, t.edge));
            let radius = d.pick(12.0, 8.0, 6.0);
            ui.painter().rect(card, radius, fill, Stroke::new(f.edge, edge), StrokeKind::Inside);
            let mut at = card.min + pad;
            let own = f.tint.map_or(p.text_3, |(_, c)| c);
            f.icon.paint(ui.painter(), pos2(at.x + 7.0, at.y + label_height / 2.0), 14.0, own);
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

/// Every item, its evidence open. The rows reported as shown are the name and size, the path, and
/// for a known rule its evidence and its cost.
fn items(ui: &mut egui::Ui, lang: Lang, d: Density, a: &Card, rows: &mut Rows) {
    let p = Palette::of(ui);
    ui.add_space(d.pick(4.0, 2.0, 1.0));
    ui.horizontal_wrapped(|ui| {
        ui.label(Text::Heading.rich(d, lang.t(Msg::AppItemsHeading)).color(p.text));
        ui.add_space(8.0);
        ui.label(Text::Small.rich(d, lang.t(Msg::AppWholePlan)).color(p.text_2));
    });
    for (n, i) in a.plan.items.iter().enumerate() {
        ui.add_space(d.pick(6.0, 4.0, 3.0));
        separator(ui, p.border);
        ui.add_space(d.pick(4.0, 2.0, 1.0));
        let rule = rule_of(&i.rule_id);
        let name = rule.as_ref().map(|r| r.title(lang).to_string()).unwrap_or_else(|| lang.fmt(Msg::AppRuleUnknown, &[("rule", &i.rule_id)]));
        let mut row = |index: usize, response: egui::Response| rows.push((n, index, response.rect));
        let head = ui.horizontal_wrapped(|ui| {
            ui.label(Text::Strong.rich(d, name).color(p.text));
            ui.label(Text::Small.rich(d, i.class.text(lang)).color(p.text_3));
            ui.label(Text::Strong.rich(d, fmt::bytes(i.bytes_on_disk)).color(p.text));
        });
        row(0, head.response);
        row(1, ui.label(Text::Mono.rich(d, &i.path).color(p.text_2)));
        if let Some(r) = &rule {
            row(2, ui.label(Text::Small.rich(d, lang.fmt(Msg::ExplainEvidence, &[("text", r.evidence(lang))])).color(p.text_2)));
            row(3, ui.label(Text::Small.rich(d, lang.fmt(Msg::ExplainCost, &[("text", r.cost(lang))])).color(p.text_3)));
        }
    }
}

fn separator(ui: &mut egui::Ui, colour: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, colour));
}

/// What the app's own draft of this plan left out, and why.
fn left_out(ui: &mut egui::Ui, lang: Lang, d: Density, a: &Card) {
    if a.snapshot.left_out.is_empty() {
        return;
    }
    let p = Palette::of(ui);
    ui.add_space(8.0);
    separator(ui, p.border);
    ui.add_space(4.0);
    ui.label(Text::Heading.rich(d, lang.t(Msg::AppLeftOut)).color(p.text));
    for n in a.snapshot.left_out.iter().take(50) {
        let why: Vec<String> = n.why_not.iter().map(|w| w.text(lang)).collect();
        ui.add_space(2.0);
        ui.label(Text::Mono.rich(d, &n.path).color(p.text_2));
        ui.label(Text::Small.rich(d, why.join("; ")).color(p.text_3));
    }
}

/// The ring and its caption, in the middle of `stage`.
fn ring(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, a: &Card, act: &Act, stage: Rect) {
    let p = Palette::of(ui);
    let deleted: Vec<bool> = a.plan.items.iter().map(|i| a.purge_now && deletes_now(&a.plan, i)).collect();
    let bytes = |delete: bool| a.plan.items.iter().zip(&deleted).filter(|(_, d)| **d == delete).map(|(i, _)| i.bytes_on_disk).sum::<u64>();
    let scanned = a.snapshot.scanned.as_ref();
    let slices = match scanned {
        Some(_) => [true, false].into_iter().filter(|d| deleted.contains(d)).map(|delete| Slice { bytes: bytes(delete), delete }).collect(),
        None => a.plan.items.iter().zip(&deleted).map(|(i, &delete)| Slice { bytes: i.bytes_on_disk, delete }).collect(),
    };
    let (centre, under, what) = match act {
        Act::Delete { .. } => (bytes(true), Msg::AppRingLeaves, Msg::AppRingDeleteCaption),
        Act::DeleteSome { .. } => (bytes(true), Msg::AppRingLeaves, Msg::AppRingSomeCaption),
        _ => (a.plan.bytes_on_disk(), Msg::AppRingChanges, Msg::AppRingMoveCaption),
    };
    let scope = match scanned {
        Some(s) => lang.fmt(Msg::AppRingOfScan, &[("size", &fmt::bytes(s.bytes))]),
        None => lang.t(Msg::AppRingPlanOnly).to_string(),
    };
    let caption = format!("{} {scope}", lang.t(what));
    let (centre, under) = (fmt::bytes(centre), lang.t(under).to_string());
    let name = format!("{centre} {under}. {caption}");
    let data = Ring { parts: scanned.map(|s| s.parts.clone()).unwrap_or_default(), slices, centre, under, name };
    let travel = motion::progress(ui, egui::Id::unique(("ring", a.id)), core.platform.read().motion(), TRAVEL);

    let side = (stage.width() - 16.0).min(stage.height() - 100.0);
    let text = decide::height_of(ui, &caption, Text::Body.font(Density::Regular), stage.width() - 32.0);
    let top = stage.top() + ((stage.height() - side - 16.0 - text) / 2.0).max(0.0);
    let at = Rect::from_min_size(pos2(stage.center().x - side / 2.0, top), vec2(side, side));
    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| disk::ring(ui, side, &data, travel));
    let below = Rect::from_min_size(pos2(stage.left() + 16.0, at.bottom() + 16.0), vec2(stage.width() - 32.0, text));
    ui.scope_builder(egui::UiBuilder::new().max_rect(below), |ui| {
        ui.vertical_centered(|ui| ui.add(egui::Label::new(Text::Body.rich(Density::Regular, caption).color(p.text_2)).wrap()));
    });
}

pub(super) fn result(ui: &mut egui::Ui, lang: Lang, r: &ApplyReport) {
    let moved = lang.fmt(Msg::CliApplyMoved, &[("n", &r.moved.to_string()), ("size", &fmt::bytes(r.moved_bytes))]);
    ui.label(RichText::new(moved).strong().color(green(ui)));
    let unexplained = r.items.iter().filter(|i| i.moved.as_ref().is_some_and(|e| !e.explained)).count();
    if unexplained > 0 {
        ui.label(RichText::new(lang.fmt(Msg::AppMovedUnexplained, &[("n", &unexplained.to_string())])).color(orange(ui)));
    }
    for it in &r.items {
        if let Some(sk) = &it.skipped {
            ui.label(RichText::new(lang.fmt(Msg::CliSkipped, &[("path", &it.path), ("why", &sk.text(lang))])).color(orange(ui)));
        }
    }
    for v in r.volumes.iter().chain(r.purge.iter().flat_map(|p| p.volumes.iter())) {
        if let (Some(b), Some(a)) = (v.free_before, v.free_after) {
            ui.label(lang.fmt(
                Msg::AppFreeSpace,
                &[("volume", &v.volume), ("before", &fmt::bytes(b)), ("after", &fmt::bytes(a))],
            ));
        }
    }
    ui.separator();
}
