//! The uses of an agent Agent HUD has closed, and for whom. The code behind a
//! closed use and its tests stay, but nothing runs it: no setting, phone or
//! agent opens one, only a new version of Agent HUD. Whether a use works at
//! all is a separate question: the operating systems a channel runs on
//! (`PerOs`) and what each client can do with a message
//! (`Provider::abilities`).
//!
//! A rule covers a whole agent, all its clients and sessions not known to be
//! any one client's. Editions with ids of their own (`trae`, `trae-cn`) are
//! separate agents.
use serde::{Deserialize, Serialize};

/// Who asks for a use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum By {
    /// The person, on this computer.
    Here,
    /// The person, from a phone or the web.
    Remote,
    /// An agent, which Agent HUD's own follow-up to its message counts as.
    /// So does whatever does not say.
    #[default]
    Agent,
}

/// Everyone.
const ANYONE: &[By] = &[By::Here, By::Remote, By::Agent];

/// One thing Agent HUD does with an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// Words into its sessions, and stopping a turn.
    Messages,
    /// Words that start a turn in an idle session, where the client has
    /// another route for them when a turn ends: that one stays open. A client
    /// whose one route does both closes `Messages`, which closes this too.
    Wake,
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

/// What a rule rests on, which decides how Agent HUD words it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    /// The vendor's terms, or its answers about them.
    Terms,
    /// Its terms limit automated use and its documents do not say whether
    /// this is allowed: Agent HUD's own choice, not the vendor's rule.
    Unclear,
    /// A fault in the vendor's own program makes this unsafe for the person's
    /// work, though its terms allow it: closed until the vendor fixes it.
    Fault,
}

/// The uses closed for one agent, for whom, and what that rests on.
#[derive(Debug)]
pub struct Closed {
    pub agent: &'static str,
    pub uses: &'static [Use],
    pub by: &'static [By],
    pub basis: Basis,
    /// The vendor's own words.
    pub policy: &'static str,
    /// What Agent HUD says about the change, where it has a public page.
    pub about: Option<&'static str>,
    /// The day the vendor's words were last read.
    pub checked: &'static str,
}

static CLOSED: [Closed; 3] = [
    // Google's terms, as revised on 2026-12-01, allow its unmodified harness
    // through its supported interfaces alone. These three are none of them:
    // its internal service, its credentials, and its app's debugging port.
    Closed {
        agent: crate::antigravity::AGENT.id,
        uses: &[Use::LocalService, Use::SavedSignIn, Use::DebugPort],
        by: ANYONE,
        basis: Basis::Terms,
        policy: "https://antigravity.google/terms",
        about: Some("https://github.com/jazzenchen/agent-hud-open/issues/214"),
        checked: "2026-12-01",
    },
    // The same terms allow these through `agy -p`, `agy acp` and `agy
    // models`, and the code for them is here. They stay closed because any
    // `agy` that starts (1.5.17 to 1.5.21 at least) resumes conversations
    // another live `agy` is running, `/usage` and `models` included, and no
    // hook can stop the live one from calling its model again
    // (`src/tooling/antigravity-takeover` reproduces it without an account).
    // Open them when a version of `agy` passes that reproduction, and refuse
    // older ones.
    Closed {
        agent: crate::antigravity::AGENT.id,
        uses: &[
            Use::Messages,
            Use::Starts,
            Use::Models,
            Use::Requests,
            Use::QuotaCommand,
        ],
        by: ANYONE,
        basis: Basis::Fault,
        policy: "https://github.com/google-antigravity/antigravity-cli/issues/1884",
        about: Some("https://github.com/jazzenchen/agent-hud-open/issues/214"),
        checked: "2026-12-01",
    },
    // Its stop hook still hands messages over when a turn ends.
    Closed {
        agent: crate::kimi::AGENT.id,
        uses: &[Use::Wake, Use::Starts],
        by: &[By::Agent],
        basis: Basis::Unclear,
        policy: "https://www.kimi.com/code/docs/en/kimi-code/community-guidelines.html",
        about: None,
        checked: "2026-11-30",
    },
];

/// Which uses are closed.
#[derive(Clone, Copy, Debug)]
pub struct Access(&'static [Closed]);

impl Access {
    /// What Agent HUD runs with.
    pub const BUILT_IN: Self = Self(&CLOSED);
    /// Nothing closed, for the tests of the code behind a closed use.
    pub const OPEN: Self = Self(&[]);

    /// These closed, for tests.
    pub const fn of(closed: &'static [Closed]) -> Self {
        Self(closed)
    }

    /// The rule that closes `what` with `agent` when `by` asks; none while it
    /// is open.
    pub fn closed(self, agent: &str, what: Use, by: By) -> Option<&'static Closed> {
        self.rules(agent, what).find(|rule| rule.by.contains(&by))
    }

    /// A rule that closes `what` with `agent`, where it is closed whoever asks,
    /// by one rule or several; also for what nobody asks for (finding a
    /// service, reading a quota).
    pub fn closed_for_all(self, agent: &str, what: Use) -> Option<&'static Closed> {
        let mut rules = ANYONE.iter().map(|by| self.closed(agent, what, *by));
        let first = rules.next()??;
        rules.all(|rule| rule.is_some()).then_some(first)
    }

    fn rules(self, agent: &str, what: Use) -> impl Iterator<Item = &'static Closed> + '_ {
        let Self(rules) = self;
        rules.iter().filter(move |rule| {
            rule.agent == agent
                && (rule.uses.contains(&what)
                    || (what == Use::Wake && rule.uses.contains(&Use::Messages)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USES: [Use; 9] = [
        Use::Messages,
        Use::Wake,
        Use::Starts,
        Use::Models,
        Use::Requests,
        Use::QuotaCommand,
        Use::LocalService,
        Use::SavedSignIn,
        Use::DebugPort,
    ];

    #[test]
    fn antigravity_is_closed_for_everyone_and_kimi_wakes_and_starts_for_agents() {
        for agent in crate::ALL {
            for what in USES {
                let antigravity = agent.id == "antigravity";
                let kimi = agent.id == "kimi" && matches!(what, Use::Wake | Use::Starts);
                let closed = |by| Access::BUILT_IN.closed(agent.id, what, by).is_some();
                let case = format!("{} {what:?}", agent.id);
                assert_eq!(closed(By::Agent), antigravity || kimi, "{case}");
                assert_eq!(closed(By::Here), antigravity, "{case}");
                assert_eq!(closed(By::Remote), antigravity, "{case}");
                assert_eq!(
                    Access::BUILT_IN.closed_for_all(agent.id, what).is_some(),
                    antigravity,
                    "{case}"
                );
                for by in ANYONE {
                    assert!(Access::OPEN.closed(agent.id, what, *by).is_none());
                }
            }
        }
    }

    #[test]
    fn what_does_not_say_who_asks_counts_as_an_agent() {
        assert_eq!(By::default(), By::Agent);
        for (by, name) in [
            (By::Here, "here"),
            (By::Remote, "remote"),
            (By::Agent, "agent"),
        ] {
            assert_eq!(serde_json::to_value(by).unwrap(), name);
        }
    }

    #[test]
    fn closing_messages_closes_waking_and_not_the_other_way_round() {
        static MESSAGES: [Closed; 1] = [rule(&[Use::Messages])];
        static WAKE: [Closed; 1] = [rule(&[Use::Wake])];
        const fn rule(uses: &'static [Use]) -> Closed {
            Closed {
                agent: "kimi",
                uses,
                by: ANYONE,
                basis: Basis::Terms,
                policy: "",
                about: None,
                checked: "",
            }
        }
        let closed = |rules, what| Access::of(rules).closed("kimi", what, By::Here).is_some();
        assert!(closed(&MESSAGES, Use::Messages) && closed(&MESSAGES, Use::Wake));
        assert!(closed(&WAKE, Use::Wake) && !closed(&WAKE, Use::Messages));
    }

    #[test]
    fn rules_that_together_cover_everyone_close_a_use_for_all() {
        const fn rule(by: &'static [By]) -> Closed {
            Closed {
                agent: "kimi",
                uses: &[Use::Starts],
                by,
                basis: Basis::Terms,
                policy: "",
                about: None,
                checked: "",
            }
        }
        static PART: [Closed; 2] = [rule(&[By::Agent]), rule(&[By::Remote])];
        static ALL: [Closed; 2] = [rule(&[By::Agent]), rule(&[By::Here, By::Remote])];
        let closed = |rules| Access::of(rules).closed_for_all("kimi", Use::Starts);
        assert!(closed(&PART).is_none());
        assert!(closed(&ALL).is_some());
    }

    #[test]
    fn every_rule_says_what_it_rests_on() {
        for rule in &CLOSED {
            assert!(
                !rule.uses.is_empty() && !rule.by.is_empty(),
                "{}",
                rule.agent
            );
            assert!(rule.policy.starts_with("https://"), "{}", rule.agent);
            assert!(
                rule.about.is_none_or(|about| about.starts_with("https://")),
                "{}",
                rule.agent
            );
            assert!(
                chrono::NaiveDate::parse_from_str(rule.checked, "%Y-%m-%d").is_ok(),
                "{}",
                rule.agent
            );
            // The words for a use that is only unclear speak of these two.
            if rule.basis == Basis::Unclear {
                assert!(
                    rule.uses
                        .iter()
                        .all(|what| matches!(what, Use::Wake | Use::Starts)),
                    "{}",
                    rule.agent
                );
            }
        }
    }
}
