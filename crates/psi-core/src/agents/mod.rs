//! The Agents list: the ACP Registry, merged with the curated starter table
//! and the user's own agents.json (custom agents win), plus what is installed.
//! Also how to start an agent, and the v1 → v2 agents.json migration.

pub mod connect;
mod starter;

use crate::install::Installed;
use crate::oddity::Routes;
use crate::registry::{RegAgent, Registry};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use starter::{starter, STARTERS};
use std::collections::BTreeMap;
use std::path::Path;

/// How an agent reaches a model.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Route {
    /// Through the Oddity gateway with your odd_… key.
    Oddity,
    /// The agent's own sign-in, kept in its own config.
    Own,
    /// Either.
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Registry,
    Starter,
    Custom,
}

/// What Install does for this agent on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallKind {
    Npx,
    Uvx,
    Binary,
    /// The user installs it (see `hint`), or it is a custom command.
    Manual,
    /// No build for this computer, or no sha256 for the build.
    Unavailable,
}

/// An entry of agents.json: anything that speaks ACP over stdio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomAgent {
    pub id: String,
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCard {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: Option<String>,
    pub license: String,
    /// An open source licence: the "Free" filter.
    pub free: bool,
    pub route: Route,
    pub icon: Option<String>,
    pub website: Option<String>,
    pub source: Source,
    pub install: InstallKind,
    pub installed: bool,
    /// Installed, and the registry has a newer version.
    pub update: bool,
    pub self_approves: bool,
    pub terminal: bool,
    pub hint: Option<String>,
    /// How to start it; None until it is installed.
    pub launch: Option<Launch>,
}

/// Licences the "Free" filter accepts: OSI-approved, plus FSL, which turns MIT after two years.
pub fn is_free(license: &str) -> bool {
    let l = license.to_ascii_uppercase();
    ["MIT", "APACHE", "BSD", "MPL", "GPL", "ISC", "UNLICENSE", "FSL-1.1-MIT", "0BSD", "ZLIB"].iter().any(|f| l.contains(f))
}

/// Read agents.json (creating an empty one), migrating v1 commands in place.
pub fn load_custom(dir: &Path) -> Result<Vec<CustomAgent>> {
    let file = dir.join("agents.json");
    if !file.exists() {
        std::fs::write(&file, "[]\n")?;
    }
    let text = std::fs::read_to_string(&file)?;
    let mut list: Vec<CustomAgent> = serde_json::from_str(&text).with_context(|| format!("{} is not a valid agent list", file.display()))?;
    if migrate(&mut list) {
        std::fs::write(&file, serde_json::to_string_pretty(&list)?)?;
    }
    Ok(list)
}

/// v1 → v2: Gemini's `--experimental-acp` is `--acp`; the Claude adapter moved
/// to `@agentclientprotocol/claude-agent-acp`. True when anything changed.
pub fn migrate(list: &mut [CustomAgent]) -> bool {
    let mut changed = false;
    for a in list {
        for arg in &mut a.args {
            let new = match arg.as_str() {
                "--experimental-acp" => "--acp".to_string(),
                s if s.starts_with("@zed-industries/claude-code-acp") => s.replace("@zed-industries/claude-code-acp", "@agentclientprotocol/claude-agent-acp"),
                _ => continue,
            };
            *arg = new;
            changed = true;
        }
    }
    changed
}

/// Starter agents first (in table order), then the rest of the registry by
/// name, then custom agents. A custom agent replaces any card with its id.
pub fn catalog(reg: Option<&Registry>, custom: &[CustomAgent], installed: &[Installed], platform: Option<&str>, routes: &Routes) -> Vec<AgentCard> {
    let find = |id: &str| reg.and_then(|r| r.get(id));
    let mut cards: Vec<AgentCard> = STARTERS.iter().map(|s| from_starter(s, find(s.id), platform, routes)).collect();
    let mut rest: Vec<&RegAgent> = reg.map(|r| r.agents.iter().filter(|a| starter(&a.id).is_none()).collect()).unwrap_or_default();
    rest.sort_by_key(|a| a.name.to_lowercase());
    cards.extend(rest.into_iter().map(|a| AgentCard { route: route_for(Route::Both, routes.has(&a.id)), ..from_registry(a, platform) }));
    for c in custom {
        let card = from_custom(c, cards.iter().find(|x| x.id == c.id));
        match cards.iter_mut().find(|x| x.id == c.id) {
            Some(slot) => *slot = card,
            None => cards.push(card),
        }
    }
    for card in &mut cards {
        let Some(inst) = installed.iter().find(|i| i.id == card.id) else { continue };
        if card.source == Source::Custom {
            continue;
        }
        card.installed = true;
        card.update = card.version.as_deref().is_some_and(|v| v != inst.version);
        card.launch = Some(Launch { program: inst.program.clone(), args: inst.args.clone(), env: inst.env.clone() });
    }
    cards
}

/// What Install would use for this agent here: npx, then uvx, then a checked binary.
pub fn install_kind(a: &RegAgent, platform: Option<&str>) -> InstallKind {
    let d = &a.distribution;
    if d.npx.is_some() {
        return InstallKind::Npx;
    }
    if d.uvx.is_some() {
        return InstallKind::Uvx;
    }
    match platform.and_then(|p| a.binary_for(p)) {
        Some(t) if t.sha256.is_some() => InstallKind::Binary,
        _ => InstallKind::Unavailable,
    }
}

fn from_registry(a: &RegAgent, platform: Option<&str>) -> AgentCard {
    let kind = install_kind(a, platform);
    AgentCard {
        id: a.id.clone(),
        name: a.name.clone(),
        description: a.description.clone(),
        version: Some(a.version.clone()),
        license: a.license.clone(),
        free: is_free(&a.license),
        route: Route::Own,
        icon: a.icon.clone(),
        website: a.website.clone().or_else(|| a.repository.clone()),
        source: Source::Registry,
        install: kind,
        installed: false,
        update: false,
        self_approves: false,
        terminal: false,
        hint: (kind == InstallKind::Unavailable).then(|| "No checked build for this computer in the registry.".to_string()),
        launch: None,
    }
}

/// The route a card offers: the table's access, but only own sign-in when
/// there is no verified Oddity route for the agent.
pub fn route_for(access: Route, has_route: bool) -> Route {
    match (access, has_route) {
        (_, false) => Route::Own,
        (Route::Oddity, true) => Route::Oddity,
        (_, true) => Route::Both,
    }
}

fn from_starter(s: &starter::Starter, reg: Option<&RegAgent>, platform: Option<&str>, routes: &Routes) -> AgentCard {
    let mut card = match reg {
        Some(a) => from_registry(a, platform),
        None => AgentCard {
            id: s.id.into(),
            name: s.name.into(),
            description: s.description.into(),
            version: None,
            license: s.license.into(),
            free: is_free(s.license),
            route: Route::Own,
            icon: None,
            website: None,
            source: Source::Starter,
            install: InstallKind::Manual,
            installed: false,
            update: false,
            self_approves: false,
            terminal: false,
            hint: s.hint.map(String::from),
            launch: s.command.map(|(p, args)| Launch { program: p.into(), args: args.iter().map(|a| a.to_string()).collect(), env: BTreeMap::new() }),
        },
    };
    if card.license.is_empty() {
        card.license = s.license.into();
        card.free = is_free(s.license);
    }
    card.route = route_for(s.access, routes.has(s.id));
    card.self_approves = s.self_approves;
    card.terminal = s.terminal;
    card
}

fn from_custom(c: &CustomAgent, under: Option<&AgentCard>) -> AgentCard {
    let license = c.license.clone().or_else(|| under.map(|u| u.license.clone())).unwrap_or_default();
    AgentCard {
        id: c.id.clone(),
        name: c.name.clone(),
        description: under.map(|u| u.description.clone()).unwrap_or_default(),
        version: None,
        free: is_free(&license),
        license,
        route: under.map_or(Route::Own, |u| u.route),
        icon: under.and_then(|u| u.icon.clone()),
        website: under.and_then(|u| u.website.clone()),
        source: Source::Custom,
        install: InstallKind::Manual,
        installed: true,
        update: false,
        self_approves: under.is_some_and(|u| u.self_approves),
        terminal: false,
        hint: None,
        launch: Some(Launch { program: c.command.clone(), args: c.args.clone(), env: c.env.clone() }),
    }
}

#[cfg(test)]
mod tests;
