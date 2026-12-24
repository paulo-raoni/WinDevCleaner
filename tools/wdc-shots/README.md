# wdc-shots

Draws the product's real interface (`crates/wdc-app/src/ui.rs` and `core.rs`, compiled in unchanged)
with fictional data, and compares two folders of images. It answers one question: did a change to the
interface change anything on the screen?

## Commands

Run from the repository root with `cargo run --release --manifest-path tools/wdc-shots/Cargo.toml`
followed by `--bin NAME -- ARGS`.

- `shots OUT [NAME...] [--a11y]`: offscreen images, 144 of them: 9 states (empty, space, plan,
  approval, growth, system, programs, explain, quarantine) x en/pt x dark/light x 100/125/150/200%,
  as `OUT/STATE-LANG-THEME-SCALE.png`. Use an empty folder.
- `window STATE FILE [en|pt] [dark|light]`: the same interface in a real window; saves its own pixels
  after 120 frames and exits. The window ignores all input.
- `compare A B [LEVELS]`: every image of A against B, tolerating LEVELS of 255 (1 unless given). Only
  the clock of the activity panel in the approval images is masked.

## Before and after a refactor

1. Before touching the code: `shots /path/before`.
2. After: `shots /path/after`, then `compare /path/before /path/after`.

Make both sets on the same machine. Exit code 0 means that nothing changed in what was drawn. Not
drawn: content below the visible part of a tab, the empty form of each tab except Space, a scan in
progress, and errors.

## Notes

- `shots` needs no display. `window` needs one (or Xvfb).
- Window images can differ from offscreen ones by 2 levels: compare them with `LEVELS` 2.
- This is a separate Cargo workspace with its own lockfile on purpose: as a dev-dependency of
  `wdc-app`, `egui_kittest` would switch on more wgpu backends in the `WinDevCleaner.exe` that
  `cargo test` leaves in `target/release`.
