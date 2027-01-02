# Development

Building, testing, the workspace, the languages and the data folder. This page describes `main`, which is ahead of the 1.0.0 download.

## Building and testing

All building and testing runs in the cloud and on GitHub's `windows-latest` runner, never on the
owner's laptop. The workflow `.github/workflows/windows.yml` builds both executables and the MSI,
runs the Windows fixtures, the budget check of plan section 6.4 (`tools/wdc-bench`), and the guard
check (`ci/guard-check.sh`), which removes each guarding line of the product code and requires the
tests that depend on it to fail; it runs in three parts side by side (`PART` and `PARTS`). Scope is in
[the rebuild plan](rebuild-plan.md); the working rules are in [AGENTS.md](../AGENTS.md).

`tools/wdc-shots` draws the app offscreen with fictional data. From its folder, with
`cargo run --release -- COMMAND`:

- `render OUT` writes an image of every screen and state; `--only TEXT` keeps the names that hold
  the text, `--size WxH` (in points) and `--scale N` draw each in that window, and `--contrast` draws
  it in black high contrast.
- `compare BEFORE AFTER --diff DIR` compares two such sets pixel by pixel; the `ui-shots` workflow
  renders and compares on `windows-latest`.
- `gallery OUT` draws the chosen images of [`docs/images`](images/README.md).
- `demo OUT` writes the frames of the moving demo, and `tools/wdc-shots/demo.sh` turns them into
  `docs/images/readme/demo.webp` (it needs `ffmpeg`).

`tools/wdc-shots/images.sh`, from the repository's root, draws all of `docs/images` again: the
gallery, then the demo.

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

## Memory on a real computer

The app asks less of the graphics card and of egui than their defaults. The variable `WDC_WITHOUT`
turns those savings off by name, separated by commas, so that the same executable measures before and
after:

- `heap`: wgpu's default room for bindings (a 61 MiB descriptor heap on Direct3D 12);
- `indirect`: wgpu's check of indirect draws, and the compute pipelines it compiles for it;
- `atlas`: a font atlas as wide as the graphics card allows.

Other names are ignored, and it changes nothing else. In PowerShell, set it and start the app from
the same window:

```
$env:WDC_WITHOUT = "heap,indirect,atlas"
& "$env:LOCALAPPDATA\Programs\WinDevCleaner\WinDevCleaner.exe"
```

The number to compare is the private working set, which `tools/wdc-bench` checks against the budget:
Task Manager's "Memory" column, or in PowerShell (the counter's name is that of an English Windows):

```
(Get-Counter '\Process(WinDevCleaner*)\Working Set - Private').CounterSamples.CookedValue / 1MB
```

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
