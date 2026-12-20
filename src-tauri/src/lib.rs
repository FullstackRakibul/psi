//! Tauri commands: a thin layer that turns UI calls into psi-core calls.
//! Rule: no business logic here. If a command grows, move the logic into psi-core.

use psi_core::git::log::{CommitDetail, LogPage, RefsInfo, StatusInfo};
use psi_core::git::{self, DiffLine, FileChange};
use psi_core::{AcpClient, AcpEvent, AgentCommand, Entry, PermissionHub, Policy, Session, Store, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;
use tauri::{Manager, State};

type Res<T> = Result<T, String>;
fn e<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentConfig {
    pub id: String,
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
}

/// Written to the app data folder on first start. Edit it to add agents:
/// anything that speaks ACP over stdio works.
fn default_agents() -> Vec<AgentConfig> {
    let npx = if cfg!(windows) { "npx.cmd" } else { "npx" };
    let gemini = if cfg!(windows) { "gemini.cmd" } else { "gemini" };
    vec![
        AgentConfig { id: "pandulipi".into(), name: "pandulipi".into(), command: "agent".into(), args: vec!["acp".into()] },
        AgentConfig {
            id: "claude".into(),
            name: "Claude Code".into(),
            command: npx.into(),
            args: vec!["-y".into(), "@zed-industries/claude-code-acp".into()],
        },
        AgentConfig { id: "gemini".into(), name: "Gemini CLI".into(), command: gemini.into(), args: vec!["--experimental-acp".into()] },
    ]
}

struct Running {
    client: Arc<AcpClient>,
    acp_session: String,
    /// The UI channel of the current prompt; the forwarder task reads it.
    chan: Arc<Mutex<Option<Channel<AcpEvent>>>>,
}

pub struct AppState {
    ws: Mutex<Option<Workspace>>,
    store: Store,
    perms: PermissionHub,
    policy: Arc<Policy>,
    agents: Vec<AgentConfig>,
    running: tokio::sync::Mutex<HashMap<String, Running>>,
}

impl AppState {
    fn ws(&self) -> Res<Workspace> {
        self.ws.lock().unwrap().clone().ok_or_else(|| "open a folder first".to_string())
    }
}

const KEYRING_SERVICE: &str = "psi-desktop";
const KEYRING_USER: &str = "oddity";

fn oddity_key() -> Option<String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok()?.get_password().ok()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInfo {
    name: String,
    root: PathBuf,
    tracked: bool,
    tree: Vec<Entry>,
}

// ---------- workspace ----------

#[tauri::command]
fn open_workspace(path: String, state: State<'_, AppState>) -> Res<WorkspaceInfo> {
    let ws = Workspace::open(&path).map_err(e)?;
    let info = WorkspaceInfo { name: ws.name(), root: ws.root().to_path_buf(), tracked: git::is_tracked(ws.root()), tree: ws.tree() };
    *state.ws.lock().unwrap() = Some(ws);
    Ok(info)
}

#[tauri::command]
fn tree(state: State<'_, AppState>) -> Res<Vec<Entry>> {
    Ok(state.ws()?.tree())
}

#[tauri::command]
fn read_file(path: String, state: State<'_, AppState>) -> Res<String> {
    state.ws()?.read(&path).map_err(e)
}

#[tauri::command]
fn save_file(path: String, content: String, state: State<'_, AppState>) -> Res<()> {
    state.ws()?.write(&path, &content).map(|_| ()).map_err(e)
}

#[tauri::command]
fn rename_path(from: String, to: String, state: State<'_, AppState>) -> Res<()> {
    state.ws()?.rename(&from, &to).map(|_| ()).map_err(e)
}

#[tauri::command]
fn delete_path(path: String, state: State<'_, AppState>) -> Res<()> {
    state.ws()?.remove(&path).map_err(e)
}

fn spawn(cmd: &str, args: &[&str]) -> Res<()> {
    std::process::Command::new(cmd).args(args).spawn().map(|_| ()).map_err(|err| format!("cannot start {cmd}: {err}"))
}

/// Hand the folder (or one file, or a URL) to another app.
/// target: "vscode" | "terminal" | "explorer" | "reveal" | "browser"
#[tauri::command]
fn open_in(target: String, path: Option<String>, url: Option<String>, state: State<'_, AppState>) -> Res<()> {
    if target == "browser" {
        let u = url.unwrap_or_default();
        if !(u.starts_with("http://") || u.starts_with("https://")) {
            return Err("only http(s) URLs open in the browser".into());
        }
        return if cfg!(windows) { spawn("cmd", &["/C", "start", "", &u]) } else if cfg!(target_os = "macos") { spawn("open", &[&u]) } else { spawn("xdg-open", &[&u]) };
    }
    let ws = state.ws()?;
    let target_path = match &path {
        Some(p) => ws.guard(p).map_err(e)?,
        None => ws.root().to_path_buf(),
    };
    let p = target_path.to_string_lossy().to_string();
    let root = ws.root().to_string_lossy().to_string();
    match (target.as_str(), cfg!(windows), cfg!(target_os = "macos")) {
        ("vscode", true, _) => spawn("cmd", &["/C", "code", &p]),
        ("vscode", false, _) => spawn("code", &[&p]),
        ("terminal", true, _) => spawn("cmd", &["/C", "start", "", "cmd", "/K", &format!("cd /d \"{root}\"")]),
        ("terminal", false, true) => spawn("open", &["-a", "Terminal", &root]),
        ("terminal", false, false) => spawn("x-terminal-emulator", &["--working-directory", &root]),
        ("explorer", true, _) => spawn("explorer", &[&p]),
        ("explorer", false, true) => spawn("open", &[&p]),
        ("explorer", false, false) => spawn("xdg-open", &[&p]),
        ("reveal", true, _) => spawn("explorer", &[&format!("/select,{p}")]),
        ("reveal", false, true) => spawn("open", &["-R", &p]),
        ("reveal", false, false) => spawn("xdg-open", &[&target_path.parent().unwrap_or(ws.root()).to_string_lossy()]),
        _ => Err(format!("unknown target {target}")),
    }
}

// ---------- visible changes ----------

#[tauri::command]
fn track_changes(state: State<'_, AppState>) -> Res<()> {
    git::track(state.ws()?.root()).map_err(e)
}

#[tauri::command]
fn changes(state: State<'_, AppState>) -> Res<Vec<FileChange>> {
    let ws = state.ws()?;
    if !git::is_tracked(ws.root()) {
        return Ok(vec![]);
    }
    git::changes(ws.root()).map_err(e)
}

#[tauri::command]
fn file_diff(path: String, state: State<'_, AppState>) -> Res<Vec<DiffLine>> {
    git::file_diff(state.ws()?.root(), &path).map_err(e)
}

#[tauri::command]
fn revert_file(path: String, state: State<'_, AppState>) -> Res<()> {
    let ws = state.ws()?;
    ws.guard(&path).map_err(e)?;
    git::revert(ws.root(), &path).map_err(e)
}

// ---------- Git view (read side) ----------

/// Run blocking git work off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(e)?.map_err(e)
}

#[tauri::command]
async fn git_log(all: bool, skip: usize, state: State<'_, AppState>) -> Res<LogPage> {
    let root = state.ws()?.root().to_path_buf();
    blocking(move || git::log::log(&root, all, skip, git::log::PAGE)).await
}

#[tauri::command]
async fn git_refs(state: State<'_, AppState>) -> Res<RefsInfo> {
    let root = state.ws()?.root().to_path_buf();
    blocking(move || git::log::refs(&root)).await
}

#[tauri::command]
async fn git_status(state: State<'_, AppState>) -> Res<StatusInfo> {
    let root = state.ws()?.root().to_path_buf();
    blocking(move || git::log::status(&root)).await
}

#[tauri::command]
async fn git_commit_detail(id: String, state: State<'_, AppState>) -> Res<CommitDetail> {
    let root = state.ws()?.root().to_path_buf();
    blocking(move || git::log::commit_detail(&root, &id)).await
}

#[tauri::command]
async fn git_commit_diff(id: String, path: String, state: State<'_, AppState>) -> Res<Vec<DiffLine>> {
    let ws = state.ws()?;
    ws.guard(&path).map_err(e)?;
    let root = ws.root().to_path_buf();
    blocking(move || git::log::commit_file_diff(&root, &id, &path)).await
}

// ---------- sessions ----------

#[tauri::command]
fn list_agents(state: State<'_, AppState>) -> Vec<AgentConfig> {
    state.agents.clone()
}

#[tauri::command]
fn list_sessions(state: State<'_, AppState>) -> Res<Vec<Session>> {
    state.store.list().map_err(e)
}

#[tauri::command]
fn create_session(title: String, agent: String, state: State<'_, AppState>) -> Res<Session> {
    let project = state.ws()?.name();
    state.store.create(&project, &title, &agent).map_err(e)
}

#[tauri::command]
fn update_session(id: String, title: Option<String>, status: Option<String>, state: State<'_, AppState>) -> Res<()> {
    state.store.update(&id, title.as_deref(), status.as_deref(), None).map_err(e)
}

#[tauri::command]
fn session_messages(id: String, state: State<'_, AppState>) -> Res<Vec<(String, Value)>> {
    state.store.messages(&id).map_err(e)
}

#[tauri::command]
fn save_message(id: String, role: String, body: Value, state: State<'_, AppState>) -> Res<()> {
    state.store.add_message(&id, &role, &body).map_err(e)
}

// ---------- agents (ACP) ----------

/// "ask" | "auto" | "read"
#[tauri::command]
fn set_policy(mode: String, state: State<'_, AppState>) {
    state.policy.read_only.store(mode == "read", Ordering::Relaxed);
    state.policy.auto_approve.store(mode == "auto", Ordering::Relaxed);
}

#[tauri::command]
async fn agent_prompt(session_id: String, agent_id: String, text: String, on_event: Channel<AcpEvent>, state: State<'_, AppState>) -> Res<String> {
    let ws = state.ws()?;
    let mut running = state.running.lock().await;
    // An agent that crashed or exited would fail every later prompt; start a fresh one.
    if let Some(r) = running.get(&session_id) {
        if !r.client.is_alive().await {
            running.remove(&session_id);
        }
    }
    if !running.contains_key(&session_id) {
        let cfg = state.agents.iter().find(|a| a.id == agent_id).ok_or_else(|| format!("unknown agent {agent_id}"))?;
        let env: Vec<(String, String)> = oddity_key().map(|k| vec![("ODDITY_API_KEY".to_string(), k)]).unwrap_or_default();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let client = AcpClient::spawn(
            AgentCommand { program: &cfg.command, args: &cfg.args, env: &env },
            ws.clone(),
            tx,
            state.perms.clone(),
            state.policy.clone(),
        )
        .await
        .map_err(e)?;
        let chan: Arc<Mutex<Option<Channel<AcpEvent>>>> = Arc::new(Mutex::new(None));
        let fwd = chan.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(ev) = rx.recv().await {
                if let Some(ch) = fwd.lock().unwrap().as_ref() {
                    let _ = ch.send(ev);
                }
            }
        });
        // On a failed handshake, kill the process: its reader task keeps the client alive.
        let handshake = async {
            client.initialize().await?;
            client.new_session(ws.root()).await
        };
        let acp_session = match handshake.await {
            Ok(s) => s,
            Err(err) => {
                client.kill().await;
                return Err(err.to_string());
            }
        };
        running.insert(session_id.clone(), Running { client, acp_session, chan });
    }
    let r = running.get(&session_id).expect("inserted above");
    *r.chan.lock().unwrap() = Some(on_event);
    let (client, acp_session) = (r.client.clone(), r.acp_session.clone());
    drop(running); // do not hold the lock during the turn: cancel needs it

    let stop = client.prompt(&acp_session, &text).await.map_err(e)?;
    if git::is_tracked(ws.root()) {
        if let Ok(ch) = git::changes(ws.root()) {
            let (a, d) = ch.iter().fold((0, 0), |(a, d), c| (a + c.added as i64, d + c.deleted as i64));
            let _ = state.store.update(&session_id, None, None, Some((a, d)));
        }
    }
    Ok(stop)
}

#[tauri::command]
async fn cancel_prompt(session_id: String, state: State<'_, AppState>) -> Res<()> {
    let running = state.running.lock().await;
    if let Some(r) = running.get(&session_id) {
        r.client.cancel(&r.acp_session).await.map_err(e)?;
    }
    Ok(())
}

#[tauri::command]
async fn stop_agent(session_id: String, state: State<'_, AppState>) -> Res<()> {
    if let Some(r) = state.running.lock().await.remove(&session_id) {
        r.client.kill().await;
    }
    Ok(())
}

#[tauri::command]
async fn answer_permission(request_id: String, option_id: Option<String>, state: State<'_, AppState>) -> Res<bool> {
    Ok(state.perms.answer(&request_id, option_id).await)
}

// ---------- Oddity ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OddityStatus {
    key_prefix: Option<String>,
}

#[tauri::command]
fn oddity_status() -> OddityStatus {
    OddityStatus { key_prefix: oddity_key().map(|k| format!("{}…", k.chars().take(8).collect::<String>())) }
}

#[tauri::command]
fn set_oddity_key(key: String) -> Res<()> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(e)?;
    if key.trim().is_empty() {
        let _ = entry.delete_credential();
        return Ok(());
    }
    if !key.starts_with("odd_") {
        return Err("only odd_… gateway keys are stored here; provider keys stay on the Oddity server".into());
    }
    entry.set_password(key.trim()).map_err(e)
}

#[tauri::command]
async fn oddity_models(base_url: String) -> Res<Vec<String>> {
    let key = oddity_key().ok_or("set your odd_… key first")?;
    let v: Value = reqwest::Client::new()
        .get(format!("{}/models", base_url.trim_end_matches('/')))
        .bearer_auth(key)
        .send()
        .await
        .map_err(e)?
        .error_for_status()
        .map_err(e)?
        .json()
        .await
        .map_err(e)?;
    Ok(v["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect()).unwrap_or_default())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let agents_file = dir.join("agents.json");
            if !agents_file.exists() {
                std::fs::write(&agents_file, serde_json::to_string_pretty(&default_agents())?)?;
            }
            let agents: Vec<AgentConfig> = serde_json::from_str(&std::fs::read_to_string(&agents_file)?).unwrap_or_else(|_| default_agents());
            app.manage(AppState {
                ws: Mutex::new(None),
                store: Store::open(dir.join("psi.db"))?,
                perms: PermissionHub::default(),
                policy: Arc::new(Policy::default()),
                agents,
                running: tokio::sync::Mutex::new(HashMap::new()),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_workspace,
            tree,
            read_file,
            save_file,
            rename_path,
            delete_path,
            open_in,
            track_changes,
            changes,
            file_diff,
            revert_file,
            git_log,
            git_refs,
            git_status,
            git_commit_detail,
            git_commit_diff,
            list_agents,
            list_sessions,
            create_session,
            update_session,
            session_messages,
            save_message,
            set_policy,
            agent_prompt,
            cancel_prompt,
            stop_agent,
            answer_permission,
            oddity_status,
            set_oddity_key,
            oddity_models
        ])
        .run(tauri::generate_context!())
        .expect("error while running psi-desktop");
}
