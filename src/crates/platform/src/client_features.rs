//! What each client can do with Agent HUD, as Settings → Agents lists it:
//! `live` status from its sessions, requests `answer`ed in the HUD, messages
//! between agents (`talk`) and HUD `tools`. Platform knows which clients
//! take messages and HUD tools, so it says; a client split off an agent
//! (`agents::split`) can do what its agent can.
use agent_hud_agents::access::{Access, Use};
use agent_hud_agents::{split, Carries, ALL};
use std::collections::HashMap;

pub fn client_features() -> HashMap<String, Vec<String>> {
    client_features_on(crate::os::OS, Access::BUILT_IN)
}

fn client_features_on(os: agent_hud_agents::Os, access: Access) -> HashMap<String, Vec<String>> {
    let mut features = HashMap::new();
    for agent in ALL {
        let open = |what| access.closed_for_all(agent.id, what).is_none();
        let mut can = Vec::new();
        // Live status comes from its sessions, or from its hooks alone (TRAE,
        // whose conversations are sealed).
        if agent.sessions || agent.hooks.is_some() {
            can.push("live");
        }
        let hooks_ask = agent.hooks.is_some_and(|hooks| hooks.permission.is_some());
        let channel_asks = agent
            .channel
            .is_some_and(|channel| channel.carries.contains(&Carries::Requests));
        // Antigravity's channel is its local service. Requests of sessions
        // the person runs in their own terminal or the desktop app have no
        // other way out, and Agent HUD drives none of its own over ACP.
        let channel_asks = channel_asks && open(Use::LocalService);
        if (hooks_ask || channel_asks) && open(Use::Requests) {
            can.push("answer");
        }
        let no_route = crate::delivery::Provider::parse(agent.id)
            .is_some_and(|provider| crate::delivery::no_route(access, provider));
        if crate::delivery::takes_messages_on(agent.id, os) && open(Use::Messages) && !no_route {
            can.push("talk");
        }
        let tools = match agent.id {
            "claude" => Some(crate::hud_tools::Client::ClaudeCode),
            "trae-cn" => Some(crate::hud_tools::Client::TraeCn),
            id => crate::hud_tools::Client::from_id(id),
        };
        if tools.is_some() {
            can.push("tools");
        }
        for id in split::ids(agent.id) {
            features.insert(id.to_owned(), can.iter().map(|&f| f.to_owned()).collect());
        }
    }
    features
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_hud_agents::access::{Basis, By, Closed};
    use agent_hud_agents::Os;

    #[test]
    fn a_closed_use_is_not_listed() {
        let features = client_features();
        for id in split::ids("antigravity") {
            assert_eq!(features[id], ["live", "tools"], "{id}");
        }
    }

    /// Opening these uses gives Antigravity nothing while the one route to
    /// each, its local service, stays closed.
    #[test]
    fn an_open_use_with_no_route_is_not_listed() {
        static SERVICE: [Closed; 1] = [Closed {
            agent: "antigravity",
            uses: &[Use::LocalService],
            by: &[By::Here, By::Remote, By::Agent],
            basis: Basis::Terms,
            policy: "",
            about: None,
            checked: "",
        }];
        let listed = |access| client_features_on(Os::MacOs, access)["antigravity"].clone();
        assert_eq!(listed(Access::of(&SERVICE)), ["live", "tools"]);
        assert_eq!(listed(Access::OPEN), ["live", "answer", "talk", "tools"]);
    }

    /// The clients split off an agent can do what it can; one that takes
    /// neither requests nor messages only shows its live status.
    #[test]
    fn clients_list_what_they_can_do() {
        let features = client_features();
        assert_eq!(features["claude"], ["live", "answer", "talk", "tools"]);
        assert_eq!(features["claude-desktop"], features["claude"]);
        assert_eq!(features["codex-desktop"], features["codex"]);
        assert!(features["codex"].contains(&"answer".to_owned()));
        assert_eq!(features["grok-cli"], ["live"]);
        assert!(features["trae"].contains(&"live".to_owned()));
    }

    #[test]
    fn talk_matches_os_hook_support_for_every_message_client() {
        let posix_only = [
            "cursor",
            "trae",
            "trae-cn",
            "workbuddy",
            "codebuddy",
            "zcode",
            "qoder",
            "qoder-cn",
            "qoder-work",
            "kimi",
        ];
        // Antigravity too, were its messages not closed
        // (`a_closed_use_is_not_listed`).
        let everywhere = ["claude", "codex", "deepseek", "pi", "opencode"];
        for os in [Os::MacOs, Os::Linux, Os::Windows] {
            let features = client_features_on(os, Access::BUILT_IN);
            let posix_supported = os != Os::Windows;
            for id in posix_only {
                assert_eq!(
                    features[id].contains(&"talk".to_owned()),
                    posix_supported,
                    "{id} on {os:?}"
                );
            }
            for id in everywhere {
                assert!(features[id].contains(&"talk".to_owned()), "{id} on {os:?}");
            }
        }
    }
}
