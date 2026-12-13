//! DeepSeek Harness's driver. Archiving a session in Harness and restoring it
//! are left for Agent HUD's plugin in a running host, and waited for. Nothing
//! found says who has one open.
use super::super::driver::{Along, Came, SessionRef, WayIn};
use super::*;
use crate::deepseek_plugin::{Archived, ARCHIVE_LIFETIME};

/// Past its lifetime, how long a request the plugin took may still run.
const SLACK: Duration = Duration::from_secs(2);

/// Harness's sessions, through the folder its plugin shares with the app.
pub(in crate::delivery) struct SessionDriver(Plugin);

impl SessionDriver {
    pub fn new(channel: DeepSeekChannel) -> Self {
        Self(channel.0)
    }

    fn pass(&self, sessions: &[SessionRef], archived: bool) -> Vec<Came> {
        let now = SystemTime::now();
        let asked = sessions
            .iter()
            .map(|session| {
                let session = bare(&session.id);
                let host = self.0.archiving_host(session, now)?;
                let id = uuid::Uuid::new_v4().simple().to_string();
                let left = self.0.ask_archive(host, &id, session, archived, now);
                left.ok().map(|()| (host, id))
            })
            .collect::<Vec<_>>();
        let deadline = Instant::now() + ARCHIVE_LIFETIME + SLACK;
        asked
            .into_iter()
            .map(|asked| {
                // No host runs, or it runs a plugin from before this one.
                let Some((host, id)) = asked else {
                    return Came::NOT_RUNNING;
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
                    Some(Archived::Done) => Came::Done,
                    Some(Archived::Refused) => Came::REFUSED,
                    Some(Archived::Active) => Came::IN_USE,
                    None => Came::NO_ANSWER,
                }
            })
            .collect()
    }
}

impl crate::delivery::driver::SessionDriver for SessionDriver {
    fn way_in(&self) -> Option<WayIn> {
        Some(WayIn::HarnessPlugin)
    }
    /// With the plugin in Harness, once a host runs one new enough.
    fn along(&self) -> Along {
        if !self.0.prepared() {
            Along::NeedsPlugin
        } else if self.0.archiving_host("", SystemTime::now()).is_none() {
            Along::WhenRunning
        } else {
            Along::Yes
        }
    }
    fn archive(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.pass(sessions, true)
    }
    fn restore(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.pass(sessions, false)
    }
}
