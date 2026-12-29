//! Every state of the 8 screens with the assistant beside it, at its default place and docked:
//! no two texts and no two controls of the screen overlap, and nothing of the screen is under the
//! panel (slice 17, D6). Nothing is rendered: the shapes and the accessibility tree are read.

use std::sync::Arc;

use eframe::egui::{self, accesskit, accesskit::Role, pos2, Rect};
use wdc_app::platform::Settings;
use wdc_core::i18n::{Lang, Msg};

use crate::core::AppCore;
use crate::states::{self, State};
use crate::ui::WdcApp;

/// The groups of states that are of the 8 screens; a request and a result are the Plan screen's,
/// and have no assistant.
const SCREENS: [&str; 12] =
    ["frame", "space", "growth", "explain", "plan", "approval", "result", "quarantine", "notice", "system", "programs", "agent"];

/// The sizes D6 names, beside the state's own.
const SIZES: [[f32; 2]; 3] = [[1120.0, 720.0], [900.0, 600.0], [640.0, 400.0]];

struct DataDir(std::path::PathBuf);

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn texts(shape: &egui::Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
    match shape {
        // Row by row: a text that goes on from another on the same line is not over it.
        egui::Shape::Text(t) if !t.galley.job.text.trim().is_empty() => {
            for row in &t.galley.rows {
                let ink = row.visuals.mesh_bounds.translate(t.pos.to_vec2() + row.pos.to_vec2());
                let at = ink.intersect(clip);
                if ink.is_positive() && at.is_positive() {
                    out.push((t.galley.job.text.clone(), at));
                }
            }
        }
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, clip, out)),
        _ => {}
    }
}

/// Whether the two share more than a hair each way.
fn overlap(a: Rect, b: Rect) -> bool {
    let shared = a.intersect(b);
    shared.width() > 1.0 && shared.height() > 1.0
}

/// The app drawn by hand: what a frame painted and its accessibility tree.
struct Drawn {
    app: WdcApp,
    ctx: egui::Context,
    size: [f32; 2],
    scale: f32,
    time: f64,
    shapes: Vec<egui::epaint::ClippedShape>,
    nodes: Vec<(accesskit::NodeId, accesskit::Node)>,
}

impl Drawn {
    fn frame(&mut self, events: Vec<egui::Event>) {
        self.time += 0.25;
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), self.size.into())),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(self.scale);
        let app = &mut self.app;
        let out = self.ctx.run_ui(input, |ui| app.draw(ui));
        self.nodes = out.platform_output.accesskit_update.as_ref().expect("accesskit is on").nodes.clone();
        self.shapes = out.shapes.clone();
        out.drop_without_applying_deltas();
    }

    fn rest(&mut self) {
        for _ in 0..6 {
            self.frame(Vec::new());
        }
    }

    /// Presses the first button whose name `is` likes, as assistive technology does.
    fn press(&mut self, is: impl Fn(&str) -> bool) -> bool {
        let found = self.nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label().is_some_and(&is)).map(|(id, _)| *id);
        let Some(target) = found else { return false };
        let request = accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: target,
            data: None,
        };
        self.frame(vec![egui::Event::AccessKitActionRequest(request)]);
        self.rest();
        true
    }

    /// What of the latest frame overlaps.
    fn overlaps(&self, said: &str, wrong: &mut Vec<String>) {
        let rect = |n: &accesskit::Node| n.bounds().map(|b| Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32)));
        let panel = self.nodes.iter().find(|(_, n)| n.role() == Role::Dialog).and_then(|(_, n)| rect(n));
        let ours = |r: Rect| panel.is_some_and(|p| p.expand(1.0).contains(r.center()));
        let mut all = Vec::new();
        for clipped in &self.shapes {
            texts(&clipped.shape, clipped.clip_rect, &mut all);
        }
        let screen: Vec<(String, Rect)> = all.into_iter().filter(|(_, r)| !ours(*r)).collect();
        for (n, (a, at)) in screen.iter().enumerate() {
            if panel.is_some_and(|p| overlap(p.shrink(1.0), *at)) {
                wrong.push(format!("{said}: under the panel: {a:?}"));
            }
            for (b, bt) in &screen[n + 1..] {
                // A row's line is painted again with its status word over it, in its colour.
                let over = at.min.distance(bt.min) < 0.5 && (a.starts_with(b.as_str()) || b.starts_with(a.as_str()));
                if overlap(*at, *bt) && !over {
                    wrong.push(format!("{said}: texts overlap: {a:?} {at:?} and {b:?} {bt:?}"));
                }
            }
        }
        let controls: Vec<(String, Rect)> = self
            .nodes
            .iter()
            .filter(|(_, n)| matches!(n.role(), Role::Button | Role::Tab | Role::CheckBox | Role::RadioButton | Role::Switch | Role::Link))
            .filter_map(|(id, n)| {
                // SAFETY: an id of egui's own tree, so as good as it was when egui made it.
                let id = unsafe { egui::Id::from_high_entropy_bits(id.0) };
                // What of it can be seen and pressed: a row scrolled away is nowhere.
                let at = self.ctx.read_response(id)?.interact_rect;
                (at.is_positive() && !ours(at)).then(|| (n.label().unwrap_or_default().to_string(), at))
            })
            .collect();
        for (n, (a, at)) in controls.iter().enumerate() {
            if panel.is_some_and(|p| overlap(p.shrink(1.0), *at)) {
                wrong.push(format!("{said}: under the panel: the control {a:?}"));
            }
            for (b, bt) in &controls[n + 1..] {
                // A button inside its row is meant; two that cross are not.
                let nested = at.expand(0.5).contains_rect(*bt) || bt.expand(0.5).contains_rect(*at);
                if overlap(*at, *bt) && !nested {
                    wrong.push(format!("{said}: controls overlap: {a:?} {at:?} and {b:?} {bt:?}"));
                }
            }
        }
    }
}

/// Draws one state with the assistant open, checks it, docks it and checks it again. Returns
/// whether the state has an assistant at all.
fn sweep(screen: &str, state: &State, size: [f32; 2], lang: Lang, data: &std::path::Path, wrong: &mut Vec<String>) -> bool {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let core = Arc::new(AppCore::new(ctx.clone(), data.to_path_buf(), lang));
    core.platform.replace(Some(Settings { animations: false, contrast: None, software: false }));
    // The agent of the state, if any, stays connected to the end.
    let _keep = (state.fill)(&core, lang);
    let _agent = state.agent.then(|| crate::demo::connect_agent(&core));
    let app = core.clone();
    let mut drawn = Drawn { app: WdcApp::new(core), ctx, size, scale: state.scale, time: 0.0, shapes: Vec::new(), nodes: Vec::new() };
    drawn.rest();
    if let Some(name) = state.open {
        let label = name.text(lang).replace("{app}", "VS Code");
        drawn.press(|l| l.contains(&label));
    }
    for name in state.presses {
        drawn.press(|l| l == name.text(lang));
    }
    let _late = state.late_agent.then(|| crate::demo::connect_agent(&app));
    drawn.rest();
    // A state may have opened the panel already.
    let open = drawn.press(|l| l == Msg::AssistClose.text(lang));
    if open {
        let said = format!("{screen}-{} {}x{} {} closed", state.name, size[0], size[1], lang.tag());
        drawn.overlaps(&said, wrong);
    }
    if !drawn.press(|l| l == Msg::AssistOpen.text(lang)) {
        return open;
    }
    let said = format!("{screen}-{} {}x{} {}", state.name, size[0], size[1], lang.tag());
    drawn.overlaps(&said, wrong);
    if drawn.press(|l| l == Msg::AssistDock.text(lang)) {
        drawn.overlaps(&format!("{said} docked"), wrong);
    }
    true
}

#[test]
fn no_screen_overlaps_beside_the_assistant_or_beside_it_docked() {
    let data = DataDir(std::env::temp_dir().join(format!("wdc-sweep-{}", std::process::id())));
    let mut wrong = Vec::new();
    let mut swept = 0;
    let only = std::env::var("WDC_SWEEP").ok();
    for (screen, state) in states::all() {
        if !SCREENS.contains(&screen) || state.canvas.is_some() {
            continue;
        }
        if only.as_ref().is_some_and(|o| !format!("{screen}-{}", state.name).contains(o.as_str())) {
            continue;
        }
        let mut sizes = vec![state.size];
        // A state drawn small is of that window; one of the first size is of each.
        if state.size == SIZES[0] && state.scale == 1.0 {
            sizes.extend(&SIZES[1..]);
        }
        for size in sizes {
            for lang in [Lang::En, Lang::PtBr] {
                let folder = data.0.join(format!("{screen}-{}-{}-{}", state.name, size[0], lang.tag()));
                std::fs::create_dir_all(&folder).expect("the data folder");
                if state.held {
                    wdc_core::quarantine::record(&folder, &crate::demo::held()).expect("the held items");
                }
                let begun = std::time::Instant::now();
                swept += usize::from(sweep(screen, &state, size, lang, &folder, &mut wrong));
                eprintln!("{screen}-{} {} {:?}", state.name, size[0], begun.elapsed());
            }
        }
    }
    println!("{swept} states swept");
    assert!(only.is_some() || swept > 500, "{swept}");
    assert!(wrong.is_empty(), "{} findings:\n{}", wrong.len(), wrong.join("\n"));
}
