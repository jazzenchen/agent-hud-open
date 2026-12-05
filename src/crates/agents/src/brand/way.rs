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
    /// As Agent HUD tells it at the start: it asks where the person has
    /// "sessions Agent HUD starts ask first" on, and goes by the client's
    /// own settings where they have it off (`STARTS_ASK`).
    Told,
    /// Always: the way has every request shown, whatever is set.
    Always,
}

/// The setting for sessions Agent HUD starts: they ask before they act, on
/// unless the person turned it off. It holds for every agent, where the
/// way a session starts carries it (`Asks::Told`); a start that names a
/// permission level of its own keeps that.
pub const STARTS_ASK: &str = "startsAsk";

/// What a way is made of. Its id names the way in a receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Means {
    /// The client's own hooks, which Agent HUD installs.
    Hooks,
    /// Agent HUD's plugin, loaded in the client.
    Plugin,
    /// Agent HUD's observer in the client, and its mailbox.
    Observer,
    /// The desktop app's own local channel (Codex's owner socket or pipe).
    DesktopApp,
    /// The command line's shared daemon (Codex, macOS and Linux).
    Daemon,
    /// A command line in a terminal that has the session loaded (Codex).
    Terminal,
    /// The client's own queue, through a short-lived server of its program.
    Queue,
    /// Kimi Code's KAP server.
    Kap,
    /// The client's own ACP server.
    Acp,
    /// The language server the client runs on this computer (Antigravity).
    LanguageServer,
    /// A run of its command line, for one thing asked of it.
    Run,
    /// The logs and databases it keeps, which Agent HUD only reads.
    Files,
}

impl Means {
    pub fn id(self) -> &'static str {
        match self {
            Self::Hooks => "hooks",
            Self::Plugin => "plugin",
            Self::Observer => "observer",
            Self::DesktopApp => "desktopApp",
            Self::Daemon => "daemon",
            Self::Terminal => "terminal",
            Self::Queue => "queue",
            Self::Kap => "kap",
            Self::Acp => "acp",
            Self::LanguageServer => "languageServer",
            Self::Run => "run",
            Self::Files => "files",
        }
    }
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
            asks: Asks::Own,
            person: false,
        }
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
