//! Why one thing asked of a provider went the way it did, or did not go: what
//! a receipt says (`route::Receipt`), and its sentence for the person.
use serde::Serialize;

/// Why a thing went the way it did, or did not go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// The first channel that does it took it.
    First,
    /// A channel before the one that took it could not (`Receipt::passed`).
    FellBack,
    /// Another client took it for the one the session belongs to, over the
    /// sessions they share.
    StoodIn,
    /// The session belongs to a client the preference leaves out.
    OwnerLeftOut,
    /// Only clients the preference leaves out do this.
    SideLeftOut,
    /// What does this waits for the person to turn its route on.
    NotAllowed,
    /// What does this is described and not in use yet.
    NotEnabled,
    /// What does this is not installed, not running or not for this system.
    NothingReady,
    /// Only a channel for sessions Agent HUD started does this, and this
    /// session is none of them.
    NotOurs,
    /// Nobody knows which client the session belongs to, the provider's
    /// clients keep their sessions apart, and not every one of them does
    /// this: it is not sent on a guess.
    OwnerUnknown,
    /// No channel of the provider does this, for this session.
    CannotDo,
}

impl Reason {
    /// Whether the thing went.
    pub fn went(self) -> bool {
        matches!(self, Self::First | Self::FellBack | Self::StoodIn)
    }
    /// Whether it went another way than the first: the receipt must say so.
    pub fn degraded(self) -> bool {
        matches!(self, Self::FellBack | Self::StoodIn)
    }
    /// The sentence for the person, in English: its key in the translations
    /// (`l10n::tr`).
    pub fn words(self) -> &'static str {
        match self {
            Self::First => "Sent the usual way.",
            Self::FellBack => "The usual way was not available, so Agent HUD used the next one.",
            Self::StoodIn => "Another app of this agent, which shares its sessions, handled this.",
            Self::OwnerLeftOut => {
                "This session belongs to an app that your routing choice for this agent leaves out."
            }
            Self::SideLeftOut => {
                "Only an app that your routing choice for this agent leaves out can do this."
            }
            Self::NotAllowed => {
                "The only way to do this is one you have not turned on in Settings."
            }
            Self::NotEnabled => "Agent HUD does not do this with this agent yet.",
            Self::NothingReady => "No app of this agent that can do this is installed and running.",
            Self::NotOurs => "Agent HUD can do this only in a session it started itself.",
            Self::OwnerUnknown => {
                "Agent HUD cannot tell which app this session belongs to, and not all of them can do this."
            }
            Self::CannotDo => "Agent HUD cannot do this with this agent.",
        }
    }
}
