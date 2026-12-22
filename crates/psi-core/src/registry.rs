//! The official ACP Registry: download, cache in the app data folder, parse.
//! Works offline from the cache; refreshes when the cache is a day old, or on demand.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Latest registry index (agentclientprotocol.com → Registry).
pub const REGISTRY_URL: &str = "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json";
/// How old the cache may be before [`Registry::load`] fetches again.
pub const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Registry {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub agents: Vec<RegAgent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegAgent {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub repository: Option<String>,
    #[serde(default)]
    pub website: Option<String>,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub license: String,
    /// URL of an SVG icon on the registry CDN.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub distribution: Distribution,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Distribution {
    #[serde(default)]
    pub npx: Option<Package>,
    #[serde(default)]
    pub uvx: Option<Package>,
    /// Keyed by platform: "windows-x86_64", "linux-x86_64", "darwin-aarch64", …
    #[serde(default)]
    pub binary: Option<BTreeMap<String, BinaryTarget>>,
}

/// An npm or PyPI package started with `npx <package> [args]` / `uvx <package> [args]`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    pub package: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryTarget {
    /// Download URL: .zip, .tar.gz, .tgz, .tar.bz2, .tbz2 or a raw executable.
    pub archive: String,
    /// Executable, relative to the unpacked archive.
    pub cmd: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Without it psi refuses to install the binary.
    #[serde(default)]
    pub sha256: Option<String>,
}

/// The registry key for this computer, or None on an unsupported OS/CPU.
pub fn platform() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "windows-x86_64",
        ("windows", "aarch64") => "windows-aarch64",
        ("linux", "x86_64") => "linux-x86_64",
        ("linux", "aarch64") => "linux-aarch64",
        ("macos", "x86_64") => "darwin-x86_64",
        ("macos", "aarch64") => "darwin-aarch64",
        _ => return None,
    })
}

impl RegAgent {
    /// The binary for `platform`, if the agent ships one.
    pub fn binary_for(&self, platform: &str) -> Option<&BinaryTarget> {
        self.distribution.binary.as_ref()?.get(platform)
    }
}

impl Registry {
    pub fn parse(json: &str) -> Result<Self> {
        let r: Registry = serde_json::from_str(json).context("the registry file is not valid registry JSON")?;
        if r.agents.is_empty() {
            bail!("the registry lists no agents");
        }
        Ok(r)
    }

    pub fn get(&self, id: &str) -> Option<&RegAgent> {
        self.agents.iter().find(|a| a.id == id)
    }

    /// The cached copy, without touching the network. None when there is none.
    pub fn cached(cache: &Path) -> Option<(Self, SystemTime)> {
        let text = std::fs::read_to_string(cache).ok()?;
        let when = std::fs::metadata(cache).and_then(|m| m.modified()).ok()?;
        Some((Self::parse(&text).ok()?, when))
    }

    /// Fetch, check it parses, then replace the cache.
    pub async fn refresh(cache: &Path) -> Result<Self> {
        let text = fetch_text(REGISTRY_URL).await?;
        let r = Self::parse(&text)?;
        if let Some(dir) = cache.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp: PathBuf = cache.with_extension("json.part");
        std::fs::write(&tmp, &text)?;
        std::fs::rename(&tmp, cache)?;
        Ok(r)
    }

    /// The cache when it is fresh; otherwise fetch, and fall back to a stale
    /// cache when offline. The bool is true when the result came from a stale cache.
    pub async fn load(cache: &Path, force: bool) -> Result<(Self, bool)> {
        let cached = Self::cached(cache);
        let fresh = cached.as_ref().is_some_and(|(_, t)| t.elapsed().map(|a| a < MAX_AGE).unwrap_or(false));
        if fresh && !force {
            if let Some((r, _)) = cached {
                return Ok((r, false));
            }
        }
        match Self::refresh(cache).await {
            Ok(r) => Ok((r, false)),
            Err(err) => match cached {
                Some((r, _)) => Ok((r, true)),
                None => Err(err.context("cannot reach the ACP Registry and there is no saved copy yet")),
            },
        }
    }
}

/// GET a URL as text, with a timeout. Used for the registry and its icons.
pub async fn fetch_text(url: &str) -> Result<String> {
    Ok(http()?.get(url).send().await?.error_for_status()?.text().await?)
}

/// No limit on the whole request: a 50 MB agent on a slow line must still
/// arrive. A connection that cannot open, or stalls for a minute, fails.
pub(crate) fn http() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .read_timeout(Duration::from_secs(60))
        .user_agent("psi-pencil")
        .build()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNAPSHOT: &str = include_str!("../tests/fixtures/registry.json");

    #[test]
    fn parses_a_saved_snapshot() {
        let r = Registry::parse(SNAPSHOT).unwrap();
        assert_eq!(r.version, "1.0.0");
        let qwen = r.get("qwen-code").unwrap();
        let npx = qwen.distribution.npx.as_ref().unwrap();
        assert!(npx.package.starts_with("@qwen-code/qwen-code@"));
        assert!(npx.args.contains(&"--acp".to_string()));
        assert_eq!(qwen.license, "Apache-2.0");
        let goose = r.get("goose").unwrap();
        let win = goose.binary_for("windows-x86_64").unwrap();
        assert!(win.archive.ends_with(".zip") && win.sha256.as_deref().is_some_and(|s| s.len() == 64));
        assert_eq!(win.args, vec!["acp"]);
        assert!(r.get("fast-agent").unwrap().distribution.uvx.is_some());
        assert!(r.get("cortex-code").unwrap().binary_for("linux-x86_64").unwrap().sha256.is_none());
        assert!(Registry::parse("{\"agents\": []}").is_err());
        assert!(Registry::parse("not json").is_err());
    }

    #[tokio::test]
    async fn fresh_cache_needs_no_network() {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("registry.json");
        assert!(Registry::cached(&cache).is_none());
        std::fs::write(&cache, SNAPSHOT).unwrap();
        // A fresh cache is used as is: no network involved.
        let (r, stale) = Registry::load(&cache, false).await.unwrap();
        assert!(!stale && r.get("goose").is_some());
    }
}
