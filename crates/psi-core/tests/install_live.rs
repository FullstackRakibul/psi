//! Real installs from the live ACP Registry into a temp folder. Needs the
//! network and Node 18+, so it is ignored by default:
//! `cargo test -p psi-core --test install_live -- --ignored --nocapture`

use psi_core::agents::catalog;
use psi_core::install::{install, installed, uninstall};
use psi_core::registry::{platform, Registry};

#[tokio::test]
#[ignore]
async fn installs_and_uninstalls_one_npx_and_one_binary_agent() {
    let d = tempfile::tempdir().unwrap();
    let reg = Registry::refresh(&d.path().join("registry.json")).await.unwrap();
    println!("registry {} with {} agents", reg.version, reg.agents.len());
    let dir = d.path().join("agents");

    let qwen = reg.get("qwen-code").unwrap();
    let npx = install(&dir, qwen, platform()).await.unwrap();
    println!("npx: {} {}", npx.program, npx.args.join(" "));
    assert_eq!(npx.kind, "npx");

    let goose = reg.get("goose").unwrap();
    let bin = install(&dir, goose, platform()).await.unwrap();
    println!("binary: {} {}", bin.program, bin.args.join(" "));
    assert!(std::path::Path::new(&bin.program).is_file());
    let out = std::process::Command::new(&bin.program).arg("--version").output().unwrap();
    println!("goose --version: {}", String::from_utf8_lossy(&out.stdout).trim());
    assert!(out.status.success());

    let cards = catalog(Some(&reg), &[], &installed(&dir), platform(), &psi_core::oddity::Routes::load(None).unwrap());
    assert!(cards.iter().filter(|c| c.installed).count() == 2);
    assert!(cards.iter().find(|c| c.id == "goose").unwrap().launch.is_some());

    uninstall(&dir, "qwen-code").unwrap();
    uninstall(&dir, "goose").unwrap();
    assert!(installed(&dir).is_empty());
    assert!(!dir.join("goose").exists() && !dir.join("qwen-code").exists());
}
