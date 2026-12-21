//! The Agents list (ACP Registry + starter table + agents.json), installs,
//! and the Oddity key in the OS keychain.

use crate::{e, AppState, Res};
use psi_core::agents::{catalog, load_custom, AgentCard};
use psi_core::install::{install, installed, uninstall};
use psi_core::registry::{platform, Registry};
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use tauri::State;

/// Agent data under the app data folder: agents.json, the registry cache, installs.
pub(crate) struct AgentDirs {
    pub data: PathBuf,
}

impl AgentDirs {
    fn cache(&self) -> PathBuf {
        self.data.join("registry.json")
    }
    fn installs(&self) -> PathBuf {
        self.data.join("agents")
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentList {
    cards: Vec<AgentCard>,
    /// Shown above the grid: offline, stale cache, or a broken agents.json.
    notice: Option<String>,
}

/// Registry (cached for a day), agents.json and installs, merged in psi-core.
async fn cards(state: &AppState, force: bool) -> (Vec<AgentCard>, Option<String>) {
    let mut notice = None;
    let reg = match Registry::load(&state.dirs.cache(), force).await {
        Ok((r, stale)) => {
            if stale {
                notice = Some("Offline: showing the saved copy of the ACP Registry.".to_string());
            }
            Some(r)
        }
        Err(err) => {
            notice = Some(format!("{err:#}"));
            None
        }
    };
    let custom = match load_custom(&state.dirs.data) {
        Ok(c) => c,
        Err(err) => {
            notice = Some(format!("{err:#}"));
            vec![]
        }
    };
    let list = catalog(reg.as_ref(), &custom, &installed(&state.dirs.installs()), platform());
    if let (Some(r), Ok(mut slot)) = (reg, state.registry.lock()) {
        *slot = Some(r);
    }
    (list, notice)
}

/// The card for `id`, from the registry already in memory (no network).
pub(crate) fn card(state: &AppState, id: &str) -> Res<AgentCard> {
    let reg = state.registry.lock().map_err(e)?.clone();
    let custom = load_custom(&state.dirs.data).map_err(e)?;
    catalog(reg.as_ref(), &custom, &installed(&state.dirs.installs()), platform())
        .into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| format!("unknown agent {id}"))
}

#[tauri::command]
pub async fn list_agents(refresh: bool, state: State<'_, AppState>) -> Res<AgentList> {
    let (cards, notice) = cards(&state, refresh).await;
    Ok(AgentList { cards, notice })
}

/// Only on the user's click. Binaries must match the registry's sha256.
#[tauri::command]
pub async fn install_agent(id: String, state: State<'_, AppState>) -> Res<AgentList> {
    let reg = state.registry.lock().map_err(e)?.clone();
    let agent = reg.as_ref().and_then(|r| r.get(&id)).cloned().ok_or("this agent is not in the ACP Registry; install it yourself")?;
    install(&state.dirs.installs(), &agent, platform()).await.map_err(|err| format!("{err:#}"))?;
    list_agents(false, state).await
}

#[tauri::command]
pub async fn uninstall_agent(id: String, state: State<'_, AppState>) -> Res<AgentList> {
    uninstall(&state.dirs.installs(), &id).map_err(e)?;
    list_agents(false, state).await
}

const KEYRING_SERVICE: &str = "psi-desktop";
const KEYRING_USER: &str = "oddity";

pub(crate) fn oddity_key() -> Option<String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok()?.get_password().ok()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OddityStatus {
    key_prefix: Option<String>,
}

#[tauri::command]
pub fn oddity_status() -> OddityStatus {
    OddityStatus { key_prefix: oddity_key().map(|k| format!("{}…", k.chars().take(8).collect::<String>())) }
}

#[tauri::command]
pub fn set_oddity_key(key: String) -> Res<()> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(e)?;
    if key.trim().is_empty() {
        let _ = entry.delete_credential();
        return Ok(());
    }
    if !key.starts_with("odd_") {
        return Err("only odd_… gateway keys are stored here; provider keys stay on the Oddity server".into());
    }
    entry.set_password(key.trim()).map_err(e)
}

#[tauri::command]
pub async fn oddity_models(base_url: String) -> Res<Vec<String>> {
    let key = oddity_key().ok_or("set your odd_… key first")?;
    let v: Value = reqwest::Client::new()
        .get(format!("{}/models", base_url.trim_end_matches('/')))
        .bearer_auth(key)
        .send()
        .await
        .map_err(e)?
        .error_for_status()
        .map_err(e)?
        .json()
        .await
        .map_err(e)?;
    Ok(v["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect()).unwrap_or_default())
}
