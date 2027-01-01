//! One Grok settings page. The CLI and Build have separate session stores.
use crate::brand::{
    read, Brand, Can::*, Engine, Fit, Fitting, Kind, Means, OptionKind, Sessions, Way, POSIX,
};

static HOST: Way = Way::new(Means::AgentHost, &[Start, StartModel, Idle, TurnEnd, Model])
    .on(&[crate::Os::MacOs])
    .options(&[
        OptionKind::Enqueue,
        OptionKind::StartEffort,
        OptionKind::Effort,
    ]);

static HOOKS: Way = Way::new(Means::Hooks, &[Status, TurnEnd])
    .on(POSIX)
    .options(&[OptionKind::Enqueue]);

static ACP: Way = Way::new(
    Means::Acp,
    &[TurnEnd, Idle, Start, StartModel, Model, Answer, Steer, Stop],
)
.own_sessions()
.options(&[
    OptionKind::Enqueue,
    OptionKind::StartEffort,
    OptionKind::Effort,
    OptionKind::Permission,
])
.asks(crate::brand::Asks::Told);

pub static BRAND: Brand = Brand {
    id: "grok-cli",
    name: "Grok",
    engines: &[
        Engine {
            ways: &[&HOST, &crate::brand::hooked::STOP, &read::FILES],
            ..crate::cursor::brand::ide(super::build::CLIENT, "Grok Build", &super::build::FOUND)
        },
        Engine {
            kind: Kind::Cli,
            id: "grok-cli",
            name: "Grok CLI",
            found: &super::CLI_DISCOVERY,
            ways: &[&ACP, &HOOKS, &read::FILES],
            fittings: &[
                Fit {
                    what: Fitting::Hooks,
                    os: POSIX,
                },
                Fit::everywhere(Fitting::Tools),
            ],
        },
    ],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["grok-cli"],
};

pub static BOT: Brand = Brand {
    id: "grok-bot",
    name: "Grok Bot",
    engines: &[Engine {
        kind: Kind::Desktop,
        id: "grok-bot",
        name: "Grok Bot",
        found: &super::BOT_DISCOVERY,
        ways: &[&read::FILES],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["grok-bot"],
};
