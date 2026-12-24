//! Draws each state offscreen in both languages and both themes. Two runs give identical
//! files: a fixed number of frames with a fixed time step (spinners stop at the same angle),
//! motion ended, the state's scale, no pointer, and the activity clock painted over.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, HarnessBuilder};
use image::{Rgba, RgbaImage};
use wdc_core::i18n::Lang;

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
                let img = draw(&state, lang, theme, &data.0, &mut adapter).map_err(|e| format!("{name}: {e}"))?;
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
    let mut img = harness.render()?;
    // The agent, when there is one, stays connected until the image is taken.
    let (app, _keep) = filled.ok_or("the app was not built")?;
    mask_clocks(&harness, &app, &mut img)?;
    Ok(img)
}

/// Paints over the clock of every activity entry, where the widget was drawn (a clock that
/// moved still shows as a difference). Fails unless it finds exactly one label per entry.
fn mask_clocks(harness: &Harness<'_, WdcApp>, app: &AppCore, img: &mut RgbaImage) -> Result<(), String> {
    let entries = app.log.entries();
    let mut clocks: Vec<&str> = entries.iter().map(|e| e.clock.as_str()).collect();
    clocks.sort_unstable();
    clocks.dedup();
    let mut found = 0;
    for clock in clocks {
        for node in harness.query_all_by_label(clock) {
            let r = node.rect();
            let inside = r.min.x >= 0.0 && r.min.y >= 0.0 && r.max.x <= img.width() as f32 && r.max.y <= img.height() as f32;
            if !inside {
                return Err(format!("a clock label is not inside the image: {r:?}"));
            }
            for y in r.min.y.floor() as u32..r.max.y.ceil() as u32 {
                for x in r.min.x.floor() as u32..r.max.x.ceil() as u32 {
                    img.put_pixel(x, y, MASK);
                }
            }
            found += 1;
        }
    }
    // An open request has the window to itself: there is no activity panel to paint over.
    let on_request = {
        let s = app.shared.lock().unwrap();
        s.view == View::Plan && s.approval.approval.is_some()
    };
    if found != if on_request { 0 } else { entries.len() } {
        return Err(format!("{found} clock labels for {} activity entries", entries.len()));
    }
    Ok(())
}
