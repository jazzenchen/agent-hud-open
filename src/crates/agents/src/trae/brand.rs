//! TRAE and TRAE CN as brands: each IDE, through its hooks. Their
//! conversations are sealed, so the hooks are all Agent HUD has.
//!
//! TRAE's terms forbid extracting its output automatically and do not
//! forbid sending it prompts. TRAE CN's user agreement (5.2, 2026-11-25)
//! forbids automated programs that reach its service.
use crate::brand::hooked::agents_switch;
use crate::brand::{Brand, Can, Engine, Fit, Fitting, Kind, Means, Sessions, Switch, Way};

/// Turn-end delivery and what a session is doing. TRAE's hooks are the only
/// source of its sessions; their Windows launch runs on TRAE CN and is still
/// unverified for the international build, so the way is offered everywhere.
static STOP: Way = Way::new(Means::Hooks, &[Can::TurnEnd, Can::Status]);
/// Agent HUD's hooks and its HUD tools in TRAE, on every system.
const FITTINGS_WITH_TOOLS: &[Fit] = &[
    Fit::everywhere(Fitting::Hooks),
    Fit::everywhere(Fitting::Tools),
];

pub static AGENTS: Switch = agents_switch!("trae.agents", "TRAE", unclear, None);
pub static AGENTS_CN: Switch = agents_switch!(
    "trae-cn.agents",
    "TRAE CN",
    limited,
    Some("https://docs.trae.cn/ide_terms-of-service")
);

pub static BRAND: Brand = Brand {
    id: "trae",
    name: "TRAE",
    engines: &[Engine {
        kind: Kind::Ide,
        id: "trae",
        name: "TRAE",
        found: &super::TRAE_DISCOVERY,
        ways: &[&STOP],
        fittings: FITTINGS_WITH_TOOLS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS),
    quota: &["trae"],
};
pub static BRAND_CN: Brand = Brand {
    id: "trae-cn",
    name: "TRAE CN",
    engines: &[Engine {
        kind: Kind::Ide,
        id: "trae-cn",
        name: "TRAE CN",
        found: &super::TRAE_CN_DISCOVERY,
        ways: &[&STOP],
        fittings: FITTINGS_WITH_TOOLS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS_CN),
    quota: &["trae-cn"],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Os;

    #[test]
    fn trae_and_trae_cn_offer_their_hooks_on_every_system() {
        for brand in [&BRAND, &BRAND_CN] {
            for os in [Os::MacOs, Os::Windows, Os::Linux] {
                assert!(brand.can_on(Can::TurnEnd, os), "{} on {os:?}", brand.id);
                assert!(brand.can_on(Can::Status, os), "{} on {os:?}", brand.id);
                assert!(!brand.can_on(Can::Answer, os), "{} on {os:?}", brand.id);
                let engine = &brand.engines[0];
                for what in [Fitting::Hooks, Fitting::Tools] {
                    assert!(
                        engine
                            .fittings
                            .iter()
                            .any(|fit| fit.what == what && fit.on(os)),
                        "{} on {os:?}: {what:?}",
                        brand.id
                    );
                }
            }
        }
    }
}
