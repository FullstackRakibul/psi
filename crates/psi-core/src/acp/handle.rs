//! What psi answers when the agent asks: file reads and writes (through the
//! context guard) and permission requests (through the policy and the UI).

use super::{review, AcpClient, AcpEvent};
use crate::workspace::{slash, MultiRoot, SharedRoots};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::Ordering;
use tokio::sync::mpsc;

/// Read the shared context. A poisoned lock means a panic elsewhere: refuse, never guess.
pub(crate) fn lock(roots: &SharedRoots) -> Result<std::sync::RwLockReadGuard<'_, MultiRoot>> {
    roots.read().map_err(|_| anyhow!("the folder list is unavailable; restart psi pencil"))
}

pub(super) async fn handle(me: &AcpClient, roots: &SharedRoots, ev: &mpsc::UnboundedSender<AcpEvent>, method: &str, params: Value) -> Result<Value> {
    let path = params["path"].as_str().unwrap_or_default().to_string();
    // Events carry the absolute path with `/`, the id the UI uses for a file.
    let shown = slash(Path::new(&path));
    let refuse = |reason: String| {
        let _ = ev.send(AcpEvent::Refused { path: shown.clone(), reason: reason.clone() });
        anyhow!(reason)
    };
    match method {
        "fs/read_text_file" => {
            // An agent reading back its own staged edit sees the staged text.
            let read = lock(roots).and_then(|m| {
                let text = match me.staging.read(&m, &path) {
                    Some(t) => t,
                    None => m.read(&path)?,
                };
                Ok((text, m.guard(&path).map(|r| slash(&r.abs))))
            });
            let (mut text, abs) = read.map_err(|e| refuse(e.to_string()))?;
            if let Some(line) = params["line"].as_u64() {
                let limit = params["limit"].as_u64().map(|l| l as usize).unwrap_or(usize::MAX);
                text = text.lines().skip(line.max(1) as usize - 1).take(limit).collect::<Vec<_>>().join("\n");
            }
            let _ = ev.send(AcpEvent::FileRead { path: abs.unwrap_or(shown.clone()) });
            Ok(json!({ "content": text }))
        }
        "fs/write_text_file" => {
            if me.policy.read_only.load(Ordering::Relaxed) {
                return Err(refuse("read-only mode: writes are refused".into()));
            }
            let content = params["content"].as_str().unwrap_or_default();
            // Auto-approve: straight to disk, through the guard.
            if me.policy.auto_approve.load(Ordering::Relaxed) {
                let r = lock(roots).and_then(|m| m.write(&path, content)).map_err(|e| refuse(e.to_string()))?;
                me.staging.mark_saved(&slash(&r.abs));
                me.review.wrote_this_turn.store(true, Ordering::Relaxed);
                let _ = ev.send(AcpEvent::FileWritten { path: slash(&r.abs) });
                return Ok(Value::Null);
            }
            // No decision covers this write and the agent has not earned "writes
            // through psi": it approves its own edits, so only git-tracked folders.
            if !me.review.decided() && !me.review.trusted.load(Ordering::Relaxed) {
                lock(roots).and_then(|m| review::check_undecided_write(&m, &path)).map_err(|e| refuse(e.to_string()))?;
                if !me.review.self_approves.swap(true, Ordering::Relaxed) {
                    let _ = ev.send(AcpEvent::SelfApproves);
                }
            }
            // Review writes: the write waits in staging until the user approves it.
            let file = lock(roots).and_then(|m| me.staging.stage(&m, &path, content)).map_err(|e| refuse(e.to_string()))?;
            me.review.wrote_this_turn.store(true, Ordering::Relaxed);
            let _ = ev.send(AcpEvent::FileStaged { file });
            Ok(Value::Null)
        }
        "session/request_permission" => {
            if me.policy.read_only.load(Ordering::Relaxed) {
                return Ok(json!({ "outcome": review::outcome(&params["options"], &["reject"]) }));
            }
            let chat = me.review.approved_chat.load(Ordering::Relaxed);
            // An agent that has earned "writes through psi" edits only into staging: no
            // card now, the staged review decides. Other kinds (commands, fetches) still ask.
            let staged_edit = me.review.trusted.load(Ordering::Relaxed) && params["toolCall"]["kind"] == "edit";
            if staged_edit {
                let out = review::outcome(&params["options"], &["allow_once", "allow"]);
                if out["outcome"] == "selected" {
                    return Ok(json!({ "outcome": out }));
                }
            }
            if chat || me.policy.auto_approve.load(Ordering::Relaxed) {
                let out = review::outcome(&params["options"], if chat { &["allow_always", "allow"] } else { &["allow_once", "allow"] });
                if out["outcome"] == "selected" {
                    me.review.approved_turn.store(true, Ordering::Relaxed);
                    return Ok(json!({ "outcome": out }));
                }
            }
            let (request_id, rx) = me.perms.register(params["options"].clone(), me.review.clone()).await;
            let _ = ev.send(AcpEvent::Permission { request_id, params });
            let outcome = rx.await.unwrap_or_else(|_| json!({ "outcome": "cancelled" }));
            Ok(json!({ "outcome": outcome }))
        }
        other => bail!("method not supported by psi pencil: {other}"),
    }
}
