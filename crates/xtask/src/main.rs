//! Build helpers for psi pencil.
//!
//!   cargo xtask release [--target <triple>] [--with-agent] [-- <extra tauri build args>]
//!       Builds the installers for this computer (or <triple>) and copies them to
//!       `release/` with clean names, plus `release/SHA256SUMS.txt`.
//!
//!   cargo xtask agent [--target <triple>]
//!       Builds the pandulipi agent and places it where the bundle expects it
//!       (`src-tauri/binaries/agent-<triple>[.exe]`), so `--with-agent` ships it inside.
//!
//! Windows gives .exe (setup) and .msi, macOS gives .dmg, Linux gives .deb, .rpm and .AppImage.
//! Each OS can only build its own installers; CI runs this same command on each.

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const APP: &str = "psi-pencil";
/// bundle folder -> suffix in release/
const KINDS: [(&str, &str); 6] = [
    ("nsis", "-setup.exe"),
    ("msi", ".msi"),
    ("dmg", ".dmg"),
    ("deb", ".deb"),
    ("rpm", ".rpm"),
    ("appimage", ".AppImage"),
];
const AGENT_REPO: &str = "https://github.com/FullstackRakibul/pandulipi";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (ours, extra) = match args.iter().position(|a| a == "--") {
        Some(i) => (args[..i].to_vec(), args[i + 1..].to_vec()),
        None => (args, Vec::new()),
    };
    let mut target = None;
    let mut with_agent = false;
    let mut cmd = None;
    let mut it = ours.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--target" => target = Some(it.next().context("--target needs a triple")?),
            "--with-agent" => with_agent = true,
            "-h" | "--help" => return help(),
            c if cmd.is_none() => cmd = Some(c.to_string()),
            other => bail!("unknown argument `{other}`"),
        }
    }
    let root = root();
    std::env::set_current_dir(&root)?;
    match cmd.as_deref() {
        Some("release") => release(&root, target, with_agent, &extra),
        Some("agent") => agent(&root, target),
        _ => help(),
    }
}

fn help() -> Result<()> {
    println!(
        "psi pencil build helpers\n\n  \
         cargo xtask release [--target <triple>] [--with-agent] [-- <tauri build args>]\n  \
         cargo xtask agent   [--target <triple>]\n\n\
         Examples:\n  \
         cargo xtask release                      installers for this computer\n  \
         cargo xtask agent && cargo xtask release --with-agent\n  \
         cargo xtask release -- --bundles deb     only the .deb"
    );
    Ok(())
}

/// The workspace root (this crate lives in crates/xtask).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().to_path_buf()
}

fn release(root: &Path, target: Option<String>, with_agent: bool, extra: &[String]) -> Result<()> {
    let host = host_triple()?;
    let triple = target.clone().unwrap_or_else(|| host.clone());
    let version = version(root)?;
    let (os, arch) = platform(&triple)?;
    println!("▶ psi pencil {version} for {os}-{arch} ({triple})");

    if !root.join("node_modules").exists() {
        run(npm(&["ci"]), "npm ci")?;
    }

    let mut args = vec!["run".to_string(), "tauri".into(), "--".into(), "build".into()];
    if let Some(t) = &target {
        args.extend(["--target".into(), t.clone()]);
    }
    if with_agent {
        let bin = agent_path(root, &triple);
        if !bin.exists() {
            bail!("{} is missing; run `cargo xtask agent{}` first", bin.display(), target.as_ref().map(|t| format!(" --target {t}")).unwrap_or_default());
        }
        args.extend(["--config".into(), "src-tauri/tauri.agent.conf.json".into()]);
    }
    args.extend(extra.iter().cloned());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run(npm(&refs), "tauri build")?;

    // Collect the installers with clean names.
    let bundle = match &target {
        Some(t) => root.join("target").join(t).join("release/bundle"),
        None => root.join("target/release/bundle"),
    };
    let out = root.join("release");
    fs::create_dir_all(&out)?;
    let stem = format!("{APP}-{version}-{os}-{arch}");
    for e in fs::read_dir(&out)? {
        let p = e?.path();
        if name(&p).starts_with(&format!("{APP}-")) && name(&p).contains(&format!("-{os}-{arch}")) {
            fs::remove_file(&p)?;
        }
    }
    let product = product(root)?;
    let mut made = Vec::new();
    for (folder, suffix) in KINDS {
        let dir = bundle.join(folder);
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries {
            let file = e?.path();
            let n = name(&file);
            // Only the app's own installer, not helper tools tauri keeps beside it.
            if file.is_file() && n.starts_with(&product) && n.to_lowercase().ends_with(&suffix.to_lowercase()[suffix.rfind('.').unwrap()..]) {
                let dest = out.join(format!("{stem}{suffix}"));
                fs::copy(&file, &dest).with_context(|| format!("copy {}", file.display()))?;
                made.push(dest);
            }
        }
    }
    if made.is_empty() {
        bail!("tauri build finished but no installers were found in {}", bundle.display());
    }
    write_sums(&out)?;
    println!("\n✔ release/");
    for p in &made {
        let mb = fs::metadata(p)?.len() as f64 / 1_048_576.0;
        println!("   {:<44} {mb:>6.1} MB", name(p));
    }
    println!("   SHA256SUMS.txt");
    Ok(())
}

fn agent(root: &Path, target: Option<String>) -> Result<()> {
    let triple = match &target {
        Some(t) => t.clone(),
        None => host_triple()?,
    };
    let stage = root.join("target/sidecar");
    let mut c = Command::new("cargo");
    c.args(["install", "--git", AGENT_REPO, "agent", "--locked", "--root"]).arg(&stage);
    if let Some(t) = &target {
        c.args(["--target", t]);
    }
    run(c, "build pandulipi")?;
    let exe = if triple.contains("windows") { ".exe" } else { "" };
    let dest = agent_path(root, &triple);
    fs::create_dir_all(dest.parent().unwrap())?;
    fs::copy(stage.join(format!("bin/agent{exe}")), &dest)?;
    println!("✔ {}", dest.strip_prefix(root).unwrap_or(&dest).display());
    Ok(())
}

fn agent_path(root: &Path, triple: &str) -> PathBuf {
    let exe = if triple.contains("windows") { ".exe" } else { "" };
    root.join(format!("src-tauri/binaries/agent-{triple}{exe}"))
}

/// Short OS and CPU names for file names.
fn platform(triple: &str) -> Result<(&'static str, &'static str)> {
    let os = if triple.contains("windows") {
        "windows"
    } else if triple.contains("apple") {
        "macos"
    } else if triple.contains("linux") {
        "linux"
    } else {
        bail!("unsupported target {triple}")
    };
    let arch = match triple.split('-').next() {
        Some("x86_64") => "x64",
        Some("aarch64") => "arm64",
        Some(a) => bail!("unsupported CPU {a}"),
        None => bail!("bad target {triple}"),
    };
    Ok((os, arch))
}

fn host_triple() -> Result<String> {
    let out = Command::new("rustc").arg("-vV").output().context("run rustc -vV")?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("host: ").map(str::to_string))
        .context("rustc -vV printed no host")
}

fn version(root: &Path) -> Result<String> {
    let conf: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join("src-tauri/tauri.conf.json"))?)?;
    conf["version"].as_str().map(str::to_string).context("tauri.conf.json has no version")
}

fn npm(args: &[&str]) -> Command {
    let mut c = Command::new(if cfg!(windows) { "npm.cmd" } else { "npm" });
    c.args(args);
    c
}

fn run(mut c: Command, what: &str) -> Result<()> {
    let status = c.status().with_context(|| format!("could not start {what}"))?;
    if !status.success() {
        bail!("{what} failed ({status})");
    }
    Ok(())
}

fn product(root: &Path) -> Result<String> {
    let conf: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join("src-tauri/tauri.conf.json"))?)?;
    conf["productName"].as_str().map(str::to_string).context("tauri.conf.json has no productName")
}

fn name(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn write_sums(dir: &Path) -> Result<()> {
    let mut list: Vec<PathBuf> = fs::read_dir(dir)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file() && name(p) != "SHA256SUMS.txt").collect();
    list.sort();
    let mut text = String::new();
    for p in list {
        let hash = Sha256::digest(fs::read(&p)?);
        let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        text.push_str(&format!("{hex}  {}\n", name(&p)));
    }
    fs::write(dir.join("SHA256SUMS.txt"), text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_platforms() {
        assert_eq!(platform("x86_64-pc-windows-msvc").unwrap(), ("windows", "x64"));
        assert_eq!(platform("aarch64-apple-darwin").unwrap(), ("macos", "arm64"));
        assert_eq!(platform("x86_64-apple-darwin").unwrap(), ("macos", "x64"));
        assert_eq!(platform("x86_64-unknown-linux-gnu").unwrap(), ("linux", "x64"));
        assert!(platform("riscv64gc-unknown-linux-gnu").is_err());
    }

    #[test]
    fn reads_version() {
        assert!(!version(&root()).unwrap().is_empty());
    }
}
