//! Review: every agent edit follows a decision. In Ask mode the user answers a
//! review card (Approve, Approve for this chat, Request changes, Deny); in
//! Auto-approve the policy answers; in Read only every write is refused.
//! An agent that writes without asking "approves its own edits": it is flagged
//! once and may write only inside git repositories, so Revert always works.

use crate::workspace::MultiRoot;
use anyhow::{bail, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::{oneshot, Mutex};

/// The user's answer on a review card.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Decision {
    Approve,
    /// Approve, and approve every later request in this chat without asking.
    ApproveChat,
    /// Refuse; the user's note goes to the agent as the next message.
    RequestChanges,
    Deny,
}

/// Per-chat review state, shared by the agent's client and its open cards.
#[derive(Debug, Default)]
pub struct ReviewState {
    /// An allow was chosen during the current turn.
    pub approved_turn: AtomicBool,
    /// "Approve for this chat" was chosen.
    pub approved_chat: AtomicBool,
    /// Set the first time the agent writes without a decision.
    pub self_approves: AtomicBool,
    /// The agent wrote through psi (`fs/write_text_file`) during this turn.
    pub wrote_this_turn: AtomicBool,
    /// "Writes through psi": earned after a turn in which the agent wrote through
    /// psi and changed nothing outside it; lost when it writes outside again.
    /// Until then every edit request shows its card.
    pub trusted: AtomicBool,
}

impl ReviewState {
    /// Called when a new prompt starts: a past approval does not cover new edits.
    pub fn new_turn(&self) {
        self.approved_turn.store(false, Ordering::Relaxed);
        self.wrote_this_turn.store(false, Ordering::Relaxed);
    }
    pub fn decided(&self) -> bool {
        self.approved_turn.load(Ordering::Relaxed) || self.approved_chat.load(Ordering::Relaxed)
    }
}

struct Open {
    tx: oneshot::Sender<Value>,
    options: Value,
    state: Arc<ReviewState>,
}

/// Open review cards, keyed by a request id the UI sends back.
#[derive(Clone, Default)]
pub struct PermissionHub {
    open: Arc<Mutex<HashMap<String, Open>>>,
    next: Arc<AtomicU64>,
}

impl PermissionHub {
    pub(super) async fn register(&self, options: Value, state: Arc<ReviewState>) -> (String, oneshot::Receiver<Value>) {
        let id = format!("perm-{}", self.next.fetch_add(1, Ordering::Relaxed));
        let (tx, rx) = oneshot::channel();
        self.open.lock().await.insert(id.clone(), Open { tx, options, state });
        (id, rx)
    }

    /// Answer a card with one of the options the agent offered. False when the card is gone.
    pub async fn decide(&self, request_id: &str, decision: Decision) -> bool {
        let Some(open) = self.open.lock().await.remove(request_id) else { return false };
        let kinds: &[&str] = match decision {
            Decision::Approve => &["allow_once", "allow"],
            Decision::ApproveChat => &["allow_always", "allow"],
            Decision::RequestChanges | Decision::Deny => &["reject_once", "reject"],
        };
        let allow = matches!(decision, Decision::Approve | Decision::ApproveChat);
        if allow {
            open.state.approved_turn.store(true, Ordering::Relaxed);
        }
        if decision == Decision::ApproveChat {
            open.state.approved_chat.store(true, Ordering::Relaxed);
        }
        open.tx.send(outcome(&open.options, kinds)).is_ok()
    }

    /// Close a card without an answer (the user dismissed it).
    pub async fn cancel(&self, request_id: &str) -> bool {
        match self.open.lock().await.remove(request_id) {
            Some(open) => open.tx.send(json!({ "outcome": "cancelled" })).is_ok(),
            None => false,
        }
    }
}

/// The first offered option whose kind starts with one of `kinds`, else "cancelled".
pub(super) fn outcome(options: &Value, kinds: &[&str]) -> Value {
    let list = options.as_array().map(Vec::as_slice).unwrap_or_default();
    kinds
        .iter()
        .find_map(|k| list.iter().find(|o| o["kind"].as_str().is_some_and(|x| x.starts_with(k))))
        .and_then(|o| o["optionId"].as_str())
        .map(|id| json!({ "outcome": "selected", "optionId": id }))
        .unwrap_or_else(|| json!({ "outcome": "cancelled" }))
}

/// Inside a git repository, so every change can be reverted.
pub fn in_git_repo(path: &Path) -> bool {
    git2::Repository::discover(path).is_ok()
}

/// A write that no decision covers, by an agent that has not earned "writes
/// through psi": allowed only inside a git repository, so Revert always works.
pub(super) fn check_undecided_write(roots: &MultiRoot, path: &str) -> Result<()> {
    let r = roots.guard_write(path)?;
    let root = roots.root(&r.root)?;
    if !in_git_repo(&root.info.path) {
        bail!(
            "this agent approves its own edits, so it may write only in git-tracked folders (Revert must always work); \"{}\" is not a git repository",
            root.info.label
        );
    }
    Ok(())
}

/// Agents known to approve their own edits start only when every included
/// folder is a git repository.
pub fn check_self_approver(roots: &MultiRoot, agent: &str) -> Result<()> {
    if let Some(r) = roots.included().find(|r| !in_git_repo(&r.info.path)) {
        bail!("{agent} approves its own edits, so it runs only in git-tracked folders; track \"{}\" first or exclude it", r.info.label);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Value {
        json!([
            { "optionId": "a1", "kind": "allow_once", "name": "Allow" },
            { "optionId": "a2", "kind": "allow_always", "name": "Always" },
            { "optionId": "r1", "kind": "reject_once", "name": "Reject" }
        ])
    }

    #[tokio::test]
    async fn decisions_pick_the_offered_option_and_remember_the_chat() {
        let hub = PermissionHub::default();
        let state = Arc::new(ReviewState::default());
        for (d, want) in [(Decision::Deny, "r1"), (Decision::RequestChanges, "r1"), (Decision::Approve, "a1"), (Decision::ApproveChat, "a2")] {
            let (id, rx) = hub.register(opts(), state.clone()).await;
            assert!(hub.decide(&id, d).await);
            assert_eq!(rx.await.unwrap()["optionId"], want, "{d:?}");
            assert!(!hub.decide(&id, d).await, "a card is answered once");
        }
        assert!(state.approved_chat.load(Ordering::Relaxed));
        state.new_turn();
        assert!(state.decided(), "approve for this chat outlives the turn");
        let only = Arc::new(ReviewState::default());
        let (id, rx) = hub.register(json!([{ "optionId": "x", "kind": "allow_once" }]), only.clone()).await;
        hub.decide(&id, Decision::Approve).await;
        assert_eq!(rx.await.unwrap()["optionId"], "x");
        assert!(only.decided());
        only.new_turn();
        assert!(!only.decided(), "approve covers one turn");
        assert_eq!(outcome(&json!([]), &["reject"])["outcome"], "cancelled");
    }

    #[test]
    fn self_approvers_need_git_repos() {
        let plain = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        git2::Repository::init(repo.path()).unwrap();
        let (mut m, _) = MultiRoot::from_infos(vec![]);
        m.add(plain.path(), "plain").unwrap();
        m.add(repo.path(), "repo").unwrap();
        assert!(check_undecided_write(&m, &repo.path().join("a.txt").to_string_lossy()).is_ok());
        let why = check_undecided_write(&m, &plain.path().join("a.txt").to_string_lossy()).unwrap_err().to_string();
        assert!(why.contains("approves its own edits"), "{why}");
        let err = check_self_approver(&m, "Copilot").unwrap_err().to_string();
        assert!(err.contains("approves its own edits"), "{err}");
        let (mut only, _) = MultiRoot::from_infos(vec![]);
        only.add(repo.path(), "repo").unwrap();
        assert!(check_self_approver(&only, "Copilot").is_ok());
    }
}
