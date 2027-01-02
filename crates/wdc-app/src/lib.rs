//! The desktop app as a library, so that the screenshot tool can draw its real screens. The
//! binary only calls [`run`].

pub mod core;
pub mod platform;
mod savings;
pub mod ui;

#[cfg(test)]
mod assistant_tests;
#[cfg(test)]
mod balloon_tests;
#[cfg(test)]
mod conversation_tests;
#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod grid_tests;
#[cfg(test)]
mod memory_tests;
#[cfg(test)]
mod minimum_tests;
#[cfg(test)]
mod ready_tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod quarantine_tests;
#[cfg(test)]
mod scenarios;
#[cfg(test)]
mod screen_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod small_tests;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tips_tests;
#[cfg(test)]
mod units_tests;

use std::path::PathBuf;
use std::sync::Arc;

use wdc_core::i18n::Lang;

use crate::savings::Savings;

const MIB: u64 = 1024 * 1024;

/// The window and taskbar icon (the same drawing as the executable's resource icon).
fn window_icon() -> eframe::egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon-256.png")).unwrap_or_default()
}

/// The language `--lang` asks for, the last one that says a language.
fn lang_asked(args: &[String]) -> Option<Lang> {
    let mut asked = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--lang" {
            if let Some(l) = args.get(i + 1).and_then(|v| Lang::parse(v)) {
                asked = Some(l);
            }
            i += 1;
        }
        i += 1;
    }
    asked
}

/// The app as it opens: in the language `--lang` asks for, else the one kept, else Windows';
/// in the theme kept, set before the first frame; and with what the Space screen says of the disk
/// before any scan.
fn opened(ctx: eframe::egui::Context, data_dir: PathBuf, asked: Option<Lang>) -> Arc<core::AppCore> {
    let kept = core::prefs::Prefs::read(&data_dir);
    let lang = asked.or(kept.language).unwrap_or_else(Lang::detect);
    let app = Arc::new(core::AppCore::new(ctx, data_dir, lang));
    app.adopt_prefs(kept);
    app.refresh_space();
    app
}

/// The device egui-wgpu would ask for, asking for less memory.
fn device_descriptor(base: wgpu::DeviceDescriptor<'static>, savings: Savings) -> wgpu::DeviceDescriptor<'static> {
    let limits = base.required_limits.clone();
    wgpu::DeviceDescriptor {
        // The smallest GPU memory blocks wgpu allows (4 MiB) instead of the 128/64 MiB ones it
        // reserves by default: a window of text and boxes needs a few megabytes, and on
        // integrated GPUs and the software renderer those blocks are the process' own memory.
        memory_hints: wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: 4 * MIB..16 * MIB },
        required_limits: wgpu::Limits { max_non_sampler_bindings: savings.bindings(limits.max_non_sampler_bindings), ..limits },
        ..base
    }
}

/// The window and the renderer the app runs with.
fn native_options(savings: Savings) -> eframe::NativeOptions {
    let mut options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("WinDevCleaner")
            .with_app_id("WinDevCleaner")
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size(ui::SMALLEST_WINDOW)
            .with_icon(window_icon()),
        ..Default::default()
    };
    // The integrated GPU (or Windows' software renderer) is plenty for this window; never
    // wake a discrete GPU for it.
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.power_preference = wgpu::PowerPreference::LowPower;
        let base = setup.device_descriptor.clone();
        setup.device_descriptor = Arc::new(move |adapter| device_descriptor(base(adapter), savings));
        setup.instance_descriptor.flags = savings.flags(setup.instance_descriptor.flags);
        #[cfg(windows)]
        {
            setup.instance_descriptor.backends = wgpu::Backends::DX12;
        }
    }

    // One frame in flight: egui's own advice for GUIs with little GPU work, and one fewer
    // window-sized buffer held in memory.
    options.wgpu_options.surface = eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY;
    options
}

/// Opens the window and the agent link.
pub fn run() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let asked = lang_asked(&args);

    eframe::run_native(
        "WinDevCleaner",
        native_options(savings::get()),
        Box::new(move |cc| {
            let data_dir = wdc_core::scope::data_dir();
            let app = opened(cc.egui_ctx.clone(), data_dir, asked);
            if let Some(render) = cc.wgpu_render_state.as_ref() {
                app.platform.set_software(render.adapter.get_info().device_type == wgpu::DeviceType::Cpu);
            }
            core::start_agent_link(&app);
            Ok(Box::new(ui::WdcApp::new(app)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use wdc_testkit::guard_assert;

    use super::*;

    #[test]
    fn the_app_opens_knowing_its_disk() {
        let base = wdc_testkit::fresh_dir("app-opened");
        let app = opened(eframe::egui::Context::default(), base.clone(), Some(Lang::En));
        let disk = app.shared.lock().unwrap().space.disk.clone();
        wdc_testkit::remove_tree(&base);
        assert!(disk.is_some());
    }

    fn setup(without: Option<&str>) -> eframe::egui_wgpu::WgpuSetupCreateNew {
        match native_options(Savings::parse(without)).wgpu_options.wgpu_setup {
            eframe::egui_wgpu::WgpuSetup::CreateNew(setup) => setup,
            _ => panic!("the app makes its own device"),
        }
    }

    #[test]
    fn the_app_asks_for_a_small_descriptor_heap() {
        let asked = |without| device_descriptor(Default::default(), Savings::parse(without)).required_limits;
        let bindings = asked(None).max_non_sampler_bindings;
        guard_assert!("gpu-heap", bindings == 4096, "{bindings} bindings asked for");
        assert_eq!(asked(Some("heap")), wgpu::Limits::default());
    }

    #[test]
    fn the_app_takes_only_the_check_of_indirect_draws_off_wgpu() {
        let indirect = wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL;
        let as_built = setup(Some("indirect")).instance_descriptor.flags;
        assert!(as_built.contains(indirect), "{as_built:?}");
        let flags = setup(None).instance_descriptor.flags;
        guard_assert!("gpu-indirect", flags == as_built - indirect, "{flags:?}, as built {as_built:?}");
    }

    /// The device as `run` asks for it, of Windows' software renderer: it opens with the limit.
    #[cfg(windows)]
    #[test]
    fn a_device_opens_with_what_the_app_asks_for() {
        use std::future::Future;

        fn ready<T>(future: impl Future<Output = T>) -> T {
            let mut future = std::pin::pin!(future);
            let mut context = std::task::Context::from_waker(std::task::Waker::noop());
            loop {
                if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
                    return value;
                }
                std::thread::yield_now();
            }
        }
        let setup = setup(None);
        let instance = wgpu::Instance::new(setup.instance_descriptor);
        let software = wgpu::RequestAdapterOptions { force_fallback_adapter: true, ..Default::default() };
        let adapter = ready(instance.request_adapter(&software)).expect("Windows' software renderer");
        let descriptor = (setup.device_descriptor)(&adapter);
        assert_eq!(descriptor.required_limits.max_non_sampler_bindings, 4096);
        ready(adapter.request_device(&descriptor)).expect("a device with what the app asks for");
    }
}
