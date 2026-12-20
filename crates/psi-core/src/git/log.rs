//! Read side of the Git view: history, refs, status and commit diffs, all with
//! git2. Nothing here writes to the repository.

use super::{diff_lines, is_secret_path, patch_changes, DiffLine, FileChange};
use anyhow::{bail, Context, Result};
use git2::{BranchType, DiffOptions, Oid, Repository, RepositoryState, Sort};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Commits per page of the graph.
pub const PAGE: usize = 300;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInfo {
    pub id: String,
    pub short: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    /// Author time, seconds since the epoch.
    pub time: i64,
    pub summary: String,
    /// Written by a coding agent (by author or Co-Authored-By trailer).
    pub agent: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogPage {
    pub commits: Vec<CommitInfo>,
    pub more: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    pub name: String,
    pub id: String,
    pub current: bool,
    pub remote: bool,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagInfo {
    pub name: String,
    /// The commit the tag points at (annotated tags are peeled).
    pub id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StashInfo {
    pub index: usize,
    pub message: String,
    pub id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefsInfo {
    /// Current branch, None when detached or not yet born.
    pub head: Option<String>,
    pub head_id: Option<String>,
    pub detached: bool,
    pub branches: Vec<BranchInfo>,
    pub tags: Vec<TagInfo>,
    pub stashes: Vec<StashInfo>,
    /// "clean", "merge", "rebase", "cherry-pick", "revert" or "other".
    pub state: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusInfo {
    pub staged: Vec<FileChange>,
    pub unstaged: Vec<FileChange>,
    pub conflicted: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    pub commit: CommitInfo,
    /// Full message, subject included.
    pub message: String,
    pub committer: String,
    pub commit_time: i64,
    /// Files changed against the first parent.
    pub files: Vec<FileChange>,
}

fn open(root: &Path) -> Result<Repository> {
    Repository::open(root).context("this folder is not a git repository")
}

/// Names and addresses coding agents commit under. Matching is by substring,
/// case ignored, on the author and on Co-Authored-By trailers.
const AGENT_MARKS: &[&str] = &["noreply@anthropic.com", "claude", "gemini", "pandulipi", "codex", "copilot", "[bot]", "psi-desktop", "psi@localhost"];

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
    let order = &cache.as_ref().expect("filled above").1;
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
pub(crate) mod tests {
    use super::*;
    use git2::Signature;

    /// A throwaway repo in a temp folder, never a real project.
    pub fn repo() -> (tempfile::TempDir, Repository) {
        let d = tempfile::tempdir().unwrap();
        let r = Repository::init(d.path()).unwrap();
        {
            let mut cfg = r.config().unwrap();
            cfg.set_str("user.name", "Tester").unwrap();
            cfg.set_str("user.email", "t@example.com").unwrap();
            cfg.set_bool("core.autocrlf", false).unwrap();
            cfg.set_bool("commit.gpgsign", false).unwrap();
        }
        (d, r)
    }

    /// Write files and commit them on HEAD with git2.
    pub fn commit(r: &Repository, files: &[(&str, &str)], msg: &str, author: &str) -> Oid {
        let root = r.workdir().unwrap();
        let mut idx = r.index().unwrap();
        for (p, c) in files {
            let full = root.join(p);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, c).unwrap();
            idx.add_path(Path::new(p)).unwrap();
        }
        idx.write().unwrap();
        let tree = r.find_tree(idx.write_tree().unwrap()).unwrap();
        let sig = Signature::now(author, &format!("{}@example.com", author.to_lowercase())).unwrap();
        let parent = r.head().ok().and_then(|h| h.peel_to_commit().ok());
        let parents: Vec<&git2::Commit> = parent.iter().collect();
        r.commit(Some("HEAD"), &sig, &sig, msg, &tree, &parents).unwrap()
    }

    /// main: A - B ----- M - D
    ///            \     /
    /// feature:    C1-C2
    pub fn merge_history() -> (tempfile::TempDir, Repository, Vec<Oid>) {
        let (d, r) = repo();
        let a = commit(&r, &[("a.txt", "a\n")], "A", "Tester");
        let b = commit(&r, &[("a.txt", "a\nb\n")], "B", "Tester");
        let bc = r.find_commit(b).unwrap();
        r.branch("feature", &bc, false).unwrap();
        r.set_head("refs/heads/feature").unwrap();
        let c1 = commit(&r, &[("f.txt", "1\n")], "C1", "Claude");
        let c2 = commit(&r, &[("f.txt", "1\n2\n")], "C2\n\nCo-Authored-By: Someone <x@y.z>", "Tester");
        // HEAD may be "master" depending on init.defaultBranch; use whatever B is on.
        let main = if r.find_branch("main", BranchType::Local).is_ok() { "main" } else { "master" };
        r.set_head(&format!("refs/heads/{main}")).unwrap();
        r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap();
        // Merge commit with two parents, tree = feature's tree plus nothing else.
        let sig = Signature::now("Tester", "t@example.com").unwrap();
        let m = {
            let c2c = r.find_commit(c2).unwrap();
            r.commit(Some("HEAD"), &sig, &sig, "Merge feature", &c2c.tree().unwrap(), &[&bc, &c2c]).unwrap()
        };
        drop(bc);
        r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap();
        let dd = commit(&r, &[("a.txt", "a\nb\nd\n")], "D", "Tester");
        (d, r, vec![a, b, c1, c2, m, dd])
    }

    #[test]
    fn log_is_topological_and_pages() {
        let (d, _r, ids) = merge_history();
        let page = log(d.path(), false, 0, PAGE).unwrap();
        let order: Vec<&str> = page.commits.iter().map(|c| c.summary.as_str()).collect();
        assert_eq!(page.commits.len(), 6);
        assert!(!page.more);
        // Children always come before parents.
        let pos = |s: &str| order.iter().position(|x| *x == s).unwrap();
        assert!(pos("D") < pos("Merge feature"));
        assert!(pos("Merge feature") < pos("C2") && pos("C2") < pos("C1") && pos("C1") < pos("B"));
        assert!(pos("Merge feature") < pos("B") && pos("B") < pos("A"));
        let m = &page.commits[pos("Merge feature")];
        assert_eq!(m.parents.len(), 2);
        assert_eq!(m.parents[1], ids[3].to_string());
        // Agent authors and co-author trailers are not flagged unless they name an agent.
        assert!(page.commits[pos("C1")].agent);
        assert!(!page.commits[pos("C2")].agent);

        let p1 = log(d.path(), false, 0, 4).unwrap();
        let p2 = log(d.path(), false, 4, 4).unwrap();
        assert!(p1.more && !p2.more);
        assert_eq!(p1.commits.len() + p2.commits.len(), 6);
        assert_eq!(p2.commits.last().unwrap().summary, "A");
    }

    #[test]
    fn refs_status_and_detail() {
        let (d, r, ids) = merge_history();
        let tip = r.find_commit(ids[1]).unwrap();
        r.tag_lightweight("v1", tip.as_object(), false).unwrap();
        let info = refs(d.path()).unwrap();
        assert!(!info.detached);
        assert_eq!(info.state, "clean");
        assert!(info.branches.iter().any(|b| b.name == "feature" && !b.current));
        assert!(info.branches.iter().any(|b| b.current));
        assert_eq!(info.tags[0].name, "v1");
        assert_eq!(info.tags[0].id, ids[1].to_string());

        std::fs::write(d.path().join("a.txt"), "changed\n").unwrap();
        std::fs::write(d.path().join("new.txt"), "n\n").unwrap();
        std::fs::write(d.path().join(".env"), "SECRET=1\n").unwrap();
        let mut idx = r.index().unwrap();
        idx.add_path(Path::new("new.txt")).unwrap();
        idx.write().unwrap();
        std::fs::write(d.path().join("loose.txt"), "l\n").unwrap();
        let st = status(d.path()).unwrap();
        assert!(st.staged.iter().any(|f| f.path == "new.txt" && f.status == "A"));
        assert!(st.unstaged.iter().any(|f| f.path == "a.txt" && f.status == "M"));
        assert!(st.unstaged.iter().any(|f| f.path == "loose.txt" && f.status == "?"));
        assert!(!st.unstaged.iter().chain(&st.staged).any(|f| f.path == ".env"));

        let det = commit_detail(d.path(), &ids[2].to_string()).unwrap();
        assert_eq!(det.commit.summary, "C1");
        assert_eq!(det.files.len(), 1);
        assert_eq!(det.files[0].path, "f.txt");
        let lines = commit_file_diff(d.path(), &ids[3].to_string()[..8], "f.txt").unwrap();
        assert!(lines.iter().any(|l| l.kind == '+' && l.text == "2"));
        assert!(commit_file_diff(d.path(), &ids[3].to_string(), ".env").is_err());
        assert!(commit_detail(d.path(), "--force").is_err());
    }

    #[test]
    fn ten_thousand_commits_page_quickly() {
        let (d, _r) = repo();
        // fast-import writes a pack, like a real repository (loose objects would
        // make this test about the disk, not the walk).
        let mut script = String::new();
        for i in 0..10_000 {
            let msg = format!("c{i}");
            script.push_str(&format!("commit refs/heads/main\ncommitter T <t@example.com> {} +0000\ndata {}\n{}\n", 1_600_000_000 + i, msg.len(), msg));
            if i == 0 {
                script.push_str("deleteall\n");
            }
            script.push('\n');
        }
        let mut child = std::process::Command::new("git")
            .args(["fast-import", "--quiet"])
            .current_dir(d.path())
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("git is installed");
        use std::io::Write;
        child.stdin.take().unwrap().write_all(script.as_bytes()).unwrap();
        assert!(child.wait().unwrap().success());
        std::fs::write(d.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();

        let t = std::time::Instant::now();
        let mut skip = 0;
        let mut first: Option<std::time::Duration> = None;
        loop {
            let p = log(d.path(), true, skip, PAGE).unwrap();
            first.get_or_insert(t.elapsed());
            skip += p.commits.len();
            if !p.more {
                break;
            }
        }
        assert_eq!(skip, 10_000);
        let all = t.elapsed();
        eprintln!("first page {:?}, all 34 pages {:?}", first.unwrap(), all);
        assert!(all.as_secs() < 20, "paging took {all:?}");
    }
}
