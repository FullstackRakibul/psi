//! Tauri commands: a thin layer that turns UI calls into psi-core calls.
//! Rule: no business logic here. If a command grows, move the logic into psi-core.
//! One file per area: workspace (folders and files), changes (git), chat
//! (sessions and agent turns), agents (agent list and Oddity), desktop (OS hand-offs).

mod agents;
mod changes;
mod chat;
mod desktop;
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
}

impl AppState {
    pub(crate) fn roots(&self) -> Res<RwLockReadGuard<'_, MultiRoot>> {
        self.roots.read().map_err(|_| "the folder list is unavailable; restart psi-desktop".to_string())
    }
    pub(crate) fn roots_mut(&self) -> Res<RwLockWriteGuard<'_, MultiRoot>> {
        self.roots.write().map_err(|_| "the folder list is unavailable; restart psi-desktop".to_string())
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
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
            });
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
            agents::list_agents,
            agents::install_agent,
            agents::uninstall_agent,
            agents::oddity_status,
            agents::set_oddity_key,
            agents::oddity_models
        ])
        .run(tauri::generate_context!())
        .expect("error while running psi-desktop");
}
