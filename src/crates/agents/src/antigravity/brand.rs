//! Antigravity as a brand: its command line (`agy`), its desktop app and
//! its IDE. The CLI keeps separate conversations. Newer Windows IDE builds
//! can use the desktop app's conversation folder.
//!
//! CLI sessions start with `agy acp`. Google's terms
//! allow other apps to run its unmodified command line, and its support's
//! answer in antigravity-cli issue 2053 names `agy acp` on the person's own
//! computer as fine. Starts have their own data folder. A message from
//! the person can resume a closed CLI conversation in a fresh process.
//!
//! The language server its apps run is the only way into the sessions the
//! apps already have. The same answer of Google's
//! support says other apps should never call it, and its terms allow only
//! supported interfaces. So that way is off until the person turns its one
//! switch on. In smart mode a running Desktop then gets new chats by
//! default. A manual CLI choice and managed starts still go to agy.
//!
//! Messages from other agents have a switch of Antigravity's own, since
//! Google's answer is about one person using it interactively.
use crate::brand::{
    Asks, Brand, Can::*, Engine, Fit, Fitting, Kind, Means, OptionKind, Sessions, Switch, Way,
    POSIX,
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
        tr!("Interacting with Antigravity Desktop or IDE requires Language Server. Google's support says other apps should not call it, and breaking its terms can cost your Antigravity access. It works with existing sessions in Antigravity Desktop and IDE, including messages during a turn. It cannot access CLI sessions, including those Agent HUD starts with agy. In automatic mode, new chats default to Desktop while it is running. You can also choose the CLI.")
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
/// permission requests, stopping their turn, and a message into their turn
/// in progress: a second prompt, which the server takes while a turn runs.
/// It ends the first prompt at once and goes on to the second when the
/// answer it is writing is done; it does not cut that answer short (macOS,
/// agy 1.5.25, 2026-12-06, through Agent HUD's helper). A server older than
/// the oldest measured is refused.
static ACP: Way = Way::new(
    Means::Acp,
    &[TurnEnd, Idle, Start, Steer, Answer, Stop, StartModel],
)
.from_version(super::acp::OLDEST)
.own_sessions()
.options(&[OptionKind::Permission, OptionKind::Enqueue])
.asks(Asks::Always);
/// The language server: every session its apps have, a new one, its model
/// with each message, a message into a turn in progress, its requests, and
/// stopping a turn.
static SERVICE: Way = Way::new(
    Means::LanguageServer,
    &[TurnEnd, Idle, Start, Steer, Answer, Stop, Model, StartModel],
)
.options(&[
    OptionKind::RegisterProject,
    OptionKind::StartTurn,
    OptionKind::Enqueue,
])
.behind(&LANGUAGE_SERVER);
/// A run of `agy`, where its server cannot be used: a new session of one
/// turn, in which nothing can be approved.
static RUN: Way =
    Way::new(Means::Run, &[Start, StartModel]).options(&[OptionKind::RegisterProject]);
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
    commands: &[super::process::PROGRAM],
    cli_task: Some(super::process::task),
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
    // CLI is always available independently of the opt-in desktop service.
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
