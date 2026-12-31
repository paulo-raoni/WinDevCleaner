//! `gallery OUT`: the chosen images, for a portfolio and for the README. The same bytes on every
//! run: each image is drawn from a data folder of its own and the clocks are painted with their
//! background. So that `docs/images` stays under 10 MB, the portfolio is drawn at scale 1, the
//! heroes at 1.5 and every file is indexed, with 256 colours.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use eframe::egui::{self, Align2};
use image::RgbaImage;
use wdc_app::platform::Settings;
use wdc_core::i18n::Lang;

use crate::render::{self, DataDir, Options};
use crate::states::{self, gallery as own, State};
use crate::ui::kit::{self, Density, Palette, Text};

/// A window in points and its pixels per point.
type Window = ([f32; 2], f32);

/// The portfolio's window and scale.
const PORTFOLIO: Window = ([1120.0, 720.0], 1.0);
/// The window and scale of the README's half-width pictures.
const FEATURE: Window = ([640.0, 400.0], 2.0);
/// The height of the strip under a portfolio picture, in points.
const STRIP: f32 = 28.0;

const LANGS: [(&str, Lang); 2] = [("en", Lang::En), ("pt-BR", Lang::PtBr)];
const THEMES: [(&str, egui::Theme); 2] = [("dark", egui::Theme::Dark), ("light", egui::Theme::Light)];

/// One file of the set.
pub struct Picture {
    /// Under OUT, with `/`.
    pub file: String,
    state: State,
    lang: Lang,
    theme: egui::Theme,
    window: [f32; 2],
    scale: f32,
    strip: bool,
}

/// The state `name` of the screen `screen`.
fn of(screen: &str, name: &str) -> State {
    states::all().into_iter().find(|(s, state)| *s == screen && state.name == name).expect("a state of that screen").1
}

/// The screens of the portfolio, each with the state that shows it.
fn portfolio() -> Vec<(&'static str, State)> {
    vec![
        ("space", of("space", "loaded")),
        ("growth", own::growth()),
        ("explain", own::explained()),
        ("plan", own::plan()),
        ("approve-move", of("approval", "move")),
        ("approve-delete", of("approval", "delete")),
        ("quarantine", own::held_three()),
        ("result", own::moved()),
        ("system", own::system_items()),
        ("programs", own::installed()),
        ("agent", own::agent_at_work()),
        ("conversation", own::conversation()),
        ("settings", of("settings", "open")),
    ]
}

/// The pictures of the README: name, state, window and scale.
fn readme() -> Vec<(&'static str, State, Window)> {
    vec![
        ("hero", of("space", "loaded"), (PORTFOLIO.0, 1.5)),
        ("feature-space", of("space", "loaded"), FEATURE),
        ("feature-explain", of("explain", "actionable"), FEATURE),
        ("feature-decision", of("approval", "move"), FEATURE),
        ("feature-quarantine", own::held_two(), FEATURE),
        ("feature-conversation", own::conversation_small(), FEATURE),
        ("feature-scan", of("space", "scan-by-person"), FEATURE),
        ("conversation", own::conversation(), (PORTFOLIO.0, 1.5)),
    ]
}

/// Every file of the set.
pub fn pictures() -> Vec<Picture> {
    let mut all = Vec::new();
    for (lang_dir, lang) in LANGS {
        for (name, state) in portfolio() {
            for (tag, theme) in THEMES {
                let file = format!("{lang_dir}/{name}-{tag}.png");
                let (window, scale) = PORTFOLIO;
                all.push(Picture { file, state: state.copy(), lang, theme, window, scale, strip: true });
            }
        }
    }
    for (name, state, (window, scale)) in readme() {
        for (tag, theme) in THEMES {
            let file = format!("readme/{name}-{tag}.png");
            all.push(Picture { file, state: state.copy(), lang: Lang::En, theme, window, scale, strip: false });
        }
    }
    all
}

fn said(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "WinDevCleaner: demonstration data, no real files",
        Lang::PtBr => "WinDevCleaner: dados de demonstração, nenhum arquivo real",
    }
}

fn strip_of(ui: &mut egui::Ui, lang: Lang) {
    kit::apply(ui, Settings { animations: false, contrast: None, software: false });
    let p = Palette::of(ui);
    let area = ui.max_rect();
    ui.painter().rect_filled(area, 0.0, p.bg);
    let font = Text::Small.font(Density::Regular);
    ui.painter().text(area.center(), Align2::CENTER_CENTER, said(lang), font, p.text_3);
}

/// `img` with the strip's picture under it.
fn under(img: RgbaImage, strip: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(img.width(), img.height() + strip.height());
    image::imageops::replace(&mut out, &img, 0, 0);
    image::imageops::replace(&mut out, strip, 0, i64::from(img.height()));
    out
}

/// The window has nothing behind it, and at scale 1.5 the hairline under the agent strip covers
/// its row of pixels only in part: what shows through it is the window's background, which is the
/// colour of the pixel below. The colours are premultiplied.
fn flatten(img: &mut RgbaImage) {
    for y in (0..img.height()).rev() {
        for x in 0..img.width() {
            let p = *img.get_pixel(x, y);
            let clear = 255 - u32::from(p.0[3]);
            if clear > 0 {
                let below = *img.get_pixel(x, (y + 1).min(img.height() - 1));
                let over = |c: usize| (u32::from(p.0[c]) + (u32::from(below.0[c]) * clear + 127) / 255).min(255) as u8;
                img.put_pixel(x, y, image::Rgba([over(0), over(1), over(2), 0xff]));
            }
        }
    }
}

/// How many of the 256 colours are kept for the colours that cover the most pixels, which the
/// flat areas of the window are: they stay exactly as drawn.
const EXACT: usize = 64;

type Rgb = [u8; 3];

/// A palette of at most 256 colours for `counted` (colour and how many pixels have it): all of
/// them where they fit, else the most used as they are and a median cut of the rest.
fn palette(counted: &[(Rgb, u32)]) -> Vec<Rgb> {
    let mut by_use = counted.to_vec();
    by_use.sort_by_key(|&(colour, n)| (std::cmp::Reverse(n), colour));
    if by_use.len() <= 256 {
        return by_use.into_iter().map(|(c, _)| c).collect();
    }
    let mut boxes = vec![by_use.split_off(EXACT)];
    let mut out: Vec<Rgb> = by_use.into_iter().map(|(c, _)| c).collect();
    let spread = |b: &[(Rgb, u32)], channel: usize| {
        let (low, high) = b.iter().fold((255, 0), |(l, h), (c, _)| (c[channel].min(l), c[channel].max(h)));
        u64::from(high.saturating_sub(low))
    };
    let widest = |b: &[(Rgb, u32)]| (0..3).map(|c| (spread(b, c), c)).max().expect("three channels");
    while boxes.len() < 256 - EXACT {
        // The box whose colours are furthest apart, weighted by its pixels, is cut in two.
        let weight = |b: &Vec<(Rgb, u32)>| widest(b).0.pow(3) * b.iter().map(|(_, n)| u64::from(*n)).sum::<u64>().isqrt();
        let Some(n) = (0..boxes.len()).filter(|&n| boxes[n].len() > 1).max_by_key(|&n| (weight(&boxes[n]), n)) else { break };
        let mut cut = boxes.swap_remove(n);
        let channel = widest(&cut).1;
        cut.sort_by_key(|(c, _)| (c[channel], *c));
        let half = cut.iter().map(|(_, n)| u64::from(*n)).sum::<u64>() / 2;
        let mut seen = 0;
        let at = cut.iter().position(|(_, n)| {
            seen += u64::from(*n);
            seen >= half
        });
        let rest = cut.split_off(at.map_or(1, |i| i + 1).clamp(1, cut.len() - 1));
        boxes.push(cut);
        boxes.push(rest);
    }
    out.extend(boxes.iter().map(|b| {
        let pixels = b.iter().map(|(_, n)| u64::from(*n)).sum::<u64>();
        std::array::from_fn(|c| ((b.iter().map(|(col, n)| u64::from(col[c]) * u64::from(*n)).sum::<u64>() + pixels / 2) / pixels) as u8)
    }));
    out
}

/// Writes an indexed PNG of at most 256 colours with the strongest compression: the last of the
/// steps that keep `docs/images` small. Returns the largest change of a channel of a pixel.
fn save(img: &RgbaImage, file: &Path) -> Result<u8, String> {
    let failed = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
    let rgb = |p: &image::Rgba<u8>| [p.0[0], p.0[1], p.0[2]];
    let mut counted = BTreeMap::<Rgb, u32>::new();
    img.pixels().for_each(|p| *counted.entry(rgb(p)).or_default() += 1);
    let counted: Vec<(Rgb, u32)> = counted.into_iter().collect();
    let colours = palette(&counted);
    let mut index = BTreeMap::new();
    let mut worst = 0;
    for &(colour, _) in &counted {
        let far = |other: &Rgb| colour.iter().zip(other).map(|(a, b)| u32::from(a.abs_diff(*b)).pow(2)).sum::<u32>();
        let n = (0..colours.len()).min_by_key(|&n| far(&colours[n])).ok_or_else(|| failed(&"no colour"))?;
        worst = colour.iter().zip(&colours[n]).map(|(a, b)| a.abs_diff(*b)).fold(worst, u8::max);
        index.insert(colour, n as u8);
    }
    let pixels: Vec<u8> = img.pixels().map(|p| index[&rgb(p)]).collect();
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, img.width(), img.height());
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(colours.concat());
    encoder.set_compression(png::Compression::High);
    encoder.set_filter(png::Filter::NoFilter);
    let mut writer = encoder.write_header().map_err(|e| failed(&e))?;
    writer.write_image_data(&pixels).map_err(|e| failed(&e))?;
    writer.finish().map_err(|e| failed(&e))?;
    std::fs::write(file, bytes).map_err(|e| failed(&e))?;
    Ok(worst)
}

pub fn run(out: &Path, only: Option<&str>) -> Result<ExitCode, String> {
    let data = DataDir::new("gallery")?;
    let mut adapter = None;
    let (mut count, mut worst) = (0, 0);
    for (n, picture) in pictures().into_iter().enumerate() {
        if only.is_some_and(|t| !picture.file.contains(t)) {
            continue;
        }
        let file = out.join(&picture.file);
        let folder = file.parent().ok_or("a file with no folder")?;
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        // Each in a data folder of its own: what one state keeps must not show in the next.
        let own = data.0.join(n.to_string());
        std::fs::create_dir_all(&own).map_err(|e| format!("{}: {e}", own.display()))?;
        let options = Options { size: Some(picture.window), scale: Some(picture.scale), contrast: false, quiet_clocks: true };
        let mut img = render::image_of(&picture.state, "picture", picture.lang, picture.theme, &own, options, &mut adapter)
            .map_err(|e| format!("{}: {e}", picture.file))?;
        if picture.strip {
            let mut band = State::canvas("strip", [picture.window[0], STRIP], 0.0, strip_of);
            band.scale = picture.scale;
            let canvas = band.canvas.ok_or("no canvas")?;
            img = under(img, &render::paint(&band, canvas, picture.lang, picture.theme)?);
        }
        flatten(&mut img);
        worst = worst.max(save(&img, &file)?);
        count += 1;
    }
    if count == 0 {
        return Err("no picture matches".into());
    }
    println!("{count} images in {}; a channel of a pixel moved by at most {worst}", out.display());
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const SCREENS: [&str; 13] = [
        "space", "growth", "explain", "plan", "approve-move", "approve-delete", "quarantine", "result", "system", "programs", "agent",
        "conversation", "settings",
    ];
    const README: [&str; 8] = [
        "hero", "feature-space", "feature-explain", "feature-decision", "feature-quarantine", "feature-conversation", "feature-scan",
        "conversation",
    ];

    fn wanted() -> BTreeSet<String> {
        let mut all = BTreeSet::new();
        for theme in ["dark", "light"] {
            for name in SCREENS {
                all.insert(format!("en/{name}-{theme}.png"));
                all.insert(format!("pt-BR/{name}-{theme}.png"));
            }
            for name in README {
                all.insert(format!("readme/{name}-{theme}.png"));
            }
        }
        all
    }

    #[test]
    fn every_name_is_drawn_in_each_language_and_theme() {
        let files: Vec<String> = pictures().into_iter().map(|p| p.file).collect();
        assert_eq!(files.len(), wanted().len(), "a name twice");
        assert_eq!(files.into_iter().collect::<BTreeSet<_>>(), wanted());
    }

    /// The committed set is this one, no file short and no old name left.
    #[test]
    fn the_committed_images_are_the_set() {
        let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/images");
        let mut found = BTreeSet::new();
        for folder in ["en", "pt-BR", "readme"] {
            let listed = std::fs::read_dir(docs.join(folder)).expect("docs/images");
            for entry in listed {
                let name = entry.expect("an entry").file_name().to_string_lossy().into_owned();
                if name.ends_with(".png") {
                    found.insert(format!("{folder}/{name}"));
                }
            }
        }
        assert_eq!(found, wanted());
        let size = |file: &str| std::fs::metadata(docs.join(file)).unwrap_or_else(|e| panic!("{file}: {e}")).len();
        let demo = size("readme/demo.webp");
        assert!(demo <= 3_000_000, "the demo is {demo} bytes");
        let all = found.iter().map(|f| size(f)).sum::<u64>() + demo + size("README.md");
        assert!(all <= 10_000_000, "docs/images is {all} bytes");
    }
}
