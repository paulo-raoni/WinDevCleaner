//! "Where is my space?": the Scan button, the running scan or the last one's summary, and the
//! tree of the scan.

use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::scan::ScanReport;

use super::kit::widgets::{Button, Kind};
use super::kit::{Density, Icon, Palette};
use crate::core::notice::{shown_name, shown_path};
use crate::core::{AppCore, ScanBy, ScanProgress};

/// Under this height the whole page scrolls.
const SHORT: f32 = 220.0;

/// Children shown per folder before "... and N more".
const MAX_CHILDREN: usize = 300;

#[derive(Default)]
pub(super) struct Screen {
    /// The "Scan faster" switch: off at every start, not saved.
    scan_faster: bool,
    seen_focus: u64,
    /// Folders to force open once, so the view follows the agent.
    open_path: HashSet<u32>,
    focus_node: Option<u32>,
    /// A folder whose "?" was pressed this frame.
    pending_explain: Option<u32>,
}

impl Screen {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let (loaded, focus, focus_seq, scanning) = {
            let s = core.shared.lock().unwrap();
            let loaded = s.space.loaded.as_ref().map(|l| (l.report.clone(), l.children.clone()));
            (loaded, s.space.focus, s.space.focus_seq, s.space.scanning.clone())
        };
        // Where little height is left the whole page scrolls, not the tree alone.
        let short = ui.available_height() < SHORT;
        let page = |screen: &mut Screen, ui: &mut egui::Ui| {
            screen.controls(ui, lang, core, scanning.is_some());
            status(ui, lang, scanning.as_ref(), core);
            ui.add_space(8.0);
            let Some((report, children)) = &loaded else {
                ui.label(lang.t(Msg::AppNoScanYet));
                return;
            };
            screen.follow(report, focus, focus_seq);
            if short {
                screen.tree(ui, lang, report, children);
            } else {
                super::kit::scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
                    screen.tree(ui, lang, report, children);
                });
            }
        };
        if short {
            super::kit::scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| page(self, ui));
        } else {
            page(self, ui);
        }
        if let (Some(n), Some((report, _))) = (self.pending_explain.take(), &loaded) {
            core.start_explain(report.dir_path(n));
        }
    }

    /// Opens the folders down to the one the view should show, once each time it changes.
    fn follow(&mut self, report: &ScanReport, focus: Option<u32>, focus_seq: u64) {
        if focus_seq != self.seen_focus {
            self.seen_focus = focus_seq;
            self.open_path.clear();
            self.focus_node = focus;
            let mut n = focus;
            while let Some(i) = n {
                self.open_path.insert(i);
                let p = report.dirs[i as usize].parent;
                n = if p == wdc_core::scan::NO_PARENT { None } else { Some(p) };
            }
        }
    }

    /// Every root of the scan with what is open below it.
    fn tree(&mut self, ui: &mut egui::Ui, lang: Lang, report: &ScanReport, children: &[Vec<u32>]) {
        // A row too long for the window ends in an ellipsis, whole in its tooltip and name: it
        // never widens the page past its scroll bar.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        for r in &report.roots {
            match r.node {
                Some(n) => self.node(ui, lang, report, children, n, report.dirs[n as usize].bytes),
                None => {
                    ui.label(shown_path(&format!("{}: {}", r.path, r.error.clone().unwrap_or_default())));
                }
            }
        }
    }

    /// The Scan button, "Scan faster" and what a scan never does.
    fn controls(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>, scanning: bool) {
        let window = ui.ctx().viewport_rect().size();
        let d = Density::of(window.x, window.y);
        ui.horizontal_wrapped(|ui| {
            let scan = Button::new(Kind::Quiet, Icon::Disk, lang.t(Msg::AppScan), d);
            if ui.add_enabled(!scanning, scan).clicked() {
                core.start_human_scan(self.scan_faster);
            }
            // A box with nothing in it is seen by its outline alone.
            let own = ui.visuals().widgets.inactive.bg_stroke.color;
            ui.visuals_mut().widgets.inactive.bg_stroke.color = Palette::of(ui).outline;
            ui.checkbox(&mut self.scan_faster, lang.t(Msg::AppScanFaster)).on_hover_text(lang.t(Msg::AppScanFasterHint));
            ui.visuals_mut().widgets.inactive.bg_stroke.color = own;
        });
        ui.label(RichText::new(lang.t(Msg::AppReadOnlyNote)).weak());
    }

    fn node(&mut self, ui: &mut egui::Ui, lang: Lang, report: &ScanReport, children: &[Vec<u32>], n: u32, parent_bytes: u64) {
        let d = &report.dirs[n as usize];
        let share = if parent_bytes > 0 { d.bytes as f32 / parent_bytes as f32 } else { 0.0 };
        let text = format!(
            "{:>10}  {:>4.0}%  {}   ({})",
            fmt::bytes(lang, d.bytes),
            share * 100.0,
            shown_path(&d.name),
            lang.fmt(Msg::AppFiles, &[("n", &fmt::count(lang, d.files))])
        );
        let kids = &children[n as usize];
        let focused = self.focus_node == Some(n);
        // Forced opening happens once per node; then the human is free to collapse it.
        let force = self.open_path.remove(&n);
        let label = if focused { RichText::new(text).monospace().strong() } else { RichText::new(text).monospace() };
        let explain_tip = lang.t(Msg::AppTabExplain);
        if kids.is_empty() {
            let resp = ui
                .horizontal(|ui| {
                    if ui.small_button("?").on_hover_text(explain_tip).clicked() {
                        self.pending_explain = Some(n);
                    }
                    ui.label(label)
                })
                .inner;
            if focused && force {
                resp.scroll_to_me(Some(egui::Align::Center));
            }
            return;
        }
        let id = ui.make_persistent_id(("dir", n));
        let mut state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, d.parent == wdc_core::scan::NO_PARENT);
        if force {
            state.set_open(true);
        }
        let (_, header, _) = state
            .show_header(ui, |ui| {
                if ui.small_button("?").on_hover_text(explain_tip).clicked() {
                    self.pending_explain = Some(n);
                }
                ui.label(label)
            })
            .body(|ui| {
                for &k in kids.iter().take(MAX_CHILDREN) {
                    self.node(ui, lang, report, children, k, d.bytes);
                }
                if kids.len() > MAX_CHILDREN {
                    ui.label(
                        RichText::new(lang.fmt(Msg::AppMoreItems, &[("n", &fmt::count(lang, (kids.len() - MAX_CHILDREN) as u64))]))
                            .weak(),
                    );
                }
            });
        if focused && force {
            header.response.scroll_to_me(Some(egui::Align::Center));
        }
    }
}

/// The running scan's figures and who started it.
pub(super) fn scan_figures(lang: Lang, sp: &ScanProgress) -> String {
    let who = match &sp.by {
        ScanBy::Human => lang.t(Msg::AppHumanScan).to_string(),
        ScanBy::Agent(name) => shown_name(name),
    };
    let figures = [("files", fmt::count(lang, sp.progress.files)), ("size", fmt::bytes(lang, sp.progress.bytes_on_disk))];
    let figures: Vec<(&str, &str)> = figures.iter().map(|(name, value)| (*name, value.as_str())).collect();
    format!("{} ({who})", lang.fmt(Msg::AppScanning, &figures))
}

/// The scan as it runs, with where it is, else what the last one found.
fn status(ui: &mut egui::Ui, lang: Lang, scanning: Option<&ScanProgress>, core: &Arc<AppCore>) {
    if let Some(sp) = scanning {
        ui.label(scan_figures(lang, sp));
        let current = if sp.progress.current.is_empty() { &sp.target } else { &sp.progress.current };
        ui.add(egui::Label::new(RichText::new(shown_path(current)).monospace().weak()).truncate());
        return;
    }
    let s = core.shared.lock().unwrap();
    if let Some(l) = &s.space.loaded {
        let t = &l.report.totals;
        ui.label(lang.fmt(
            Msg::AppScanSummary,
            &[
                ("size", &fmt::bytes(lang, t.bytes_on_disk)),
                ("files", &fmt::count(lang, t.files)),
                ("dirs", &fmt::count(lang, t.dirs)),
                ("secs", &fmt::seconds(lang, l.report.duration_ms)),
            ],
        ));
    }
}

#[cfg(test)]
#[path = "space_tests.rs"]
mod tests;
