//! The staged review card: an agent's writes wait in its session's staging
//! area (psi-core `Staging`) until the user approves or denies them.
//! Approve writes each file through the context guard; Deny throws them away.
//! Also the "Written outside review" list, and quitting with staged files.

use crate::{e, AppState, Res};
use psi_core::git::DiffLine;
use psi_core::{Outside, OutsideFile, StagedFile, Staging};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

async fn staging(state: &AppState, session_id: &str) -> Option<Arc<Staging>> {
    state.running.lock().await.get(session_id).map(|r| r.client.staging.clone())
}

/// The session's staged files; empty when its agent is not running.
#[tauri::command]
pub async fn staged_list(session_id: String, state: State<'_, AppState>) -> Res<Vec<StagedFile>> {
    match staging(&state, &session_id).await {
        Some(s) => s.list().map_err(e),
        None => Ok(vec![]),
    }
}

#[tauri::command]
pub async fn staged_diff(session_id: String, path: String, state: State<'_, AppState>) -> Res<Vec<DiffLine>> {
    let s = staging(&state, &session_id).await.ok_or("nothing is staged for this session")?;
    s.diff(&path).map_err(e)
}

/// Save the staged files (all, or `paths`) to disk. Returns the saved paths.
#[tauri::command]
pub async fn staged_approve(session_id: String, paths: Option<Vec<String>>, state: State<'_, AppState>) -> Res<Vec<String>> {
    let s = staging(&state, &session_id).await.ok_or("nothing is staged for this session")?;
    let roots = state.roots()?;
    s.approve(&roots, paths.as_deref()).map_err(e)
}

/// Throw the staged files (all, or `paths`) away. Disk is untouched.
#[tauri::command]
pub async fn staged_discard(session_id: String, paths: Option<Vec<String>>, state: State<'_, AppState>) -> Res<usize> {
    match staging(&state, &session_id).await {
        Some(s) => s.discard(paths.as_deref()).map_err(e),
        None => Ok(0),
    }
}

/// Files the agent changed with its own tools during a turn ("Written outside review").
#[tauri::command]
pub async fn outside_list(session_id: String, state: State<'_, AppState>) -> Res<Vec<OutsideFile>> {
    match outside(&state, &session_id).await {
        Some(o) => o.list().map_err(e),
        None => Ok(vec![]),
    }
}

/// Put one such file back the way it was before the turn.
#[tauri::command]
pub async fn outside_revert(session_id: String, path: String, state: State<'_, AppState>) -> Res<()> {
    let o = outside(&state, &session_id).await.ok_or("the agent is not running")?;
    let roots = state.roots()?;
    o.revert(&roots, &path).map_err(e)
}

/// Keep the files as they are and take them off the card.
#[tauri::command]
pub async fn outside_keep(session_id: String, paths: Option<Vec<String>>, state: State<'_, AppState>) -> Res<usize> {
    match outside(&state, &session_id).await {
        Some(o) => o.keep(paths.as_deref()).map_err(e),
        None => Ok(0),
    }
}

async fn outside(state: &AppState, session_id: &str) -> Option<Arc<Outside>> {
    state.running.lock().await.get(session_id).map(|r| r.client.outside.clone())
}

/// The user's own save, rename or delete during a turn: not the agent's doing,
/// so the after-turn check must not list it as written outside review.
pub(crate) fn mark_user_write(state: &AppState, paths: &[&String]) {
    let (Ok(roots), Ok(running)) = (state.roots(), state.running.try_lock()) else { return };
    for p in paths {
        let Ok(r) = roots.guard(p) else { continue };
        let abs = psi_core::workspace::slash(&r.abs);
        for run in running.values() {
            run.client.staging.mark_saved(&abs);
        }
    }
}

/// Staged files across every running session; `None` when the list is busy
/// (an agent is starting), so the caller asks without a number.
pub(crate) fn staged_total(app: &AppHandle) -> Option<usize> {
    let state = app.state::<AppState>();
    let running = state.running.try_lock().ok()?;
    Some(running.values().map(|r| r.client.staging.list().map(|l| l.len()).unwrap_or(0)).sum())
}

/// Quit, asking first when staged files would be thrown away.
pub(crate) fn quit_asking(app: &AppHandle) {
    let n = staged_total(app);
    if n == Some(0) {
        app.exit(0);
        return;
    }
    let what = match n {
        Some(1) => "1 staged file will be thrown away.".to_string(),
        Some(n) => format!("{n} staged files will be thrown away."),
        None => "Staged files, if any, will be thrown away.".to_string(),
    };
    let app2 = app.clone();
    app.dialog()
        .message(format!("{what} They were never saved to disk."))
        .title("Quit psi pencil?")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom("Quit".into(), "Cancel".into()))
        .show(move |ok| {
            if ok {
                app2.exit(0);
            }
        });
}
