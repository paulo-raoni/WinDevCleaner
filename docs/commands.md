# Commands and the app

Every `wdc` command, approving and undoing in the app, and the app's language, Settings and Help. This page describes `main`, which is ahead of the 1.0.0 download.

Every read command takes `--json` for stable English JSON. `--lang en|pt-BR` picks the language
(otherwise the Windows display language). `wdc --help` lists everything.

## Where is my space: `scan`

```
wdc scan                         # the read scope: your profile without the personal folders, plus ProgramData
wdc scan C:\Users\me\.vscode     # specific folders
wdc scan --depth 3 --top 20 --throttle 5
```

A scan runs in Windows background mode (low CPU, I/O and memory priority), on one thread unless
you ask for more, and prints the largest folders and files. Sizes are **sizes on disk**. A file
with several names (hard links) is counted once, also when its other name is outside the scanned
folders. Junctions and symbolic links are recorded and never followed. Sparse and compressed files
count what is allocated. Cloud files not stored locally (OneDrive) count 0 and are never downloaded. Folders of
1 GB or more that no rule knows are flagged. A scan of the default scope also lists the **system
items** Windows manages, read through Windows' own APIs and always report-only: Recycle Bin, paging,
swap and hibernation files, error reports, crash and memory dumps, live kernel reports and System
Restore (only an administrator can read the last one). Each names the Windows setting or tool that
manages it.

`wdc scan --jobs N` (1 to 4, default 1) walks with N threads, each still in background mode, with
the same report; use it when you are waiting for the result. With more than one job the scan holds
each folder's record until it merges them, so it uses more memory than with one job. In the app,
the "Scan faster" switch does the same with 4 threads; it is off at every start and not saved.

Each scan saves a compressed snapshot in `%LOCALAPPDATA%\WinDevCleaner\snapshots` (the last 10 are
kept, and their total size is shown). The app shows the same data as a tree of sizes, with "What is
this folder?" inside a folder to explain it; an agent drills into the latest scan with the MCP tool `tree`, and reads the
system items with `system_items`.

## What grew: `diff`

```
wdc diff                         # since the previous scan of the same folders
wdc diff --min-mb 100 --limit 50 --json
wdc diff --from OLDER.json.zst --to NEWER.json.zst   # two files from the snapshots folder (scan-*.json.zst)
```

New and grown folders first, each at the place that changed (not every parent of it), then removed
and shrunk ones, and the large files that are new or grew. It needs two scans of the same folders.

## Why is this here: `explain`

```
wdc explain "%USERPROFILE%\.vscode\extensions"
```

Says why a folder or file is here: the rule that knows it (class, evidence, source, cost, how to
manage it), every condition and whether it passed, whether the item is inside the allowed roots or
forbidden (checked on its real final path), its size on disk, every name of each hard-linked file,
and what deleting it would free. A file with a name outside the item frees nothing, and `explain`
says so.

## Clean: `plan`, `apply`, `quarantine`, `restore`, `purge`

```
wdc plan -o plan.json            # the items the built-in rules may move now, each explained
wdc plan --rule vscode-caches    # only one rule; --class takes regenerable-cache, install-leftover, app-managed or never-touch
wdc plan show plan.json
wdc apply --plan plan.json       # proof of presence, then moves the items to quarantine
wdc quarantine                   # what is held, and since when
wdc restore ID                   # put an item back
wdc purge                        # delete items held for more than 7 days
wdc purge --now                  # earlier, only caches and install leftovers
```

- `plan` writes a list of choices with each item's size on disk, what deleting it would free, the
  rule and its evidence. It changes nothing. A plan older than 24 hours is refused.
- `apply`, `restore` and `purge` need **proof that a person is present**: Windows Hello when it is
  set up; otherwise a one-time code shown only in a desktop dialog, never in the console, which you
  type into the console. An interactive console alone is not proof. In the app you approve on the
  approval card (Windows Hello, or the click itself where Hello is not set up).
- `apply` does not delete. It moves each item into **quarantine**, a rename on the same volume
  (`%LOCALAPPDATA%\WinDevCleaner\quarantine`, or `<drive>:\.wdc-quarantine` on other drives): instant
  and reversible. Quarantine frees nothing by itself; every command shows what it holds.
- `restore ID` puts an item back only if its place is free. If the app recreated the folder, both
  are kept and you choose.
- `purge` deletes quarantined items older than 7 days. `purge --now` (or `apply --purge-now`)
  deletes earlier, and only caches (old temporary files count as one) or install leftovers.
  Everything else waits the 7 days, and so do items moved in the app without all of their rows
  opened and read (below).
- Free space on each affected volume is measured before and after `apply` and `purge`, and shown
  against what was expected.

## Approving and undoing in the app

While a request waits, the Plan screen shows only that request: the time left to answer; one large
line with the act and its size; a line saying whether it can be undone; and one row for each kind of
item (same rule), with a sentence on why it can go and what is lost or done again, how many there are
and their size. A click, Enter or Space opens a row: the folders with their whole paths and sizes,
the long reason and the cost. "Details", at the end of the list, says the rest, including what Windows
Hello will show. Approve and Reject stay at the bottom. A waiting request is announced on the other
screens and in the taskbar.

- When the request also deletes right away, the short sentence of each row, with its count and size,
  is the explanation: Approve is enabled only after every row was wholly on screen in a focused
  window, two or more old temporary items with all their names, and an item of no known rule whole
  (it is always open). The paths, the long reason and the cost need not be opened, so a group can be
  deleted without its paths having been opened.
- When it only moves, Approve is always enabled, and the items wait the 7 days before they can be
  deleted unless all of every row (every folder, reason and cost) was on screen when you clicked:
  then caches and install leftovers can go earlier. The app says so.
- If an item approved for deletion is moved and its deletion then fails, it stays in the quarantine
  as explained and may be deleted before 7 days: you approved deleting it for good.
- Where the card says that the click approves, Windows Hello is looked for again at that click; if
  it is set up by then, it is asked and only its answer counts.
- A request that expires, is withdrawn, is rejected, is refused or fails leaves a message that
  stays until you dismiss it.
- While you decide, only you change the screen. What the agent does meanwhile is listed in a notice.

On the Quarantine screen, the two delete buttons first show every item they would delete, and then
delete only those, still as listed; "Delete for good" is enabled only after that whole list has been
on screen, in a focused window. Restore and deletion ask Windows Hello, naming the act; where Hello
is not set up the screen says that the click itself approves.

## What is installed: `programs`

```
wdc programs
wdc programs --json
```

Lists the installed programs found in the uninstall registry keys (per user, and per machine in the
64-bit and 32-bit views) with name, version, publisher, install date and the program's own uninstall
command, for you to run yourself.

- The size is the figure the installer reports (`EstimatedSize`), not a measured size: some
  installers report nothing. Programs are ordered by that figure, largest first.
- The tool never uninstalls. It runs no command, writes nothing to the registry and moves no file;
  the registry is opened for reading only. Updates, hotfixes, system components and Store (MSIX)
  apps are not listed.
- Leftovers: each run saves the list in `programs.json` in the data folder. On the next run, for
  each program that is gone, it reports a folder that is a direct child of `%APPDATA%`,
  `%LOCALAPPDATA%` or `%LOCALAPPDATA%\Programs` and is named exactly like the program or its
  publisher (ignoring case, nothing else: `Foo` never matches `Foo Bar`, `FooBar` or `Foo 2`). A
  publisher folder is reported only when no installed program has that publisher. These are
  `install-leftover` candidates: report-only, never in a plan, and a person must confirm each one
  (`wdc explain FOLDER` says what it is).
- No winget id is shown: a guessed id would break the rule that nothing matches by substring.

## Languages, Settings and Help

The app and the command line speak English and Brazilian Portuguese (`--lang en|pt-BR`).

The app follows Windows' language and theme until you choose otherwise in Settings (the gear at the
top right); it keeps the choice. `--lang` wins for that run and is not saved.

The tile "Help" beside the navigation, or F1, opens the assistant: ready answers about the screen on
view, written in the app, with no AI. It is never there while you decide. Settings can hide the tile
and choose when the panel closes by itself.

Each screen but Settings has a balloon above the navigation with a request for your agent, such as
"Explain my space". With an agent connected it shows the request to copy and paste into the agent;
with none, how to connect one. The balloon sends nothing to any agent.
