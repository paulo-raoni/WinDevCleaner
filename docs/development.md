# Development

Building, testing, the workspace, the languages and the data folder. This page describes `main`, which is ahead of the 1.0.0 download.

## Building and testing

All building and testing runs in the cloud and on GitHub's `windows-latest` runner, never on the
owner's laptop. The workflow `.github/workflows/windows.yml` builds both executables and the MSI,
runs the Windows fixtures, the budget check of plan section 6.4 (`tools/wdc-bench`), and the guard
check (`ci/guard-check.sh`), which removes each guarding line of the product code and requires the
tests that depend on it to fail; it runs in three parts side by side (`PART` and `PARTS`). Scope is in
[the rebuild plan](rebuild-plan.md); the working rules are in [AGENTS.md](../AGENTS.md).

`tools/wdc-shots` draws every screen and state of the app offscreen with fictional data and compares
two sets of images pixel by pixel. From its folder, `cargo run --release -- render OUT` writes the
images and `cargo run --release -- compare BEFORE AFTER --diff DIR` compares them; the `ui-shots`
workflow does both on `windows-latest`.

Workspace:

| Crate | What |
|---|---|
| `crates/wdc-core` | the engine: scanner, snapshots, rules, plans, apply, quarantine, presence proof, programs, messages, activity log, app link, agent tools |
| `crates/wdc-cli` | `wdc.exe`: the commands and `mcp` |
| `crates/wdc-app` | `WinDevCleaner.exe` (egui) |
| `crates/wdc-testkit` | Windows fixtures and measurement helpers for tests (not shipped) |
| `tools/wdc-bench` | the budget check (not shipped) |
| `tools/wdc-shots` | images of the interface with demonstration data, in its own workspace (not shipped) |
| `rules` | the rule base (TOML), compiled into the engine |
| `installer` | the WiX v5 MSI definition |

## Languages

The project (code, documentation, commits) is in English. The app and the command line speak English and Brazilian Portuguese (`--lang en|pt-BR`).
The pt-BR texts live only in the message catalogue (`crates/wdc-core/src/i18n/`, one file per
screen) and in the rules.

## Data folder

`%LOCALAPPDATA%\WinDevCleaner`: `snapshots\`, `activity.jsonl` (what agents did), `plans\`,
`quarantine\` (with `index.json`, what is held), `programs.json` (the last program list) and
`changes.jsonl` (every apply, restore and purge, with the free space measured). It also holds
`settings.json` (the app's choices) and `rules\` (rules you add). Outside it, apart from a plan file
you name with `wdc plan -o` and the quarantine folder on other drives, only `apply`, `restore` and
`purge` change anything, and only items you approved.
