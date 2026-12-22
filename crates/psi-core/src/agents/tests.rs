use super::*;
use crate::oddity::Routes;

fn reg() -> Registry {
    Registry::parse(include_str!("../../tests/fixtures/registry.json")).unwrap()
}

fn routes() -> Routes {
    Routes::load(None).unwrap()
}

fn custom(id: &str, command: &str, args: &[&str]) -> CustomAgent {
    CustomAgent { id: id.into(), name: id.into(), command: command.into(), args: args.iter().map(|a| a.to_string()).collect(), env: BTreeMap::new(), license: None }
}

#[test]
fn starters_come_first_and_the_registry_wins() {
    let r = reg();
    let cards = catalog(Some(&r), &[], &[], Some("windows-x86_64"), &routes());
    assert_eq!(cards[0].id, "pandulipi");
    assert_eq!(cards[0].route, Route::Oddity);
    assert!(cards[0].launch.is_some(), "pandulipi has a fixed command");
    let qwen = cards.iter().find(|c| c.id == "qwen-code").unwrap();
    assert_eq!(qwen.source, Source::Registry);
    assert_eq!(qwen.version.as_deref(), Some(r.get("qwen-code").unwrap().version.as_str()));
    assert_eq!(qwen.install, InstallKind::Npx);
    assert!(qwen.launch.is_none(), "nothing runs before Install");
    let goose = cards.iter().find(|c| c.id == "goose").unwrap();
    assert_eq!(goose.install, InstallKind::Binary);
    let copilot = cards.iter().find(|c| c.id == "github-copilot-cli").unwrap();
    assert!(copilot.self_approves && !copilot.free);
    let aider = cards.iter().find(|c| c.id == "aider").unwrap();
    assert!(aider.terminal && aider.free && aider.hint.is_some());
    // Registry agents outside the starter table follow, e.g. fast-agent (uvx).
    let fast = cards.iter().position(|c| c.id == "fast-agent").unwrap();
    assert!(fast >= STARTERS.len());
    assert_eq!(cards[fast].install, InstallKind::Uvx);
    // A binary with no sha256 is never offered.
    let linux = catalog(Some(&r), &[], &[], Some("linux-x86_64"), &routes());
    assert_eq!(linux.iter().find(|c| c.id == "cortex-code").unwrap().install, InstallKind::Unavailable);
    // Every card states its licence and route.
    assert!(cards.iter().all(|c| !c.license.is_empty()), "{:?}", cards.iter().filter(|c| c.license.is_empty()).map(|c| &c.id).collect::<Vec<_>>());
}

#[test]
fn custom_agents_win_and_installed_agents_get_a_launch() {
    let r = reg();
    let installed = vec![Installed {
        id: "goose".into(),
        version: "0.0.1".into(),
        kind: "binary".into(),
        program: "C:/apps/goose.exe".into(),
        args: vec!["acp".into()],
        env: BTreeMap::new(),
    }];
    let mine = vec![custom("gemini", "gemini.cmd", &["--acp"]), custom("my-agent", "my-agent", &["--stdio"])];
    let cards = catalog(Some(&r), &mine, &installed, Some("windows-x86_64"), &routes());
    let gemini: Vec<_> = cards.iter().filter(|c| c.id == "gemini").collect();
    assert_eq!(gemini.len(), 1);
    assert_eq!(gemini[0].source, Source::Custom);
    assert_eq!(gemini[0].license, "Apache-2.0", "licence carried from the card it replaces");
    assert_eq!(gemini[0].launch.as_ref().unwrap().program, "gemini.cmd");
    assert_eq!(cards.last().unwrap().id, "my-agent");
    let goose = cards.iter().find(|c| c.id == "goose").unwrap();
    assert!(goose.installed && goose.update);
    assert_eq!(goose.launch.as_ref().unwrap().program, "C:/apps/goose.exe");
}

#[test]
fn offline_with_no_registry_still_lists_the_starters() {
    let cards = catalog(None, &[], &[], None, &routes());
    assert_eq!(cards.len(), STARTERS.len());
    assert!(cards.iter().all(|c| c.source == Source::Starter));
}

#[test]
fn v1_agents_json_is_migrated_once() {
    let d = tempfile::tempdir().unwrap();
    let v1 = r#"[
      {"id":"pandulipi","name":"pandulipi","command":"agent","args":["acp"]},
      {"id":"claude","name":"Claude Code","command":"npx.cmd","args":["-y","@zed-industries/claude-code-acp"]},
      {"id":"gemini","name":"Gemini CLI","command":"gemini.cmd","args":["--experimental-acp"]}
    ]"#;
    std::fs::write(d.path().join("agents.json"), v1).unwrap();
    let list = load_custom(d.path()).unwrap();
    assert_eq!(list[1].args, vec!["-y", "@agentclientprotocol/claude-agent-acp"]);
    assert_eq!(list[2].args, vec!["--acp"]);
    assert_eq!(load_custom(d.path()).unwrap(), list, "saved, and stable on the next start");
    let mut again = list.clone();
    assert!(!migrate(&mut again));
    let fresh = tempfile::tempdir().unwrap();
    assert!(load_custom(fresh.path()).unwrap().is_empty());
}

#[test]
fn free_means_an_open_licence() {
    assert!(is_free("MIT") && is_free("Apache-2.0") && is_free("GPL-3.0-or-later"));
    assert!(!is_free("proprietary") && !is_free(""));
}
