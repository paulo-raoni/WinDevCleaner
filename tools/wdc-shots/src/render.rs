//! Draws each state offscreen in both languages and both themes. Two runs give identical
//! files: a fixed number of frames with a fixed time step (spinners stop at the same angle),
//! motion ended, the state's scale, no pointer but the one that brings up a tip, and the activity
//! clock painted over.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use eframe::egui::{self, accesskit::Role, text::LayoutJob, TextFormat};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use image::{Rgba, RgbaImage};
use wdc_core::i18n::{Lang, Msg};

use crate::core::{AppCore, View};
use crate::states::{self, State};
use wdc_app::platform::Settings;
use crate::ui::kit::{Density, Text};
use crate::ui::WdcApp;

/// Frames drawn before the image, a quarter of a second of interface time each.
const STEPS: usize = 12;
/// The interface time one frame of a state with a tip takes, fine enough to stop on a moment.
const TIP_TICK: f32 = 0.05;
/// The one flat colour over the activity clock.
const MASK: Rgba<u8> = Rgba([0x80, 0x00, 0x80, 0xff]);

/// The folder for the app's data, removed when dropped, also when a state panics.
pub struct DataDir(pub PathBuf);

impl DataDir {
    /// An empty folder of this run's own in the system's temporary folder.
    pub fn new(tag: &str) -> Result<DataDir, String> {
        let data = DataDir(std::env::temp_dir().join(format!("wdc-shots-{tag}-{}", std::process::id())));
        std::fs::create_dir_all(&data.0).map_err(|e| format!("{}: {e}", data.0.display()))?;
        Ok(data)
    }
}

/// What `render` changes in every state, and how `gallery` draws.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Options {
    /// The window in points, in place of the state's.
    pub size: Option<[f32; 2]>,
    /// Pixels per point, in place of the state's.
    pub scale: Option<f32>,
    /// Draws in high contrast, as `approval-high-contrast` does.
    pub contrast: bool,
    /// The activity clocks are painted with the background, not with the flat mark.
    pub quiet_clocks: bool,
}

impl Options {
    fn apply(self, mut state: State) -> State {
        state.size = self.size.unwrap_or(state.size);
        state.scale = self.scale.unwrap_or(state.scale);
        state
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn run(out: &Path, only: Option<&str>, options: Options) -> Result<ExitCode, String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    if std::fs::read_dir(out).map_err(|e| e.to_string())?.next().is_some() {
        return Err(format!("{} is not empty", out.display()));
    }
    let data = DataDir::new("render")?;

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
                let img = image_of(&state, &name, lang, theme, &data.0, options, &mut adapter);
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

/// One state drawn: the app with its data in `data` (a folder of the state's own where it holds a
/// quarantine), or the state's canvas.
pub fn image_of(
    state: &State,
    name: &str,
    lang: Lang,
    theme: egui::Theme,
    data: &Path,
    options: Options,
    adapter: &mut Option<String>,
) -> Result<RgbaImage, String> {
    let state = &options.apply(state.copy());
    if let Some(canvas) = state.canvas {
        return paint(state, canvas, lang, theme);
    }
    let own = data.join(name);
    let folder = if state.held { &own } else { data };
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    if state.held {
        wdc_core::quarantine::record(folder, &crate::demo::held()).map_err(|e| format!("{name}: {e}"))?;
    }
    draw(state, lang, theme, folder, options, adapter)
}

fn draw(state: &State, lang: Lang, theme: egui::Theme, data: &Path, options: Options, adapter: &mut Option<String>) -> Result<RgbaImage, String> {
    let mut filled = None;
    let mut builder = HarnessBuilder::default();
    if state.tip.is_some() || state.flight.is_some() {
        builder = builder.with_step_dt(TIP_TICK);
    }
    let mut harness: Harness<'_, WdcApp> = builder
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
            let mut keep = (state.fill)(&app, lang);
            if state.agent {
                keep = Some(crate::demo::connect_agent(&app));
            }
            if options.contrast {
                let settings = app.platform.read();
                app.platform.replace(Some(Settings { contrast: Some(crate::demo::high_contrast_black()), ..settings }));
            }
            if app.shared.lock().unwrap().view == View::Agent {
                warm_clocks(&cc.egui_ctx);
            }
            filled = Some((app.clone(), keep));
            WdcApp::new(app)
        });
    harness.run_steps(STEPS);
    if let Some(name) = state.open {
        // By assistive technology's press: no pointer is over the image.
        // An editor's name is filled in as the demonstration's rows have it.
        let label = name.text(lang).replace("{app}", "VS Code");
        harness.query_all_by_label_contains(&label).next().ok_or("nothing to open")?.click_accesskit();
        harness.run_steps(STEPS);
        if state.focused {
            harness.query_all_by_label_contains(&label).next().ok_or("nothing to focus")?.focus();
            harness.run_steps(STEPS);
        }
    }
    if let Some(name) = state.then_open {
        harness.query_all_by_label_contains(name.text(lang)).next().ok_or("nothing more to open")?.click_accesskit();
        harness.run_steps(STEPS);
    }
    if let Some(name) = state.reveal {
        let top = harness.query_all_by_label_contains(name.text(lang)).next().ok_or("nothing to scroll to")?.rect().top();
        // The wheel turns over the list, at the right of the window, and the pointer leaves: none
        // is over the image.
        harness.hover_at(egui::pos2(state.size[0] * 0.75, state.size[1] * 0.5));
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, (state.size[1] * 0.38 - top).min(0.0)),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        });
        harness.run_steps(STEPS);
        harness.remove_cursor();
        harness.run_steps(STEPS);
    }
    for name in state.presses {
        harness.query_all(By::new().role(Role::Button).label(name.text(lang))).next().map(|n| n.click_accesskit()).ok_or_else(|| format!("nothing to press: {}", name.text(lang)))?;
        harness.run_steps(STEPS);
    }
    if let Some(name) = state.tip {
        let at = harness.query_all(By::new().role(Role::Tab).label(name.text(lang))).next().ok_or("no such destination")?.rect().center();
        match state.tip_at {
            None => {
                harness.hover_at(at);
                // Past the drawing's end also where the state lets it play.
                harness.run_steps(STEPS * 3);
            }
            Some(seconds) => {
                // Motion on from here, for the tip alone: the screen is at rest already.
                let (app, _) = filled.as_ref().ok_or("the app was not built")?;
                let settings = app.platform.read();
                app.platform.replace(Some(Settings { animations: true, ..settings }));
                harness.run_steps(STEPS);
                harness.hover_at(at);
                harness.run_steps((seconds / TIP_TICK).round() as usize);
            }
        }
    }
    if let Some(arrival) = state.arrival {
        let (app, _) = filled.as_ref().ok_or("the app was not built")?;
        // Opening the panel in a conversation put the focus in its field.
        harness.event(egui::Event::Text((arrival.draft)(lang).to_string()));
        harness.run_steps(STEPS);
        (arrival.arrives)(app, lang);
        harness.run_steps(STEPS);
    }
    let late = state.late_agent.then(|| filled.as_ref().map(|(app, _)| crate::demo::connect_agent(app))).flatten();
    if late.is_some() {
        harness.run_steps(STEPS);
    }
    if let Some((name, seconds)) = state.flight {
        let (app, _) = filled.as_ref().ok_or("the app was not built")?;
        let settings = app.platform.read();
        app.platform.replace(Some(Settings { animations: true, ..settings }));
        harness.run_steps(STEPS);
        harness.query_all(By::new().role(Role::Button).label(name.text(lang))).next().map(|n| n.click_accesskit()).ok_or("no balloon")?;
        harness.run_steps((seconds / TIP_TICK).round() as usize);
    }
    if state.unfocus {
        harness.ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        harness.run_steps(STEPS);
    }
    let mut img = harness.render()?;
    // The agent, when there is one, stays connected until the image is taken.
    let (app, _keep) = filled.ok_or("the app was not built")?;
    mask_clocks(&harness, &app, lang, state.above, options.quiet_clocks, &mut img)?;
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

pub fn paint(state: &State, canvas: states::Canvas, lang: Lang, theme: egui::Theme) -> Result<RgbaImage, String> {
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

/// Gives every glyph a clock can need its place in the font atlas before the interface lays out
/// any text. A glyph takes the next free place as it is first laid out, and the clocks, which are
/// the machine's time, come before other texts: the time would move every later glyph, and a
/// glyph sampled from another place can round differently by one level.
///
/// Covers any time: a clock is digits and colons in one font, and the atlas holds a glyph once for
/// each quarter of a pixel it can start at, so each is laid out at all four. The colon goes
/// between digits, where the font may give it another shape. Run at each pass, so that it also
/// comes first if the atlas is ever cleared.
fn warm_clocks(ctx: &egui::Context) {
    ctx.on_begin_pass(
        "warm-clocks",
        Arc::new(|ui: &mut egui::Ui| {
            let window = ui.ctx().viewport_rect().size();
            let font = Text::Line.font(Density::of(window.x, window.y));
            let quarter = 0.25 / ui.ctx().pixels_per_point();
            for text in ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0:0"] {
                for bin in 0..4u8 {
                    let mut job = LayoutJob::default();
                    job.append(text, f32::from(bin) * quarter, TextFormat { font_id: font.clone(), ..Default::default() });
                    ui.fonts_mut(|f| f.layout_job(job));
                }
            }
        }),
    );
}

/// How far past the right of its widget's rect the smoothed edge of a text is painted, in points.
const BLEED: f32 = 2.0;

/// Paints over the clock of every activity entry, where the widget was drawn (a clock that
/// moved still shows as a difference), and [`BLEED`] at its right. Only the Agent screen shows
/// clocks, one label per entry; one scrolled out of the list is not painted over.
fn mask_clocks(harness: &Harness<'_, WdcApp>, app: &AppCore, lang: Lang, above: bool, quiet: bool, img: &mut RgbaImage) -> Result<(), String> {
    let entries = app.log.entries();
    let mut clocks: Vec<&str> = entries.iter().map(|e| e.clock.as_str()).collect();
    clocks.sort_unstable();
    clocks.dedup();
    // The list lies between the page's heading and the navigation. A heading that scrolls with
    // the list may be above the page: the strip ends under its gear, which the Agent screen
    // always has.
    let shown = app.shared.lock().unwrap().view == View::Agent;
    let list = if shown {
        // The assistant's heading stands beside the list, not above it.
        let beside = harness.query_all(By::new().role(Role::Dialog)).map(|n| n.rect()).next();
        let headings = harness.query_all(By::new().role(Role::Heading)).map(|n| n.rect());
        let heading = headings.filter(|r| !beside.is_some_and(|b| b.contains(r.center()))).map(|r| r.bottom()).fold(0.0, f32::max);
        let gear = lang.t(Msg::SettingsTitle);
        let strip = harness.query_all_by_label(gear).map(|n| n.rect().bottom() + 4.0).next().ok_or_else(|| format!("no {gear:?} on the strip"))?;
        let navigation = harness.query_all_by_label(lang.t(Msg::NavAgent)).map(|n| n.rect().top()).fold(f32::MAX, f32::min);
        // With a balloon the list ends above its row.
        let balloon = harness.query_all_by_label(lang.t(Msg::AskDoAgent)).map(|n| n.rect().top() - 2.0).fold(f32::MAX, f32::min);
        Some((heading.max(strip), (navigation - 4.0).min(balloon)))
    } else {
        None
    };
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
            // Quiet: the row's own background, taken at the mask's corner, above the digits.
            let corner = ((mask.min.x * scale).floor().max(0.0) as u32, (mask.min.y * scale).floor().max(0.0) as u32);
            let fill = match quiet {
                true => *img.get_pixel(corner.0.min(img.width() - 1), corner.1.min(img.height() - 1)),
                false => MASK,
            };
            for y in (mask.min.y * scale).floor() as u32..((mask.max.y * scale).ceil() as u32).min(img.height()) {
                for x in (mask.min.x * scale).floor().max(0.0) as u32..((mask.max.x * scale).ceil() as u32).min(img.width()) {
                    img.put_pixel(x, y, fill);
                }
            }
        }
    }
    // A label more than there are entries is always wrong. Fewer is for a state where something
    // stands above the list, whose rows below the window have no label: then every clock that is
    // painted has one.
    let painted_clocks = list.map_or(0, |(top, bottom)| {
        texts.iter().filter(|(text, at)| clocks.contains(&text.as_str()) && at.bottom() > top && at.top() < bottom).count()
    });
    let expected = if shown { entries.len() } else { 0 };
    if found > expected || (found < expected && (!above || painted_clocks > found)) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::kit::fonts;

    /// The windows of the Agent states, and scales a state may have.
    const WINDOWS: [([f32; 2], f32); 5] =
        [([1120.0, 720.0], 1.0), ([1120.0, 900.0], 1.0), ([640.0, 400.0], 1.0), ([427.0, 267.0], 1.5), ([320.0, 200.0], 2.0)];

    /// One pass in a new context: what `pass` returns, given the clocks' font.
    fn first_pass<T>((size, scale): ([f32; 2], f32), warm: bool, mut pass: impl FnMut(&mut egui::Ui, egui::FontId) -> T) -> T {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions());
        if warm {
            warm_clocks(&ctx);
        }
        // The scale is given as the harness of `draw` gives it, with the window's size.
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
            ..Default::default()
        };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let font = Text::Line.font(Density::of(size[0], size[1]));
        let mut out = None;
        ctx.run_ui(input, |ui| out = Some(pass(ui, font.clone()))).drop_without_applying_deltas();
        out.expect("a pass")
    }

    fn lay(ui: &egui::Ui, text: &str, font: egui::FontId) -> Arc<egui::Galley> {
        ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font, egui::Color32::WHITE))
    }

    /// The atlas, and where each glyph of a later text is in it, after `clock` is laid out.
    fn after(window: ([f32; 2], f32), warm: bool, clock: &str) -> (egui::ColorImage, Vec<[[u16; 2]; 2]>) {
        first_pass(window, warm, |ui, font| {
            lay(ui, clock, font.clone());
            let later = lay(ui, "Comparar o que mudou: Você, 3,7 GB", egui::FontId::new(20.0, egui::FontFamily::Proportional));
            let places = later.rows.iter().flat_map(|r| &r.row.glyphs).map(|g| [g.uv_rect.min, g.uv_rect.max]).collect();
            (ui.fonts(|f| f.image()), places)
        })
    }

    const CLOCKS: [&str; 8] = ["11:11:11", "20:48:59", "00:00:00", "23:59:59", "12:34:56", "09:07:05", "17:17:17", "04:40:04"];

    #[test]
    fn after_the_warm_up_no_clock_moves_a_later_glyph() {
        for window in WINDOWS {
            let first = after(window, true, CLOCKS[0]);
            for clock in &CLOCKS[1..] {
                let now = after(window, true, clock);
                assert!(now.1 == first.1, "{window:?}: {clock} moves the places of a later text");
                assert!(now.0 == first.0, "{window:?}: {clock} changes the atlas");
            }
            let cold = after(window, false, CLOCKS[0]);
            assert!(after(window, false, CLOCKS[1]).1 != cold.1, "{window:?}: without the warm-up the places were to move");
        }
    }

    #[test]
    fn no_time_of_day_needs_a_glyph_the_warm_up_left_out() {
        for window in WINDOWS {
            first_pass(window, true, |ui, font| {
                let warmed = ui.fonts(|f| f.image());
                for s in 0..86_400 {
                    lay(ui, &format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60), font.clone());
                }
                assert!(ui.fonts(|f| f.image()) == warmed, "{window:?}");
            });
        }
    }
}
