//! MultiRoot rules, in two separate temp folders (never a real project).

use super::*;

struct Two {
    _a: tempfile::TempDir,
    _b: tempfile::TempDir,
    m: MultiRoot,
    back: String,
    front: String,
}

fn two() -> Two {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(a.path().join("Program.cs"), "class P {}").unwrap();
    std::fs::write(a.path().join(".env"), "SECRET=1").unwrap();
    std::fs::create_dir_all(b.path().join("src")).unwrap();
    std::fs::write(b.path().join("src/App.vue"), "<template/>").unwrap();
    let mut m = MultiRoot::default();
    let back = m.add(a.path(), "Backend").unwrap().id;
    let front = m.add(b.path(), "Frontend").unwrap().id;
    Two { _a: a, _b: b, m, back, front }
}

fn path(t: &Two, id: &str, rel: &str) -> PathBuf {
    t.m.root(id).unwrap().info.path.join(rel)
}

#[test]
fn resolves_across_roots() {
    let t = two();
    let r = t.m.guard(path(&t, &t.front, "src/App.vue")).unwrap();
    assert_eq!((r.root.as_str(), r.rel.as_str()), (t.front.as_str(), "src/App.vue"));
    assert_eq!(t.m.read(path(&t, &t.back, "Program.cs")).unwrap(), "class P {}");
    // Relative paths are taken against the primary root, as ACP's cwd.
    assert_eq!(t.m.guard("Program.cs").unwrap().root, t.back);
    assert_eq!(t.m.tree().iter().filter(|e| e.root == t.front).count(), 2);
}

#[test]
fn refuses_escape_secrets_and_git() {
    let t = two();
    let outside = t.m.guard(path(&t, &t.back, "../elsewhere.txt")).unwrap_err().to_string();
    assert!(outside.contains("outside the included folders"), "{outside}");
    assert!(t.m.guard("../../x").is_err());
    assert!(t.m.read(path(&t, &t.back, ".env")).unwrap_err().to_string().contains(".env"));
    assert!(t.m.write(path(&t, &t.front, ".git/config"), "x").is_err());
    assert!(t.m.write(path(&t, &t.front, ".env.local"), "x").is_err());
}

#[test]
fn read_only_root_refuses_writes() {
    let mut t = two();
    t.m.update(&t.back, RootPatch { read_only: Some(true), ..Default::default() }).unwrap();
    assert!(t.m.read(path(&t, &t.back, "Program.cs")).is_ok());
    let e = t.m.write(path(&t, &t.back, "New.cs"), "x").unwrap_err().to_string();
    assert!(e.contains("read-only"), "{e}");
    assert!(t.m.remove_path(path(&t, &t.back, "Program.cs")).is_err());
    assert!(t.m.rename(path(&t, &t.back, "Program.cs"), path(&t, &t.back, "P.cs")).is_err());
    // The other root still writes.
    t.m.write(path(&t, &t.front, "src/New.vue"), "<template/>").unwrap();
}

#[test]
fn excluded_root_is_refused_and_leaves_the_tree() {
    let mut t = two();
    t.m.update(&t.front, RootPatch { included: Some(false), ..Default::default() }).unwrap();
    let e = t.m.read(path(&t, &t.front, "src/App.vue")).unwrap_err().to_string();
    assert!(e.contains("excluded"), "{e}");
    assert!(t.m.tree().iter().all(|e| e.root == t.back));
    // Excluding the primary root moves cwd to the next included one.
    t.m.update(&t.front, RootPatch { included: Some(true), ..Default::default() }).unwrap();
    t.m.update(&t.back, RootPatch { included: Some(false), ..Default::default() }).unwrap();
    assert_eq!(t.m.primary().unwrap().info.id, t.front);
    assert!(!t.m.context_note().contains("Backend"));
    assert!(t.m.context_note().contains("(Frontend): read and write"));
}

#[test]
fn add_remove_and_overlap() {
    let mut t = two();
    let inner = path(&t, &t.front, "src");
    assert!(t.m.add(&inner, "").unwrap_err().to_string().contains("overlaps"));
    let file = path(&t, &t.back, "Program.cs");
    t.m.remove(&t.back.clone()).unwrap();
    assert!(file.exists(), "removing a folder from the context never deletes files");
    assert!(t.m.guard(&file).is_err());
    assert!(t.m.rename(path(&t, &t.front, "src/App.vue"), &file).is_err());
    // Stored cards round-trip; a vanished folder comes back as missing.
    let mut infos = t.m.infos();
    infos.push(RootInfo { id: "r9".into(), path: PathBuf::from("Z:/does/not/exist"), label: "gone".into(), role: String::new(), included: true, read_only: false });
    let (m2, missing) = MultiRoot::from_infos(infos);
    assert_eq!(m2.infos(), t.m.infos());
    assert_eq!(missing.len(), 1);
}
