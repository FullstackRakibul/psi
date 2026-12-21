//! Tests for git::log, in throwaway repos (never a real project).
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
