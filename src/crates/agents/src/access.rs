//! The uses of an agent Agent HUD has closed, and for whom. The code behind a
//! closed use and its tests stay, but nothing runs it. Some rules are opened
//! by a route the person turned on by hand, having agreed to its notice
//! (`Closed::opened_by`, `route`); no phone, agent or other setting opens
//! one, and the rest only a new version of Agent HUD. Whether a use works at
//! all is a separate question: the operating systems a channel runs on
//! (`PerOs`) and what each client can do with a message
//! (`Provider::abilities`).
//!
//! A rule covers a whole agent, all its clients and sessions not known to be
//! any one client's. Editions with ids of their own (`trae`, `trae-cn`) are
//! separate agents.
use serde::{Deserialize, Serialize};

pub mod route;
pub use route::Route;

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
    /// Words into its sessions, and stopping a turn where the route that
    /// carries them can (`Operation::Interrupt`).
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
    /// Running its command line, for a start or its models.
    CommandLine,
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
    /// Agent HUD deliberately supports only local manual input for this integration.
    LocalOnly,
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
    /// The routes that open it, each once the person turned it on
    /// (`route`); none where only a new version does.
    pub opened_by: &'static [&'static Route],
    /// The vendor's own words, or the report of the fault.
    pub policy: &'static str,
    /// What Agent HUD says about the change, where it has a public page.
    pub about: Option<&'static str>,
    /// The day the vendor's words were last read.
    pub checked: &'static str,
}

/// Why a use is closed now, which decides how Agent HUD words it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Closed by Agent HUD, whatever the person does here.
    Rule(Basis),
    /// Off until the person turns on one of the routes that open it.
    Off,
    /// The route the person turned on is none of those that open it.
    NotOn(&'static Route),
}

static CLOSED: [Closed; 7] = [
    // This integration only continues sessions for a local person.
    Closed {
        agent: crate::minimax_code::AGENT.id,
        uses: &[Use::Messages, Use::Wake, Use::Starts],
        by: &[By::Remote, By::Agent],
        basis: Basis::LocalOnly,
        opened_by: &[],
        policy: "https://github.com/MiniMax-AI/minimax-code#programmatic-surfaces-cli-sdks-and-acp",
        about: None,
        checked: "2026-12-24",
    },
    // Google's terms, as revised on 2026-12-01, forbid using its credentials
    // outside its own programs, even for the account's name alone, and its
    // app's debugging port is no supported interface. No route opens these.
    Closed {
        agent: crate::antigravity::AGENT.id,
        uses: &[Use::SavedSignIn, Use::DebugPort],
        by: ANYONE,
        basis: Basis::Terms,
        opened_by: &[],
        policy: "https://antigravity.google/terms",
        about: Some("https://github.com/jazzenchen/agent-hud-open/issues/214"),
        checked: "2026-12-01",
    },
    // Google's support says never to call its language server. Archiving a
    // conversation is none of these uses: its app documents a service there
    // for "scripts, plugins, and automations", and the person, who reads
    // which way it goes, chooses it with each click (owner, 2026-12-13).
    Closed {
        agent: crate::antigravity::AGENT.id,
        uses: &[Use::LocalService],
        by: ANYONE,
        basis: Basis::Terms,
        opened_by: &[&crate::antigravity::routes::LANGUAGE_SERVER],
        policy: "https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602",
        about: Some("https://github.com/jazzenchen/agent-hud-open/issues/214"),
        checked: "2026-12-01",
    },
    // Messages and permission requests, on each route by its own means: the
    // language server's for every session it has, and `agy acp` for those
    // Agent HUD started with it, which it keeps in a data folder of its own
    // (`antigravity::acp`). Stopping a turn is the language server's alone.
    Closed {
        agent: crate::antigravity::AGENT.id,
        uses: &[Use::Messages, Use::Requests],
        by: ANYONE,
        basis: Basis::Terms,
        opened_by: &[
            &crate::antigravity::routes::AGY,
            &crate::antigravity::routes::LANGUAGE_SERVER,
        ],
        policy: "https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602",
        about: Some("https://github.com/jazzenchen/agent-hud-open/issues/214"),
        checked: "2026-12-05",
    },
    // The terms allow running `agy`, but one that starts resumes
    // conversations another live one is running in the same data folder:
    // every `agy` from 1.5.17 to 1.5.22, `/usage` and `models` included,
    // and from 1.5.24 on its servers alone, `agy acp` among them. No hook
    // can stop the live one from calling its model again
    // (`src/tooling/antigravity-takeover` reproduces it without an
    // account). So `agy` runs on its own route alone, whose notice says so:
    // the language server's route never starts one.
    Closed {
        agent: crate::antigravity::AGENT.id,
        uses: &[Use::CommandLine, Use::QuotaCommand],
        by: ANYONE,
        basis: Basis::Fault,
        opened_by: &[&crate::antigravity::routes::AGY],
        policy: "https://github.com/google-antigravity/antigravity-cli/issues/1884",
        about: Some("https://github.com/jazzenchen/agent-hud-open/issues/214"),
        checked: "2026-12-05",
    },
    // Built on both routes, each by its own means above.
    Closed {
        agent: crate::antigravity::AGENT.id,
        uses: &[Use::Starts, Use::Models],
        by: ANYONE,
        basis: Basis::Fault,
        opened_by: &[
            &crate::antigravity::routes::AGY,
            &crate::antigravity::routes::LANGUAGE_SERVER,
        ],
        policy: "https://github.com/google-antigravity/antigravity-cli/issues/1884",
        about: Some("https://github.com/jazzenchen/agent-hud-open/issues/214"),
        checked: "2026-12-01",
    },
    // Kimi documents its KAP server for other agents, and its community
    // guidelines keep subscriptions for personal interactive use without
    // saying whether that covers turns another agent starts. So waking and
    // starting are the person's choice, through that server alone (its route
    // and notice): Kimi's ACP server opens nothing. Its stop hook still hands
    // messages over when a turn ends.
    Closed {
        agent: crate::kimi::AGENT.id,
        uses: &[Use::Wake, Use::Starts],
        by: &[By::Agent],
        basis: Basis::Unclear,
        opened_by: &[&crate::kimi::kap::KAP],
        policy: crate::kimi::kap::GUIDELINES,
        about: None,
        checked: "2026-12-03",
    },
];

/// Which uses are closed.
#[derive(Clone, Copy, Debug)]
pub struct Access {
    rules: &'static [Closed],
    on: On,
}

/// The routes turned on.
#[derive(Clone, Copy, Debug)]
enum On {
    /// As the settings say at each check.
    Saved,
    /// These, for tests.
    These([Option<&'static Route>; 2]),
}

impl Access {
    /// What Agent HUD runs with: its rules, and the routes the person has
    /// turned on at the time of each check.
    pub const BUILT_IN: Self = Self {
        rules: &CLOSED,
        on: On::Saved,
    };
    /// Nothing closed, for the tests of the code behind a closed use.
    pub const OPEN: Self = Self::of(&[]);

    /// These closed and no route on, for tests.
    pub const fn of(rules: &'static [Closed]) -> Self {
        Self {
            rules,
            on: On::These([None, None]),
        }
    }

    /// Agent HUD's own rules with this route on, or none, whatever the
    /// settings say, for tests.
    pub const fn with_route(route: Option<&'static Route>) -> Self {
        Self {
            rules: &CLOSED,
            on: On::These([route, None]),
        }
    }

    /// Agent HUD's own rules with both of these routes on, for tests.
    pub const fn with_routes(first: &'static Route, second: &'static Route) -> Self {
        Self {
            rules: &CLOSED,
            on: On::These([Some(first), Some(second)]),
        }
    }

    /// The routes turned on for `agent`, in the order Settings offers them.
    pub fn routes(self, agent: &str) -> Vec<&'static Route> {
        match self.on {
            On::Saved => route::on(agent),
            On::These(routes) => {
                let of = routes.into_iter().flatten();
                of.filter(|route| route.agent == agent).collect()
            }
        }
    }

    /// The first route turned on for `agent`: the one a sentence names.
    pub fn route(self, agent: &str) -> Option<&'static Route> {
        self.routes(agent).into_iter().next()
    }

    /// Why `rule` closes what it does now.
    pub fn why(self, rule: &Closed) -> Why {
        if rule.opened_by.is_empty() {
            return Why::Rule(rule.basis);
        }
        // None of the routes that are on opens it: the first is named.
        self.route(rule.agent).map_or(Why::Off, Why::NotOn)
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
        self.rules.iter().filter(move |rule| {
            rule.agent == agent
                && (rule.uses.contains(&what)
                    || (what == Use::Wake && rule.uses.contains(&Use::Messages)))
                && !self.opened(rule)
        })
    }

    fn opened(self, rule: &Closed) -> bool {
        !rule.opened_by.is_empty()
            && self
                .routes(rule.agent)
                .iter()
                .any(|on| rule.opened_by.contains(on))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USES: [Use; 10] = [
        Use::Messages,
        Use::Wake,
        Use::Starts,
        Use::Models,
        Use::Requests,
        Use::CommandLine,
        Use::QuotaCommand,
        Use::LocalService,
        Use::SavedSignIn,
        Use::DebugPort,
    ];

    /// Each route opens its own uses and no other, for everyone; neither
    /// opens another agent's rule.
    #[test]
    fn a_route_opens_its_own_uses_alone() {
        use crate::antigravity::routes::{AGY, LANGUAGE_SERVER};
        let open = |access: Access| {
            let mut open = Vec::new();
            for what in USES {
                let all = ANYONE
                    .iter()
                    .all(|by| access.closed("antigravity", what, *by).is_none());
                let closed = access.closed_for_all("antigravity", what);
                assert_eq!(closed.is_none(), all, "{what:?}");
                open.extend(all.then_some(what));
                if let Some(rule) = closed {
                    let why = match (rule.opened_by.is_empty(), access.route("antigravity")) {
                        (true, _) => Why::Rule(Basis::Terms),
                        (false, None) => Why::Off,
                        (false, Some(route)) => Why::NotOn(route),
                    };
                    assert_eq!(access.why(rule), why, "{what:?}");
                }
            }
            open
        };
        assert_eq!(open(Access::with_route(None)), []);
        assert_eq!(
            open(Access::with_route(Some(&AGY))),
            [
                Use::Messages,
                Use::Wake,
                Use::Starts,
                Use::Models,
                Use::Requests,
                Use::CommandLine,
                Use::QuotaCommand
            ]
        );
        assert_eq!(
            open(Access::with_route(Some(&LANGUAGE_SERVER))),
            [
                Use::Messages,
                Use::Wake,
                Use::Starts,
                Use::Models,
                Use::Requests,
                Use::LocalService
            ]
        );
        let kimi = Access::with_route(Some(&AGY));
        assert!(kimi.closed("kimi", Use::Starts, By::Agent).is_some());
        assert_eq!(kimi.route("kimi"), None);
        // Kimi Code's KAP server opens its wakes and starts, and nothing of
        // Antigravity's.
        let kap = Access::with_route(Some(&crate::kimi::kap::KAP));
        for what in USES {
            assert!(kap.closed("kimi", what, By::Agent).is_none(), "{what:?}");
        }
        assert_eq!(open(kap), []);
        let rule = Access::BUILT_IN
            .closed("kimi", Use::Wake, By::Agent)
            .unwrap();
        assert_eq!(Access::with_route(None).why(rule), Why::Off);
    }

    #[test]
    fn antigravity_is_closed_for_everyone_and_kimi_wakes_and_starts_for_agents() {
        for agent in crate::ALL {
            for what in USES {
                let antigravity = agent.id == "antigravity";
                let kimi = agent.id == "kimi" && matches!(what, Use::Wake | Use::Starts);
                let minimax = agent.id == "minimax-code"
                    && matches!(what, Use::Messages | Use::Wake | Use::Starts);
                let closed = |by| Access::BUILT_IN.closed(agent.id, what, by).is_some();
                let case = format!("{} {what:?}", agent.id);
                assert_eq!(closed(By::Agent), antigravity || kimi || minimax, "{case}");
                assert_eq!(closed(By::Here), antigravity, "{case}");
                assert_eq!(closed(By::Remote), antigravity || minimax, "{case}");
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
                opened_by: &[],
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
                opened_by: &[],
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
            // A route opens its own agent's rules alone.
            for route in rule.opened_by {
                assert_eq!(route.agent, rule.agent, "{}", route.id);
                assert!(route::ROUTES.contains(route), "{}", route.id);
            }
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
