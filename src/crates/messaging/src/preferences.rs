//! The user's choices for agent messages, as the app's settings hold them.
use agent_hud_platform::brand::model::agents::{self, EARLIER};
use agent_hud_platform::brand::model::SWITCHES;
use serde_json::{json, Value};

/// Passes in a row before the user is asked to look, unless they chose another.
pub const DEFAULT_LIMIT: u32 = 10;

/// Settings → Agents. Among the agent tools: "Let agents message each
/// other" (`agentMessages`), "Send as me" (`agentMessagesAsUser`), "Ask for
/// replies" (`agentMessagesReplies`: never, when needed or always), "Steer
/// into a turn in progress" (`agentMessagesSteer`: when asked, when agents
/// decide, or always), "Steer Codex through its hooks" (`codexHookSteer`)
/// and how many passes in a row before the user looks (`agentMessagesLimit`,
/// null for no limit), and the folders agents may start sessions in
/// (`agentStartFolders`). On the Claude Code and DeepSeek Harness plugins'
/// rows: "Send messages" (`claudeMessages`, `deepseekMessages`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    /// Some agent takes another's messages: the tools are there.
    pub enabled: bool,
    /// The saved choices `takes_agents` reads; none for preferences that
    /// were not read from settings, where every agent goes by `enabled`.
    pub between: Option<Value>,
    /// The words go in as the user's own, with no label and no reply line.
    pub as_user: bool,
    /// Which messages ask for a reply (`Replies`).
    pub replies: Replies,
    /// When a message goes into a turn in progress (`Steering`).
    pub steering: Steering,
    /// A steer into a Codex turn may go through Codex's own hooks where its
    /// app takes none from outside.
    pub codex_hook_steer: bool,
    /// Passes in a row with no word from the user; None is no limit.
    pub limit: Option<u32>,
    /// Messages may go into Claude Code sessions.
    pub claude: bool,
    /// Messages may go into DeepSeek Harness sessions.
    pub deepseek: bool,
    /// Folders `start_session` may open a session in beside the clients'
    /// own: only the person adds them, in Settings.
    pub start_folders: Vec<String>,
}
/// "Ask for replies": which messages end with the line asking the recipient
/// to reply, which Agent HUD follows up when no reply comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Replies {
    /// None: the recipient is never asked, and its answer stays in its own
    /// session.
    Never,
    /// The sender says of each message (`require_reply`): one that asks
    /// carries the label and the reply line, under "Send as me" too.
    #[default]
    WhenNeeded,
    /// Every labelled message except a reply, so two agents do not answer
    /// each other until the pass limit; a reply asks only when its sender
    /// passes `require_reply`.
    Always,
}
impl Replies {
    /// `agentMessagesReplies`; before it, the switch "Ask for replies only
    /// when needed" (`agentMessagesRequireReply`), whose off was Always.
    fn read(settings: &Value) -> Self {
        match settings["agentMessagesReplies"].as_str() {
            Some("never") => Self::Never,
            Some("always") => Self::Always,
            Some(_) => Self::WhenNeeded,
            None if settings["agentMessagesRequireReply"] == false => Self::Always,
            None => Self::WhenNeeded,
        }
    }
}

/// "Steer into a turn in progress": when an agent's message goes into a
/// Codex or DeepSeek Harness turn that is running, rather than waiting for it
/// to end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Steering {
    /// Only when the user asked the sending agent to steer.
    #[default]
    WhenAsked,
    /// When the sending agent judges its words correct the work that turn is
    /// doing; a steer's last line then asks for no reply of its own.
    OnOwn,
    /// Every message to a session whose turn takes a steer now: Agent HUD
    /// steers it whatever the agent chose, and queues it should the turn end
    /// first.
    Always,
}
impl Steering {
    /// `agentMessagesSteer`; before it, the switch "Let agents decide when to
    /// steer" (`agentMessagesSteerOnOwn`), whose on was OnOwn.
    fn read(settings: &Value) -> Self {
        match settings["agentMessagesSteer"].as_str() {
            Some("onOwn") => Self::OnOwn,
            Some("always") => Self::Always,
            Some(_) => Self::WhenAsked,
            None if settings["agentMessagesSteerOnOwn"] == true => Self::OnOwn,
            None => Self::WhenAsked,
        }
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            between: None,
            as_user: false,
            replies: Replies::WhenNeeded,
            steering: Steering::WhenAsked,
            codex_hook_steer: false,
            limit: Some(DEFAULT_LIMIT),
            claude: true,
            deepseek: true,
            start_folders: Vec::new(),
        }
    }
}
impl Preferences {
    /// The choices in the app's `settings`; a setting not there yet is its default.
    pub fn read(settings: &Value) -> Self {
        let limit = match settings.get("agentMessagesLimit") {
            None => Some(DEFAULT_LIMIT),
            Some(Value::Null) => None,
            Some(limit) => limit
                .as_u64()
                .and_then(|limit| u32::try_from(limit).ok())
                .filter(|limit| *limit > 0)
                .or(Some(DEFAULT_LIMIT)),
        };
        Self {
            // Some agent takes another's messages, by each brand's own
            // rule and what the person chose (agents `brand::agents`).
            enabled: agents::any_allowed(settings),
            between: Some(json!({
                SWITCHES: settings[SWITCHES],
                EARLIER: settings[EARLIER],
            })),
            as_user: settings["agentMessagesAsUser"] == true,
            replies: Replies::read(settings),
            steering: Steering::read(settings),
            codex_hook_steer: settings["codexHookSteer"] == true,
            limit,
            claude: settings["claudeMessages"] != false,
            deepseek: settings["deepseekMessages"] != false,
            start_folders: settings["agentStartFolders"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        }
    }
}

impl Preferences {
    /// Whether other agents may message `agent`'s sessions, wake them or
    /// start one (agents `brand::agents`).
    pub fn takes_agents(&self, agent: &str) -> bool {
        match &self.between {
            Some(saved) => agents::allowed(agent, saved),
            None => self.enabled,
        }
    }
}
