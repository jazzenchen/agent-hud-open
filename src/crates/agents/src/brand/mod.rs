//! One agent as the person knows it: a brand, with a row of its own in
//! Settings. Everything Agent HUD does with an agent is read from here:
//! where a message goes, what starts a session, who answers a request,
//! where its quota is read, what Settings shows and whether a phone may
//! reply. No other table says any of it.
//!
//! A brand is made of three things:
//!
//! - its **engines**: the forms it is installed in on a computer (a desktop
//!   app, a command line, an IDE). Each says how it is found, the ways
//!   Agent HUD works with it, first choice first, and what Agent HUD puts
//!   into it (`Fitting`);
//! - its **quota**: the account readers whose readings are its
//!   (`account::Provider`, each with its own ways of reading);
//! - the APIs and relays the person added for it, which are theirs and live
//!   in the settings, not here.
//!
//! The person chooses no engine and no way. What can be used is used, in
//! the order the brand states (`pick`). A way its vendor does not allow
//! other programs to use is off until the person turns its one switch on
//! (`Switch`).
//!
//! An agent's brand is declared in its own folder (`claude/brand.rs`) and
//! listed in `ALL`. An edition with an id of its own (Qoder CN) is a brand.
use crate::{Discovery, Os};
use serde::{Deserialize, Serialize};

pub mod agents;
pub mod choice;
pub mod cli;
pub mod conversation;
pub mod hooked;
pub mod install;
pub mod pick;
pub mod read;
mod reason_words;
mod way;

pub use choice::{Choice, ENGINES};
pub use pick::{pick, pick_chosen, Ask, Pick, Reason, State};
pub use way::{Asks, Can, Means, OptionKind, Switch, Way, POSIX, SWITCHES};

/// Every brand that has moved here, in the order Settings lists them. An
/// agent not listed yet still goes by the tables it had before.
pub static ALL: &[&Brand] = &[
    &crate::claude::brand::BRAND,
    &crate::codex::brand::BRAND,
    &crate::antigravity::brand::BRAND,
    &crate::gemini::BRAND,
    &crate::gemini_web::BRAND,
    &crate::muse::BRAND,
    &crate::deepseek::brand::BRAND,
    &crate::grok::brand::BRAND,
    &crate::grok::brand::BOT,
    &crate::kimi::brand::BRAND,
    &crate::cursor::brand::BRAND,
    &crate::zcode::brand::BRAND,
    &crate::buddy::brand::CODEBUDDY,
    &crate::buddy::brand::CODEBUDDY_CN,
    &crate::buddy::brand::WORKBUDDY,
    &crate::buddy::brand::WORKBUDDY_INTL,
    &crate::qoder::brand::BRAND,
    &crate::qoder::brand::BRAND_CN,
    &crate::qoder::brand::BRAND_WORK,
    &crate::trae::brand::BRAND,
    &crate::trae::brand::BRAND_CN,
    &crate::pi::brand::BRAND,
    &crate::opencode::brand::BRAND,
    &crate::pi::brand::OH_MY_PI,
    &crate::opencode::brand::KILO,
    &crate::opencode::brand::MIMO_CODE,
    &crate::opencode::brand::TELEAGENT,
    &crate::copilot::brand::BRAND,
    &crate::qwen::brand::BRAND,
    &crate::devin::brand::BRAND,
    &crate::droid::brand::BRAND,
    &crate::hermes::brand::BRAND,
    &crate::alma::brand::BRAND,
    &crate::goose::brand::BRAND,
    &crate::openclaw::brand::BRAND,
    &crate::cline::brand::CLINE,
    &crate::cline::brand::ROO,
    &crate::glm::brand::BRAND,
    &crate::minimax::brand::BRAND,
    &crate::minimax_code::brand::BRAND,
    &crate::ark::brand::BRAND,
];

/// The brand with this id.
pub fn by_id(id: &str) -> Option<&'static Brand> {
    ALL.iter().copied().find(|brand| brand.id == id)
}

/// The brand an engine belongs to, by the engine's id in Settings.
pub fn of_engine(id: &str) -> Option<&'static Brand> {
    ALL.iter()
        .copied()
        .find(|brand| brand.engines.iter().any(|engine| engine.id == id))
}

#[derive(Debug)]
pub struct Brand {
    /// The agent's id: what sessions, settings and the ledger use.
    pub id: &'static str,
    pub name: &'static str,
    /// Its engines, in the order a new session tries them.
    pub engines: &'static [Engine],
    /// Whether one engine's ways reach another's sessions.
    pub sessions: Sessions,
    /// The switch for other agents' messages, wakes and starts, where its
    /// vendor's terms limit them or do not say: on by default and the
    /// person's to turn off; none where the vendor allows them (`agents`).
    pub agents: Option<&'static Switch>,
    /// The account readers whose readings are this brand's quota, by their
    /// ids (`account::Provider::id`); empty where nothing is read.
    pub quota: &'static [&'static str],
}

/// One form a brand is installed in.
pub struct Engine {
    pub kind: Kind,
    /// Its id in Settings: its path and what is saved of it go under it.
    pub id: &'static str,
    pub name: &'static str,
    /// How Agent HUD tells it is on this computer.
    pub found: &'static Discovery,
    /// The ways Agent HUD works with it, first choice first. A way two
    /// engines share is one static in both lists.
    pub ways: &'static [&'static Way],
    /// What Agent HUD puts into it, and checks when it starts.
    pub fittings: &'static [Fit],
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .finish()
    }
}

/// What an engine is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Desktop,
    /// An IDE that is the agent's own window (Antigravity IDE, Qoder, Cursor).
    Ide,
    Cli,
}

/// Whether a session one engine has can be served through another's ways:
/// only where they keep one store of sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sessions {
    Shared,
    /// Each engine's sessions are its own; also said of a brand with one.
    Apart,
}

/// One thing Agent HUD puts into an engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Fitting {
    /// Its hooks in the client's settings.
    Hooks,
    /// Its plugin for the client.
    Plugin,
    /// Its observer extension in the client.
    Observer,
    /// The HUD tools, as an MCP server the client runs.
    Tools,
}

/// A fitting, and the systems it is installed on; empty for every one.
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub what: Fitting,
    pub os: &'static [Os],
}

impl Fit {
    pub const fn everywhere(what: Fitting) -> Self {
        Self { what, os: &[] }
    }
    pub fn on(&self, os: Os) -> bool {
        self.os.is_empty() || self.os.contains(&os)
    }
}

impl Engine {
    /// Its ways that do `what`, first choice first.
    pub fn ways(&self, what: Can) -> impl Iterator<Item = &'static Way> + '_ {
        self.ways.iter().copied().filter(move |way| way.can(what))
    }
    /// Whether a way of it does `what` on `os`, switches aside.
    pub fn can_on(&self, what: Can, os: Os) -> bool {
        self.ways(what).any(|way| way.runs_on(os))
    }
}

impl Brand {
    pub fn engine(&self, id: &str) -> Option<&'static Engine> {
        self.engines.iter().find(|engine| engine.id == id)
    }
    /// Engines whose sessions are addressed under this brand's own source.
    /// Build is listed with Grok but its messages still use Cursor's channel.
    pub fn source_engines(&self) -> impl Iterator<Item = &'static Engine> + '_ {
        self.engines
            .iter()
            .filter(|engine| crate::split::source_of(engine.id) == self.id)
    }

    /// Whether the session source alone identifies one of several engines.
    pub fn source_engine_id(&self) -> Option<&'static str> {
        if self.engines.len() < 2 {
            return None;
        }
        let mut engines = self.source_engines();
        let only = engines.next()?;
        engines.next().is_none().then_some(only.id)
    }

    /// Its first engine of `kind`.
    pub fn engine_of(&self, kind: Kind) -> Option<&'static Engine> {
        self.engines.iter().find(|engine| engine.kind == kind)
    }
    /// Whether a way of any engine does `what` on `os`, switches aside.
    pub fn can_on(&self, what: Can, os: Os) -> bool {
        self.engines.iter().any(|engine| engine.can_on(what, os))
    }
    /// Every switch its ways stand behind, each once.
    pub fn switches(&self) -> Vec<&'static Switch> {
        let mut all: Vec<&'static Switch> = Vec::new();
        // Sharing changes the app-server connection, not the permissions
        // granted to every thread or the agents allowed to message it.
        if self.id == crate::codex::brand::BRAND.id {
            all.push(&crate::codex::brand::SHARING);
        }
        let ways = self.engines.iter().flat_map(|engine| engine.ways.iter());
        for switch in ways.filter_map(|way| way.switch).chain(self.agents) {
            {
                if !all.iter().any(|known| known.id == switch.id) {
                    all.push(switch);
                }
            }
        }
        all
    }
}

/// The switch with this id, of any brand.
pub fn switch(id: &str) -> Option<&'static Switch> {
    ALL.iter()
        .flat_map(|brand| brand.switches())
        .find(|switch| switch.id == id)
}

#[cfg(test)]
mod tests;
