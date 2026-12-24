//! The approval request and the result of an apply, both drawn by the plan screen.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Rect, RichText};

use wdc_core::apply::ApplyReport;
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::plan::{plan_items, Rows};
use super::shared::{clock_text, GREEN, ORANGE, RED};
use crate::core::act::Act;
use crate::core::{AppCore, Approval};

/// The least height the list keeps.
const LIST: f32 = 80.0;
/// The share of the height the bar's texts take before they scroll.
const TEXTS: f32 = 0.45;

/// The list's scroll position, kept between frames for the keyboard.
#[derive(Default)]
pub(super) struct Scroll {
    /// The request it belongs to.
    id: u64,
    offset: f32,
    content: f32,
    view: f32,
}

impl Scroll {
    #[cfg(test)]
    pub(super) fn height(&self) -> f32 {
        self.view
    }

    /// Where a key pressed now takes the list, if one was. PageDown moves less than what shows,
    /// so that it skips no row.
    fn keys(&self, ctx: &egui::Context) -> Option<f32> {
        if ctx.any_popup_open() || ctx.text_edit_focused() {
            return None;
        }
        let page = (self.view * 0.8).max(1.0);
        let max = (self.content - self.view).max(0.0);
        ctx.input_mut(|i| {
            [
                (egui::Key::ArrowUp, self.offset - 30.0),
                (egui::Key::ArrowDown, self.offset + 30.0),
                (egui::Key::PageUp, self.offset - page),
                (egui::Key::PageDown, self.offset + page),
                (egui::Key::Home, 0.0),
                (egui::Key::End, max),
            ]
            .into_iter()
            .find(|(key, _)| i.consume_key(egui::Modifiers::NONE, *key))
            .map(|(_, to)| to.clamp(0.0, max))
        })
    }
}

/// The height a text takes at this width.
fn height_of(ui: &egui::Ui, text: &RichText, width: f32) -> f32 {
    let galley = egui::WidgetText::from(text.clone()).into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::TextStyle::Body);
    galley.size().y
}

/// The size of a button with this text, wrapped where it is wider than `width`.
fn button_size(ui: &egui::Ui, text: &RichText, width: f32) -> egui::Vec2 {
    let pad = ui.spacing().button_padding;
    let galley = egui::WidgetText::from(text.clone()).into_galley(ui, Some(egui::TextWrapMode::Wrap), width - 2.0 * pad.x, egui::TextStyle::Button);
    let size = galley.size() + 2.0 * pad;
    vec2(size.x, size.y.max(ui.spacing().interact_size.y))
}

/// The open request, in all of `area` below the tabs: its list in a scroll area, and the answer
/// bar against the bottom edge.
pub(super) fn request(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, scroll: &mut Scroll, a: Approval, area: Rect) {
    let area = Rect::from_min_max(pos2(area.left(), ui.cursor().top()), area.max);
    let clip = ui.clip_rect().intersect(area.expand(2.0));
    ui.scope_builder(egui::UiBuilder::new().id_salt(("request", a.id)).max_rect(area), |ui| {
        ui.set_clip_rect(clip);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        ui.painter().rect_stroke(area, 4.0, egui::Stroke::new(2.0, ORANGE), egui::StrokeKind::Inside);
        let inner = area.shrink(6.0);
        let gap = ui.spacing().item_spacing;

        // The buttons: one line, or one under the other where the area is too narrow for both.
        let approve = RichText::new(lang.t(if a.hello { Msg::AppApproveHello } else { Msg::AppApproveClick })).strong();
        let reject = RichText::new(lang.t(Msg::AppReject));
        let line = ui.spacing().interact_size.y;
        let (yes, no) = (button_size(ui, &approve, inner.width()), button_size(ui, &reject, inner.width()));
        let fits = yes.x + gap.x + no.x <= inner.width();
        let buttons_height = if fits { yes.y.max(no.y) } else { yes.y + gap.y + no.y };
        let buttons = Rect::from_min_max(pos2(inner.left(), inner.bottom() - buttons_height), inner.max);

        // The texts above them.
        let unseen = a.seen.unseen();
        let mut texts = vec![RichText::new(lang.fmt(Msg::AppTimeLeft, &[("time", &clock_text(a.left_secs))])).strong()];
        if unseen > 0 {
            let msg = if a.purge_now { Msg::AppUnseenDelete } else { Msg::AppUnseenMove };
            let text = lang.fmt(msg, &[("n", &unseen.to_string()), ("m", &a.seen.len().to_string())]);
            texts.push(RichText::new(text).color(ORANGE));
        }
        texts.push(RichText::new(if a.hello {
            lang.fmt(Msg::AppHelloWillShow, &[("act", &Act::for_plan(&a.plan, a.purge_now).text(lang))])
        } else {
            lang.t(Msg::AppClickApproves).to_string()
        }));
        if a.busy {
            texts.push(RichText::new(lang.t(Msg::PresenceHelloPrompt)).strong());
        }
        if let Some(e) = &a.error {
            texts.push(RichText::new(e.text(lang)).color(RED));
        }
        let wanted: f32 = texts.iter().map(|t| height_of(ui, t, inner.width()) + gap.y).sum();
        let most = (area.height() * TEXTS).min(inner.height() - buttons_height - LIST - 2.0 * gap.y).max(line);
        let height = wanted.min(most);
        let bar = Rect::from_min_size(pos2(inner.left(), buttons.top() - gap.y - height), vec2(inner.width(), height));
        let list = Rect::from_min_max(inner.min, pos2(inner.right(), bar.top() - gap.y));

        if scroll.id != a.id {
            *scroll = Scroll { id: a.id, ..Scroll::default() };
        }
        let jump = scroll.keys(ui.ctx());
        let mut rows: Rows = Vec::new();
        let mut visible = Rect::NOTHING;
        ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
            let mut area = egui::ScrollArea::vertical().id_salt(("list", a.id)).auto_shrink([false, false]).animated(false);
            if let Some(to) = jump {
                area = area.vertical_scroll_offset(to);
            }
            let out = area.show(ui, |ui| {
                visible = ui.clip_rect().intersect(ui.ctx().viewport_rect());
                let title = match &a.agent {
                    Some(client) => lang.fmt(Msg::AppApprovalTitle, &[("client", client)]),
                    None => lang.t(Msg::AppApprovalTitleYou).to_string(),
                };
                ui.heading(RichText::new(title).color(ORANGE));
                ui.label(lang.t(if a.purge_now { Msg::CliApplyAskPurge } else { Msg::CliApplyAsk }));
                ui.separator();
                plan_items(ui, lang, &a.plan, Some(&mut rows));
            });
            scroll.offset = out.state.unclamped_offset().y;
            scroll.content = out.content_size.y;
            scroll.view = out.inner_rect.height();
        });

        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            egui::ScrollArea::vertical().id_salt("bar").max_height(height).min_scrolled_height(height).auto_shrink([false, false]).show(ui, |ui| {
                for t in texts {
                    ui.label(t);
                }
            });
        });

        ui.scope_builder(egui::UiBuilder::new().max_rect(buttons), |ui| {
            // Salted with the request: a press or a focus of one never activates another's.
            ui.push_id(a.id, |ui| {
                let direction = if fits { egui::Layout::left_to_right(egui::Align::Min) } else { egui::Layout::top_down(egui::Align::Min) };
                ui.with_layout(direction, |ui| {
                    let may_approve = !a.busy && !(a.purge_now && unseen > 0);
                    if ui.add_enabled(may_approve, egui::Button::new(approve).wrap()).clicked() {
                        core.approve(a.id);
                    }
                    if ui.add_enabled(!a.busy, egui::Button::new(reject).wrap()).clicked() {
                        core.reject(a.id);
                    }
                });
            });
        });

        // What this frame put in front of the person.
        let (minimised, occluded) = ui.input(|i| (i.viewport().minimized == Some(true), i.viewport().occluded == Some(true)));
        if !ui.is_sizing_pass() && !ui.ctx().will_discard() && !minimised && !occluded {
            core.request_drawn(a.id);
            if ui.input(|i| i.focused) && core.rows_shown(a.id, &rows, visible) {
                // The bar is laid out before the list: one more frame for the new count.
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(1));
            }
        }
    });
}

pub(super) fn result(ui: &mut egui::Ui, lang: Lang, r: &ApplyReport) {
    ui.label(RichText::new(lang.fmt(Msg::CliApplyMoved, &[("n", &r.moved.to_string()), ("size", &fmt::bytes(r.moved_bytes))])).strong().color(GREEN));
    let unexplained = r.items.iter().filter(|i| i.moved.as_ref().is_some_and(|e| !e.explained)).count();
    if unexplained > 0 {
        ui.label(RichText::new(lang.fmt(Msg::AppMovedUnexplained, &[("n", &unexplained.to_string())])).color(ORANGE));
    }
    for it in &r.items {
        if let Some(sk) = &it.skipped {
            ui.label(RichText::new(lang.fmt(Msg::CliSkipped, &[("path", &it.path), ("why", &sk.text(lang))])).color(ORANGE));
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
