# What it cleans, and what it never touches

The rules that clean, what is only reported, and the places no rule can reach. This page describes `main`, which is ahead of the 1.0.0 download.

**Cleaned by `apply` (17 rules).** Nothing else is cleaned. Where a rule names a program (the
editors, Steam, Edge, pip, uv), the item is moved only while that program's process is not running.

- Obsolete extensions that VS Code, VS Code Insiders and Cursor listed for removal and no longer
  reference (3 rules).
- The folders of interrupted extension installs (GUID-named, older than a day) of the same three
  editors (3 rules).
- The caches of the same three editors: `Cache`, `CachedData`, `CachedExtensionVSIXs`,
  `Code Cache`, `GPUCache` (3 rules).
- The C/C++ extension's IntelliSense cache (`ipch`).
- NVIDIA shader caches (`DXCache`, `GLCache`, `ComputeCache`). While a game or GPU app holds a file
  in one, that folder is left in place: close the program and run again.
- Steam's web cache (`htmlcache`).
- Microsoft Edge's page, script and GPU caches (`Cache`, `Code Cache`, `GPUCache`) in each profile.
  The rest of a profile (history, passwords, cookies) is never touched.
- pip's download and wheel cache, including the one of a Microsoft Store Python.
- uv's package cache.
- The browsers Playwright downloaded (one item per build, plus Playwright's own bookkeeping, which
  it re-creates; `npx playwright install` downloads the browsers again).
- Temporary files and folders directly under `%TEMP%` in which nothing changed for more than 7
  days (for a folder, its own date and that of everything inside it). A file in use keeps its item
  in place.

The old tool's crash dumps (`CrashDumps`, Camtasia's `CrashDumps`) are not carried over: they are
diagnostic data, not caches that regenerate, so they stay unknown or report-only.

**NVIDIA app update artifacts** (`ota-artifacts`, under `ProgramData`) are never deleted by the
tool, because that needs administrator rights. `wdc explain` on one gives the exact manual steps
(close the NVIDIA app, a PowerShell command to run as administrator for that folder, then explain
again), or says not to delete it when it is newer than the installed driver or the versions cannot
be compared. `explain --json` and the MCP `explain` tool carry the steps as `manual_steps`.

**Report-only** (explained, never in a plan): installed VS Code, Insiders and Cursor extensions
(manage them in the editor), the editors' workspace storage, Claude desktop data and the Cowork VM
bundle, the system items above, and program leftovers. Rules you add in
`%LOCALAPPDATA%\WinDevCleaner\rules` can explain more, but are always report-only.

**Never touched** (rules for Windows itself): the component store (WinSxS), `Windows.old`, the
installer package cache and `%WINDIR%`.

**Forbidden places, whatever a rule says**, checked on the real final path of an open handle:

- `%WINDIR%` and everything under it, `Program Files` and `Program Files (x86)` (programs are
  removed only by their own uninstaller), and the volume root;
- `%USERPROFILE%` itself and its personal folders (Documents, Desktop, Pictures, Videos, Music,
  Downloads) and OneDrive;
- credentials and keys: `Microsoft\Protect`, `Microsoft\Credentials`, `Microsoft\Vault`, `.ssh`,
  `.gnupg`;
- virtual disks (`*.vhd`, `*.vhdx`), Outlook data (`*.pst`, `*.ost`) and messenger data folders;
- browser profile data other than named cache subfolders;
- any folder with a `.git` directly inside it;
- the quarantine itself.

Items are taken only from inside `%LOCALAPPDATA%`, `%APPDATA%`, `%TEMP%`, `%USERPROFILE%\.vscode`
(also `.vscode-insiders` and `.cursor`), `%USERPROFILE%\.cache`, `%USERPROFILE%\.nuget\packages` and
`%USERPROFILE%\.gradle\caches`. An allowed root is never an item itself, only things inside it.
`ProgramData` is read but not changed.
