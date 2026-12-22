//! The routing table in `<first root>/.psi/sovereign.json`: the per-step token
//! budget, when to plan, and the agent and model of each role. Missing file →
//! the defaults below. Every change is validated here, never in the UI.

use crate::workspace::MultiRoot;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The planner itself: the agent of roles that never write.
pub const SOVEREIGN: &str = "sovereign";
pub const FILE: &str = ".psi/sovereign.json";

/// A role Sovereign can give a step.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub writes: bool,
    pub process: &'static str,
    /// Skills this role receives by default.
    pub skills: &'static [&'static str],
}

pub const ROLES: &[RoleInfo] = &[
    RoleInfo { id: "architect", name: "Architect", icon: "compass", writes: false, process: "Read brief + rules → write the plan and the file list. No writes.", skills: &["architecture", "business-rules"] },
    RoleInfo { id: "service", name: "Service builder", icon: "server", writes: true, process: "Read backend sections → write → `dotnet build` → fix once if red.", skills: &["architecture", "code-style", "commands", "business-rules"] },
    RoleInfo { id: "ui", name: "UI builder", icon: "layout", writes: true, process: "Read frontend sections → write → `npm run build` → screenshot.", skills: &["ui-kit", "code-style", "commands"] },
    RoleInfo { id: "fix", name: "Small fix", icon: "wrench", writes: true, process: "One file, one change, then the folder's check command.", skills: &["code-style", "commands"] },
    RoleInfo { id: "review", name: "Reviewer", icon: "eye", writes: false, process: "Read the diff only → check every business rule and style rule → pass or list problems.", skills: &["business-rules", "code-style"] },
];

/// An Oddity route id, not a vendor version.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: &'static str,
    pub hint: &'static str,
    /// Relative cost, 0 = free.
    pub cost: u8,
}

pub const MODELS: &[ModelInfo] = &[
    ModelInfo { id: "reason", hint: "strongest reasoning route (Claude / GPT class)", cost: 3 },
    ModelInfo { id: "coder", hint: "code model (DeepSeek / Qwen coder class)", cost: 2 },
    ModelInfo { id: "fast", hint: "cheap and quick (Gemini Flash / Llama class)", cost: 1 },
    ModelInfo { id: "local", hint: "Qwen on the Mac Mini through Ollama, free and private", cost: 0 },
];

pub fn role(id: &str) -> Option<&'static RoleInfo> {
    ROLES.iter().find(|r| r.id == id)
}

/// The one-line reason shown under every model choice: why this route fits
/// (or does not fit) this role. What the route is comes from [`MODELS`].
pub fn why(role_id: &str, model: &str) -> String {
    match (role_id, model) {
        ("architect", "reason") => "Planning across folders needs the strongest reasoning.",
        ("review", "fast") => "Reading one diff against the rules is a quick job.",
        ("service" | "ui", "coder") => "The cheapest route that writes C# and Vue well.",
        ("fix", "local") => "One file, one change: free and private on your own machine.",
        (_, "reason") => "The strongest route, and the most expensive.",
        (_, "coder") => "A code model at low cost; less careful at planning.",
        (_, "fast") => "Cheap and quick; may miss details in larger work.",
        (_, "local") => "Free and private, but slower and weaker than the others.",
        _ => "Not an Oddity route.",
    }
    .to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RoleRoute {
    pub agent: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Routing {
    /// Tokens of context per step.
    pub budget: u32,
    /// "always": every request is planned.
    pub plan: String,
    pub roles: BTreeMap<String, RoleRoute>,
    /// Skills switched off in the Sovereign view.
    #[serde(default, rename = "skillsOff", skip_serializing_if = "Vec::is_empty")]
    pub skills_off: Vec<String>,
}

impl Default for Routing {
    fn default() -> Self {
        let r = |agent: &str, model: &str| RoleRoute { agent: agent.into(), model: model.into() };
        Routing {
            budget: 8000,
            plan: "always".into(),
            roles: [("architect", r(SOVEREIGN, "reason")), ("service", r("pandulipi", "coder")), ("ui", r("opencode", "coder")), ("fix", r("goose", "local")), ("review", r(SOVEREIGN, "fast"))]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
            skills_off: vec![],
        }
    }
}

/// An agent the routing can name: installed, and whether it speaks ACP
/// (terminal-mode agents cannot write through staging, so never a writer).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentChoice {
    pub id: String,
    pub name: String,
    pub acp: bool,
    pub installed: bool,
}

impl Routing {
    /// Read `.psi/sovereign.json` of the first included folder; defaults when it
    /// does not exist. Roles missing from the file get their default route.
    pub fn load(roots: &MultiRoot) -> Result<Routing> {
        let Some(home) = roots.primary() else { return Ok(Routing::default()) };
        let file = home.info.path.join(FILE);
        if !file.exists() {
            return Ok(Routing::default());
        }
        let text = roots.read(&file)?;
        let mut r: Routing = serde_json::from_str(&text).with_context(|| format!("{FILE} is not valid: fix or delete it"))?;
        for (k, v) in Routing::default().roles {
            r.roles.entry(k).or_insert(v);
        }
        Ok(r)
    }

    /// Validate, then write through the guard (a read-only first folder refuses).
    /// The shape is always checked; agents only for `changed` (the role the user
    /// just edited), so one missing agent elsewhere never blocks other edits;
    /// [`Routing::problems`] lists those beside their roles.
    pub fn save(&self, roots: &MultiRoot, agents: &[AgentChoice], changed: Option<&str>) -> Result<()> {
        self.check_shape()?;
        if let Some(id) = changed {
            let route = self.roles.get(id).ok_or_else(|| anyhow!("unknown role \"{id}\""))?;
            check_role(id, route, agents)?;
        }
        let home = roots.primary().ok_or_else(|| anyhow!("include a folder first: {FILE} lives in the first one"))?;
        let text = serde_json::to_string_pretty(self)? + "\n";
        roots.write(home.info.path.join(FILE), &text)?;
        Ok(())
    }

    /// Everything, as a plan run needs it.
    pub fn validate(&self, agents: &[AgentChoice]) -> Result<()> {
        self.check_shape()?;
        self.roles.iter().try_for_each(|(id, route)| check_role(id, route, agents))
    }

    /// Role id → why its route cannot run now (agent missing, terminal agent…).
    pub fn problems(&self, agents: &[AgentChoice]) -> BTreeMap<String, String> {
        self.roles.iter().filter_map(|(id, route)| check_role(id, route, agents).err().map(|e| (id.clone(), e.to_string()))).collect()
    }

    /// Budget, plan mode, known roles and models, non-writing roles are Sovereign.
    fn check_shape(&self) -> Result<()> {
        if !(1000..=64000).contains(&self.budget) {
            bail!("the budget must be between 1,000 and 64,000 tokens per step, not {}", self.budget);
        }
        if self.plan != "always" {
            bail!("plan must be \"always\": every request is planned");
        }
        for (id, route) in &self.roles {
            let r = role(id).ok_or_else(|| anyhow!("unknown role \"{id}\""))?;
            if !MODELS.iter().any(|m| m.id == route.model) {
                bail!("{}: unknown model \"{}\"; use reason, coder, fast or local", r.name, route.model);
            }
            if !r.writes && route.agent != SOVEREIGN {
                bail!("{} never writes, so Sovereign does it itself, not \"{}\"", r.name, route.agent);
            }
        }
        Ok(())
    }
}

/// A writing role needs an installed ACP agent.
fn check_role(id: &str, route: &RoleRoute, agents: &[AgentChoice]) -> Result<()> {
    let r = role(id).ok_or_else(|| anyhow!("unknown role \"{id}\""))?;
    if !r.writes {
        return Ok(());
    }
    let a = agents.iter().find(|a| a.id == route.agent).ok_or_else(|| anyhow!("{}: unknown agent \"{}\"", r.name, route.agent))?;
    if !a.installed {
        bail!("{}: {} is not installed; install it in Agents first", r.name, a.name);
    }
    if !a.acp {
        bail!("{}: {} runs in a terminal, where writes cannot be staged for review; pick an ACP agent", r.name, a.name);
    }
    Ok(())
}

#[cfg(test)]
#[path = "route_tests.rs"]
mod tests;
