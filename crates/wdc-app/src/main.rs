//! `WinDevCleaner.exe`: the desktop app (plan, sections 4.5 and 4.6).
//!
//! Slice 1 shows where the space is (a tree of the read scope with sizes on disk) and, when
//! an AI agent connects through `wdc mcp`, a banner with its name, every call live in the
//! activity panel, and "Pause agent" / "Disconnect agent" buttons. It redraws only when
//! something changes, so it uses no CPU while idle, and runs only while open.

#![windows_subsystem = "windows"]

fn main() -> eframe::Result {
    wdc_app::run()
}
