//! Which channel one thing asked of a provider goes through, and the receipt
//! that says so. Nothing here looks at the computer: whoever asks says what
//! is ready now, and the answer follows from the provider's description.
//!
//! The rules:
//!
//! - A session there already is follows the client it belongs to: that
//!   client's channels first, in their order. Another client stands in only
//!   where the provider's clients share their sessions (`Sessions::Shared`),
//!   and the receipt says it did.
//! - A smart route (`Preference::Smart`) follows the provider's own order
//!   (`Provider::smart`): the side it names first, then the other. It
//!   orders clients only for a new session. (Reading a quota follows the
//!   same preference, in `quota`.)
//! - A preference for one side leaves the other side's clients out. A
//!   session that belongs to a client left out is refused, whatever the
//!   other side could do for it (`stands_in`).
//! - A channel that is described and not in use, or whose needs do not hold,
//!   is passed over and named in the receipt with why.
use super::{Built, Can, Channel, Client, Kind, Means, Needs, Provider, Sessions, Side};
use crate::access::Route;
use crate::Os;
use serde::{Deserialize, Serialize};

/// The person's choice for one provider; the only routing they see.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Preference {
    DesktopOnly,
    CliOnly,
    /// The default, and what a value this build does not know reads as.
    #[default]
    #[serde(other)]
    Smart,
}

impl Preference {
    pub fn admits(self, side: Side) -> bool {
        match self {
            Self::Smart => true,
            Self::DesktopOnly => side == Side::Desktop,
            Self::CliOnly => side == Side::Cli,
        }
    }
}

/// Whether a channel can be used now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Now {
    Ready,
    /// Its client is not installed or not running, or does not have the
    /// session.
    Absent,
    /// The person has not turned its route on (`Needs::Allowed`).
    NotAllowed,
    /// The client is older than it needs (`Needs::Version`), or its version
    /// could not be read.
    TooOld,
    /// It does not run on this operating system (`Needs::Os`).
    OtherOs,
    /// Described, and not in use (`Built::Defined`). `route` says this
    /// itself; whoever answers for a channel never needs to.
    NotEnabled,
}

/// The first of `channel`'s needs that does not hold; none when all do.
/// Whoever asks `route` answers `Now` with this first, then with what runs.
pub fn unmet(
    channel: &Channel,
    os: Os,
    allowed: &dyn Fn(&Route) -> bool,
    version: Option<&str>,
) -> Option<Now> {
    channel.needs.iter().find_map(|need| match need {
        Needs::Os(systems) => (!systems.contains(&os)).then_some(Now::OtherOs),
        Needs::Allowed(route) => (!allowed(route)).then_some(Now::NotAllowed),
        Needs::Version(least) => {
            let new_enough = version.is_some_and(|has| super::install::at_least(has, least));
            (!new_enough).then_some(Now::TooOld)
        }
    })
}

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
            Self::CannotDo => "Agent HUD cannot do this with this agent.",
        }
    }
}

/// A channel of one client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Way {
    pub client: Kind,
    pub channel: Means,
}

/// A channel that does the thing and was passed over, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Passed {
    pub way: Way,
    pub why: Now,
}

/// What `route` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    /// The channel it goes through; none when it does not go.
    pub took: Option<Way>,
    pub preference: Preference,
    pub reason: Reason,
    /// `reason` for the person (`Reason::words`).
    pub words: &'static str,
    /// It went, and not the first way.
    pub degraded: bool,
    /// The channels tried before, in order.
    pub passed: Vec<Passed>,
}

/// Whether `other` may take a session that belongs to another client of
/// `provider`. Not yet confirmed by the owner, so it is decided here alone.
fn stands_in(provider: &Provider, preference: Preference, other: &Client) -> bool {
    provider.sessions == Sessions::Shared && preference.admits(other.kind.side())
}

/// The clients to try, in order; `Err` when the session's own is left out.
fn order(
    provider: &'static Provider,
    preference: Preference,
    new: bool,
    owner: Option<Kind>,
) -> Result<Vec<&'static Client>, Reason> {
    let admitted = |client: &&Client| preference.admits(client.kind.side());
    if new {
        // The provider's own first side, then the other.
        let on =
            |first: bool| move |client: &&Client| (client.kind.side() == provider.smart) == first;
        let first = provider.clients.iter().filter(on(true));
        let other = provider.clients.iter().filter(on(false));
        return Ok(first.chain(other).filter(admitted).collect());
    }
    let Some(own) = owner.and_then(|kind| provider.client(kind)) else {
        // Nobody knows whose it is: every client, as the provider lists them.
        return Ok(provider.clients.iter().filter(admitted).collect());
    };
    if !preference.admits(own.kind.side()) {
        return Err(Reason::OwnerLeftOut);
    }
    let others = provider
        .clients
        .iter()
        .filter(|client| !std::ptr::eq(*client, own))
        .filter(|client| stands_in(provider, preference, client));
    Ok(std::iter::once(own).chain(others).collect())
}

/// The channel `what` goes through: every ability in `what` is asked of one
/// channel (a message that names its model asks for `Idle` and `Model`).
/// `Can::Start` in it makes it a new session, which belongs to no client
/// yet; otherwise `owner` is the client the session belongs to, where known.
/// `now` says whether a channel in use can be used at this moment.
pub fn route(
    provider: &'static Provider,
    preference: Preference,
    what: &[Can],
    owner: Option<Kind>,
    now: &dyn Fn(&Client, &Channel) -> Now,
) -> Receipt {
    let does = |channel: &Channel| what.iter().all(|can| channel.can(*can));
    let receipt = |took, reason: Reason, passed| Receipt {
        took,
        preference,
        reason,
        words: reason.words(),
        degraded: reason.degraded(),
        passed,
    };
    let new = what.contains(&Can::Start);
    let clients = match order(provider, preference, new, owner) {
        Ok(clients) => clients,
        Err(reason) => return receipt(None, reason, vec![]),
    };
    let own = clients.first().copied().filter(|_| !new && owner.is_some());
    let mut seen: Vec<&Channel> = Vec::new();
    let mut passed = Vec::new();
    for client in &clients {
        for channel in client.channels.iter().copied().filter(|c| does(c)) {
            if seen.iter().any(|known| std::ptr::eq(*known, channel)) {
                continue;
            }
            seen.push(channel);
            let way = Way {
                client: client.kind,
                channel: channel.means,
            };
            let state = match channel.built {
                Built::Defined => Now::NotEnabled,
                Built::Live => now(client, channel),
            };
            if state != Now::Ready {
                passed.push(Passed { way, why: state });
                continue;
            }
            let stood_in = own.is_some_and(|own| {
                !std::ptr::eq(own, *client)
                    && !own.channels.iter().any(|c| std::ptr::eq(*c, channel))
            });
            let reason = match (stood_in, passed.is_empty()) {
                (true, _) => Reason::StoodIn,
                (false, false) => Reason::FellBack,
                (false, true) => Reason::First,
            };
            return receipt(Some(way), reason, passed);
        }
    }
    let why = |state| passed.iter().any(|one: &Passed| one.why == state);
    let reason = if why(Now::NotAllowed) {
        Reason::NotAllowed
    } else if why(Now::Absent) || why(Now::TooOld) || why(Now::OtherOs) {
        Reason::NothingReady
    } else if why(Now::NotEnabled) {
        Reason::NotEnabled
    } else if provider
        .clients
        .iter()
        .filter(|client| !preference.admits(client.kind.side()))
        .any(|client| client.channels.iter().any(|channel| does(channel)))
    {
        Reason::SideLeftOut
    } else {
        Reason::CannotDo
    };
    receipt(None, reason, passed)
}
