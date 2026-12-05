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
use agent_hud_agents::brand::{pick, Ask, Brand, Can, Engine, Pick, State, Switch, Way};
use agent_hud_agents::Os;
use serde_json::Value;
use std::sync::{PoisonError, RwLock};

pub mod rows;

/// The brands themselves, for the crates above this one.
pub use agent_hud_agents::brand as model;

/// The system this build runs on.
pub const OS: Os = crate::os::OS;

/// The ids of the switches that are on.
static ON: RwLock<Vec<String>> = RwLock::new(Vec::new());

/// Takes the saved switches (`brand::SWITCHES`): an object from a switch's
/// id to `true`. Anything else in it is off.
pub fn follow_switches(saved: &Value) {
    let on = saved
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| **value == Value::Bool(true))
        .map(|(id, _)| id.clone())
        .collect();
    *ON.write().unwrap_or_else(PoisonError::into_inner) = on;
}

/// Whether the person turned `switch` on.
pub fn switched_on(switch: &Switch) -> bool {
    ON.read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .any(|id| id == switch.id)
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
        pick(
            brand,
            ask,
            &|engine, way| match self.standing(engine, way) {
                State::Ready if !live(engine, way) => State::Absent,
                state => state,
            },
        )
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
