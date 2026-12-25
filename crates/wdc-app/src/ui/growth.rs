//! "What grew?".

use std::sync::Arc;

use eframe::egui::{self, vec2, Align, Color32, Layout};

use wdc_core::diff::{Change, Diff};
use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use super::kit::{Density, Palette, Text};
use crate::core::AppCore;

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    /// "What grew?": the latest comparison, new and grown folders first.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let diff = core.shared.lock().unwrap().growth.diff.clone();
        let d = match diff {
            Some(Ok(d)) => d,
            _ => {
                ui.label(lang.t(Msg::AppGrowthNone));
                return;
            }
        };
        let window = ui.ctx().viewport_rect().size();
        let density = Density::of(window.x, window.y);
        let header = lang.fmt(
            Msg::AppGrowthHeader,
            &[("from", &when(&d.from.created)), ("to", &when(&d.to.created)), ("delta", &signed(d.delta_bytes))],
        );
        ui.label(Text::Heading.rich(density, header));
        ui.add_space(8.0);
        super::kit::scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
            changes(ui, lang, density, &d);
        });
    }
}

/// The folders that changed, how many more did, and the large files.
fn changes(ui: &mut egui::Ui, lang: Lang, density: Density, d: &Diff) {
    let p = Palette::of(ui);
    if d.dirs.is_empty() {
        ui.label(lang.fmt(Msg::AppGrowthNothing, &[("min", &fmt::bytes(d.min_bytes))]));
    }
    for c in &d.dirs {
        let word = match c.change {
            Change::New => Msg::AppGrowthNew,
            Change::Grown => Msg::AppGrowthGrown,
            Change::Shrunk => Msg::AppGrowthShrunk,
            Change::Removed => Msg::AppGrowthRemoved,
        };
        row(ui, density, (c.delta_bytes, colour(&p, c.delta_bytes)), lang.t(word), &c.path);
    }
    if d.more > 0 {
        let more = match d.more {
            1 => lang.t(Msg::AppGrowthMoreOne).to_string(),
            n => lang.fmt(Msg::AppGrowthMore, &[("n", &fmt::count(n as u64))]),
        };
        ui.label(Text::Small.rich(density, more).color(p.text_3));
    }
    if !d.files.is_empty() {
        ui.add_space(12.0);
        ui.label(Text::Heading.rich(density, lang.t(Msg::AppGrowthFiles)));
        ui.add_space(4.0);
        for f in &d.files {
            let word = if f.change == Change::New { Msg::AppGrowthNewFile } else { Msg::AppGrowthGrown };
            row(ui, density, (f.delta_bytes, colour(&p, f.delta_bytes)), lang.t(word), &f.path);
        }
    }
}

fn colour(p: &Palette, delta: i64) -> Color32 {
    if delta > 0 {
        p.red
    } else {
        p.teal
    }
}

/// One change, in columns: by how much, what happened, and where.
fn row(ui: &mut egui::Ui, density: Density, delta: (i64, Color32), word: &str, path: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let size = vec2(density.pick(88.0, 80.0, 72.0), 0.0);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Min), |ui| {
            ui.set_min_width(size.x);
            ui.label(Text::Strong.rich(density, signed(delta.0)).color(delta.1));
        });
        let what = vec2(density.pick(72.0, 64.0, 56.0), 0.0);
        ui.allocate_ui_with_layout(what, Layout::top_down(Align::Min), |ui| {
            ui.set_width(what.x);
            ui.label(Text::Body.rich(density, word));
        });
        ui.vertical(|ui| {
            ui.add(egui::Label::new(Text::Mono.rich(density, path)).wrap());
        });
    });
}

/// A snapshot's time, `2030-01-02T03:04:05Z`, as `2030-01-02 03:04 UTC`.
fn when(created: &str) -> String {
    match (created.get(..10), created.get(11..16)) {
        (Some(day), Some(time)) if created.ends_with('Z') => format!("{day} {time} UTC"),
        _ => created.to_string(),
    }
}

fn signed(delta: i64) -> String {
    let sign = if delta < 0 { "-" } else { "+" };
    format!("{sign}{}", fmt::bytes(delta.unsigned_abs()))
}

#[cfg(test)]
#[path = "growth_tests.rs"]
mod tests;
