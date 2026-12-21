//! Sessions, their messages and each workspace's folders, in one SQLite file in
//! the app data folder.

use crate::workspace::RootInfo;
use anyhow::{anyhow, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub project: String,
    pub title: String,
    pub agent: String,
    /// "active" or "done".
    pub status: String,
    pub created: i64,
    pub updated: i64,
    pub added: i64,
    pub deleted: i64,
}

pub struct Store {
    db: Mutex<Connection>,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

const COLS: &str = "id, project, title, agent, status, created, updated, added, deleted";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Session> {
    Ok(Session {
        id: r.get(0)?,
        project: r.get(1)?,
        title: r.get(2)?,
        agent: r.get(3)?,
        status: r.get(4)?,
        created: r.get(5)?,
        updated: r.get(6)?,
        added: r.get(7)?,
        deleted: r.get(8)?,
    })
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::with(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::with(Connection::open_in_memory()?)
    }

    fn with(db: Connection) -> Result<Self> {
        db.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS sessions(
               id TEXT PRIMARY KEY, project TEXT NOT NULL, title TEXT NOT NULL, agent TEXT NOT NULL,
               status TEXT NOT NULL DEFAULT 'active', created INTEGER NOT NULL, updated INTEGER NOT NULL,
               added INTEGER NOT NULL DEFAULT 0, deleted INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE IF NOT EXISTS messages(
               id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
               role TEXT NOT NULL, body TEXT NOT NULL, created INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS roots(
               workspace TEXT NOT NULL, pos INTEGER NOT NULL, id TEXT NOT NULL, path TEXT NOT NULL, label TEXT NOT NULL,
               role TEXT NOT NULL, included INTEGER NOT NULL, read_only INTEGER NOT NULL, PRIMARY KEY(workspace, id));",
        )?;
        Ok(Self { db: Mutex::new(db) })
    }

    /// The connection. A poisoned lock means a panic elsewhere: report it, do not unwrap.
    fn db(&self) -> Result<MutexGuard<'_, Connection>> {
        self.db.lock().map_err(|_| anyhow!("the session store is unavailable; restart psi-desktop"))
    }

    /// Replace the stored folder list of `workspace`, keeping their order.
    pub fn save_roots(&self, workspace: &str, roots: &[RootInfo]) -> Result<()> {
        let mut db = self.db()?;
        let tx = db.transaction()?;
        tx.execute("DELETE FROM roots WHERE workspace = ?1", [workspace])?;
        for (pos, r) in roots.iter().enumerate() {
            tx.execute(
                "INSERT INTO roots(workspace, pos, id, path, label, role, included, read_only) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![workspace, pos as i64, r.id, r.path.to_string_lossy(), r.label, r.role, r.included, r.read_only],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_roots(&self, workspace: &str) -> Result<Vec<RootInfo>> {
        let db = self.db()?;
        let mut st = db.prepare("SELECT id, path, label, role, included, read_only FROM roots WHERE workspace = ?1 ORDER BY pos")?;
        let out = st
            .query_map([workspace], |r| {
                Ok(RootInfo {
                    id: r.get(0)?,
                    path: r.get::<_, String>(1)?.into(),
                    label: r.get(2)?,
                    role: r.get(3)?,
                    included: r.get(4)?,
                    read_only: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(out)
    }

    pub fn create(&self, project: &str, title: &str, agent: &str) -> Result<Session> {
        // Millisecond time alone collides when a team creates several sessions at once.
        static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let t = now();
        let id = format!("s{t:x}-{:x}", SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        self.db()?.execute(
            "INSERT INTO sessions(id, project, title, agent, created, updated) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![id, project, title, agent, t],
        )?;
        self.get(&id)?.ok_or_else(|| anyhow!("session {id} was not saved"))
    }

    pub fn get(&self, id: &str) -> Result<Option<Session>> {
        Ok(self
            .db()?
            .query_row(&format!("SELECT {COLS} FROM sessions WHERE id = ?1"), [id], row)
            .optional()?)
    }

    pub fn list(&self) -> Result<Vec<Session>> {
        let db = self.db()?;
        let mut st = db.prepare(&format!("SELECT {COLS} FROM sessions ORDER BY updated DESC"))?;
        let out = st.query_map([], row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(out)
    }

    pub fn update(&self, id: &str, title: Option<&str>, status: Option<&str>, stats: Option<(i64, i64)>) -> Result<()> {
        let db = self.db()?;
        if let Some(t) = title {
            db.execute("UPDATE sessions SET title = ?2 WHERE id = ?1", params![id, t])?;
        }
        if let Some(s) = status {
            db.execute("UPDATE sessions SET status = ?2 WHERE id = ?1", params![id, s])?;
        }
        if let Some((a, d)) = stats {
            db.execute("UPDATE sessions SET added = ?2, deleted = ?3 WHERE id = ?1", params![id, a, d])?;
        }
        db.execute("UPDATE sessions SET updated = ?2 WHERE id = ?1", params![id, now()])?;
        Ok(())
    }

    pub fn add_message(&self, session_id: &str, role: &str, body: &Value) -> Result<()> {
        self.db()?.execute(
            "INSERT INTO messages(session_id, role, body, created) VALUES (?1, ?2, ?3, ?4)",
            params![session_id, role, body.to_string(), now()],
        )?;
        Ok(())
    }

    pub fn messages(&self, session_id: &str) -> Result<Vec<(String, Value)>> {
        let db = self.db()?;
        let mut st = db.prepare("SELECT role, body FROM messages WHERE session_id = ?1 ORDER BY id")?;
        let rows = st
            .query_map([session_id], |r| {
                let body: String = r.get(1)?;
                Ok((r.get::<_, String>(0)?, serde_json::from_str(&body).unwrap_or(Value::Null)))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_round_trip() {
        let s = Store::in_memory().unwrap();
        let a = s.create("kotha", "New session", "pandulipi").unwrap();
        s.update(&a.id, Some("Update contact page"), None, Some((57, 9))).unwrap();
        s.add_message(&a.id, "user", &serde_json::json!({ "text": "hi" })).unwrap();
        let got = s.get(&a.id).unwrap().unwrap();
        assert_eq!((got.title.as_str(), got.added, got.deleted), ("Update contact page", 57, 9));
        assert_eq!(s.messages(&a.id).unwrap().len(), 1);
        assert_eq!(s.list().unwrap().len(), 1);
    }

    #[test]
    fn roots_round_trip_in_order() {
        let s = Store::in_memory().unwrap();
        let r = |id: &str, ro: bool| RootInfo { id: id.into(), path: format!("D:/alpha/{id}").into(), label: id.into(), role: "Backend".into(), included: !ro, read_only: ro };
        s.save_roots("default", &[r("b", true), r("a", false)]).unwrap();
        s.save_roots("other", &[r("x", false)]).unwrap();
        let got = s.load_roots("default").unwrap();
        assert_eq!(got, vec![r("b", true), r("a", false)]);
        s.save_roots("default", &[r("a", false)]).unwrap();
        assert_eq!(s.load_roots("default").unwrap().len(), 1);
        assert_eq!(s.load_roots("other").unwrap().len(), 1);
    }
}
