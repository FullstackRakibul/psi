use super::*;
use crate::RootPatch;

fn home() -> (tempfile::TempDir, MultiRoot) {
    let d = tempfile::tempdir().unwrap();
    let (mut m, _) = MultiRoot::from_infos(vec![]);
    m.add(d.path(), "").unwrap();
    (d, m)
}

#[test]
fn starter_skills_are_written_once_and_load_back() {
    let (d, m) = home();
    assert!(load(&m, &[]).is_empty());
    let made = create_starter(&m).unwrap();
    assert_eq!(made, ["architecture", "business-rules", "code-style", "commands", "ui-kit"]);
    assert!(create_starter(&m).unwrap().is_empty(), "existing files are kept");
    let skills = load(&m, &["ui-kit".to_string()]);
    assert_eq!(skills.len(), 5);
    assert!(skills.iter().all(|s| s.problem.is_none()), "{skills:?}");
    let rules = &skills[1];
    assert_eq!((rules.name.as_str(), rules.rel.as_str()), ("Business rules", ".psi/skills/business-rules.md"));
    assert_eq!(rules.roles, ["architect", "service", "review"]);
    assert!(rules.file.ends_with("/.psi/skills/business-rules.md") && rules.file.starts_with(&slash(d.path())));
    assert!(!skills[4].enabled, "switched off in the routing table");
    let ui: Vec<&str> = for_role(&skills, "ui").iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ui, ["code-style", "commands"], "ui-kit is off");
}

#[test]
fn problems_are_shown_not_hidden() {
    assert!(parse("x", "just text").problem.unwrap().contains("front matter"));
    assert!(parse("x", "---\nname: X\n").problem.unwrap().contains("not closed"));
    assert!(parse("x", "---\nname: X\nroles: [designer]\n---\n- a\n").problem.unwrap().contains("unknown role"));
    let long = format!("---\nname: X\nroles: ui\n---\n{}", "- line\n".repeat(31));
    assert!(parse("x", &long).problem.unwrap().contains("31 lines"));
    let ok = parse("x", "---\r\nname: \"X\"\r\nroles: ui, fix\r\nroots: [frontend]\r\n---\r\n# Heading\r\n- one\r\n- two\r\n");
    assert_eq!((ok.name.as_str(), ok.roles.len(), ok.roots.clone(), ok.lines.len(), ok.problem), ("X", 2, vec!["frontend".to_string()], 2, None));
}

#[test]
fn only_listed_commands_run() {
    let (_d, m) = home();
    create_starter(&m).unwrap();
    let skills = load(&m, &[]);
    let allowed = commands(&skills);
    assert_eq!(allowed.len(), 4, "the 'Never run…' line is not a command: {allowed:?}");
    check_command(&allowed, "backend", "dotnet build").unwrap();
    check_command(&allowed, "Frontend", "npm  run build").unwrap();
    let not_listed = check_command(&allowed, "backend", "dotnet test").unwrap_err().to_string();
    assert!(not_listed.contains("not in .psi/skills/commands.md for backend") && not_listed.contains("`backend: dotnet test`"), "{not_listed}");
    assert!(check_command(&allowed, "frontend", "dotnet build").is_err(), "listed for another folder");
    let off = load(&m, &["commands".to_string()]);
    assert!(commands(&off).is_empty(), "Commands switched off: nothing runs");
}

#[test]
fn git_migrations_installs_and_chains_never_run_even_when_listed() {
    let listed: Vec<Allowed> = ["git status", "dotnet ef database update", "npm install", "npm run build && rm -rf /"]
        .iter()
        .map(|c| Allowed { root: "app".into(), command: c.to_string() })
        .collect();
    for (cmd, why) in [("git status", "git"), ("dotnet ef database update", "migrations"), ("npm install", "installs"), ("npm run build && rm -rf /", "chaining")] {
        let err = check_command(&listed, "app", cmd).unwrap_err().to_string();
        assert!(err.contains(why), "{cmd}: {err}");
    }
}

#[test]
fn a_read_only_first_folder_refuses_the_starter_set() {
    let (_d, mut m) = home();
    let id = m.infos()[0].id.clone();
    m.update(&id, RootPatch { read_only: Some(true), ..Default::default() }).unwrap();
    assert!(create_starter(&m).unwrap_err().to_string().contains("read-only"));
}
