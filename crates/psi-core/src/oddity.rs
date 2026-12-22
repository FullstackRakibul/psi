//! The Oddity gateway: the one key psi stores (`odd_…`), the gateway settings,
//! and the routes that point each agent at the gateway. The routes are data
//! (`agents/oddity-routes.json`); an agent without a route offers only its own sign-in.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

const BUILT_IN_ROUTES: &str = include_str!("../../../agents/oddity-routes.json");

/// Prefixes of provider keys. psi never stores them: they stay on the Oddity server.
const PROVIDER_PREFIXES: &[&str] = &["sk-", "sk_", "AIza", "ghp_", "gho_", "github_pat_", "xai-", "hf_", "gsk_", "r8_"];

/// Accept only an Oddity gateway key. Returns the trimmed key.
pub fn check_key(key: &str) -> Result<String> {
    let k = key.trim();
    if PROVIDER_PREFIXES.iter().any(|p| k.starts_with(p)) {
        bail!("that looks like a provider key; psi stores only your odd_… gateway key, provider keys stay on the Oddity server");
    }
    if !k.starts_with("odd_") || k.len() < 8 || k.chars().any(char::is_whitespace) {
        bail!("only odd_… gateway keys are stored here");
    }
    Ok(k.to_string())
}

/// What the key status shows: the first eight characters.
pub fn key_prefix(key: &str) -> String {
    format!("{}…", key.chars().take(8).collect::<String>())
}

/// Gateway settings, saved as `settings.json` in the app data folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The gateway's OpenAI-compatible URL, ending in `/v1`.
    pub base_url: String,
    /// Model id that routes needing `{model}` use. Empty until picked.
    pub model: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { base_url: "http://oddity.lan:5274/oddity/v1".into(), model: String::new() }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        std::fs::read_to_string(dir.join("settings.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        let url = self.base_url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            bail!("the Oddity URL must start with http:// or https://");
        }
        std::fs::write(dir.join("settings.json"), serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    /// `{base}`, `{host}` and `{basePath}` for the routes.
    fn parts(&self) -> (String, String, String) {
        let base = self.base_url.trim().trim_end_matches('/').to_string();
        let after = base.find("://").map(|i| i + 3).unwrap_or(0);
        let cut = base[after..].find('/').map(|i| after + i).unwrap_or(base.len());
        let (host, path) = base.split_at(cut);
        (base.clone(), host.to_string(), path.trim_start_matches('/').to_string())
    }
}

/// One agent's route: environment variables with placeholders.
#[derive(Debug, Clone, Deserialize)]
pub struct OddityRoute {
    /// Where the entry was checked (official docs).
    #[serde(default)]
    pub docs: String,
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Routes {
    #[serde(default)]
    routes: BTreeMap<String, OddityRoute>,
}

impl Routes {
    /// The built-in routes. A `oddity-routes.json` in `dir` (the app data
    /// folder) replaces them, so a route can be fixed without a new release.
    pub fn load(dir: Option<&Path>) -> Result<Routes> {
        let custom = dir.map(|d| d.join("oddity-routes.json")).filter(|p| p.exists());
        match custom {
            Some(p) => Self::parse(&std::fs::read_to_string(&p)?).with_context(|| format!("{} is not a valid route list", p.display())),
            None => Self::parse(BUILT_IN_ROUTES),
        }
    }

    pub fn parse(json: &str) -> Result<Routes> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn get(&self, agent: &str) -> Option<&OddityRoute> {
        self.routes.get(agent)
    }

    pub fn has(&self, agent: &str) -> bool {
        self.routes.contains_key(agent)
    }
}

impl OddityRoute {
    /// True when the route needs a default model from Settings.
    pub fn needs_model(&self) -> bool {
        self.env.values().any(|v| v.contains("{model}"))
    }

    /// The environment for the agent, with every placeholder filled in.
    pub fn env(&self, settings: &Settings, key: &str) -> Result<Vec<(String, String)>> {
        if self.needs_model() && settings.model.trim().is_empty() {
            bail!("pick a default model in Settings → Oddity gateway; this agent needs one");
        }
        let (base, host, path) = settings.parts();
        Ok(self
            .env
            .iter()
            .map(|(k, v)| {
                let v = v.replace("{key}", key).replace("{base}", &base).replace("{host}", &host).replace("{basePath}", &path).replace("{model}", settings.model.trim());
                (k.clone(), v)
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_odd_keys_are_accepted() {
        assert_eq!(check_key("  odd_lapt0p123 ").unwrap(), "odd_lapt0p123");
        for bad in ["sk-ant-123456789", "sk-proj-abc", "AIzaSyXXXX", "ghp_abcdef", "odd_", "odd_ab cd", "hello"] {
            assert!(check_key(bad).is_err(), "{bad}");
        }
        assert_eq!(key_prefix("odd_laptop_secret"), "odd_lapt…");
    }

    #[test]
    fn built_in_routes_fill_placeholders() {
        let r = Routes::load(None).unwrap();
        assert!(r.has("pandulipi") && r.has("goose") && !r.has("gemini"));
        let s = Settings { base_url: "http://oddity.lan:5274/oddity/v1/".into(), model: "deepseek-chat".into() };
        let goose: BTreeMap<_, _> = r.get("goose").unwrap().env(&s, "odd_k1234567").unwrap().into_iter().collect();
        assert_eq!(goose["OPENAI_HOST"], "http://oddity.lan:5274");
        assert_eq!(goose["OPENAI_BASE_PATH"], "oddity/v1/chat/completions");
        assert_eq!(goose["OPENAI_API_KEY"], "odd_k1234567");
        assert_eq!(goose["GOOSE_MODEL"], "deepseek-chat");
        let qwen: BTreeMap<_, _> = r.get("qwen-code").unwrap().env(&s, "odd_k1234567").unwrap().into_iter().collect();
        assert_eq!(qwen["OPENAI_BASE_URL"], "http://oddity.lan:5274/oddity/v1");
        let none = Settings { model: String::new(), ..s };
        assert!(r.get("goose").unwrap().env(&none, "odd_k").unwrap_err().to_string().contains("default model"));
        assert!(r.get("pandulipi").unwrap().env(&none, "odd_k").is_ok(), "pandulipi needs no model");
    }

    #[test]
    fn settings_round_trip_and_refuse_bad_urls() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(d.path()), Settings::default());
        let s = Settings { base_url: "https://oddity.example/v1".into(), model: "m".into() };
        s.save(d.path()).unwrap();
        assert_eq!(Settings::load(d.path()), s);
        assert!(Settings { base_url: "file:///x".into(), ..s }.save(d.path()).is_err());
    }
}
