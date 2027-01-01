//! HUD tools in each agent client: Agent HUD's MCP server, registered where
//! that client looks for MCP servers, and one skill that teaches the agent
//! how to use it. Settings adds and removes the two together.
use crate::clients::deepseek::homes;
use std::{
    fs,
    path::{Path, PathBuf},
};

mod places;
pub use places::Places;
use places::{antigravity, opencode, pi, qoder, trae_mcp};
mod codex_toml;
mod deepseek;
#[cfg(test)]
mod grok_tests;
mod mcp_json;
mod skill;
#[cfg(test)]
mod tests;
mod turned_off;

pub use skill::{SkillState, SKILL_FOLDER};

/// The name each client knows Agent HUD's MCP server by.
pub const SERVER_NAME: &str = "agent-hud";

/// What an entry Agent HUD writes puts after `--mcp`, followed by the id of
/// the client the entry is in: the server then knows which client started it.
pub const CLIENT_ARGUMENT: &str = "--client=";

/// A client Settings can give HUD tools to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    ClaudeCode,
    Codex,
    Cursor,
    DeepSeek,
    Antigravity,
    ZCode,
    WorkBuddy,
    Kimi,
    Grok,
    Qoder,
    Trae,
    TraeCn,
    Pi,
    OpenCode,
}

/// In the order Settings shows them.
pub const CLIENTS: [Client; 14] = [
    Client::ClaudeCode,
    Client::Codex,
    Client::Cursor,
    Client::DeepSeek,
    Client::Antigravity,
    Client::ZCode,
    Client::WorkBuddy,
    Client::Kimi,
    Client::Grok,
    Client::Qoder,
    Client::Trae,
    Client::TraeCn,
    Client::Pi,
    Client::OpenCode,
];

impl Client {
    pub fn from_id(id: &str) -> Option<Self> {
        CLIENTS.into_iter().find(|client| client.id() == id)
    }

    /// The id Settings and the host use.
    pub fn id(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claudeCode",
            Self::Codex => "codex",
            Self::Cursor => "cursor",
            Self::DeepSeek => "deepseek",
            Self::Antigravity => "antigravity",
            Self::ZCode => "zcode",
            Self::WorkBuddy => "workbuddy",
            Self::Kimi => "kimi",
            Self::Grok => "grok-cli",
            Self::Qoder => "qoder",
            Self::Trae => "trae",
            Self::TraeCn => "traeCn",
            Self::Pi => "pi",
            Self::OpenCode => "opencode",
        }
    }

    /// The arguments this client's entry starts Agent HUD's server with:
    /// `--mcp` and the client it is in. The server cannot tell its client by
    /// its environment: an app started from a Claude Code session inherits
    /// that session's id, and a DeepSeek Harness app opened that way had every
    /// call taken for that Claude Code session's.
    pub fn server_args(self) -> [String; 2] {
        ["--mcp".into(), format!("{CLIENT_ARGUMENT}{}", self.id())]
    }

    /// The vendor's own name for the client.
    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Cursor => "Cursor",
            Self::DeepSeek => "DeepSeek Harness",
            Self::Antigravity => "Antigravity",
            Self::ZCode => "ZCode",
            Self::WorkBuddy => "WorkBuddy",
            Self::Kimi => "Kimi Code",
            Self::Grok => "Grok CLI",
            Self::Qoder => "Qoder",
            Self::Trae => "TRAE",
            Self::TraeCn => "TRAE CN",
            Self::Pi => "Pi",
            Self::OpenCode => "OpenCode",
        }
    }

    pub fn command(self) -> Option<&'static str> {
        match self {
            Self::ClaudeCode => Some("claude"),
            Self::Codex => Some("codex"),
            _ => None,
        }
    }

    /// The folder this client reads the user's skills from.
    pub fn skills(self, places: &Places) -> PathBuf {
        match self {
            Self::ClaudeCode => places.claude.join("skills"),
            Self::Codex => places.home.join(".agents").join("skills"),
            Self::Cursor => places.home.join(".cursor").join("skills"),
            Self::DeepSeek => places.deepseek.join("skills"),
            Self::Antigravity => antigravity(places).join("skills"),
            Self::ZCode => places.home.join(".zcode").join("skills"),
            Self::WorkBuddy => places.home.join(".workbuddy").join("skills"),
            Self::Kimi => places.home.join(".kimi-code").join("skills"),
            Self::Grok => places.grok_home().join("skills"),
            Self::Qoder => qoder(places).join("skills"),
            Self::Trae => places.home.join(".trae").join("skills"),
            Self::TraeCn => places.home.join(".trae-cn").join("skills"),
            // Both read the Agent Skills folder Codex uses too, beside their
            // own: one copy there, never a second one they would both list.
            Self::Pi | Self::OpenCode => places.home.join(".agents").join("skills"),
        }
    }

    /// The settings file Agent HUD edits to add its MCP server.
    pub fn settings(self, places: &Places) -> Option<PathBuf> {
        match self {
            Self::Cursor => Some(places.home.join(".cursor").join("mcp.json")),
            Self::DeepSeek => Some(places.deepseek.join("cordis.patch.yml")),
            Self::Antigravity => Some(antigravity(places).join("mcp_config.json")),
            Self::ZCode => Some(places.home.join(".zcode/cli/config.json")),
            Self::WorkBuddy => Some(places.home.join(".workbuddy/mcp.json")),
            Self::Kimi => Some(places.home.join(".kimi-code/mcp.json")),
            Self::Grok => Some(places.grok_home().join("config.toml")),
            Self::Qoder => Some(qoder(places).join("settings.json")),
            Self::Trae => Some(trae_mcp(places, "Trae")),
            Self::TraeCn => Some(trae_mcp(places, "Trae CN")),
            Self::Pi => Some(pi(places).join("mcp.json")),
            Self::OpenCode => Some(opencode(places).join("opencode.json")),
            Self::ClaudeCode | Self::Codex => None,
        }
    }

    /// Whether a client without a command line is on this machine: its
    /// folder, or its app.
    pub fn present(self, places: &Places) -> bool {
        // As the install record has it: at the place set in Settings for
        // the client when there is one.
        let app = |client: &str, name: &str| {
            crate::installs::client_application(
                &places.home,
                &places.environment,
                client,
                &[name],
                &[],
            )
            .found
        };
        match self {
            Self::Cursor => {
                places.home.join(".cursor").is_dir()
                    || app("cursor", "Cursor")
                    || crate::discovery::present(
                        &places.home,
                        &places.environment,
                        agent_hud_agents::grok::build::CLIENT,
                        &agent_hud_agents::grok::build::FOUND,
                    )
            }
            Self::DeepSeek => {
                places.deepseek_homes().iter().any(|home| home.is_dir())
                    || app("deepseek", "DeepSeek Harness")
            }
            Self::Antigravity => antigravity(places).is_dir() || app("antigravity", "Antigravity"),
            Self::ZCode => places.home.join(".zcode").is_dir() || app("zcode", "ZCode"),
            Self::WorkBuddy => {
                places.home.join(".workbuddy").is_dir() || app("workbuddy", "WorkBuddy")
            }
            Self::Grok => crate::discovery::present(
                &places.home,
                &places.environment,
                self.id(),
                agent_hud_agents::grok::CLI.discovery,
            ),
            Self::Kimi => {
                places.home.join(".kimi-code").is_dir() || places.home.join(".kimi").is_dir()
            }
            Self::Qoder => qoder(places).is_dir() || app("qoder", "Qoder"),
            Self::Trae => places.home.join(".trae").is_dir() || app("trae", "Trae"),
            Self::TraeCn => places.home.join(".trae-cn").is_dir() || app("trae-cn", "Trae CN"),
            Self::Pi => pi(places).is_dir(),
            Self::OpenCode => opencode(places).is_dir(),
            Self::ClaudeCode | Self::Codex => false,
        }
    }

    /// Only the executable and arguments of the named server. Never return
    /// the client's environment, other servers or the entire settings file.
    pub fn server_command(self, places: &Places) -> Result<Option<(String, Vec<String>)>, String> {
        if self == Self::DeepSeek {
            return Ok(None);
        }
        let Some(path) = self.settings(places) else {
            return Ok(None);
        };
        let Some(text) = read(&path)? else {
            return Ok(None);
        };
        if text.trim().is_empty() {
            return Ok(None);
        }
        if self == Self::Grok {
            return codex_toml::command(&text);
        }
        let root: serde_json::Value = serde_json::from_str(&text)
            .map_err(|_| format!("Invalid MCP settings: {}", path.display()))?;
        let entry = match self {
            Self::OpenCode => &root["mcp"][SERVER_NAME],
            Self::ZCode => &root["mcp"]["servers"][SERVER_NAME],
            _ => &root["mcpServers"][SERVER_NAME],
        };
        if entry.is_null() {
            return Ok(None);
        }
        let (command, args) = if self == Self::OpenCode {
            entry["command"].as_array().and_then(|a| a.split_first())
        } else {
            entry["args"]
                .as_array()
                .map(|a| (&entry["command"], a.as_slice()))
        }
        .ok_or("Unknown agent-hud MCP entry")?;
        let command = command.as_str().ok_or("Unknown agent-hud command")?;
        Ok(Some((
            command.into(),
            args.iter()
                .map(|a| a.as_str().unwrap_or_default().to_owned())
                .collect(),
        )))
    }

    /// Whether the client's settings file lists Agent HUD's server; for
    /// DeepSeek Harness, whether every home it runs in does.
    pub fn listed(self, places: &Places) -> bool {
        if self == Self::DeepSeek {
            return deepseek::homes_listing(&places.deepseek_homes())
                .into_iter()
                .all(|listed| listed);
        }
        let Some(file) = self.settings(places) else {
            return false;
        };
        let Ok(text) = read(&file) else {
            return false;
        };
        match self {
            Self::Grok => text.is_some_and(|text| codex_toml::listed(&text)),
            Self::ZCode => mcp_json::listed_zcode(text.as_deref()),
            Self::OpenCode => mcp_json::listed_opencode(text.as_deref()),
            Self::ClaudeCode | Self::Codex | Self::DeepSeek => false,
            _ => mcp_json::listed(text.as_deref()),
        }
    }

    /// Whether any place the client reads lists the server: DeepSeek Harness
    /// may have it in one home and not yet in that of a desktop app put in
    /// since. The person took the server out only where none lists it.
    pub fn listed_somewhere(self, places: &Places) -> bool {
        match self {
            Self::DeepSeek => deepseek::homes_listing(&places.deepseek_homes()).contains(&true),
            _ => self.listed(places),
        }
    }

    /// Adds (`Some(executable)`) or removes (`None`) Agent HUD's server in the
    /// client's settings file. Returns whether the file changed.
    pub fn set_server(self, places: &Places, executable: Option<&Path>) -> Result<bool, String> {
        let server = executable.map(|path| (path, self.server_args()));
        let server = server.as_ref().map(|(path, args)| (*path, &args[..]));
        if self == Self::DeepSeek {
            return deepseek::set(&places.deepseek_homes(), server);
        }
        let file = self
            .settings(places)
            .ok_or("This client adds MCP servers with its own command")?;
        let target = crate::hooks::settings_target(&file)?;
        let original = read(&target)?;
        let updated = match self {
            Self::Grok => codex_toml::edit(original.as_deref(), server)?,
            Self::ZCode => mcp_json::edit_zcode(self.name(), original.as_deref(), server)?,
            Self::OpenCode => mcp_json::edit_opencode(self.name(), original.as_deref(), server)?,
            Self::ClaudeCode | Self::Codex | Self::DeepSeek => {
                unreachable!("no settings file of its own here")
            }
            Self::Trae | Self::TraeCn => {
                mcp_json::edit_quoted(self.name(), original.as_deref(), server)?
            }
            _ => mcp_json::edit(self.name(), original.as_deref(), server)?,
        };
        if updated == original {
            return Ok(false);
        }
        crate::hooks::write_settings(&target, updated.as_deref().map(str::as_bytes))?;
        Ok(true)
    }

    /// Every folder the skill goes into: the client's one, or one in each
    /// home DeepSeek Harness runs in.
    fn skill_folders(self, places: &Places) -> Vec<PathBuf> {
        match self {
            Self::DeepSeek => places
                .deepseek_homes()
                .iter()
                .map(|home| home.join("skills"))
                .collect(),
            _ => vec![self.skills(places)],
        }
    }

    pub fn skill_files(self, places: &Places) -> Vec<(PathBuf, SkillState, Option<&'static str>)> {
        self.skill_folders(places)
            .into_iter()
            .map(|folder| {
                let state = skill::state(&folder);
                (
                    folder.join(SKILL_FOLDER).join("SKILL.md"),
                    state,
                    (state == SkillState::Current).then_some(skill::TEXT),
                )
            })
            .collect()
    }

    /// How the skill stands: a folder that lacks this version's copy speaks
    /// before one that holds someone else's skill.
    pub fn skill_state(self, places: &Places) -> SkillState {
        let folders = self.skill_folders(places);
        let states = folders.iter().map(|folder| skill::state(folder));
        let rank = |state: &SkillState| match state {
            SkillState::Missing => 0,
            SkillState::Older => 1,
            SkillState::Foreign => 2,
            SkillState::Current => 3,
        };
        states.min_by_key(rank).unwrap_or(SkillState::Missing)
    }

    /// Writes the skill, or brings Agent HUD's older copy up to date. A
    /// folder of the same name that Agent HUD did not write stays untouched,
    /// and so is refused. Returns whether a file changed.
    pub fn add_skill(self, places: &Places) -> Result<bool, String> {
        homes::each(&self.skill_folders(places), skill::add)
    }

    /// Removes Agent HUD's skill; someone else's folder of the same name stays.
    pub fn remove_skill(self, places: &Places) -> Result<(), String> {
        homes::each(&self.skill_folders(places), |folder| {
            skill::remove(folder).map(|()| false)
        })
        .map(drop)
    }
}

/// Points Agent HUD's entry in Codex's `config.toml` (`file`) at `executable`
/// with Codex's own arguments, changing only its command and args. Returns
/// whether the file changed; an error when it lists no entry Agent HUD can
/// change, so the caller can fall back to Codex's command line.
pub fn repoint_codex_server(file: &Path, executable: &Path) -> Result<bool, String> {
    let target = crate::hooks::settings_target(file)?;
    let original = read(&target)?.ok_or("Codex's config.toml is missing")?;
    let updated = codex_toml::repoint(&original, executable, &Client::Codex.server_args())
        .ok_or("Codex's config.toml lists no agent-hud server Agent HUD can change")?;
    if updated == original {
        return Ok(false);
    }
    crate::hooks::write_settings(&target, Some(updated.as_bytes()))?;
    Ok(true)
}

/// Settings files are small; anything bigger is not one Agent HUD should edit.
const LIMIT: u64 = 4 * 1024 * 1024;

/// A settings file's text, None when it does not exist.
pub(crate) fn read(path: &Path) -> Result<Option<String>, String> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.len() > LIMIT => {
            return Err(format!("{} is too large to edit", path.display()))
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(format!("{} could not be read", path.display())),
    }
    let bytes = fs::read(path).map_err(|_| format!("{} could not be read", path.display()))?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| format!("{} is not UTF-8 text", path.display()))
}
