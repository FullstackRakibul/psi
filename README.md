<p align="center"><img src="brand/psi-pencil-logo.png" height="160" alt="psi pencil" style="image-rendering:pixelated"></p>

# psi pencil

A small, free desktop workspace for coding agents, for Windows, macOS and Linux.
Attach several project folders from anywhere on disk (say a .NET backend on `D:`
and a Vue frontend on `E:`), pick any [ACP](https://agentclientprotocol.com) coding
agent, and review every change like a pull request. Agents install in one click
from the official ACP Registry. All model traffic can go through **one Oddity key**
(`odd_…`); provider keys never touch the laptop.

| Light | Dark |
|---|---|
| ![Pencil, light](docs/screenshots/pencil-light-1440.png) | ![Pencil, dark](docs/screenshots/pencil-dark-1440.png) |

Every view in Light and Dark at 1440, 1024 and 390 px is in [`docs/screenshots`](docs/screenshots).
`npm run dev` takes `?theme=light|dark&tab=pencil|changes|context|agents|settings` (and `&sessions=40`
for a long list), which is how they are made.
The site is in [`docs/site`](docs/site) and is published to GitHub Pages.

Licence: GPL-3.0-or-later.

## Install

| System | File | How |
|---|---|---|
| Windows 10/11 | `psi-pencil-x.y.z-windows-x64-setup.exe` | double-click (no admin) |
| macOS 11+ (Apple Silicon) | `psi-pencil-x.y.z-macos-arm64.dmg` | open, drag to Applications |
| macOS 11+ (Intel) | `psi-pencil-x.y.z-macos-x64.dmg` | open, drag to Applications |
| Ubuntu / Debian | `psi-pencil-x.y.z-linux-x64.deb` | `sudo apt install ./psi-pencil-*.deb` |
| Fedora / openSUSE | `psi-pencil-x.y.z-linux-x64.rpm` | `sudo dnf install ./psi-pencil-*.rpm` |
| Any Linux | `psi-pencil-x.y.z-linux-x64.AppImage` | `chmod +x` and run |

Every release has a `SHA256SUMS.txt` beside the installers.

## First start

1. **Paste your `odd_…` key.** It goes to the OS keychain (Windows Credential
   Manager, macOS Keychain, Secret Service on Linux). psi refuses anything that is
   not an Oddity key. You can skip this and use agents that have their own sign-in.
2. **Add a folder.** Add more from the Context view: each folder has a role
   (Backend, Frontend, Docs…), an Include switch and a Read-only switch.
3. **Pick an agent and send.** If it cannot start, the composer says exactly
   why: missing Node, not installed, no key, no default model, not git-tracked.

## How the rules are kept

Every rule lives in the Rust core (`crates/psi-core`); the Vue UI only draws.

- **Folders.** Every read, write, rename and delete goes through
  `MultiRoot::guard`: the path must be inside an included folder; `.env*` and
  `.git` are always refused; a read-only folder refuses writes. Removing a
  folder from the context never deletes files.
- **No silent edits.** Ask mode shows a review card for every edit (Approve,
  Approve for this chat, Request changes, Deny). Auto-approve and Read only
  are enforced in Rust. An agent that writes without asking is labelled
  **Approves its own edits** and may write only in git-tracked folders, so
  Revert always works.
- **Agents download only when you click Install.** Binaries must match the
  registry's `sha256` before they run. Every card shows its licence and how it
  reaches a model.

## How agents connect

- **Oddity key.** psi points the agent at the gateway through
  [`agents/oddity-routes.json`](agents/oddity-routes.json): data, one entry per
  agent, each checked against the agent's official docs. Routes that need a model
  use the default model from Settings → Oddity gateway.
- **Own sign-in.** psi starts the agent and lets it run its own login (ACP
  `authenticate`); psi stores nothing.
- **Terminal mode** for CLIs without ACP (aider, Crush): a real terminal in the
  chat area. There are no review cards, so these agents run only in git-tracked
  folders, and Changes refreshes as they write.

A route can be fixed without a new release: put your own `oddity-routes.json` in
the app data folder (`%APPDATA%\dev.kakarot.psipencil` on Windows,
`~/Library/Application Support/dev.kakarot.psipencil` on macOS,
`~/.local/share/dev.kakarot.psipencil` on Linux). Agents that are not in the
registry go in `agents.json` in the same folder (`id`, `name`, `command`, `args`, `env`).

## Desktop

Ctrl+Shift+Space (⌘⇧Space on macOS) opens quick chat from anywhere. Closing the
window keeps psi in the tray; quit from the tray menu. Settings → Desktop starts
psi when you sign in.

## Build a release

```bash
cargo xtask release                                      # installers for this computer → release/
cargo xtask agent && cargo xtask release --with-agent    # with pandulipi inside
cargo xtask release -- --bundles deb                     # extra args go to `tauri build`
```

`release/` gets clean names (`psi-pencil-0.1.0-linux-x64.deb`, …) and `SHA256SUMS.txt`.
Each OS builds only its own installers; push a `v*` tag and GitHub Actions builds all
four (Windows, macOS arm64, macOS x64, Linux) into one draft release.
Details: [`docs/install-and-release.md`](docs/install-and-release.md).

## Develop

```bash
npm install
npm run dev            # UI only, in the browser, with sample data (browser mock)
npm run tauri dev      # the real desktop app
```

Change the icon: replace `app-icon.png` (1024 px, made from `brand/psi-pencil-logo.svg`),
then `npx tauri icon app-icon.png -o src-tauri/icons`.

```
crates/psi-core   all logic: folders and guard, registry, installs, agents and routes,
                  ACP client, terminal (PTY), git, SQLite
crates/xtask      `cargo xtask release` and `cargo xtask agent`
src-tauri         thin Tauri commands over psi-core, one file per area
src               Vue 3 UI: theme/tokens.css, components/ui, views, one Pinia store per area
agents/           oddity-routes.json (data)
brand/            the pixel pencil logo (svg + png)
```

## Checks

```bash
cargo test --workspace                                   # guard, registry, sha256, routes, PTY, ACP turn (fake agent; needs python)
cargo test -p psi-core --test install_live -- --ignored  # installs a real npx and binary agent (network)
cargo clippy --workspace --all-targets
npm run build                                            # vue-tsc + vite
```

No telemetry, no web server, no paid service.
