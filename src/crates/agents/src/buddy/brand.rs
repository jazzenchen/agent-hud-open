//! WorkBuddy, CodeBuddy and CodeBuddy CN as brands.
//!
//! WorkBuddy's acceptable use policy asks for written permission before
//! anything is built to work with its service, and CodeBuddy's agreement
//! forbids use through third-party software it has not authorized.
//! CodeBuddy CN is known by its installation and its account alone: Agent
//! HUD has no way into it, and so no switch for it.
use crate::brand::hooked::{agents_switch, FILES, FITTINGS, FITTINGS_WITH_TOOLS, STOP_ASK};
use crate::brand::{Brand, Engine, Kind, Sessions, Switch};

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
        ways: &[&STOP_ASK, &FILES],
        fittings: FITTINGS_WITH_TOOLS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&WORKBUDDY_AGENTS),
    quota: &["workbuddy"],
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
