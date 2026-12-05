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
use crate::account::QuotaReading::{Full, Official};
use crate::antigravity::routes::{AGY, LANGUAGE_SERVER};
use crate::kimi::kap::KAP;

const fn live(means: Means, can: &'static [Can], needs: &'static [Needs]) -> Channel {
    Channel {
        means,
        can,
        needs,
        built: Built::Live,
        own: false,
    }
}
const fn defined(means: Means, can: &'static [Can], needs: &'static [Needs]) -> Channel {
    Channel {
        means,
        can,
        needs,
        built: Built::Defined,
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

/// Every provider, in `agents::ALL`'s order.
pub static ALL: &[&Provider] = &[
    &CLAUDE,
    &CODEX,
    &DEEPSEEK,
    &ANTIGRAVITY,
    &CURSOR,
    &GROK_CLI,
    &GROK_BOT,
    &COPILOT,
    &OPENCLAW,
    &HERMES,
    &ZCODE,
    &CODEBUDDY,
    &CODEBUDDY_CN,
    &WORKBUDDY,
    &QWEN,
    &OPENCODE,
    &KIMI,
    &PI,
    &QODER,
    &QODER_CN,
    &QODER_WORK,
    &TRAE,
    &TRAE_CN,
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
/// A stop hook that hands a waiting message over when a turn ends.
static HOOKS_STOP: Channel = live(Means::Hooks, &[TurnEnd], &[Needs::Os(POSIX)]);
/// That stop hook and a permission hook.
static HOOKS_STOP_ASK: Channel = live(Means::Hooks, &[TurnEnd, Answer], &[Needs::Os(POSIX)]);
/// Agent HUD's observer, which only records each turn.
static OBSERVER_RECORDS: Channel = live(Means::Observer, &[Read], &[]);
/// Agent HUD's observer and its mailbox: a message goes to the open session
/// at once, idle or not.
static OBSERVER_MAILBOX: Channel = live(Means::Observer, &[TurnEnd, Idle, Read], &[]);
/// A run of the command line that starts a session.
static RUN_STARTS: Channel = live(Means::Run, &[Start], &[]);

// ---- Claude ------------------------------------------------------------

mod claude {
    use super::*;
    /// Agent HUD's plugin, loaded in a session of either client: it submits
    /// the message once the session is idle.
    pub static PLUGIN: Channel = live(Means::Plugin, &[TurnEnd, Idle], &[]);
    /// Its permission hook, on every system.
    pub static HOOKS: Channel = live(Means::Hooks, &[Answer], &[]);
    /// A background job of the command line: a new session, in the model
    /// named for it.
    pub static RUN: Channel = live(Means::Run, &[Start, StartModel], &[]);
}
static CLAUDE: Provider = Provider {
    id: "claude",
    name: "Claude Code",
    clients: &[
        client(Desktop, "claude-desktop", "Claude Desktop", &[&claude::PLUGIN, &claude::HOOKS, &FILES]),
        client(Cli, "claude", "Claude Code CLI", &[&claude::PLUGIN, &claude::RUN, &claude::HOOKS, &FILES]),
    ],
    sessions: Sessions::Shared,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["claude"],
        sources: &[
            Source::client(Cli, ClientAsks, Official, "claude -p, and the usage Claude Code last recorded where that fails"),
            Source::client(Desktop, WeAsk, Full, "the Claude desktop app's sign-in"),
        ],
    }),
};

// ---- Codex -------------------------------------------------------------

mod codex {
    use super::*;
    /// The desktop app's own channel, for a thread it has open: its owner
    /// socket (a pipe on Windows) takes a message and a steer, and its IPC
    /// the answers to its requests.
    pub static DESKTOP_APP: Channel = live(Means::DesktopApp, &[TurnEnd, Idle, Start, Steer, Answer], &[]);
    /// A Codex in a terminal that has the thread loaded: the only one that
    /// takes a model with a message.
    pub static TERMINAL: Channel =
        live(Means::Terminal, &[TurnEnd, Idle, Steer, Model], &[Needs::Os(POSIX)]);
    /// The shared CLI daemon: its queue, and a new thread in the model
    /// named for it.
    pub static DAEMON: Channel =
        live(Means::Daemon, &[TurnEnd, Idle, Start, StartModel], &[Needs::Os(POSIX)]);
    /// Codex's queue through a short-lived `codex app-server`, when nothing
    /// else answers.
    pub static QUEUE: Channel = live(Means::Queue, &[TurnEnd, Idle, Start], &[]);
    /// A `codex app-server` Agent HUD starts and keeps, for the sessions it
    /// opened itself. Proposed after the desktop app closed its channel on
    /// Windows (5df19d0f); not confirmed, and nothing runs it.
    pub static OWN_SERVER: Channel =
        defined(Means::OwnServer, &[Start, Idle, Answer, Steer, Model, StartModel], &[]).own_sessions();
    /// Its permission hook, on every system.
    pub static HOOKS: Channel = live(Means::Hooks, &[Answer], &[]);
}
static CODEX: Provider = Provider {
    id: "codex",
    name: "Codex",
    clients: &[
        client(Desktop, "codex-desktop", "Codex Desktop", &[&codex::DESKTOP_APP, &codex::HOOKS, &FILES]),
        client(
            Cli,
            "codex",
            "Codex CLI",
            &[&codex::TERMINAL, &codex::DAEMON, &codex::QUEUE, &codex::OWN_SERVER, &codex::HOOKS, &FILES],
        ),
    ],
    sessions: Sessions::Shared,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["codex"],
        sources: &[
            Source::client(Cli, ClientAsks, Official, "codex app-server"),
            Source::clients(Record, Official, "the rate limits its sessions recorded, the app's and the command line's"),
            Source::credentials("Pi's ChatGPT sign-in"),
        ],
    }),
};

// ---- DeepSeek Harness ----------------------------------------------------

mod deepseek {
    use super::*;
    /// Agent HUD's plugin in the Harness host, which the app and `dsh`
    /// both run: the session's own queue, a steer, a new session, its model
    /// and its requests.
    pub static PLUGIN: Channel = live(Means::Plugin, &[TurnEnd, Idle, Start, Answer, Steer, Model, StartModel], &[]);
}
static DEEPSEEK: Provider = Provider {
    id: "deepseek",
    name: "DeepSeek",
    clients: &[
        client(Desktop, "deepseek", "DeepSeek Harness", &[&deepseek::PLUGIN, &FILES]),
        client(Cli, "deepseek", "dsh", &[&deepseek::PLUGIN, &FILES]),
    ],
    sessions: Sessions::Shared,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["deepseek"],
        sources: &[
            Source::person("a DeepSeek key saved in Agent HUD"),
            Source::client(Cli, WeAsk, Full, "the key Harness's settings name, then its platform sign-in"),
            Source::credentials("DeepSeek keys in Claude Code's, Codex's and Pi's configuration"),
        ],
    }),
};

// ---- Antigravity ---------------------------------------------------------

mod antigravity {
    use super::*;
    /// The language server its apps run, once the person turned its route on.
    pub static LANGUAGE_SERVER_CHANNEL: Channel = live(
        Means::LanguageServer,
        &[TurnEnd, Idle, Start, Answer, Model, StartModel],
        &[Needs::Allowed(&LANGUAGE_SERVER)],
    );
    /// `agy acp`, its command line's first channel once the person turned
    /// that route on: sessions Agent HUD starts with it, messages to them
    /// and their permission requests (`antigravity::acp`). A server older
    /// than the oldest measured is refused.
    pub static ACP: Channel = live(
        Means::Acp,
        &[TurnEnd, Idle, Start, Answer, StartModel],
        &[Needs::Allowed(&AGY), Needs::Version(crate::antigravity::acp::OLDEST)],
    )
    .own_sessions();
    /// A run of `agy` on the same route, where the server cannot be used: a
    /// new session of one turn.
    pub static RUN: Channel = live(Means::Run, &[Start, StartModel], &[Needs::Allowed(&AGY)]);
}
static ANTIGRAVITY: Provider = Provider {
    id: "antigravity",
    name: "Antigravity",
    clients: &[
        client(Desktop, "antigravity", "Antigravity Desktop", &[&antigravity::LANGUAGE_SERVER_CHANNEL, &HOOKS_REPORT, &FILES]),
        client(Ide, "antigravity-ide", "Antigravity IDE", &[&antigravity::LANGUAGE_SERVER_CHANNEL, &HOOKS_REPORT, &FILES]),
        client(Cli, "antigravity-cli", "Antigravity CLI", &[&antigravity::ACP, &antigravity::LANGUAGE_SERVER_CHANNEL, &antigravity::RUN, &HOOKS_REPORT, &FILES]),
    ],
    // Each keeps its conversations in its own folder. Today's delivery hands
    // any of them to the language server all the same, so the command line
    // lists it too; whether it serves `agy`'s conversations is not verified.
    sessions: Sessions::Apart,
    // `agy acp` first: Google's terms allow it. The language server, where
    // the person turned it on, is for what the server cannot reach: the
    // sessions the apps already have.
    smart: Side::Cli,
    quota: Some(&Quota {
        readers: &["antigravity"],
        sources: &[
            Source::client(Cli, Record, Full, "what its status line reports"),
            Source::clients(ClientAsks, Full, "the language servers its apps and command line run, on that route"),
            Source::client(Cli, ClientAsks, Full, "agy /usage, on that route, when the person refreshes"),
        ],
    }),
};

// ---- Kimi Code -----------------------------------------------------------

mod kimi {
    use super::*;
    /// Its KAP server, which the desktop app or `kimi web` runs and which
    /// serves every session of either: into an idle one, and a new one.
    pub static KAP_SERVER: Channel = live(Means::Kap, &[Idle, Start], &[Needs::Allowed(&KAP)]);
    /// Its ACP server. Built, and passed over wherever KAP is wired in,
    /// which is everywhere the app runs (`Provider::over_kap`).
    pub static ACP: Channel = defined(Means::Acp, &[Idle, Start, StartModel], &[Needs::Os(POSIX)]);
}
static KIMI: Provider = Provider {
    id: "kimi",
    name: "Kimi",
    clients: &[
        client(Desktop, "kimi-desktop", "Kimi Code Desktop", &[&kimi::KAP_SERVER, &HOOKS_STOP, &FILES]),
        client(Cli, "kimi", "Kimi Code CLI", &[&kimi::KAP_SERVER, &kimi::ACP, &HOOKS_STOP, &FILES]),
    ],
    sessions: Sessions::Shared,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["kimi"],
        sources: &[
            Source::client(Cli, WeAsk, Full, "Kimi Code's saved credentials"),
            Source::credentials("Kimi keys in the environment and in Claude Code's, OpenCode's and Pi's configuration"),
            Source::person("a Kimi key saved in Agent HUD"),
        ],
    }),
};

// ---- Qoder, in three editions ---------------------------------------------

mod qoder {
    use super::*;
    /// The command line's hooks: beside the stop hook, one that waits in the
    /// session and hands a message over while it is idle.
    pub static CLI_HOOKS: Channel = live(Means::Hooks, &[TurnEnd, Idle, Answer], &[Needs::Os(POSIX)]);
    pub static SOURCES: [Source; 2] = [
        Source::client(Ide, WeAsk, Full, "the IDE's sign-in, else the usage it last kept"),
        Source::person("a sign-in on Qoder's site, in Agent HUD's window"),
    ];
}
static QODER: Provider = Provider {
    id: "qoder",
    name: "Qoder",
    clients: &[
        client(Ide, "qoder", "Qoder", &[&HOOKS_STOP_ASK, &FILES]),
        client(Cli, "qoder", "Qoder CLI", &[&qoder::CLI_HOOKS, &FILES]),
    ],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota { readers: &["qoder"], sources: &qoder::SOURCES }),
};
static QODER_CN: Provider = Provider {
    id: "qoder-cn",
    name: "Qoder CN",
    clients: &[
        client(Ide, "qoder-cn", "Qoder CN", &[&HOOKS_STOP_ASK, &FILES]),
        client(Cli, "qoder-cn", "Qoder CN CLI", &[&qoder::CLI_HOOKS, &FILES]),
    ],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota { readers: &["qoder-cn"], sources: &qoder::SOURCES }),
};
static QODER_WORK: Provider = Provider {
    id: "qoder-work",
    name: "QoderWork",
    clients: &[client(Desktop, "qoder-work", "QoderWork", &[&HOOKS_STOP_ASK, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["qoder-work"],
        sources: &[Source::client(Desktop, WeAsk, Full, "the app's sign-in, else the usage it last kept")],
    }),
};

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

// ---- Those reached through their hooks alone ------------------------------

static CURSOR: Provider = Provider {
    id: "cursor",
    name: "Cursor",
    clients: &[client(Ide, "cursor", "Cursor", &[&HOOKS_STOP, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["cursor"],
        sources: &[Source::client(Ide, WeAsk, Full, "the IDE's sign-in")],
    }),
};
static ZCODE: Provider = Provider {
    id: "zcode",
    name: "ZCode",
    clients: &[client(Desktop, "zcode", "ZCode", &[&HOOKS_STOP_ASK, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["zcode"],
        sources: &[Source::client(Desktop, WeAsk, Full, "ZCode's saved credentials")],
    }),
};
static CODEBUDDY: Provider = Provider {
    id: "codebuddy",
    name: "CodeBuddy",
    clients: &[client(Ide, "codebuddy", "CodeBuddy", &[&HOOKS_STOP_ASK, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["codebuddy"],
        sources: &[Source::client(Ide, WeAsk, Full, "the IDE's sign-in")],
    }),
};
static CODEBUDDY_CN: Provider = Provider {
    id: "codebuddy-cn",
    name: "CodeBuddy CN",
    // Known by its installation and its account alone.
    clients: &[client(Ide, "codebuddy-cn", "CodeBuddy CN", &[])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["codebuddy-cn"],
        sources: &[Source::client(Ide, WeAsk, Full, "the IDE's sign-in")],
    }),
};
static WORKBUDDY: Provider = Provider {
    id: "workbuddy",
    name: "WorkBuddy",
    clients: &[client(Desktop, "workbuddy", "WorkBuddy", &[&HOOKS_STOP_ASK, &FILES])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota {
        readers: &["workbuddy"],
        sources: &[
            Source::client(Desktop, WeAsk, Full, "the app's sign-in"),
            Source::person("a sign-in on its site, in Agent HUD's window"),
        ],
    }),
};
mod trae {
    use super::*;
    pub static SOURCES: [Source; 2] = [
        Source::client(Ide, WeAsk, Full, "the IDE's sign-in"),
        Source::person("a sign-in on TRAE's site, in Agent HUD's window"),
    ];
}
/// TRAE's conversations are sealed: its hooks are all Agent HUD has.
static TRAE: Provider = Provider {
    id: "trae",
    name: "TRAE",
    clients: &[client(Ide, "trae", "TRAE", &[&HOOKS_STOP])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota { readers: &["trae"], sources: &trae::SOURCES }),
};
static TRAE_CN: Provider = Provider {
    id: "trae-cn",
    name: "TRAE CN",
    clients: &[client(Ide, "trae-cn", "TRAE CN", &[&HOOKS_STOP])],
    sessions: Sessions::Apart,
    smart: Side::Desktop,
    quota: Some(&Quota { readers: &["trae-cn"], sources: &trae::SOURCES }),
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
