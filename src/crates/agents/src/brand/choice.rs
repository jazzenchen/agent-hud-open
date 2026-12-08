//! Which of a brand's engines Agent HUD uses, as the person chose on the
//! brand's page: the brand's own order (smart, the default), or one engine
//! alone. A pinned engine is used alone: what it cannot do is refused, with
//! the choice named, and never handed to another engine (owner,
//! 2026-12-04; the person's explicit choice wins).
use super::{Brand, Can, Kind};
use crate::Os;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The setting the choices are saved in: an object from a brand's id to the
/// kind of engine chosen. A brand not in it is smart.
pub const ENGINES: &str = "agentEngines";

/// One brand's choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Choice {
    /// The brand's own order, first choice first.
    #[default]
    Smart,
    Desktop,
    Ide,
    Cli,
}

impl Choice {
    pub fn only(kind: Kind) -> Self {
        match kind {
            Kind::Desktop => Self::Desktop,
            Kind::Ide => Self::Ide,
            Kind::Cli => Self::Cli,
        }
    }
    /// The engine kind it pins; none when smart.
    pub fn kind(self) -> Option<Kind> {
        match self {
            Self::Smart => None,
            Self::Desktop => Some(Kind::Desktop),
            Self::Ide => Some(Kind::Ide),
            Self::Cli => Some(Kind::Cli),
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Smart => "smart",
            Self::Desktop => "desktop",
            Self::Ide => "ide",
            Self::Cli => "cli",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        [Self::Smart, Self::Desktop, Self::Ide, Self::Cli]
            .into_iter()
            .find(|choice| choice.id() == id)
    }
}

/// Whether a thing asked is one the choice governs: everything Agent HUD
/// does with an agent, but not reading what its sessions are doing.
pub fn governs(what: &[Can]) -> bool {
    what.iter().any(|can| *can != Can::Status)
}

/// The choices `brand` offers on `os`: none where fewer than two of its
/// engines do anything beyond showing their sessions; else smart, then
/// each kind of engine that does, in the brand's order.
pub fn offered(brand: &Brand, os: Os) -> Vec<Choice> {
    let mut kinds: Vec<Kind> = Vec::new();
    for engine in brand.engines {
        let acts = engine
            .ways
            .iter()
            .any(|way| way.runs_on(os) && way.can.iter().any(|can| *can != Can::Status));
        if acts && !kinds.contains(&engine.kind) {
            kinds.push(engine.kind);
        }
    }
    if kinds.len() < 2 {
        return vec![];
    }
    std::iter::once(Choice::Smart)
        .chain(kinds.into_iter().map(Choice::only))
        .collect()
}

/// `brand`'s choice in the saved choices (`ENGINES`): smart where nothing
/// is saved, where what is saved is not a choice, or where the brand does
/// not offer it on `os`.
pub fn saved(brand: &Brand, saved: &Value, os: Os) -> Choice {
    let choice = saved[brand.id]
        .as_str()
        .and_then(Choice::from_id)
        .unwrap_or_default();
    if offered(brand, os).contains(&choice) {
        choice
    } else {
        Choice::Smart
    }
}
