//! Hand a folder, a file or a URL to another app on this computer.

use crate::{e, AppState, Res};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::State;

fn spawn(cmd: &str, args: &[&str]) -> Res<()> {
    spawn_in(cmd, args, None)
}

/// Start another program without waiting for it. On Windows no console window flashes up.
fn spawn_in(cmd: &str, args: &[&str], cwd: Option<&str>) -> Res<()> {
    let mut c = std::process::Command::new(cmd);
    c.args(args);
    if let Some(dir) = cwd {
        c.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c.spawn().map(|_| ()).map_err(|err| format!("cannot start {cmd}: {err}"))
}

/// The first program that starts wins; the error names them all.
fn spawn_first(choices: &[(&str, &[&str])], cwd: Option<&str>) -> Res<()> {
    for (cmd, args) in choices {
        if spawn_in(cmd, args, cwd).is_ok() {
            return Ok(());
        }
    }
    Err(format!("none of these could start: {}", choices.iter().map(|c| c.0).collect::<Vec<_>>().join(", ")))
}

/// Linux has no single terminal command; try the common ones, started in the folder.
const LINUX_TERMINALS: &[(&str, &[&str])] = &[
    ("x-terminal-emulator", &[]),
    ("gnome-terminal", &[]),
    ("konsole", &[]),
    ("xfce4-terminal", &[]),
    ("kitty", &[]),
    ("alacritty", &[]),
    ("wezterm", &["start"]),
    ("xterm", &[]),
];

/// target: "vscode" | "terminal" | "explorer" | "reveal" | "browser".
/// `path` is any path inside an included folder; without it, the first included folder.
#[tauri::command]
pub fn open_in(target: String, path: Option<String>, url: Option<String>, state: State<'_, AppState>) -> Res<()> {
    if target == "browser" {
        let u = url.unwrap_or_default();
        if !(u.starts_with("http://") || u.starts_with("https://")) {
            return Err("only http(s) URLs open in the browser".into());
        }
        // rundll32 hands the URL to the default browser without cmd parsing `&` in it.
        return if cfg!(windows) { spawn("rundll32", &["url.dll,FileProtocolHandler", &u]) } else if cfg!(target_os = "macos") { spawn("open", &[&u]) } else { spawn("xdg-open", &[&u]) };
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
        ("vscode", false, true) => spawn_first(&[("code", &[&p]), ("open", &["-a", "Visual Studio Code", &p])], None),
        ("vscode", false, false) => spawn_first(&[("code", &[&p]), ("codium", &[&p])], None),
        ("terminal", true, _) => {
            let cd = format!("cd /d \"{root_s}\"");
            spawn_first(&[("wt", &["-d", &root_s]), ("cmd", &["/C", "start", "", "cmd", "/K", &cd])], None)
        }
        ("terminal", false, true) => spawn("open", &["-a", "Terminal", &root_s]),
        ("terminal", false, false) => spawn_first(LINUX_TERMINALS, Some(&root_s)),
        ("explorer", true, _) => spawn("explorer", &[&p]),
        ("explorer", false, true) => spawn("open", &[&p]),
        ("explorer", false, false) => spawn("xdg-open", &[&p]),
        ("reveal", true, _) => spawn("explorer", &[&format!("/select,{p}")]),
        ("reveal", false, true) => spawn("open", &["-R", &p]),
        ("reveal", false, false) => spawn("xdg-open", &[&target_path.parent().unwrap_or(&root).to_string_lossy()]),
        _ => Err(format!("unknown target {target}")),
    }
}

// ----- tray, quick chat (Ctrl+Shift+Space) and autostart -----

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Ctrl+Shift+Space, or Cmd+Shift+Space on macOS.
pub(crate) const QUICK_KEY: &str = "CommandOrControl+Shift+Space";
/// Closing the main window hides it only when a tray icon exists to bring it back.
static TRAY_OK: AtomicBool = AtomicBool::new(false);
/// Autostart launches with this flag: start in the tray, not on screen.
pub(crate) const MINIMIZED: &str = "--minimized";

pub(crate) fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Show or hide the small quick chat window, created on first use.
pub(crate) fn toggle_quick(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.center();
            let _ = w.show();
            let _ = w.set_focus();
        }
        return;
    }
    let built = WebviewWindowBuilder::new(app, "quick", WebviewUrl::App("index.html#quick".into()))
        .title("psi quick chat")
        .inner_size(640.0, 200.0)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .build();
    if let Ok(w) = built {
        let _ = w.set_focus();
    }
}

/// Tray menu, the global shortcut, and closing the main window to the tray.
pub(crate) fn setup(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Open psi pencil", true, None::<&str>)?;
    let label = if cfg!(target_os = "macos") { "Quick chat (⌘⇧Space)" } else { "Quick chat (Ctrl+Shift+Space)" };
    let quick = MenuItem::with_id(app, "quick", label, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit psi pencil", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quick, &quit])?;
    let mut tray = TrayIconBuilder::with_id("psi").tooltip("psi pencil").menu(&menu).on_menu_event(|app, ev| match ev.id().as_ref() {
        "show" => show_main(app),
        "quick" => toggle_quick(app),
        "quit" => crate::staged::quit_asking(app),
        _ => {}
    });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    // Some Linux desktops have no tray: psi still runs, and closing the window quits.
    match tray.build(app) {
        Ok(_) => TRAY_OK.store(true, Ordering::Relaxed),
        Err(err) => eprintln!("no tray icon on this desktop: {err}"),
    }

    // Another app may own the shortcut: psi still runs, the tray offers quick chat.
    let _ = app.global_shortcut().on_shortcut(QUICK_KEY, |app, _, ev| {
        if ev.state == ShortcutState::Pressed {
            toggle_quick(app);
        }
    });

    if let Some(main) = app.get_webview_window("main") {
        let w = main.clone();
        main.on_window_event(move |ev| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = ev {
                if TRAY_OK.load(Ordering::Relaxed) {
                    api.prevent_close();
                    let _ = w.hide();
                } else if crate::staged::staged_total(w.app_handle()) != Some(0) {
                    // No tray: closing quits, so ask first when staged files would be lost.
                    api.prevent_close();
                    crate::staged::quit_asking(w.app_handle());
                }
            }
        });
        if std::env::args().any(|a| a == MINIMIZED) && TRAY_OK.load(Ordering::Relaxed) {
            let _ = main.hide();
        }
    }
    Ok(())
}

/// The quick window's message: hide it, bring up the main window, and hand the text to its composer.
#[tauri::command]
pub fn quick_send(text: String, app: AppHandle) -> Res<()> {
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.hide();
    }
    show_main(&app);
    app.emit_to("main", "quick-send", text).map_err(e)
}

#[tauri::command]
pub fn quick_hide(app: AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.hide();
    }
}

#[tauri::command]
pub fn autostart_enabled(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn set_autostart(on: bool, app: AppHandle) -> Res<()> {
    let l = app.autolaunch();
    if on { l.enable() } else { l.disable() }.map_err(e)
}
