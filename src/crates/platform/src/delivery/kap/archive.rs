//! Archiving a Kimi Code session in Kimi, and restoring it, through its KAP
//! server: both can be asked twice, so an answer that got lost is asked for
//! again.
use super::KapDriver;
use crate::delivery::Passed;
use crate::kap;

impl KapDriver {
    pub(in crate::delivery) fn pass_archived(
        &self,
        sessions: &[String],
        archived: bool,
    ) -> Vec<Passed> {
        let Ok(server) = self.server() else {
            return vec![Passed::Later; sessions.len()];
        };
        sessions
            .iter()
            .map(
                |session| match server.archive(kap::server_session(session), archived) {
                    Ok(true) => Passed::Done,
                    Ok(false) => Passed::Refused,
                    Err(_) => Passed::Later,
                },
            )
            .collect()
    }
}
