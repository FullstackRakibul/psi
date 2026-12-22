//! Writes outside review. An agent may edit files with its own tools instead of
//! `fs/write_text_file`. Before each turn psi takes a [`Snapshot`] of the included
//! folders (git status plus file times); after the turn [`Snapshot::compare`] lists
//! every file that changed without coming through psi (staging or Auto-approve).

use crate::git::is_tracked;
use crate::workspace::{slash, MultiRoot};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::SystemTime;

/// Files bigger than this are not kept for Revert (git can still restore them).
const KEEP_MAX: u64 = 1 << 20;

#[derive(Debug, Clone, PartialEq)]
struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
}

/// How a file looked before the turn, so Revert can put it back.
#[derive(Debug, Clone)]
pub enum Before {
    /// Did not exist: Revert deletes it.
    Absent,
    /// Clean in git: Revert checks it out from the last commit.
    Committed,
    /// Its exact bytes (it was already changed in git when the turn started).
    Bytes(Vec<u8>),
    /// Not tracked by git and not kept: Revert is not possible.
    Unknown,
}

/// A file changed during a turn without coming through psi.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OutsideFile {
    pub path: String,
    pub root: String,
    pub rel: String,
    /// "A" new, "M" changed, "D" deleted.
    pub status: String,
    /// False when psi has no way to restore it (a folder git does not track).
    pub revertable: bool,
}

#[derive(Debug, Default)]
pub struct Snapshot {
    files: HashMap<String, Stamp>,
    /// Root id and rel path of every file, for the result rows.
    place: HashMap<String, (String, String)>,
    /// Files git showed as changed before the turn, with their bytes.
    dirty: HashMap<String, Option<Vec<u8>>>,
    tracked_roots: HashSet<String>,
}

impl Snapshot {
    /// Walk the included folders (honouring `.gitignore`, skipping `.git`,
    /// `node_modules` and `target`) and keep the changed files' bytes.
    pub fn take(roots: &MultiRoot) -> Snapshot {
        let mut s = Snapshot::default();
        for r in roots.included() {
            let root = &r.info.path;
            let tracked = is_tracked(root);
            if tracked {
                s.tracked_roots.insert(r.info.id.clone());
            }
            for e in walk(root) {
                let abs = slash(e.path());
                let meta = e.metadata().ok();
                let stamp = Stamp { modified: meta.as_ref().and_then(|m| m.modified().ok()), len: meta.as_ref().map(|m| m.len()).unwrap_or(0) };
                s.place.insert(abs.clone(), (r.info.id.clone(), rel(root, e.path())));
                s.files.insert(abs, stamp);
            }
            if tracked {
                for c in crate::git::changes(root).unwrap_or_default() {
                    let p = root.join(&c.path);
                    let keep = std::fs::metadata(&p).ok().filter(|m| m.len() <= KEEP_MAX).and_then(|_| std::fs::read(&p).ok());
                    s.dirty.insert(slash(&p), keep);
                }
            }
        }
        s
    }

    /// Files that differ between `self` (before) and `after`, minus the ones psi
    /// wrote itself (`through_psi`, absolute paths with `/`).
    pub fn compare(&self, after: &Snapshot, through_psi: &HashSet<String>) -> Vec<(OutsideFile, Before)> {
        let mut out = Vec::new();
        for (abs, stamp) in &after.files {
            let status = match self.files.get(abs) {
                None => "A",
                Some(old) if old != stamp => "M",
                Some(_) => continue,
            };
            if let Some(row) = self.row(abs, status, after, through_psi) {
                out.push(row);
            }
        }
        for abs in self.files.keys().filter(|k| !after.files.contains_key(*k)) {
            if let Some(row) = self.row(abs, "D", self, through_psi) {
                out.push(row);
            }
        }
        out.sort_by(|a, b| a.0.path.cmp(&b.0.path));
        out
    }

    fn row(&self, abs: &str, status: &str, from: &Snapshot, through_psi: &HashSet<String>) -> Option<(OutsideFile, Before)> {
        if through_psi.contains(abs) {
            return None;
        }
        let (root, rel) = from.place.get(abs)?.clone();
        let before = match (status, self.dirty.get(abs)) {
            ("A", _) => Before::Absent,
            (_, Some(Some(bytes))) => Before::Bytes(bytes.clone()),
            (_, Some(None)) => Before::Unknown,
            _ if self.tracked_roots.contains(&root) => Before::Committed,
            _ => Before::Unknown,
        };
        let revertable = !matches!(before, Before::Unknown);
        Some((OutsideFile { path: abs.to_string(), root, rel, status: status.into(), revertable }, before))
    }
}

fn walk(root: &Path) -> impl Iterator<Item = ignore::DirEntry> {
    ignore::WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .require_git(false)
        .filter_entry(|e| e.file_name() != ".git" && e.file_name() != "node_modules" && e.file_name() != "target")
        .build()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
}

fn rel(root: &Path, abs: &Path) -> String {
    abs.strip_prefix(root).unwrap_or(abs).to_string_lossy().replace('\\', "/")
}

mod outside;
pub use outside::Outside;

#[cfg(test)]
mod tests;
