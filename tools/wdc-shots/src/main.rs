//! `wdc-shots`: every screen and state of the interface, drawn offscreen with fictional data,
//! and the pixel-by-pixel comparison of two such sets (docs/rebuild-plan.md, section 11.4).
//!
//! ```text
//! wdc-shots list
//! wdc-shots render OUT [--only TEXT] [--size WxH] [--scale N] [--contrast]
//! wdc-shots gallery OUT [--only TEXT]
//! wdc-shots demo OUT
//! wdc-shots compare BEFORE AFTER [--diff DIR]
//! ```
//!
//! `render` draws every state; `--size` (in points) and `--scale` put each in that window, and
//! `--contrast` draws it in Windows' black high contrast (a state that draws itself with the kit
//! keeps its own colours). `gallery` draws the chosen set of `docs/images`. `demo` writes the
//! numbered frames of the moving demo and `frames.txt`, how long each stays; `demo.sh` turns
//! them into `demo.webp` with ffmpeg.
//!
//! To draw all of `docs/images` again, one command, from the repository's root:
//! `tools/wdc-shots/images.sh`
//!
//! It never scans, applies, restores, purges, reads the registry or asks Windows Hello: it only
//! fills the public state of the app.

use std::path::PathBuf;
use std::process::ExitCode;

use crate::render::Options;

// The product's own code, from its library.
use wdc_app::{core, ui};

mod compare;
mod demo;
mod gallery;
mod render;
mod states;
mod story;
#[cfg(test)]
mod sweep;

const USAGE: &str = "usage: wdc-shots list | render OUT [--only TEXT] [--size WxH] [--scale N] [--contrast] \
| gallery OUT [--only TEXT] | demo OUT | compare BEFORE AFTER [--diff DIR]";

#[derive(Debug, PartialEq)]
enum Command {
    List,
    Render { out: PathBuf, only: Option<String>, options: Options },
    Gallery { out: PathBuf, only: Option<String> },
    Demo { out: PathBuf },
    Compare { before: PathBuf, after: PathBuf, diff: Option<PathBuf> },
}

/// `--size`'s value, `WxH` in points.
fn size(text: &str) -> Option<[f32; 2]> {
    let (w, h) = text.split_once('x')?;
    let side = |t: &str| t.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 1.0);
    Some([side(w)?, side(h)?])
}

fn parse(args: &[&str]) -> Result<Command, String> {
    let wrong = || USAGE.to_string();
    Ok(match args {
        ["list"] => Command::List,
        ["render", out, flags @ ..] => {
            let (mut only, mut options) = (None, Options::default());
            let mut flags = flags.iter();
            while let Some(flag) = flags.next() {
                match *flag {
                    "--only" => only = Some(flags.next().ok_or_else(wrong)?.to_string()),
                    "--size" => options.size = Some(flags.next().and_then(|v| size(v)).ok_or_else(wrong)?),
                    "--scale" => {
                        let scale = flags.next().and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0);
                        options.scale = Some(scale.ok_or_else(wrong)?);
                    }
                    "--contrast" => options.contrast = true,
                    _ => return Err(wrong()),
                }
            }
            Command::Render { out: out.into(), only, options }
        }
        ["gallery", out] => Command::Gallery { out: out.into(), only: None },
        ["gallery", out, "--only", text] => Command::Gallery { out: out.into(), only: Some(text.to_string()) },
        ["demo", out] => Command::Demo { out: out.into() },
        ["compare", before, after] => Command::Compare { before: before.into(), after: after.into(), diff: None },
        ["compare", before, after, "--diff", dir] => Command::Compare { before: before.into(), after: after.into(), diff: Some(dir.into()) },
        _ => return Err(wrong()),
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = parse(&args).and_then(|command| match command {
        Command::List => {
            for (screen, state) in states::all() {
                println!("{screen}-{}", state.name);
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Render { out, only, options } => render::run(&out, only.as_deref(), options),
        Command::Gallery { out, only } => gallery::run(&out, only.as_deref()),
        Command::Demo { out } => story::run(&out),
        Command::Compare { before, after, diff } => Ok(compare::command(&before, &after, diff.as_deref())),
    });
    done.unwrap_or_else(|why| {
        eprintln!("{why}");
        ExitCode::from(2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_say_the_window_scale_and_contrast() {
        let plain = Command::Render { out: "o".into(), only: None, options: Options::default() };
        assert_eq!(parse(&["render", "o"]), Ok(plain));
        let all = ["render", "o", "--contrast", "--size", "640x400", "--only", "space", "--scale", "1.5"];
        let options = Options { size: Some([640.0, 400.0]), scale: Some(1.5), contrast: true, quiet_clocks: false };
        assert_eq!(parse(&all), Ok(Command::Render { out: "o".into(), only: Some("space".into()), options }));
        for wrong in [
            &["render"][..],
            &["render", "o", "--size", "640"],
            &["render", "o", "--size", "0x400"],
            &["render", "o", "--size"],
            &["render", "o", "--scale", "-1"],
            &["render", "o", "--scale", "nan"],
            &["render", "o", "--high"],
            &["gallery"],
            &["demo", "o", "x"],
        ] {
            assert_eq!(parse(wrong), Err(USAGE.to_string()), "{wrong:?}");
        }
        assert_eq!(parse(&["gallery", "o"]), Ok(Command::Gallery { out: "o".into(), only: None }));
        assert_eq!(parse(&["demo", "o"]), Ok(Command::Demo { out: "o".into() }));
    }
}
