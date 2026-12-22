//! How an agent connects (Oddity key or its own sign-in), the environment it
//! starts with, and, when it cannot start, exactly why.

use super::{AgentCard, Launch, Route};
use crate::acp::{check_self_approver, in_git_repo};
use crate::install::{check_node, check_uv};
use crate::oddity::{Routes, Settings};
use crate::workspace::MultiRoot;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Connection {
    /// psi injects the gateway route with the odd_… key.
    Oddity,
    /// The agent runs its own login; psi stores nothing.
    Own,
}

/// The user's pick for agents that offer both, saved as `connections.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Choices(pub BTreeMap<String, Connection>);

impl Choices {
    pub fn load(dir: &Path) -> Choices {
        std::fs::read_to_string(dir.join("connections.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        Ok(std::fs::write(dir.join("connections.json"), serde_json::to_string_pretty(self)?)?)
    }
}

/// Everything a start decision depends on.
pub struct Ctx<'a> {
    pub key: Option<&'a str>,
    pub settings: &'a Settings,
    pub routes: &'a Routes,
    pub choices: &'a Choices,
    pub roots: &'a MultiRoot,
}

/// What the Agents view and the composer show for an agent.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ready {
    pub ok: bool,
    pub connection: Connection,
    /// Why it cannot start, in one sentence with the fix.
    pub reason: Option<String>,
}

/// Oddity-only agents use the key, own-only agents their sign-in; for agents
/// that offer both, the user's pick, else the key when there is one.
pub fn connection(card: &AgentCard, ctx: &Ctx) -> Connection {
    match card.route {
        Route::Oddity => Connection::Oddity,
        Route::Own => Connection::Own,
        Route::Both => ctx.choices.0.get(&card.id).copied().unwrap_or(if ctx.key.is_some() { Connection::Oddity } else { Connection::Own }),
    }
}

/// How to start `card` right now: the launch with the route's environment added.
pub fn plan(card: &AgentCard, ctx: &Ctx) -> Result<(Launch, Connection)> {
    let mut launch = card.launch.clone().with_context(|| match &card.hint {
        Some(h) => format!("{} is not installed. {h}", card.name),
        None => format!("install {} from the Agents tab first", card.name),
    })?;
    if ctx.roots.primary().is_none() {
        bail!("include at least one folder in the Context tab first");
    }
    check_program(&launch.program, card)?;
    if card.self_approves {
        check_self_approver(ctx.roots, &card.name)?;
    }
    if card.terminal {
        if let Some(r) = ctx.roots.included().find(|r| !in_git_repo(&r.info.path)) {
            bail!("{} runs in terminal mode without review cards, so it needs git-tracked folders; track \"{}\" in Context first", card.name, r.info.label);
        }
    }
    let conn = connection(card, ctx);
    if conn == Connection::Oddity {
        let key = ctx.key.with_context(|| format!("{} connects through Oddity: add your odd_… key in Settings", card.name))?;
        let route = ctx.routes.get(&card.id).with_context(|| format!("no verified Oddity route for {}; use its own sign-in", card.name))?;
        launch.env.extend(route.env(ctx.settings, key)?);
    }
    Ok((launch, conn))
}

pub fn ready(card: &AgentCard, ctx: &Ctx) -> Ready {
    match plan(card, ctx) {
        Ok((_, connection)) => Ready { ok: true, connection, reason: None },
        Err(e) => Ready { ok: false, connection: connection(card, ctx), reason: Some(format!("{e:#}")) },
    }
}

/// The program exists: Node for npx, uv for uvx, otherwise on PATH or on disk.
fn check_program(program: &str, card: &AgentCard) -> Result<()> {
    let stem = Path::new(program).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    match stem.as_str() {
        "npx" => check_node().map(|_| ()),
        "uvx" => check_uv().map(|_| ()),
        _ if find_program(program).is_some() => Ok(()),
        _ => match &card.hint {
            Some(h) => bail!("`{program}` is not on this computer. {h}"),
            None => bail!("`{program}` is not on this computer; reinstall {} from the Agents tab", card.name),
        },
    }
}

/// Like `which`: an existing path, or the first match on PATH (with PATHEXT on Windows).
pub fn find_program(program: &str) -> Option<PathBuf> {
    let p = Path::new(program);
    if p.components().count() > 1 {
        return p.is_file().then(|| p.to_path_buf());
    }
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT".into()).split(';').map(|e| e.to_lowercase()).collect()
    } else {
        vec![]
    };
    std::env::split_paths(&std::env::var_os("PATH")?).find_map(|dir| {
        let plain = dir.join(program);
        if plain.is_file() {
            return Some(plain);
        }
        exts.iter().map(|e| dir.join(format!("{program}{e}"))).find(|c| c.is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{InstallKind, Source};

    fn card(id: &str, route: Route, program: &str) -> AgentCard {
        AgentCard {
            id: id.into(),
            name: id.into(),
            description: String::new(),
            version: None,
            license: "MIT".into(),
            free: true,
            route,
            icon: None,
            website: None,
            source: Source::Starter,
            install: InstallKind::Manual,
            installed: true,
            update: false,
            self_approves: false,
            terminal: false,
            hint: None,
            launch: Some(Launch { program: program.into(), args: vec![], env: BTreeMap::new() }),
        }
    }

    /// A program that exists on every test machine.
    fn exe() -> String {
        std::env::current_exe().unwrap().to_string_lossy().into_owned()
    }

    #[test]
    fn each_agent_starts_or_says_why() {
        let d = tempfile::tempdir().unwrap();
        let (mut roots, _) = MultiRoot::from_infos(vec![]);
        let (routes, choices) = (Routes::load(None).unwrap(), Choices::default());
        let settings = Settings { model: "llama".into(), ..Settings::default() };
        fn mk<'a>(key: Option<&'a str>, roots: &'a MultiRoot, s: &'a Settings, r: &'a Routes, c: &'a Choices) -> Ctx<'a> {
            Ctx { key, settings: s, routes: r, choices: c, roots }
        }
        macro_rules! ctx {
            ($key:expr, $roots:expr) => {
                mk($key, $roots, &settings, &routes, &choices)
            };
        }

        let goose = card("goose", Route::Oddity, &exe());
        assert!(ready(&goose, &ctx!(Some("odd_k1234567"), &roots)).reason.unwrap().contains("Context"));
        roots.add(d.path(), "").unwrap();
        let r = ready(&goose, &ctx!(None, &roots));
        assert!(!r.ok && r.reason.unwrap().contains("odd_"), "no key");
        let (launch, conn) = plan(&goose, &ctx!(Some("odd_k1234567"), &roots)).unwrap();
        assert_eq!(conn, Connection::Oddity);
        assert_eq!(launch.env["OPENAI_API_KEY"], "odd_k1234567");

        let missing = card("x", Route::Own, "psi-no-such-program-42");
        assert!(ready(&missing, &ctx!(None, &roots)).reason.unwrap().contains("not on this computer"));
        let none = AgentCard { launch: None, hint: Some("Get it at example.org".into()), ..missing };
        assert!(ready(&none, &ctx!(None, &roots)).reason.unwrap().contains("example.org"));

        let term = AgentCard { terminal: true, ..card("aider", Route::Own, &exe()) };
        assert!(ready(&term, &ctx!(None, &roots)).reason.unwrap().contains("git-tracked"), "terminal mode needs git");
        git2::Repository::init(d.path()).unwrap();
        assert!(ready(&term, &ctx!(None, &roots)).ok);

        let both = card("qwen-code", Route::Both, &exe());
        assert_eq!(connection(&both, &ctx!(None, &roots)), Connection::Own);
        assert_eq!(connection(&both, &ctx!(Some("odd_k1234567"), &roots)), Connection::Oddity);
        let picked = Choices([("qwen-code".to_string(), Connection::Own)].into());
        let c = Ctx { choices: &picked, ..ctx!(Some("odd_k1234567"), &roots) };
        let (launch, _) = plan(&both, &c).unwrap();
        assert!(!launch.env.contains_key("OPENAI_API_KEY"), "own sign-in gets no key");
    }

    #[test]
    fn choices_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let c = Choices([("cline".to_string(), Connection::Own)].into());
        c.save(d.path()).unwrap();
        assert_eq!(Choices::load(d.path()), c);
    }
}
