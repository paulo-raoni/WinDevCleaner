# Connect an AI agent

How to add `wdc mcp` to your agent, its tools, and what you see and decide while it works. This page describes `main`, which is ahead of the 1.0.0 download.

Add `wdc mcp` as an MCP server (stdio) in your agent. For Claude Code:

```
claude mcp add windevcleaner -- wdc mcp
```

With the zip, write the full path of `wdc.exe` instead of `wdc`. The app's Agent screen shows the
commands for Claude Code and Codex, each with a "Copy command" button. Through WinDevCleaner, the
agent and its company see names, paths and sizes of files and folders, and your programs; not what is
inside the files.

## Tools

Codex and other MCP clients take the same command, whether they speak the MCP revision 2026-07-28 or
an older one. Tools: `scan`, `tree` (drill into a folder of the latest scan), `diff` (what grew),
`system_items`, `programs`, `explain`, `plan`, `quarantine`, `request_apply`, `wait_for_message` and
`reply`. The `scan` tool takes an optional `jobs` (1 to 4, default 1), the same as `wdc scan --jobs`,
for when the person is waiting for the result.

Through these tools an agent cannot apply, restore or purge (an agent with a shell of its own is
outside this). `request_apply` shows the plan on an approval card in
the app, one row for each kind of item with its evidence one click away. The agent can ask to delete
right away instead of keeping the items 7 days; the card says so, and only you approve. The agent
gets back approved, rejected or timed out; with the app closed it answers `needs-human` and nothing
changes. To keep agents from even trying the command line,
[Agent permissions](agent-permissions.md) has a Claude Code snippet that
denies `wdc apply`, `restore` and `purge` (a convenience only: such rules match command text).

## While the app is open

With `wait_for_message` and `reply` you can talk to your agent in the app: ask it to listen, and
write in the assistant's panel (F1). What you write there approves nothing. The app's view
follows the agent, except while you are deciding: it shows the scan, the folder, the comparison, the
system items, the programs or the plan the agent is reading. With the app open,
every call runs in the app while you watch, with "Agent connected: <name>", the latest call and
"Pause" / "Disconnect" buttons at the top of every screen, and every call listed live on the Agent
screen. The app stays open when the agent leaves.

## With the app closed

With the app closed, `wdc mcp` runs headless (`wdc mcp --show` opens the app first). Every tool result
says which it is, in a top-level `app` key: `connected`, `headless` or `blocked` (with `app_reason`),
and the server's instructions say whether the person is watching. A headless server looks for the app
before each call, so an app opened after the agent started receives the next call (the scan held in
the headless server is not carried over: call `scan` again before `tree`).

## One agent at a time

One agent at a time can attach to the app: while another is attached, or after you pressed
"Disconnect", new agents are `blocked` with the reason (close the other agent, or allow agents again in
the app). An agent that was blocked or disconnected never falls back to headless.
