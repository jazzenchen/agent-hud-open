//! One agent as Agent HUD works with it, in four layers that each say one
//! thing (owner, 2026-12-05):
//!
//! - a `Provider` is one agent: its name, its one quota and its clients;
//! - a `Client` is a desktop app, an IDE or a command line: whether it is
//!   installed and where, and the channels it has;
//! - a `Channel` is one way of talking to it, in the client's order of
//!   choice, with what it needs before it may be used;
//! - a `Can` is one thing a channel does.
//!
//! This is a description beside the tables that run today (`Agent`,
//! `split::SPLIT`, platform's `delivery::Provider`, `access`): nothing reads
//! it yet. Tests hold it to what those tables answer (`tests`, and platform's
//! and messaging's `provider_pins`), so the tables can later be replaced by
//! it one at a time.
//!
//! It lives in this crate because every other one already depends on it:
//! core, platform (the delivery table) and messaging all read the registry
//! here, and choosing a route (`route`) is arithmetic over the description
//! that touches no process, socket or file.
//!
//! Adding an agent is one `Provider` in `table`, listed in `table::ALL`.
use crate::access::Route;
use crate::Os;
use serde::{Deserialize, Deserializer, Serialize};

pub mod install;
pub mod quota;
pub mod reason;
pub mod route;
pub mod standing;
#[rustfmt::skip]
pub mod table;

pub use route::{route, route_own, Now, Preference, Reason, Receipt};
pub use standing::{standing, Standing};
pub use table::ALL;

/// One agent. Editions with ids of their own (Qoder, Qoder CN, QoderWork)
/// are separate providers.
pub struct Provider {
    /// The agent's id (`Agent::id`): what sessions, settings and the ledger
    /// use.
    pub id: &'static str,
    pub name: &'static str,
    /// Its clients, in the order a session whose client is unknown tries
    /// them.
    pub clients: &'static [Client],
    /// Whether one client's channels reach another's sessions.
    pub sessions: Sessions,
    /// Its own smart order for a new session: the side tried first. Within
    /// a side the clients go as `clients` lists them, and each client's
    /// channels as it lists them. No rule puts one side first for every
    /// agent (owner, 2026-12-05).
    pub smart: Side,
    /// Its one quota; none for an agent with nothing to read.
    pub quota: Option<&'static quota::Quota>,
}

/// One installed form of an agent. An editor extension that brings a command
/// line of its own (Claude Code's and Codex's in VS Code) is no client: it is
/// one of the places the command line is installed from (`install::Source`).
pub struct Client {
    pub kind: Kind,
    /// Its id in Settings today (`split::Client::id`, or the agent's own).
    /// Two clients Settings does not tell apart yet share one.
    pub id: &'static str,
    pub name: &'static str,
    /// Its channels, first choice first. A channel two clients share is the
    /// same static in both lists.
    pub channels: &'static [&'static Channel],
}

/// What a client is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Desktop,
    /// An IDE that is the agent's own window (Antigravity IDE, Qoder, Cursor).
    Ide,
    Cli,
}

/// The two sides a route preference chooses between: an IDE counts with the
/// desktop apps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Desktop,
    Cli,
}

impl Kind {
    pub fn side(self) -> Side {
        match self {
            Self::Desktop | Self::Ide => Side::Desktop,
            Self::Cli => Side::Cli,
        }
    }
}

/// Whether a session one client started can be served through another's
/// channels: only where they keep one store of sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sessions {
    /// One store: any client's channel reaches any session.
    Shared,
    /// Each client's sessions are its own; also said of a provider with one
    /// client.
    Apart,
}

/// One way of talking to a client.
pub struct Channel {
    pub means: Means,
    /// What it does today, not what it may one day.
    pub can: &'static [Can],
    /// What must hold before it is used. One that does not hold keeps the
    /// channel out of a route, and the receipt says which.
    pub needs: &'static [Needs],
    pub built: Built,
    /// It serves only the sessions Agent HUD started through it: a server
    /// of Agent HUD's own, which never opens a session another program made
    /// (`agy acp` in its own data folder, Codex's own app-server).
    pub own: bool,
}

/// What a channel is made of. Its name is the channel's id in a receipt.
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
    /// The client's own queue, through a short-lived server of its program
    /// (`codex app-server`).
    Queue,
    /// A server of the client's program that Agent HUD starts and keeps for
    /// sessions of its own.
    OwnServer,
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
            Self::OwnServer => "ownServer",
            Self::Kap => "kap",
            Self::Acp => "acp",
            Self::LanguageServer => "languageServer",
            Self::Run => "run",
            Self::Files => "files",
        }
    }
}

/// One thing a channel does. Reading a quota is none of them: that goes by
/// the account (`quota`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Can {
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
    /// Names the model a message into a session it already runs goes on.
    Model,
    /// Names the model a new session starts in.
    StartModel,
    /// Reads its sessions.
    Read,
}

impl Can {
    pub const ALL: [Can; 8] = [
        Self::TurnEnd,
        Self::Idle,
        Self::Start,
        Self::Answer,
        Self::Steer,
        Self::Model,
        Self::StartModel,
        Self::Read,
    ];
}

/// Abilities as they arrive from another device or an older build: one this
/// build does not know is left out, so what cannot be read counts as cannot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Cans(pub Vec<Can>);

impl<'de> Deserialize<'de> for Cans {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let names = Vec::<serde_json::Value>::deserialize(deserializer)?;
        Ok(Self(
            names
                .into_iter()
                .filter_map(|name| serde_json::from_value(name).ok())
                .collect(),
        ))
    }
}

/// What must hold before a channel is used.
#[derive(Clone, Copy, Debug)]
pub enum Needs {
    /// The person turned this route on by hand, having read its notice
    /// (`access::Route`). A smart route passes over the channel until then.
    Allowed(&'static Route),
    /// The client is at least this version.
    Version(&'static str),
    /// It runs on these operating systems alone.
    Os(&'static [Os]),
}

/// Whether a channel is in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Built {
    /// Agent HUD uses it today.
    Live,
    /// Described, and never chosen: its code is not built or not turned on.
    Defined,
}

pub const POSIX: &[Os] = &[Os::MacOs, Os::Linux];

impl Channel {
    /// This channel, for the sessions Agent HUD started through it alone.
    pub const fn own_sessions(mut self) -> Self {
        self.own = true;
        self
    }
    pub fn can(&self, what: Can) -> bool {
        self.can.contains(&what)
    }
    pub fn live(&self) -> bool {
        self.built == Built::Live
    }
    /// The route the person must have turned on, where it needs one.
    pub fn allowed_by(&self) -> Option<&'static Route> {
        self.needs.iter().find_map(|need| match need {
            Needs::Allowed(route) => Some(*route),
            _ => None,
        })
    }
    /// Whether it runs on `os`, by what it says of itself.
    pub fn runs_on(&self, os: Os) -> bool {
        self.needs.iter().all(|need| match need {
            Needs::Os(systems) => systems.contains(&os),
            _ => true,
        })
    }
}

impl Client {
    /// Its channels in use that do `what`, first choice first.
    pub fn ways(&self, what: Can) -> impl Iterator<Item = &'static Channel> + '_ {
        self.channels
            .iter()
            .copied()
            .filter(move |channel| channel.live() && channel.can(what))
    }
}

impl Provider {
    pub fn client(&self, kind: Kind) -> Option<&'static Client> {
        self.clients.iter().find(|client| client.kind == kind)
    }
    /// Every channel of its clients, each once.
    pub fn channels(&self) -> Vec<(&'static Client, &'static Channel)> {
        let mut all: Vec<(&Client, &Channel)> = Vec::new();
        for client in self.clients {
            for channel in client.channels {
                if !all.iter().any(|(_, known)| std::ptr::eq(*known, *channel)) {
                    all.push((client, channel));
                }
            }
        }
        all
    }
    /// Whether a channel in use of any of its clients does `what`.
    pub fn can(&self, what: Can) -> bool {
        self.clients
            .iter()
            .any(|client| client.ways(what).next().is_some())
    }
    /// Whether one does on `os`.
    pub fn can_on(&self, what: Can, os: Os) -> bool {
        self.clients
            .iter()
            .any(|client| client.ways(what).any(|channel| channel.runs_on(os)))
    }
}

/// The provider with this id.
pub fn by_id(id: &str) -> Option<&'static Provider> {
    ALL.iter().copied().find(|provider| provider.id == id)
}

#[cfg(test)]
#[rustfmt::skip]
mod tests;
