//! Claude Code's Bypass permissions for a background session. `claude --bg`
//! refuses it, with either `--permission-mode bypassPermissions` or
//! `--dangerously-skip-permissions`, until the person has accepted Claude
//! Code's warning once in its own terminal interface, which writes
//! `"skipDangerousModePermissionPrompt": true` into its user settings (tried
//! with Claude Code 2.1.341 on 2026-12-11). Agent HUD never writes that
//! setting itself: it reads it, says so before a start, and opens a terminal
//! where Claude Code asks.
use super::*;

/// What a start refused for want of that consent says, in English: the MCP
/// caller reads it as it is, and a phone or page words its code
/// (`refusal_code`) in its own language.
pub const BYPASS_UNCONSENTED: &str = "Claude Code starts a background session in Bypass permissions only after you accept its warning once. Run `claude --dangerously-skip-permissions` in a terminal and accept it, or start in another permission mode.";

/// The code a phone or page words a refusal by, where Agent HUD knows one
/// from the failure alone.
pub fn refusal_code(failure: &Failure) -> Option<&'static str> {
    match failure {
        Failure::Rejected(why) if why == BYPASS_UNCONSENTED => Some("bypassUnconsented"),
        _ => None,
    }
}

/// A failure's own words, without its kind: what the client or Agent HUD
/// said of it.
pub fn failure_words(failure: &Failure) -> String {
    match failure {
        Failure::InvalidInput(words)
        | Failure::Unavailable(words)
        | Failure::Unsupported(words)
        | Failure::Rejected(words)
        | Failure::Protocol(words)
        | Failure::Io(words) => words.clone(),
        other => other.to_string(),
    }
}

/// Whether Claude Code's words on refusing a background start say it wants
/// that consent: "--bg with bypassPermissions requires accepting the
/// disclaimer first".
pub(super) fn wants_consent(said: &str) -> bool {
    said.contains("bypassPermissions") && said.contains("disclaimer")
}

impl SessionStarts {
    /// The code a phone or page words a failed start of `provider` by:
    /// `bypassUnconsented`, or `notInstalled` where what starts it is
    /// missing here (`missing`); None for any other failure.
    pub fn refusal_code(&self, provider: Provider, failure: &Failure) -> Option<&'static str> {
        refusal_code(failure).or_else(|| {
            matches!(failure, Failure::Unavailable(_))
                .then(|| self.missing(provider))
                .flatten()
                .map(|_| "notInstalled")
        })
    }
    /// Whether the person has accepted Claude Code's Bypass permissions
    /// warning: its user settings say so.
    pub fn bypass_consented(&self) -> bool {
        read_json(&self.config.claude_config.join("settings.json"))
            ["skipDangerousModePermissionPrompt"]
            == true
    }
    /// Opens a terminal window that runs `claude --dangerously-skip-permissions`
    /// in Agent HUD's Claude task folder (one Claude Code trusts already), so
    /// Claude Code shows its own warning and the person accepts it there or
    /// not. Nothing is written to Claude Code's settings by Agent HUD.
    pub fn open_bypass_consent(&self) -> Result<()> {
        let executable = self
            .config
            .claude()
            .ok_or_else(|| Failure::Unavailable(super::clients::CLAUDE_CLI_NEEDED.into()))?;
        let folder = self.config.task_root.join("claude");
        private_dir(&folder)?;
        let _ = self.trust_task_folder();
        crate::os::run_in_terminal(&executable, &["--dangerously-skip-permissions"], &folder)
            .map_err(Failure::Unavailable)
    }
}
