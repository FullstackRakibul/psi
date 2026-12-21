//! Visible changes across all included roots, and the Git view (per root).

use crate::{e, AppState, Res};
use psi_core::git::log::{CommitDetail, LogPage, RefsInfo, StatusInfo};
use psi_core::git::{self, DiffLine, FileChange};
use std::path::PathBuf;
use tauri::State;

/// Run blocking git work off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(e)?.map_err(e)
}

/// Folder path of a root id.
fn root_path(state: &AppState, root: &str) -> Res<PathBuf> {
    Ok(state.roots()?.root(root).map_err(e)?.info.path.clone())
}

/// Create a repository and a baseline commit in one root.
#[tauri::command]
pub fn track_changes(root: String, state: State<'_, AppState>) -> Res<()> {
    git::track(&root_path(&state, &root)?).map_err(e)
}

#[tauri::command]
pub fn changes(state: State<'_, AppState>) -> Res<Vec<FileChange>> {
    Ok(git::changes_all(&*state.roots()?))
}

/// `path` is absolute (as `changes` returns it); it must be inside an included root.
#[tauri::command]
pub fn file_diff(path: String, state: State<'_, AppState>) -> Res<Vec<DiffLine>> {
    let roots = state.roots()?;
    let r = roots.guard(&path).map_err(e)?;
    git::file_diff(&roots.root(&r.root).map_err(e)?.info.path, &r.rel).map_err(e)
}

#[tauri::command]
pub fn revert_file(path: String, state: State<'_, AppState>) -> Res<()> {
    let roots = state.roots()?;
    let r = roots.guard_write(&path).map_err(e)?;
    git::revert(&roots.root(&r.root).map_err(e)?.info.path, &r.rel).map_err(e)
}

#[tauri::command]
pub async fn git_log(root: String, all: bool, skip: usize, state: State<'_, AppState>) -> Res<LogPage> {
    let p = root_path(&state, &root)?;
    blocking(move || git::log::log(&p, all, skip, git::log::PAGE)).await
}

#[tauri::command]
pub async fn git_refs(root: String, state: State<'_, AppState>) -> Res<RefsInfo> {
    let p = root_path(&state, &root)?;
    blocking(move || git::log::refs(&p)).await
}

#[tauri::command]
pub async fn git_status(root: String, state: State<'_, AppState>) -> Res<StatusInfo> {
    let p = root_path(&state, &root)?;
    blocking(move || git::log::status(&p)).await
}

#[tauri::command]
pub async fn git_commit_detail(root: String, id: String, state: State<'_, AppState>) -> Res<CommitDetail> {
    let p = root_path(&state, &root)?;
    blocking(move || git::log::commit_detail(&p, &id)).await
}

/// `path` is relative to the root, as the commit's file list gives it.
#[tauri::command]
pub async fn git_commit_diff(root: String, id: String, path: String, state: State<'_, AppState>) -> Res<Vec<DiffLine>> {
    let p = root_path(&state, &root)?;
    state.roots()?.guard(p.join(&path)).map_err(e)?;
    blocking(move || git::log::commit_file_diff(&p, &id, &path)).await
}
