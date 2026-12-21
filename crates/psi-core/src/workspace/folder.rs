//! One project folder. [`Folder::guard`] resolves a path inside it; `.env*` files
//! and the `.git` folder are never readable or writable. Several folders together
//! are a [`super::MultiRoot`].

use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Folder {
    root: PathBuf,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Id of the root folder this entry belongs to (empty for a lone [`Folder`]).
    pub root: String,
    /// Absolute path with `/` separators: the id the UI and agents use.
    pub path: String,
    /// Path relative to its root, with `/` separators on every OS.
    pub rel: String,
    pub is_dir: bool,
    /// `.env*` files: shown in the tree, never opened.
    pub locked: bool,
}

/// True for names that hold secrets and must stay out of agents' reach.
pub fn is_secret(name: &str) -> bool {
    name == ".env" || name.starts_with(".env.")
}

/// `canonicalize` on Windows returns verbatim paths (`\\?\C:\x`). cmd.exe,
/// Explorer and most agents cannot use them, so drop the prefix for plain
/// drive paths. UNC shares (`\\?\UNC\...`) are left as they are.
fn plain(p: PathBuf) -> PathBuf {
    if cfg!(windows) {
        let s = p.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            let b = rest.as_bytes();
            if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
                return PathBuf::from(rest);
            }
        }
    }
    p
}

/// Normalise `.` and `..` without touching the disk, then canonicalise the
/// nearest existing ancestor so symlinks cannot point outside a root. A relative
/// `p` is taken against `base`. Works for paths that do not exist yet.
pub fn resolve(base: &Path, p: &Path) -> Result<PathBuf> {
    let joined = if p.is_absolute() { p.to_path_buf() } else { base.join(p) };
    let mut norm = PathBuf::new();
    for c in joined.components() {
        match c {
            Component::ParentDir => {
                norm.pop();
            }
            Component::CurDir => {}
            other => norm.push(other),
        }
    }
    let mut existing = norm.as_path();
    let mut tail = Vec::new();
    while !existing.exists() {
        tail.push(existing.file_name().context("bad path")?.to_owned());
        existing = existing.parent().context("bad path")?;
    }
    let mut real = plain(existing.canonicalize()?);
    for part in tail.into_iter().rev() {
        real.push(part);
    }
    Ok(real)
}

/// A path as the UI shows it: `/` separators on every OS.
pub fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

impl Folder {
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = plain(
            root.as_ref()
                .canonicalize()
                .with_context(|| format!("cannot open folder {}", root.as_ref().display()))?,
        );
        if !root.is_dir() {
            bail!("{} is not a folder", root.display());
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn name(&self) -> String {
        self.root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "workspace".into())
    }

    /// Resolve `p` (absolute, or relative to the root) to a real path inside the root.
    /// Works for files that do not exist yet, so agents can create new files.
    pub fn guard(&self, p: impl AsRef<Path>) -> Result<PathBuf> {
        let real = resolve(&self.root, p.as_ref())?;
        if !real.starts_with(&self.root) {
            bail!("path is outside the folder: {}", p.as_ref().display());
        }
        self.check(&real)?;
        Ok(real)
    }

    /// Refuse `.git` and `.env*` anywhere below the root. `real` must be inside it.
    pub fn check(&self, real: &Path) -> Result<()> {
        for c in real.strip_prefix(&self.root)?.components() {
            let s = c.as_os_str().to_string_lossy();
            if s == ".git" {
                bail!("the .git folder is off limits");
            }
            if is_secret(&s) {
                bail!(".env files are never read or written: {}", real.display());
            }
        }
        Ok(())
    }

    pub fn rel(&self, abs: &Path) -> String {
        abs.strip_prefix(&self.root)
            .unwrap_or(abs)
            .to_string_lossy()
            .replace('\\', "/")
    }

    /// Every file and folder, honouring `.gitignore`, sorted folders-first.
    pub fn tree(&self) -> Vec<Entry> {
        let mut out: Vec<Entry> = ignore::WalkBuilder::new(&self.root)
            .hidden(false)
            .git_ignore(true)
            .filter_entry(|e| e.file_name() != ".git" && e.file_name() != "node_modules" && e.file_name() != "target")
            .build()
            .filter_map(|e| e.ok())
            .filter(|e| e.depth() > 0)
            .map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                Entry {
                    root: String::new(),
                    path: slash(e.path()),
                    rel: self.rel(e.path()),
                    is_dir: e.file_type().map(|t| t.is_dir()).unwrap_or(false),
                    locked: is_secret(&name),
                }
            })
            .collect();
        out.sort_by(|a, b| a.rel.cmp(&b.rel));
        out
    }

    pub fn read(&self, p: impl AsRef<Path>) -> Result<String> {
        let path = self.guard(p)?;
        std::fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))
    }

    pub fn write(&self, p: impl AsRef<Path>, content: &str) -> Result<PathBuf> {
        let path = self.guard(p)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, content)?;
        Ok(path)
    }
}

impl Folder {
    /// Rename or move inside the workspace. Both ends go through the guard.
    pub fn rename(&self, from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<PathBuf> {
        let (a, b) = (self.guard(from)?, self.guard(to)?);
        if !a.exists() {
            bail!("{} does not exist", self.rel(&a));
        }
        if b.exists() {
            bail!("{} already exists", self.rel(&b));
        }
        if let Some(dir) = b.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::rename(&a, &b)?;
        Ok(b)
    }

    /// Delete a file or a folder. The root itself can never be deleted.
    pub fn remove(&self, p: impl AsRef<Path>) -> Result<()> {
        let path = self.guard(p)?;
        if path == self.root {
            bail!("the workspace root cannot be deleted");
        }
        if path.is_dir() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws() -> (tempfile::TempDir, Folder) {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("src")).unwrap();
        std::fs::write(d.path().join("src/a.ts"), "x").unwrap();
        std::fs::write(d.path().join(".env.local"), "SECRET=1").unwrap();
        let w = Folder::open(d.path()).unwrap();
        (d, w)
    }

    #[test]
    fn reads_inside_root() {
        let (_d, w) = ws();
        assert_eq!(w.read("src/a.ts").unwrap(), "x");
    }

    #[test]
    fn blocks_escape_and_secrets() {
        let (_d, w) = ws();
        assert!(w.guard("../outside.txt").is_err());
        assert!(w.guard("src/../../outside.txt").is_err());
        assert!(w.read(".env.local").is_err());
        assert!(w.write(".git/config", "x").is_err());
    }

    #[test]
    fn allows_new_files() {
        let (_d, w) = ws();
        w.write("src/new/b.ts", "y").unwrap();
        assert_eq!(w.read("src/new/b.ts").unwrap(), "y");
    }

    #[test]
    fn rename_and_remove_are_guarded() {
        let (_d, w) = ws();
        w.rename("src/a.ts", "src/b.ts").unwrap();
        assert_eq!(w.read("src/b.ts").unwrap(), "x");
        assert!(w.rename("src/b.ts", "../escape.ts").is_err());
        assert!(w.rename(".env.local", "env.txt").is_err());
        assert!(w.remove(".").is_err());
        assert!(w.remove(".env.local").is_err());
        w.remove("src").unwrap();
        assert!(w.read("src/b.ts").is_err());
    }

    #[test]
    fn root_is_not_a_verbatim_path() {
        let (_d, w) = ws();
        assert!(!w.root().to_string_lossy().starts_with(r"\\?\"));
        assert!(w.guard("src/a.ts").unwrap().starts_with(w.root()));
        let abs = w.root().join("src").join("a.ts");
        assert_eq!(w.read(&abs).unwrap(), "x");
    }

    #[test]
    fn tree_marks_secrets_locked() {
        let (_d, w) = ws();
        let t = w.tree();
        assert!(t.iter().any(|e| e.rel == ".env.local" && e.locked));
        assert!(t.iter().any(|e| e.rel == "src" && e.is_dir));
    }
}
