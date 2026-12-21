//! The context: several project folders from anywhere on disk. Every read,
//! write, rename and delete goes through [`MultiRoot::guard`] (or
//! [`MultiRoot::guard_write`]): the path must land inside an included root,
//! `.env*` and `.git` are refused, and a read-only root refuses writes.

mod folder;
#[cfg(test)]
mod tests;

pub use folder::{is_secret, resolve, slash, Entry, Folder};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

/// What is stored per root and shown on its card.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RootInfo {
    pub id: String,
    pub path: PathBuf,
    pub label: String,
    /// Free text such as "Backend", "Frontend", "Docs".
    pub role: String,
    pub included: bool,
    pub read_only: bool,
}

#[derive(Debug, Clone)]
pub struct Root {
    pub info: RootInfo,
    folder: Folder,
}

impl Root {
    pub fn folder(&self) -> &Folder {
        &self.folder
    }
}

/// A path resolved to the root that holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub root: String,
    pub abs: PathBuf,
    /// Relative to the root, `/` separators.
    pub rel: String,
}

/// Changes to a root's card. `None` leaves a field as it is.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootPatch {
    pub label: Option<String>,
    pub role: Option<String>,
    pub included: Option<bool>,
    pub read_only: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct MultiRoot {
    roots: Vec<Root>,
}

/// Shared between the UI commands and running agents, so excluding a folder
/// takes effect at once, also for an agent mid-turn.
pub type SharedRoots = Arc<RwLock<MultiRoot>>;

impl MultiRoot {
    /// Rebuild from stored cards. Folders that no longer exist are skipped and
    /// returned, so the UI can say so (their cards stay in the store).
    pub fn from_infos(infos: Vec<RootInfo>) -> (Self, Vec<RootInfo>) {
        let (mut roots, mut missing) = (Vec::new(), Vec::new());
        for info in infos {
            match Folder::open(&info.path) {
                Ok(folder) => roots.push(Root { info: RootInfo { path: folder.root().to_path_buf(), ..info }, folder }),
                Err(_) => missing.push(info),
            }
        }
        (Self { roots }, missing)
    }

    pub fn infos(&self) -> Vec<RootInfo> {
        self.roots.iter().map(|r| r.info.clone()).collect()
    }

    pub fn roots(&self) -> &[Root] {
        &self.roots
    }

    pub fn included(&self) -> impl Iterator<Item = &Root> {
        self.roots.iter().filter(|r| r.info.included)
    }

    /// The agent's `cwd`: the first included root.
    pub fn primary(&self) -> Option<&Root> {
        self.included().next()
    }

    pub fn root(&self, id: &str) -> Result<&Root> {
        self.roots.iter().find(|r| r.info.id == id).with_context(|| format!("no folder with id {id} in the context"))
    }

    /// Attach a folder. It may not sit inside, or contain, a folder already attached.
    pub fn add(&mut self, path: impl AsRef<Path>, role: &str) -> Result<RootInfo> {
        let folder = Folder::open(path)?;
        let p = folder.root().to_path_buf();
        if let Some(r) = self.roots.iter().find(|r| p.starts_with(&r.info.path) || r.info.path.starts_with(&p)) {
            bail!("{} overlaps \"{}\" ({}), which is already in the context", p.display(), r.info.label, r.info.path.display());
        }
        let n = self.roots.iter().filter_map(|r| r.info.id.strip_prefix('r')?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
        let info = RootInfo { id: format!("r{n}"), label: folder.name(), path: p, role: role.trim().to_string(), included: true, read_only: false };
        self.roots.push(Root { info: info.clone(), folder });
        Ok(info)
    }

    /// Take a folder out of the context. Never touches its files.
    pub fn remove(&mut self, id: &str) -> Result<()> {
        self.root(id)?;
        self.roots.retain(|r| r.info.id != id);
        Ok(())
    }

    pub fn update(&mut self, id: &str, patch: RootPatch) -> Result<RootInfo> {
        let r = self.roots.iter_mut().find(|r| r.info.id == id).with_context(|| format!("no folder with id {id} in the context"))?;
        if let Some(l) = patch.label.filter(|l| !l.trim().is_empty()) {
            r.info.label = l.trim().to_string();
        }
        if let Some(role) = patch.role {
            r.info.role = role.trim().to_string();
        }
        if let Some(v) = patch.included {
            r.info.included = v;
        }
        if let Some(v) = patch.read_only {
            r.info.read_only = v;
        }
        Ok(r.info.clone())
    }

    /// Resolve `p` for reading. Absolute paths may point into any included
    /// root; relative paths are taken against the primary root (ACP's `cwd`).
    pub fn guard(&self, p: impl AsRef<Path>) -> Result<Resolved> {
        let p = p.as_ref();
        let base = self.primary().map(|r| r.info.path.clone()).context("no folder is included in the context")?;
        let real = resolve(&base, p)?;
        let root = self
            .roots
            .iter()
            .filter(|r| real.starts_with(&r.info.path))
            .max_by_key(|r| r.info.path.as_os_str().len())
            .with_context(|| format!("{} is outside the included folders", p.display()))?;
        if !root.info.included {
            bail!("the folder \"{}\" is excluded from the context: {}", root.info.label, p.display());
        }
        root.folder.check(&real)?;
        Ok(Resolved { root: root.info.id.clone(), rel: root.folder.rel(&real), abs: real })
    }

    /// Like [`guard`](Self::guard), and the root must not be read-only.
    pub fn guard_write(&self, p: impl AsRef<Path>) -> Result<Resolved> {
        let r = self.guard(&p)?;
        let root = self.root(&r.root)?;
        if root.info.read_only {
            bail!("the folder \"{}\" is read-only: {}", root.info.label, p.as_ref().display());
        }
        Ok(r)
    }

    pub fn read(&self, p: impl AsRef<Path>) -> Result<String> {
        let r = self.guard(p)?;
        std::fs::read_to_string(&r.abs).with_context(|| format!("cannot read {}", r.abs.display()))
    }

    pub fn write(&self, p: impl AsRef<Path>, content: &str) -> Result<Resolved> {
        let r = self.guard_write(p)?;
        if let Some(dir) = r.abs.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&r.abs, content)?;
        Ok(r)
    }

    /// Rename or move inside one root.
    pub fn rename(&self, from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<Resolved> {
        let (a, b) = (self.guard_write(from)?, self.guard_write(to)?);
        if a.root != b.root {
            bail!("moving between folders is not supported; copy the file instead");
        }
        self.root(&a.root)?.folder.rename(&a.abs, &b.abs)?;
        Ok(b)
    }

    pub fn remove_path(&self, p: impl AsRef<Path>) -> Result<()> {
        let r = self.guard_write(p)?;
        self.root(&r.root)?.folder.remove(&r.abs)
    }

    /// Files and folders of every included root, each entry tagged with its root.
    pub fn tree(&self) -> Vec<Entry> {
        self.included()
            .flat_map(|r| r.folder.tree().into_iter().map(move |e| Entry { root: r.info.id.clone(), ..e }))
            .collect()
    }

    /// One short note for agents that cannot take extra directories: every
    /// included folder with its role and access.
    pub fn context_note(&self) -> String {
        let mut s = String::from("[psi context] You may work in these folders (absolute paths); anything else is refused:\n");
        for r in self.included() {
            let role = if r.info.role.is_empty() { String::new() } else { format!(" ({})", r.info.role) };
            let access = if r.info.read_only { "read only" } else { "read and write" };
            s.push_str(&format!("- {}{role}: {access}\n", r.info.path.display()));
        }
        s.push_str(".env files and .git folders are never readable.\n\n");
        s
    }
}
