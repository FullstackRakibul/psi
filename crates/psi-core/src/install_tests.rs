//! Installer tests: archives built in memory, installed into temp folders.

use super::*;
use crate::registry::Distribution;
use std::io::Write;

fn agent(id: &str) -> RegAgent {
    RegAgent {
        id: id.into(),
        name: id.into(),
        version: "1.0.0".into(),
        description: String::new(),
        repository: None,
        website: None,
        authors: vec![],
        license: "MIT".into(),
        icon: None,
        distribution: Distribution::default(),
    }
}

fn sha(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn target(archive: &str, cmd: &str, bytes: &[u8]) -> BinaryTarget {
    BinaryTarget { archive: archive.into(), cmd: cmd.into(), args: vec!["acp".into()], env: BTreeMap::new(), sha256: Some(sha(bytes)) }
}

fn zip_with(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in files {
        w.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
        w.write_all(body).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn tar_gz_with(name: &str, body: &[u8]) -> Vec<u8> {
    let mut t = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
    let mut h = tar::Header::new_gnu();
    h.set_size(body.len() as u64);
    h.set_mode(0o644);
    h.set_cksum();
    t.append_data(&mut h, name, body).unwrap();
    t.into_inner().unwrap().finish().unwrap()
}

#[test]
fn zip_installs_runs_from_its_folder_and_uninstalls() {
    let d = tempfile::tempdir().unwrap();
    let bytes = zip_with(&[("goose-package/goose.exe", b"MZ fake"), ("goose-package/README", b"hi")]);
    let a = agent("goose");
    let inst = install_bytes(d.path(), &a, &target("https://x/goose.zip", "./goose-package\\goose.exe", &bytes), &bytes).unwrap();
    assert_eq!(inst.kind, "binary");
    assert!(Path::new(&inst.program).starts_with(d.path().join("goose").join("1.0.0")));
    assert_eq!(std::fs::read(&inst.program).unwrap(), b"MZ fake");
    assert_eq!(inst.args, vec!["acp"]);
    assert_eq!(installed(d.path()), vec![inst]);
    uninstall(d.path(), "goose").unwrap();
    assert!(installed(d.path()).is_empty());
    assert!(!d.path().join("goose").exists());
}

#[test]
fn sha256_mismatch_refuses_and_leaves_nothing() {
    let d = tempfile::tempdir().unwrap();
    let bytes = zip_with(&[("tool", b"binary")]);
    let mut t = target("https://x/tool.zip", "tool", &bytes);
    t.sha256 = Some("0".repeat(64));
    let err = install_bytes(d.path(), &agent("tool"), &t, &bytes).unwrap_err().to_string();
    assert!(err.contains("sha256"), "{err}");
    assert!(installed(d.path()).is_empty());
    assert!(!d.path().join("tool").exists());
    t.sha256 = None;
    assert!(install_bytes(d.path(), &agent("tool"), &t, &bytes).is_err(), "no checksum, no install");
}

#[test]
fn tar_gz_and_raw_binaries_install() {
    let d = tempfile::tempdir().unwrap();
    let tgz = tar_gz_with("opencode", b"#!/bin/sh");
    let inst = install_bytes(d.path(), &agent("opencode"), &target("https://x/oc.tar.gz", "./opencode", &tgz), &tgz).unwrap();
    assert_eq!(std::fs::read(&inst.program).unwrap(), b"#!/bin/sh");
    let raw = b"raw exe".to_vec();
    let inst = install_bytes(d.path(), &agent("sigit"), &target("https://x/sigit-win.exe", "./sigit.exe", &raw), &raw).unwrap();
    assert_eq!(std::fs::read(&inst.program).unwrap(), raw);
    assert_eq!(installed(d.path()).len(), 2);
}

#[test]
fn unsafe_paths_are_refused() {
    let d = tempfile::tempdir().unwrap();
    let evil = zip_with(&[("../escape.txt", b"x")]);
    assert!(install_bytes(d.path(), &agent("evil"), &target("https://x/e.zip", "escape.txt", &evil), &evil).is_err());
    assert!(!d.path().parent().unwrap().join("escape.txt").exists());
    let ok = zip_with(&[("a", b"x")]);
    assert!(install_bytes(d.path(), &agent("evil"), &target("https://x/e.zip", "../../a", &ok), &ok).is_err());
    assert!(install_bytes(d.path(), &agent("../up"), &target("https://x/e.zip", "a", &ok), &ok).is_err());
    assert!(uninstall(d.path(), "..").is_err());
}
