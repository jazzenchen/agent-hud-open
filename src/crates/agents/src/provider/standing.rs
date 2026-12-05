//! Where a provider stands, by what Agent HUD can do with it here: talk to
//! it, only read its quota, or neither. It follows from what is installed
//! and allowed, not from what happens to run this minute.
use super::install::{installed, version, Install};
use super::route::unmet;
use super::{Can, Client, Preference, Provider};
use crate::access::Route;
use crate::Os;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Standing {
    /// Agent HUD can talk to it, and reads its quota where it has one.
    Talks,
    /// Its quota is read; no client here can be talked to. A provider with
    /// no client installed whose quota is still read is here.
    QuotaOnly,
    /// Neither; also what a value this build does not know reads as.
    #[serde(other)]
    Unconnected,
}

/// What a client must be able to take before its provider counts as one
/// Agent HUD talks to. Not yet confirmed by the owner: add `Can::Idle` to
/// ask for a message into an idle session too.
pub const TALKS: &[Can] = &[Can::TurnEnd];

/// Whether `client`'s channels that `usable` admits do all of `TALKS`.
pub fn talks(client: &Client, usable: &dyn Fn(&super::Channel) -> bool) -> bool {
    TALKS.iter().all(|can| client.ways(*can).any(usable))
}

/// Where `provider` stands on `os` with what `record` found installed, the
/// routes `allowed` turned on, the person's `preference` for it, and its
/// quota read or not. A client the preference leaves out does not make it
/// one Agent HUD talks to: nothing would be sent through it.
pub fn standing(
    provider: &Provider,
    record: &[Install],
    os: Os,
    allowed: &dyn Fn(&Route) -> bool,
    preference: Preference,
    quota_read: bool,
) -> Standing {
    let talks = provider.clients.iter().any(|client| {
        let version = version(record, provider, client.kind);
        preference.admits(client.kind.side())
            && installed(record, provider, client.kind)
            && talks(client, &|channel| {
                unmet(channel, os, allowed, version).is_none()
            })
    });
    match (talks, quota_read) {
        (true, _) => Standing::Talks,
        (false, true) => Standing::QuotaOnly,
        (false, false) => Standing::Unconnected,
    }
}
