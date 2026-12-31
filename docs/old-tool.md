# What happened to the old tool

What the first WinDevCleaner did, what replaced it and what was dropped, and why. This page describes `main`, which is ahead of the 1.0.0 download.

The first WinDevCleaner was a Python menu program with two entries, "Limpeza padrão (Cleaner)" and
"Obliterate Program", plus a separate script, "Insanity mode" (`programs_parser.py`). It was
removed at the end of the rebuild and is still in the git history; the last commit that has it is
`5ff166f` (for example `git show 5ff166f:legacy/cleaner.py.txt`). The audit that led to
the rewrite is section 2 of [the rebuild plan](rebuild-plan.md).

| Old mode | What replaced it |
|---|---|
| Cleaner, **SAFE** (the standard clean) | The rules with `wdc plan` / `wdc apply`: evidence per item, quarantine, restore, free space measured. The old list was fixed paths of one machine from 2025 (Edge, pip, uv and Playwright caches, crash dumps); the rules in this version cover the editors, NVIDIA shader caches, Steam, Edge, pip, uv, Playwright and old temporary files, and crash dumps are not cleaned (a report-only system item). |
| Insanity mode (program folders ranked by size) | `wdc programs`, read-only. |
| Obliterate, the uninstall step | `wdc programs` shows each program's own uninstall command for you to run. |

**Dropped, and why:**

- **Cleaner, DEEP.** It removed whole installed programs (the VS Code install folder, Discord,
  Opera) and the `Temp` folder itself, not its contents. In a real run it removed the entire Discord
  install, reported 10.5 GB freed while about 1.4 GB was removed, and ran a forced PowerShell delete
  on the VS Code install folder after "access denied".
- **Cleaner, NUCLEAR.** It added all of `AppData\Local\Programs` (every per-user app) and the Edge
  `User Data` folder (profiles, history, saved passwords, extensions). Deleting programs and user
  data is not a cleaning operation, and programs are removed only by their own uninstaller.
- **Obliterate's folder deletion.** It joined the typed text into paths such as
  `C:\Program Files\<text>` and deleted them with no dry run and no confirmation: `.` reaches
  `C:\Program Files` and `AppData\Local` themselves, `..\Windows` reaches `C:\Windows`, and a vendor
  name deletes a folder shared by many products. Its uninstall matched by substring through a
  shell (`wmic`, already absent on current Windows). Nothing in this tool matches by substring, and
  it deletes no program folder.

In the old tool, deletion also stopped halfway at the first locked file, counted a file with two
names twice, and never checked that space was freed. The new one does not delete anything that has
not passed the checks above.
