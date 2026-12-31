# WinDevCleaner rebuild plan

Status: **section 11 (interface redesign) approved by the owner on 2026-12-23, together with the
start of slice 9.** What slices 10, 11 and 13 decided is recorded in section 11.4. Plan first
written on 2026-11-07.

## 1. Why rebuild

On 2026-11-07 the C: drive (117 GB SSD) was down to 6 to 12 GB free. The space was found and freed
by hand, with an assistant's help:

| What | Size | Where it came from |
|---|---|---|
| Claude desktop Cowork VM bundle | 8.6 GB | arrived 2026-11-04; two paths that were hard links to one file |
| NVIDIA app update artifacts | 3.7 GB | `C:\ProgramData\NVIDIA Corporation\NVIDIA app\UpdateFramework\ota-artifacts` |
| VS Code extension leftovers and caches | about 6 GB | `.obsolete` entries and hidden GUID staging folders in `%USERPROFILE%\.vscode\extensions` |

The current WinDevCleaner (code last changed July 2025, last run 2025-10-27) could not have found any
of these: it only knows a fixed list of 2025 paths. It also measures sizes wrongly and deletes in ways that are
unsafe. The goal of the rebuild is a tool that an AI agent can use to **investigate and propose**,
and that a human **approves** before anything is touched.

## 2. Audit of the current code

All files were read: `main.py`, `cleaner.py`, `programs_parser.py`, `obliterate.py`, `utils.py`,
`config_paths.json`, `limpa_custom.ps1`, `README.md`, and the old run logs in `logs/` (not tracked).

### 2.0 What it actually did

`logs/limpeza_20251027-104151.txt` records a real Deep run on 2025-10-27. It removed the Edge
`Profile 3` cache (218 MB), `CrashDumps` (287 MB) and **the whole Discord install (894 MB)**, then
hit "access denied" on `Temp` and on the **VS Code install folder** and ran the forced PowerShell
delete on both. The log reports **10.5 GB** of space while about **1.4 GB** was actually removed
(the forced deletes report 0 B and their outcome is unknown).

### 2.1 Unsafe (can destroy data or the system)

1. **Obliterate deletes whole system folders on trivial input.** `obliterate.py` joins the typed
   text straight into paths such as `C:\Program Files\{prog}` and calls `shutil.rmtree`. Typing
   `.` resolves to `C:\Program Files`, `C:\ProgramData`, `AppData\Local` and `AppData\Roaming`
   themselves; typing `..\Windows` reaches `C:\Windows`. Ordinary input is just as bad: `Microsoft`
   or `NVIDIA Corporation` deletes the whole `ProgramData\<vendor>` tree, shared by many products.
   There is no dry run and no confirmation in this mode.
2. **Obliterate's uninstall matches by substring and runs through a shell.** It runs
   `wmic product where "Name like '%{prog}%'" call uninstall` with `shell=True`. Typing `a`
   uninstalls every MSI product whose name contains an "a". The typed text is placed inside the
   command string, so quotes or `&` in it inject commands. Querying `Win32_Product` also makes
   Windows run a consistency check (and possible repair) on every installed MSI package.
   `wmic` is deprecated, and on this laptop (build 26200) `WMIC.exe` is already absent (checked
   2026-11-07), so today the uninstall step silently fails and the folder deletion runs anyway.
   (Whether `wmic ... call uninstall` asked Y/N per product was not verified.)
   (The brief said Obliterate "matches folders by name substring". The code is slightly different:
   the *uninstall* matches by substring; the *folder* step joins raw input into paths, which is the
   worse problem described in item 1.)
3. **Deep and Nuclear modes delete installed programs and user data.** Deep removes
   `AppData\Local\Programs\Microsoft VS Code` (the VS Code install), `AppData\Local\Discord` and
   `Programs\Opera`. Nuclear removes all of `AppData\Local\Programs` (every per-user app) and
   `Microsoft\Edge\User Data` (profiles, history, saved passwords, extensions).
4. **`force_delete` builds a PowerShell command by string interpolation.**
   `subprocess.run(["powershell", "-Command", f"Remove-Item -Path '{path}' ..."], shell=True)`.
   A path containing `'` breaks out of the quoted string; `shell=True` adds a second layer
   (cmd.exe) of parsing on top. It is offered on "file in use" and "access denied" errors, which
   are exactly the cases where the tool should stop, not escalate.
5. **Deep removes the `Temp` folder itself**, not its contents (`shutil.rmtree` on
   `AppData\Local\Temp`). Applications expect that folder to exist.
6. **Caches are deleted while their owner may be running** (Edge cache, Discord, VS Code). Nothing
   checks for running processes.
7. **No reparse-point handling.** The size walker and the PowerShell `Remove-Item -Recurse` path
   do not check for junctions or symbolic links, so they can measure or act on a target outside
   the intended folder. (`shutil.rmtree` on Python 3.8+ removes a junction without entering it,
   but the PowerShell fallback and the measuring code have no such guard.)
8. **Partial deletes.** `shutil.rmtree` stops at the first locked file (`cleaner.py:104`), leaving a
   program half-deleted and unusable, with no record of what was removed.
9. **`programs_parser.py` ("Insanity mode") offers deletion of any program folder** under
   `AppData\Local\Programs` and Python `local-packages`, ranked only by size and last access time.
   (Access times are often not updated on NTFS, so "last used" is unreliable.) It is not wired into
   `main.py`, but runs on its own.

### 2.2 Wrong results

10. **Hard links are counted once per path.** `os.path.getsize` per path means a file with two
   names is counted twice, and deleting one name frees nothing. This is exactly what happened with
   the Cowork VM bundle (8.6 GB counted twice; deleting one path freed 0 bytes).
11. **Overlapping targets are counted twice.** Nuclear lists `ms-playwright` twice and contains both
    `Programs` and folders inside it (Opera, VS Code), and both `Edge\User Data` and its cache
    folders.
12. **Logical size, not size on disk.** `getsize` ignores NTFS compression, sparse files (common
    for VM disk images) and cloud placeholders (OneDrive files that are not stored locally).
13. **Nothing checks that space was really freed.** The report shows the sum of the sizes it
    intended to delete. Free space on the volume is never read before or after (see 2.0: 10.5 GB
    reported, about 1.4 GB removed).
14. **Totals disagree between reports.** The size is appended to `sizes` before the deletion is
    attempted, so failed deletions are included in the TXT/CSV/HTML totals but not in the console
    total.
15. **Errors are detected by matching message text** (`"WinError 32"`, `"em uso"`) instead of the
    numeric `winerror` attribute. The `[WinError N]` part happens to be language-independent, so it
    works today, but it is fragile.

### 2.3 Obsolete or dead

16. Every target path is hardcoded to `C:\Users\<name>\...` and to 2025 apps (Python 3.10 from the
    Store, Camtasia, TikTok Live Studio, Streamlabs, Opera).
17. `config_paths.json` is never read. `limpa_custom.ps1` is never called. `utils.py` is never
    imported. `programs_parser.py` is not reachable from `main.py`.
18. `delete_path` uses mutable default arguments (`logs=[]`, `sizes=[]`), shared between calls.
19. Logs and reports are written relative to the current directory; colour escape codes from
    `colorama` end up inside the TXT and CSV files; HTML reports do not escape paths.
20. No tests, no dependency file, no packaging. The README links images (`docs/imagens/...`) that
    do not exist and calls Obliterate "coming soon" although it is wired in.

**Conclusion:** nothing of the deletion logic is worth keeping. The rebuild starts from an empty
tree; the old files move to `legacy/` for reference in the first PR and are deleted as the last
step of the rebuild (section 10).

## 3. Design principles

1. **Read-only by default.** `scan`, `explain` and `plan` never modify anything. Only `apply`,
   `purge` and `restore` write, and only from a plan file.
2. **The agent proposes, the human approves.** An agent can scan, explain and write a plan. The
   approval step is built to stop accidents and casual misuse by an agent, not a determined attacker
   with the user's own rights (see section 7).
3. **Every byte has evidence.** Each candidate carries the rule that matched it, the class, the
   reason, and the checks that were run.
4. **Measure what is real.** Size on disk, each file counted once by its file ID, and free space
   read from the volume before and after every change.
5. **Gentle on the machine.** Low CPU and IO priority, bounded memory, scoped roots. No admin
   rights in version 1: anything that needs elevation is report-only, with the exact steps for the
   human.
7. **Read scope is wider than act scope.** The tool may look at more places than it may change, so
   it can find growth anywhere it can read cheaply, while acting only inside the allowed roots.
6. **Never escalate on failure.** A file in use or access denied is reported and skipped. No
   forced deletes, no "delete on reboot", no shell commands built from paths.

## 4. Components

### 4.1 Scanner (read-only)

- **Read scope** (walked, never changed unless also in the act scope of section 5.3): the allowed
  roots, all of `%ProgramData%` (where the NVIDIA artifacts and `Package Cache` live), and
  `%USERPROFILE%` excluding the user folders of section 5.3. Never the whole disk by default.
- **System items read through their own APIs, not by walking:** Recycle Bin size
  (`SHQueryRecycleBin`), `hiberfil.sys` and `pagefile.sys` sizes, Windows error reports and
  `LiveKernelReports`, memory dumps, and System Restore shadow storage where readable without
  admin. These are always report-only, with the Windows setting or tool that manages each.
- **Optional whole-C: overview** (`wdc scan --overview`), read-only and still gentle, only when the
  human asks for it. Not part of the default scan.
- **One count per file.** Each file is identified by `(volume serial, file ID)`. Files are listed
  per directory with `GetFileInformationByHandleEx(FileIdBothDirectoryInfo)` on the directory
  handle, which returns file ID, allocation size, logical size and attributes for every entry in
  one call, without opening each file.
- **Hard links, done correctly.** Directory listings do not report link counts, and the size stored
  in a directory entry can be stale for a file with several names. So:
  - files of 1 MB or more are remembered by file ID; a second name of the same file counts 0 bytes
    (small files are not tracked, which bounds memory; their error is negligible);
  - files of 64 MB or more are checked individually: link count read by name
    (`GetFileInformationByName` where the build has it, otherwise a handle opened with no data
    access) and size re-read from the file itself. These are few, so the cost is small;
  - `explain` lists every name of a file (`FindFirstFileNameW`), including names outside the
    scanned roots. This answers "why did deleting this free 0 bytes" directly.
- **Size on disk.** Uses allocation size, not logical size, and reads compressed size for
  compressed files. Cloud placeholders (`FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`, `OFFLINE`) count 0
  and are never read, so the scan never triggers a OneDrive download.
- **Reparse points.** Only *links* (junctions, symbolic links, mount points) are recorded and never
  followed. Other reparse points (Windows compressed files, OneDrive files, deduplicated files, app
  execution aliases) are measured normally.
- **Gentle.** The process enters background mode (`PROCESS_MODE_BACKGROUND_BEGIN`, which lowers
  CPU, IO and memory priority), runs single-threaded by default, and can pause between directories
  (`--throttle`). Memory is bounded by streaming: only per-directory totals, the top-N largest
  files and the large-file ID set are kept. Section 6 decides whether an optional bounded parallel
  walk is worth offering.
- **Snapshots.** Each scan stores per-directory totals (to a configurable depth) and the top-N
  files as one compressed JSON file under `%LOCALAPPDATA%\WinDevCleaner\snapshots\`. Only the last
  N snapshots are kept, and their total size is reported. SQLite is not used in version 1; it is
  reconsidered only if history queries need it. `wdc diff` answers "what grew since the last
  cleanup" by comparing two snapshots; it shows new and grown directories first, even when no rule
  knows them.
- **Discovery.** Large or fast-growing folders anywhere in the read scope that no rule matches are
  reported as `unknown`. Unknown items are never actionable; they are what an agent investigates
  next. With `%ProgramData%` in the read scope, this would have caught both the Cowork bundle and
  the NVIDIA artifacts.

### 4.2 Rule base (evidence-based)

Rules are data files in the repo (`rules/*.toml`), reviewed like code, and **compiled into the
executable** at build time. Only built-in rules can make an item actionable. A local rules folder
may add rules for discovery and explanation, but those rules are always report-only, so an agent
that writes a rule file cannot make something deletable. Each rule has:

- `id`, `title`, `paths` (environment-variable based patterns, never a user name);
- `class`, one of:
  - `regenerable-cache`: the owner rebuilds it automatically; deleting costs only time or a
    download;
  - `install-leftover`: left behind by an install or update that has finished;
  - `app-managed`: the app manages it; the right action is the app's own setting or tool, and the
    rule only explains how;
  - `never-touch`: user data, system files, or anything whose loss is not recoverable;
- `evidence`: how we know, as text plus a source (vendor documentation, an observed case with its
  date, or a check the tool runs);
- `conditions`: checks the tool runs before an item is eligible, chosen from a fixed set
  implemented in code (no scripts in rules), for example `process-not-running`, `older-than`,
  `listed-in-file`, `not-referenced-by`, `version-matches-installed`, `name-matches-regex`;
- `action`: `quarantine`, `report-only`, or `open-app-setting` (with the instructions);
- `cost`: what happens after removal (for example "re-downloads 8.6 GB", "shaders recompile, first
  game launch stutters");
- `last_verified`: the date the rule was last confirmed on a real machine.

Starting rules, from what was real on 2026-11-07:

| Rule | Class | Paths | Conditions and evidence |
|---|---|---|---|
| VS Code obsolete extensions | install-leftover | `%USERPROFILE%\.vscode\extensions\<folder>` | folder is listed in `extensions\.obsolete` **and** not referenced by `extensions.json`; `Code.exe` not running. VS Code writes `.obsolete` to mark folders it will remove; it often does not finish. |
| VS Code GUID staging folders | install-leftover | hidden folders in `.vscode\extensions` named like a GUID | name matches the GUID pattern; older than 1 day; not referenced by `extensions.json`; `Code.exe` not running. These are extraction folders from interrupted installs. |
| VS Code caches | regenerable-cache | `%APPDATA%\Code\Cache`, `CachedData`, `CachedExtensionVSIXs`, `Code Cache`, `GPUCache` | `Code.exe` not running. Rebuilt on next start. |
| VS Code family | same rules | `.vscode-insiders`, `.cursor`, and the C/C++ extension's `ipch` cache | same conditions per product. `workspaceStorage` is report-only (holds per-workspace state). |
| NVIDIA app OTA artifacts | install-leftover, **report-only in version 1** | `C:\ProgramData\NVIDIA Corporation\NVIDIA app\UpdateFramework\ota-artifacts` | leftover when the artifact's driver version is **equal to or older than** the installed driver. NVIDIA and Windows number driver versions differently (Windows `32.0.15.6094` is NVIDIA `560.94`), so the rule converts before comparing. A newer artifact may be a pending update. Removing it needs admin, so version 1 only explains the exact steps. |
| NVIDIA shader caches | regenerable-cache | `%LOCALAPPDATA%\NVIDIA\DXCache`, `GLCache`, `%APPDATA%\NVIDIA\ComputeCache` | no game or GPU app holding files open (files in use are skipped). Cost: shaders recompile. The lasting fix is the "Shader Cache Size" setting in the NVIDIA app, which the rule explains. |
| Steam web cache | regenerable-cache | `%LOCALAPPDATA%\Steam\htmlcache` | `steam.exe` not running. |
| Claude desktop data and Cowork VM bundle | app-managed | `%LOCALAPPDATA%\Claude-Data\**`, `%APPDATA%\Claude\**` | `report-only`. Observed 2026-11-07: the bundle existed under two paths that were hard links to one file; deleting one freed 0 bytes, and the app re-downloads it. Claude's own `Claude-Data\README.txt` says never to delete that folder and to use Settings > This computer > System > Storage, or Help > Troubleshooting > Clear Cache and Restart. The rule shows those steps and the link count. |
| Windows component store and system | never-touch / app-managed | `%WINDIR%`, `WinSxS`, `pagefile.sys`, `hiberfil.sys`, `Windows.old`, reserved storage, Recycle Bin, error reports, memory dumps, `ProgramData\Package Cache` | never touched. The rule shows the size and points to Windows' own tools (Storage Sense, Disk Cleanup, `DISM /Online /Cleanup-Image /StartComponentCleanup`, emptying the Recycle Bin) as advice only. `Package Cache` holds installers that uninstall and repair need. |

Exact path patterns are confirmed against the machine before each rule ships; only top-level folder
names were checked for this plan.

Adding a rule is a reviewed change with its evidence. When an agent finds an `unknown` item, its
output is a proposed rule plus the evidence, not a deletion.

### 4.3 Three faces, one engine

All three call the same engine (a Rust library). None has cleaning logic of its own.

| Face | For | What it is |
|---|---|---|
| `wdc.exe` | humans in a terminal, scripts | headless command line, JSON output on every read command |
| `WinDevCleaner.exe` | humans | installable desktop app with a window |
| `wdc mcp` | any AI agent with MCP (Claude Code, Codex, others) | MCP server that can drive the **whole** app, while the human watches it in the window |

The command line and the app are two executables because a Windows program is either a console
program or a window program; one file doing both flashes a console window. The installer puts both
in place and adds `wdc` to `PATH`.

### 4.4 Command line

`wdc.exe` commands:

| Command | Writes? | What it does |
|---|---|---|
| `wdc scan [--overview] [--json]` | snapshot only | gentle scan of the read scope and system items; saves a snapshot |
| `wdc diff [--since last-apply]` | no | what grew or appeared between two snapshots |
| `wdc explain <path> [--json]` | no | rule match, class, evidence, conditions and their results, hard-link names, size on disk, owning process if running |
| `wdc plan [--class ...] [--rule ...] -o plan.json` | writes the plan file | the eligible items with their evidence and expected bytes freed (a file whose other names stay outside the plan counts zero) |
| `wdc apply --plan plan.json` | **yes** | needs human presence proof; see section 7 |
| `wdc quarantine list`, `wdc restore <id>`, `wdc purge` | yes | manage quarantine; same proof |

### 4.5 Desktop app

A window with: where the space is (tree with sizes and growth since the last scan), candidates
grouped by class with their evidence, the plan with a checkbox per item, apply with a live
free-space readout, and the quarantine with restore. It redraws only when something changes, so it
uses no CPU while idle, and it runs only while open: no service, no tray process.
Section 11 redesigns this interface.

### 4.6 Agent mode: the agent drives the app, the human watches

The model is the browser MCP: the agent operates the real application, and the human sees every
step in it.

- **Connection.** The agent's configuration starts `wdc mcp` (stdio, the transport every MCP client
  supports). If the app is open, `wdc mcp` connects to it through a local named pipe that only the
  same Windows user can open, and every call goes through the app. If the app is closed, `wdc mcp`
  runs the engine headless; with `--show` it opens the app first. A headless server looks for the app
  before each call and switches to it when the app answers (never back to headless; a disconnected
  agent never falls back), and every tool result carries `app` (`connected`, `headless` or `blocked`).
  Both MCP protocols are served, with the `initialize` handshake and without it (revision 2026-07-28),
  and the mode is chosen once per process, at the first request that needs it.
- **What the app shows.** A banner "Agent connected: <client name>" (the name the MCP client
  reports, such as Claude Code or Codex), and a live list of its activity: each call as it happens
  ("scanning `%LOCALAPPDATA%`", "explaining `.vscode\extensions\...`", "plan drafted: 12 items,
  6.1 GB"), with its status and result. That list is on the Agent screen; the strip at the top of
  every screen shows the connected agent's last call. The views follow along, so the human sees the
  same folder or plan the agent is looking at.
- **Human controls.** "Pause agent" and "Disconnect agent" buttons are always visible. A paused
  agent's calls wait; a disconnected one gets an error.
- **What the agent can do.** Everything a human can do in the app: scan, diff, explain, open views,
  draft and edit plans, and talk with the person in the app: `wait_for_message` gives it what the
  person typed in the assistant's panel, and `reply` shows its answer there; neither approves or
  changes anything. To apply, purge or restore it calls `request_apply`, which opens an approval
  card in the app with the plan and its evidence; the human approves with Windows Hello (section 7).
  The agent gets back approved, rejected or timed out. With the app closed, `request_apply` returns
  "needs the human: open the app" and nothing is changed.
- **Cost.** The extra pieces are the named-pipe link and the activity log, both small. The window
  itself is the larger piece and is shared with plain human use. Nothing runs when neither the app
  nor an agent is using it.

## 5. Safety model

### 5.1 Plan files

A plan is **a list of choices, not a list of authorisations.** Each item has its path, the file ID
of the item itself (folder or file), the file IDs of the files of 1 MB or more inside it, rule id,
class, size on disk, expected bytes freed, and the time of the scan. Listing every small file of a
100,000-file cache would make plans huge and every item "changed"; it is not done.

`apply` trusts nothing in the plan file. For every item it:

1. re-runs the matching against the built-in rules and re-checks every condition (process not
   running, driver version, `.obsolete` listing) at that moment;
2. opens the item **once**, without following links (`FILE_FLAG_OPEN_REPARSE_POINT`), and checks on
   that open handle its file ID and its real final path (`GetFinalPathNameByHandleW`) against the
   allowed and forbidden roots. Short names (`PROGRA~1`), `..` and trailing dots are resolved by
   Windows itself this way, not by string comparison;
3. renames it into quarantine **through the same handle** (`SetFileInformationByHandle` with
   `FileRenameInfoEx`), so nothing can be swapped in between the check and the move.

Items that changed, no longer match, or fail a condition are skipped and reported. A plan older than
24 hours is refused as a whole.

### 5.2 Quarantine before delete

- `apply` **renames** items into a quarantine folder on the same volume
  (`%LOCALAPPDATA%\WinDevCleaner\quarantine\<plan-hash>\` on C:, `<drive>:\.wdc-quarantine\` on other
  volumes). A rename is instant and fully reversible with `wdc restore`.
- The quarantine folder itself is created by the tool, owned by the user, checked on an open handle
  like any item, and refused if it is or contains a link.
- Quarantine frees **no** space by itself. Space is freed by `wdc purge`, which deletes quarantined
  items older than 7 days (owner decision, section 9).
- Early purge (before 7 days) is allowed only for items of class `regenerable-cache` or
  `install-leftover` whose `explain` output was shown in the approval step (owner decision, section
  9; what counts as shown is in 11.3), by the same rule on every path: `apply --purge-now` and `purge --now` both enforce it.
- Every command prints the bytes currently held in quarantine, so the space it occupies on a tight
  disk is never hidden.
- `restore` puts an item back only if its original path is free. If the app has recreated the
  folder meanwhile, restore stops and reports both, and the human chooses.
- Quarantine paths are kept short (`q\<n>\`) and long-path aware, so moving an item never pushes it
  past path-length limits.
- An item that cannot be renamed (file in use, access denied) is skipped and reported. There is no
  forced deletion.

### 5.3 Allowed and forbidden roots

- **Act scope (allowed roots):** `%LOCALAPPDATA%`, `%APPDATA%`, `%TEMP%`, `%USERPROFILE%\.vscode`
  (and `.vscode-insiders`, `.cursor`), `%USERPROFILE%\.cache`, and package-manager caches (`npm`,
  `pip`, `uv`, `nuget`, `gradle`). `%ProgramData%` is read but not acted on in version 1.
- **An allowed root itself is never an item.** Only things inside it are, so `%TEMP%` the folder
  can never be moved, only its contents.
- **Forbidden, always**, whatever a rule says:
  - `%WINDIR%` and everything under it (including WinSxS), `Program Files` and
    `Program Files (x86)` (programs are removed only by their own uninstaller), the volume root;
  - `%USERPROFILE%` itself and its user folders (Documents, Desktop, Pictures, Videos, Music,
    Downloads, OneDrive);
  - Windows secrets: `%APPDATA%\Microsoft\Protect` (encryption keys), `Microsoft\Credentials`,
    `Microsoft\Vault`, `.ssh`, `.gnupg`, and any other credential store;
  - virtual disks (`*.vhd`, `*.vhdx`: WSL, Docker, VMs), Outlook data (`*.pst`, `*.ost`), and
    messenger data folders (WhatsApp, Telegram, Signal);
  - browser profile data other than named cache subfolders;
  - any folder that contains a `.git` directory;
  - the quarantine folder.
- Every check is made on the real final path of an open handle (section 5.1), never on the text of
  a path.

### 5.4 Free space measured every time

`apply` and `purge` read free space on each affected volume (`GetDiskFreeSpaceExW`) before and
after, and report expected against actual. A gap is explained where possible and recorded with the
snapshot: other links of the same file, files in use or still pending deletion, other processes
writing meanwhile, and System Restore, which can keep the old blocks of deleted files in shadow
storage until its own limit is reached.

### 5.5 Programs

The old Obliterate mode is dropped. Its replacement is read-only: list installed programs from the
uninstall registry keys (per-user and per-machine) with their size and install date, and show the
program's own uninstall command or the `winget uninstall --id <exact id>` command for the human to
run. After an uninstall, folders left in the allowed roots whose name equals the program's
publisher or product name are reported as `install-leftover` candidates, which still need a human to
confirm. Nothing matches by substring.

## 6. Stack

Decided by a cold analysis on 2026-11-07, at the owner's request (section 9), with a local
micro-benchmark run on this laptop at low priority and published evidence. "Measured" means
measured on this laptop; "estimate" means not measured.

### 6.1 The bottleneck is the Windows call, not the language

Local benchmark, warm cache, `%USERPROFILE%\.vscode\extensions` (29,377 files, 464 directories,
1.98 GB), each method single-threaded in background mode, median of 3 runs, through Python `ctypes`:

| Method | Wall time | Hard-link dedup | Size on disk |
|---|---|---|---|
| `FindFirstFileExW` (basic, large fetch) | 0.085 s | no | no |
| `GetFileInformationByHandleEx(FileIdExtdDirectoryInfo)` | **0.094 s** | yes (128-bit IDs) | yes |
| `GetFileInformationByHandleEx(FileIdBothDirectoryInfo)` | 0.108 s | yes | yes |
| `NtQueryDirectoryFile` | 0.108 s | yes | yes |
| `os.scandir` + `os.stat` on every file | 2.33 s | yes | no |
| `GetFileInformationByName` on every file | 2.43 s | yes | yes |
| open every file + `GetFileInformationByHandle` | 2.81 s | yes | yes |

- Reading a whole directory per call is about **25 times faster** than asking about each file, and
  about 90% of the slow methods' time is inside Windows. A compiled language gains at most about 2x
  over Python on the fast path (estimate).
- **Chosen enumeration:** `FileIdExtdDirectoryInfo` (falls back to `FileIdBothDirectoryInfo` on file
  systems without it). It returns 128-bit file IDs, sizes on disk, attributes and the reparse tag,
  so links and cloud placeholders are recognised without opening anything. Per-file checks
  (`GetFileInformationByName`, about 80 µs each, measured) are kept for large files and plan
  candidates only, as section 4.1 describes.
- **No shortcut without admin (measured):** the USN change journal is readable without admin but
  hides file names, and on this C: it holds only about 17 hours of activity (32 MiB). Reading the
  MFT directly needs admin. Snapshots stay the way to answer "what grew".
- **Hard-link sizes can be stale** in directory entries of the other names (published:
  [Raymond Chen, The Old New Thing](https://devblogs.microsoft.com/oldnewthing/20111226-00/?p=8813)).
  This is why large files are re-read individually.

### 6.2 Decision: Rust

| | Rust | Go (runner-up) | Python |
|---|---|---|---|
| Memory during a 200k-file scan | 6 to 15 MB (estimate), no garbage collector | 15 to 30 MB (estimate), garbage collected | 35 to 50 MB for the scanner alone (extrapolated from measurement), 60 to 100 MB with a UI and MCP |
| Start-up | under 10 ms (estimate) | under 10 ms (estimate) | 107 ms with the needed modules (measured) |
| Executable | one `.exe`, 4 to 8 MB (estimate) | one `.exe`, 12 to 20 MB (estimate) | interpreter and packages on C:, or a 15 to 40 MB bundle |
| Windows API bindings | `windows-sys`, generated from Microsoft's metadata, every structure typed | `x/sys/windows`; the directory-record structures and `FindFirstFileNameW` must be declared by hand | `ctypes` by hand |
| Robustness | memory- and data-race safety checked at compile time; an ignored error is a compiler warning; exhaustive matching over rule classes and actions | memory-safe; errors are easy to ignore silently; races found only at run time | memory-safe; exceptions |
| MCP SDK | official, Tier 1 (`rmcp`; moved from 0.x to 3.x in 20 months, so the version is pinned) | official, Tier 1, stable v1 API | official, Tier 1 |
| Desktop UI | egui (no web engine) | Fyne or Wails | Qt (PySide), heavy |
| Build cost | heaviest (1 to 3 min, 1 to 2 GB build folder), paid only in the cloud and on CI | light | none |

Zig and C++ were dropped (no official MCP SDK; Zig is pre-1.0; C++ is not memory-safe for a tool
that decides what to delete). C# Native AOT was dropped because it cannot build Windows binaries from
the Linux cloud session at all. Sources for every row are in the analysis notes.

**Why Rust:** for a kernel-bound workload all compiled languages tie on speed, so the deciding
criteria are the other two the owner set. Rust is the most robust (the compiler rejects whole
classes of mistakes, which matters most in code that deletes files) and the lightest to run (no
garbage collector, lowest memory floor, smallest executable). Its real cost, build weight, never
touches the laptop: builds run in the cloud session and on the `windows-latest` runner.

**The product is Rust only. Nothing is hybrid.** Go was the runner-up of the comparison, nothing
more: no Go code is written. The first slice measures the Rust scanner against fixed budgets
(section 6.4). Go is reconsidered only if Rust misses those budgets, or if the cloud session cannot
build Windows binaries in Rust, and then as a replacement decided by the owner, never alongside.

### 6.3 Parallel walk

- **Default: one thread in background mode,** with optional `--throttle`. Warm, a compiled scanner
  finishes this scope well under a second (estimate); extra threads would compete with what the
  owner is doing.
- Cold cache on an NVMe SSD, parallel walks are 5 to 7 times faster in published Linux benchmarks
  ([gdu](https://github.com/dundee/gdu), [diskus](https://github.com/sharkdp/diskus)); a single thread
  here is estimated at 2 to 10 s cold, acceptable for a background tool.
- **Optional `--jobs N`, capped at 4, still in background mode,** for the desktop app when the
  owner is waiting at the screen. The design keeps per-worker totals that merge cleanly, but the option
  ships only if the benchmark shows a cold-cache gain above 2x.

### 6.4 Budget check in the first slice

Runs on the `windows-latest` runner, never on the laptop, against the real Rust scanner of slice 1
(section 6.1's enumeration with background mode, dedup, per-directory totals and one snapshot
write). It becomes a permanent CI check, so the scanner can never quietly get heavier.

- **Fixture,** generated on a fresh 4 GiB VHDX (detached and re-attached for cold runs): 200,000
  files in about 25,000 directories shaped like `node_modules` and VS Code extensions; 1,000
  hard-link pairs and one file with a name outside the scanned root; a stale-size link; junctions
  (one looping, one to `C:\Windows`) and symbolic links; a sparse file; a compressed file; real
  cloud placeholders from a test sync root whose data-fetch callback counts every call; an offline
  file; a path over 260 characters; Unicode names; a directory the user cannot read; a file held
  open exclusively.
- **Metrics:** wall time, CPU time, peak working set and peak private bytes, IO counters, start-up
  time, executable size, build time; warm (5 runs) and cold (3 runs); `--jobs` 1, 2 and 4.
- **Pass criteria:** results equal to the generator's expected values (every hard-link group
  counted once, stale size corrected, no link followed, zero data-fetch callbacks, denied and locked
  items reported without failing). Budgets: warm scan of 200k files at most 2 s, cold at most 15 s,
  peak private memory at most 40 MB, start-up at most 50 ms, `wdc.exe` at most 15 MB. The desktop app
  gets its own budget in slice 1: idle CPU about 0%, memory while open at most 80 MB (to be
  confirmed by measurement).
- The runner is elevated, so behaviour without admin cannot be reproduced there; that part was
  already measured on the laptop.

### 6.5 Supporting choices

- `windows-sys` for Windows calls; Windows Hello through the `windows` crate's WinRT bindings.
- Snapshots as compressed JSON (`serde_json` + `zstd`) in version 1. If SQLite is ever needed,
  `rusqlite` with its bundled SQLite builds on the Windows runner with no setup.
- TOML rules through `serde` and `toml`, embedded in the executable at build time.
- Messages in English and pt-BR through a message catalogue (for example `fluent` or a small
  built-in table).
- Desktop app: **`egui`** (pure Rust, MIT/Apache licence, redraws only on events, no web engine).
  Considered and not chosen: Tauri (nicer web-based UI, but the WebView2 engine adds an estimated
  80 to 150 MB while open) and Slint (light, but its licences need care in an MIT project). The
  slice-1 budget check confirms the choice.
- MCP: `rmcp`, version pinned; the app link is a named pipe whose access list allows only the
  current user.
- Releases: a tag builds both executables and an installer (MSI) on the Windows runner; a `winget`
  manifest can follow.

## 7. How the human approves

- `scan`, `diff`, `explain` and `plan` work freely for any agent, through MCP or the shell.
- **The main path is the app:** the agent drafts the plan, the app shows it as an approval card with
  what each item is and its evidence, the paths and the long reason one click away (11.3), and the
  human approves there with Windows Hello (section 4.6).
- `apply`, `purge` and `restore` show the plan summary (items, classes, expected bytes freed) and
  then require **proof that a person is present**, which an agent driving a terminal cannot produce:
  - a **Windows Hello** prompt (PIN, face or fingerprint) through `UserConsentVerifier`, when Hello is
    set up;
  - otherwise a random one-time code shown only in a desktop dialog, never printed to the console,
    which the human types into the console.
- An interactive console alone is not accepted as proof: agents can open real terminals, and the
  plan hash is known to whoever wrote the plan.
- Limits, stated plainly: this stops accidents and casual misuse. An agent that also controls the
  screen (computer use) could read the dialog; Windows Hello is the barrier for that case.
- The repo ships a Claude Code permissions snippet that denies `wdc apply`, `purge` and `restore`.
  It is a convenience only: such rules match command text and are bypassed by `wdc.exe`, a full
  path or `cmd /c`.
- Without the app: the agent writes `plan.json` and explains it; Paulo reviews it with
  `wdc plan show plan.json`, then runs `wdc apply --plan plan.json` in his own terminal.

## 8. Delivery: vertical slices

Work is delivered in **vertical slices, never in layers**. Each slice is one pull request that gives
the owner one capability he can use, cut through every part it needs: engine, `wdc.exe`, MCP tool,
the desktop app view, the agent's activity in the app, messages in both languages, and its tests.
No slice builds "the engine" or "the UI" on its own.

Code, builds and tests run in a **cloud session** on `paulo-raoni/WinDevCleaner`; Windows-specific
tests run on a GitHub Actions `windows-latest` runner, free because the repository is public
(checked 2026-11-07). Nothing heavy runs on the laptop: Paulo only installs and runs the release.

| Slice | What the owner can do after it | Proven by |
|---|---|---|
| 1. **Where is my space?** (walking skeleton) | Run `wdc scan`, open the app and see the tree of the read scope with sizes on disk; connect Claude Code or Codex to `wdc mcp`, watch "Agent connected" and each scan appear live in the app; pause and disconnect the agent. Installer, both executables, English and pt-BR. Old code moved to `legacy/` as `.txt` files. | Windows CI fixtures: a 64 MB file with two names counts once, also when the second name is outside the scanned root; a junction is not followed; sparse and compressed files count their allocation; the budget check of section 6.4 (scanner and app); a 1,000,000-file tree under the memory and time limits, with background mode checked; an MCP client test that drives a scan and sees it mirrored in the app's activity log; a pipe test that another user cannot open. Every test is first shown failing with its guarding line removed. Placeholder handling is tested only if a Cloud Files sync root can be registered on the runner; otherwise it is listed as untested. |
| 2. **What grew since last time?** | `wdc diff` and the app's "growth" view; an agent can ask "what grew" and the app shows the answer it is reading; system items (Recycle Bin, hibernation, error reports, dumps) appear with the Windows tool that manages each. | `diff` on two snapshots of a fixture that grew; snapshot retention keeps only N and reports their size; system-item sizes read from their APIs. |
| 3. **Why is this here, and what would deleting it free?** | `explain` everywhere: rule match, class, evidence, every name of a hard-linked file and its true size on disk. The first rules: the VS Code family, NVIDIA artifacts and shader caches, Steam, Claude desktop data (report-only), Windows items (never-touch). Unknown large or growing folders are flagged. | fixture trees per rule (an `.obsolete` list, GUID folders, driver versions older, equal and newer than installed, the Windows-to-NVIDIA version conversion); the Cowork case reproduced: two names, one outside the plan, "expected freed: 0"; a local rule file cannot make an item actionable. |
| 4. **Clean the VS Code leftovers safely** (first slice that changes the disk) | An agent drafts a plan, the app shows the approval card, the owner approves with Windows Hello; items move to quarantine, free space is measured before and after, early purge is allowed for caches and install leftovers, `restore` works. The same from `wdc apply` with presence proof. | on a small VHDX created by the test: apply then restore gives an identical tree; restore refuses when the folder was recreated; an item swapped for a junction after planning moves nothing; a condition that became false (fake process started) skips the item; a forbidden-root suite (`..`, short names, trailing dots, a junction into `C:\Windows`, user folders, an allowed root itself); purge before 7 days refuses items that are neither cache nor install leftover, on both paths; the hard-link fixture reports expected 0 and measures 0; apply without presence proof refuses, also from a pseudo-console (ConPTY) and from MCP without the app. |
| 5. **Clean the other known cases** | The cleaning path of slice 4 opened to the shader caches, Steam and the other cache rules; NVIDIA stays report-only in version 1 with exact steps. | the slice-4 suite run for each rule's fixture. |
| 6. **Faster scan when I am waiting** (only if measured worth it) | Optional `--jobs` (at most 4) and the app's "scan faster" switch; optional whole-C: overview. | cold-cache benchmark shows more than 2x gain for `--jobs 4`; otherwise this slice is dropped and the reason recorded. **Built on the owner's decision of 2026-11-11** at 1.66x: see below. |
| 7. **Which programs take the space, and how do I remove one?** (section 5.5) | `wdc programs`, the app's programs view and an MCP tool: installed programs from the per-user and per-machine uninstall keys with size and install date, and the program's own uninstall command or `winget uninstall --id <exact id>` for the human to run; after an uninstall, leftover folders in the allowed roots named exactly as the publisher or product are reported as `install-leftover` candidates. Read-only: the replacement of the old Obliterate mode. | fixture uninstall keys (per-user and per-machine, 32- and 64-bit views) read back exactly; a leftover named by exact match is reported and a substring is not; nothing on disk or in the registry changes. |
| 8. **Clean the caches the old tool cleaned** | Rules for the old SAFE list that had none: Edge's cache subfolders, pip's cache (also the Store Python's), uv's cache, Playwright's downloaded browsers, and old files in `%TEMP%`; each through the slice-4 path. | each rule's fixture through the per-rule apply suite; Edge profile data next to its cache stays forbidden. |

**Slice 6 measured, then decided by the owner (2026-11-11).** The budget check measured, on the
`windows-latest` runner, a cold walk of the 202,108-file, 25,015-folder fixture on a VHDX detached and
re-attached before each run, with the scanner's own Windows calls: 1 worker 4,831 ms, 4 workers 2,914 ms
(medians of 3, interleaved), a ratio of 1.66. The 2x threshold above was written by the session that
drafted this plan, not decided by the owner; a session first applied it and dropped the slice. The
owner's words: "why would I leave out an improvement that gives me a 40% gain?" So the slice is built:
`--jobs` up to 4, opt-in, the default staying one thread in background mode. The optional whole-C:
overview is not part of it. The measurement stays in the budget report
(`tools/wdc-bench/src/parallel.rs`).

Slice 7 was missing from this table although section 5.5 asks for it: without it, the old Obliterate
mode would have no replacement (section 10, point 2). It was added on 2026-11-11.

Slice 8 was added on 2026-11-11 for the same reason: the old tool's standard clean emptied caches no
rule covered. The owner approved it the same day.

Slice 1 is the largest because the skeleton touches every face at once; each later slice is
smaller. Slices 1 to 3 never change the disk and already would have found and explained all three
cases of 2026-11-07.

The first real run on this laptop, after slice 1, is a scan in background mode with the app open,
watched in Task Manager for CPU and memory.

## 9. Owner decisions (2026-11-07)

1. **Language:** not tied to Python or to any stack. The choice goes to whatever is fastest, most
   robust and lightest to run. The cold analysis chose **Rust** (section 6); the product is Rust
   only, with no hybrid.
2. **Interface language:** both English and Brazilian Portuguese. Every user-facing message goes
   through a message catalogue from slice 1; English is the default, `pt-BR` follows the Windows
   display language or `--lang`. JSON output for agents stays English and stable.
3. **Quarantine time:** the prudent default, 7 days before purge.
4. **Legacy code:** moved to `legacy/` in slice 1 and kept as a reference during development. It is
   deleted only after the full migration (see the definition of done, section 10).
5. **Early purge on a full disk:** `regenerable-cache` and `install-leftover` items may be purged
   before the 7 days, once the human has seen their `explain` output in the approval step. Every
   other class waits the full 7 days. What counts as seen (decided by the owner on 2026-12-27,
   because a screen a person can read is one a person does read):
   - **A deletion right away:** the short sentence of each row (why it can go, what is lost or done
     again), with the count and the size, is the explanation shown to the person. The paths, the
     long reason and the cost are one click away and need not be opened. Approve works only after
     every row was wholly on screen, two or more old temporary items with all their names, and an
     item of no known rule whole, always open.
   - **A move:** the items are recorded as `explained` only if all of every row, every folder,
     reason and cost, was on screen at the click; otherwise they wait the 7 days.
6. **Legacy kept unrunnable:** the old files go to `legacy/` with a `.txt` suffix added (for example
   `legacy/cleaner.py.txt`), readable as reference but impossible to run by accident.
7. **Three faces:** a headless command line, an installable desktop app, and an MCP server through
   which any agent can drive the whole app while the human watches every step in it (section 4.3).
   The terminal UI of the first draft is dropped.
8. **Vertical slices,** never layers (section 8).
9. **Interface redesign (2026-12-23):** the owner chose direction A, Disk, for the desktop app,
   among three shown as a clickable prototype; egui stays (section 11).

## 10. Definition of done for the rebuild

1. Slices 1 to 5 are merged, each with its tests passing on the Windows runner; slices 6, 7 and 8
   are merged.
2. Every capability of the old tool that is kept has a replacement; the ones dropped (Deep, Nuclear,
   Obliterate deletion) are listed with the reason in `docs/old-tool.md`, linked from the README.
3. The README is rewritten for the new tool, short, with the manual in `docs/` (slice 15).
4. **Final step: delete the `legacy/` folder** in its own commit.

## 11. Interface redesign

### 11.1 Direction

- The app's icon is the stage: a disk drawn as a ring, one numbered segment per top folder of what
  was scanned, and the free space of the volume written in the centre. The ring stands for the
  scanned space, not for the whole disk, and says so: the default scan never reads the whole disk
  (the default read scope, `scope.rs`). An inner ring is the quarantine, whose bytes are not counted
  in the outer ring.
- What can leave is an amber slice. It appears once a plan is drafted, because a scan alone does not
  know it; before that the screen offers to draft one.
- Moving to quarantine takes the slice from the outer ring to the inner ring: it still takes space.
  Deleting for good takes it out of both, in red with a hatch pattern, so colour is never the only
  sign.
- One subject per screen, a large title, little text, detail on request. A navigation bar at the
  bottom with Space, Growth, Explain, Plan, Quarantine, System, Programs, Agent. The agent's name,
  Pause or Resume, Disconnect, "Allow agents" after a disconnection, the link error, and the agent's
  current or last call with its status stay visible on every screen (section 4.6); the Agent screen
  holds the full activity list.
- Font Inter, embedded, with fixed-width figures; paths in a monospace font.
  - Dark: backgrounds #0b0f1a, #111827, #1f2937; text #f9fafb, #cbd5e1, #9ca3af; border #374151;
    blue #3b82f6 and #60a5fa, button fill #2563eb; teal #2dd4bf; amber #fbbf24; red text #f87171,
    red fill #b91c1c. On #1f2937, blue text is #60a5fa, never #3b82f6.
  - Light: backgrounds #f4f7fb, #ffffff, #eef2f8; text #13203a, #33415c, #566175; border #d3dbe8;
    blue #2563eb; teal #0f766e; amber text #8a5a00; red #b91c1c.
  - The theme and the language follow Windows until the person chooses otherwise in Settings, the
    gear of the agent strip. Both choices are kept, in `settings.json` of the app's data folder,
    beside the plans, so that nobody chooses them again at every start. The theme has three choices,
    System, Light and Dark (called System, not Windows, because Linux and macOS versions are planned,
    issues 17 and 24): it is now kept, so without the first whoever chose once could never
    follow Windows again.

### 11.2 Rules every slice keeps

- **Safety.** Section 7 is unchanged: nothing is deleted without a person's approval, quarantine
  comes before deletion, Windows Hello stays, an agent never approves. The engine (scan, rules,
  plan, apply, restore) and the MCP contract are not changed. A slice that seems to need it stops
  and asks the owner. The owner approved one addition to the contract on 2026-12-29 (slice 19): the
  tools `wait_for_message` and `reply`, with the other nine unchanged.
- **Motion** has a purpose: a line that draws itself, items that enter in sequence, a figure that
  counts, an immediate answer to a press. It runs only during a transition or real work: transitions
  are short (under one second), nothing moves continuously, and then drawing stops completely. A
  waiting request redraws at most once a second for its countdown. The reduced-motion setting of
  Windows is respected, also when it changes while the app is open. On the approval screen all the
  content is there from the first frame, the buttons never move, and nothing draws the eye to
  Approve; Approve and Reject have comparable weight.
- **Motion and the software renderer.** Measured on 2026-12-23 on the `windows-latest` runner (4
  processors, no graphics card, Windows' software renderer), 5 runs each, medians: a test program
  with the new look used 0.00% CPU at rest and drew no frame, with 16.1 to 20.5 MiB of private
  working set (the present app's approval: 18.0 MiB). While something moved, it used 321% of one
  processor and drew about 4.5 frames per second; the present scanning view used 305% at about 8. A
  computer with a graphics card was not measured. So: where Windows draws without a graphics card,
  the app shows final states with no motion, as it does with reduced motion; and the scanning screen
  has no endless animation on any computer: it redraws when its figures change, at most 4 times per
  second.
- **Weight.** The app budget of section 6.4 stays: about 0% CPU idle, at most 80 MB. Each slice
  records the budget check before and after.
- **Access.** Keyboard only, visible focus, a name and role for each custom widget, text contrast of
  at least 4.5:1, no meaning by colour alone, Windows' high-contrast mode, scales of 100% to 200%,
  and the minimum window of 640x400 with nothing cut without a sign. A small window shows fewer
  things, not the same things smaller: no visible sentence repeats another, and no line of the
  request or of the quarantine's confirmation is half cut by the edge of its list.
- **Two languages** on every screen.
- **Evidence.** Each pull request shows its screens before and after, in both themes and both
  languages, with fictional demonstration data labelled as such. No real folder or user name.
- egui cannot blur what is behind a layer; a translucent layer of 80 to 92% opacity stands in.

### 11.3 The approval screen

In this order, readable without scrolling at 1120x720 for a handful of kinds:

1. who asks (the agent's name, or you), and the time left to answer;
2. one large line with the act and its size: "Delete 3.79 GB" or "Move 3.79 GB to quarantine"
   ("Delete 2 GB, move 1 GB" where some of it only moves). The size is what the items the act covers
   take on disk, so it is the sum of the rows that go, and what Windows Hello says except where only
   some items are deleted, whose text has counts;
3. one line under it: that a deletion cannot be undone, in red, with "Frees up to" where deleting is
   expected to free less; or that a move can be restored and frees no space until the quarantine is
   deleted. Where some items stay where they are, or the draft left some out, one more line says how
   many;
4. the list, one row for each kind: items of the same built-in rule are one row, never two rules in
   one row, and an item of no known rule is never grouped. A closed row has an icon, a name, one
   sentence on why it can go and what is lost or done again, the size and a chevron; a row of several
   items says how many before the sentence, and its size is their sum. A row the engine leaves in
   place says so and shows its size muted. Under the list:
   - in a move where an item may go early, the line that says that deleting before 7 days needs
     every row opened and read to the end;
   - "Details", closed: what leaves, the space, what may happen, how to undo it, that the answer
     covers the whole plan, the 7 days and what an early deletion needs, what Windows Hello will
     show, the plan's hash and what the draft left out;
5. always in the window: the sign that says how many rows have not been seen, any error, where
   Windows Hello is not set up the line that says that the click itself approves, then Reject and
   Approve.

A click, Enter or Space opens a row: its folders with their whole paths, wrapped, each with its
size; why it is there; what removing it costs, with what it frees where that is not its size and its
rule's title and class. Rows are closed at first, in a deletion too. An item of no known rule stands
open for good, with its whole path and the line that says it is not touched. Two or more old
temporary items stand with their names open in a deletion, because only the names say what goes.
A name or a sentence is never cut: it wraps. No text of the closed screen is under 14 points from
480x300 up, except paths and names, what opens, and the frame's strip.

Also:

- The answer covers the whole plan: no check box suggests a partial approval.
- Section 9, item 5 allows an early purge only once the person has seen the evidence, and says what
  counts as seen. When anything is deleted right away (`purge_now`, whatever act results), Approve is
  enabled only when every row was wholly on screen, two or more old temporary items with all their
  names, and an item of no known rule whole: the items are then recorded as explained, by the value
  taken at the click. When only moving, Approve is always enabled, and the items are recorded as
  explained only if all of every row, every folder, reason and cost, was wholly on screen at the
  click; otherwise they all wait the 7 days. "Details" never counts. Where an item could have gone
  early, the approval says so before the answer (the line above "Details") and the result and the
  quarantine after it. It is all or none because the engine has one flag for the whole plan.
- A deletion from the quarantine asks first, names each item, and covers exactly the listed items:
  only their ids are passed to the engine.
- An approval counts only for the plan it was shown for, and only while that request is open.
- Windows Hello's text names the act: move, delete for good, or restore.
- Where Windows Hello is not set up, the screen says that the click itself approves.
- A waiting request is announced on every screen and in the taskbar, and while a request or a
  confirmation is open only the person changes the screen: what the agent does meanwhile is told in
  a notice, not by switching the view. A request that expires, is withdrawn, is refused or fails
  leaves a message that stays until it is dismissed.

The result screen shows the free space before and after and the bytes held in quarantine (section
5.2); then, first, what needs attention, each item a row with its whole reason and its path always
in sight (what stayed, what was not deleted, what was deleted in part); then the buttons; then what
was moved and what was deleted, under headings with their counts, in rows like the approval's (one
for each rule and outcome, an item with a reason of its own in a row of its own), each item in one
group and its path one click away. After a deletion what was freed stays in sight; the rest of the
table of figures, and why moved items wait the 7 days, stand under "Details". Below 480x300 the
buttons come before the table where nothing needs attention.
The plan screen says how much can be cleaned up (what deleting what it can act on is expected to
free) and that nothing was changed yet, then the two acts apart, each with one line, and the drafted
items in the same rows as the approval. How many items it holds, and what was left out and why,
stand under "Details".

### 11.4 Slices

| Slice | What the owner can do or see after it | Proven by |
|---|---|---|
| 9. **See every screen without opening the app** | automatic screenshots of the present interface in its states, both languages and themes; under them, the app's code split by screen with the look and behaviour unchanged | images made before and after the split are identical pixel by pixel, clock masked; a planted one-pixel change is caught; the released executable gains no demonstration code and no dependency |
| 10. **An answer means exactly what I saw** | the guarantees of 11.3 in the present look: the answer bound to its request, the time left, Windows Hello's text naming the act, evidence recorded as seen only when it was, lasting messages, a view that stays while a request is open, a deletion from the quarantine that asks first | tests with a replaceable Windows Hello: an answer to one request never approves another, also after a time-out and after a disconnection; Approve disabled until the list was seen when deleting; an unseen list is not recorded as explained; only listed ids are deleted; an expired, refused or failed request leaves its message. The binding and the seen evidence are guards in `ci/guard-check.sh` |
| 11. **Decide with confidence** | the new look (colours, fonts, components, motion, navigation, both themes, high contrast, reduced motion) with the plan, approval and result screens; the other screens keep their content inside the new frame | the order of 11.3 at 1120x720; both answers and the unseen sign inside 640x400 with a list longer than the window; Pause, Disconnect and the last call on every screen; with no request, scan or Hello prompt open, zero frames are drawn after the motion ends; with reduced motion, no motion frame; the budget check; with the software renderer, no motion frame |
| 12. **Where is my space, and what grew?** | the disk screen, the first run, the scan as it advances, and growth | the segments add up to the scan's total less the quarantine; the ring works by keyboard and has names for a screen reader; the budget tool measures the app's CPU during a scan for this version and for 1.0.0 in the same run, and this version uses no more; at most 4 frames per second while scanning |
| 13. **Undo, or understand an item** | the quarantine and explain screens in the new look | a restore refused because the folder exists again says so with both paths; each item says whether it may be deleted now or in how many days; restore gives the item back, seen in the app |
| 14. **What else is on this PC, and what is the agent doing?** | the system items, programs, and agent and activity screens in the new look | commands stay selectable text and are never run; a paused, a refused and an absent agent are each stated in words |
| 15. **Ready to show** | the full set of images in English and Portuguese, light and dark, with demonstration data, in the README and ready for a portfolio, the README rewritten | every screen checked at 100%, 150% and 200%, at 640x400, by keyboard and in high contrast; the owner's look on a real Windows PC with Windows Hello and Narrator; the budget compared with version 1.0.0; CPU during a transition measured on a real PC with a graphics card |
| 16. **Settings and tips** (owner, 2026-12-28) | a gear that opens Settings (language, theme, animate the tips); animated tips on the navigation; one grid for the eight screens, the decisions and the navigation; one size for the titles that own a screen | for Settings: the choices apply on the next frame and are read back after a restart; a broken or unwritable settings file is no error; the gear is absent while the person decides; every way back keeps the screen left; all of it by keyboard down to 320x200, with nothing drawn at rest. For the tips: each stands above its item inside the window with nothing cut, at the three sizes in both languages; none on a decision (a guard); a drawing plays once and then nothing is drawn. For the grid: thirteen screens and states at six window sizes in both languages, each with a short and a long page, start and end within 1 point of the edges above; every screen title is painted in the one size |
| 17. **An assistant at hand** (owner, 2026-12-28) | the assistant panel, Help, balloons and ready help, with its section in Settings | each said in words and reached by keyboard, with no agent connected too |
| 18. **A connected agent can listen and reply** (owner, 2026-12-28) | nothing new on screen: proof on Windows that a connected Claude Code and Codex can do both | a run on Windows with each of the two |
| 19. **The conversation** (owner, 2026-12-28) | talking with the agent, only for what passed slice 18. **Done** | its change to the MCP contract went back to the owner first (approved 2026-12-29) |

**What slice 9 also does.** `ui.rs` and `core.rs` are split by subject; `wdc-app` gets a library
target with a thin `main.rs`, so that tests and the screenshot tool can reach the app; the messages
are split into one file per screen under `crates/wdc-core/src/i18n/`, with the command line's and
engine's messages in their own files, still impossible to add in one language only and still all
covered by the catalogue's tests; the sentences of `AGENTS.md` and `README.md` that name `i18n.rs`
follow. The screenshot tool lives in its own workspace, because as a development dependency it would
turn on more renderer features in the executable that is packaged; it has one state file per screen,
runs on Linux locally and on the Windows runner by hand (`workflow_dispatch`), and every later slice
runs it.

**What slice 10 decided.**

- **The answer bar is fixed** against the bottom of the screen, so the time, the unseen sign and both
  answers are always in the window, however long the list.
- **Only the request is on screen** while it is open. A second list in the same scroll (the last
  result, a draft) could be taken for the request.
- **A row counts as seen only in a focused window** that is not minimised: a request that opens
  behind another window has not been seen.
- **Seen is all or nothing** for a plan: the answer covers the whole plan, and the engine records
  one value for it.
- **A click counts 500 ms after its request or confirmation was first drawn,** so the second click
  of a double click never lands on something that has just appeared. Reject and Cancel are not
  delayed.
- **A Restore whose click is the proof counts only on a list that stood still** for 500 ms: what
  it shows did not change, and it did not move or scroll by more than 1 point.
- **A deletion from the quarantine needs its whole list seen:** "Delete for good" counts only once
  every item of the confirmation has been on screen, as for a request.
- **Windows Hello is looked for again at the click on Approve** where the card says that the click
  approves. If it is set up by then, it is asked and only its answer counts.
- **Nothing is cut without a sign:** the lists of a request and of a confirmation, the texts above
  their answers and the notice panel show a solid scroll bar whenever something does not fit.
- **A deletion that failed half-way says so:** part of the item may be gone, so the result never
  says that nothing was deleted.
- **The waiting request keeps its own countdown** and asks for one frame per second, so the
  interface needs no timer and draws nothing else while it waits.
- **Leaving the Quarantine screen cancels a confirmation:** what is deleted is what the person is
  looking at.
- **A rejection by the person also leaves a message.** "Refused" in section 11.3 covers both the
  person's refusal and the app's.
- **The view does not change while the person decides,** though content under a notice may.
- **An id the quarantine holds more than once is neither deleted nor restored:** the engine acts by
  id, and such an id names no one item.

**What slice 11 decided.**

- **One kit draws the window** (`ui/kit/`): one palette of roles with a dark, a light and a high
  contrast maker (from Windows' own colours), named text styles, fonts and icons shipped with the
  app, and egui's fonts as fallback because a path may hold any alphabet. Screens write no colour or
  font size of their own, so contrast and glyph coverage are tested in one place.
- **Motion needs Windows to allow it and a graphics card** (11.2), read on every frame. Without it
  the first frame is the final one, so a change of the setting takes effect at once.
- **The request has the window to itself:** only the agent strip, the notices and the request are
  drawn. Nothing else can be read as part of what is being approved.
- **The card is a snapshot** taken when the request opens: what was left out (only when the app's
  draft had the same hash) and the ring's data. A draft or a scan that finishes meanwhile changes
  nothing the person is reading.
- **The title and buttons follow what the engine will do,** not the flag asked for: move, delete for
  good, or delete some and move the rest. Where nothing may be deleted now, the title says move and
  a line says so. When deleting right away was asked, Approve waits, whatever the act, for what
  "What counts as seen" below names.
- **A row says what its items are in words of their rule** (`ui/shared.rs`, `item_words`): a name
  and one sentence on why they can go and what is lost or done again, for every built-in rule, in
  both languages. An item of no known rule is "Unknown item" and says it is not touched. The rows are
  made by one function (`core/group.rs`), used by the list and by what counts as seen. A row of
  several items has a plural name where the singular would be wrong, and says "folders", "files" or
  "items" with their number; a single item keeps the end of its path in its name where only that
  tells it apart.
- **A row is one button, painted, where it opens:** its text is not selectable and has no tooltip,
  and a screen reader hears its name, sentence and size and whether it is open. Only rows on screen,
  or the one with the focus, take the Tab focus. Which rows are open belongs to that request, plan or
  result; a new one starts closed. An item of no known rule is not a button: it stands open.
- **What counts as seen** is up to four parts of each row (`rows_of`): its head (icon, name,
  sentence, count and size); its folders; why it is there; what removing it costs. An item of no
  known rule has the first two. In a request that deletes right away the sign counts, and Approve
  waits for, the head of each row, the folders too of two or more old temporary items, and every part
  of an item of no known rule. In a move the sign counts the heads. The items of a move are explained
  only when every part of every row was wholly on screen: a closed row shows its head alone. What was
  seen stays seen after its row is closed; a row not yet seen starts again when its size or the
  language changes. The sign counts rows, and calls them items only where each row is one item.
- **Sizes are written in GB, MB and KB in steps of 1024,** as Windows Explorer writes them.
- **The ring's inner arc is what the quarantine holds,** also after a restore or a deletion. A
  request draws the ring as asked; a result draws it as done, the slice travelling for the time of
  its act, and after a deletion the centre counts from what was free before to what is free after,
  where both were measured and more is free.
- **The kit's API,** which screens call: `disk::ring` with a `Ring` and its `Scene` (`parts` for
  figures that change), `motion::progress`, `motion::count`, `motion::enter` and `motion::leave`;
  `allowed` is the platform's motion setting, and false shows the end at once.
- **The list has one scroll area and the bar is fixed:** the unseen sign, any error, what concerns
  Windows Hello, then Reject left and Approve right, equal in size and in the same place. The texts
  scroll above 45% of the height. Where the header would leave the list too little room, it scrolls
  with the list.
- **During the half second Approve keeps its place, size, colour, text and focus;** a small still
  clock stands in place of the button's icon. Assistive technology is told it is disabled, and the
  app refuses the click. Nothing flashes under a pointer.
- **The keyboard's zoom is limited** so that the window always holds at least 320x200 points: below
  that the answers would not fit.
- **What "Details" says about undoing says that the folder may have come back:** Restore puts an
  item back unless the program created that folder again.
- **An unknown rule is said to be unknown,** never harmless; with several rules "Details" says to
  open a row to see its cost.
- **The ring shows only data the app has:** the top folders of the last scan when it holds every
  item, less the quarantine, or else the plan alone. A scanned folder is known by the name it was
  asked by and by its real one. The engine counts a large file once across the folders of a scan,
  in the order asked, so a folder inside another is merged into it only where the outer one was
  scanned first, the inner one's real path lies in the outer's and it was not left out of it. In
  any other nesting no scan is part of the ring: the totals would be too small. Deleting is red
  and hatched, so colour is never the only sign.
- **The class shown is the one of the item's built-in rule,** never the one a plan's file says, and
  so is what "Details" says may happen; an item of an unknown rule shows no class, and what stands
  open names the rule's id.
- **A result of a deletion says "Deleted"** for what was deleted, and what else was moved has a row
  of its own. An item deleted only in part is counted in neither: it has a row of its own,
  "Deleted in part", and where none was deleted completely no row gives the moved items a size.
- **A request not yet answered reads "waiting for you"** on the strip and on the Agent screen; the
  log keeps it as running.
- **The licences of the built-in fonts are installed** with the program and are in the zip.
- **A request that ends while Windows Hello asks also says,** in its lasting message, that a
  Windows Hello window still open can be closed and that its answer is not used: the app cannot
  close it. While Windows Hello asks, Reject is off on the screen: the request ends when its time
  runs out, or when the person disconnects the agent, which withdraws it. Neither pausing the
  agent nor a new draft ends an open request.
- **While an approved act runs, the Plan screen says so:** moving or deleting, how many items and
  how much, that it goes on until it ends and for how long it has been running. It offers no act,
  "Draft another plan" is disabled, and no earlier result is shown. Where the page has room, the
  ring of the approved request stays at the left as it asked, from the request's own snapshot,
  and still.
- **The second click of a double click made on another screen answers nothing:** a press within
  the system's double-click time (Windows' setting, read at the start; 500 ms elsewhere) and click
  distance of the click that opened or left a request or a confirmation does not approve, confirm,
  reject, cancel, put off, pause or disconnect, and neither does a press that follows such an ignored one as closely. A press after
  that time, or elsewhere, counts. The keyboard is not affected.
- **In the quarantine's confirmation the title and its red line stand above the list** where that
  leaves the list its least height, else in it, and always in it below 480x300, after the notices.
  It is the page's one heading at every size; the generic title is never drawn over it.
- **A row under an open menu or a tooltip does not count as seen.**
- **The quarantine screen got only what its safety needed** (its own messages, a list that
  scrolls); its redesign was left to slice 13.

Known limits:

- A focused window covered by an always-on-top one counts as on screen: Windows does not tell.
- An item moved whose deletion then failed stays in the quarantine marked as explained, so it may be
  deleted before 7 days: the person approved deleting it for good.
- A group can be deleted without its paths having been opened.
- An agent whose process dies without being disconnected is noticed only when its request ends.
- A click made at the moment a request opens can land on Reject, which has no delay by decision of
  slice 10. Nothing is changed on disk, and a message stays.
- When a scanned folder's real path cannot be found, only the name it was asked by is known, and a
  plan that names it otherwise gets the ring of the plan alone.
- While a tooltip lies over the list, no row counts as seen: with the pointer resting on a button of
  the strip in a very small window, the confirmation of a deletion from the quarantine stays off
  until the pointer moves and the list is paged again. There its title scrolls with its list, which
  starts right under the strip (a request's list starts below its title, out of those tooltips'
  reach). It fails on the safe side.

**What a small window shows** (below 900x600; a larger one did not change).

- **The strip of a request has icons alone,** with their names in tooltips, also from 640x400. The
  agent has its name on one line; a second line says only what is not this request: paused, an
  error of the link, or another last call. The name's accessible name says the last call whole.
- **Nothing but those buttons has a tooltip** on the request: what a tooltip covers does not count
  as seen.
- **The header** is the same: the act and size, then whether it can be undone and how many stay.
  Below 480x300 it is the title and one line of few words with the time left; the whole lines are
  first in the list, as are any error the sign's place cuts and who asks, where the strip does not
  already name the client. Where the line of who asks is cut, its sentence is whole under "Details".
- **In the smallest window a note does not replace the sign** (slice 15): while something is unseen,
  one note stands in one line under the sign.
- **A notice above a request** is, from 480x300, one line cut with an ellipsis, with how many more
  there are and its "Dismiss" whole; every text of it is whole at the end of the list, after
  "Details", so that nothing old stands between the title's lines and the rows. The
  confirmation of a deletion from the quarantine does the same, after its last item. Below 480x300
  the notices are at the start of the list.
- **The sign is one line** with the count and what follows from it; its accessible name is the whole
  sentence of a large window. It never says "to the end": a jump there skips rows. Where some row
  is not acted on, what follows the count is said shorter where the whole would not fit and the
  shorter would, and below 480x300 the count is "of the plan". A shorter one still reads by itself
  (a wait or an order, never a bare number or verb); where neither fits on one line, the sign takes
  two. Below 480x300 and without Windows Hello it is not shortened and may take two lines.
- **The answers have one line of text.** Where the whole text does not fit, both say the act
  alone, and the whole text is the accessible name.
- **No line is half drawn** at an edge of the list, nor a button of a notice in it, no line fades,
  no rule is left with nothing under it, and only what is drawn can count as seen.
- **Below 480x300** "Draft another plan" comes after the drafted plan's two acts. The result leaves
  out the figures that the title and the sentence say already, and "Held in quarantine" where it is
  0 and nothing was moved; its buttons stand as 11.3 says.

Known limits of it:

- Below 480x300 the type is smaller than 14 points.
- A row's sentence and what it opens stay whole, however long.
- Where an edge would cut a line, the list leaves that room blank, so a low list shows somewhat
  less than its height.
- At 320x200 the title and the red line of the quarantine's confirmation are whole, not shortened,
  and scroll with its list; only its sign and its deleting answer have short forms.

**What slice 13 decided.**

- **The held quarantine** has a title with the total, one sentence, and one delete button where
  something may be deleted now.
- **Two sections, by `deletable` alone:** what may be deleted now, then what still waits.
- **One row per kind, in a list of any length,** all closed at first; what the person opened stays
  open. The row of one item has its Restore. A row of several has none and opens to a line for each
  item, with its own.
- **A click in the Restore column of a row that has one never opens the row,** also while the
  button is off.
- **Where the click on Restore is the proof, a button that came or moved waits again,** whatever
  moved it (guard `restore-still`), and while the rows come in no Restore counts. Where Windows
  Hello is set up, it asks instead.
- **The confirmation has one row per kind, always open,** with every whole path and size on disk.
  Where less is expected to be freed, the red line says up to how much.
- **What counts as seen there:** for a row of one, its name with its size, and its path; for a row
  of several, its head, and each item's line with path and size.
- **A restore refused because the folder exists again** keeps both paths and what to do in sight.
- **Explain says the verdict, one sentence where there is one, and one row** with the item and its
  whole path, then amber notes (a partial reading, less freed). Steps stand open where the item is
  the person's to remove, or why to keep it where the rule gives that; "Details" starts closed.
- **Empty pages are centred and scroll where they do not fit.** They and the held list start at
  their top when the screen is opened again.
- **The keys scroll the held list and its empty page as every page,** not under an open menu. Up
  and Down never take the focus off a row or a button there.
- **`ui/item.rs` holds the head of a row** for the held list, the confirmation and Explain, with
  the measures of `ui/list.rs`, pinned by a test. `ui/list.rs` shares its icons, names, path ends
  and toggle; `Scroll::area` in `ui/decide.rs` gives a screen's own scroll area the keys.
- **Motion:** the rows come in when the screen is opened; the ring travels only after a change made
  here.

**Slice 15 also** made the drafted plan's act once for each draft, as a request's is made once with
its card.

**Order:** 9, 10, 11, then 12, 13 and 14 at the same time in separate branches, then 15. A slice
starts after the one it needs is merged. Each slice is one pull request, in draft until the owner
says he will merge. What a slice decided ("What slice N decided", as above) is handed to the
coordinating session in the pull request's text, and that session writes it here one by one.

**What slices 12 to 14 write.** Paths are under `crates/wdc-app/src/` for `ui/` and `core/`,
`crates/wdc-core/src/` for `i18n/` and `tools/wdc-shots/src/` for `states/`.

| Slice | `ui/` | `core/` | `i18n/` | `states/` | Tests and other |
|---|---|---|---|---|---|
| 12 | `space.rs`, `growth.rs` | `space.rs`, `growth.rs` | `space.rs`, `growth.rs` | `space.rs`, `growth.rs` | `ui/space_tests.rs`, `ui/growth_tests.rs`, `tools/wdc-bench/`, `.github/workflows/windows.yml` |
| 13 | `quarantine.rs`, `explain.rs` | `quarantine.rs`, `explain.rs` | `quarantine.rs`, `explain.rs` | `quarantine.rs`, `explain.rs` | `ui/quarantine_tests.rs`, `ui/explain_tests.rs`, `quarantine_tests.rs` (under `crates/wdc-app/src/`) |
| 14 | `system.rs`, `programs.rs`, `agent.rs` | `system.rs`, `programs.rs`, `agent.rs` | `system.rs`, `programs.rs`, `agent.rs` | `system.rs`, `programs.rs`, `agent.rs` | `ui/system_tests.rs` (new), `ui/programs_tests.rs`, the tests inside `ui/agent.rs` |

None of the three writes `ui/mod.rs`, `ui/frame.rs`, `ui/notice.rs`, `ui/shared.rs`,
`ui/decide.rs`, `ui/approval.rs`, `ui/plan.rs`, `ui/result.rs`, `ui/kit/`, `core/mod.rs`,
`platform.rs`, `testing.rs`, `tools/wdc-shots/src/{demo,render,main}.rs`, `states/mod.rs` or
`ci/guard-check.sh`; a file in no row is shared too. A screen declares its own test module in its own
file. A new guard row, a missing kit part or a shared line is reported to the coordinating session,
which lands them one by one. A test that pins one screen of these slices is in that screen's test
file; the tests of every screen stay shared.

What the shared files give a screen, without editing them:

- **Its own title:** `impl Screen { pub(in crate::ui) const OWNS_TITLE: bool = true; }` in the
  screen's file; `ui/mod.rs` then draws neither the page's title nor the space under it. A page has
  exactly one heading, drawn with `kit::text::title` (`title_height` measures it; both take
  `TitleOptions`, where `plain` keeps the backticks of a name).
- **A confirmation's heading:** its own title is the page's heading at every size, and the generic
  title is never drawn over it: `ui/mod.rs` leaves it to the screen that owns its title
  (`OWNS_TITLE`), and `ui/quarantine.rs` gives its confirmation's title that role.
- **A column without a ring:** `kit::widgets::centred`.
- **Buttons:** `Kind::Outlined` asks before deleting (a filled `Danger` deletes); `Kind::Secondary`
  stands beside a primary one.
- **Drawings:** `kit::widgets::trend` and `share_bar`; the icons `Refresh`, `Lock`, `Memory`, `Bug`.
- **A shortened text:** `kit::text::shortened(ui, short, whole)` where one widget there says the
  whole. `title` with `spoken` declares its own.
- **Two rows on purpose:** `ui/list.rs` is part of a decision (it never cuts and reports what was
  seen); `ui/rows.rs` (slice 14) is a report's row of fixed height. Slice 14 uses the kit's
  chevrons, `share_bar`, `title` and the list's tile size.

What keeps each slice inside its files, and what it needs from outside:

- **12.** The ring (`ui/kit/disk.rs`) is one image with one name; `disk::choose` adds each part as
  a button reached by keyboard, pointer and assistive technology, and the held arc's name. The
  screen passes the quarantine's bytes in `held`, at the ring's scale. `disk::choose` cuts the
  words under the figure where they do not fit the core: "em quarentena" is cut at a side below 222
  points, so the caller uses a shorter word or a larger ring. The
  share of the scan that each folder holds, with the quarantine taken out, is computed in
  `core/space.rs`: the one in `core/snapshot.rs` is for a plan. `ui/notice.rs` calls
  `scan_figures` of `ui/space.rs`. The scan button's messages are in `i18n/frame.rs`: new wording
  takes new keys in `i18n/space.rs`. `space::Loaded` and `ScanProgress` are built field by field in
  shared files, so the slice adds state in `space::State` only.
- **13** (done). The slice changed shared files: `ui/mod.rs` now leaves the confirmation's title to
  the quarantine's screen, `ui/decide.rs` lost the unused `keep_button_whole` and gained
  `Scroll::area`, and `ui/list.rs` shares what `ui/item.rs` uses. The ring is the kit's with `lit`:
  `held` is what stays, `slices` what a purge or restore takes.
- **14.** `ui/frame.rs` calls `describe`, `status_of` and `agent_asks` of `ui/agent.rs`. The strip already says
  in words that the agent is paused, refused or absent.

**What slice 16 decided.**

- **Settings are one file,** `settings.json` in the app's data folder: a version, the language, the
  theme and whether the tips are animated. `null` follows Windows. It is written only when the person
  changes something, whole, to a temporary file renamed over it, and a change alters only its own
  field. A missing, broken or unknown file gives the defaults, field by field where it can, and is
  never an error. A write that fails keeps the choice while the app is open, and the screen says so.
  `--lang` wins over the file for that run and is not saved. A file of a later version gives the
  defaults and stays as it is until something is changed: the first change made by this version
  rewrites it as version 1.
- **Settings is a screen, not a destination:** no agent tool switches to it, the navigation shows no
  destination selected, and Back, the gear and Esc return to the screen it was opened from. A request
  takes the screen at once, and "Decide later" returns to Settings.
- **The gear is not drawn while the person decides,** on a request or on a quarantine confirmation.
  The language and theme buttons left the strip.
- **Any section of Settings is made this way:** its title (19 to 20 points, heavy, with its own icon
  at the left), about 10 points under it one rounded block of the card's colours with a thin border
  and a 16 point margin, options of 14 to 15 points in it, thin lines between options and nowhere
  else; the next section 36 to 40 points below. Smaller windows scale these down. The outer edges of
  the titles and blocks are the navigation dock's. An option is one line, its label at the left and
  its control at the right; the control goes under the label where the two do not fit, and a reason
  is a muted line under the option.
- **A tip of the navigation stands right above its own item,** its tail on the item, with a drawing
  that explains the screen and plays once, the screen's name and one sentence; in the smallest
  window, or where the height does not hold it, without the drawing. It comes after the pointer
  rests a quarter of a second, or with the focus that Tab or the arrows bring, never with a focus
  the program moves; a click, a held button, touch or an open menu show none, and Esc closes it and
  does nothing else, however long the key is held. A window without the focus has none, since behind
  another one a tip would only be in the way, and coming back opens none by itself. There is one at
  most.
- **No tip on a decision:** a request, a quarantine confirmation, an act running or its result. It
  is on the layer tooltips are on, so what lies under it does not count as seen.
- **A tip leaves when the pointer goes to it** and takes no pointer input. This gives up the
  "hoverable" requirement of WCAG 1.4.13 (content on hover or focus): the owner chose a card always
  attached to its item, which never covers a way to the next one. Esc still dismisses it, it stays
  while the pointer or the focus stays, and its sentence is the item's description for assistive
  technology whether a tip is up or not.
- **The drawings move only** where Windows allows motion, with a graphics card, and with "Animate
  the tips" on; otherwise the card shows the finished drawing. They are painted shapes in the
  palette's roles, so high contrast has only Windows' colours.
- **One grid.** Every screen, an open request too, starts and ends on the outer edges of the
  navigation's dock, on whole pixels, because screens that started at four different places read
  as four apps. No screen keeps a column width of its own. The left edge is exact; the right one is
  exact at Regular, where a list's scroll bar stands outside it in the window's margin, so that
  opening a row never shifts the column. Smaller windows' margin does not hold the bar: there a
  list, a request and a confirmation end one gutter before the edge. The strip and the notice bars
  keep their own full width.
- **The ring's plate starts on the left edge,** with its glow in the margin, and what is beside it
  starts 28 points after the plate. Where the margin is narrower than the glow, the glow's faded
  rim passes the window's edge, on every screen alike. The compact Space ring keeps its 180 points,
  for its figure to stay at 14, and whole in the window, so its plate starts under 3 points inside
  the edge.
- **The ring's column is 276 points at Regular,** one value for Space, a plan, Quarantine, a request
  and a confirmation, so that the ring does not change size from one to the next. A running act
  and a result keep the column of the plan they came from, so that the ring does not jump. Only the
  page of a plan with nothing planned yet, which has a sentence alone beside its ring, takes 456.
  The prototype the owner approved draws the ring narrow beside a wide list, and the 372 of before
  was made for a wider page.
- **The words under a ring's figure** take one line where it fits the core's chord at the height it
  is painted, with a little air, since a line stands below the centre and the diameter is wider
  than what is there; two where it does not: one text, the figure and the words centred together,
  clear of the arc. A small ring that two lines do not fit either keeps one line as wide as the
  core, so that no word is cut that fits.
- **A size is never parted from its unit:** a caption, a line of a request or the warning of a
  deletion that would wrap between the figure and the unit wraps before the figure. A label joined
  so is not selectable, so that what is copied holds no character that only joins.
- **One title size.** Every title that owns a screen is `Text::Head`, empty states, Settings and a
  plan being drafted or that failed included, so that moving between screens never changes what a
  title looks like. Only a request in a low window keeps the smaller one (slice 11). A title that
  does not fit beside its button wraps and is never cut.

**What slice 17 decided** (the panel, Help and its settings; the balloons and the request ready to
paste).

- **A tile "Help" stands at the right of the navigation,** in a plate of its own; the two plates span
  the dock's edges. It is no ninth destination. It gives up its word before the navigation gives up a
  name; where names and an icon tile still do not fit together (pt-BR at 480 wide), the tile is 24
  wide and each name keeps less at its sides. It has a dot while an agent is connected, said in its
  description too, and a tip of one line.
- **Never on a decision:** a request, a confirmation, an act running or its result, and the
  quarantine while it prepares or changes. A decision closes the panel, which does not come back by
  itself.
- **Nothing under the panel counts as seen.** A held list it lies over, or that it stands in the
  place of, loses its half second, and a press on a Restore it lies over does nothing. The second
  press of a double click whose first opened, closed, docked or moved it, or went from a balloon to
  another screen, never reaches the window: whatever is under the pointer then does nothing.
- **Where it stands:** 340 by at most 440 points (270 wide in a compact window) at the right, above
  the navigation, and the screen ends 12 points before it. Moved by its bar or its grip, it floats
  and stays whole inside. Docked, it takes 340 points from the strip to the foot. Where less than 300
  points would be left to the screen, and docked in a compact window, it stands in the screen's place,
  and the screen is not drawn.
- **A narrowed screen keeps its text sizes.** Space's ring shrinks to 180 points, with a small
  window's words under it, and a compact one goes; the rings of Plan and Quarantine go where they
  already did; Growth's bars go under 700 points; Restore is its icon under 400.
- **It closes by itself** after 1 minute (or 5, or never) without use, only while it floats and the
  pointer is away, not where it stands in the screen's place, with one wake-up asked and no polling.
  Its time starts afresh when it undocks by itself and when that setting changes. F1 opens and closes it. Settings has a
  section of its own, and the Agent screen a link to it.
- **A balloon on each of the 8 screens,** at the right just above the navigation, its tail pointing
  at the tile (no tail where the tile is hidden). Each screen ends above its row; Space shares the row
  of its two buttons where the three fit. None on Settings, on a decision or, outside the panel, in
  the smallest window; while the panel is open it is inside the panel, but not the one whose request
  is already there. It is last in the order of Tab,
  and no control of a screen moved in that order.
- **It asks nothing by itself and sends nothing.** With an agent connected it opens the panel with
  the request in a box, "Copy" and "Paste it into your agent." With none it opens the Agent screen,
  "Connect an agent to ask for this": the request, the two commands with "Copy command", "Not now"
  back to the screen it came from, and what an agent gets to see. From the navigation the same stands
  above the activity list, without the request. A refusal or a link error keeps its own words and
  comes first, then the request and "Not now", with no connecting steps. An agent that connects turns
  the request into the box where it stands, "Copy" at its right: no screen changes by itself. Another
  screen drops the request, and another folder on Explain drops it from the panel.
- **Each request starts "Use WinDevCleaner's tools only."** and asks for no more than looking,
  planning and asking for approval. Explain's holds the folder on view on a line of its own, marked as
  a name and not an instruction, its line breaks and control characters written as codes.
- **A copy of the balloon flies 0.26 s to the tile** (or to "Agent"), only with motion and with the
  tile shown; the act happens at once. It takes no input, ends at a decision, and nothing under it
  counts as seen.

**What slice 19 decided** (the conversation; everything of slice 17 above stays true).

- **Two tools, and nothing else in the contract.** `wait_for_message` (no arguments) gives only what
  the person typed in the panel; `reply` (`text`) shows text there. Neither approves, deletes or
  changes a plan, a view, a notice or a file, because an agent never approves (section 7). While the
  agent is paused no message is delivered.
- **The wait returns before the client's own limit:** 20 minutes for `claude-code` (its
  documentation cuts a silent stdio call after 30, and each return costs a model request), 240 s for
  a name that starts with `codex` (it cut at 300 s), 50 s for any other (60 is a common default).
  `wdc mcp` asks the app once a second, only for one exchange, so that a long call is not delayed.
- **One message per wait, the oldest first, never twice and never lost.** A wait that ends without
  the agent getting the message (cancelled, replaced, input gone) puts it back.
- **What the app says the agent does** comes from what it last did. Working: a call runs, or a given
  message has had no answer and no new wait for under 120 s. Listening: it asked within 5 s, or a wait
  ended at its time within 15 s, so an ordinary return changes nothing on screen. Working also for 120 s
  after another call and 30 s after a reply. Otherwise it stopped listening. A message has no answer
  once waits went on for 10 s past the first after it was given, since a client may send `reply` and
  the next wait together.
- **A reply waiting at the pause is under way** (the agent is working, shown as paused), however
  long: it is the person who holds it, so nothing says the agent stopped. Its end is no other call.
- **A connected agent that never listened** has its messages wait "until it listens": connected is
  not listening.
- **That the agent stopped is in view in the header**, in words, since the notice can scroll away;
  only the notice is announced.
- **Held messages.** A session's end holds what was not delivered: it is never given to a later
  agent by itself, even one of the same name (the name is self-reported); the person sends it to the
  present one or discards it.
- **Nothing on disk.** The conversation lives in memory and goes with the app.
- **Limits:** 4,000 characters a message or a reply (a longer reply is refused, never cut), 20
  messages under way, 20 replies since the person's last message, 100 entries and 100,000 characters
  kept.
- **The agent's words are outside text.** Plain, in one font and colour, in a bubble under "Agent
  <name>", so that no name reads as the person or the app; no link, button or image is ever made of
  them, and they appear nowhere but in the panel: no notice, toast or tooltip.
- **The field stays when the agent stops listening,** with the notice and the sentence to call it
  again, and what is written waits; it goes when the session ends. It is not there where the agent
  never listened, where the panel only says how to start a conversation.
- **A balloon keeps its box to copy.** In a conversation its request stands above the field with
  "Copy" and "Dismiss": the app puts nothing into the field and sends nothing for the person. Where
  the agent is connected and never listened, the request also asks it to keep listening.
- **The draft, cursor and selection stay** through everything, a decision that closes the panel
  included. A decision closes the panel at its first frame, so no reply is on screen while the
  person decides, and keys typed then answer nothing.
- **The panel does not close by itself** with a draft or a message not yet answered. Replies that come
  while it is closed are counted on the tile ("1" to "9+"); it never opens by itself.
- **Nothing moves while the agent waits:** no spinner, no blinking cursor, no frame.

**Not proven by this slice:** the desktop apps of the clients; the Codex extension for VS Code; hours
of waiting with a real client; the real app with a real client (the Windows test drives the real
`wdc mcp` and pipe with a test client).

**What slice 15 decided.**

- **Titles start at one height** on every screen, except a request's, which stands under who asks.
- **In the smallest window the note and the unseen sign stand together;** a note never replaces the
  sign.
- **The drafted plan's act is made once for each draft.**
- **Paths that would read the same in a line** (Growth, the agent's activity) show the longer end
  that tells them apart.
- **The assistant's panel keeps the dock's margin** from the window's edge.
- **In the lists of a plan and of a request, the focused row is brought into view in small windows
  only** (below 900x600); the other lists do it in every window. The focus stays on an answer when
  the unseen sign goes.
- **What the check covers:** the screens with and without the panel, a conversation, notices and
  requests, with 3 and 30 rows, in both languages; windows from 320x200 to 1120x720 points at 100%,
  150% and 200%; dark, light and Windows' four high-contrast schemes (not every look in every
  window); and, for the screens, Tab and Shift+Tab. It does not cover translucent colours; a
  disabled control in high contrast is faded, not drawn in GrayText.
- **Background mode is judged from Windows' own report and the work done,** not from a fixed wait.
- **The images** are in `docs/images`, under 10 MB, and `tools/wdc-shots/images.sh` draws them all
  again. Nothing ships them.
- **The README is short** and the manual is in `docs/`.
- **A paused agent that leaves ends its session:** its waiting call is not run and another agent can
  connect. `wdc mcp` leaves when its client's input ends, even with a call waiting in the app.

Left as it is, with the reason:

- **Notices push the content:** an overlay would hide rows and change what counts as seen.
- **Two row types:** see "Two rows on purpose".

**Not proven by this slice:** Windows Hello, Narrator, high contrast and 100% to 200% on a real
Windows PC; CPU during a transition on a PC with a graphics card; the real app talking with a real
agent through `wdc mcp`. The budget job compares with 1.0.0 only the app's CPU during a scan; the
other figures have fixed limits.

### 11.5 Not in the redesign

- The agent's own reason for asking is not shown: it would need a change to the MCP contract.
- The "checkbox per item" of section 4.5 does not exist in version 1.0.0 and is not built here: it
  is a separate decision of the owner.
- No new rule, no new cleaning case, no change of technology, no release: the release is the
  owner's.
