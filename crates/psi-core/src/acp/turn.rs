//! One prompt turn, watched: psi snapshots the included folders before the turn
//! and compares after it, so a file the agent changed with its own tools shows
//! on the review card as "Written outside review". An agent earns "writes
//! through psi" only after a turn in which it wrote through psi and nothing
//! changed outside it.

use super::{AcpClient, AcpEvent};
use crate::snapshot::Snapshot;
use anyhow::Result;
use serde_json::json;
use std::sync::atomic::Ordering;

impl AcpClient {
    /// Resolves when the turn ends; updates stream as [`AcpEvent::Update`] meanwhile.
    pub async fn prompt(&self, session_id: &str, text: &str) -> Result<String> {
        self.review.new_turn();
        self.staging.clear_saved();
        let before = self.snapshot().await;
        let r = self
            .request("session/prompt", json!({ "sessionId": session_id, "prompt": [{ "type": "text", "text": text }] }))
            .await;
        if let Some(before) = before {
            self.after_turn(before).await;
        }
        Ok(r?["stopReason"].as_str().unwrap_or("end_turn").to_string())
    }

    /// True once the agent has shown that it writes only through psi.
    pub fn writes_through_psi(&self) -> bool {
        self.review.trusted.load(Ordering::Relaxed)
    }

    async fn snapshot(&self) -> Option<Snapshot> {
        let roots = self.roots.clone();
        tokio::task::spawn_blocking(move || roots.read().ok().map(|m| Snapshot::take(&m))).await.ok().flatten()
    }

    async fn after_turn(&self, before: Snapshot) {
        let Some(after) = self.snapshot().await else { return };
        let rows = before.compare(&after, &self.staging.saved());
        if rows.is_empty() {
            if self.review.wrote_this_turn.load(Ordering::Relaxed) {
                self.review.trusted.store(true, Ordering::Relaxed);
            }
            return;
        }
        self.review.trusted.store(false, Ordering::Relaxed);
        let files = rows.iter().map(|(f, _)| f.clone()).collect();
        let _ = self.outside.add(rows);
        let _ = self.events.send(AcpEvent::WrittenOutside { files });
    }
}
