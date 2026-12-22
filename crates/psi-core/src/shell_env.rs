//! Apps started from Finder, the Dock or a Linux desktop launcher do not get the
//! user's shell PATH, so `npx`, `gemini` or `code` are "not found" even though they
//! work in a terminal. [`login_path`] asks the login shell for its PATH once at start.

/// Common install folders, used when the login shell cannot be asked.
#[cfg(unix)]
const EXTRA_DIRS: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin", "~/.local/bin", "~/.cargo/bin", "~/.bun/bin", "~/.volta/bin"];

/// The PATH the user's login shell would use, merged with the current one.
/// Returns `None` on Windows (GUI apps already get the full PATH there).
pub fn login_path() -> Option<String> {
    #[cfg(unix)]
    {
        let current = std::env::var("PATH").unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        let mut dirs: Vec<String> = shell_path().map(|p| split(&p)).unwrap_or_default();
        dirs.extend(EXTRA_DIRS.iter().map(|d| d.replacen('~', &home, 1)));
        dirs.extend(split(&current));
        let mut seen = std::collections::HashSet::new();
        dirs.retain(|d| !d.is_empty() && seen.insert(d.clone()));
        Some(dirs.join(":"))
    }
    #[cfg(not(unix))]
    {
        None
    }
}

#[cfg(unix)]
fn split(path: &str) -> Vec<String> {
    path.split(':').map(str::to_string).collect()
}

/// Run `$SHELL -ilc` with a time limit; a slow or broken shell profile must not hang the app.
#[cfg(unix)]
fn shell_path() -> Option<String> {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    let mut child = Command::new(shell)
        .args(["-ilc", "printf '__PSI__%s__PSI__' \"$PATH\""])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < Duration::from_secs(3) => std::thread::sleep(Duration::from_millis(30)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let out = child.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let inner = text.split("__PSI__").nth(1)?;
    (!inner.is_empty()).then(|| inner.to_string())
}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn keeps_current_path_entries_once() {
        let p = super::login_path().unwrap_or_default();
        let parts: Vec<&str> = p.split(':').collect();
        assert!(parts.contains(&"/usr/local/bin"));
        let unique: std::collections::HashSet<_> = parts.iter().collect();
        assert_eq!(unique.len(), parts.len());
    }
}
