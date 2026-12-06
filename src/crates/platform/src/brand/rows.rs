//! Settings → Agents, one row for each brand: its engines with the install
//! record's line for each, what Agent HUD does with it now and through
//! which way, its switches, and what it puts into it. For Settings on this
//! computer alone: a path names the person's folders.
use super::Here;
use crate::installs::Install;
use agent_hud_agents::brand::install::line;
use agent_hud_agents::brand::pick::{Pick, Receipt, State};
use agent_hud_agents::brand::{self as model, Ask, Brand, Can, Choice, Engine, Fitting, Kind, Way};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: &'static str,
    pub name: &'static str,
    /// An engine of it is on this computer.
    pub here: bool,
    pub engines: Vec<EngineRow>,
    /// The choices of engine it offers: none where fewer than two of its
    /// engines do anything; else smart, then each kind in its order.
    pub engine_choices: Vec<Choice>,
    /// The engine the person chose: smart unless one alone is.
    pub engine_choice: Choice,
    /// What Agent HUD does with it, each with the way it goes now.
    pub abilities: Vec<Ability>,
    pub switches: Vec<SwitchRow>,
    /// Its switch for messages from other agents, where it has one.
    pub agents: Option<SwitchRow>,
    /// Whether other agents may message it now.
    pub takes_agents: bool,
    /// Whether a session Agent HUD starts for it now asks before it acts,
    /// by the way a new session takes (`model::Asks`); none where Agent
    /// HUD starts none here.
    pub starts_ask: Option<model::Asks>,
    /// What Agent HUD puts into it on this system.
    pub fittings: Vec<Fitting>,
    /// The account readers whose readings are its quota.
    pub quota: &'static [&'static str],
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineRow {
    pub id: &'static str,
    pub kind: Kind,
    pub name: &'static str,
    pub here: bool,
    /// The install record's line; none where the record has none for it.
    pub install: Option<Install>,
    /// The command a command line is run by, as the person types it.
    pub command: Option<&'static str>,
}

/// One thing Agent HUD does with a brand: for a new session where `can` is
/// a start, else for a session of each engine that is here.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ability {
    pub can: Can,
    /// The engine whose session it is; none for a new session.
    pub engine: Option<&'static str>,
    /// For a session Agent HUD started itself, where that goes another way
    /// than one started elsewhere (a way for its own sessions alone).
    pub ours: bool,
    pub receipt: Receipt,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchRow {
    pub id: &'static str,
    pub name: String,
    pub line: String,
    pub source: Option<&'static str>,
    pub on: bool,
}

/// Whether the installed version of an engine offers a way of it: false
/// for one it no longer has (Codex's desktop channel in ChatGPT.app 158).
pub type Offers<'a> = &'a dyn Fn(&'static Engine, &'static Way) -> bool;

/// As `offers` in a window on this computer: Codex's desktop channel goes
/// only where the installed app still opens it (`desktop_answers`).
pub fn offered_now(engine: &'static Engine, way: &'static Way) -> bool {
    engine.id != agent_hud_agents::split::CODEX_DESKTOP
        || way.means != model::Means::DesktopApp
        || crate::clients::codex::data_directory()
            .is_ok_and(|data| crate::clients::codex::desktop_answers(&data))
}

/// The way `ask` goes, where a way that stands ready but that the installed
/// version of its engine does not offer is passed over as such.
fn pick(here: &Here<'_>, brand: &'static Brand, ask: Ask<'_>, offers: Offers<'_>) -> Pick {
    model::pick_chosen(brand, ask, (here.chosen)(brand), &|engine, way| match here
        .standing(engine, way)
    {
        State::Ready if !offers(engine, way) => State::Unoffered,
        state => state,
    })
}

/// Every brand's row.
pub fn rows(here: &Here<'_>, offers: Offers<'_>) -> Vec<Row> {
    model::ALL
        .iter()
        .map(|brand| row(brand, here, offers))
        .collect()
}

fn row(brand: &'static Brand, here: &Here<'_>, offers: Offers<'_>) -> Row {
    let engines: Vec<EngineRow> = brand
        .engines
        .iter()
        .map(|engine| EngineRow {
            id: engine.id,
            kind: engine.kind,
            name: engine.name,
            here: here.has(engine),
            install: line(here.record, engine).cloned(),
            command: engine.found.commands.first().copied(),
        })
        .collect();
    let mut abilities = Vec::new();
    for can in Can::ALL {
        if !brand.can_on(can, here.os) {
            continue;
        }
        if matches!(can, Can::Start | Can::StartModel) {
            let ask = Ask {
                what: if can == Can::Start {
                    &[Can::Start]
                } else {
                    &[Can::Start, Can::StartModel]
                },
                engine: None,
                ours: true,
            };
            let receipt = pick(here, brand, ask, offers).receipt();
            abilities.push(Ability {
                can,
                engine: None,
                ours: true,
                receipt,
            });
            continue;
        }
        for engine in brand.engines.iter().filter(|engine| here.has(engine)) {
            // A session started elsewhere, and, where the engine has a way
            // for the sessions Agent HUD started alone, one of those.
            let own = engine.ways(can).any(|way| way.own);
            for ours in [false, true] {
                if ours && !own {
                    continue;
                }
                let ask = Ask {
                    what: &[can],
                    engine: Some(engine.id),
                    ours,
                };
                let receipt = pick(here, brand, ask, offers).receipt();
                abilities.push(Ability {
                    can,
                    engine: Some(engine.id),
                    ours,
                    receipt,
                });
            }
        }
    }
    Row {
        id: brand.id,
        name: brand.name,
        here: engines.iter().any(|engine| engine.here),
        engines,
        engine_choices: model::choice::offered(brand, here.os),
        engine_choice: (here.chosen)(brand),
        abilities,
        switches: brand
            .switches()
            .into_iter()
            .filter(|switch| brand.agents.is_none_or(|own| own.id != switch.id))
            .map(|switch| switch_row(switch, (here.on)(switch)))
            .collect(),
        agents: brand
            .agents
            .map(|switch| switch_row(switch, super::agents_allowed(brand.id))),
        takes_agents: super::agents_allowed(brand.id),
        starts_ask: {
            let ask = Ask {
                what: &[Can::Start],
                engine: None,
                ours: true,
            };
            let took = pick(here, brand, ask, offers).took;
            took.map(|(_, way)| way.asks)
        },
        fittings: super::fittings(brand, here.os),
        quota: brand.quota,
    }
}

fn switch_row(switch: &agent_hud_agents::brand::Switch, on: bool) -> SwitchRow {
    SwitchRow {
        id: switch.id,
        name: (switch.name)(),
        line: (switch.line)(),
        source: switch.source,
        on,
    }
}
