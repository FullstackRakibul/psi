//! Sessions, messages and agent turns.

use crate::{e, AppState, Res};
use psi_core::acp::needs_sign_in;
use psi_core::{git, AcpClient, AcpEvent, AgentCommand, Decision, Session};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;
use tauri::State;

pub struct Running {
    pub(crate) client: Arc<AcpClient>,
    /// None until the agent's own sign-in is done (see `agent_sign_in`).
    acp_session: Option<String>,
    /// The sign-in methods the agent offered, for the sign-in card.
    auth_methods: Value,
    /// Where the session starts, kept for the session/new after sign-in.
    cwd: PathBuf,
    extra: Vec<PathBuf>,
    /// The UI channel of the current prompt; the forwarder task reads it.
    chan: Arc<Mutex<Option<Channel<AcpEvent>>>>,
    /// The agent cannot take extra directories: the next prompt starts with the context note.
    note_pending: bool,
}

#[tauri::command]
pub fn list_sessions(state: State<'_, AppState>) -> Res<Vec<Session>> {
    state.store.list().map_err(e)
}

#[tauri::command]
pub fn create_session(title: String, agent: String, state: State<'_, AppState>) -> Res<Session> {
    let project = state.roots()?.primary().map(|r| r.info.label.clone()).ok_or("include a folder in the context first")?;
    state.store.create(&project, &title, &agent).map_err(e)
}

#[tauri::command]
pub fn update_session(id: String, title: Option<String>, status: Option<String>, state: State<'_, AppState>) -> Res<()> {
    state.store.update(&id, title.as_deref(), status.as_deref(), None).map_err(e)
}

#[tauri::command]
pub fn session_messages(id: String, state: State<'_, AppState>) -> Res<Vec<(String, Value)>> {
    state.store.messages(&id).map_err(e)
}

#[tauri::command]
pub fn save_message(id: String, role: String, body: Value, state: State<'_, AppState>) -> Res<()> {
    state.store.add_message(&id, &role, &body).map_err(e)
}

/// "ask" | "auto" | "read"
#[tauri::command]
pub fn set_policy(mode: String, state: State<'_, AppState>) {
    state.policy.read_only.store(mode == "read", Ordering::Relaxed);
    state.policy.auto_approve.store(mode == "auto", Ordering::Relaxed);
}

/// Start the agent process and its ACP session: `cwd` is the first included
/// folder; the others go as `additionalDirectories` when the agent supports it.
/// The environment comes from psi-core's plan: the Oddity route only when the
/// agent connects through Oddity, nothing for its own sign-in.
async fn start(state: &AppState, agent_id: &str) -> Res<Running> {
    let card = crate::agents::card(state, agent_id)?;
    if card.terminal {
        return Err(format!("{} runs in terminal mode: pick it in the composer to open a terminal", card.name));
    }
    let (launch, _conn) = crate::agents::plan(state, &card)?;
    let (cwd, extra): (PathBuf, Vec<PathBuf>) = {
        let roots = state.roots()?;
        let mut inc = roots.included().map(|r| r.info.path.clone());
        (inc.next().ok_or("include a folder in the context first")?, inc.collect())
    };
    let env: Vec<(String, String)> = launch.env.into_iter().collect();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let client = AcpClient::spawn(AgentCommand { program: &launch.program, args: &launch.args, env: &env }, state.roots.clone(), tx, state.perms.clone(), state.policy.clone())
        .await
        .map_err(e)?;
    let chan: Arc<Mutex<Option<Channel<AcpEvent>>>> = Arc::new(Mutex::new(None));
    let fwd = chan.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(ev) = rx.recv().await {
            if let Some(ch) = fwd.lock().ok().as_ref().and_then(|c| c.as_ref()) {
                let _ = ch.send(ev);
            }
        }
    });
    // On a failed handshake, kill the process: its reader task keeps the client alive.
    let handshake = async {
        let init = client.initialize().await?;
        let dirs = AcpClient::supports_extra_dirs(&init);
        let extra_sent: &[PathBuf] = if dirs { &extra } else { &[] };
        let methods = AcpClient::auth_methods(&init);
        let sid = match client.new_session(&cwd, extra_sent).await {
            Ok(sid) => Some(sid),
            Err(err) if needs_sign_in(&err) && !methods.is_empty() => None,
            Err(err) => return Err(err),
        };
        anyhow::Ok((sid, Value::Array(methods), !dirs && !extra.is_empty(), if dirs { extra.clone() } else { vec![] }))
    };
    match handshake.await {
        Ok((acp_session, auth_methods, note_pending, extra)) => Ok(Running { client, acp_session, auth_methods, cwd, extra, chan, note_pending }),
        Err(err) => {
            client.kill().await;
            Err(format!("{} could not start: {err}", card.name))
        }
    }
}

/// Run one of the agent's own sign-in methods, then open its session.
#[tauri::command]
pub async fn agent_sign_in(session_id: String, method_id: String, state: State<'_, AppState>) -> Res<()> {
    let (client, cwd, extra) = {
        let running = state.running.lock().await;
        let r = running.get(&session_id).ok_or("the agent is not running; send the message again")?;
        (r.client.clone(), r.cwd.clone(), r.extra.clone())
    };
    client.authenticate(&method_id).await.map_err(e)?;
    let sid = client.new_session(&cwd, &extra).await.map_err(|err| format!("still not signed in: {err}"))?;
    if let Some(r) = state.running.lock().await.get_mut(&session_id) {
        r.acp_session = Some(sid);
    }
    Ok(())
}

#[tauri::command]
pub async fn agent_prompt(session_id: String, agent_id: String, text: String, on_event: Channel<AcpEvent>, state: State<'_, AppState>) -> Res<String> {
    let mut running = state.running.lock().await;
    // An agent that crashed or exited would fail every later prompt; start a fresh one.
    if let Some(r) = running.get(&session_id) {
        if !r.client.is_alive().await {
            running.remove(&session_id);
        }
    }
    if !running.contains_key(&session_id) {
        let r = start(&state, &agent_id).await?;
        running.insert(session_id.clone(), r);
    }
    let r = running.get_mut(&session_id).ok_or("the agent stopped")?;
    if let Ok(mut c) = r.chan.lock() {
        *c = Some(on_event);
    }
    let Some(acp_session) = r.acp_session.clone() else {
        // The agent wants its own sign-in first: the UI shows a sign-in card, then sends again.
        if let Ok(c) = r.chan.lock() {
            if let Some(ch) = c.as_ref() {
                let _ = ch.send(AcpEvent::SignIn { methods: r.auth_methods.clone() });
            }
        }
        return Ok("sign_in".into());
    };
    let text = if std::mem::take(&mut r.note_pending) { format!("{}{text}", state.roots()?.context_note()) } else { text };
    let client = r.client.clone();
    drop(running); // do not hold the lock during the turn: cancel needs it

    let stop = client.prompt(&acp_session, &text).await.map_err(e)?;
    let ch = git::changes_all(&*state.roots()?);
    let (a, d) = ch.iter().fold((0, 0), |(a, d), c| (a + c.added as i64, d + c.deleted as i64));
    let _ = state.store.update(&session_id, None, None, Some((a, d)));
    Ok(stop)
}

#[tauri::command]
pub async fn cancel_prompt(session_id: String, state: State<'_, AppState>) -> Res<()> {
    let running = state.running.lock().await;
    if let Some((r, sid)) = running.get(&session_id).and_then(|r| Some((r, r.acp_session.as_ref()?))) {
        r.client.cancel(sid).await.map_err(e)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_agent(session_id: String, state: State<'_, AppState>) -> Res<()> {
    if let Some(r) = state.running.lock().await.remove(&session_id) {
        r.client.kill().await;
    }
    Ok(())
}

#[tauri::command]
/// A review card's answer; `None` dismisses the card.
pub async fn answer_permission(request_id: String, decision: Option<Decision>, state: State<'_, AppState>) -> Res<bool> {
    Ok(match decision {
        Some(d) => state.perms.decide(&request_id, d).await,
        None => state.perms.cancel(&request_id).await,
    })
}
