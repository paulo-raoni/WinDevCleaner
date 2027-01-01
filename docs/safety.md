# Safety model

What the tool checks before it touches anything, and where its protection ends. This page describes `main`, which is ahead of the 1.0.0 download.

## Checks before a change

- A plan is a list of choices, not an authorisation. `apply` trusts nothing in it.
- For each item, `apply` opens it once without following links, checks on that open handle its real
  path (short names, `..` and trailing dots resolved by Windows) against the allowed and forbidden
  places, and its file ID against the plan. It runs the rules and their conditions again (the editor
  is closed, the extension is still listed as obsolete) and only then renames the item into
  quarantine through the same handle. Anything that changed is skipped and reported.
- Everything goes to quarantine first. `restore` puts an item back while it is held, if its place is
  free. `purge` deletes after 7 days; earlier only if you approve it: caches (old temporary files
  count as one) and install leftovers, and, for items only moved in the app, only if every row was
  opened and read when they were moved.
- A file in use or access denied is reported and skipped. No program is closed to force it, and
  the tool runs no command (`explain` shows one for you to run, for NVIDIA update artifacts).
- Free space is measured before and after, and the tool reports expected against actual.
- Hard-linked files are counted once, and a name outside the item means deleting it frees nothing.
- Through WinDevCleaner's MCP tools an agent cannot apply, restore or purge. An agent with a shell
  of its own is outside this; the command line then asks for proof that a person is present.

## Where the protection ends

- The tool deletes its own scan snapshots beyond the last 10.
- `wdc purge` asks once, for the total held, and does not list the items first.
- Where Windows Hello is not set up, the yes is a click in the app or a code typed from a dialog, so
  whoever controls the screen can give it.
- Scanning, explaining and planning move and delete nothing of yours. They do write the tool's own
  snapshots, logs and plans in its data folder.

The data folder is described in [Development](development.md#data-folder).
