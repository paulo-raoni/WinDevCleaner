//! shots OUT [NAME...] [--a11y]: offscreen images of the REAL interface (`ui.rs` and `core.rs`
//! of the product, unmodified), named STATE-LANG-THEME-SCALE.png. NAMEs (without `.png`) draw
//! only those; `--a11y` also runs the accessibility check of the test library.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../../crates/wdc-app/src/core.rs"]
mod core;
mod demo;
#[rustfmt::skip]
#[path = "../../../crates/wdc-app/src/ui.rs"]
mod ui;

use eframe::egui;
use egui_kittest::HarnessBuilder;
use std::path::PathBuf;
use std::process::ExitCode;
use wdc_core::i18n::Lang;

const USAGE: &str = "usage: shots OUT [NAME...] [--a11y]";

struct Shot {
    name: String,
    state: &'static str,
    lang: Lang,
    theme: egui::Theme,
    scale: f32,
}

fn all_shots() -> Vec<Shot> {
    let mut all = vec![];
    for state in demo::STATES {
        for (lt, lang) in [("en", Lang::En), ("pt", Lang::PtBr)] {
            for (tt, theme) in [("dark", egui::Theme::Dark), ("light", egui::Theme::Light)] {
                for scale in [1.0f32, 1.25, 1.5, 2.0] {
                    all.push(Shot {
                        name: format!("{state}-{lt}-{tt}-{}", (scale * 100.0) as u32),
                        state,
                        lang,
                        theme,
                        scale,
                    });
                }
            }
        }
    }
    all
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut a11y = false;
    let mut positional = vec![];
    for arg in args {
        match arg.as_str() {
            "--a11y" => a11y = true,
            s if s.starts_with("--") => return Err(format!("unknown argument {s}; {USAGE}")),
            _ => positional.push(arg),
        }
    }
    let Some((out, only)) = positional.split_first() else {
        return Err(USAGE.into());
    };
    let mut shots = all_shots();
    if let Some(n) = only.iter().find(|n| !shots.iter().any(|s| s.name == **n)) {
        return Err(format!("no image is named {n}"));
    }
    if !only.is_empty() {
        shots.retain(|s| only.contains(&s.name));
    }
    let out = PathBuf::from(out);
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let _cleanup = demo::Cleanup;
    for shot in shots {
        let mut keep = None;
        let mut harness = HarnessBuilder::default()
            .with_size([1120.0, 720.0])
            .with_pixels_per_point(shot.scale)
            .with_theme(shot.theme)
            .with_os(egui::os::OperatingSystem::Windows)
            .with_accessibility_check(a11y)
            // The product's renderer options, not the test library's; before `wgpu()`.
            .with_render_options(Default::default())
            // A character no font has is drawn as a box, as in the product; the test library
            // would panic instead. The Explain view has such characters.
            .allow_missing_glyphs()
            .wgpu()
            .build_eframe(|cc| {
                let (app, k) = demo::app(cc.egui_ctx.clone(), shot.lang, shot.state);
                keep = k;
                ui::WdcApp::new(app)
            });
        harness.run();
        let img = harness
            .render()
            .map_err(|e| format!("{}: {e}", shot.name))?;
        img.save(out.join(format!("{}.png", shot.name)))
            .map_err(|e| format!("{}: {e}", shot.name))?;
        println!("{}\t{}x{}", shot.name, img.width(), img.height());
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
