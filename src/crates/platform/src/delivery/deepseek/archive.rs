//! Archiving a Harness session in Harness, and restoring it: left for Agent
//! HUD's plugin in a running host, and waited for.
use super::*;
use crate::deepseek_plugin::{Archived, ARCHIVE_LIFETIME};
use crate::delivery::Passed;

/// Past its lifetime, how long a request the plugin took may still run.
const SLACK: Duration = Duration::from_secs(2);

impl DeepSeekChannel {
    /// Whether the plugin is installed.
    pub(in crate::delivery) fn archives(&self) -> bool {
        self.0.prepared()
    }

    pub(in crate::delivery) fn pass_archived(
        &self,
        sessions: &[String],
        archived: bool,
    ) -> Vec<Passed> {
        let now = SystemTime::now();
        let asked = sessions
            .iter()
            .map(|session| {
                let host = self.0.archiving_host(bare(session), now)?;
                let id = uuid::Uuid::new_v4().simple().to_string();
                let left = self.0.ask_archive(host, &id, bare(session), archived, now);
                left.ok().map(|()| (host, id))
            })
            .collect::<Vec<_>>();
        let deadline = Instant::now() + ARCHIVE_LIFETIME + SLACK;
        asked
            .into_iter()
            .map(|asked| {
                // No host runs, or it runs a plugin from before this one.
                let Some((host, id)) = asked else {
                    return Passed::Later;
                };
                let outcome = loop {
                    let outcome = self.0.archive_outcome(host, &id);
                    if outcome.is_some() || Instant::now() >= deadline {
                        break outcome;
                    }
                    std::thread::sleep(POLL);
                };
                self.0.drop_archive(host, &id);
                match outcome {
                    Some(Archived::Done) => Passed::Done,
                    Some(Archived::Refused) => Passed::Refused,
                    Some(Archived::Active) | None => Passed::Later,
                }
            })
            .collect()
    }
}
