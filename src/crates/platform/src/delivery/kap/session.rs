//! Kimi Code's driver: archiving a session in Kimi and restoring it, through
//! its KAP server: the one of the Kimi Code that runs, whose window then
//! shows it, else one started for it (`kimi web --port 0 --json`), as Kimi's
//! guide has other agents do, and ended with the request. Both can be asked
//! twice, so an answer that got lost is asked for again. Who has a session
//! open is not looked at.
//!
//! Tried on 2026-12-13 (2.8.1, in a home of its own): a server started so
//! listens after 3-5 s and ends 1.5 s after it is told to; it registers
//! nothing, so nobody else finds it, and leaves no project. Kimi refuses a
//! session a terminal has written to (40931) until that one is closed. One
//! only opened there is archived, and goes on as it was.
use super::super::{
    driver::{Along, Came, Cannot, SessionRef, WayIn},
    process::Errand,
    starts::{plan, Finds, StartConfig},
};
use super::{KapDriver, KapOff, TIMEOUT};
use crate::kap::{self, KapError, Server};
use std::{path::PathBuf, time::Duration};

/// How long a server started for this has to be ready.
const READY_WITHIN: Duration = Duration::from_secs(30);
/// The first version that starts one with `--json`.
const SINCE: &str = "2.7.0";

/// Kimi Code's sessions, the command line's and the desktop app's.
pub(in crate::delivery) struct SessionDriver {
    server: KapDriver,
    config: StartConfig,
    finds: Finds,
}

impl SessionDriver {
    pub fn new(server: KapDriver, config: StartConfig, finds: Finds) -> Self {
        Self {
            server,
            config,
            finds,
        }
    }

    /// Kimi Code's command line, where it is on this computer.
    fn program(&self) -> Option<PathBuf> {
        (self.finds)(&self.config, "kimi")
    }

    /// A server started for this alone, which ends as it is let go; else
    /// what came of the sessions it was to be asked about.
    fn start(&self) -> Result<(Server, Errand), Came> {
        let program = self.program().ok_or(Came::NOT_RUNNING)?;
        let arguments = ["web", "--port", "0", "--json"].map(str::to_owned);
        let home = Some(self.config.home.as_path());
        let mut plan = plan(&self.config, &program, arguments.to_vec(), home, 0);
        // An archive is no reason to install a newer Kimi.
        plan.environment
            .insert("KIMI_CODE_NO_AUTO_UPDATE".into(), "1".into());
        let errand = Errand::start(&plan).map_err(|_| Came::NO_ANSWER)?;
        let ready = errand.says(READY_WITHIN, |line| Server::started(line, TIMEOUT));
        match ready {
            Ok(server) => Ok((server, errand)),
            Err(silent) => Err(Came::not_started(&program, SINCE, silent)),
        }
    }

    fn pass(&self, sessions: &[SessionRef], archived: bool) -> Vec<Came> {
        let (server, _started) = match self.server.server() {
            Ok(server) => (server, None),
            Err(KapError::NotRunning) => match self.start() {
                Ok((server, errand)) => (server, Some(errand)),
                Err(came) => return vec![came; sessions.len()],
            },
            Err(_) => return vec![Came::NOT_RUNNING; sessions.len()],
        };
        sessions
            .iter()
            .map(
                |session| match server.archive(kap::server_session(&session.id), archived) {
                    Ok(true) => Came::Done,
                    Ok(false) => Came::REFUSED,
                    Err(KapError::InUse(_)) => Came::IN_USE,
                    Err(_) => Came::NO_ANSWER,
                },
            )
            .collect()
    }
}

impl crate::delivery::driver::SessionDriver for SessionDriver {
    fn way_in(&self) -> Option<WayIn> {
        Some(match self.server.off() {
            Some(KapOff::NotRunning) if self.program().is_some() => WayIn::KimiWeb,
            _ => WayIn::KimiServer,
        })
    }
    /// Only where a server would be started: one that runs restores a
    /// session for an agent's message too.
    fn asks_for_a_person(&self) -> bool {
        self.way_in() == Some(WayIn::KimiWeb)
    }
    fn along(&self) -> Along {
        match self.server.off() {
            None => Along::Yes,
            Some(KapOff::NotRunning) if self.program().is_some() => Along::Yes,
            Some(KapOff::NotRunning) => Along::WhenRunning,
            Some(KapOff::Route) => Along::No(Cannot::TurnedOff),
        }
    }
    fn archive(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.pass(sessions, true)
    }
    fn restore(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.pass(sessions, false)
    }
}

#[cfg(unix)]
#[cfg(test)]
#[path = "session_tests_unix.rs"]
mod started;
