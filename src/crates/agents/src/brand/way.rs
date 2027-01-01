//! A way of working with an engine: what it is made of, what it does, the
//! systems and versions it needs, and the switch it stands behind where its
//! vendor does not allow other programs to use it.
use crate::Os;
use serde::{Deserialize, Serialize};

/// One way of working with an engine.
#[derive(Debug)]
pub struct Way {
    pub means: Means,
    /// What it does today.
    pub can: &'static [Can],
    /// The systems it runs on; empty for every one.
    pub os: &'static [Os],
    /// The oldest version of the engine it works with.
    pub oldest: Option<&'static str>,
    /// Set where the vendor does not allow other programs this way: it is
    /// off until the person turns this switch on.
    pub switch: Option<&'static Switch>,
    /// It serves only the sessions Agent HUD started through it.
    pub own: bool,
    /// Starting here keeps a controller for later turns.
    pub managed: Option<&'static Way>,
    /// Session-level options in addition to Can::Model.
    pub options: &'static [OptionKind],
    /// Whether a session started this way asks before it acts.
    pub asks: Asks,
    /// It takes the person's own request alone: another agent's does not go
    /// this way (a new Pi or OpenCode session is the person's to start).
    pub person: bool,
}

/// Whether a session a way starts asks the person before it acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Asks {
    /// As the client's own settings say: the way carries no such choice.
    Own,
    /// As the permission level the start names: the person's choice, or
    /// the client's own default (platform `SessionStarts::permission_levels`).
    Told,
    /// Always: the way has every request shown, whatever is set.
    Always,
}

/// What a way is made of. Its id names the way in a receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Means {
    /// The client's own hooks, which Agent HUD installs.
    Hooks,
    /// Agent HUD's plugin, loaded in the client.
    Plugin,
    /// Agent HUD's observer in the client, and its mailbox.
    Observer,
    /// The client's own queue, through a short-lived server of its program.
    Queue,
    /// Kimi Code's KAP server.
    Kap,
    /// The client's own ACP server.
    Acp,
    /// The language server the client runs on this computer (Antigravity).
    LanguageServer,
    /// The local agent host of the Grok Build Agents Window.
    AgentHost,
    /// A run of its command line, for one thing asked of it.
    Run,
    /// The logs and databases it keeps, which Agent HUD only reads.
    Files,
    Accessibility,
}

impl Means {
    pub fn id(self) -> &'static str {
        match self {
            Self::Hooks => "hooks",
            Self::Plugin => "plugin",
            Self::Observer => "observer",
            Self::Queue => "queue",
            Self::Kap => "kap",
            Self::Acp => "acp",
            Self::LanguageServer => "languageServer",
            Self::AgentHost => "agentHost",
            Self::Run => "run",
            Self::Files => "files",
            Self::Accessibility => "accessibility",
        }
    }
}

/// Settings accepted by this conversation transport. Start options only
/// describe creating the session, never a later message to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionKind {
    /// Explicit start/queue policies for messages to existing sessions.
    StartTurn,
    Enqueue,
    StartEffort,
    /// The CLI can start a background job for the desktop app to pick up.
    DesktopHandoff,
    /// The selected directory can be registered in the native project list.
    RegisterProject,
    /// Only independent tasks, with no project path.
    WithoutFolderOnly,
    Effort,
    Permission,
    Slash,
    /// Replies to delivered questions are user messages in the exact live turn.
    AsyncReply,
    /// One-time, human-only Computer Use decisions on a live app-server request.
    ComputerUse,
}

/// One thing a way does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Can {
    /// Says what its sessions are doing.
    Status,
    /// Hands a session a message when one of its turns ends.
    TurnEnd,
    /// Hands an idle session a message, which starts a turn.
    Idle,
    /// Starts a new session.
    Start,
    /// Answers the client's permission requests.
    Answer,
    /// Puts a message into the turn in progress.
    Steer,
    /// Stops the turn in progress.
    Stop,
    /// Names the model a message into a session it already runs goes on.
    Model,
    /// Names the model a new session starts in.
    StartModel,
}

impl Can {
    pub const ALL: [Can; 9] = [
        Self::Status,
        Self::TurnEnd,
        Self::Idle,
        Self::Start,
        Self::Answer,
        Self::Steer,
        Self::Stop,
        Self::Model,
        Self::StartModel,
    ];
}

/// The one switch of a way its vendor does not allow other programs to use.
/// Off unless the person turned it on in Settings on this computer; nothing
/// else turns it on, and it takes effect at once, with no dialog.
#[derive(Debug)]
pub struct Switch {
    /// Its key in the saved switches (`SWITCHES`): the brand, a dot and a
    /// name.
    pub id: &'static str,
    /// What it is called beside the switch.
    pub name: fn() -> String,
    /// The one line under it: what the vendor says of this way.
    pub line: fn() -> String,
    /// Where the vendor says so.
    pub source: Option<&'static str>,
}

/// The setting the switches turned on are saved in: an object from a
/// switch's id to `true`.
pub const SWITCHES: &str = "agentSwitches";

pub const POSIX: &[Os] = &[Os::MacOs, Os::Linux];

impl Way {
    /// A way that runs everywhere, for any version, with no switch.
    pub const fn new(means: Means, can: &'static [Can]) -> Self {
        Self {
            means,
            can,
            os: &[],
            oldest: None,
            switch: None,
            own: false,
            managed: None,
            options: &[],
            asks: Asks::Own,
            person: false,
        }
    }
    pub const fn managed_start(mut self, owner: &'static Way) -> Self {
        self.managed = Some(owner);
        self
    }
    pub fn starts_managed(&self) -> bool {
        self.own || self.managed.is_some()
    }
    pub const fn options(mut self, options: &'static [OptionKind]) -> Self {
        self.options = options;
        self
    }
    pub const fn for_the_person(mut self) -> Self {
        self.person = true;
        self
    }
    pub const fn asks(mut self, asks: Asks) -> Self {
        self.asks = asks;
        self
    }
    pub const fn on(mut self, os: &'static [Os]) -> Self {
        self.os = os;
        self
    }
    pub const fn from_version(mut self, oldest: &'static str) -> Self {
        self.oldest = Some(oldest);
        self
    }
    pub const fn behind(mut self, switch: &'static Switch) -> Self {
        self.switch = Some(switch);
        self
    }
    /// For the sessions Agent HUD started through it alone.
    pub const fn own_sessions(mut self) -> Self {
        self.own = true;
        self
    }
    pub fn can(&self, what: Can) -> bool {
        self.can.contains(&what)
    }
    pub fn runs_on(&self, os: Os) -> bool {
        self.os.is_empty() || self.os.contains(&os)
    }
}
