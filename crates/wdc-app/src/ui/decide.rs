//! A decision on screen: its list in a scroll area, and a bar with the two answers fixed against
//! the bottom edge. The plan screen's request and the quarantine's confirmation are both one.

use eframe::egui::{self, pos2, vec2, Rect, RichText};

use super::shared::ORANGE;

/// The least height the list keeps.
const LIST: f32 = 80.0;
/// The share of the height the bar's texts take before they scroll.
const TEXTS: f32 = 0.45;

/// The list's scroll position, kept between frames for the keyboard.
#[derive(Default)]
pub(super) struct Scroll {
    /// The decision it belongs to.
    id: u64,
    offset: f32,
    content: f32,
    view: f32,
    /// The part of the list the latest frame showed.
    #[cfg(test)]
    visible: Option<Rect>,
    /// The width the scroll bars of the list and of the bar's texts took in the latest frame.
    #[cfg(test)]
    bars: (f32, f32),
}

impl Scroll {
    #[cfg(test)]
    pub(super) fn visible(&self) -> Rect {
        self.visible.unwrap_or(Rect::NOTHING)
    }

    #[cfg(test)]
    pub(super) fn bars(&self) -> (f32, f32) {
        self.bars
    }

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

/// Up and Down scroll the list: they never take the focus off an answer. Tab does.
fn keep_focus(ui: &egui::Ui, answer: &egui::Response) {
    if answer.has_focus() {
        let filter = egui::EventFilter { vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(answer.id, filter));
    }
}

/// The height a text takes at this width.
fn height_of(ui: &egui::Ui, text: &RichText, width: f32) -> f32 {
    let galley = egui::WidgetText::from(text.clone()).into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::TextStyle::Body);
    galley.size().y
}

/// The size of a button with this text, wrapped where it is wider than `width`.
pub(super) fn button_size(ui: &egui::Ui, text: &RichText, width: f32) -> egui::Vec2 {
    let pad = ui.spacing().button_padding;
    let galley = egui::WidgetText::from(text.clone()).into_galley(ui, Some(egui::TextWrapMode::Wrap), width - 2.0 * pad.x, egui::TextStyle::Button);
    let size = galley.size() + 2.0 * pad;
    vec2(size.x, size.y.max(ui.spacing().interact_size.y))
}

/// In a wrapping row, ends the row where a button with this text would not fit whole: the
/// button's own scope does not wrap with the row.
pub(super) fn keep_button_whole(ui: &mut egui::Ui, text: &str) {
    if ui.available_size_before_wrap().x < button_size(ui, &RichText::new(text), f32::INFINITY).x {
        ui.end_row();
    }
}

/// A scroll bar that takes its own width and shows whenever something does not fit, so that
/// nothing is cut without a sign. For `ui` and what is drawn inside it only.
pub(super) fn solid_scroll_bar(ui: &mut egui::Ui) {
    ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
}

/// What the bar holds.
pub(super) struct Bar {
    /// The lines above the answers.
    pub texts: Vec<RichText>,
    /// The first answer, and whether it may be clicked.
    pub yes: (RichText, bool),
    /// The other answer, and whether it may be clicked.
    pub no: (RichText, bool),
}

/// What the frame showed and what was clicked.
pub(super) struct Out {
    pub yes: bool,
    pub no: bool,
    /// The part of the list that was on screen.
    pub visible: Rect,
}

impl Out {
    /// Whether what this frame drew was put in front of the person.
    pub(super) fn reached_the_person(ui: &egui::Ui) -> bool {
        let (minimised, occluded) = ui.input(|i| (i.viewport().minimized == Some(true), i.viewport().occluded == Some(true)));
        !ui.is_sizing_pass() && !ui.ctx().will_discard() && !minimised && !occluded
    }
}

/// Draws the decision `id` of the given kind in all of `area` below the tabs.
pub(super) fn screen(
    ui: &mut egui::Ui,
    (kind, id): (&str, u64),
    area: Rect,
    scroll: &mut Scroll,
    bar: Bar,
    list: impl FnOnce(&mut egui::Ui),
) -> Out {
    let area = Rect::from_min_max(pos2(area.left(), ui.cursor().top()), area.max);
    let clip = ui.clip_rect().intersect(area.expand(2.0));
    let mut out = Out { yes: false, no: false, visible: Rect::NOTHING };
    ui.scope_builder(egui::UiBuilder::new().id_salt((kind, id)).max_rect(area), |ui| {
        ui.set_clip_rect(clip);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        solid_scroll_bar(ui);
        ui.painter().rect_stroke(area, 4.0, egui::Stroke::new(2.0, ORANGE), egui::StrokeKind::Inside);
        let inner = area.shrink(6.0);
        let gap = ui.spacing().item_spacing;

        // The buttons: one line, or one under the other where the area is too narrow for both.
        let line = ui.spacing().interact_size.y;
        let (yes, no) = (button_size(ui, &bar.yes.0, inner.width()), button_size(ui, &bar.no.0, inner.width()));
        let fits = yes.x + gap.x + no.x <= inner.width();
        let buttons_height = if fits { yes.y.max(no.y) } else { yes.y + gap.y + no.y };
        let buttons = Rect::from_min_max(pos2(inner.left(), inner.bottom() - buttons_height), inner.max);

        // The texts above them.
        let wanted: f32 = bar.texts.iter().map(|t| height_of(ui, t, inner.width()) + gap.y).sum();
        let most = (area.height() * TEXTS).min(inner.height() - buttons_height - LIST - 3.0 * gap.y).max(line);
        let height = wanted.min(most);
        let texts = Rect::from_min_size(pos2(inner.left(), buttons.top() - gap.y - height), vec2(inner.width(), height));
        // Two gaps under the list, for the line between it and the bar.
        let list_rect = Rect::from_min_max(inner.min, pos2(inner.right(), texts.top() - 2.0 * gap.y));

        if scroll.id != id {
            *scroll = Scroll { id, ..Scroll::default() };
        }
        let jump = scroll.keys(ui.ctx());
        ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
            let mut area = egui::ScrollArea::vertical().id_salt(("list", id)).auto_shrink([false, false]).animated(false);
            if let Some(to) = jump {
                area = area.vertical_scroll_offset(to);
            }
            let shown = area.show(ui, |ui| {
                out.visible = ui.clip_rect().intersect(ui.ctx().viewport_rect());
                list(ui);
            });
            scroll.offset = shown.state.unclamped_offset().y;
            scroll.content = shown.content_size.y;
            scroll.view = shown.inner_rect.height();
            #[cfg(test)]
            {
                scroll.visible = Some(out.visible);
                scroll.bars.0 = list_rect.width() - shown.inner_rect.width();
            }
        });

        ui.painter().hline(inner.x_range(), texts.top() - gap.y, ui.visuals().widgets.noninteractive.bg_stroke);

        ui.scope_builder(egui::UiBuilder::new().max_rect(texts), |ui| {
            let area = egui::ScrollArea::vertical().id_salt("bar").max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
            let _shown = area.show(ui, |ui| {
                for t in bar.texts {
                    ui.label(t);
                }
            });
            #[cfg(test)]
            {
                scroll.bars.1 = texts.width() - _shown.inner_rect.width();
            }
        });

        ui.scope_builder(egui::UiBuilder::new().max_rect(buttons), |ui| {
            // Salted with the decision: a press or a focus of one never activates another's.
            ui.push_id(id, |ui| {
                let direction = if fits { egui::Layout::left_to_right(egui::Align::Min) } else { egui::Layout::top_down(egui::Align::Min) };
                ui.with_layout(direction, |ui| {
                    let yes = ui.add_enabled(bar.yes.1, egui::Button::new(bar.yes.0).wrap());
                    let no = ui.add_enabled(bar.no.1, egui::Button::new(bar.no.0).wrap());
                    keep_focus(ui, &yes);
                    keep_focus(ui, &no);
                    out.yes = yes.clicked();
                    out.no = no.clicked();
                });
            });
        });
    });
    out
}
