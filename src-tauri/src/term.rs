//! Terminal mode: agents without ACP (aider, Crush) run in a PTY in psi-core;
//! these commands start it, pass keystrokes and resizes, and stop it.

use crate::{e, AppState, Res};
use psi_core::term::{Term, TermEvent};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::State;

static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TermOut {
    /// Raw bytes for xterm.js.
    Output { data: Vec<u8> },
    Exited,
}

/// Start `agent_id` in the first included folder. psi-core's plan refuses it
/// unless every included folder is git-tracked, and adds its Oddity route.
#[tauri::command]
pub fn term_start(agent_id: String, cols: u16, rows: u16, on_event: Channel<TermOut>, state: State<'_, AppState>) -> Res<String> {
    let card = crate::agents::card(&state, &agent_id)?;
    if !card.terminal {
        return Err(format!("{} speaks ACP: chat with it instead", card.name));
    }
    let (launch, _) = crate::agents::plan(&state, &card)?;
    let cwd = state.roots()?.primary().map(|r| r.info.path.clone()).ok_or("include a folder in the context first")?;
    let term = Term::spawn(&launch, &cwd, cols, rows, move |ev| {
        let _ = on_event.send(match ev {
            TermEvent::Output(data) => TermOut::Output { data },
            TermEvent::Exited(_) => TermOut::Exited,
        });
    })
    .map_err(|err| format!("{err:#}"))?;
    let id = format!("term-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    state.terms.lock().map_err(e)?.insert(id.clone(), Arc::new(term));
    Ok(id)
}

fn get(state: &AppState, id: &str) -> Res<Arc<Term>> {
    state.terms.lock().map_err(e)?.get(id).cloned().ok_or_else(|| "the terminal has closed".to_string())
}

#[tauri::command]
pub fn term_write(id: String, data: String, state: State<'_, AppState>) -> Res<()> {
    get(&state, &id)?.write(data.as_bytes()).map_err(e)
}

#[tauri::command]
pub fn term_resize(id: String, cols: u16, rows: u16, state: State<'_, AppState>) -> Res<()> {
    get(&state, &id)?.resize(cols, rows).map_err(e)
}

#[tauri::command]
pub fn term_stop(id: String, state: State<'_, AppState>) -> Res<()> {
    if let Some(t) = state.terms.lock().map_err(e)?.remove(&id) {
        t.kill();
    }
    Ok(())
}
