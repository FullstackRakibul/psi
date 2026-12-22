//! Folders in the context, and file operations through `MultiRoot::guard`.

use crate::{e, AppState, Res, WORKSPACE};
use psi_core::{git, Entry, RootInfo, RootPatch};
use serde::Serialize;
use tauri::State;

/// A folder card: what is stored, plus whether it is a git repository.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RootView {
    #[serde(flatten)]
    info: RootInfo,
    tracked: bool,
}

fn views(state: &AppState) -> Res<Vec<RootView>> {
    Ok(state.roots()?.infos().into_iter().map(|info| RootView { tracked: git::is_tracked(&info.path), info }).collect())
}

/// Store the folder list after every change, so it survives a restart.
fn save(state: &AppState) -> Res<Vec<RootView>> {
    let infos = state.roots()?.infos();
    state.store.save_roots(WORKSPACE, &infos).map_err(e)?;
    views(state)
}

#[tauri::command]
pub fn list_roots(state: State<'_, AppState>) -> Res<Vec<RootView>> {
    views(&state)
}

#[tauri::command]
pub fn add_root(path: String, role: Option<String>, state: State<'_, AppState>) -> Res<Vec<RootView>> {
    state.roots_mut()?.add(&path, role.as_deref().unwrap_or("")).map_err(e)?;
    save(&state)
}

/// Takes the folder out of the context. Its files are never touched.
#[tauri::command]
pub fn remove_root(id: String, state: State<'_, AppState>) -> Res<Vec<RootView>> {
    state.roots_mut()?.remove(&id).map_err(e)?;
    save(&state)
}

#[tauri::command]
pub fn update_root(id: String, patch: RootPatch, state: State<'_, AppState>) -> Res<Vec<RootView>> {
    state.roots_mut()?.update(&id, patch).map_err(e)?;
    save(&state)
}

#[tauri::command]
pub fn tree(state: State<'_, AppState>) -> Res<Vec<Entry>> {
    Ok(state.roots()?.tree())
}

#[tauri::command]
pub fn read_file(path: String, state: State<'_, AppState>) -> Res<String> {
    state.roots()?.read(&path).map_err(e)
}

#[tauri::command]
pub fn save_file(path: String, content: String, state: State<'_, AppState>) -> Res<()> {
    state.roots()?.write(&path, &content).map(|_| ()).map_err(e)?;
    crate::staged::mark_user_write(&state, &[&path]);
    Ok(())
}

#[tauri::command]
pub fn rename_path(from: String, to: String, state: State<'_, AppState>) -> Res<()> {
    state.roots()?.rename(&from, &to).map(|_| ()).map_err(e)?;
    crate::staged::mark_user_write(&state, &[&from, &to]);
    Ok(())
}

#[tauri::command]
pub fn delete_path(path: String, state: State<'_, AppState>) -> Res<()> {
    state.roots()?.remove_path(&path).map_err(e)?;
    crate::staged::mark_user_write(&state, &[&path]);
    Ok(())
}
