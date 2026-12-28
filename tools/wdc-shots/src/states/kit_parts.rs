//! The kit's buttons and drawings for the screens, with fictional figures. Demonstration code:
//! none of it is in the app.

use eframe::egui::{self, pos2, vec2, Color32, Rect, Ui};
use wdc_core::i18n::Lang;

use super::State;
use crate::ui::kit::widgets::{self, Button, Kind};
use crate::ui::kit::{self, Density, Icon, Palette, Text};
use wdc_app::platform::{Settings, SystemColors};

const D: Density = Density::Regular;

pub fn states() -> Vec<State> {
    vec![
        State::canvas("drawings", [900.0, 460.0], 0.1, drawings), State::canvas("drawings-contrast", [900.0, 460.0], 0.1, drawings_in_contrast),
        State::canvas("focus-first", [300.0, 200.0], 0.1, focus_first),
        State::canvas("focus-last", [300.0, 200.0], 0.1, focus_last),
    ]
}

fn drawings(ui: &mut Ui, _: Lang) {
    page(ui, None);
}

fn drawings_in_contrast(ui: &mut Ui, _: Lang) {
    page(
        ui,
        Some(SystemColors {
            window: Color32::BLACK,
            window_text: Color32::WHITE,
            highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
            highlight_text: Color32::BLACK,
            hotlight: Color32::from_rgb(0xff, 0xff, 0x00),
            gray_text: Color32::from_rgb(0x3f, 0xf2, 0x3f),
        }),
    );
}

fn page(ui: &mut Ui, contrast: Option<SystemColors>) {
    kit::apply(ui, Settings { animations: false, contrast, software: false });
    let p = Palette::of(ui);
    ui.painter().rect_filled(ui.max_rect(), 0.0, p.bg);
    widgets::centred(ui, 860.0, |ui| {
        ui.add_space(12.0);
        kit::text::title(ui, D, "Demo data: what the kit draws", Default::default());
        for ground in [p.bg, p.card, p.red_card.fill] {
            let frame = egui::Frame::new().fill(ground).inner_margin(egui::Margin::same(10));
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(Button::new(Kind::Outlined, Icon::Trash, "Outlined", D));
                    ui.add(Button::new(Kind::Secondary, Icon::Undo, "Secondary", D));
                    ui.add_enabled(false, Button::new(Kind::Outlined, Icon::Trash, "Disabled", D));
                    ui.add(Button::new(Kind::Neutral, Icon::Close, "Neutral", D));
                    ui.add(Button::new(Kind::Primary, Icon::Check, "Primary", D));
                    ui.add(Button::new(Kind::Danger, Icon::Trash, "Danger", D));
                });
            });
        }
        ui.add_space(12.0);
        // Filled and outlined, at both heights.
        for (share, height) in [(1.0, 12.0), (0.6, 12.0), (0.2, 6.0), (0.001, 6.0), (f32::NAN, 12.0)] {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), egui::Sense::hover());
            widgets::trend(ui.painter(), pos2(row.left() + 8.0, row.center().y), share > 0.5, p.blue);
            for (left, outlined) in [(32.0, false), (452.0, true)] {
                let bar = Rect::from_min_size(pos2(row.left() + left, row.center().y - height / 2.0), vec2(380.0, height));
                widgets::share_bar(ui.painter(), &p, bar, share, p.segments[0], outlined);
            }
        }
        ui.add_space(8.0);
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), egui::Sense::hover());
        for (n, icon) in [Icon::Refresh, Icon::Lock, Icon::Memory, Icon::Bug].into_iter().enumerate() {
            icon.paint(ui.painter(), pos2(row.left() + 12.0 + 32.0 * n as f32, row.center().y), 20.0, p.text);
        }
        ui.label(Text::Small.rich(D, "Shares: all, most, some, almost nothing, not a number.").color(p.text_2));
    });
}

fn focus_first(ui: &mut Ui, _: Lang) {
    focused_in_a_list(ui, 0);
}

fn focus_last(ui: &mut Ui, _: Lang) {
    focused_in_a_list(ui, 3);
}

/// A list scrolled so that its first and fourth rows are half out, one of them with the focus,
/// and something over and under it.
fn focused_in_a_list(ui: &mut Ui, row: usize) {
    kit::apply(ui, Settings { animations: false, contrast: None, software: false });
    let p = Palette::of(ui);
    ui.painter().rect_filled(ui.max_rect(), 0.0, p.bg);
    widgets::centred(ui, 260.0, |ui| {
        ui.label(Text::Small.rich(D, "demo data: over the list").color(p.text_2));
        let area = egui::ScrollArea::vertical().max_height(100.0).vertical_scroll_offset(14.0);
        area.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for n in 0..8 {
                let name = format!("Demo row {}", n + 1);
                let response = ui.add(Button { size: Some(vec2(ui.available_width() - 8.0, 28.0)), ..Button::new(Kind::Quiet, Icon::Check, &name, D) });
                if n == row {
                    response.request_focus();
                }
            }
        });
        ui.label(Text::Small.rich(D, "demo data: under the list").color(p.text_2));
    });
}
