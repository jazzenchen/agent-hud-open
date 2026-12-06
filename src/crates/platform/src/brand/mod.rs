//! The brands (`agents::brand`) read with what is on this computer: which
//! engines are installed, which switches the person turned on, and so which
//! way each thing Agent HUD does goes now.
//!
//! Sending a message, starting a session and answering a request each ask
//! here for their way (`for_message`, `for_start`, `for_answer`) and go
//! through the one they are given. Settings shows the same answers
//! (`rows`), and the check at launch reads each engine's fittings from the
//! same brands (`fittings`).
use crate::installs::{self, Install};
use agent_hud_agents::brand::install::{line, older};
use agent_hud_agents::brand::{
    pick_chosen, Ask, Brand, Can, Choice, Engine, Pick, State, Switch, Way,
};
use agent_hud_agents::Os;
use serde_json::Value;
use std::sync::{PoisonError, RwLock};

pub mod rows;

/// The brands themselves, for the crates above this one.
pub use agent_hud_agents::brand as model;

/// The system this build runs on.
pub const OS: Os = crate::os::OS;

/// The saved switches and the earlier switch for messages between agents,
/// as `agents::allowed` reads them.
static SAVED: RwLock<Value> = RwLock::new(Value::Null);

/// Tells the install record the oldest version each command line must be,
/// by the ways that need one (`Way::oldest`): the number is written once,
/// where the way is, and handed over here.
pub fn declare_versions() {
    for brand in model::ALL {
        for engine in brand
            .engines
            .iter()
            .filter(|engine| engine.kind == model::Kind::Cli)
        {
            let command = agent_hud_agents::split::commands(engine.id).first();
            let oldest = engine.ways.iter().find_map(|way| way.oldest);
            if let (Some(command), Some(oldest)) = (command, oldest) {
                crate::installs::need_version(command, oldest);
            }
        }
    }
}

/// Whether sessions Agent HUD starts ask before they act
/// (`model::STARTS_ASK`), once the saved setting was read: nothing is told
/// to a client before that.
static STARTS_ASK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Takes the saved setting for sessions Agent HUD starts: on unless the
/// person turned it off.
pub fn follow_starts_ask(saved: &Value) {
    STARTS_ASK.store(
        saved != &Value::Bool(false),
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// Whether a session Agent HUD starts is told to ask before it acts.
pub fn starts_ask() -> bool {
    STARTS_ASK.load(std::sync::atomic::Ordering::Relaxed)
}

/// Takes the saved switches (`brand::SWITCHES`: a switch's id to on or
/// off) and the earlier switch for messages between agents
/// (`agents::EARLIER`).
pub fn follow_switches(saved: &Value, earlier: &Value) {
    let mut kept = serde_json::Map::new();
    kept.insert(model::SWITCHES.into(), saved.clone());
    kept.insert(model::agents::EARLIER.into(), earlier.clone());
    let mut all = SAVED.write().unwrap_or_else(PoisonError::into_inner);
    if let Some(engines) = all.get(model::ENGINES) {
        kept.insert(model::ENGINES.into(), engines.clone());
    }
    *all = Value::Object(kept);
}

/// Takes the saved choices of engine (`brand::ENGINES`: a brand's id to
/// the kind of engine chosen alone).
pub fn follow_engines(saved: &Value) {
    let mut all = SAVED.write().unwrap_or_else(PoisonError::into_inner);
    if !all.is_object() {
        *all = Value::Object(serde_json::Map::new());
    }
    all[model::ENGINES] = saved.clone();
}

/// The engine the person chose for `brand` on this system: smart unless
/// one alone is saved and offered.
pub fn chosen(brand: &Brand) -> Choice {
    let saved = SAVED.read().unwrap_or_else(PoisonError::into_inner);
    model::choice::saved(brand, &saved[model::ENGINES], OS)
}

/// Whether the person turned `switch` on: a way its vendor does not allow
/// other programs is on only then.
pub fn switched_on(switch: &Switch) -> bool {
    SAVED.read().unwrap_or_else(PoisonError::into_inner)[model::SWITCHES][switch.id] == true
}

/// Whether other agents may message `agent`'s sessions (`agents::allowed`).
pub fn agents_allowed(agent: &str) -> bool {
    model::agents::allowed(agent, &SAVED.read().unwrap_or_else(PoisonError::into_inner))
}

/// Whether the earlier switch keeps messages between agents closed.
pub fn agents_kept_closed() -> bool {
    model::agents::kept_closed(&SAVED.read().unwrap_or_else(PoisonError::into_inner))
}

/// The agent a client's id belongs to: itself for an agent's own id, and
/// for one nobody knows.
pub fn agent_of(client: &str) -> &str {
    agent_hud_agents::split::agent_of(client).unwrap_or(client)
}

/// Whether the HUD's own window sends the person's words to `agent`, by
/// its brand: one that takes words at a turn's end and while idle, and
/// starts a session. None for an agent with no brand yet.
pub fn takes_the_persons_words(agent: &str) -> Option<bool> {
    let brand = model::by_id(agent)?;
    // Kimi Code is among them, through its KAP server (owner, 2026-12-06).
    let does = |can: &Can| {
        let mut ways = brand.engines.iter().flat_map(|engine| engine.ways(*can));
        ways.any(|way| way.runs_on(OS))
    };
    Some([Can::TurnEnd, Can::Idle, Can::Start].iter().all(does))
}

/// Whether a phone may continue `agent`'s sessions, by its brand: one whose
/// messages go in through its app, its plugin or its server. A message that
/// waits for the session's own hook is not offered to phones. None for an
/// agent with no brand yet.
pub fn phone_continues(agent: &str) -> Option<bool> {
    use model::Means;
    let brand = model::by_id(agent)?;
    let ways = brand
        .engines
        .iter()
        .flat_map(|engine| engine.ways(Can::TurnEnd));
    Some(
        ways.filter(|way| way.runs_on(OS))
            .any(|way| !matches!(way.means, Means::Hooks | Means::Observer)),
    )
}

/// Whether `agent`'s models are listed for a new session, by its brand.
/// None for an agent with no brand yet.
pub fn lists_models(agent: &str) -> Option<bool> {
    Some(model::by_id(agent)?.can_on(Can::StartModel, OS))
}

/// What is on this computer, as far as choosing a way needs it.
pub struct Here<'a> {
    pub os: Os,
    /// The install record.
    pub record: &'a [Install],
    /// Whether a switch is on.
    pub on: &'a dyn Fn(&Switch) -> bool,
    /// Whether an engine is known to be here by other evidence than the
    /// record: a session of it, by the engine's id.
    pub known: &'a dyn Fn(&str) -> bool,
    /// The engine the person chose for a brand (`chosen`, outside tests).
    pub chosen: &'a dyn Fn(&Brand) -> Choice,
}

impl Here<'_> {
    /// Whether `engine` is on this computer.
    pub fn has(&self, engine: &Engine) -> bool {
        line(self.record, engine).is_some_and(|install| install.found) || (self.known)(engine.id)
    }
    /// How `way` of `engine` stands, by what is installed and switched on.
    /// Whether its program runs this minute is for whoever sends to add
    /// (`for_message`'s `live`).
    pub fn standing(&self, engine: &Engine, way: &Way) -> State {
        if !way.runs_on(self.os) {
            return State::OtherOs;
        }
        if way.switch.is_some_and(|switch| !(self.on)(switch)) {
            return State::Off;
        }
        if !self.has(engine) {
            return State::Absent;
        }
        let version = line(self.record, engine).and_then(|install| install.version.as_deref());
        match (way.oldest, version) {
            (Some(oldest), Some(version)) if older(version, oldest) => State::TooOld,
            _ => State::Ready,
        }
    }
    /// The way `ask` goes, where every way that stands ready is also asked
    /// `live`: whether it can take this now.
    pub fn pick(
        &self,
        brand: &'static Brand,
        ask: Ask<'_>,
        live: &dyn Fn(&'static Engine, &'static Way) -> bool,
    ) -> Pick {
        pick_chosen(brand, ask, (self.chosen)(brand), &|engine, way| match self
            .standing(engine, way)
        {
            State::Ready if !live(engine, way) => State::Absent,
            state => state,
        })
    }
}

/// The install record as it is now, without versions, and the switches
/// that are on: what a send or a start reads. None where the home folder
/// is not known.
pub fn record_now() -> Option<Vec<Install>> {
    let home = crate::os::home_dir().ok()?;
    let env = std::env::vars().collect();
    Some(installs::record(&home, &env, false))
}

/// The way a message into a session of `brand` goes, where the session is
/// there already: its engine is on this computer by that alone, so nothing
/// is looked up. `engine` is the session's own, where it is known; `what`
/// is what the message asks for. `live` says whether a way can take it now.
pub fn for_session(
    brand: &'static Brand,
    what: &[Can],
    engine: Option<&str>,
    ours: bool,
    live: &dyn Fn(&'static Engine, &'static Way) -> bool,
) -> Pick {
    for_session_with(brand, what, engine, ours, &switched_on, live)
}

/// As [`for_session`], with the switches that are on said by `on`.
pub fn for_session_with(
    brand: &'static Brand,
    what: &[Can],
    engine: Option<&str>,
    ours: bool,
    on: &dyn Fn(&Switch) -> bool,
    live: &dyn Fn(&'static Engine, &'static Way) -> bool,
) -> Pick {
    let here = Here {
        os: OS,
        record: &[],
        on,
        known: &|_| true,
        chosen: &chosen,
    };
    here.pick(brand, Ask { what, engine, ours }, live)
}

/// What a message into a session asks for.
pub fn message_ask<'a>(what: &'a [Can], engine: Option<&'a str>, ours: bool) -> Ask<'a> {
    Ask { what, engine, ours }
}

/// The way a message into a session of `brand` goes.
pub fn for_message(
    brand: &'static Brand,
    here: &Here<'_>,
    ask: Ask<'_>,
    live: &dyn Fn(&'static Engine, &'static Way) -> bool,
) -> Pick {
    here.pick(brand, ask, live)
}

/// The way a new session of `brand` starts; `model` when it names one.
pub fn for_start(
    brand: &'static Brand,
    here: &Here<'_>,
    model: bool,
    live: &dyn Fn(&'static Engine, &'static Way) -> bool,
) -> Pick {
    let what: &[Can] = if model {
        &[Can::Start, Can::StartModel]
    } else {
        &[Can::Start]
    };
    let ask = Ask {
        what,
        engine: None,
        ours: true,
    };
    here.pick(brand, ask, live)
}

/// The way a permission request of `engine`'s session is answered.
pub fn for_answer(
    brand: &'static Brand,
    here: &Here<'_>,
    engine: Option<&str>,
    ours: bool,
) -> Pick {
    let ask = Ask {
        what: &[Can::Answer],
        engine,
        ours,
    };
    here.pick(brand, ask, &|_, _| true)
}

/// What Agent HUD puts into `brand`'s engines on this system, each once:
/// engines that read one settings folder list the same fitting.
pub fn fittings(brand: &Brand, os: Os) -> Vec<agent_hud_agents::brand::Fitting> {
    let mut all = Vec::new();
    for fit in brand.engines.iter().flat_map(|engine| engine.fittings) {
        if fit.on(os) && !all.contains(&fit.what) {
            all.push(fit.what);
        }
    }
    all
}

#[cfg(test)]
mod tests;
