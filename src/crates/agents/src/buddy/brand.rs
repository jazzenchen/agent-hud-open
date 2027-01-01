//! WorkBuddy, CodeBuddy and CodeBuddy CN as brands.
//!
//! WorkBuddy's acceptable use policy asks for written permission before
//! anything is built to work with its service, and CodeBuddy's agreement
//! forbids use through third-party software it has not authorized.
//! CodeBuddy CN is known by its installation and its account alone: Agent
//! HUD has no way into it, and so no switch for it.
use crate::brand::hooked::{agents_switch, FILES, FITTINGS, STOP_ASK};
use crate::brand::{Brand, Can::*, Engine, Fit, Fitting, Kind, Means, Sessions, Switch, Way};

/// WorkBuddy's hooks, which it runs through Git Bash on Windows as well, so
/// they are there on every system (Open #241).
static WORKBUDDY_HOOKS: Way = Way::new(Means::Hooks, &[TurnEnd, Answer, Status])
    .options(&[crate::brand::OptionKind::Enqueue]);
/// Agent HUD's hooks and its HUD tools in WorkBuddy, on every system.
const WORKBUDDY_FITTINGS: &[Fit] = &[
    Fit::everywhere(Fitting::Hooks),
    Fit::everywhere(Fitting::Tools),
];

pub static WORKBUDDY_AGENTS: Switch = agents_switch!(
    "workbuddy.agents",
    "WorkBuddy",
    limited,
    Some("https://www.workbuddy.ai/document/acceptable-use-policy")
);
pub static CODEBUDDY_AGENTS: Switch =
    agents_switch!("codebuddy.agents", "CodeBuddy", limited, None);

pub static WORKBUDDY: Brand = Brand {
    id: "workbuddy",
    name: "WorkBuddy",
    engines: &[Engine {
        kind: Kind::Desktop,
        id: "workbuddy",
        name: "WorkBuddy",
        found: &super::WORKBUDDY_DISCOVERY,
        ways: &[&WORKBUDDY_HOOKS, &FILES],
        fittings: WORKBUDDY_FITTINGS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&WORKBUDDY_AGENTS),
    quota: &["workbuddy"],
};
/// WorkBuddy International: the international site's quota through Agent
/// HUD's own web sign-in; it has no engine, no local files and no switch.
pub static WORKBUDDY_INTL: Brand = Brand {
    id: "workbuddy-intl",
    name: "WorkBuddy International",
    engines: &[],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["workbuddy-intl"],
};
pub static CODEBUDDY: Brand = Brand {
    id: "codebuddy",
    name: "CodeBuddy",
    engines: &[Engine {
        kind: Kind::Ide,
        id: "codebuddy",
        name: "CodeBuddy",
        found: &super::CODEBUDDY_DISCOVERY,
        ways: &[&STOP_ASK, &FILES],
        fittings: FITTINGS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&CODEBUDDY_AGENTS),
    quota: &["codebuddy"],
};
pub static CODEBUDDY_CN: Brand = Brand {
    id: "codebuddy-cn",
    name: "CodeBuddy CN",
    engines: &[Engine {
        kind: Kind::Ide,
        id: "codebuddy-cn",
        name: "CodeBuddy CN",
        found: &super::CODEBUDDY_CN_DISCOVERY,
        ways: &[],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["codebuddy-cn"],
};
