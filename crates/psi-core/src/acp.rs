//! Client side of the Agent Client Protocol (ACP): newline-delimited JSON-RPC 2.0
//! over an agent's stdin/stdout. psi-desktop is the *client*: it sends prompts,
//! and answers the agent's file reads, file writes and permission requests.
//!
//! Agents that speak ACP: `agent acp` (pandulipi), Claude Code through an ACP
//! adapter, Gemini CLI, and others. Each one is configured by command + args.

use crate::workspace::Workspace;
use anyhow::{anyhow, bail, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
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
    /// A read or write that the guard or the permission mode refused.
    Refused { path: String, reason: String },
    Stderr { line: String },
    Exited,
}

/// The user's permission mode, shared with the running agent.
#[derive(Debug, Default)]
pub struct Policy {
    /// "Read only": every write and every edit permission is refused.
    pub read_only: AtomicBool,
    /// "Auto-approve edits": permission requests are answered "allow once" without asking.
    pub auto_approve: AtomicBool,
}

/// Open permission questions, keyed by a request id the UI sends back.
#[derive(Clone, Default)]
pub struct PermissionHub {
    open: Arc<Mutex<HashMap<String, oneshot::Sender<Value>>>>,
    next: Arc<AtomicU64>,
}

impl PermissionHub {
    async fn register(&self) -> (String, oneshot::Receiver<Value>) {
        let id = format!("perm-{}", self.next.fetch_add(1, Ordering::Relaxed));
        let (tx, rx) = oneshot::channel();
        self.open.lock().await.insert(id.clone(), tx);
        (id, rx)
    }

    /// `option_id` is one of the `optionId`s the agent offered; `None` cancels.
    pub async fn answer(&self, request_id: &str, option_id: Option<String>) -> bool {
        let outcome = match option_id {
            Some(id) => json!({ "outcome": "selected", "optionId": id }),
            None => json!({ "outcome": "cancelled" }),
        };
        match self.open.lock().await.remove(request_id) {
            Some(tx) => tx.send(outcome).is_ok(),
            None => false,
        }
    }
}

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<std::result::Result<Value, Value>>>>>;

pub struct AcpClient {
    stdin: Mutex<ChildStdin>,
    pending: Pending,
    next_id: AtomicU64,
    child: Mutex<Child>,
    pub policy: Arc<Policy>,
    perms: PermissionHub,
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
        ws: Workspace,
        events: mpsc::UnboundedSender<AcpEvent>,
        perms: PermissionHub,
        policy: Arc<Policy>,
    ) -> Result<Arc<Self>> {
        let mut c = Command::new(cmd.program);
        c.args(cmd.args)
            .current_dir(ws.root())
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
        });

        let ev = events.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = ev.send(AcpEvent::Stderr { line });
            }
        });
        tokio::spawn(read_loop(me.clone(), stdout, ws, events));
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
            Ok(Err(e)) => bail!("{method} failed: {}", e["message"].as_str().unwrap_or("agent error")),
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

    pub async fn new_session(&self, cwd: &Path) -> Result<String> {
        let r = self.request("session/new", json!({ "cwd": cwd, "mcpServers": [] })).await?;
        r["sessionId"].as_str().map(String::from).ok_or_else(|| anyhow!("agent returned no sessionId"))
    }

    /// Resolves when the turn ends; updates stream as [`AcpEvent::Update`] meanwhile.
    pub async fn prompt(&self, session_id: &str, text: &str) -> Result<String> {
        let r = self
            .request("session/prompt", json!({ "sessionId": session_id, "prompt": [{ "type": "text", "text": text }] }))
            .await?;
        Ok(r["stopReason"].as_str().unwrap_or("end_turn").to_string())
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

async fn read_loop(me: Arc<AcpClient>, stdout: ChildStdout, ws: Workspace, ev: mpsc::UnboundedSender<AcpEvent>) {
    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let method = msg.get("method").and_then(Value::as_str).map(String::from);
        let id = msg.get("id").cloned();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        match (method, id) {
            // A request from the agent: answer it on its own task so streaming continues.
            (Some(method), Some(id)) => {
                let (me, ws, ev) = (me.clone(), ws.clone(), ev.clone());
                tokio::spawn(async move {
                    let out = match handle(&me, &ws, &ev, &method, params).await {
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

fn pick(params: &Value, prefix: &str) -> Option<String> {
    params["options"]
        .as_array()?
        .iter()
        .find(|o| o["kind"].as_str().is_some_and(|k| k.starts_with(prefix)))
        .and_then(|o| o["optionId"].as_str().map(String::from))
}

async fn handle(me: &AcpClient, ws: &Workspace, ev: &mpsc::UnboundedSender<AcpEvent>, method: &str, params: Value) -> Result<Value> {
    let path = params["path"].as_str().unwrap_or_default().to_string();
    let rel = |p: &str| ws.guard(p).map(|a| ws.rel(&a)).unwrap_or_else(|_| p.to_string());
    let refuse = |reason: String| {
        let _ = ev.send(AcpEvent::Refused { path: rel(&path), reason: reason.clone() });
        anyhow!(reason)
    };
    match method {
        "fs/read_text_file" => {
            let mut text = ws.read(&path).map_err(|e| refuse(e.to_string()))?;
            if let Some(line) = params["line"].as_u64() {
                let limit = params["limit"].as_u64().map(|l| l as usize).unwrap_or(usize::MAX);
                text = text.lines().skip(line.max(1) as usize - 1).take(limit).collect::<Vec<_>>().join("\n");
            }
            let _ = ev.send(AcpEvent::FileRead { path: rel(&path) });
            Ok(json!({ "content": text }))
        }
        "fs/write_text_file" => {
            if me.policy.read_only.load(Ordering::Relaxed) {
                return Err(refuse("read-only mode: writes are refused".into()));
            }
            ws.write(&path, params["content"].as_str().unwrap_or_default()).map_err(|e| refuse(e.to_string()))?;
            let _ = ev.send(AcpEvent::FileWritten { path: rel(&path) });
            Ok(Value::Null)
        }
        "session/request_permission" => {
            if me.policy.read_only.load(Ordering::Relaxed) {
                let outcome = match pick(&params, "reject") {
                    Some(id) => json!({ "outcome": "selected", "optionId": id }),
                    None => json!({ "outcome": "cancelled" }),
                };
                return Ok(json!({ "outcome": outcome }));
            }
            if me.policy.auto_approve.load(Ordering::Relaxed) {
                if let Some(id) = pick(&params, "allow_once").or_else(|| pick(&params, "allow")) {
                    return Ok(json!({ "outcome": { "outcome": "selected", "optionId": id } }));
                }
            }
            let (request_id, rx) = me.perms.register().await;
            let _ = ev.send(AcpEvent::Permission { request_id, params });
            let outcome = rx.await.unwrap_or_else(|_| json!({ "outcome": "cancelled" }));
            Ok(json!({ "outcome": outcome }))
        }
        other => bail!("method not supported by psi-desktop: {other}"),
    }
}
