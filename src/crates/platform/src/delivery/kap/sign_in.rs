//! Kimi Code's sign-in, renewed by Kimi Code itself (`agents::kimi::sign_in`):
//! its server reads the account's usage, for which it renews the sign-in
//! first.
//!
//! Tried on 2026-12-14 (2.9.1) with a sign-in 17 s past its end: the server
//! was ready in about a second and answered with the usage; the file had a new
//! token for 15 minutes, its mode unchanged, and the server was gone after.
use super::super::starts::StartConfig;
use super::{errand, KapDriver};
use crate::kap::KapError;
use std::path::Path;

impl KapDriver {
    pub(crate) fn renew_account(&self, home: &Path, start: bool) -> Result<(), KapError> {
        let config = start.then(|| StartConfig::find(home));
        let program = config
            .as_ref()
            .and_then(|c| c.program(agent_hud_agents::kimi::process::PROGRAM));
        self.renew_sign_in(config.as_ref().zip(program.as_deref()))
    }

    /// Through the server the person runs; where none does, through one
    /// started with `start`, Kimi Code's command line, if any.
    fn renew_sign_in(&self, start: Option<(&StartConfig, &Path)>) -> Result<(), KapError> {
        match (self.server(), start) {
            (Ok(server), _) => server.renew_sign_in(),
            (Err(KapError::NotRunning), Some((config, program))) => {
                let (server, _errand) =
                    errand::start(config, program).map_err(|_| KapError::NotRunning)?;
                server.renew_sign_in()
            }
            (Err(error), _) => Err(error),
        }
    }
}

#[cfg(unix)]
#[cfg(test)]
#[path = "sign_in_tests_unix.rs"]
mod tests;
