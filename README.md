<div align="center">

<img src="assets/icon.svg" alt="WinDevCleaner icon" width="96" height="96">

# WinDevCleaner

**See what fills your Windows developer machine, and get space back without guessing.**

It finds where the space went, says why an item is there, and cleans the known cases only with your yes.

[![CI](https://img.shields.io/github/actions/workflow/status/paulo-raoni/WinDevCleaner/windows.yml?branch=main&style=flat-square&label=CI)](https://github.com/paulo-raoni/WinDevCleaner/actions/workflows/windows.yml)
[![Version](https://img.shields.io/github/v/release/paulo-raoni/WinDevCleaner?style=flat-square&label=version&color=111)](https://github.com/paulo-raoni/WinDevCleaner/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-111?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-111?style=flat-square)](#install)
[![Deletes your files without your yes: never](https://img.shields.io/badge/deletes%20your%20files%20without%20your%20yes-never-2dd4bf?style=flat-square)](#safe-by-design)

[Features](#features) · [Safe by design](#safe-by-design) · [Install](#install) · [Agent](#use-it-with-your-agent) ·
[Command line](#command-line) · [Measured](#measured) · [Roadmap](#roadmap) · [FAQ](#faq)

</div>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/readme/hero-light.png">
  <img src="docs/images/readme/hero-dark.png" alt="The disk screen of WinDevCleaner: a ring and a list of the top folders of a scan with their sizes and shares, the quarantine in amber and the free space of the volume in the centre">
</picture>
<p align="center"><sub>The disk screen, with demonstration data.</sub></p>

> **Status.** The latest release is [1.0.0](https://github.com/paulo-raoni/WinDevCleaner/releases/latest), which has
> the older look. This page shows the next version, on `main`. 1.0.0 does not have the new look, Settings, the
> assistant or the conversation with an agent ([changelog, Unreleased](CHANGELOG.md#unreleased)).

<img src="docs/images/readme/demo.webp" alt="WinDevCleaner in use: it scans, shows where the space is and lays out a plan; the person reads the decision, opening one item, and confirms with Windows Hello; then one item is restored from quarantine">
<p align="center"><sub>Real frames of the app, with demonstration data.</sub></p>

## Why WinDevCleaner?

A Windows developer machine fills up with things nobody remembers putting there: editor extension leftovers,
GPU shader caches, a VM bundle from a desktop app, updater downloads. One engine, three ways in: a desktop app,
the `wdc` command line, and `wdc mcp` for your AI agent.

| Without it | With WinDevCleaner |
|---|---|
| You guess which folders are big. | A scan shows where the space is, as sizes on disk. |
| A folder name tells you little. | It says which rule knows an item, on what evidence, and what deleting it would free. |
| Cleaning means deleting and hoping. | Items go to quarantine first, and can be restored while they are held. |
| You assume the space came back. | Free space is measured before and after. |

## Features

All pictures in this table show the next version.

<table>
<tr>
<td width="50%" valign="top">

**📊 Where the space went**<br>
The largest folders and files, as sizes on disk, with hard links counted once. A later scan shows what grew.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/readme/feature-space-light.png">
  <img src="docs/images/readme/feature-space-dark.png" alt="The disk screen in a small window: AppData takes more than half of what was read, above the largest folders and their sizes">
</picture>

</td>
<td width="50%" valign="top">

**🔍 Why an item is there**<br>
The rule that knows it, its evidence and what deleting it would free. A large folder no rule knows is flagged.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/readme/feature-explain-light.png">
  <img src="docs/images/readme/feature-explain-dark.png" alt="The Explain screen says that the pip cache can be cleaned and restored afterwards, with its size and whole path">
</picture>

</td>
</tr>
<tr>
<td valign="top">

**✅ A decision you can read**<br>
A plan says what would go and why, with sizes. Nothing in it is moved until you approve.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/readme/feature-decision-light.png">
  <img src="docs/images/readme/feature-decision-dark.png" alt="A request from an agent to move three caches to quarantine, with their sizes and the buttons Reject and Approve with Windows Hello">
</picture>

</td>
<td valign="top">

**↩️ Quarantine and undo**<br>
Cleaning renames items into a quarantine on the same drive. Restore puts one back if its place is still free.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/readme/feature-quarantine-light.png">
  <img src="docs/images/readme/feature-quarantine-dark.png" alt="The quarantine screen: two caches that can be deleted now, each with a Restore button, and a button to delete them">
</picture>

</td>
</tr>
<tr>
<td valign="top">

**💬 The agent beside you (next version)**<br>
Talk with your connected agent in the app's panel. What you write there approves nothing.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/readme/feature-conversation-light.png">
  <img src="docs/images/readme/feature-conversation-dark.png" alt="The assistant panel over the disk screen: the person asks what takes the most room and the connected agent answers">
</picture>

</td>
<td valign="top">

**🪶 Light on the machine**<br>
A scan runs in Windows background mode, on one thread unless you ask for more. See [the figures](#measured).

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/readme/feature-scan-light.png">
  <img src="docs/images/readme/feature-scan-dark.png" alt="A scan in progress: 3 of 11 folders read, what was found so far, and the note that nothing changes on the disk">
</picture>

</td>
</tr>
</table>

## Safe by design

- **Looking is not touching.** Scan, explain and plan move and delete nothing of yours. They write the tool's own files.
- **A person says yes.** Moving, restoring and purging need Windows Hello. Where it is not set up: a typed code, or a
  click in the app.
- **Quarantine comes first.** Items wait 7 days there, unless you approve deleting them sooner. That covers everything
  it cleans, old temporary files included, and a deletion cannot be undone.
- **Checked again.** Each item is rechecked on its real path before it moves. Windows, Program Files, your documents,
  keys and folders with `.git` directly inside are off limits, whatever a rule says.
- **Agents ask.** Through WinDevCleaner's MCP tools an agent cannot apply, restore or purge. An agent with a shell of
  its own is outside this.
- **It runs nothing for you.** It shows commands but never runs them, and never uninstalls a program.

What is checked, and where the protection ends: [the safety model](docs/safety.md).

## Install

Get the [latest release](https://github.com/paulo-raoni/WinDevCleaner/releases/latest) (pre-releases are on the
[releases page](https://github.com/paulo-raoni/WinDevCleaner/releases)). **The download is 1.0.0, with the older look.**

- **`WinDevCleaner-<version>-x64.msi`** installs for your user, without admin rights, to
  `%LOCALAPPDATA%\Programs\WinDevCleaner`. It adds `wdc` to your `PATH` (open a new terminal) and a Start menu
  shortcut. Uninstall it from Settings > Apps.
- **`WinDevCleaner-<version>-x64.zip`** holds `wdc.exe` and `WinDevCleaner.exe`, to run without installing.

The MSI is not code-signed, so SmartScreen says "unknown publisher": choose "More info", then "Run anyway".
To check a download, compare its hash with the matching line of `SHA256SUMS.txt` from the same release:

```
Get-FileHash .\WinDevCleaner-<version>-x64.msi -Algorithm SHA256
```

What changed in each version is in the [changelog](CHANGELOG.md).

## Use it with your agent

For Claude Code, then for Codex:

```
claude mcp add windevcleaner -- wdc mcp
codex mcp add windevcleaner -- wdc mcp
```

With the zip, write the full path of `wdc.exe` instead of `wdc`.

- **It sees** names, paths and sizes of files and folders, your installed programs, and what you write to it
  (next version). Not what is inside your files. It may send what it receives to its provider.
- **It can** scan, explain and draft a plan, and ask you to approve it in the app, deleting right away included.
- **It can never** apply, restore or purge through these tools.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/readme/conversation-light.png">
  <img src="docs/images/readme/conversation-dark.png" alt="The disk screen with the assistant panel docked beside it: two questions, the connected agent's answers and the note that writing there approves nothing">
</picture>
<p align="center"><sub>Next version, with demonstration data.</sub></p>

In 1.0.0, `wdc mcp` does not work with clients of the MCP revision 2026-07-28. This is fixed in the next version
([changelog](CHANGELOG.md#unreleased)). Tools and behaviour: [Connect an AI agent](docs/agent.md).

## Command line

```
wdc scan                                          # where the space is
wdc explain "%USERPROFILE%\.vscode\extensions"    # why this is here
wdc plan -o plan.json                             # what may go, each item explained
wdc apply --plan plan.json                        # asks for your yes, then moves to quarantine
```

All commands: [the command guide](docs/commands.md). The rules: [what it cleans](docs/what-it-cleans.md).

## Measured

From the budget job of [CI run 52872224923](https://github.com/paulo-raoni/WinDevCleaner/actions/runs/52872224923)
(2026-12-31, commit `5e717da`), on GitHub's `windows-latest` runner (4 logical processors, no graphics card), over a
test tree of 202,108 files and 25,016 folders.

| What | Result |
|---|---|
| Scan, files already cached (median of 5) | 600 ms |
| Scan, cold (median of 3) | 5,554 ms |
| Peak private memory of the scan | 15.7 MiB |
| App idle CPU over 10 s | 0.00% (with an agent waiting: 0.16%, plus 0.31% for `wdc mcp`) |
| App private working set: idle / with the scan loaded | 15.7 / 20.6 MiB |
| App working set: idle / with the scan loaded | 55.4 / 61.1 MiB |
| App private bytes: idle / with the scan loaded | 90.0 / 94.4 MiB |
| App CPU time during a scan (median of 5): `main` / 1.0.0 | 1,125 ms / 2,047 ms |
| Size of `wdc.exe` / `WinDevCleaner.exe` | 2.82 MiB / 10.63 MiB |

These figures come from a runner, not your PC, and were measured from `main`, not from the 1.0.0 download.

## Roadmap

Open issues, not built yet:

- **Windows:** [clean many more programs](https://github.com/paulo-raoni/WinDevCleaner/issues/31),
  [uninstall programs and their leftovers](https://github.com/paulo-raoni/WinDevCleaner/issues/32),
  [find what weighs the most](https://github.com/paulo-raoni/WinDevCleaner/issues/33),
  [look after the disk without deleting alone](https://github.com/paulo-raoni/WinDevCleaner/issues/34),
  [keep the PC in order](https://github.com/paulo-raoni/WinDevCleaner/issues/35),
  [optional extras, off by default](https://github.com/paulo-raoni/WinDevCleaner/issues/36)
- **Linux:** [Linux version](https://github.com/paulo-raoni/WinDevCleaner/issues/17)
- **macOS:** [macOS version](https://github.com/paulo-raoni/WinDevCleaner/issues/24)

## Contributing

Read the working rules in [AGENTS.md](AGENTS.md) and the [development notes](docs/development.md), then open or
pick an [issue](https://github.com/paulo-raoni/WinDevCleaner/issues).

## FAQ

**Does it send anything anywhere?**
The app and `wdc` have no code that connects to the internet: no telemetry, no update check. A connected agent is
different: it receives names, paths, sizes and what you write to it (next version), and may send them to its provider.

**Do I need an agent, or administrator rights?**
No to both. A few things need an administrator and are only reported or left to you, such as reading System Restore.

**Why did cleaning free no space?**
Quarantine is a rename on the same drive. The space returns when you purge the items: any time after 7 days, or sooner
if you approve it (items only moved in the app also need every row opened and read at that move, or they wait the
7 days: next version). Nothing is purged by itself.

**Where did the old Python tool go?**
It was replaced. See [what it did, and what was dropped and why](docs/old-tool.md).

## Licence

[MIT](LICENSE).
