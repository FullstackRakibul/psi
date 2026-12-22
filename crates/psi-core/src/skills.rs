//! Project skills: short Markdown files in `<first root>/.psi/skills/<id>.md`
//! with YAML front matter (`name`, `roles`, `roots`) and at most 30 lines of
//! bullets. Each role's agent receives the skills that list its role.
//! `commands.md` doubles as the allow-list of check commands (`backend: dotnet build`).

use crate::sovereign::route::role;
use crate::workspace::{slash, MultiRoot};
use anyhow::{anyhow, bail, Result};
use serde::Serialize;

pub const DIR: &str = ".psi/skills";
const MAX_LINES: usize = 30;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    pub id: String,
    pub name: String,
    /// Absolute path with `/`.
    pub file: String,
    /// `.psi/skills/<id>.md`, for display.
    pub rel: String,
    /// Role ids (`architect`, `service`, …).
    pub roles: Vec<String>,
    /// Root labels it applies to; empty = every root.
    pub roots: Vec<String>,
    /// The bullet lines, without "- ".
    pub lines: Vec<String>,
    pub enabled: bool,
    /// Why the file is not used as is (too long, unknown role, no front matter).
    pub problem: Option<String>,
}

/// Every skill file of the first included folder, sorted by id. `off` comes
/// from the routing table (switches in the Sovereign view).
pub fn load(roots: &MultiRoot, off: &[String]) -> Vec<Skill> {
    let Some(home) = roots.primary() else { return vec![] };
    let dir = home.info.path.join(DIR);
    let Ok(read) = std::fs::read_dir(&dir) else { return vec![] };
    let mut out: Vec<Skill> = read
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .filter_map(|p| {
            let id = p.file_stem()?.to_string_lossy().into_owned();
            let text = roots.read(&p).ok()?;
            let mut s = parse(&id, &text);
            s.file = slash(&p);
            s.enabled = !off.contains(&id);
            Some(s)
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// Parse one skill file. Problems are reported on the skill, not as errors, so
/// the Sovereign view can show the file and say what to fix.
pub fn parse(id: &str, text: &str) -> Skill {
    let mut s = Skill { id: id.into(), name: id.into(), file: String::new(), rel: format!("{DIR}/{id}.md"), roles: vec![], roots: vec![], lines: vec![], enabled: true, problem: None };
    let text = text.replace("\r\n", "\n");
    let Some(rest) = text.strip_prefix("---\n") else {
        s.problem = Some("no front matter: start the file with ---, name:, roles:, then ---".into());
        return s;
    };
    let Some((front, body)) = rest.split_once("\n---") else {
        s.problem = Some("the front matter is not closed with ---".into());
        return s;
    };
    for line in front.lines() {
        match line.split_once(':').map(|(k, v)| (k.trim(), v.trim())) {
            Some(("name", v)) => s.name = v.trim_matches('"').to_string(),
            Some(("roles", v)) => s.roles = list(v),
            Some(("roots", v)) => s.roots = list(v),
            _ => {}
        }
    }
    s.lines = body.lines().map(str::trim).filter(|l| l.starts_with("- ")).map(|l| l[2..].trim().to_string()).collect();
    let used = body.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).count();
    if let Some(bad) = s.roles.iter().find(|r| role(r).is_none()) {
        s.problem = Some(format!("unknown role \"{bad}\"; use architect, service, ui, fix or review"));
    } else if used > MAX_LINES {
        s.problem = Some(format!("{used} lines; a skill is at most {MAX_LINES} lines of bullets"));
    }
    s
}

/// `[a, b]` or `a, b`.
fn list(v: &str) -> Vec<String> {
    v.trim_matches(|c| c == '[' || c == ']').split(',').map(|x| x.trim().trim_matches('"').to_string()).filter(|x| !x.is_empty()).collect()
}

/// The skills a role receives: enabled, no problem, listing the role.
pub fn for_role<'a>(skills: &'a [Skill], role_id: &str) -> Vec<&'a Skill> {
    skills.iter().filter(|s| s.enabled && s.problem.is_none() && s.roles.iter().any(|r| r == role_id)).collect()
}

const STARTER: &[(&str, &str, &str, &[&str])] = &[
    ("architecture", "Architecture", "architect, service", &["Minimal API endpoint groups mounted by extension methods (`MapBuyerEndpoints`).", "Every query is scoped to the owner first.", "Vue: views call services; no fetch inside components."]),
    ("business-rules", "Business rules", "architect, service, review", &["Buyer code: 3–6 capital letters, unique per owner.", "A PO belongs to exactly one buyer.", "Deleting a buyer with POs is refused, never cascaded."]),
    ("code-style", "Code style", "service, ui, fix, review", &["C#: records for DTOs, `async` all the way, no `var` for numbers.", "Vue 3 `<script setup>`, Tailwind classes, shadcn-style ui kit.", "Names in plain English; files under 300 lines."]),
    ("commands", "Commands", "service, ui, fix", &["backend: dotnet build", "backend: dotnet run", "frontend: npm run build", "frontend: npm run dev", "Never run migrations or `git` commands."]),
    ("ui-kit", "UI kit", "ui", &["Use `src/components/ui/*` (Card, Button, Input, Badge).", "Empty states with an icon and one action.", "Every list has search and a loading state."]),
];

/// Write the starter skills that do not exist yet, through the guard. Returns their ids.
pub fn create_starter(roots: &MultiRoot) -> Result<Vec<String>> {
    let home = roots.primary().ok_or_else(|| anyhow!("include a folder first: skills live in the first one"))?;
    let mut made = Vec::new();
    for (id, name, for_roles, lines) in STARTER {
        let path = home.info.path.join(DIR).join(format!("{id}.md"));
        if path.exists() {
            continue;
        }
        let body: String = lines.iter().map(|l| format!("- {l}\n")).collect();
        roots.write(&path, &format!("---\nname: {name}\nroles: [{for_roles}]\nroots: []\n---\n\n{body}"))?;
        made.push(id.to_string());
    }
    Ok(made)
}

/// One allowed check command: `label: command` in `commands.md`.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Allowed {
    pub root: String,
    pub command: String,
}

/// The allow-list. Empty when the Commands skill is missing or switched off.
pub fn commands(skills: &[Skill]) -> Vec<Allowed> {
    let Some(s) = skills.iter().find(|s| s.id == "commands" && s.enabled) else { return vec![] };
    s.lines
        .iter()
        .filter_map(|l| {
            let (label, cmd) = l.split_once(':')?;
            let label = label.trim();
            if label.is_empty() || label.contains(char::is_whitespace) {
                return None;
            }
            let command = cmd.replace('`', "").split_whitespace().collect::<Vec<_>>().join(" ");
            (!command.is_empty()).then(|| Allowed { root: label.to_string(), command })
        })
        .collect()
}

/// Never run, even when listed: git, migrations, installs, chained commands.
fn forbidden(cmd: &str) -> Option<&'static str> {
    let lower = cmd.to_ascii_lowercase();
    let first = lower.split_whitespace().next().unwrap_or("");
    if ["&&", "||", ";", "|", ">", "<", "`", "$("].iter().any(|c| lower.contains(c)) {
        return Some("one command at a time: no chaining, pipes or redirects");
    }
    if first == "git" {
        return Some("psi never runs git; KAKAROT handles git");
    }
    if lower.contains("migrat") || lower.contains("ef database") {
        return Some("psi never runs migrations");
    }
    const INSTALLS: &[&str] = &["npm install", "npm i ", "npm ci", "npm add", "yarn add", "pnpm add", "pnpm install", "pip install", "uv add", "uv pip", "cargo add", "cargo install", "dotnet add", "dotnet tool install", "apt ", "apt-get", "brew ", "choco ", "winget "];
    if INSTALLS.iter().any(|i| format!("{lower} ").starts_with(i) || lower == i.trim()) {
        return Some("psi never installs packages");
    }
    None
}

/// May `cmd` run in the folder labelled `root`? Only an exact line in commands.md.
pub fn check_command(allowed: &[Allowed], root: &str, cmd: &str) -> Result<()> {
    let cmd = cmd.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(why) = forbidden(&cmd) {
        bail!("`{cmd}` is refused: {why}");
    }
    if allowed.iter().any(|a| a.root.eq_ignore_ascii_case(root) && a.command == cmd) {
        return Ok(());
    }
    bail!("`{cmd}` is not in {DIR}/commands.md for {root}; add the line `{root}: {cmd}` there to allow it")
}

#[cfg(test)]
#[path = "skills_tests.rs"]
mod tests;
