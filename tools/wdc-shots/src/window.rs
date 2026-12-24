//! window STATE FILE [LANG] [THEME]: the REAL interface in a real window, with the renderer
//! settings of the product's `main.rs` and an injected state. Saves the window's own pixels to
//! FILE after 120 frames and exits. LANG is en (default) or pt; THEME is dark or light, and the
//! system's when not given.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../../crates/wdc-app/src/core.rs"]
mod core;
mod demo;
#[rustfmt::skip]
#[path = "../../../crates/wdc-app/src/ui.rs"]
mod ui;

use eframe::egui;
use std::process::ExitCode;
use wdc_core::i18n::Lang;

const USAGE: &str = "usage: window STATE FILE [en|pt] [dark|light]";
const FRAMES: u32 = 120;

struct Shot {
    ui: ui::WdcApp,
    frames: u32,
    file: String,
    _keep: Option<Box<dyn std::any::Any>>,
}

impl eframe::App for Shot {
    // The core behind this window is the real one: without input nobody can start a scan, a draft
    // or an approval from it, and the pointer cannot change the picture.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        raw.events.clear();
        raw.hovered_files.clear();
        raw.dropped_files.clear();
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.ui.ui(ui, frame);
        ui.ctx().request_repaint();
        self.frames += 1;
        if self.frames == FRAMES {
            let file = self.file.clone();
            ui.ctx().request_screenshot(move |img| {
                let px: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                let (w, h) = (img.width() as u32, img.height() as u32);
                let saved = image::save_buffer(&file, &px, w, h, image::ColorType::Rgba8);
                demo::clean();
                if let Err(e) = saved {
                    eprintln!("{file}: {e}");
                    std::process::exit(1);
                }
                std::process::exit(0);
            });
        }
    }
}

/// Copied from the product's `main.rs`: low power, small memory blocks, one frame in flight.
fn options() -> eframe::NativeOptions {
    const MIB: u64 = 1024 * 1024;
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("WinDevCleaner")
            .with_app_id("WinDevCleaner")
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([640.0, 400.0]),
        ..Default::default()
    };
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.power_preference = wgpu::PowerPreference::LowPower;
        let base = setup.device_descriptor.clone();
        setup.device_descriptor = std::sync::Arc::new(move |adapter| wgpu::DeviceDescriptor {
            memory_hints: wgpu::MemoryHints::Manual {
                suballocated_device_memory_block_size: 4 * MIB..16 * MIB,
            },
            ..base(adapter)
        });
        #[cfg(windows)]
        {
            setup.instance_descriptor.backends = wgpu::Backends::DX12;
        }
    }
    options.wgpu_options.surface = eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY;
    options
}

struct Args {
    state: &'static str,
    file: String,
    lang: Lang,
    theme: Option<egui::Theme>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let (state, file, rest) = match args {
        [state, file, rest @ ..] if rest.len() <= 2 => (state, file, rest),
        _ => return Err(USAGE.into()),
    };
    let state = demo::STATES
        .into_iter()
        .find(|s| s == state)
        .ok_or_else(|| format!("unknown state {state}; one of {}", demo::STATES.join(", ")))?;
    let lang = match rest.first().map(String::as_str) {
        None | Some("en") => Lang::En,
        Some("pt") => Lang::PtBr,
        Some(other) => return Err(format!("unknown language {other}; {USAGE}")),
    };
    let theme = match rest.get(1).map(String::as_str) {
        None => None,
        Some("dark") => Some(egui::Theme::Dark),
        Some("light") => Some(egui::Theme::Light),
        Some(other) => return Err(format!("unknown theme {other}; {USAGE}")),
    };
    Ok(Args {
        state,
        file: file.clone(),
        lang,
        theme,
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args = match parse(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let _cleanup = demo::Cleanup;
    let result = eframe::run_native(
        "WinDevCleaner",
        options(),
        Box::new(move |cc| {
            if let Some(theme) = args.theme {
                cc.egui_ctx.set_theme(theme);
            }
            let (app, keep) = demo::app(cc.egui_ctx.clone(), args.lang, args.state);
            Ok(Box::new(Shot {
                ui: ui::WdcApp::new(app),
                frames: 0,
                file: args.file,
                _keep: keep,
            }))
        }),
    );
    // Reached only when the window closes before the image was saved.
    match result {
        Ok(()) => eprintln!("the window closed before the image was saved"),
        Err(e) => eprintln!("{e}"),
    }
    ExitCode::FAILURE
}
