# psi-desktop

A personal agent workspace: Tauri v2 + Vue 3 on a Rust core. Open a folder,
pitch an idea, let ACP agents (pandulipi, Claude Code, Gemini CLI) work with
permission cards, review every change as a diff, run agents as a team.
The full plan is in [`docs/ui-plan.md`](docs/ui-plan.md) (Pandoc Markdown).

```
crates/psi-core   all logic: workspace guard, git changes, ACP client, SQLite
src-tauri         thin Tauri commands over psi-core
src               Vue 3 UI (runs with a mock backend in a normal browser)
```

## Run

```bash
npm install
npm run dev            # UI only, in the browser, with sample data
npm run tauri dev      # the real desktop app (needs Rust + WebView2 on Windows)
npm run tauri build    # installer in src-tauri/target/release/bundle
```

Optional: regenerate icons from `app-icon.png` with `npx tauri icon app-icon.png`.

## Checks

```bash
cargo test -p psi-core        # workspace guard, git, store, full ACP turn (fake agent; needs python3)
cargo clippy -p psi-core -p psi-desktop
npm run build                 # vue-tsc + vite
```

## Agents

On first start the app writes `agents.json` to its data folder
(`%APPDATA%\dev.kakarot.psi` on Windows). Any program that speaks ACP over stdio
can be added there with `command` and `args`.
