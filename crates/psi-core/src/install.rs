//! Installing registry agents. npx/uvx agents need no download, only Node 18+
//! or uv. Binaries download to `<agents>/<id>/<version>/`, and run only after
//! their `sha256` matches the registry. Uninstall removes `<agents>/<id>/`.

use crate::registry::{BinaryTarget, RegAgent};
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// What `installed.json` records, and how to start the agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub id: String,
    pub version: String,
    /// "npx", "uvx" or "binary".
    pub kind: String,
    pub program: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

const MARKER: &str = "installed.json";

/// Node.js 18 or newer, as npx agents need. Ok holds the version.
pub fn check_node() -> Result<String> {
    let out = std::process::Command::new(if cfg!(windows) { "node.exe" } else { "node" }).arg("--version").output();
    let v = out.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let Some(v) = v else { bail!("Node.js is not installed. Get Node 18 or newer from https://nodejs.org, then restart psi-desktop.") };
    let major: u32 = v.trim_start_matches('v').split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0);
    if major < 18 {
        bail!("Node.js {v} is too old. Get Node 18 or newer from https://nodejs.org.");
    }
    Ok(v)
}

/// uv, as uvx agents need.
pub fn check_uv() -> Result<String> {
    let out = std::process::Command::new("uv").arg("--version").output();
    out.ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .ok_or_else(|| anyhow!("uv is not installed. Get it from https://docs.astral.sh/uv/, then restart psi-desktop."))
}

/// Every installed agent under `dir`.
pub fn installed(dir: &Path) -> Vec<Installed> {
    let Ok(ids) = std::fs::read_dir(dir) else { return vec![] };
    ids.flatten()
        .filter_map(|id| std::fs::read_dir(id.path()).ok())
        .flat_map(|versions| versions.flatten())
        .filter_map(|v| serde_json::from_str(&std::fs::read_to_string(v.path().join(MARKER)).ok()?).ok())
        .collect()
}

/// Install `agent` for `platform`. npx/uvx win over a binary: nothing to download.
pub async fn install(dir: &Path, agent: &RegAgent, platform: Option<&str>) -> Result<Installed> {
    let d = &agent.distribution;
    if let Some(p) = &d.npx {
        check_node()?;
        let npx = if cfg!(windows) { "npx.cmd" } else { "npx" };
        let args = ["-y".to_string(), p.package.clone()].into_iter().chain(p.args.clone()).collect();
        return record(dir, agent, Installed { id: agent.id.clone(), version: agent.version.clone(), kind: "npx".into(), program: npx.into(), args, env: p.env.clone() });
    }
    if let Some(p) = &d.uvx {
        check_uv()?;
        let args = std::iter::once(p.package.clone()).chain(p.args.clone()).collect();
        return record(dir, agent, Installed { id: agent.id.clone(), version: agent.version.clone(), kind: "uvx".into(), program: "uvx".into(), args, env: p.env.clone() });
    }
    let platform = platform.context("this computer's system is not one the registry ships binaries for")?;
    let target = agent.binary_for(platform).with_context(|| format!("{} has no build for {platform}", agent.name))?;
    if target.sha256.is_none() {
        bail!("the registry gives no sha256 for {}'s {platform} build, so psi will not install it", agent.name);
    }
    let bytes = crate::registry::http()?.get(&target.archive).send().await?.error_for_status()?.bytes().await?;
    install_bytes(dir, agent, target, &bytes)
}

/// Verify and unpack a downloaded archive. Split from [`install`] so tests need no network.
pub fn install_bytes(dir: &Path, agent: &RegAgent, target: &BinaryTarget, bytes: &[u8]) -> Result<Installed> {
    let want = target.sha256.as_deref().context("no sha256 in the registry: refusing to install")?;
    let got = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
    if !got.eq_ignore_ascii_case(want.trim()) {
        bail!("{}: the download's sha256 is {got}, the registry says {want}. Nothing was installed.", agent.name);
    }
    let base = dir.join(safe_name(&agent.id)?);
    let part = base.join(format!("{}.part", safe_name(&agent.version)?));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part)?;
    let cmd_rel = relative(&target.cmd)?;
    let result = unpack(bytes, &target.archive, &part, &cmd_rel).and_then(|()| {
        let exe = part.join(&cmd_rel);
        if !exe.is_file() {
            bail!("the archive has no {}", target.cmd);
        }
        make_executable(&exe)
    });
    if let Err(err) = result {
        let _ = std::fs::remove_dir_all(&part);
        return Err(err);
    }
    let dest = base.join(safe_name(&agent.version)?);
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::rename(&part, &dest)?;
    let program = dest.join(&cmd_rel).to_string_lossy().into_owned();
    record(dir, agent, Installed { id: agent.id.clone(), version: agent.version.clone(), kind: "binary".into(), program, args: target.args.clone(), env: target.env.clone() })
}

/// Remove every version of an agent. Only ever inside `dir`.
pub fn uninstall(dir: &Path, id: &str) -> Result<()> {
    let p = dir.join(safe_name(id)?);
    if p.exists() {
        std::fs::remove_dir_all(&p).with_context(|| format!("cannot remove {}", p.display()))?;
    }
    Ok(())
}

/// Write the marker, and drop older versions of the same agent.
fn record(dir: &Path, agent: &RegAgent, inst: Installed) -> Result<Installed> {
    let base = dir.join(safe_name(&agent.id)?);
    let here = base.join(safe_name(&agent.version)?);
    std::fs::create_dir_all(&here)?;
    std::fs::write(here.join(MARKER), serde_json::to_string_pretty(&inst)?)?;
    for old in std::fs::read_dir(&base)?.flatten() {
        if old.path() != here {
            let _ = std::fs::remove_dir_all(old.path());
        }
    }
    Ok(inst)
}

/// An id or version used as a folder name: no separators, no "..".
fn safe_name(s: &str) -> Result<&str> {
    if s.is_empty() || s.contains(['/', '\\', ':']) || s == "." || s == ".." {
        bail!("unsafe name in the registry: {s:?}");
    }
    Ok(s)
}

/// `./goose-package\goose.exe` → `goose-package/goose.exe`, refusing anything that climbs out.
fn relative(cmd: &str) -> Result<PathBuf> {
    let p = PathBuf::from(cmd.replace('\\', "/"));
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(x) => out.push(x),
            Component::CurDir => {}
            _ => bail!("unsafe command path in the registry: {cmd}"),
        }
    }
    if out.as_os_str().is_empty() {
        bail!("empty command in the registry");
    }
    Ok(out)
}

fn unpack(bytes: &[u8], url: &str, dest: &Path, cmd: &Path) -> Result<()> {
    let name = url.split(['?', '#']).next().unwrap_or(url).to_lowercase();
    if name.ends_with(".zip") {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i)?;
            let rel = f.enclosed_name().with_context(|| format!("unsafe path in the archive: {}", f.name()))?;
            let out = dest.join(rel);
            if f.is_dir() {
                std::fs::create_dir_all(&out)?;
                continue;
            }
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut buf = Vec::new();
            f.read_to_end(&mut buf)?;
            std::fs::write(&out, buf)?;
        }
        return Ok(());
    }
    let reader: Box<dyn Read> = if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        Box::new(flate2::read::GzDecoder::new(bytes))
    } else if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") {
        Box::new(bzip2::read::BzDecoder::new(bytes))
    } else {
        // A raw executable: it is the command itself.
        let out = dest.join(cmd);
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::write(out, bytes)?;
        return Ok(());
    };
    let mut tar = tar::Archive::new(reader);
    for entry in tar.entries()? {
        let mut entry = entry?;
        if !entry.unpack_in(dest)? {
            bail!("unsafe path in the archive: {}", entry.path()?.display());
        }
    }
    Ok(())
}

fn make_executable(p: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perm = std::fs::metadata(p)?.permissions();
        perm.set_mode(perm.mode() | 0o755);
        std::fs::set_permissions(p, perm)?;
    }
    let _ = p;
    Ok(())
}

#[cfg(test)]
#[path = "install_tests.rs"]
mod tests;
