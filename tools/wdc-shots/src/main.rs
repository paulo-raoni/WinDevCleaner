//! `wdc-shots`: every screen and state of the interface, drawn offscreen with fictional data,
//! and the pixel-by-pixel comparison of two such sets (docs/rebuild-plan.md, section 11.4).
//!
//! ```text
//! wdc-shots list
//! wdc-shots render OUT [--only TEXT]
//! wdc-shots compare BEFORE AFTER [--diff DIR]
//! ```
//!
//! It never scans, applies, restores, purges, reads the registry or asks Windows Hello: it only
//! fills the public state of the app.

use std::path::PathBuf;
use std::process::ExitCode;

// The product's own modules, unmodified.
#[allow(dead_code)]
#[path = "../../../crates/wdc-app/src/core.rs"]
mod core;
#[allow(dead_code)]
#[path = "../../../crates/wdc-app/src/ui.rs"]
mod ui;

mod compare;
mod demo;
mod render;
mod states;

const USAGE: &str = "usage: wdc-shots list | render OUT [--only TEXT] | compare BEFORE AFTER [--diff DIR]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        ["list"] => {
            for (screen, state) in states::all() {
                println!("{screen}-{}", state.name);
            }
            Ok(ExitCode::SUCCESS)
        }
        ["render", out] => render::run(&PathBuf::from(out), None),
        ["render", out, "--only", text] => render::run(&PathBuf::from(out), Some(text)),
        ["compare", before, after] => Ok(compare::command(before.as_ref(), after.as_ref(), None)),
        ["compare", before, after, "--diff", dir] => Ok(compare::command(before.as_ref(), after.as_ref(), Some(dir.as_ref()))),
        _ => Err(USAGE.to_string()),
    };
    done.unwrap_or_else(|why| {
        eprintln!("{why}");
        ExitCode::from(2)
    })
}
