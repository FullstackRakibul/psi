//! Tauri commands: a thin layer that turns UI calls into psi-core calls.
//! Rule: no business logic here. If a command grows, move the logic into psi-core.
//! One file per area: workspace (folders and files), changes (git), chat
//! (sessions and agent turns), agents (agent list and Oddity), desktop (OS hand-offs).

mod agents;
mod changes;
mod chat;
mod desktop;
mod sovereign;
mod staged;
mod term;
mod workspace;

use psi_core::{MultiRoot, PermissionHub, Policy, SharedRoots, Store};
use std::collections::HashMap;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};
use tauri::Manager;

pub(crate) type Res<T> = Result<T, String>;
pub(crate) fn e<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

/// Folders are stored per workspace; v2 has one, named "default".
pub(crate) const WORKSPACE: &str = "default";

pub struct AppState {
    pub(crate) roots: SharedRoots,
    pub(crate) store: Store,
    pub(crate) perms: PermissionHub,
    pub(crate) policy: Arc<Policy>,
    pub(crate) dirs: agents::AgentDirs,
    /// The last registry loaded, so Install and chat need no network.
    pub(crate) registry: std::sync::Mutex<Option<psi_core::registry::Registry>>,
    pub(crate) running: tokio::sync::Mutex<HashMap<String, chat::Running>>,
    /// Terminal-mode agents by id.
    pub(crate) terms: std::sync::Mutex<HashMap<String, Arc<psi_core::term::Term>>>,
}

impl AppState {
    pub(crate) fn roots(&self) -> Res<RwLockReadGuard<'_, MultiRoot>> {
        self.roots.read().map_err(|_| "the folder list is unavailable; restart psi pencil".to_string())
    }
    pub(crate) fn roots_mut(&self) -> Res<RwLockWriteGuard<'_, MultiRoot>> {
        self.roots.write().map_err(|_| "the folder list is unavailable; restart psi pencil".to_string())
    }
}

/// Process-wide fixes that must happen before any thread starts.
fn prepare_environment() {
    // Finder, the Dock and desktop launchers start apps without the shell PATH.
    if let Some(path) = psi_core::shell_env::login_path() {
        std::env::set_var("PATH", path);
    }
    // WebKitGTK's DMA-BUF renderer shows a blank window on many NVIDIA and Wayland setups.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}

/// The app was called psi-desktop (identifier dev.kakarot.psi) before the rename:
/// move its data folder once, so folders, sessions and installed agents carry over.
fn move_old_data(dir: &std::path::Path) {
    if dir.exists() {
        return;
    }
    if let Some(old) = dir.parent().map(|p| p.join("dev.kakarot.psi")) {
        if old.is_dir() {
            let _ = std::fs::rename(&old, dir);
        }
    }
}

pub fn run() {
    prepare_environment();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![desktop::MINIMIZED])))
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            move_old_data(&dir);
            std::fs::create_dir_all(&dir)?;
            let store = Store::open(dir.join("psi.db"))?;
            let (roots, _missing) = MultiRoot::from_infos(store.load_roots(WORKSPACE)?);
            app.manage(AppState {
                roots: Arc::new(RwLock::new(roots)),
                store,
                perms: PermissionHub::default(),
                policy: Arc::new(Policy::default()),
                dirs: agents::AgentDirs { data: dir.clone() },
                registry: std::sync::Mutex::new(psi_core::registry::Registry::cached(&dir.join("registry.json")).map(|(r, _)| r)),
                running: tokio::sync::Mutex::new(HashMap::new()),
                terms: std::sync::Mutex::new(HashMap::new()),
            });
            desktop::setup(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            workspace::list_roots,
            workspace::add_root,
            workspace::remove_root,
            workspace::update_root,
            workspace::tree,
            workspace::read_file,
            workspace::save_file,
            workspace::rename_path,
            workspace::delete_path,
            desktop::open_in,
            desktop::quick_send,
            desktop::quick_hide,
            desktop::autostart_enabled,
            desktop::set_autostart,
            term::term_start,
            term::term_write,
            term::term_resize,
            term::term_stop,
            changes::track_changes,
            changes::changes,
            changes::file_diff,
            changes::revert_file,
            changes::git_log,
            changes::git_refs,
            changes::git_status,
            changes::git_commit_detail,
            changes::git_commit_diff,
            chat::list_sessions,
            chat::create_session,
            chat::update_session,
            chat::session_messages,
            chat::save_message,
            chat::set_policy,
            chat::agent_prompt,
            chat::cancel_prompt,
            chat::stop_agent,
            chat::answer_permission,
            staged::staged_list,
            staged::staged_diff,
            staged::staged_approve,
            staged::staged_discard,
            sovereign::sovereign_view,
            sovereign::sovereign_set_route,
            sovereign::sovereign_set_budget,
            sovereign::skill_toggle,
            sovereign::skills_create_starter,
            staged::outside_list,
            staged::outside_revert,
            staged::outside_keep,
            chat::agent_sign_in,
            agents::list_agents,
            agents::install_agent,
            agents::uninstall_agent,
            agents::oddity_status,
            agents::set_oddity_key,
            agents::oddity_models,
            agents::agent_ready,
            agents::set_connection,
            agents::oddity_settings,
            agents::set_oddity_settings
        ])
        .build(tauri::generate_context!())
        .expect("error while building psi pencil")
        .run(|app, ev| {
            // macOS: clicking the Dock icon brings back a window that was closed to the tray.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { has_visible_windows: false, .. } = ev {
                desktop::show_main(app);
            }
            // Cmd+Q, logout and the like: ask first when staged files would be lost.
            // `app.exit(0)` after the answer comes back with a code and passes.
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = &ev {
                if staged::staged_total(app) != Some(0) {
                    api.prevent_exit();
                    staged::quit_asking(app);
                }
            }
            let _ = (app, ev);
        });
}
