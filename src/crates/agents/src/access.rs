//! The uses of an agent Agent HUD has closed. The code behind a closed use
//! and its tests stay, but nothing runs it: no setting, phone or agent opens
//! one, only a new version of Agent HUD. Whether a use works at all is a
//! separate question: the operating systems a channel runs on (`PerOs`) and
//! what each client can do with a message (`Provider::abilities`).

/// One thing Agent HUD does with an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// Words into its sessions, whoever sends them, and stopping a turn.
    Messages,
    /// New sessions, by any route.
    Starts,
    /// The list of models it offers.
    Models,
    /// Answering its permission requests, in the HUD or on a phone.
    Requests,
    /// Reading its quota by running its command line.
    QuotaCommand,
    /// Its own local service, finding it on this computer included.
    LocalService,
    /// The file it keeps its sign-in in, even for the account's name alone:
    /// the file holds its tokens too.
    SavedSignIn,
    /// Its desktop app's debugging port, which takes the app to a session.
    DebugPort,
}

/// The uses closed for one agent, and what that rests on.
#[derive(Debug)]
pub struct Closed {
    pub agent: &'static str,
    pub uses: &'static [Use],
    /// The vendor's own words.
    pub policy: &'static str,
    /// What Agent HUD says about the change.
    pub about: &'static str,
    /// The day the vendor's words were last read.
    pub checked: &'static str,
}

static CLOSED: [Closed; 1] = [Closed {
    agent: crate::antigravity::AGENT.id,
    uses: &[
        Use::Messages,
        Use::Starts,
        Use::Models,
        Use::Requests,
        Use::QuotaCommand,
        Use::LocalService,
        Use::SavedSignIn,
        Use::DebugPort,
    ],
    policy: "https://antigravity.google/terms",
    about: "https://github.com/jazzenchen/agent-hud-open/issues/214",
    checked: "2026-11-30",
}];

/// Which uses are closed.
#[derive(Clone, Copy, Debug)]
pub struct Access(&'static [Closed]);

impl Access {
    /// What Agent HUD runs with.
    pub const BUILT_IN: Self = Self(&CLOSED);
    /// Nothing closed, for the tests of the code behind a closed use.
    pub const OPEN: Self = Self(&[]);

    /// These closed, for tests.
    #[cfg(test)]
    pub(crate) const fn of(closed: &'static [Closed]) -> Self {
        Self(closed)
    }

    /// Why `agent` is closed for `what`; none while it is open.
    pub fn closed(self, agent: &str, what: Use) -> Option<&'static Closed> {
        self.0
            .iter()
            .find(|closed| closed.agent == agent && closed.uses.contains(&what))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USES: [Use; 8] = [
        Use::Messages,
        Use::Starts,
        Use::Models,
        Use::Requests,
        Use::QuotaCommand,
        Use::LocalService,
        Use::SavedSignIn,
        Use::DebugPort,
    ];

    #[test]
    fn antigravity_alone_is_closed_and_for_every_use() {
        for agent in crate::ALL {
            for what in USES {
                assert_eq!(
                    Access::BUILT_IN.closed(agent.id, what).is_some(),
                    agent.id == "antigravity",
                    "{} {what:?}",
                    agent.id
                );
                assert!(Access::OPEN.closed(agent.id, what).is_none());
            }
        }
    }

    #[test]
    fn every_closed_agent_says_what_it_rests_on() {
        for closed in &CLOSED {
            assert!(!closed.uses.is_empty(), "{}", closed.agent);
            assert!(closed.policy.starts_with("https://"), "{}", closed.agent);
            assert!(closed.about.starts_with("https://"), "{}", closed.agent);
            assert!(
                chrono::NaiveDate::parse_from_str(closed.checked, "%Y-%m-%d").is_ok(),
                "{}",
                closed.agent
            );
        }
    }
}
