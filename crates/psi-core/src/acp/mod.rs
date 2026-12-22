//! Client side of the Agent Client Protocol (ACP): newline-delimited JSON-RPC 2.0
//! over an agent's stdin/stdout. psi pencil is the *client*: it sends prompts,
//! and answers the agent's file reads, file writes and permission requests.
//!
//! Agents that speak ACP: `agent acp` (pandulipi), Claude Code through an ACP
//! adapter, Gemini CLI, and others. Each one is configured by command + args.

use crate::snapshot::{Outside, OutsideFile};
use crate::staging::{StagedFile, Staging};
use crate::workspace::SharedRoots;
use anyhow::{anyhow, bail, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use std::collections::HashMap;
use tokio::sync::{mpsc, oneshot, Mutex};

/// What the UI receives while an agent works. Sent to Vue over a Tauri Channel.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AcpEvent {
    /// `session/update`: message chunks, thoughts, tool calls, plans.
    Update { session_id: String, update: Value },
    /// The agent wants approval. Answer with [`PermissionHub::answer`].
    Permission { request_id: String, params: Value },
    FileRead { path: String },
    FileWritten { path: String },
    /// A write waiting in staging for the user's review (Ask mode).
    FileStaged { file: StagedFile },
    /// A read or write that the guard or the permission mode refused.
    Refused { path: String, reason: String },
    /// Sent once per chat: the agent wrote without asking. Until it has earned
    /// "writes through psi", such writes are allowed only in git-tracked folders.
    SelfApproves,
    /// After a turn: files the agent changed with its own tools, not through psi.
    WrittenOutside { files: Vec<OutsideFile> },
    /// The agent needs its own sign-in. `methods` are ACP auth methods
    /// (`id`, `name`, `description`); answer with `agent_sign_in`.
    SignIn { methods: Value },
    Stderr { line: String },
    Exited,
}

/// The user's permission mode, shared with the running agent.
#[derive(Debug, Default)]
pub struct Policy {
    /// "Read only": every write and every edit permission is refused.
    pub read_only: AtomicBool,
    /// "Auto-approve edits": permission requests are answered "allow once" and
    /// writes go straight to disk. Otherwise writes wait in staging.
    pub auto_approve: AtomicBool,
}

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<std::result::Result<Value, Value>>>>>;

pub struct AcpClient {
    stdin: Mutex<ChildStdin>,
    pending: Pending,
    next_id: AtomicU64,
    child: Mutex<Child>,
    pub policy: Arc<Policy>,
    perms: PermissionHub,
    /// This chat's approvals, and whether the agent approves its own edits.
    pub review: Arc<ReviewState>,
    /// Writes waiting for approval (Review writes mode).
    pub staging: Arc<Staging>,
    /// Files changed during a turn without coming through psi.
    pub outside: Arc<Outside>,
    roots: SharedRoots,
    events: mpsc::UnboundedSender<AcpEvent>,
}

pub struct AgentCommand<'a> {
    pub program: &'a str,
    pub args: &'a [String],
    /// Extra environment, for example `ODDITY_API_KEY` read from the OS keychain.
    pub env: &'a [(String, String)],
}

impl AcpClient {
    pub async fn spawn(
        cmd: AgentCommand<'_>,
        roots: SharedRoots,
        events: mpsc::UnboundedSender<AcpEvent>,
        perms: PermissionHub,
        policy: Arc<Policy>,
    ) -> Result<Arc<Self>> {
        let cwd = lock(&roots)?.primary().map(|r| r.info.path.clone()).ok_or_else(|| anyhow!("include at least one folder in the context first"))?;
        let mut c = Command::new(cmd.program);
        c.args(cmd.args)
            .current_dir(&cwd)
            .envs(cmd.env.iter().cloned())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashes on Windows
        let mut child = c.spawn().map_err(|e| anyhow!("cannot start `{}`: {e}", cmd.program))?;
        let stdin = child.stdin.take().ok_or_else(|| anyhow!("no stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| anyhow!("no stdout"))?;
        let stderr = child.stderr.take().ok_or_else(|| anyhow!("no stderr"))?;

        let me = Arc::new(Self {
            stdin: Mutex::new(stdin),
            pending: Arc::default(),
            next_id: AtomicU64::new(1),
            child: Mutex::new(child),
            policy,
            perms,
            review: Arc::default(),
            staging: Arc::default(),
            outside: Arc::default(),
            roots: roots.clone(),
            events: events.clone(),
        });

        let ev = events.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = ev.send(AcpEvent::Stderr { line });
            }
        });
        tokio::spawn(read_loop(me.clone(), stdout, roots, events));
        Ok(me)
    }

    async fn send(&self, msg: Value) -> Result<()> {
        let mut line = serde_json::to_vec(&msg)?;
        line.push(b'\n');
        let mut s = self.stdin.lock().await;
        s.write_all(&line).await?;
        s.flush().await?;
        Ok(())
    }

    pub async fn request(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id, tx);
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).await?;
        match rx.await {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(e)) => Err(RpcError { code: e["code"].as_i64().unwrap_or(0), message: format!("{method} failed: {}", e["message"].as_str().unwrap_or("agent error")) }.into()),
            Err(_) => bail!("the agent stopped before answering {method}"),
        }
    }

    pub async fn notify(&self, method: &str, params: Value) -> Result<()> {
        self.send(json!({ "jsonrpc": "2.0", "method": method, "params": params })).await
    }

    pub async fn initialize(&self) -> Result<Value> {
        self.request(
            "initialize",
            json!({
                "protocolVersion": 1,
                "clientCapabilities": { "fs": { "readTextFile": true, "writeTextFile": true }, "terminal": false }
            }),
        )
        .await
    }

    /// The sign-in methods the agent offered in its `initialize` answer.
    pub fn auth_methods(init: &Value) -> Vec<Value> {
        init["authMethods"].as_array().cloned().unwrap_or_default()
    }

    /// Run one of the agent's own sign-in methods. The agent does the login
    /// (often in the browser); psi stores nothing.
    pub async fn authenticate(&self, method_id: &str) -> Result<()> {
        self.request("authenticate", json!({ "methodId": method_id })).await.map(|_| ())
    }

    /// True when the `initialize` answer advertises
    /// `agentCapabilities.sessionCapabilities.additionalDirectories`.
    pub fn supports_extra_dirs(init: &Value) -> bool {
        !init["agentCapabilities"]["sessionCapabilities"]["additionalDirectories"].is_null()
    }

    /// `extra` goes out as `additionalDirectories`, which ACP allows only when the
    /// agent advertised it: pass an empty slice otherwise.
    pub async fn new_session(&self, cwd: &Path, extra: &[PathBuf]) -> Result<String> {
        let mut params = json!({ "cwd": cwd, "mcpServers": [] });
        if !extra.is_empty() {
            params["additionalDirectories"] = json!(extra);
        }
        let r = self.request("session/new", params).await?;
        r["sessionId"].as_str().map(String::from).ok_or_else(|| anyhow!("agent returned no sessionId"))
    }

    pub async fn cancel(&self, session_id: &str) -> Result<()> {
        self.notify("session/cancel", json!({ "sessionId": session_id })).await
    }

    /// False once the agent process has exited (crashed, or was killed).
    pub async fn is_alive(&self) -> bool {
        matches!(self.child.lock().await.try_wait(), Ok(None))
    }

    pub async fn kill(&self) {
        let _ = self.child.lock().await.kill().await;
    }
}

async fn read_loop(me: Arc<AcpClient>, stdout: ChildStdout, roots: SharedRoots, ev: mpsc::UnboundedSender<AcpEvent>) {
    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let method = msg.get("method").and_then(Value::as_str).map(String::from);
        let id = msg.get("id").cloned();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        match (method, id) {
            // A request from the agent: answer it on its own task so streaming continues.
            (Some(method), Some(id)) => {
                let (me, roots, ev) = (me.clone(), roots.clone(), ev.clone());
                tokio::spawn(async move {
                    let out = match handle(&me, &roots, &ev, &method, params).await {
                        Ok(v) => json!({ "jsonrpc": "2.0", "id": id, "result": v }),
                        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32603, "message": e.to_string() } }),
                    };
                    let _ = me.send(out).await;
                });
            }
            (Some(method), None) if method == "session/update" => {
                let session_id = params["sessionId"].as_str().unwrap_or_default().to_string();
                let _ = ev.send(AcpEvent::Update { session_id, update: params["update"].clone() });
            }
            (None, Some(id)) => {
                if let Some(n) = id.as_u64() {
                    if let Some(tx) = me.pending.lock().await.remove(&n) {
                        let r = match msg.get("error") {
                            Some(e) => Err(e.clone()),
                            None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
                        };
                        let _ = tx.send(r);
                    }
                }
            }
            _ => {}
        }
    }
    me.pending.lock().await.clear(); // wakes every waiting request with an error
    let _ = ev.send(AcpEvent::Exited);
}

/// An error answer from the agent, with its JSON-RPC code.
#[derive(Debug, Clone)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RpcError {}

/// ACP's `auth_required`: the agent needs its own sign-in first.
pub const AUTH_REQUIRED: i64 = -32000;

/// True when `err` is the agent asking for its own sign-in.
pub fn needs_sign_in(err: &anyhow::Error) -> bool {
    err.downcast_ref::<RpcError>().is_some_and(|e| e.code == AUTH_REQUIRED)
}

mod handle;
mod review;
mod turn;
use handle::handle;
pub use review::{check_self_approver, in_git_repo, Decision, PermissionHub, ReviewState};
pub(crate) use handle::lock;
