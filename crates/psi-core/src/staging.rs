//! Staging: an agent's writes wait here until the user approves them.
//! `fs/write_text_file` in Ask mode lands in a [`Staging`] map, never on disk; the
//! review card shows the staged diff; only [`Staging::approve`] writes the files,
//! each one through the context guard again (a folder may have become read-only).

use crate::git::{text_diff, DiffLine};
use crate::workspace::{slash, MultiRoot};
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;

/// One staged file: what was on disk when the agent first wrote it, and its latest text.
#[derive(Debug, Clone)]
struct Staged {
    root: String,
    rel: String,
    /// `None` when the file did not exist yet.
    before: Option<String>,
    after: String,
}

/// A staged file as the review card and the live panel show it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StagedFile {
    /// Absolute path with `/`, the file's id everywhere in the UI.
    pub path: String,
    pub root: String,
    pub rel: String,
    /// "A" new file, "M" changed.
    pub status: String,
    pub added: usize,
    pub deleted: usize,
}

/// The staged writes of one agent session, keyed by absolute path.
#[derive(Debug, Default)]
pub struct Staging {
    files: Mutex<BTreeMap<String, Staged>>,
    /// Paths psi saved during the current turn (approved or auto-approved), so
    /// the after-turn comparison does not list them as written outside review.
    saved: Mutex<HashSet<String>>,
}

impl Staging {
    fn files(&self) -> Result<std::sync::MutexGuard<'_, BTreeMap<String, Staged>>> {
        self.files.lock().map_err(|_| anyhow!("the staging area is unavailable; restart psi pencil"))
    }

    /// Stage a write. The path is checked now (inside an included, writable folder,
    /// never `.env*` or `.git`), so a refused write fails at once, not at approval.
    pub fn stage(&self, roots: &MultiRoot, path: &str, content: &str) -> Result<StagedFile> {
        let r = roots.guard_write(path)?;
        let key = slash(&r.abs);
        let mut files = self.files()?;
        let entry = files.entry(key.clone()).or_insert_with(|| Staged {
            root: r.root.clone(),
            rel: r.rel.clone(),
            before: std::fs::read_to_string(&r.abs).ok(),
            after: String::new(),
        });
        entry.after = content.to_string();
        Ok(view(&key, entry))
    }

    /// The staged text of a file, so an agent reading back its own edit sees it.
    pub fn read(&self, roots: &MultiRoot, path: &str) -> Option<String> {
        let key = slash(&roots.guard(path).ok()?.abs);
        self.files().ok()?.get(&key).map(|s| s.after.clone())
    }

    /// A write psi made itself (Auto-approve), not through `approve`.
    pub fn mark_saved(&self, path: &str) {
        if let Ok(mut s) = self.saved.lock() {
            s.insert(path.to_string());
        }
    }
    pub fn saved(&self) -> HashSet<String> {
        self.saved.lock().map(|s| s.clone()).unwrap_or_default()
    }
    pub fn clear_saved(&self) {
        if let Ok(mut s) = self.saved.lock() {
            s.clear();
        }
    }

    pub fn is_empty(&self) -> bool {
        self.files().map(|f| f.is_empty()).unwrap_or(true)
    }

    pub fn list(&self) -> Result<Vec<StagedFile>> {
        Ok(self.files()?.iter().map(|(k, s)| view(k, s)).collect())
    }

    /// The staged diff of one file.
    pub fn diff(&self, path: &str) -> Result<Vec<DiffLine>> {
        let files = self.files()?;
        let s = files.get(path).ok_or_else(|| anyhow!("{path} is not staged"))?;
        text_diff(s.before.as_deref().unwrap_or(""), &s.after)
    }

    /// Write the staged files (all, or only `paths`) through the guard and take them
    /// out of staging. A file the guard refuses stays staged and its error is returned.
    pub fn approve(&self, roots: &MultiRoot, paths: Option<&[String]>) -> Result<Vec<String>> {
        let mut files = self.files()?;
        let keys: Vec<String> = files.keys().filter(|k| paths.is_none_or(|p| p.contains(k))).cloned().collect();
        let mut saved = Vec::new();
        for key in keys {
            let Some(s) = files.get(&key) else { continue };
            roots.write(&key, &s.after).map_err(|e| anyhow!("{} was not saved: {e}", s.rel))?;
            files.remove(&key);
            self.mark_saved(&key);
            saved.push(key);
        }
        Ok(saved)
    }

    /// Throw staged files away (all, or only `paths`). Nothing on disk changes.
    pub fn discard(&self, paths: Option<&[String]>) -> Result<usize> {
        let mut files = self.files()?;
        let before = files.len();
        files.retain(|k, _| paths.is_some_and(|p| !p.contains(k)));
        Ok(before - files.len())
    }
}

fn view(key: &str, s: &Staged) -> StagedFile {
    let lines = text_diff(s.before.as_deref().unwrap_or(""), &s.after).unwrap_or_default();
    StagedFile {
        path: key.to_string(),
        root: s.root.clone(),
        rel: s.rel.clone(),
        status: if s.before.is_some() { "M" } else { "A" }.into(),
        added: lines.iter().filter(|l| l.kind == '+').count(),
        deleted: lines.iter().filter(|l| l.kind == '-').count(),
    }
}

#[cfg(test)]
mod tests;
