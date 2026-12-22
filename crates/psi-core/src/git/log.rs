//! Read side of the Git view: history, refs, status and commit diffs, all with
//! git2. Nothing here writes to the repository.

pub use super::model::*;
use super::{diff_lines, is_secret_path, patch_changes, DiffLine};
use anyhow::{bail, Context, Result};
use git2::{BranchType, DiffOptions, Oid, Repository, RepositoryState, Sort};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Commits per page of the graph.
pub const PAGE: usize = 300;

fn open(root: &Path) -> Result<Repository> {
    Repository::open(root).context("this folder is not a git repository")
}

/// Names and addresses coding agents commit under. Matching is by substring,
/// case ignored, on the author and on Co-Authored-By trailers.
const AGENT_MARKS: &[&str] = &["noreply@anthropic.com", "claude", "gemini", "pandulipi", "codex", "copilot", "[bot]", "psi-desktop", "psi pencil", "psi@localhost"];

fn is_agent(author: &str, email: &str, message: &str) -> bool {
    let hit = |s: &str| {
        let s = s.to_lowercase();
        AGENT_MARKS.iter().any(|m| s.contains(m))
    };
    if hit(author) || hit(email) {
        return true;
    }
    message
        .lines()
        .filter(|l| l.to_lowercase().starts_with("co-authored-by:"))
        .any(hit)
}

fn info(c: &git2::Commit) -> CommitInfo {
    let id = c.id().to_string();
    let a = c.author();
    let author = a.name().unwrap_or("").to_string();
    let email = a.email().unwrap_or("").to_string();
    let message = String::from_utf8_lossy(c.message_bytes()).into_owned();
    CommitInfo {
        short: id[..7].to_string(),
        id,
        parents: c.parent_ids().map(|p| p.to_string()).collect(),
        agent: is_agent(&author, &email, &message),
        author,
        email,
        time: a.when().seconds(),
        summary: message.lines().next().unwrap_or("").to_string(),
    }
}

/// The last full walk: (folder, all, tips) and the commit order it produced.
/// A topological walk has to see every commit before it yields the first one,
/// so pages slice this list instead of walking again.
type WalkKey = (PathBuf, bool, Vec<(String, Oid)>);
static WALK: Mutex<Option<(WalkKey, Vec<Oid>)>> = Mutex::new(None);

/// Every tip the walk starts from. When none of them moved, the order is the same.
fn tips(repo: &Repository, all: bool) -> Result<Vec<(String, Oid)>> {
    let mut out = Vec::new();
    if let Ok(h) = repo.head() {
        if let Some(t) = h.target() {
            out.push(("HEAD".to_string(), t));
        }
    }
    if all {
        for r in repo.references()? {
            let r = r?;
            let name = r.name().unwrap_or("").to_string();
            let wanted = ["refs/heads/", "refs/remotes/", "refs/tags/"].iter().any(|p| name.starts_with(p));
            if let (true, Some(t)) = (wanted, r.target()) {
                out.push((name, t));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// One page of history in topological order (children before parents, newest
/// first among equals). `all` walks every branch, remote branch and tag;
/// otherwise only HEAD.
pub fn log(root: &Path, all: bool, skip: usize, limit: usize) -> Result<LogPage> {
    let repo = open(root)?;
    let key: WalkKey = (root.to_path_buf(), all, tips(&repo, all)?);
    let mut cache = WALK.lock().unwrap_or_else(|p| p.into_inner());
    if cache.as_ref().map(|(k, _)| k != &key).unwrap_or(true) {
        let mut walk = repo.revwalk()?;
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
        let head = walk.push_head().is_ok();
        if all {
            walk.push_glob("refs/heads")?;
            walk.push_glob("refs/remotes")?;
            walk.push_glob("refs/tags")?;
        }
        let order = if head || all { walk.collect::<Result<Vec<_>, _>>()? } else { vec![] };
        *cache = Some((key, order));
    }
    let Some((_, order)) = cache.as_ref() else { return Ok(LogPage { commits: vec![], more: false }) };
    let end = order.len().min(skip.saturating_add(limit));
    let mut commits = Vec::with_capacity(end.saturating_sub(skip));
    for oid in order.get(skip..end).unwrap_or(&[]) {
        commits.push(info(&repo.find_commit(*oid)?));
    }
    Ok(LogPage { commits, more: end < order.len() })
}

pub fn refs(root: &Path) -> Result<RefsInfo> {
    let mut repo = open(root)?;
    let mut stashes = Vec::new();
    repo.stash_foreach(|index, message, oid| {
        stashes.push(StashInfo { index, message: message.to_string(), id: oid.to_string() });
        true
    })?;
    let head_ref = repo.head().ok();
    let detached = repo.head_detached().unwrap_or(false);
    let head = if detached { None } else { head_ref.as_ref().and_then(|h| h.shorthand().map(String::from)) };
    let head_id = head_ref.as_ref().and_then(|h| h.target()).map(|o| o.to_string());
    // An unborn branch has no HEAD commit yet, but still has a name.
    let head = head.or_else(|| {
        if detached {
            return None;
        }
        repo.find_reference("HEAD").ok()?.symbolic_target()?.strip_prefix("refs/heads/").map(String::from)
    });

    let mut branches = Vec::new();
    for b in repo.branches(None)? {
        let (b, kind) = b?;
        let r = b.get();
        if r.symbolic_target().is_some() {
            continue; // origin/HEAD
        }
        let (Some(name), Some(target)) = (b.name()?.map(String::from), r.target()) else { continue };
        let (mut upstream, mut ahead, mut behind) = (None, 0, 0);
        if kind == BranchType::Local {
            if let Ok(u) = b.upstream() {
                if let (Some(un), Some(ut)) = (u.name()?.map(String::from), u.get().target()) {
                    (ahead, behind) = repo.graph_ahead_behind(target, ut).unwrap_or((0, 0));
                    upstream = Some(un);
                }
            }
        }
        branches.push(BranchInfo {
            current: kind == BranchType::Local && !detached && head.as_deref() == Some(name.as_str()),
            name,
            id: target.to_string(),
            remote: kind == BranchType::Remote,
            upstream,
            ahead,
            behind,
        });
    }
    branches.sort_by(|a, b| (a.remote, !a.current, &a.name).cmp(&(b.remote, !b.current, &b.name)));

    let mut tags = Vec::new();
    repo.tag_foreach(|oid, name| {
        let name = String::from_utf8_lossy(name);
        if let Some(c) = repo.find_object(oid, None).ok().and_then(|o| o.peel_to_commit().ok()) {
            tags.push(TagInfo { name: name.trim_start_matches("refs/tags/").to_string(), id: c.id().to_string() });
        }
        true
    })?;
    tags.sort_by(|a, b| a.name.cmp(&b.name));

    let state = match repo.state() {
        RepositoryState::Clean => "clean",
        RepositoryState::Merge => "merge",
        RepositoryState::Rebase | RepositoryState::RebaseInteractive | RepositoryState::RebaseMerge | RepositoryState::ApplyMailboxOrRebase => "rebase",
        RepositoryState::CherryPick | RepositoryState::CherryPickSequence => "cherry-pick",
        RepositoryState::Revert | RepositoryState::RevertSequence => "revert",
        _ => "other",
    }
    .to_string();

    Ok(RefsInfo { head, head_id, detached, branches, tags, stashes, state })
}

/// Staged (HEAD → index) and unstaged (index → working tree) files, `.env*` left out.
pub fn status(root: &Path) -> Result<StatusInfo> {
    let repo = open(root)?;
    let head = repo.head().ok().and_then(|h| h.peel_to_tree().ok());
    let staged = patch_changes(&repo.diff_tree_to_index(head.as_ref(), None, None)?, true)?;
    let mut opts = DiffOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true).show_untracked_content(true);
    let unstaged = patch_changes(&repo.diff_index_to_workdir(None, Some(&mut opts))?, true)?;
    let mut conflicted: Vec<String> = Vec::new();
    for c in repo.index()?.conflicts()? {
        let c = c?;
        let e = c.our.or(c.their).or(c.ancestor);
        if let Some(e) = e {
            let p = String::from_utf8_lossy(&e.path).replace('\\', "/");
            if !is_secret_path(&p) && !conflicted.contains(&p) {
                conflicted.push(p);
            }
        }
    }
    Ok(StatusInfo { staged, unstaged, conflicted })
}

fn find_commit<'r>(repo: &'r Repository, id: &str) -> Result<git2::Commit<'r>> {
    if id.len() < 4 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("not a commit id: {id}");
    }
    // Hex only, so revparse sees a plain (possibly short) id, never an option or range.
    Ok(repo.revparse_single(id)?.peel_to_commit()?)
}

fn commit_diff<'r>(repo: &'r Repository, c: &git2::Commit, path: Option<&str>) -> Result<git2::Diff<'r>> {
    let parent = c.parents().next().map(|p| p.tree()).transpose()?;
    let mut opts = DiffOptions::new();
    if let Some(p) = path {
        opts.pathspec(p).disable_pathspec_match(true);
    }
    Ok(repo.diff_tree_to_tree(parent.as_ref(), Some(&c.tree()?), Some(&mut opts))?)
}

pub fn commit_detail(root: &Path, id: &str) -> Result<CommitDetail> {
    let repo = open(root)?;
    let c = find_commit(&repo, id)?;
    let files = patch_changes(&commit_diff(&repo, &c, None)?, false)?;
    let committer = c.committer().name().unwrap_or("").to_string();
    Ok(CommitDetail {
        commit: info(&c),
        message: String::from_utf8_lossy(c.message_bytes()).trim_end().to_string(),
        committer,
        commit_time: c.time().seconds(),
        files,
    })
}

/// Lines of one file in one commit, against the first parent.
pub fn commit_file_diff(root: &Path, id: &str, path: &str) -> Result<Vec<DiffLine>> {
    if is_secret_path(path) {
        bail!(".env files are never shown in a diff");
    }
    let repo = open(root)?;
    let c = find_commit(&repo, id)?;
    let diff = commit_diff(&repo, &c, Some(path))?;
    let lines = diff_lines(&diff)?;
    Ok(lines)
}

#[cfg(test)]
#[path = "log_tests.rs"]
pub(crate) mod tests;
