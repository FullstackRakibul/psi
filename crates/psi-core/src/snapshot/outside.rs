//! The "Written outside review" list of one agent session, and Revert.

use super::{Before, OutsideFile};
use crate::workspace::MultiRoot;
use anyhow::{anyhow, bail, Result};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Debug, Default)]
pub struct Outside {
    files: Mutex<BTreeMap<String, (OutsideFile, Before)>>,
}

impl Outside {
    fn files(&self) -> Result<std::sync::MutexGuard<'_, BTreeMap<String, (OutsideFile, Before)>>> {
        self.files.lock().map_err(|_| anyhow!("the review list is unavailable; restart psi pencil"))
    }

    /// Add a turn's findings. A file already listed keeps its first "before".
    pub fn add(&self, rows: Vec<(OutsideFile, Before)>) -> Result<()> {
        let mut files = self.files()?;
        for (f, before) in rows {
            files.entry(f.path.clone()).or_insert((f, before));
        }
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<OutsideFile>> {
        Ok(self.files()?.values().map(|(f, _)| f.clone()).collect())
    }

    /// Put one file back the way it was before the turn, through the guard.
    pub fn revert(&self, roots: &MultiRoot, path: &str) -> Result<()> {
        let mut files = self.files()?;
        let (f, before) = files.get(path).ok_or_else(|| anyhow!("{path} is not on the review card"))?;
        let r = roots.guard_write(path)?;
        match before {
            Before::Absent => {
                if r.abs.exists() {
                    roots.remove_path(path)?;
                }
            }
            Before::Committed => crate::git::revert(&roots.root(&r.root)?.info.path, &r.rel)?,
            Before::Bytes(bytes) => std::fs::write(&r.abs, bytes)?,
            Before::Unknown => bail!("{} cannot be reverted: \"{}\" is not tracked by git; track it in Changes first", f.rel, roots.root(&r.root)?.info.label),
        }
        files.remove(path);
        Ok(())
    }

    /// Keep the files as they are and take them off the card (all, or `paths`).
    pub fn keep(&self, paths: Option<&[String]>) -> Result<usize> {
        let mut files = self.files()?;
        let n = files.len();
        files.retain(|k, _| paths.is_some_and(|p| !p.contains(k)));
        Ok(n - files.len())
    }
}
