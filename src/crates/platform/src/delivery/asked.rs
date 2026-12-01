//! Who asks for a send or a start, and the agent it is for, as the access
//! rules read them (`agents::access`).
use super::*;

/// Who asks, and the agent the session belongs to, by its source's own id
/// (`trae-cn`): `Provider::parse` takes some agents as one client. Agent HUD's
/// entry points say both, never a tool's arguments. Left out, an agent asks,
/// and the rules are read for every agent the client stands for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Asked<'a> {
    pub by: By,
    pub agent: Option<&'a str>,
}

/// The agents taken as `provider`: TRAE and TRAE CN as one, for example.
fn agents(provider: Provider) -> impl Iterator<Item = &'static str> {
    agent_hud_agents::ALL
        .iter()
        .map(|agent| agent.id)
        .filter(move |id| Provider::parse(id) == Some(provider))
}

/// The agent `session`'s own id starts with, where it names one (`trae-cn:…`).
pub(super) fn session_agent(provider: Provider, session: &str) -> Option<&str> {
    let (agent, _) = session.split_once(':')?;
    (Provider::parse(agent) == Some(provider)).then_some(agent)
}

/// The rule that closes `what` with `provider` for `asked`. Where the agent
/// is not known, a rule for any agent the client stands for closes it.
pub fn closed(
    access: Access,
    provider: Provider,
    what: Use,
    asked: Asked<'_>,
) -> Option<&'static Closed> {
    match asked
        .agent
        .filter(|id| Provider::parse(id) == Some(provider))
    {
        Some(agent) => access.closed(agent, what, asked.by),
        None => agents(provider).find_map(|agent| access.closed(agent, what, asked.by)),
    }
}

/// The rule that closes `what` for everyone in `session`.
pub(super) fn closed_for_all(
    access: Access,
    provider: Provider,
    session: &str,
    what: Use,
) -> Option<&'static Closed> {
    match session_agent(provider, session) {
        Some(agent) => access.closed_for_all(agent, what),
        None => agents(provider).find_map(|agent| access.closed_for_all(agent, what)),
    }
}

/// The rule that closes `what` for everyone, with every agent `provider`
/// stands for: while one of them is open, the client still takes it.
pub(super) fn closed_entirely(
    access: Access,
    provider: Provider,
    what: Use,
) -> Option<&'static Closed> {
    let mut rules = agents(provider).map(|agent| access.closed_for_all(agent, what));
    let first = rules.next()??;
    rules.all(|rule| rule.is_some()).then_some(first)
}

/// Refuses `what` with `provider` while Agent HUD has closed it for `asked`.
pub(super) fn check_open(
    access: Access,
    provider: Provider,
    what: Use,
    asked: Asked<'_>,
) -> Result<()> {
    match closed(access, provider, what, asked) {
        Some(rule) => Err(Failure::Unsupported(closed_notice(rule))),
        None => Ok(()),
    }
}

/// Whether the one route there is code for into `provider`'s sessions is
/// closed, whatever the rules for `Use::Messages` say. Antigravity's is its
/// local service: its ACP server is driven nowhere, for the reason
/// `agents::antigravity::acp` gives.
pub fn no_route(access: Access, provider: Provider) -> bool {
    let agent = agent_hud_agents::antigravity::AGENT.id;
    provider == Provider::Antigravity && access.closed_for_all(agent, Use::LocalService).is_some()
}

/// Refuses a send or an interrupt to a client with no route (`no_route`).
pub(super) fn check_route(access: Access, provider: Provider) -> Result<()> {
    match no_route(access, provider) {
        true => Err(Failure::Unsupported(no_route_notice())),
        false => Ok(()),
    }
}

pub(super) fn no_route_notice() -> String {
    format!(
        "Agent HUD has no safe way into Antigravity's sessions. {} Its desktop app's conversations cannot be opened over ACP at all",
        agent_hud_agents::antigravity::acp::WHY_NOT
    )
}

pub(super) fn closed_notice(rule: &Closed) -> String {
    match rule.basis {
        Basis::Terms => format!(
            "Agent HUD has paused this because of {}'s terms",
            rule.agent
        ),
        Basis::Unclear => format!("Agent HUD has turned this off for {} for now", rule.agent),
        Basis::Fault => format!(
            "Agent HUD has paused this until a fault in {}'s own program is fixed",
            rule.agent
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One edition closed for agents, its sibling open.
    static ONE_EDITION: [Closed; 1] = [Closed {
        agent: "trae-cn",
        uses: &[Use::Messages],
        by: &[By::Agent],
        basis: Basis::Terms,
        policy: "",
        about: None,
        checked: "",
    }];

    #[test]
    fn every_agent_is_read_under_its_own_id() {
        assert_eq!(
            agents(Provider::Trae).collect::<Vec<_>>(),
            ["trae", "trae-cn"]
        );
        for provider in Provider::ALL {
            assert!(
                agents(provider).any(|agent| agent == provider.as_str()),
                "{provider:?}"
            );
        }
        for (session, agent) in [
            ("trae-cn:a", Some("trae-cn")),
            ("trae:a", Some("trae")),
            ("a", None),
            ("kimi:session_a:main", None),
        ] {
            assert_eq!(session_agent(Provider::Trae, session), agent, "{session}");
        }
    }

    #[test]
    fn closing_one_edition_leaves_the_other_open_and_an_unknown_one_closed() {
        let access = Access::of(&ONE_EDITION);
        let rule = |agent, by| {
            closed(access, Provider::Trae, Use::Messages, Asked { by, agent }).is_some()
        };
        assert!(rule(Some("trae-cn"), By::Agent));
        assert!(!rule(Some("trae"), By::Agent));
        assert!(rule(None, By::Agent), "not known which edition");
        assert!(rule(Some("codex"), By::Agent), "not one of its agents");
        assert!(!rule(Some("trae-cn"), By::Here));
        assert!(!rule(Some("trae-cn"), By::Remote));
        // Who asks and for which agent, both left out.
        let nothing_said = Asked::default();
        assert!(closed(access, Provider::Trae, Use::Messages, nothing_said).is_some());
        assert!(closed(access, Provider::Trae, Use::Wake, nothing_said).is_some());
        assert!(closed(access, Provider::Trae, Use::Starts, nothing_said).is_none());
    }

    #[test]
    fn a_client_is_closed_entirely_only_with_all_its_agents() {
        let built_in = Access::BUILT_IN;
        assert!(closed_entirely(built_in, Provider::Antigravity, Use::Messages).is_some());
        assert!(closed_entirely(built_in, Provider::Trae, Use::Messages).is_none());
        // For agents alone: the person still may.
        assert!(closed_entirely(built_in, Provider::Kimi, Use::Starts).is_none());
        let one = Access::of(&ONE_EDITION);
        assert!(closed_for_all(one, Provider::Trae, "trae-cn:a", Use::Messages).is_none());
    }
}
