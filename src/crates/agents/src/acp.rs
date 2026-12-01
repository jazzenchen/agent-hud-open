//! What differs between the clients Agent HUD drives through their own
//! Agent Client Protocol servers (`Agent::acp`): `platform::delivery::acp`
//! drives each by this alone.
use crate::PerOs;

pub mod standing;

/// How a client is driven.
///
/// Only a client whose terms do not forbid this with the person's own
/// sign-in is given one, and who may ask is for `access` to say. Antigravity
/// has one since Google revised its terms on 2026-12-01
/// (<https://antigravity.google/terms>): before that they allowed no
/// agent-driven `agy acp` on a personal login. Having one does not make a
/// client driven: `driven` says where it is, and Antigravity's says nowhere.
pub struct Acp {
    /// The client as a sentence names it.
    pub name: &'static str,
    /// What its program (`Agent::program`) is given to be the server.
    pub arguments: &'static [&'static str],
    /// The server's id of the session Agent HUD keeps by this one.
    pub server_session: fn(&str) -> &str,
    /// The id Agent HUD keeps the server's session by.
    pub session: fn(&str) -> String,
    /// The error, of its own, that says another of its processes changed the
    /// session since it was opened, and that it took nothing.
    pub stale: Mark,
    /// The same, that says the session is busy: another of its processes has
    /// it, or a turn runs there.
    pub in_use: Mark,
    /// Where Agent HUD drives it. Unlike what else is unverified, it is
    /// driven there too, as only the person's own sends and starts do it.
    pub driven: PerOs<()>,
}

/// How an error is told: by its data's `code`, one of `codes`, or by a text
/// of its that holds all of `words`, in lower case. The protocol has no code
/// for these.
pub struct Mark {
    pub codes: &'static [&'static str],
    pub words: &'static [&'static str],
}
