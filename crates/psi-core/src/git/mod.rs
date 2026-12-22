//! "Visible changes": everything an agent or you changed since the last commit,
//! with per-file +/- counts, line diffs and revert. Tracking is opt-in:
//! [`track`] creates a repo and a baseline commit only when you press the button.
//!
//! The Git view lives in the submodules: [`log`] reads history, refs and status
//! with git2.

use anyhow::{Context, Result};
use git2::{build::CheckoutBuilder, DiffOptions, IndexAddOption, Patch, Repository, Signature};
use serde::Serialize;
use std::path::Path;

pub mod log;
mod model;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    /// Relative to its repository root, `/` separators.
    pub path: String,
    /// Root id and absolute path, filled by [`changes_all`]; empty for one repo.
    pub root: String,
    pub abs: String,
    /// "A" added, "M" modified, "D" deleted.
    pub status: String,
    pub added: usize,
    pub deleted: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    /// ' ' context, '+' added, '-' removed.
    pub kind: char,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

pub fn is_tracked(root: &Path) -> bool {
    Repository::open(root).is_ok()
}

/// Create a repo (if needed) and commit everything as the baseline.
pub fn track(root: &Path) -> Result<()> {
    let repo = match Repository::open(root) {
        Ok(r) => r,
        Err(_) => {
            let r = Repository::init(root)?;
            // Git for Windows ships core.autocrlf=true system-wide. In a baseline
            // repo that turns every reverted LF file into CRLF, so store and
            // restore exact bytes instead.
            r.config()?.set_bool("core.autocrlf", false)?;
            r
        }
    };
    let mut index = repo.index()?;
    index.add_all(["*"].iter(), IndexAddOption::DEFAULT, None)?;
    index.write()?;
    let tree = repo.find_tree(index.write_tree()?)?;
    let sig = repo
        .signature()
        .or_else(|_| Signature::now("psi pencil", "psi@localhost"))?;
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<&git2::Commit> = parent.iter().collect();
    repo.commit(Some("HEAD"), &sig, &sig, "psi baseline", &tree, &parents)?;
    Ok(())
}

fn workdir_diff<'r>(repo: &'r Repository, path: Option<&str>) -> Result<git2::Diff<'r>> {
    let head = repo.head().ok().and_then(|h| h.peel_to_tree().ok());
    let mut opts = DiffOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true).show_untracked_content(true);
    if let Some(p) = path {
        opts.pathspec(p);
    }
    Ok(repo.diff_tree_to_workdir_with_index(head.as_ref(), Some(&mut opts))?)
}

pub fn changes(root: &Path) -> Result<Vec<FileChange>> {
    let repo = Repository::open(root).context("not a version-controlled folder")?;
    let diff = workdir_diff(&repo, None)?;
    patch_changes(&diff, false)
}

/// Changes of every included, git-tracked root, each tagged with its root id and
/// absolute path. A root whose repository cannot be read is skipped.
pub fn changes_all(roots: &crate::MultiRoot) -> Vec<FileChange> {
    let mut out = Vec::new();
    for r in roots.included().filter(|r| is_tracked(&r.info.path)) {
        for mut c in changes(&r.info.path).unwrap_or_default() {
            c.abs = crate::workspace::slash(&r.info.path.join(&c.path));
            c.root = r.info.id.clone();
            out.push(c);
        }
    }
    out
}

/// Path of a delta with `/` separators.
pub(crate) fn delta_path(delta: &git2::DiffDelta) -> String {
    delta
        .new_file()
        .path()
        .or_else(|| delta.old_file().path())
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

/// True for `.env*` files anywhere in the tree: never staged, diffed or sent to a model.
pub(crate) fn is_secret_path(path: &str) -> bool {
    crate::workspace::is_secret(path.rsplit('/').next().unwrap_or(""))
}

/// One [`FileChange`] per delta, `.env*` files left out. With `mark_untracked`,
/// untracked files get "?" instead of "A", so the Git view can tell them apart.
pub(crate) fn patch_changes(diff: &git2::Diff, mark_untracked: bool) -> Result<Vec<FileChange>> {
    let mut out = Vec::new();
    for i in 0..diff.deltas().len() {
        let Some(patch) = Patch::from_diff(diff, i)? else { continue };
        let delta = patch.delta();
        let path = delta_path(&delta);
        if is_secret_path(&path) || delta.status() == git2::Delta::Conflicted {
            continue;
        }
        let (_, added, deleted) = patch.line_stats()?;
        let status = match delta.status() {
            git2::Delta::Untracked if mark_untracked => "?",
            git2::Delta::Added | git2::Delta::Untracked => "A",
            git2::Delta::Deleted => "D",
            _ => "M",
        };
        out.push(FileChange { path, root: String::new(), abs: String::new(), status: status.into(), added, deleted });
    }
    Ok(out)
}

/// The +/-/context lines of a diff, for the diff views.
pub(crate) fn diff_lines(diff: &git2::Diff) -> Result<Vec<DiffLine>> {
    let mut out = Vec::new();
    diff.print(git2::DiffFormat::Patch, |_, _, line| {
        let kind = line.origin();
        if matches!(kind, ' ' | '+' | '-') {
            out.push(DiffLine {
                kind,
                old: line.old_lineno(),
                new: line.new_lineno(),
                text: String::from_utf8_lossy(line.content()).trim_end_matches(['\n', '\r']).to_string(),
            });
        }
        true
    })?;
    Ok(out)
}

/// The diff between two texts (a staged file against what is on disk), no repository needed.
pub fn text_diff(old: &str, new: &str) -> Result<Vec<DiffLine>> {
    let mut out = Vec::new();
    let mut patch = Patch::from_buffers(old.as_bytes(), None, new.as_bytes(), None, None)?;
    patch.print(&mut |_, _, line| {
        let kind = line.origin();
        if matches!(kind, ' ' | '+' | '-') {
            out.push(DiffLine {
                kind,
                old: line.old_lineno(),
                new: line.new_lineno(),
                text: String::from_utf8_lossy(line.content()).trim_end_matches(['\n', '\r']).to_string(),
            });
        }
        true
    })?;
    Ok(out)
}

pub fn file_diff(root: &Path, rel: &str) -> Result<Vec<DiffLine>> {
    let repo = Repository::open(root)?;
    let diff = workdir_diff(&repo, Some(rel))?;
    diff_lines(&diff)
}

/// Put one file back to the baseline. A file that did not exist there is deleted.
pub fn revert(root: &Path, rel: &str) -> Result<()> {
    let repo = Repository::open(root)?;
    let in_head = repo
        .head()
        .ok()
        .and_then(|h| h.peel_to_tree().ok())
        .map(|t| t.get_path(Path::new(rel)).is_ok())
        .unwrap_or(false);
    if in_head {
        let mut co = CheckoutBuilder::new();
        co.force().path(rel);
        repo.checkout_head(Some(&mut co))?;
    } else {
        let _ = std::fs::remove_file(root.join(rel));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_changes_diff_revert() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        std::fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
        assert!(!is_tracked(root));
        track(root).unwrap();
        assert!(changes(root).unwrap().is_empty());

        std::fs::write(root.join("a.txt"), "one\nTWO\nthree\n").unwrap();
        std::fs::write(root.join("b.txt"), "new\n").unwrap();
        let ch = changes(root).unwrap();
        let a = ch.iter().find(|c| c.path == "a.txt").unwrap();
        assert_eq!((a.status.as_str(), a.added, a.deleted), ("M", 2, 1));
        assert!(ch.iter().any(|c| c.path == "b.txt" && c.status == "A"));

        let lines = file_diff(root, "a.txt").unwrap();
        assert!(lines.iter().any(|l| l.kind == '+' && l.text == "TWO"));
        assert!(lines.iter().any(|l| l.kind == '-' && l.text == "two"));

        revert(root, "a.txt").unwrap();
        revert(root, "b.txt").unwrap();
        assert!(changes(root).unwrap().is_empty());
        assert_eq!(std::fs::read_to_string(root.join("a.txt")).unwrap(), "one\ntwo\n");
    }
}
