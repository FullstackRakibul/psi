//! The curated starter table. It adds what the registry does not say (how an
//! agent reaches a model, whether it approves its own edits) and lists agents
//! the registry lacks. Where the registry has an agent, the registry wins on
//! name, version, licence and how to install it.

use super::Route;

pub struct Starter {
    pub id: &'static str,
    pub name: &'static str,
    pub license: &'static str,
    pub description: &'static str,
    /// Access from the curated table. It becomes the card's route only when
    /// `agents/oddity-routes.json` has a verified entry; otherwise own sign-in.
    pub access: Route,
    /// Never sends session/request_permission: edits land without a review card.
    pub self_approves: bool,
    /// Not an ACP agent: runs in a terminal tab (phase V5).
    pub terminal: bool,
    /// A fixed command for agents the registry does not list.
    pub command: Option<(&'static str, &'static [&'static str])>,
    /// How to get it when psi cannot install it.
    pub hint: Option<&'static str>,
}

const fn acp(id: &'static str, name: &'static str, license: &'static str, route: Route, description: &'static str) -> Starter {
    Starter { id, name, license, description, access: route, self_approves: false, terminal: false, command: None, hint: None }
}

pub const STARTERS: &[Starter] = &[
    Starter {
        command: Some(("agent", &["acp"])),
        hint: Some("Comes with the Oddity CLI: install it, then sign in with your odd_… key."),
        ..acp("pandulipi", "pandulipi", "GPL-3.0", Route::Oddity, "Oddity's coding agent, through your odd_… key.")
    },
    acp("opencode", "OpenCode", "MIT", Route::Oddity, "Open source coding agent for the terminal."),
    acp("goose", "goose", "Apache-2.0", Route::Oddity, "Open source, extensible AI agent."),
    acp("qwen-code", "Qwen Code", "Apache-2.0", Route::Both, "Qwen's coding agent; free sign-in with a Qwen account."),
    acp("cline", "Cline", "Apache-2.0", Route::Both, "Autonomous coding agent."),
    acp("gemini", "Gemini CLI", "Apache-2.0", Route::Own, "Google's agent; free tier with a Google account."),
    acp("codex-acp", "Codex", "Apache-2.0", Route::Own, "OpenAI's coding agent; sign in with ChatGPT or your own key in Codex."),
    acp("kimi-code", "Kimi CLI", "MIT", Route::Own, "Moonshot AI's coding agent."),
    acp("mistral-vibe", "Mistral Vibe", "Apache-2.0", Route::Own, "Mistral's coding agent."),
    Starter { self_approves: true, ..acp("github-copilot-cli", "GitHub Copilot", "proprietary", Route::Both, "GitHub's coding agent; a Copilot plan, or your own model through BYOK.") },
    acp("claude-acp", "Claude Agent", "proprietary", Route::Own, "Anthropic's agent; sign in with a Claude plan."),
    Starter {
        terminal: true,
        command: Some(("aider", &[])),
        hint: Some("Install it yourself: python -m pip install aider-install && aider-install"),
        ..acp("aider", "aider", "Apache-2.0", Route::Oddity, "AI pair programming in your terminal.")
    },
    Starter {
        terminal: true,
        command: Some(("crush", &[])),
        hint: Some("Install it yourself: npm install -g @charmland/crush"),
        ..acp("crush", "Crush", "FSL-1.1-MIT", Route::Oddity, "Charm's terminal coding agent.")
    },
];

pub fn starter(id: &str) -> Option<&'static Starter> {
    STARTERS.iter().find(|s| s.id == id)
}
