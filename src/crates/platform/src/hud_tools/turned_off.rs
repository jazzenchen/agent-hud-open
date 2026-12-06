//! The HUD tools the person turned off in a client's own settings, which
//! stay off until they turn them on, and Codex left without its tool
//! servers by an update of Agent HUD on Windows.
use super::{codex_toml, mcp_json, read, Client, Places};
use std::path::Path;

impl Client {
    /// Whether the person turned Agent HUD's server off in the client's own
    /// settings: it then stays off until they turn it on, in the client or
    /// with Settings' button (`turn_on`). Codex's entry is read from its
    /// `config.toml` (`codex`).
    pub fn turned_off(self, places: &Places, codex: Option<&Path>) -> bool {
        let file = match self {
            Self::Codex => codex.map(Path::to_path_buf),
            Self::ClaudeCode => None,
            _ => self.settings(places),
        };
        let Some(Ok(Some(text))) = file.map(|file| read(&file)) else {
            return false;
        };
        match self {
            Self::Codex => codex_toml::turned_off(&text),
            _ => mcp_json::turned_off(Some(&text)),
        }
    }

    /// Turns the server the person turned off on again, as they asked,
    /// starting `executable` where the client keeps it in a settings file.
    pub fn turn_on(
        self,
        places: &Places,
        codex: Option<&Path>,
        executable: &Path,
    ) -> Result<bool, String> {
        if self != Self::Codex {
            return self.set_server(places, Some(executable));
        }
        let file = codex.ok_or("Codex's config.toml was not found")?;
        let target = crate::hooks::settings_target(file)?;
        let original = read(&target)?.ok_or("Codex's config.toml is missing")?;
        let updated = codex_toml::turn_on(&original)
            .ok_or("Codex's config.toml lists no agent-hud server")?;
        if updated == original {
            return Ok(false);
        }
        crate::hooks::write_settings(&target, Some(updated.as_bytes()))?;
        Ok(true)
    }
}

/// Whether Codex runs without Agent HUD's tools, as after Agent HUD was
/// replaced on Windows: the installer stops the tool servers Codex started
/// (`Agent HUD.exe --mcp`), since they hold the file it replaces, and Codex
/// starts them again only for a new session. Codex's server runs and no tool
/// server of Codex's does. Elsewhere they keep running across an update.
pub fn codex_tools_cut() -> bool {
    #[cfg(windows)]
    {
        let Ok(processes) = crate::os::processes_named(&["codex.exe", "agent hud.exe"]) else {
            return false;
        };
        let codex = processes.iter().any(|process| {
            process
                .executable
                .to_ascii_lowercase()
                .ends_with("codex.exe")
                && process.command.contains("app-server")
        });
        let relay = processes.iter().any(|process| {
            process.command.contains("--mcp") && process.command.contains("--client=codex")
        });
        codex && !relay
    }
    #[cfg(not(windows))]
    false
}
