use super::*;
use crate::workspace::slash;
use std::fs;

fn roots(paths: &[&Path]) -> MultiRoot {
    let (mut m, _) = MultiRoot::from_infos(vec![]);
    for p in paths {
        m.add(p, "").unwrap();
    }
    m
}

#[test]
fn finds_new_changed_and_deleted_files_but_not_psi_writes() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("keep.txt"), "same").unwrap();
    fs::write(d.path().join("edit.txt"), "one").unwrap();
    fs::write(d.path().join("gone.txt"), "bye").unwrap();
    let m = roots(&[d.path()]);
    let before = Snapshot::take(&m);
    fs::write(d.path().join("edit.txt"), "one and two").unwrap();
    fs::remove_file(d.path().join("gone.txt")).unwrap();
    fs::write(d.path().join("new.txt"), "hello").unwrap();
    fs::write(d.path().join("psi.txt"), "staged then approved").unwrap();
    let psi: HashSet<String> = [slash(&d.path().join("psi.txt"))].into();
    let rows = before.compare(&Snapshot::take(&m), &psi);
    let got: Vec<(String, String, bool)> = rows.iter().map(|(f, _)| (f.rel.clone(), f.status.clone(), f.revertable)).collect();
    assert_eq!(
        got,
        vec![("edit.txt".into(), "M".into(), false), ("gone.txt".into(), "D".into(), false), ("new.txt".into(), "A".into(), true)],
        "not tracked by git: only a new file can be reverted (deleted)"
    );

    let list = Outside::default();
    list.add(rows).unwrap();
    let new = slash(&d.path().join("new.txt"));
    list.revert(&m, &new).unwrap();
    assert!(!d.path().join("new.txt").exists());
    let edit = slash(&d.path().join("edit.txt"));
    assert!(list.revert(&m, &edit).unwrap_err().to_string().contains("not tracked by git"));
    assert_eq!(list.keep(None).unwrap(), 2);
}

#[test]
fn git_folders_revert_to_the_state_before_the_turn() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("clean.txt"), "committed\n").unwrap();
    fs::write(d.path().join("dirty.txt"), "committed\n").unwrap();
    crate::git::track(d.path()).unwrap();
    // Changed before the turn: Revert must bring back this text, not the commit.
    fs::write(d.path().join("dirty.txt"), "my own work\n").unwrap();
    let m = roots(&[d.path()]);
    let before = Snapshot::take(&m);
    fs::write(d.path().join("clean.txt"), "agent wrote this\n").unwrap();
    fs::write(d.path().join("dirty.txt"), "agent wrote over it\n").unwrap();
    let rows = before.compare(&Snapshot::take(&m), &HashSet::new());
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|(f, _)| f.revertable && f.status == "M"));
    let list = Outside::default();
    list.add(rows).unwrap();
    for f in ["clean.txt", "dirty.txt"] {
        list.revert(&m, &slash(&d.path().join(f))).unwrap();
    }
    assert_eq!(fs::read_to_string(d.path().join("clean.txt")).unwrap(), "committed\n");
    assert_eq!(fs::read_to_string(d.path().join("dirty.txt")).unwrap(), "my own work\n");
    assert!(list.list().unwrap().is_empty());
}

#[test]
fn excluded_folders_are_not_watched() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let mut m = roots(&[a.path(), b.path()]);
    let id = m.infos()[1].id.clone();
    m.update(&id, crate::RootPatch { included: Some(false), ..Default::default() }).unwrap();
    let before = Snapshot::take(&m);
    fs::write(b.path().join("x.txt"), "x").unwrap();
    assert!(before.compare(&Snapshot::take(&m), &HashSet::new()).is_empty());
}
