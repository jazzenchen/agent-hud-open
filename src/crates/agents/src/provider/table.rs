//! Every provider, as a table: what each one's clients and channels do
//! today, and where its quota is read from. A channel says only what Agent
//! HUD does through it now; one whose code is not in use is `defined`.
//!
//! To add an agent, write its `Provider` here and list it in `ALL`. A channel
//! two clients share is one static named in both.
use super::quota::{Fetch::*, Quota, Source};
use super::Can::*;
use super::Kind::*;
use super::{Built, Can, Channel, Client, Kind, Means, Needs, Provider, Sessions, Side, POSIX};
use crate::account::QuotaReading::Full;

const fn live(means: Means, can: &'static [Can], needs: &'static [Needs]) -> Channel {
    Channel {
        means,
        can,
        needs,
        built: Built::Live,
        own: false,
    }
}
const fn client(
    kind: Kind,
    id: &'static str,
    name: &'static str,
    channels: &'static [&'static Channel],
) -> Client {
    Client {
        kind,
        id,
        name,
        channels,
    }
}

/// Every provider that has not moved to its brand (`crate::brand`), in
/// `agents::ALL`'s order.
pub static ALL: &[&Provider] = &[
    &GROK_CLI,
    &GROK_BOT,
    &COPILOT,
    &OPENCLAW,
    &HERMES,
    &QWEN,
    &OPENCODE,
    &PI,
    &DEVIN,
    &GLM,
    &MINIMAX,
    &MINIMAX_CODE,
    &ARK,
    &KILO,
    &MIMO_CODE,
    &TELEAGENT,
    &OH_MY_PI,
    &DROID,
    &CLINE,
    &ROO_CODE,
    &GOOSE,
];

// ---- Channels many providers have alike -------------------------------

/// Its logs and databases, read for its sessions.
static FILES: Channel = live(Means::Files, &[Read], &[]);
/// Hooks that only report: a turn ended, a session waits.
static HOOKS_REPORT: Channel = live(Means::Hooks, &[], &[Needs::Os(POSIX)]);
/// A permission hook.
static HOOKS_ASK: Channel = live(Means::Hooks, &[Answer], &[Needs::Os(POSIX)]);
/// Agent HUD's observer, which only records each turn.
static OBSERVER_RECORDS: Channel = live(Means::Observer, &[Read], &[]);
/// Agent HUD's observer and its mailbox: a message goes to the open session
/// at once, idle or not.
static OBSERVER_MAILBOX: Channel = live(Means::Observer, &[TurnEnd, Idle, Read], &[]);
/// A run of the command line that starts a session.
static RUN_STARTS: Channel = live(Means::Run, &[Start], &[]);

// ---- Pi and OpenCode, and those built on them -----------------------------

static PI: Provider = Provider {
    id: "pi",
    name: "Pi",
    clients: &[client(Cli, "pi", "Pi", &[&OBSERVER_MAILBOX, &RUN_STARTS, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    // Its ChatGPT sign-in is read as Codex's quota (`codex::pi_usage`).
    quota: None,
};
static OH_MY_PI: Provider = Provider {
    id: "omp",
    name: "Oh My Pi",
    clients: &[client(Cli, "omp", "Oh My Pi", &[&OBSERVER_RECORDS, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: None,
};
static OPENCODE: Provider = Provider {
    id: "opencode",
    name: "OpenCode",
    clients: &[client(Cli, "opencode", "OpenCode", &[&OBSERVER_MAILBOX, &RUN_STARTS, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["opencode"],
        sources: &[
            Source::client(Cli, WeAsk, Full, "OpenCode Go's key in OpenCode's auth.json"),
            Source::credentials("the same key in the environment and in other clients' configuration"),
            Source::person("an OpenCode Go key saved in Agent HUD"),
        ],
    }),
};
static KILO: Provider = Provider {
    id: "kilo",
    name: "Kilo Code",
    clients: &[client(Cli, "kilo", "Kilo Code", &[&OBSERVER_RECORDS, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: None,
};
static MIMO_CODE: Provider = Provider {
    id: "mimocode",
    name: "MiMo Code",
    clients: &[client(Cli, "mimocode", "MiMo Code", &[&OBSERVER_RECORDS, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: None,
};
static TELEAGENT: Provider = Provider {
    id: "teleagent",
    name: "TeleAgent",
    clients: &[client(Desktop, "teleagent", "TeleAgent", &[&FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: None,
};

// ---- Those Agent HUD reads, and answers where they ask through a hook -----

mod copilot {
    use super::*;
    /// Its permission hook, on every system.
    pub static HOOKS: Channel = live(Means::Hooks, &[Answer], &[]);
}
static COPILOT: Provider = Provider {
    id: "copilot",
    name: "GitHub Copilot",
    clients: &[client(Cli, "copilot", "GitHub Copilot", &[&copilot::HOOKS, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["copilot"],
        sources: &[
            Source::credentials("a GitHub token in the environment, then gh's sign-in"),
            Source::credentials("the sign-in Copilot's editor extensions keep"),
        ],
    }),
};
static QWEN: Provider = Provider {
    id: "qwen",
    name: "Qwen Code",
    clients: &[client(Cli, "qwen", "Qwen Code", &[&HOOKS_ASK, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: None,
};
static DEVIN: Provider = Provider {
    id: "devin",
    name: "Devin",
    clients: &[client(Cli, "devin", "Devin", &[&HOOKS_ASK, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["devin"],
        sources: &[Source::client(Cli, Record, Full, "the status its command line last cached")],
    }),
};
static DROID: Provider = Provider {
    id: "droid",
    name: "Factory Droid",
    clients: &[client(Cli, "droid", "Factory Droid", &[&HOOKS_ASK, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["droid"],
        sources: &[
            Source::credentials("a Factory key in the environment"),
            Source::client(Cli, WeAsk, Full, "the key in ~/.factory/.env"),
        ],
    }),
};
static HERMES: Provider = Provider {
    id: "hermes",
    name: "Hermes",
    clients: &[client(Cli, "hermes", "Hermes", &[&HOOKS_REPORT, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["hermes"],
        sources: &[Source::client(Cli, WeAsk, Full, "Hermes's saved sign-in")],
    }),
};
static GOOSE: Provider = Provider {
    id: "goose",
    name: "Goose",
    // Its hooks are described and launched nowhere yet (`goose::hooks`).
    clients: &[client(Cli, "goose", "Goose", &[&FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: None,
};

// ---- Those Agent HUD only reads --------------------------------------------

static GROK_CLI: Provider = Provider {
    id: "grok-cli",
    name: "Grok CLI",
    clients: &[client(Cli, "grok-cli", "Grok CLI", &[&FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["grok-cli"],
        sources: &[Source::client(Cli, WeAsk, Full, "Grok CLI's saved sign-in")],
    }),
};
static GROK_BOT: Provider = Provider {
    id: "grok-bot",
    name: "Grok Bot",
    clients: &[client(Desktop, "grok-bot", "Grok Bot", &[&FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["grok-bot"],
        sources: &[
            Source::credentials("Cursor's sign-in, at Cursor's level"),
            Source::client(Desktop, Record, Full, "the quota the app last cached"),
        ],
    }),
};
static OPENCLAW: Provider = Provider {
    id: "openclaw",
    name: "OpenClaw",
    clients: &[client(Cli, "openclaw", "OpenClaw", &[&FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: None,
};
static CLINE: Provider = Provider {
    id: "cline",
    name: "Cline",
    clients: &[client(Cli, "cline", "Cline", &[&FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["cline"],
        sources: &[
            Source::client(Cli, WeAsk, Full, "Cline's saved sign-in, then its key"),
            Source::credentials("a Cline key in the environment"),
        ],
    }),
};
/// An editor extension with no window or program of its own: it counts
/// with the IDEs.
static ROO_CODE: Provider = Provider {
    id: "roo-code",
    name: "Roo Code",
    clients: &[client(Ide, "roo-code", "Roo Code", &[&FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: None,
};

// ---- Plans with a quota and no client Agent HUD works with ----------------

static GLM: Provider = Provider {
    id: "glm",
    name: "GLM",
    clients: &[],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["glm"],
        sources: &[
            Source::credentials("GLM keys in the environment and in other clients' configuration"),
            Source::person("a GLM key saved in Agent HUD"),
        ],
    }),
};
static MINIMAX: Provider = Provider {
    id: "minimax",
    name: "MiniMax",
    clients: &[],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["minimax"],
        sources: &[Source::credentials(
            "MiniMax keys in the environment and in other clients' configuration",
        )],
    }),
};
static MINIMAX_CODE: Provider = Provider {
    id: "minimax-code",
    name: "MiniMax Code",
    clients: &[
        client(Desktop, "minimax-code", "MiniMax Code", &[]),
        client(Cli, "minimax-code", "mcode", &[]),
    ],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["minimax-code"],
        sources: &[Source::client(Cli, WeAsk, Full, "mcode's saved sign-in")],
    }),
};
static ARK: Provider = Provider {
    id: "ark",
    name: "Volcengine Ark",
    // `arkcli` answers for the plan and runs no sessions.
    clients: &[client(Cli, "ark", "arkcli", &[])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["ark"],
        sources: &[Source::client(Cli, ClientAsks, Full, "arkcli usage plan")],
    }),
};
