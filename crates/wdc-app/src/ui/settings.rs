//! The Settings screen: what the person chooses for the app, in sections. It owns its title,
//! and its edges are the navigation dock's.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Rect, Stroke};

use wdc_core::i18n::{Lang, Msg};

use super::frame::leave_settings;
use super::kit::text::{title, title_height, TitleOptions};
use super::kit::widgets::{option_font, section_title, segments, segments_size, switch, switch_size, Button, Kind};
use super::kit::{Density, Icon, Palette, Text};
use crate::core::AppCore;

pub(super) struct Screen;

/// A wish of the Agent screen's link: the assistant's section in view, the focus on its first
/// control.
pub(super) fn assistant_wish() -> egui::Id {
    egui::Id::unique("assistant-settings")
}

impl Screen {
    pub(in crate::ui) const OWNS_TITLE: bool = true;
}

/// The options of one section, inside its block.
pub(super) struct Options<'a> {
    ui: &'a mut egui::Ui,
    d: Density,
    /// The section's title: the first option brings it into view with itself.
    title: Rect,
    count: usize,
}

impl Options<'_> {
    /// One option: its label at the left and `control`, `size` large, at the right, or under the
    /// label where the two do not fit side by side; and under them `reason`, muted. A thin line
    /// parts it from the option before.
    pub(super) fn option<R>(
        &mut self,
        label: &str,
        reason: Option<&str>,
        size: egui::Vec2,
        control: impl FnOnce(&mut egui::Ui) -> (egui::Response, R),
    ) -> R {
        let (ui, d) = (&mut *self.ui, self.d);
        let p = Palette::of(ui);
        if self.count > 0 {
            ui.add_space(d.pick(12.0, 6.0, 4.0));
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, p.border));
            ui.add_space(d.pick(12.0, 6.0, 4.0));
        }
        let top = ui.cursor().min;
        let width = ui.available_width();
        let font = option_font(d);
        let beside = ui.painter().layout_no_wrap(label.to_string(), font.clone(), p.text).size().x + 12.0 + size.x <= width;
        let words = egui::RichText::new(label).font(font).color(p.text);
        let (response, answer) = if beside {
            ui.allocate_ui_with_layout(vec2(width, size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_size(vec2(width, size.y));
                ui.label(words);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control).inner
            })
            .inner
        } else {
            ui.add(egui::Label::new(words).wrap());
            ui.add_space(2.0);
            control(ui)
        };
        if let Some(reason) = reason {
            ui.add(egui::Label::new(Text::Small.rich(d, reason).color(p.text_3)).wrap());
        }
        if response.gained_focus() {
            let mut row = Rect::from_min_max(top, pos2(top.x + width, ui.cursor().top()));
            if self.count == 0 {
                row = row.union(self.title);
            }
            ui.scroll_to_rect(row.expand(6.0), None);
        }
        self.count += 1;
        answer
    }
}

/// A section: its title with its icon, and under it one block with its options. A section after
/// another stands apart from it.
pub(super) fn section(ui: &mut egui::Ui, d: Density, icon: Icon, name: &str, options: impl FnOnce(&mut Options<'_>)) {
    let p = Palette::of(ui);
    if ui.min_rect().height() > 0.5 {
        ui.add_space(d.pick(38.0, 20.0, 12.0));
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    let heading = section_title(ui, d, icon, name).rect;
    ui.add_space(d.pick(10.0, 6.0, 4.0));
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(d.pick(12.0, 10.0, 8.0))
        .inner_margin(d.pick(16, 10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
            options(&mut Options { ui, d, title: heading, count: 0 });
        });
}

/// The title and, at the end of its line, the way back.
fn head(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density) {
    let text = lang.t(Msg::SettingsTitle);
    let back = Button::new(Kind::Secondary, Icon::Back, lang.t(Msg::SettingsBack), d);
    let button = back.measure(ui, f32::INFINITY);
    let room = (ui.available_width() - button.x - 8.0).max(1.0);
    let height = title_height(ui, d, text, room, TitleOptions::default());
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), height.max(button.y)), egui::Sense::hover());
    let at = Rect::from_min_size(pos2(line.left(), line.center().y - height / 2.0), vec2(room, height));
    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| title(ui, d, text, TitleOptions::default()));
    let at = Rect::from_min_size(pos2(line.right() - button.x, line.center().y - button.y / 2.0), button);
    if ui.put(at, back).clicked() {
        leave_settings(ui.ctx(), core);
    }
}

/// The section of the app itself: language, theme and the tips.
fn app(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density) {
    let settings = core.platform.read();
    // Windows' own wish first: it holds with any graphics card.
    let still = if !settings.animations {
        Some(lang.t(Msg::SettingsLessMotion))
    } else if settings.software {
        Some(lang.t(Msg::SettingsNoGraphicsCard))
    } else {
        None
    };
    section(ui, d, Icon::Programs, lang.t(Msg::SettingsApp), |options| {
        let name = lang.t(Msg::SettingsLanguage);
        let languages = [Lang::En, Lang::PtBr];
        let words = ["English", "Português (Brasil)"];
        let size = segments_size(options.ui, &words, d);
        let on = usize::from(lang == Lang::PtBr);
        if let Some(n) = options.option(name, None, size, |ui| segments(ui, egui::Id::unique("settings-language"), name, &words, on, d)) {
            core.choose_language(languages[n]);
        }
        let name = lang.t(Msg::SettingsTheme);
        let themes = [None, Some(egui::Theme::Light), Some(egui::Theme::Dark)];
        let words = [lang.t(Msg::SettingsThemeSystem), lang.t(Msg::SettingsThemeLight), lang.t(Msg::SettingsThemeDark)];
        let size = segments_size(options.ui, &words, d);
        // The choice, not the theme in use.
        let chosen = core.prefs().theme;
        let on = themes.iter().position(|t| *t == chosen).unwrap_or(0);
        if let Some(n) = options.option(name, None, size, |ui| segments(ui, egui::Id::unique("settings-theme"), name, &words, on, d)) {
            core.choose_theme(themes[n]);
        }
        let name = lang.t(Msg::SettingsAnimateTips);
        let on = core.prefs().animate_tips;
        let pressed = options.option(name, still, switch_size(d), |ui| {
            let response = switch(ui, egui::Id::unique("settings-tips"), name, on, d);
            let pressed = response.clicked();
            (response, pressed)
        });
        if pressed {
            core.set_animate_tips(!on);
        }
    });
}

/// The section of the assistant.
fn assistant(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, d: Density) {
    let focus = ui.data_mut(|d| d.remove_temp::<bool>(assistant_wish())).is_some();
    section(ui, d, Icon::Say, lang.t(Msg::AssistTitle), |options| {
        let name = lang.t(Msg::AssistShow);
        let on = core.prefs().assistant_shown;
        let pressed = options.option(name, None, switch_size(d), |ui| {
            let response = switch(ui, egui::Id::unique("settings-assistant"), name, on, d);
            if focus {
                response.request_focus();
                response.scroll_to_me(Some(egui::Align::Center));
                ui.ctx().request_repaint();
            }
            let pressed = response.clicked();
            (response, pressed)
        });
        if pressed {
            core.set_assistant_shown(!on);
        }
        let name = lang.t(Msg::AssistCloses);
        let times = [Some(1), Some(5), None];
        let words = [lang.t(Msg::AssistOneMinute), lang.t(Msg::AssistFiveMinutes), lang.t(Msg::AssistNever)];
        let size = segments_size(options.ui, &words, d);
        let chosen = core.prefs().assistant_closes;
        let on = times.iter().position(|t| *t == chosen).unwrap_or(0);
        if let Some(n) = options.option(name, None, size, |ui| segments(ui, egui::Id::unique("settings-closes"), name, &words, on, d)) {
            core.set_assistant_closes(times[n]);
        }
        let name = lang.t(Msg::AssistShortcut);
        let (key, says) = (lang.t(Msg::AssistShortcutKey), lang.t(Msg::AssistShortcutSays));
        let text = format!("{key}  {says}");
        let p = Palette::of(options.ui);
        let font = Text::Body.font(d);
        let size = options.ui.painter().layout_no_wrap(text.clone(), font.clone(), p.text_2).size().ceil();
        options.option(name, None, size, |ui| {
            let words = egui::RichText::new(&text).font(font).color(p.text_2);
            (ui.add(egui::Label::new(words)), ())
        });
    });
}

pub(super) fn show(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
    // An open menu has Escape first: one still open, or one drawn before this that the same
    // press has just closed.
    let menu = ui.ctx().any_popup_open() || egui::Popup::is_any_open(ui.ctx());
    if !menu && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        leave_settings(ui.ctx(), core);
    }
    let window = ui.ctx().viewport_rect();
    let d = Density::of(window.width(), window.height());
    // The page's own width: the dock's edges.
    let edges = ui.available_rect_before_wrap().x_range();
    ui.scope(|ui| {
        head(ui, lang, core, d);
        ui.add_space(d.pick(12.0, 6.0, 4.0));
        if core.prefs_not_saved() {
            let words = Text::Small.rich(d, lang.t(Msg::SettingsNotSaved)).color(Palette::of(ui).amber);
            ui.add(egui::Label::new(words).wrap());
            ui.add_space(d.pick(8.0, 4.0, 2.0));
        }
        // The scroll bar stands outside the block's edge, so that the edges are the dock's
        // whether it scrolls or not.
        ui.spacing_mut().scroll.bar_inner_margin = 0.0;
        let mut rest = ui.available_rect_before_wrap();
        rest.max.x = edges.max + ui.spacing().scroll.bar_width;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rest), |ui| {
            let scroll = egui::ScrollArea::vertical().id_salt("settings").auto_shrink([false, false]);
            super::kit::scroll(ui, scroll, |ui| {
                ui.set_max_width(edges.span());
                app(ui, lang, core, d);
                assistant(ui, lang, core, d);
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second section, as the next slice adds one, stands apart from the first and has its own
    /// block with a line between its options only.
    #[test]
    fn a_second_section_stands_apart_from_the_first() {
        for (d, gap) in [(Density::Regular, 38.0), (Density::Compact, 20.0), (Density::Tiny, 12.0)] {
            let ctx = egui::Context::default();
            ctx.set_fonts(crate::ui::kit::fonts::definitions());
            let mut shapes = Vec::new();
            for _ in 0..2 {
                let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    for name in ["One", "Two"] {
                        section(ui, d, Icon::Programs, name, |options| {
                            for label in ["first", "second"] {
                                options.option(label, None, switch_size(d), |ui| (switch(ui, egui::Id::unique((name, label)), label, true, d), ()));
                            }
                        });
                    }
                });
                shapes = out.shapes.iter().map(|s| s.shape.clone()).collect();
                out.drop_without_applying_deltas();
            }
            let radius = egui::CornerRadius::same(d.pick(12, 10, 8));
            let blocks: Vec<Rect> = shapes
                .iter()
                .filter_map(|s| match s {
                    egui::Shape::Rect(r) if r.corner_radius == radius && r.stroke.width == 1.0 => Some(r.rect),
                    _ => None,
                })
                .collect();
            let lines = shapes.iter().filter(|s| matches!(s, egui::Shape::LineSegment { .. })).count();
            let second = shapes.iter().find_map(|s| match s {
                egui::Shape::Text(t) if t.galley.job.text == "Two" => Some(t.pos.y),
                _ => None,
            });
            assert_eq!((blocks.len(), lines), (2, 2), "{d:?}");
            let apart = second.expect("the second title") - blocks[0].bottom();
            assert!((apart - gap).abs() <= 4.0, "{d:?}: {apart}");
        }
    }
}
