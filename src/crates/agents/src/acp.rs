//! What differs between the clients Agent HUD drives through their own
//! Agent Client Protocol servers (`Agent::acp`): `platform::delivery::acp`
//! drives each by this alone.
use crate::PerOs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub mod standing;

/// How a client is driven.
///
/// Only a client whose terms do not forbid this with the person's own
/// sign-in is given one, and who may ask is for `access` to say. Antigravity
/// has one since Google revised its terms on 2026-12-01
/// (<https://antigravity.google/terms>): before that they allowed no
/// agent-driven `agy acp` on a personal login. Having one does not make a
/// client driven: `driven` says where it is.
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
    /// session since it was opened, and that it took nothing; none where
    /// it has no such error.
    pub stale: Option<Mark>,
    /// The same, that says the session is busy: another of its processes has
    /// it, or a turn runs there.
    pub in_use: Option<Mark>,
    /// Its server is known to speak the protocol's v1 alone, so it is not
    /// started once just to be asked for v2.
    pub v1: bool,
    /// Where Agent HUD drives it. Unlike what else is unverified, it is
    /// driven there too, as only the person's own sends and starts do it.
    pub driven: PerOs<()>,
    /// Added to the server's environment.
    pub environment: &'static [(&'static str, &'static str)],
    /// The oldest version of the server Agent HUD drives, as its
    /// `initialize` names itself (`agentInfo.version`): an older one, or one
    /// that names none, is refused before any session is made or opened.
    /// None where any will do.
    pub oldest: Option<&'static str>,
    /// How long its server stays up after its last order, where that is
    /// not as long as the others stay (`platform::delivery::acp`). None of
    /// its sessions is open in it meanwhile, and it ends with Agent HUD.
    pub stays: Option<Duration>,
    /// A file, by the person's home folder, that Agent HUD keeps locked
    /// while it runs the server, for one whose data folder only one server
    /// may work in: a second copy of Agent HUD then runs none, and says so.
    pub lock: Option<fn(&Path) -> PathBuf>,
    /// Which of the programs found by the client's name, in the order they
    /// were found, is its command line; the bytes are a file's first, up to
    /// the limit asked for.
    pub command_line: fn(Vec<PathBuf>, &dyn Fn(&Path, u64) -> Option<Vec<u8>>) -> Option<PathBuf>,
    /// The options a start sets on its new session for the model, thinking
    /// level and permission level asked for, as the server names them
    /// (`session/set_config_option`), in the order they are set.
    pub options: fn(&Asked) -> Vec<(&'static str, String)>,
    /// What its program is given in a terminal to sign the server in, where
    /// the server keeps a sign-in apart from its command line's: the person
    /// is told to run it when the server asks for a sign-in.
    pub sign_in: Option<&'static [&'static str]>,
    /// Whether the person may answer its permission requests with the
    /// option it calls "always": false where that can outlast the session.
    pub always: bool,
    /// Whether the permission request for the tool call of this id is a
    /// question to the person. No rule answers one: it is never approved
    /// automatically.
    pub question: fn(&str) -> bool,
    /// Why a turn failed, from the last words the server wrote in it: a
    /// server may end such a turn as it ends any other. The message the
    /// turn was for then fails with it.
    pub failure: fn(&str) -> Option<&str>,
}

/// What a start asks of its new session.
#[derive(Clone, Copy, Debug, Default)]
pub struct Asked<'a> {
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    pub permission: Option<&'a str>,
}

/// The first program found: for a client whose name is its command line's
/// alone.
pub fn first_found(
    programs: Vec<PathBuf>,
    _read: &dyn Fn(&Path, u64) -> Option<Vec<u8>>,
) -> Option<PathBuf> {
    programs.into_iter().next()
}

/// For a server none of whose permission requests is known to be a question.
pub fn no_question(_call: &str) -> bool {
    false
}

/// For a server that fails a turn by the protocol's own means.
pub fn no_failure(_words: &str) -> Option<&str> {
    None
}

/// How an error is told: by its data's `code`, one of `codes`, or by a text
/// of its that holds all of `words`, in lower case. The protocol has no code
/// for these.
pub struct Mark {
    pub codes: &'static [&'static str],
    pub words: &'static [&'static str],
}
