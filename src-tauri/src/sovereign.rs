//! The Sovereign view: routing table, models with their reasons, project skills.
//! psi-core validates and saves; every command returns the whole view again.

use crate::{e, AppState, Res};
use psi_core::skills::{self, Skill};
use psi_core::sovereign::route::{why, FILE};
use psi_core::sovereign::{AgentChoice, ModelInfo, RoleInfo, Routing, MODELS, ROLES};
use serde::Serialize;
use std::collections::BTreeMap;
use tauri::State;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SovereignView {
    pub routing: Routing,
    pub roles: &'static [RoleInfo],
    pub models: &'static [ModelInfo],
    /// role → model → one-line reason, for every choice in the dropdowns.
    pub why: BTreeMap<&'static str, BTreeMap<&'static str, String>>,
    /// Installed agents a writing role may use (ACP only), and the rest for context.
    pub agents: Vec<AgentChoice>,
    /// Role id → why its route cannot run now.
    pub problems: BTreeMap<String, String>,
    pub skills: Vec<Skill>,
    /// Where the routing table lives, or None when no folder is included.
    pub file: Option<String>,
}

fn choices(state: &AppState) -> Res<Vec<AgentChoice>> {
    Ok(crate::agents::all_cards(state)?
        .into_iter()
        .map(|c| AgentChoice { installed: c.installed || c.launch.is_some(), acp: !c.terminal, id: c.id, name: c.name })
        .collect())
}

fn view(state: &AppState) -> Res<SovereignView> {
    let roots = state.roots()?;
    let routing = Routing::load(&roots).map_err(e)?;
    let skills = skills::load(&roots, &routing.skills_off);
    let why = ROLES.iter().map(|r| (r.id, MODELS.iter().map(|m| (m.id, why(r.id, m.id))).collect())).collect();
    let file = roots.primary().map(|r| psi_core::workspace::slash(&r.info.path.join(FILE)));
    let agents = choices(state)?;
    let problems = routing.problems(&agents);
    Ok(SovereignView { routing, roles: ROLES, models: MODELS, why, agents, problems, skills, file })
}

fn change(state: &AppState, changed: Option<&str>, f: impl FnOnce(&mut Routing)) -> Res<SovereignView> {
    let mut routing = Routing::load(&*state.roots()?).map_err(e)?;
    f(&mut routing);
    let agents = choices(state)?;
    routing.save(&*state.roots()?, &agents, changed).map_err(e)?;
    view(state)
}

#[tauri::command]
pub fn sovereign_view(state: State<'_, AppState>) -> Res<SovereignView> {
    view(&state)
}

/// Change one role's agent and model. Roles that never write keep Sovereign.
#[tauri::command]
pub fn sovereign_set_route(role: String, agent: String, model: String, state: State<'_, AppState>) -> Res<SovereignView> {
    let id = role.clone();
    change(&state, Some(&id), |r| {
        r.roles.insert(role, psi_core::sovereign::RoleRoute { agent, model });
    })
}

#[tauri::command]
pub fn sovereign_set_budget(budget: u32, state: State<'_, AppState>) -> Res<SovereignView> {
    change(&state, None, |r| r.budget = budget)
}

#[tauri::command]
pub fn skill_toggle(id: String, on: bool, state: State<'_, AppState>) -> Res<SovereignView> {
    change(&state, None, |r| {
        r.skills_off.retain(|s| *s != id);
        if !on {
            r.skills_off.push(id);
        }
    })
}

/// Write the five starter skills that do not exist yet.
#[tauri::command]
pub fn skills_create_starter(state: State<'_, AppState>) -> Res<SovereignView> {
    skills::create_starter(&*state.roots()?).map_err(e)?;
    view(&state)
}
