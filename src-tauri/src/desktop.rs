//! Hand a folder, a file or a URL to another app on this computer.

use crate::{e, AppState, Res};
use tauri::State;

fn spawn(cmd: &str, args: &[&str]) -> Res<()> {
    std::process::Command::new(cmd).args(args).spawn().map(|_| ()).map_err(|err| format!("cannot start {cmd}: {err}"))
}

/// target: "vscode" | "terminal" | "explorer" | "reveal" | "browser".
/// `path` is any path inside an included folder; without it, the first included folder.
#[tauri::command]
pub fn open_in(target: String, path: Option<String>, url: Option<String>, state: State<'_, AppState>) -> Res<()> {
    if target == "browser" {
        let u = url.unwrap_or_default();
        if !(u.starts_with("http://") || u.starts_with("https://")) {
            return Err("only http(s) URLs open in the browser".into());
        }
        return if cfg!(windows) { spawn("cmd", &["/C", "start", "", &u]) } else if cfg!(target_os = "macos") { spawn("open", &[&u]) } else { spawn("xdg-open", &[&u]) };
    }
    let (target_path, root) = {
        let roots = state.roots()?;
        let primary = roots.primary().ok_or("include a folder in the context first")?.info.path.clone();
        match &path {
            Some(p) => {
                let r = roots.guard(p).map_err(e)?;
                let root = roots.root(&r.root).map_err(e)?.info.path.clone();
                (r.abs, root)
            }
            None => (primary.clone(), primary),
        }
    };
    let p = target_path.to_string_lossy().to_string();
    let root_s = root.to_string_lossy().to_string();
    match (target.as_str(), cfg!(windows), cfg!(target_os = "macos")) {
        ("vscode", true, _) => spawn("cmd", &["/C", "code", &p]),
        ("vscode", false, _) => spawn("code", &[&p]),
        ("terminal", true, _) => spawn("cmd", &["/C", "start", "", "cmd", "/K", &format!("cd /d \"{root_s}\"")]),
        ("terminal", false, true) => spawn("open", &["-a", "Terminal", &root_s]),
        ("terminal", false, false) => spawn("x-terminal-emulator", &["--working-directory", &root_s]),
        ("explorer", true, _) => spawn("explorer", &[&p]),
        ("explorer", false, true) => spawn("open", &[&p]),
        ("explorer", false, false) => spawn("xdg-open", &[&p]),
        ("reveal", true, _) => spawn("explorer", &[&format!("/select,{p}")]),
        ("reveal", false, true) => spawn("open", &["-R", &p]),
        ("reveal", false, false) => spawn("xdg-open", &[&target_path.parent().unwrap_or(&root).to_string_lossy()]),
        _ => Err(format!("unknown target {target}")),
    }
}
