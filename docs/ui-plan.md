---
title: "psi-desktop — UI plan and Rust build"
subtitle: "Tauri v2 + Vue 3 shell over a Rust core (psi-core)"
author: KAKAROT
date: 2026-12-18
lang: en
toc: true
---

# What we are building {#goal}

A personal agent workspace in one small desktop app. You open a folder, pitch an
idea, and an ACP agent (pandulipi, Claude Code, Gemini CLI) reads, plans and asks
before it writes. Every edit shows as a diff you can revert. Several agents can
work as a team. Model calls go through Oddity, so the laptop holds only an
`odd_…` key.

References: AionUi (team view, steps, question cards, Files/Changes), VS Code
agent sessions (home hero, target picker, sessions grouped by project, Get
started), and the interactive demo in the Mostisko project.

# Layout {#layout}

```
┌ title bar: ☰  Ψ psi-desktop  [▭ kotha]                                        [▦] ┐
├──────────────┬──────────────────────────┬───────────────────┬──┬────────────────┤
│ Sidebar      │ Center                   │ Code pane         │R │ Right panel    │
│ + New session│ home: "What are we       │ tabs · Source |   │a │ Changes | Files│
│ Automations  │   building, KAKAROT?"    │ Preview · Save    │i │ ⌘ Open in ⌄  ↻ │
│ Customizations│  [This computer · kotha]│ CodeMirror 6      │l │ ± diffs, Revert│
│ Teams        │  composer                │ or DIFF view      │  │ tree, context  │
│ Sessions     │ session: timeline        │                   │± │ menu           │
│  by project  │  steps · question cards  │ (only when a file │▤ │ Browser preview│
│  +57 −9 · age│ team: member pills ♛,    │  or diff is open) │◍ │ Terminal (P6)  │
│ Done         │  grid/single/list columns│                   │›_│                │
│ Get started  │ composer                 │                   │  │                │
└──────────────┴──────────────────────────┴───────────────────┴──┴────────────────┘
```

Ctrl+N new session · Ctrl+B sidebar · Ctrl+S save · Enter send · Shift+Enter new line · `@` attach a file.

# Screens and components {#screens}

| Zone | What it does | File |
|---|---|---|
| Title bar | Sidebar toggle, open folder, mock badge, right panel toggle | `src/App.vue` |
| Sidebar | New session, Automations, Customizations, Teams, sessions grouped by project with `+added −deleted` and age, Done, Get started (5 steps, ticks itself) | `components/Sidebar.vue` |
| Home | Greeting, target picker (This computer · folder), composer, idea chips | `components/HomeView.vue` |
| Composer | `@` file mentions, agent picker, permission mode (Manual / Auto-approve edits / Read only), Oddity key status, stop button, voice placeholder | `components/Composer.vue` |
| Session | Header with Mark done; timeline | `components/SessionView.vue`, `Timeline.vue` |
| Timeline | User and agent messages (Markdown, sanitised), Thinking, "View steps · N" with status dots, permission cards, notes | `components/Timeline.vue` |
| Question card | ACP `session/request_permission`: shows the proposed diff from the tool call, the agent's options as radio buttons, Submit / Dismiss | `components/QuestionCard.vue` |
| Team | Member pills (leader ♛), + Add member, Remove, layout grid / single / list, one column per member, "Waking up the team…" | `components/TeamView.vue` |
| Code pane | Tabs, Source / Preview for `.md` and `.html` (sandboxed), Save, CodeMirror 6 with language by extension, live reload when an agent writes an unedited file | `components/CodePane.vue` |
| Diff | Working copy vs last commit, old/new line numbers | `components/DiffView.vue` |
| Tool rail | Git (opens the Git view in the centre), Changes (count badge), Files, Browser, Terminal | `components/ToolRail.vue` |
| Git view | Left column: Changes, Branches, Stash, command log. Commit graph (graph, refs, message, author, date, hash; lanes from `lib/lanes.ts`, only visible rows drawn) with search and an all/current branch filter; commit detail and diff below. One pane at a time below 860 px. Keys when no text field has focus | `components/git/*.vue`, `stores/git.ts` |
| Right panel | Changes (name + dim folder, Diff / Open / Revert, "Track changes" when not a repo), Files tree with search, context menu (Add to chat, Show in folder, Copy relative/absolute path, Rename, Delete with confirm), Open in (VS Code ✓, Terminal, File Explorer, Browser), browser preview | `components/RightPanel.vue` |
| Automations | Scheduled sessions (preview until P7) | `components/AutomationsView.vue` |
| Customizations | Name, Oddity URL and key (keychain), Test models, agents list, instruction canon check | `components/CustomizationsView.vue` |

# Rules the UI enforces {#rules}

1. **The agent never writes without a decision.** Manual: a question card for every edit. Auto-approve: "allow once" is picked for you, and the step says so. Read only: writes are refused by the Rust core, not only hidden in the UI.
2. **`.env*` and `.git` are untouchable.** `Workspace::guard` refuses them for reads, writes, rename, delete and "Show in folder". The tree shows `.env` files with a lock.
3. **Every path is resolved inside the folder.** `../` and symlinks out of the root are refused.
4. **Every change is visible.** Changes lists each file with counts; Diff and Revert work per file. Tracking is opt-in (Track changes) because you manage git yourself.
5. **Only `odd_…` keys are stored**, in the OS keychain. Provider keys are rejected.
6. **One agent process per session.** A team is one session per member.

# Architecture {#architecture}

```
Vue 3 (src/)  ──invoke()/Channel──▶  src-tauri (commands only)  ──▶  psi-core (all logic)
                                                                    ├ workspace.rs  guard, tree, read, write, rename, remove
                                                                    ├ git/mod.rs    track, changes, file_diff, revert (git2)
                                                                    ├ git/log.rs    graph pages, refs, status, commit diffs (git2)
                                                                    ├ acp.rs        spawn agent, JSON-RPC over stdio,
                                                                    │               fs/read, fs/write, request_permission
                                                                    └ store.rs      sessions + messages (SQLite)
agent acp (stdio) ──HTTPS──▶ Oddity ──▶ Claude / Gemini / GPT / DeepSeek / Mac Mini
```

`src/lib/api.ts` has one `Backend` interface with two implementations: Tauri
(`invoke`, `Channel`) and a browser mock (`src/lib/mock.ts`). `npm run dev` runs
the whole UI with sample data, so design work needs no Rust.

| Tauri command | psi-core call |
|---|---|
| `open_workspace`, `tree`, `read_file`, `save_file`, `rename_path`, `delete_path` | `Workspace` |
| `open_in` (vscode, terminal, explorer, reveal, browser) | OS process, path guarded |
| `track_changes`, `changes`, `file_diff`, `revert_file` | `git` |
| `git_log`, `git_refs`, `git_status`, `git_commit_detail`, `git_commit_diff` | `git::log` (read only, off the UI thread) |
| `list_sessions`, `create_session`, `update_session`, `session_messages`, `save_message` | `Store` |
| `set_policy`, `agent_prompt` (streams `AcpEvent`), `cancel_prompt`, `stop_agent`, `answer_permission` | `AcpClient`, `PermissionHub`, `Policy` |
| `oddity_status`, `set_oddity_key`, `oddity_models` | keyring, reqwest |

# Build phases {#phases}

| Phase | Work | State |
|---|---|---|
| P1 | Shell, layout, browser mock | **done in this starter** |
| P2 | Workspace: tree, open, save, guard, CodeMirror 6, Source/Preview | **done** |
| P3 | Changes: track, list, diff, revert | **done** |
| P4 | ACP client: prompt, steps, permission cards, policy | **done**, tested with a fake agent |
| P5 | Sessions in SQLite, teams v1 (message the chosen member), file menu, Open in | **done** |
| P6 | Terminal pane (`portable-pty` + xterm.js); file watcher (`notify`) so outside edits refresh | next |
| P7 | Automations (Tokio timer starts sessions), voice input (whisper.cpp) | |
| P8 | Leader delegation: psi exposes a small MCP server with a `delegate(member, task)` tool to the leader | |
| P9 | Model picker from `/oddity/v1/models`, image preview (asset protocol), installer and auto-update | |

Gate for every phase: `cargo test -p psi-core`, `cargo clippy` with no warnings,
`npm run build` clean, and a manual run of the new screen in `npm run tauri dev`.

# Check before first real run {#check}

- Agent commands live in `agents.json` in the app data folder (created on first start). The Claude Code adapter (`@zed-industries/claude-code-acp`) and Gemini's ACP flag (`--experimental-acp`) change over time: check each agent's docs and edit the file.
- Set `ODDITY_API_KEY` through Customizations; it is passed to agents as an environment variable.
- On Windows the app needs WebView2 (built into Windows 11) and the MSVC build tools.
