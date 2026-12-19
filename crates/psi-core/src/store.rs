//! Sessions and their messages, in one SQLite file in the app data folder.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;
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
               role TEXT NOT NULL, body TEXT NOT NULL, created INTEGER NOT NULL);",
        )?;
        Ok(Self { db: Mutex::new(db) })
    }

    pub fn create(&self, project: &str, title: &str, agent: &str) -> Result<Session> {
        // Millisecond time alone collides when a team creates several sessions at once.
        static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let t = now();
        let id = format!("s{t:x}-{:x}", SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        self.db.lock().unwrap().execute(
            "INSERT INTO sessions(id, project, title, agent, created, updated) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![id, project, title, agent, t],
        )?;
        Ok(self.get(&id)?.expect("just inserted"))
    }

    pub fn get(&self, id: &str) -> Result<Option<Session>> {
        Ok(self
            .db
            .lock()
            .unwrap()
            .query_row(&format!("SELECT {COLS} FROM sessions WHERE id = ?1"), [id], row)
            .optional()?)
    }

    pub fn list(&self) -> Result<Vec<Session>> {
        let db = self.db.lock().unwrap();
        let mut st = db.prepare(&format!("SELECT {COLS} FROM sessions ORDER BY updated DESC"))?;
        let out = st.query_map([], row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(out)
    }

    pub fn update(&self, id: &str, title: Option<&str>, status: Option<&str>, stats: Option<(i64, i64)>) -> Result<()> {
        let db = self.db.lock().unwrap();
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
        self.db.lock().unwrap().execute(
            "INSERT INTO messages(session_id, role, body, created) VALUES (?1, ?2, ?3, ?4)",
            params![session_id, role, body.to_string(), now()],
        )?;
        Ok(())
    }

    pub fn messages(&self, session_id: &str) -> Result<Vec<(String, Value)>> {
        let db = self.db.lock().unwrap();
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
}
