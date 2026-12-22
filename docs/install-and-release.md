---
title: "psi pencil — install files and releases"
date: 2026-12-22
lang: en
---

# What the user gets {#user}

1. Run the installer for their system:

   | System | File |
   |---|---|
   | Windows 10/11 | `psi-pencil-x.y.z-windows-x64-setup.exe` (no admin) or `.msi` |
   | macOS 11+ | `psi-pencil-x.y.z-macos-arm64.dmg` (Apple Silicon) or `-macos-x64.dmg` (Intel) |
   | Linux | `.deb` (Ubuntu/Debian), `.rpm` (Fedora/openSUSE), `.AppImage` (any) |

2. First start shows one screen: Oddity URL and the `odd_…` key. Connect checks the
   key against Oddity before saving it in the system keychain (Windows Credential
   Manager, macOS Keychain, or the Linux Secret Service).
3. Done. From then on:
   - **Ctrl+Shift+Space** (⌘⇧Space on macOS) opens the quick chat window (Esc hides it).
   - The **tray / menu-bar icon** opens the workspace; closing a window keeps psi pencil
     running; **Quit** is in the tray menu.
   - It starts with the system if you ticked the box (it starts hidden in the tray).
   - The bundled **pandulipi** agent already points at Oddity (setup wrote the
     `mostisko` provider into `~/.agents/settings.json`; the key goes in as the
     `ODDITY_API_KEY` environment variable, never into a file).

No Node, Rust, Python or provider key is needed on the user's machine.

# Build the installers {#build}

One command, the same at home and on CI:

```bash
cargo xtask release                 # installers for this computer
cargo xtask agent                   # build pandulipi into src-tauri/binaries/agent-<triple>
cargo xtask release --with-agent    # installers with the agent inside
cargo xtask release --target x86_64-apple-darwin   # Intel build on an Apple Silicon Mac
cargo xtask release -- --bundles deb               # anything after -- goes to tauri build
```

It runs `npm ci` if needed, runs `tauri build`, then copies the installers to
`release/` with clean names and writes `release/SHA256SUMS.txt`:

```
release/
  psi-pencil-0.1.0-linux-x64.deb
  psi-pencil-0.1.0-linux-x64.rpm
  psi-pencil-0.1.0-linux-x64.AppImage
  SHA256SUMS.txt
```

Each OS builds only its own installers (Windows → `.exe` + `.msi`, macOS → `.dmg`,
Linux → `.deb` + `.rpm` + `.AppImage`). Without `--with-agent`, psi pencil uses an
`agent` found on PATH.

What each machine needs once:

| OS | Install |
|---|---|
| all | Rust (`rustup update stable`, 1.94 or newer), Node 20 |
| Windows | Visual Studio Build Tools (C++), WebView2 (already on Windows 11) |
| macOS | `xcode-select --install`; for both chips `rustup target add x86_64-apple-darwin aarch64-apple-darwin` |
| Ubuntu | `sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev pkg-config patchelf` |

## On GitHub: all four at once {#ci}

`.github/workflows/release.yml` runs `cargo xtask agent` and
`cargo xtask release --with-agent` on Windows, macOS (arm64 and x64) and Ubuntu,
then a last job collects everything, writes one `SHA256SUMS.txt` and puts it on a
**draft** release.

```bash
git tag v0.2.0 && git push origin v0.2.0     # or Actions → release → Run workflow
```

Change the version in `src-tauri/tauri.conf.json` (and `package.json`) first; the file
names come from it.

# Before you hand it to other people {#before}

| Item | Why | How |
|---|---|---|
| macOS signing + notarization | Unsigned apps are blocked by Gatekeeper ("damaged" / "can't be opened") | Apple Developer account (99 USD/year); add the `APPLE_*` secrets listed in the workflow. Until then: right-click → Open, or `xattr -dr com.apple.quarantine "/Applications/psi pencil.app"` |
| Windows signing | Unsigned installers show a SmartScreen warning | Code-signing certificate or Azure Trusted Signing; set it in `bundle.windows` |
| Auto-update | Ship fixes without re-installing | `tauri-plugin-updater`, a key from `npx tauri signer generate`, `latest.json` on the release |
| GPL | pandulipi is GPL-3.0, and the installers ship it | Publish psi pencil's source (or link pandulipi's) with each release |
| Oddity reachable | The app needs the gateway | LAN or Tailscale address in the setup screen; never a public cloud proxy |

# Known limits {#limits}

- Linux tray needs `libayatana-appindicator3-1` (the `.deb` depends on it). On GNOME the tray needs the AppIndicator extension; without a tray, closing the window quits the app.
- On Wayland, global hotkeys depend on the compositor; if Ctrl+Shift+Space does nothing, use the tray menu.
- After the rename, the first start moves the old `psi-desktop` keychain entry and the `dev.kakarot.psi` data folder (folders, sessions, installed agents) to the new names once.
- If another app holds Ctrl+Shift+Space, psi pencil starts anyway and logs that the hotkey is taken.
