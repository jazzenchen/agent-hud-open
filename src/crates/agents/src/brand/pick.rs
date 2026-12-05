//! Which way one thing asked of a brand goes, and why. Nothing here looks
//! at the computer: whoever asks says what is ready now (`State`), and the
//! answer follows from the brand's own order.
//!
//! - A new session tries the brand's engines in the order it lists them,
//!   and each engine's ways in its order.
//! - A session there already is follows the engine it belongs to. Another
//!   engine stands in only where the brand's engines share their sessions,
//!   and the answer says it did.
//! - A way that cannot be used now is passed over and named with why, so a
//!   thing that went another way than the first always says so.
use super::{Brand, Can, Engine, Means, Sessions, Way};
use serde::Serialize;

/// What is asked.
#[derive(Clone, Copy, Debug)]
pub struct Ask<'a> {
    /// Every one of these is asked of one way (a message that names its
    /// model asks for `Idle` and `Model`). `Can::Start` among them makes it
    /// a new session, which belongs to no engine yet.
    pub what: &'a [Can],
    /// The engine the session belongs to, by its id, where that is known.
    pub engine: Option<&'a str>,
    /// The session is one Agent HUD started itself: the ways that serve
    /// only such sessions take it too.
    pub ours: bool,
}

/// Whether a way can be used now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Ready,
    /// Its engine is not installed or not running, or does not have the
    /// session.
    Absent,
    /// Its switch is off (`Way::switch`).
    Off,
    /// The engine is older than the way needs, or its version is unknown.
    TooOld,
    /// It does not run on this operating system.
    OtherOs,
    /// It serves only sessions Agent HUD started, and this is none. `pick`
    /// says this itself.
    NotOurs,
}

/// Why a thing went the way it did, or did not go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// The first way that does it took it.
    First,
    /// A way before the one that took it could not.
    FellBack,
    /// Another engine took it for the one the session belongs to.
    StoodIn,
    /// What does this waits for the person to turn its switch on.
    Off,
    /// What does this is not installed, not running, too old or not for
    /// this system.
    NothingReady,
    /// Only a way for sessions Agent HUD started does this.
    NotOurs,
    /// Nobody knows which engine the session belongs to, the brand's
    /// engines keep their sessions apart, and not every one does this.
    OwnerUnknown,
    /// No way of the brand does this.
    CannotDo,
}

impl Reason {
    pub fn went(self) -> bool {
        matches!(self, Self::First | Self::FellBack | Self::StoodIn)
    }
    /// It went, and not the first way: whoever shows it must say so.
    pub fn degraded(self) -> bool {
        matches!(self, Self::FellBack | Self::StoodIn)
    }
    /// The sentence for the person, in English: its key in the translations.
    pub fn words(self) -> &'static str {
        match self {
            Self::First => "Sent the usual way.",
            Self::FellBack => "The usual way was not available, so Agent HUD used the next one.",
            Self::StoodIn => "Another app of this agent, which shares its sessions, handled this.",
            Self::Off => "The only way to do this is one you have not turned on in Settings.",
            Self::NothingReady => "No app of this agent that can do this is installed and running.",
            Self::NotOurs => "Agent HUD can do this only in a session it started itself.",
            Self::OwnerUnknown => {
                "Agent HUD cannot tell which app this session belongs to, and not all of them can do this."
            }
            Self::CannotDo => "Agent HUD cannot do this with this agent.",
        }
    }
}

/// A way that does the thing and was passed over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Passed {
    pub engine: &'static str,
    pub means: Means,
    pub why: State,
}

/// The answer.
#[derive(Clone, Debug)]
pub struct Pick {
    /// The engine and way it goes through; none when it does not go.
    pub took: Option<(&'static Engine, &'static Way)>,
    pub reason: Reason,
    /// The ways tried before, in order.
    pub passed: Vec<Passed>,
}

impl Pick {
    pub fn means(&self) -> Option<Means> {
        self.took.map(|(_, way)| way.means)
    }
    /// As a window shows it.
    pub fn receipt(&self) -> Receipt {
        Receipt {
            engine: self.took.map(|(engine, _)| engine.id),
            means: self.means(),
            reason: self.reason,
            words: self.reason.words(),
            degraded: self.reason.degraded(),
            passed: self.passed.clone(),
        }
    }
}

/// A pick as it is told: which engine and way, why, and what was passed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub engine: Option<&'static str>,
    pub means: Option<Means>,
    pub reason: Reason,
    pub words: &'static str,
    pub degraded: bool,
    pub passed: Vec<Passed>,
}

/// The engines to try, in order.
fn order(brand: &'static Brand, new: bool, own: Option<&'static Engine>) -> Vec<&'static Engine> {
    match own {
        _ if new => brand.engines.iter().collect(),
        // Nobody knows whose it is: every engine, as the brand lists them.
        None => brand.engines.iter().collect(),
        Some(own) => {
            let others = brand
                .engines
                .iter()
                .filter(|engine| !std::ptr::eq(*engine, own))
                .filter(|_| brand.sessions == Sessions::Shared);
            std::iter::once(own).chain(others).collect()
        }
    }
}

/// The way `ask` goes through. `now` says whether a way can be used at this
/// moment, for the engine asked about: a way two engines share is asked of
/// each.
pub fn pick(
    brand: &'static Brand,
    ask: Ask<'_>,
    now: &dyn Fn(&'static Engine, &'static Way) -> State,
) -> Pick {
    let does = |way: &Way| ask.what.iter().all(|can| way.can(*can));
    let new = ask.what.contains(&Can::Start);
    let own = ask.engine.filter(|_| !new).and_then(|id| brand.engine(id));
    let engines = order(brand, new, own);
    // A session nobody can place, of a brand whose engines keep theirs
    // apart: it goes only where every engine it may belong to does this.
    let able = |engine: &&Engine| engine.ways.iter().any(|way| does(way));
    let unplaced = !new && own.is_none() && brand.sessions == Sessions::Apart;
    if unplaced && engines.iter().any(able) && !engines.iter().all(able) {
        return Pick {
            took: None,
            reason: Reason::OwnerUnknown,
            passed: vec![],
        };
    }
    let mut passed: Vec<Passed> = Vec::new();
    for engine in &engines {
        for way in engine.ways.iter().copied().filter(|way| does(way)) {
            let state = if way.own && !new && !ask.ours {
                State::NotOurs
            } else {
                now(engine, way)
            };
            if state != State::Ready {
                // A way two engines share is named once for each reason.
                let said = |one: &Passed| one.means == way.means && one.why == state;
                if !passed.iter().any(said) {
                    passed.push(Passed {
                        engine: engine.id,
                        means: way.means,
                        why: state,
                    });
                }
                continue;
            }
            let stood_in = own.is_some_and(|own| {
                !std::ptr::eq(own, *engine) && !own.ways.iter().any(|one| std::ptr::eq(*one, way))
            });
            let reason = match (stood_in, passed.is_empty()) {
                (true, _) => Reason::StoodIn,
                (false, false) => Reason::FellBack,
                (false, true) => Reason::First,
            };
            return Pick {
                took: Some((engine, way)),
                reason,
                passed,
            };
        }
    }
    let why = |state| passed.iter().any(|one: &Passed| one.why == state);
    let reason = if why(State::Off) {
        Reason::Off
    } else if why(State::Absent) || why(State::TooOld) || why(State::OtherOs) {
        Reason::NothingReady
    } else if why(State::NotOurs) {
        Reason::NotOurs
    } else {
        Reason::CannotDo
    };
    Pick {
        took: None,
        reason,
        passed,
    }
}
