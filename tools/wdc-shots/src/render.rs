//! Draws each state offscreen in both languages and both themes. Two runs give identical
//! files: a fixed number of frames with a fixed time step (spinners stop at the same angle),
//! motion ended, the state's scale, no pointer, and the activity clock painted over.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use eframe::egui::{self, accesskit::Role};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use image::{Rgba, RgbaImage};
use wdc_core::i18n::{Lang, Msg};

use crate::core::{AppCore, View};
use crate::states::{self, State};
use wdc_app::platform::Settings;
use crate::ui::WdcApp;

/// Frames drawn before the image, a quarter of a second of interface time each.
const STEPS: usize = 12;
/// The one flat colour over the activity clock.
const MASK: Rgba<u8> = Rgba([0x80, 0x00, 0x80, 0xff]);

/// The folder for the app's data, removed when dropped, also when a state panics.
struct DataDir(PathBuf);

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn run(out: &Path, only: Option<&str>) -> Result<ExitCode, String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    if std::fs::read_dir(out).map_err(|e| e.to_string())?.next().is_some() {
        return Err(format!("{} is not empty", out.display()));
    }
    let data = DataDir(std::env::temp_dir().join(format!("wdc-shots-{}", std::process::id())));
    std::fs::create_dir_all(&data.0).map_err(|e| format!("{}: {e}", data.0.display()))?;

    let mut count = 0;
    let mut adapter = None;
    for (screen, state) in states::all() {
        for (lang_tag, lang) in [("en", Lang::En), ("pt", Lang::PtBr)] {
            for (theme_tag, theme) in [("dark", egui::Theme::Dark), ("light", egui::Theme::Light)] {
                let name = format!("{screen}-{}-{lang_tag}-{theme_tag}", state.name);
                if only.is_some_and(|t| !name.contains(t)) {
                    continue;
                }
                let file = out.join(format!("{name}.png"));
                if file.exists() {
                    return Err(format!("two states are named {screen}-{}", state.name));
                }
                let img = match state.canvas {
                    Some(canvas) => paint(&state, canvas, lang, theme),
                    None => {
                        let own = data.0.join(&name);
                        let folder = if state.held { &own } else { &data.0 };
                        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
                        if state.held {
                            wdc_core::quarantine::record(folder, &crate::demo::held()).map_err(|e| format!("{name}: {e}"))?;
                        }
                        draw(&state, lang, theme, folder, &mut adapter)
                    }
                };
                let img = img.map_err(|e| format!("{name}: {e}"))?;
                img.save(file).map_err(|e| format!("{name}: {e}"))?;
                count += 1;
            }
        }
    }
    if count == 0 {
        return Err("no state matches".into());
    }
    println!("adapter: {}", adapter.unwrap_or_else(|| "unknown".into()));
    println!("{count} images in {}", out.display());
    Ok(ExitCode::SUCCESS)
}

fn draw(state: &State, lang: Lang, theme: egui::Theme, data: &Path, adapter: &mut Option<String>) -> Result<RgbaImage, String> {
    let mut filled = None;
    let mut harness: Harness<'_, WdcApp> = HarnessBuilder::default()
        .with_size(state.size)
        .with_pixels_per_point(state.scale)
        .with_theme(theme)
        .with_os(egui::os::OperatingSystem::Windows)
        .with_render_cursor(false)
        // The interface has symbols the fonts lack, and the image must show what it shows.
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        // The product's renderer options, not the harness's own; `wgpu` reads them.
        .with_render_options(Default::default())
        .wgpu()
        .build_eframe(|cc| {
            if let Some(render) = cc.wgpu_render_state.as_ref() {
                let i = render.adapter.get_info();
                *adapter = Some(format!("{} / {:?} / {:?} / {}", i.name, i.backend, i.device_type, i.driver_info));
            }
            let app = Arc::new(AppCore::new(cc.egui_ctx.clone(), data.to_path_buf(), lang));
            // Every image is of the end of a transition, and not of this machine's settings.
            app.platform.replace(Some(Settings { animations: false, contrast: None, software: false }));
            let keep = (state.fill)(&app, lang);
            filled = Some((app.clone(), keep));
            WdcApp::new(app)
        });
    harness.run_steps(STEPS);
    if let Some(name) = state.open {
        // By assistive technology's press: no pointer is over the image.
        // An editor's name is filled in as the demonstration's rows have it.
        harness.query_all_by_label_contains(&name.text(lang).replace("{app}", "VS Code")).next().ok_or("nothing to open")?.click_accesskit();
        harness.run_steps(STEPS);
    }
    let mut img = harness.render()?;
    // The agent, when there is one, stays connected until the image is taken.
    let (app, _keep) = filled.ok_or("the app was not built")?;
    mask_clocks(&harness, &app, lang, &mut img)?;
    Ok(img)
}

/// A state that draws itself with the kit, in the palette of the theme.
struct Painting(states::Canvas, Lang);

impl eframe::App for Painting {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        (self.0.draw)(ui, self.1);
    }
}

/// The interface time one frame of a canvas takes: fine enough to stop on any moment.
const TICK: f32 = 0.005;

fn paint(state: &State, canvas: states::Canvas, lang: Lang, theme: egui::Theme) -> Result<RgbaImage, String> {
    let mut harness: Harness<'_, Painting> = HarnessBuilder::default()
        .with_size(state.size)
        .with_pixels_per_point(state.scale)
        .with_theme(theme)
        .with_os(egui::os::OperatingSystem::Windows)
        .with_render_cursor(false)
        .with_step_dt(TICK)
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .with_render_options(Default::default())
        .wgpu()
        .build_eframe(|cc| {
            crate::ui::kit::install(&cc.egui_ctx);
            Painting(canvas, lang)
        });
    harness.step();
    while harness.ctx.input(|i| i.time) < canvas.at - f64::from(TICK) / 2.0 {
        harness.step();
    }
    harness.render()
}

/// How far past the right of its widget's rect the smoothed edge of a text is painted, in points.
const BLEED: f32 = 2.0;

/// Paints over the clock of every activity entry, where the widget was drawn (a clock that
/// moved still shows as a difference), and [`BLEED`] at its right. Only the Agent screen shows
/// clocks, one label per entry; one scrolled out of the list is not painted over.
fn mask_clocks(harness: &Harness<'_, WdcApp>, app: &AppCore, lang: Lang, img: &mut RgbaImage) -> Result<(), String> {
    let entries = app.log.entries();
    let mut clocks: Vec<&str> = entries.iter().map(|e| e.clock.as_str()).collect();
    clocks.sort_unstable();
    clocks.dedup();
    // The list lies between the page's heading and the navigation. A heading that scrolls with
    // the list may be above the page: the strip ends under its language button.
    let shown = app.shared.lock().unwrap().view == View::Agent;
    let list = shown.then(|| {
        let heading = harness.query_all(By::new().role(Role::Heading)).map(|n| n.rect().bottom()).fold(0.0, f32::max);
        let name = lang.fmt(Msg::AppLanguageIs, &[("name", if lang == Lang::En { "English" } else { "Português (Brasil)" })]);
        let strip = harness.query_all_by_label(&name).map(|n| n.rect().bottom() + 4.0).fold(0.0, f32::max);
        let navigation = harness.query_all_by_label(lang.t(Msg::NavAgent)).map(|n| n.rect().top()).fold(f32::MAX, f32::min);
        (heading.max(strip), navigation - 4.0)
    });
    // Nodes are in points, the image in pixels.
    let scale = harness.ctx.pixels_per_point();
    let mut texts = Vec::new();
    for clipped in &harness.output().shapes {
        painted(&clipped.shape, clipped.clip_rect, &mut texts);
    }
    let mut found = 0;
    for &clock in &clocks {
        for node in harness.query_all_by_label(clock) {
            found += 1;
            let Some((top, bottom)) = list else { continue };
            let r = node.rect();
            let mask = egui::Rect::from_min_max(egui::pos2(r.min.x, r.min.y.max(top)), egui::pos2(r.max.x + BLEED, r.max.y.min(bottom)));
            if !mask.is_positive() {
                continue;
            }
            // Nothing but a clock is hidden by it.
            if let Some((text, at)) = texts.iter().find(|(text, at)| !clocks.contains(&text.as_str()) && at.intersects(mask)) {
                return Err(format!("the mask of {clock} at {mask:?} covers {text:?} at {at:?}"));
            }
            for y in (mask.min.y * scale).floor() as u32..((mask.max.y * scale).ceil() as u32).min(img.height()) {
                for x in (mask.min.x * scale).floor().max(0.0) as u32..((mask.max.x * scale).ceil() as u32).min(img.width()) {
                    img.put_pixel(x, y, MASK);
                }
            }
        }
    }
    if found != if shown { entries.len() } else { 0 } {
        return Err(format!("{found} clock labels for {} activity entries", entries.len()));
    }
    Ok(())
}

/// Each text a shape paints, with where its ink shows.
fn painted(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::Shape::Text(t) => {
            let at = t.visual_bounding_rect().intersect(clip);
            if at.is_positive() {
                out.push((t.galley.job.text.clone(), at));
            }
        }
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| painted(s, clip, out)),
        _ => {}
    }
}
