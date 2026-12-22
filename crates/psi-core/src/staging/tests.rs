//! Staging rules, in temp folders (never a real project).

use super::*;
use crate::RootPatch;
use std::path::PathBuf;

struct Setup {
    _dir: tempfile::TempDir,
    m: MultiRoot,
    id: String,
    root: PathBuf,
}

fn setup() -> Setup {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(dir.path().join(".env"), "SECRET=1").unwrap();
    let mut m = MultiRoot::default();
    let id = m.add(dir.path(), "Backend").unwrap().id;
    let root = m.root(&id).unwrap().info.path.clone();
    Setup { _dir: dir, m, id, root }
}

fn p(s: &Setup, rel: &str) -> String {
    s.root.join(rel).to_string_lossy().into_owned()
}

#[test]
fn staged_writes_never_touch_disk_until_approved() {
    let s = setup();
    let st = Staging::default();
    let changed = st.stage(&s.m, &p(&s, "a.txt"), "one\nTWO\nthree\n").unwrap();
    let created = st.stage(&s.m, &p(&s, "src/new.txt"), "new\n").unwrap();
    assert_eq!((changed.status.as_str(), changed.added, changed.deleted), ("M", 2, 1));
    assert_eq!((created.status.as_str(), created.added), ("A", 1));
    assert_eq!(std::fs::read_to_string(s.root.join("a.txt")).unwrap(), "one\ntwo\n", "disk is untouched");
    assert!(!s.root.join("src/new.txt").exists());
    assert_eq!(st.read(&s.m, &p(&s, "a.txt")).as_deref(), Some("one\nTWO\nthree\n"), "the agent reads its own edit");
    let diff = st.diff(&changed.path).unwrap();
    assert!(diff.iter().any(|l| l.kind == '-' && l.text == "two"));

    let saved = st.approve(&s.m, None).unwrap();
    assert_eq!(saved.len(), 2);
    assert_eq!(std::fs::read_to_string(s.root.join("a.txt")).unwrap(), "one\nTWO\nthree\n");
    assert_eq!(std::fs::read_to_string(s.root.join("src/new.txt")).unwrap(), "new\n");
    assert!(st.is_empty());
}

#[test]
fn the_first_disk_text_is_kept_across_rewrites() {
    let s = setup();
    let st = Staging::default();
    st.stage(&s.m, &p(&s, "a.txt"), "draft 1\n").unwrap();
    let f = st.stage(&s.m, &p(&s, "a.txt"), "one\ntwo\nthree\n").unwrap();
    assert_eq!((f.added, f.deleted), (1, 0), "diffed against disk, not against draft 1");
}

#[test]
fn discard_drops_staging_and_leaves_disk() {
    let s = setup();
    let st = Staging::default();
    let a = st.stage(&s.m, &p(&s, "a.txt"), "changed\n").unwrap();
    st.stage(&s.m, &p(&s, "b.txt"), "new\n").unwrap();
    assert_eq!(st.discard(Some(std::slice::from_ref(&a.path))).unwrap(), 1);
    assert_eq!(st.list().unwrap().len(), 1, "only the named file is dropped");
    assert_eq!(st.discard(None).unwrap(), 1);
    assert!(st.is_empty());
    assert_eq!(std::fs::read_to_string(s.root.join("a.txt")).unwrap(), "one\ntwo\n");
    assert!(!s.root.join("b.txt").exists());
}

#[test]
fn the_guard_refuses_at_stage_time() {
    let s = setup();
    let st = Staging::default();
    assert!(st.stage(&s.m, &p(&s, ".env"), "X=1").is_err(), ".env is never staged");
    assert!(st.stage(&s.m, &p(&s, ".git/config"), "x").is_err(), ".git is never staged");
    let outside = tempfile::tempdir().unwrap();
    assert!(st.stage(&s.m, &outside.path().join("x.txt").to_string_lossy(), "x").is_err());
    let mut ro = setup();
    ro.m.update(&ro.id, RootPatch { read_only: Some(true), ..Default::default() }).unwrap();
    let err = st.stage(&ro.m, &p(&ro, "a.txt"), "x").unwrap_err().to_string();
    assert!(err.contains("read-only"), "{err}");
    assert!(st.is_empty());
}

#[test]
fn approve_checks_the_guard_again() {
    let mut s = setup();
    let st = Staging::default();
    st.stage(&s.m, &p(&s, "a.txt"), "changed\n").unwrap();
    s.m.update(&s.id, RootPatch { read_only: Some(true), ..Default::default() }).unwrap();
    let err = st.approve(&s.m, None).unwrap_err().to_string();
    assert!(err.contains("read-only"), "{err}");
    assert_eq!(st.list().unwrap().len(), 1, "a refused file stays staged");
    assert_eq!(std::fs::read_to_string(s.root.join("a.txt")).unwrap(), "one\ntwo\n");
}
