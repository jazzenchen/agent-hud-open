//! Kimi Code's driver: archiving a session in Kimi and restoring it, through
//! its KAP server. Both can be asked twice, so an answer that got lost is
//! asked for again. Who has a session open is not looked at.
use super::super::driver::{Along, Came, Cannot, SessionRef, WayIn};
use super::{KapDriver, KapOff};
use crate::kap::{self, KapError};

/// Kimi Code's sessions, the command line's and the desktop app's.
pub(in crate::delivery) struct SessionDriver(KapDriver);

impl SessionDriver {
    pub fn new(server: KapDriver) -> Self {
        Self(server)
    }

    fn pass(&self, sessions: &[SessionRef], archived: bool) -> Vec<Came> {
        let Ok(server) = self.0.server() else {
            return vec![Came::NOT_RUNNING; sessions.len()];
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
        Some(WayIn::KimiServer)
    }
    fn along(&self) -> Along {
        match self.0.off() {
            None => Along::Yes,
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
