//! "Quarantine": what is held, or the confirmation of a deletion.

use std::sync::Arc;

use eframe::egui::{self, accesskit::Role, pos2, Rect, RichText};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::quarantine::Entry;

use super::notice;
use super::decide::{self, Answer, Bar, Note, Out, Scroll, Tone};
use super::kit::widgets::Kind;
use super::kit::{Density, Icon};
use super::plan::Rows;
use super::shared::{orange, rule_of, uncovered};
use crate::core::act::{sum, Act};
use crate::core::notice::shown_path;
use crate::core::quarantine::{waits_unseen, ConfirmCard, Listing, Place};
use crate::core::AppCore;

/// Where less than this is left under the head, the whole screen scrolls, not the list alone.
const LEAST_LIST: f32 = 80.0;

#[derive(Default)]
pub(super) struct Screen {
    scroll: Scroll,
    /// When the change under way was first drawn.
    changing: Option<f64>,
    /// The height the head of the held list was last drawn with.
    head: f32,
    /// The area of the list alone, and the width its scroll bar took, when it was last drawn.
    #[cfg(test)]
    held: Option<(Rect, f32)>,
}

/// What the screen shows of the shared state.
struct Held {
    listing: Listing,
    busy: bool,
    asking: bool,
}

fn size_and_rule(e: &Entry, lang: Lang) -> (String, String) {
    let title = rule_of(&e.rule_id).map(|r| r.title(lang).to_string()).unwrap_or_else(|| e.rule_id.clone());
    (fmt::bytes(lang, e.bytes_on_disk), shown_path(&title))
}

impl Screen {
    #[cfg(test)]
    pub(super) fn bars(&self) -> (f32, f32) {
        self.scroll.bars()
    }

    #[cfg(test)]
    pub(super) fn list_height(&self) -> f32 {
        self.scroll.height()
    }

    #[cfg(test)]
    pub(super) fn list_visible(&self) -> Rect {
        self.scroll.visible()
    }

    /// "Quarantine": the open confirmation alone when one waits, else what is held. `area` is the
    /// central area, which may be wider than the window.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, area: Rect) {
        let (held, confirm) = {
            let s = core.shared.lock().unwrap();
            let q = &s.quarantine;
            let held = Held { listing: q.listing(), busy: q.busy, asking: q.asking };
            (held, q.confirm.as_ref().map(|c| c.card()))
        };
        // A figure that counts the seconds is the sign of a change under way: nothing spins.
        let now = ui.input(|i| i.time);
        self.changing = (held.busy && !held.asking).then(|| self.changing.unwrap_or(now));
        let changing = self.changing.map(|since| (now - since) as u64);
        if let Some(confirm) = confirm {
            self.confirmation(ui, lang, core, confirm, area);
            return;
        }
        let area = Rect::from_min_max(pos2(area.left(), ui.cursor().top()), area.max);
        let clip = ui.clip_rect().intersect(area.expand(2.0));
        let mut place = Place::default();
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            ui.set_clip_rect(clip);
            // Above everything that scrolls: it is on screen whenever a Restore button is.
            if held.listing.hello == Some(false) && !held.listing.items.is_empty() {
                ui.add(egui::Label::new(lang.t(Msg::AppClickRestores)).wrap());
            }
            let scroll = egui::ScrollArea::vertical().auto_shrink([false, false]);
            let room = area.bottom() - ui.cursor().top();
            let fits = |head: f32| room - head >= LEAST_LIST;
            let alone = fits(self.head);
            let mut drawn_head = 0.0;
            let mut list = |ui: &mut egui::Ui| {
                place.top = ui.cursor().top();
                entries(ui, lang, core, &held);
            };
            let mut top = |ui: &mut egui::Ui| {
                let from = ui.cursor().top();
                head(ui, lang, core, &held, changing);
                drawn_head = ui.cursor().top() - from;
            };
            let shown = if alone {
                top(ui);
                super::kit::scroll(ui, scroll, list)
            } else {
                super::kit::scroll(ui, scroll, |ui| {
                    top(ui);
                    list(ui);
                })
            };
            place.left = shown.inner_rect.left();
            place.width = shown.inner_rect.width();
            place.offset = shown.state.unclamped_offset().y;
            #[cfg(test)]
            {
                self.held = alone.then(|| (shown.inner_rect, area.width() - shown.inner_rect.width()));
            }
            // The head was not what was expected: the next frame may lay the screen out anew.
            if alone != fits(drawn_head) {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(1));
            }
            self.head = drawn_head;
        });
        if Out::reached_the_person(ui) {
            core.list_drawn(held.listing, place);
        }
    }

    fn confirmation(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, c: ConfirmCard, area: Rect) {
        let count = c.items.len();
        let bytes = sum(c.items.iter().map(|e| e.bytes_on_disk));
        let approves = if c.hello {
            lang.fmt(Msg::AppHelloWillShow, &[("act", &Act::DeleteHeld { items: count, bytes }.text(lang))])
        } else {
            lang.t(Msg::AppClickDeletes).to_string()
        };
        let unseen = c.unseen;
        // The only item, the last one of several not yet shown, or several.
        let msg = match (c.total, unseen) {
            (1, _) => Msg::AppUnseenDeleteForGoodOne,
            (_, 1) => Msg::AppUnseenDeleteForGoodLast,
            _ => Msg::AppUnseenPurge,
        };
        let sign = (unseen > 0).then(|| lang.fmt(msg, &[("n", &unseen.to_string()), ("m", &c.total.to_string())]));
        let window = ui.ctx().viewport_rect().size();
        let bar = Bar {
            density: Density::of(window.x, window.y),
            large: false,
            sign,
            sign_short: None,
            sign_name: None,
            stand_in: Vec::new(),
            fixed: None,
            notes: vec![Note { name: None, text: approves, icon: Some(if c.hello { Icon::Face } else { Icon::Info }), tone: Tone::Plain }],
            yes: Answer { text: lang.t(Msg::AppDeleteForGood).into(), short: None, enabled: unseen == 0, kind: Kind::Danger, icon: Icon::Trash },
            no: Answer { text: lang.t(Msg::AppCancel).into(), short: None, enabled: true, kind: Kind::Neutral, icon: Icon::Close },
            wait: core.confirm_wait(c.id),
        };
        let area = Rect::from_min_max(pos2(area.left(), ui.cursor().top()), area.max);
        let mut rows: Rows = Vec::new();
        // In the smallest windows the notices scroll with the list.
        let header = notice::in_the_list(ui.ctx()).then(|| {
            let draw = Box::new(|ui: &mut egui::Ui| notice::listed(ui, lang, core));
            // As high as no window is: it always scrolls.
            decide::Header { height: f32::INFINITY, least: 80.0, draw }
        });
        let out = decide::screen(ui, ("confirm", c.id), area, &mut self.scroll, bar, header, |ui| {
            let msg = if count == 1 { Msg::AppConfirmDeleteOne } else { Msg::AppConfirmDelete };
            let title = lang.fmt(msg, &[("n", &count.to_string()), ("size", &fmt::bytes(lang, bytes))]);
            let heading = ui.heading(RichText::new(&title).color(orange(ui)));
            // Where the generic title is not drawn, this one is the page's heading.
            if notice::in_the_list(ui.ctx()) {
                ui.ctx().accesskit_node_builder(heading.id, |node| {
                    node.set_role(Role::Heading);
                    node.set_label(title.as_str());
                    node.clear_value();
                });
            }
            ui.separator();
            for (i, e) in c.items.iter().enumerate() {
                let (size, rule) = size_and_rule(e, lang);
                ui.add_space(4.0);
                let path = ui.label(RichText::new(shown_path(&e.original)).monospace());
                let what = ui.label(format!("{size}  ·  {rule}"));
                rows.extend([(i, 0, path.rect), (i, 1, what.rect)]);
            }
            notice::said_whole(ui, lang, core);
        });
        if out.yes {
            core.confirm_delete(c.id);
        }
        if out.no {
            core.cancel_delete(c.id);
        }
        if Out::reached_the_person(ui) {
            core.confirm_drawn(c.id);
            // Nothing under an open menu or a tooltip counts as shown.
            if uncovered(ui.ctx(), out.visible) && core.confirm_rows_shown(c.id, lang, &rows, out.visible) {
                // The bar is laid out before the list: one more frame for the new count.
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(1));
            }
        }
    }
}

/// How much is held, the latest result and the two delete buttons.
fn head(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, held: &Held, changing: Option<u64>) {
    let items = &held.listing.items;
    let bytes = sum(items.iter().map(|e| e.bytes_on_disk));
    ui.label(
        RichText::new(if items.is_empty() {
            lang.t(Msg::AppHeldEmpty).to_string()
        } else {
            lang.fmt(Msg::AppHeld, &[("size", &fmt::bytes(lang, bytes)), ("n", &items.len().to_string())])
        })
        .strong(),
    );
    if let Some(change) = &held.listing.last_change {
        ui.label(shown_path(&change.text(lang)));
    }
    let may = !held.busy && held.listing.hello.is_some() && !items.is_empty();
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(may, egui::Button::new(lang.t(Msg::AppPurgeOld))).clicked() {
            core.start_delete(false);
        }
        if ui.add_enabled(may, egui::Button::new(lang.t(Msg::AppPurgeNow))).clicked() {
            core.start_delete(true);
        }
        // While Windows Hello asks, the words alone, and no redraw.
        if held.asking {
            ui.label(RichText::new(lang.t(Msg::PresenceHelloPrompt)).strong());
        } else if let Some(secs) = changing {
            ui.label(RichText::new(lang.fmt(Msg::AppChangingFor, &[("secs", &secs.to_string())])).strong());
            ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        }
    });
    ui.separator();
}

/// What the latest deletion left, then every item held.
fn entries(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, held: &Held) {
    for line in held.listing.last_change.iter().flat_map(|c| c.details(lang)) {
        ui.label(RichText::new(shown_path(&line)).color(orange(ui)));
    }
    let now = wdc_core::time::now_unix_ms() / 1000;
    for e in held.listing.items.iter() {
        let (size, rule) = size_and_rule(e, lang);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(shown_path(&e.id)).monospace().weak());
            ui.label(format!("{size:>10}"));
            ui.label(RichText::new(shown_path(&e.original)).monospace());
            decide::keep_button_whole(ui, lang.t(Msg::AppRestore));
            // Salted with the entry: a press on one item's button never restores another.
            ui.push_id(&e.id, |ui| {
                let restore = ui.add_enabled(!held.busy && held.listing.hello.is_some(), egui::Button::new(lang.t(Msg::AppRestore)));
                // Reached with the keyboard, it comes into view.
                if restore.gained_focus() {
                    restore.scroll_to_me(None);
                }
                if restore.clicked() {
                    core.start_restore(&e.id);
                }
            });
        });
        let days = now.saturating_sub(e.moved_at) / 86_400;
        let stored = shown_path(&e.stored);
        ui.label(RichText::new(lang.fmt(Msg::AppHeldLine, &[("rule", &rule), ("days", &days.to_string()), ("stored", &stored)])).weak());
        if waits_unseen(e, now) {
            ui.label(RichText::new(lang.t(Msg::AppWaitsUnseen)).weak());
        }
    }
}

#[cfg(test)]
#[path = "quarantine_tests.rs"]
mod tests;
