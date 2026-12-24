//! "What grew?".

use std::sync::Arc;

use eframe::egui::{self, Color32, RichText};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};

use crate::core::AppCore;

#[derive(Default)]
pub(super) struct Screen {}

impl Screen {
    /// "What grew?": the latest comparison, new and grown folders first.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        use wdc_core::diff::Change;
        let diff = core.shared.lock().unwrap().growth.diff.clone();
        let d = match diff {
            Some(Ok(d)) => d,
            _ => {
                ui.label(lang.t(Msg::AppGrowthNone));
                return;
            }
        };
        ui.label(
            RichText::new(lang.fmt(
                Msg::CliDiffHeader,
                &[("from", &d.from.created), ("to", &d.to.created), ("delta", &signed(d.delta_bytes))],
            ))
            .strong(),
        );
        if d.dirs.is_empty() {
            ui.label(lang.fmt(Msg::CliDiffNone, &[("min", &fmt::bytes(d.min_bytes))]));
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("growth").striped(true).num_columns(3).show(ui, |ui| {
                for c in &d.dirs {
                    let color = if c.delta_bytes > 0 { Color32::from_rgb(0xeb, 0x57, 0x57) } else { Color32::from_rgb(0x27, 0xae, 0x60) };
                    ui.label(RichText::new(signed(c.delta_bytes)).monospace().color(color));
                    ui.label(lang.t(match c.change {
                        Change::New => Msg::DiffNew,
                        Change::Grown => Msg::DiffGrown,
                        Change::Shrunk => Msg::DiffShrunk,
                        Change::Removed => Msg::DiffRemoved,
                    }));
                    ui.label(RichText::new(&c.path).monospace());
                    ui.end_row();
                }
            });
            if d.more > 0 {
                ui.label(RichText::new(lang.fmt(Msg::CliDiffMore, &[("n", &d.more.to_string())])).weak());
            }
            if !d.files.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new(lang.t(Msg::CliDiffFiles)).strong());
                for f in &d.files {
                    ui.label(RichText::new(format!("{:>11}  {}", signed(f.delta_bytes), f.path)).monospace());
                }
            }
        });
    }
}

fn signed(delta: i64) -> String {
    let sign = if delta < 0 { "-" } else { "+" };
    format!("{sign}{}", fmt::bytes(delta.unsigned_abs()))
}
