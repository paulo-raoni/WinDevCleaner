//! "Where is my space?": the tree of the scan, and the status line: the running scan or the last scan's summary.

use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui::{self, RichText};

use wdc_core::fmt;
use wdc_core::i18n::{Lang, Msg};
use wdc_core::scan::ScanReport;

use crate::core::{AppCore, ScanBy};

/// Children shown per folder before "... and N more".
const MAX_CHILDREN: usize = 300;

#[derive(Default)]
pub(super) struct Screen {
    seen_focus: u64,
    /// Folders to force open once, so the view follows the agent.
    open_path: HashSet<u32>,
    focus_node: Option<u32>,
    /// A folder whose "?" was pressed this frame.
    pending_explain: Option<u32>,
}

impl Screen {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
        let (loaded, focus, focus_seq) = {
            let s = core.shared.lock().unwrap();
            (s.space.loaded.as_ref().map(|l| (l.report.clone(), l.children.clone())), s.space.focus, s.space.focus_seq)
        };
        let Some((report, children)) = loaded else {
            ui.label(lang.t(Msg::AppNoScanYet));
            return;
        };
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
        super::kit::scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
            for r in &report.roots {
                match r.node {
                    Some(n) => self.node(ui, lang, &report, &children, n, report.dirs[n as usize].bytes),
                    None => {
                        ui.label(format!("{}: {}", r.path, r.error.clone().unwrap_or_default()));
                    }
                }
            }
        });
        if let Some(n) = self.pending_explain.take() {
            core.start_explain(report.dir_path(n));
        }
    }

    fn node(&mut self, ui: &mut egui::Ui, lang: Lang, report: &ScanReport, children: &[Vec<u32>], n: u32, parent_bytes: u64) {
        let d = &report.dirs[n as usize];
        let share = if parent_bytes > 0 { d.bytes as f32 / parent_bytes as f32 } else { 0.0 };
        let text = format!(
            "{:>10}  {:>4.0}%  {}   ({})",
            fmt::bytes(d.bytes),
            share * 100.0,
            d.name,
            lang.fmt(Msg::AppFiles, &[("n", &fmt::count(d.files))])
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
                        RichText::new(lang.fmt(Msg::AppMoreItems, &[("n", &fmt::count((kids.len() - MAX_CHILDREN) as u64))]))
                            .weak(),
                    );
                }
            });
        if focused && force {
            header.response.scroll_to_me(Some(egui::Align::Center));
        }
    }
}

/// The bottom line: the scan as it runs, else what the last one found.
pub(super) fn status_line(ui: &mut egui::Ui, lang: Lang, core: &Arc<AppCore>) {
    let s = core.shared.lock().unwrap();
    if let Some(sp) = &s.space.scanning {
        let who = match &sp.by {
            ScanBy::Human => lang.t(Msg::AppHumanScan).to_string(),
            ScanBy::Agent(name) => name.clone(),
        };
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(format!(
                "{} ({who})  {}",
                lang.fmt(
                    Msg::AppScanning,
                    &[("files", &fmt::count(sp.progress.files)), ("size", &fmt::bytes(sp.progress.bytes_on_disk))]
                ),
                if sp.progress.current.is_empty() { &sp.target } else { &sp.progress.current }
            ));
        });
    } else if let Some(l) = &s.space.loaded {
        let t = &l.report.totals;
        ui.label(lang.fmt(
            Msg::AppScanSummary,
            &[
                ("size", &fmt::bytes(t.bytes_on_disk)),
                ("files", &fmt::count(t.files)),
                ("dirs", &fmt::count(t.dirs)),
                ("secs", &format!("{:.1}", l.report.duration_ms as f64 / 1000.0)),
            ],
        ));
    } else {
        ui.label(" ");
    }
}
