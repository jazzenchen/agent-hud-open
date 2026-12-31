//! Kimi Code through its own KAP server (`crate::kap`), for what its hooks
//! cannot do: a message into a session that sits idle (`LocalClients::wake`)
//! and a new session (`SessionStarts`). Any Kimi Code session will do, the
//! command line's or the desktop app's: the server reads the sessions both
//! keep, says when another of Kimi's processes holds one, and shows the turn
//! in the person's open window, which asks there for any approval.
//!
//! It is used only while its route is on, which it is by default until the
//! person turns it off
//! (`agents::kimi::kap::KAP`) and a Kimi Code desktop app or `kimi web` runs:
//! Agent HUD starts neither, but a server to archive a session (`session`) or
//! to have Kimi Code renew its sign-in as the person refreshes its quota
//! (`sign_in`). One driver per app, made where `LocalClients`
//! is (`LocalClients::with_kap`) and shared with `SessionStarts`. Where it is
//! there, Kimi's ACP server is never used for Kimi, whatever else is.
mod errand;
mod session;
mod sign_in;
mod wake;
pub(in crate::delivery) use session::SessionDriver;
pub(in crate::delivery) use wake::as_acp;
#[cfg(test)]
mod tests;

use super::Provider;
use crate::kap::{self, KapError, Sent, Server};
use agent_hud_agents::access::Access;
use agent_hud_agents::kimi::kap::KAP;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

/// How long a request to the server may take, a new session's included.
const TIMEOUT: Duration = crate::delivery::DELIVERY_TIMEOUT;
/// How long what was found is believed, for listing and planning.
const BELIEVED: Duration = Duration::from_secs(5);

/// Why Kimi Code cannot be reached over KAP now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KapOff {
    /// The person has turned its route off in Settings.
    Route,
    /// No Kimi Code desktop app or `kimi web` that speaks KAP runs.
    NotRunning,
}

#[derive(Clone)]
pub struct KapDriver {
    /// The person's home folder, whose Kimi folder is looked up at each use;
    /// or, for a test, the Kimi folder itself.
    home: Home,
    access: Access,
    /// Whether a server answered at the last look, and when that was.
    found: Arc<Mutex<Option<(Instant, bool)>>>,
}

#[derive(Clone)]
enum Home {
    Person(PathBuf),
    #[cfg(any(test, feature = "fixtures"))]
    Kimi(PathBuf),
}

impl KapDriver {
    pub fn new(home: &Path) -> Self {
        Self::with(Home::Person(home.to_owned()), Access::BUILT_IN)
    }

    /// Over a stand-in's Kimi folder (`kap::stand_in`), with `access` in
    /// place of the person's settings.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn at(kimi_home: &Path, access: Access) -> Self {
        Self::with(Home::Kimi(kimi_home.to_owned()), access)
    }

    fn with(home: Home, access: Access) -> Self {
        Self {
            home,
            access,
            found: Arc::new(Mutex::new(None)),
        }
    }

    fn kimi_home(&self) -> PathBuf {
        match &self.home {
            Home::Person(home) => kap::kimi_home(home),
            #[cfg(any(test, feature = "fixtures"))]
            Home::Kimi(kimi) => kimi.clone(),
        }
    }

    /// Whether its route is on (by default, until the person turns it off):
    /// while it is off nothing is looked for, read
    /// or sent until they have, whoever asks.
    fn on(&self) -> bool {
        self.access.route(KAP.agent) == Some(&KAP)
    }

    /// The server to send to, looked for now.
    fn server(&self) -> Result<Server, KapError> {
        if !self.on() {
            return Err(KapError::Failed(ROUTE_OFF.into()));
        }
        let server = Server::find(&self.kimi_home(), TIMEOUT);
        self.remember(server.is_ok());
        server
    }

    fn remember(&self, found: bool) {
        *self.found.lock().unwrap_or_else(PoisonError::into_inner) = Some((Instant::now(), found));
    }

    /// Why Kimi Code cannot be reached now; none while it can. What was
    /// found is believed for a few seconds, as listing asks for each session.
    pub fn off(&self) -> Option<KapOff> {
        if !self.on() {
            return Some(KapOff::Route);
        }
        let known = *self.found.lock().unwrap_or_else(PoisonError::into_inner);
        let found = match known {
            Some((at, found)) if at.elapsed() < BELIEVED => found,
            _ => {
                let found = Server::find(&self.kimi_home(), TIMEOUT).is_ok();
                self.remember(found);
                found
            }
        };
        (!found).then_some(KapOff::NotRunning)
    }

    pub fn ready(&self) -> bool {
        self.off().is_none()
    }

    /// `text` into the HUD's session `session`, under Agent HUD's request id.
    pub fn send(&self, session: &str, request_id: &str, text: &str) -> Result<Sent, KapError> {
        no_command(text)?;
        let server = self.server()?;
        server.prompt(kap::server_session(session), &prompt_id(request_id), text)
    }

    /// A new session in `folder` with `text` as its first prompt: its HUD id
    /// once Kimi took that prompt. One Kimi made and then did not take the
    /// prompt into stays in Kimi Code, and the start fails with its reason.
    pub fn start(&self, folder: &Path, request_id: &str, text: &str) -> Result<String, KapError> {
        no_command(text)?;
        let server = self.server()?;
        let started = server.start(folder, &prompt_id(request_id), text)?;
        match started.prompt {
            Ok(_) => Ok(kap::hud_session(&started.session)),
            Err(KapError::Uncertain(words)) => Err(KapError::Uncertain(words)),
            Err(error) => Err(KapError::Failed(format!(
                "Kimi Code made session {} but did not take its first message: {error}",
                started.session
            ))),
        }
    }
}

/// Why nothing is sent while the route is off.
const ROUTE_OFF: &str = "Kimi Code's KAP route is off in Agent HUD's Settings";

/// Kimi's id for the prompt that carries Agent HUD's request `request_id`.
fn prompt_id(request_id: &str) -> String {
    format!("agent-hud-{request_id}")
}

/// Words that begin with a slash are a command to Kimi, never a message.
fn no_command(text: &str) -> Result<(), KapError> {
    if text.trim_start().starts_with('/') {
        return Err(KapError::Failed(
            "Kimi Code takes no slash commands from Agent HUD".into(),
        ));
    }
    Ok(())
}

/// The client Agent HUD reaches over KAP, as a sentence names it.
pub fn name(_provider: Provider) -> &'static str {
    "Kimi Code"
}
