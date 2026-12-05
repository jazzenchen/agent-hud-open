//! Antigravity as a brand: its command line (`agy`), its desktop app and
//! its IDE, each of which keeps its conversations in a folder of its own.
//!
//! A new session starts with `agy acp` (owner, 2026-12-05): Google's terms
//! allow other apps to run its unmodified command line, and its support's
//! answer in antigravity-cli issue 2053 names `agy acp` on the person's own
//! computer as fine. Agent HUD gives it a data folder of its own, so it
//! never touches the conversations the person has elsewhere; it serves the
//! sessions Agent HUD started with it, and no other.
//!
//! The language server its apps run is the only way into the sessions the
//! apps already have. The same answer of Google's
//! support says other apps should never call it, and its terms allow only
//! supported interfaces. So that way is off until the person turns its one
//! switch on; what `agy acp` cannot do then goes through it.
//!
//! Messages from other agents have a switch of Antigravity's own, since
//! Google's answer is about one person using it interactively.
use crate::brand::{
    Asks, Brand, Can::*, Engine, Fit, Fitting, Kind, Means, Sessions, Switch, Way, POSIX,
};
use crate::l10n::tr;
use crate::{Discovery, Location};

const ANSWER: &str =
    "https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602";

/// The language server Antigravity's apps run on this computer.
pub static LANGUAGE_SERVER: Switch = Switch {
    id: "antigravity.languageServer",
    name: || tr!("Use Antigravity's local language server"),
    line: || {
        tr!("Google's support says other apps should not call it, and breaking its terms can cost your Antigravity access. It reaches the sessions already in the apps. There a message can also go into a turn in progress. It does not reach the sessions Agent HUD starts through agy.")
    },
    source: Some(ANSWER),
};

/// Other agents messaging Antigravity's sessions, or starting one.
pub static AGENTS: Switch = Switch {
    id: "antigravity.agents",
    name: || tr!("Let other agents message Antigravity"),
    line: || {
        tr!("Google's support says agy acp is fine for one person using it interactively on their own computer. It does not say whether other agents may drive it.")
    },
    source: Some(ANSWER),
};

/// `agy acp`: sessions Agent HUD starts with it, messages to them, their
/// permission requests, and stopping their turn. A message into a turn in
/// progress is not offered yet: `agy acp` takes a second prompt while a turn
/// runs, but through Agent HUD's helper the first answer was cut and the
/// second prompt never ran (macOS, agy 1.5.25, 2026-12-06). The order for
/// it is built (`delivery::acp::steer`) and waits for that to be found. A server older than the
/// oldest measured is refused.
static ACP: Way = Way::new(
    Means::Acp,
    &[TurnEnd, Idle, Start, Answer, Stop, StartModel],
)
.from_version(super::acp::OLDEST)
.own_sessions()
.asks(Asks::Always);
/// The language server: every session its apps have, a new one, its model
/// with each message, a message into a turn in progress, its requests, and
/// stopping a turn.
static SERVICE: Way = Way::new(
    Means::LanguageServer,
    &[TurnEnd, Idle, Start, Steer, Answer, Stop, Model, StartModel],
)
.behind(&LANGUAGE_SERVER);
/// A run of `agy`, where its server cannot be used: a new session of one
/// turn, in which nothing can be approved.
static RUN: Way = Way::new(Means::Run, &[Start, StartModel]);
/// Its hooks: a turn ended, where a session started.
static HOOKS: Way = Way::new(Means::Hooks, &[Status]).on(POSIX);
/// The conversations each engine keeps.
static FILES: Way = Way::new(Means::Files, &[Status]);

const fn gemini(path: &'static str) -> Location {
    Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], path)
}
pub static DESKTOP_FOUND: Discovery = Discovery {
    storage: &[gemini("antigravity")],
    apps: &["Antigravity"],
    bundles: &["com.google.antigravity"],
    ..Discovery::NONE
};
pub static IDE_FOUND: Discovery = Discovery {
    storage: &[gemini("antigravity-ide")],
    apps: &["Antigravity IDE"],
    ..Discovery::NONE
};
pub static CLI_FOUND: Discovery = Discovery {
    storage: &[gemini("antigravity-cli")],
    commands: &["agy"],
    ..Discovery::NONE
};

/// One `~/.gemini/config` holds the hooks and the HUD tools for all three.
const FITTINGS: &[Fit] = &[
    Fit {
        what: Fitting::Hooks,
        os: POSIX,
    },
    Fit::everywhere(Fitting::Tools),
];

pub static BRAND: Brand = Brand {
    id: "antigravity",
    name: "Antigravity",
    // Its command line first: a new session is `agy acp`'s.
    engines: &[
        Engine {
            kind: Kind::Cli,
            id: crate::split::ANTIGRAVITY_CLI,
            name: "Antigravity CLI",
            found: &CLI_FOUND,
            ways: &[&ACP, &SERVICE, &RUN, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
        Engine {
            kind: Kind::Desktop,
            id: "antigravity",
            name: "Antigravity Desktop",
            found: &DESKTOP_FOUND,
            ways: &[&SERVICE, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
        Engine {
            kind: Kind::Ide,
            id: crate::split::ANTIGRAVITY_IDE,
            name: "Antigravity IDE",
            found: &IDE_FOUND,
            ways: &[&SERVICE, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
    ],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS),
    quota: &["antigravity"],
};
