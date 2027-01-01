//! Settings → Agents, one row for each brand: its engines with the install
//! record's line for each, what Agent HUD does with it now and through
//! which way, its switches, and what it puts into it. For Settings on this
//! computer alone: a path names the person's folders.
use super::Here;
use crate::installs::Install;
use agent_hud_agents::brand::install::line;
use agent_hud_agents::brand::pick::{Pick, Receipt, State};
use agent_hud_agents::brand::{
    self as model, Ask, Brand, Can, Choice, Engine, Fitting, Kind, Means, Way,
};
use agent_hud_agents::Os;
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
    /// What Agent HUD puts into it on this system.
    pub fittings: Vec<Fitting>,
    /// The account readers whose readings are its quota.
    pub quota: Vec<&'static str>,
    /// Whether this brand has any engine or quota integration supported on this OS.
    pub supported_on_os: bool,
    /// Set when this brand is supported on only one other OS (e.g. `"macOS"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub only_os: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineRow {
    pub id: &'static str,
    /// The client profile that owns this engine's hooks and tools.
    pub source: &'static str,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_label: Option<String>,
}

/// Whether the installed version of an engine offers a way of it: false
/// for one it no longer has, which the row then passes over as such.
pub type Offers<'a> = &'a dyn Fn(&'static Engine, &'static Way) -> bool;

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
    use agent_hud_agents::grok::build;
    let mut rows: Vec<_> = model::ALL
        .iter()
        .map(|brand| row(brand, here, offers))
        .collect();
    // The renamed app still installs the cursor command, uses Cursor's
    // profile and reports its bundle id. Keep the original profile's quota
    // controls on Grok, and keep Cursor visible on older installations.
    if let Some(grok) = rows
        .iter_mut()
        .find(|row| row.engines.iter().any(|e| e.id == build::CLIENT && e.here))
    {
        let old = &agent_hud_agents::cursor::brand::BRAND;
        grok.quota.extend_from_slice(old.quota);
        rows.retain(|row| row.id != old.id);
    }
    rows
}

fn row(brand: &'static Brand, here: &Here<'_>, offers: Offers<'_>) -> Row {
    let (supported_on_os, only_os) = os_support(brand, here.os);
    let engines: Vec<EngineRow> = brand
        .engines
        .iter()
        .map(|engine| EngineRow {
            id: engine.id,
            source: agent_hud_agents::split::source_of(engine.id),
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
        engine_choices: model::choice::offered(brand, here.os),
        engine_choice: (here.chosen)(brand),
        abilities,
        switches: brand
            .switches()
            .into_iter()
            .filter(|switch| {
                switch.id != agent_hud_agents::codex::brand::SHARING.id
                    || matches!(here.os, Os::MacOs | Os::Windows)
            })
            .filter(|switch| brand.agents.is_none_or(|own| own.id != switch.id))
            .map(|switch| switch_row(switch, (here.on)(switch), here.os))
            .chain(
                engines
                    .iter()
                    .filter(|e| e.here && e.source != brand.id)
                    .filter_map(|engine| shared_messages(engine, here.os)),
            )
            .collect(),
        engines,
        agents: brand
            .agents
            .map(|switch| switch_row(switch, super::agents_allowed(brand.id), here.os)),
        takes_agents: super::agents_allowed(brand.id),
        fittings: super::fittings(brand, here.os),
        quota: brand.quota.to_vec(),
        supported_on_os,
        only_os,
    }
}

fn engine_supported_on(engine: &Engine, os: Os) -> bool {
    if engine.ways.is_empty() {
        return agent_hud_agents::by_id(engine.id)
            .is_none_or(|agent| agent.sources.on(os).value().is_some());
    }
    if !engine.ways.iter().any(|way| way.runs_on(os)) {
        return false;
    }
    if engine.ways.iter().all(|way| way.means == Means::Files) {
        if let Some(agent) = agent_hud_agents::by_id(engine.id) {
            return agent.sources.on(os).value().is_some();
        }
    }
    true
}

fn brand_supported_on(brand: &'static Brand, os: Os) -> bool {
    if brand
        .engines
        .iter()
        .any(|engine| engine_supported_on(engine, os))
    {
        return true;
    }
    if brand.quota.is_empty() {
        return false;
    }
    brand.quota.iter().any(|id| {
        if let Some(page) = agent_hud_agents::account_provider(id).and_then(|p| p.usage_page) {
            return page.os == os;
        }
        agent_hud_agents::by_id(id)
            .and_then(|agent| agent.channel)
            .is_none_or(|channel| channel.support.on(os).value().is_some())
    })
}

fn os_label(os: Os) -> &'static str {
    match os {
        Os::MacOs => "macOS",
        Os::Windows => "Windows",
        Os::Linux => "Linux",
    }
}

fn os_support(brand: &'static Brand, current: Os) -> (bool, Option<&'static str>) {
    if brand_supported_on(brand, current) {
        return (true, None);
    }
    let supported: Vec<Os> = [Os::MacOs, Os::Windows, Os::Linux]
        .into_iter()
        .filter(|&os| brand_supported_on(brand, os))
        .collect();
    let only = match supported.as_slice() {
        [single] => Some(os_label(*single)),
        _ => None,
    };
    (false, only)
}

/// The renamed app keeps the original profile's saved opt-out.
fn shared_messages(engine: &EngineRow, os: Os) -> Option<SwitchRow> {
    use agent_hud_core::l10n::tr;
    let source = model::by_id(engine.source)?;
    let mut row = switch_row(source.agents?, super::agents_allowed(source.id), os);
    row.name = tr!("Let other agents message {{name}}", name = engine.name);
    row.line = tr!("This setting applies to Grok Build. Grok CLI is unaffected.");
    Some(row)
}

fn switch_row(switch: &agent_hud_agents::brand::Switch, on: bool, os: Os) -> SwitchRow {
    use agent_hud_core::l10n::tr;
    let launch = os == Os::Windows && switch.id == agent_hud_agents::codex::brand::SHARING.id;
    SwitchRow {
        id: switch.id,
        name: (switch.name)(),
        line: if launch {
            tr!("Quit Codex Desktop from the system tray, then open it here each time you want to share. You can steer or stop turns on the shared server. Some desktop tools may be unavailable.")
        } else {
            (switch.line)()
        },
        launch_label: launch.then(|| tr!("Open Codex in shared mode")),
        source: switch.source,
        on,
    }
}
