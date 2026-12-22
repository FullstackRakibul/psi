use super::*;
use crate::RootPatch;

fn agents() -> Vec<AgentChoice> {
    let a = |id: &str, acp: bool, installed: bool| AgentChoice { id: id.into(), name: id.into(), acp, installed };
    vec![a("pandulipi", true, true), a("opencode", true, true), a("goose", true, true), a("aider", false, true), a("gemini", true, false)]
}

fn home() -> (tempfile::TempDir, MultiRoot) {
    let d = tempfile::tempdir().unwrap();
    let (mut m, _) = MultiRoot::from_infos(vec![]);
    m.add(d.path(), "").unwrap();
    (d, m)
}

#[test]
fn defaults_match_the_build_prompt_and_validate() {
    let r = Routing::default();
    assert_eq!(r.budget, 8000);
    assert_eq!(r.roles["architect"], RoleRoute { agent: "sovereign".into(), model: "reason".into() });
    assert_eq!(r.roles["fix"], RoleRoute { agent: "goose".into(), model: "local".into() });
    r.validate(&agents()).unwrap();
}

#[test]
fn bad_routes_are_refused_with_a_reason() {
    let check = |role: &str, agent: &str, model: &str| {
        let mut r = Routing::default();
        r.roles.insert(role.into(), RoleRoute { agent: agent.into(), model: model.into() });
        r.validate(&agents()).unwrap_err().to_string()
    };
    assert!(check("service", "nobody", "coder").contains("unknown agent"));
    assert!(check("service", "gemini", "coder").contains("not installed"));
    assert!(check("ui", "aider", "coder").contains("terminal"));
    assert!(check("ui", "opencode", "gpt-5").contains("unknown model"));
    assert!(check("review", "pandulipi", "fast").contains("never writes"));
    assert!(check("designer", "sovereign", "fast").contains("unknown role"));
    let r = Routing { budget: 10, ..Default::default() };
    assert!(r.validate(&agents()).unwrap_err().to_string().contains("budget"));
}

#[test]
fn saves_to_the_first_folder_and_loads_back() {
    let (d, m) = home();
    assert_eq!(Routing::load(&m).unwrap(), Routing::default(), "no file: defaults");
    let mut r = Routing::default();
    r.roles.insert("ui".into(), RoleRoute { agent: "pandulipi".into(), model: "fast".into() });
    r.skills_off = vec!["ui-kit".into()];
    r.save(&m, &agents(), Some("ui")).unwrap();
    assert!(d.path().join(".psi/sovereign.json").exists());
    assert_eq!(Routing::load(&m).unwrap(), r);
    // A role missing from the file gets its default.
    std::fs::write(d.path().join(FILE), r#"{"budget":6000,"plan":"always","roles":{}}"#).unwrap();
    let back = Routing::load(&m).unwrap();
    assert_eq!(back.budget, 6000);
    assert_eq!(back.roles.len(), ROLES.len());
}

#[test]
fn an_invalid_route_is_never_written_and_read_only_refuses() {
    let (d, mut m) = home();
    let mut bad = Routing::default();
    bad.roles.insert("service".into(), RoleRoute { agent: "aider".into(), model: "coder".into() });
    assert!(bad.save(&m, &agents(), Some("service")).is_err());
    assert!(!d.path().join(FILE).exists());
    let id = m.infos()[0].id.clone();
    m.update(&id, RootPatch { read_only: Some(true), ..Default::default() }).unwrap();
    assert!(Routing::default().save(&m, &agents(), None).unwrap_err().to_string().contains("read-only"));
}

#[test]
fn every_model_choice_has_a_one_line_reason() {
    for r in ROLES {
        for m in MODELS {
            let w = why(r.id, m.id);
            assert!(w.ends_with('.') && !w.contains('\n') && w.len() < 80, "{w}");
        }
    }
    assert!(why("architect", "reason").contains("Planning"));
    assert_ne!(why("architect", "reason"), why("architect", "fast"), "each choice says its own reason");
}

#[test]
fn a_missing_agent_elsewhere_does_not_block_other_edits() {
    let (_d, m) = home();
    let only = vec![AgentChoice { id: "pandulipi".into(), name: "pandulipi".into(), acp: true, installed: true }];
    let r = Routing { budget: 6000, ..Default::default() };
    r.save(&m, &only, None).unwrap();
    let p = r.problems(&only);
    assert_eq!(p.keys().collect::<Vec<_>>(), ["fix", "ui"], "goose and opencode are missing");
    assert!(r.validate(&only).is_err(), "a run still needs every route");
}
