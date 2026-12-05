//! What each client can do with Agent HUD, as Settings → Agents lists it:
//! `live` status from its sessions, requests `answer`ed in the HUD, messages
//! between agents (`talk`) and HUD `tools`. Platform knows which clients
//! take messages and HUD tools, so it says; a client split off an agent
//! (`agents::split`) can do what its agent can.
use agent_hud_agents::access::{Access, Use, Why};
use agent_hud_agents::{split, Carries, ALL};
use std::collections::HashMap;

/// What each client can do now, by its id.
pub fn client_features() -> HashMap<String, Vec<String>> {
    features_on(crate::os::OS, Access::BUILT_IN)
        .map(|(id, features)| (id, features.can))
        .collect()
}

/// What each client could do and Agent HUD has closed, with why, by its id.
pub fn closed_features() -> HashMap<String, Vec<(&'static str, Why)>> {
    features_on(crate::os::OS, Access::BUILT_IN)
        .filter(|(_, features)| !features.closed.is_empty())
        .map(|(id, features)| (id, features.closed))
        .collect()
}

#[derive(Clone, Default)]
struct Features {
    can: Vec<String>,
    closed: Vec<(&'static str, Why)>,
}

impl Features {
    fn add(&mut self, feature: &'static str, closed: Option<Why>) {
        match closed {
            Some(why) => self.closed.push((feature, why)),
            None => self.can.push(feature.to_owned()),
        }
    }
}

fn features_on(
    os: agent_hud_agents::Os,
    access: Access,
) -> impl Iterator<Item = (String, Features)> {
    ALL.iter().flat_map(move |agent| {
        let features = agent_features(agent, os, access);
        split::ids(agent.id)
            .into_iter()
            .map(move |id| (id.to_owned(), features.clone()))
    })
}

fn agent_features(
    agent: &agent_hud_agents::Agent,
    os: agent_hud_agents::Os,
    access: Access,
) -> Features {
    let why = |what| {
        access
            .closed_for_all(agent.id, what)
            .map(|rule| access.why(rule))
    };
    let mut features = Features::default();
    // An agent with a brand: what its ways do on this system, and whether
    // the HUD tools are among what Agent HUD puts into it.
    if let Some(brand) = agent_hud_agents::brand::by_id(agent.id) {
        use agent_hud_agents::brand::{Can, Fitting};
        let fitted = |what| crate::brand::fittings(brand, os).contains(&what);
        for (feature, has) in [
            ("live", brand.can_on(Can::Status, os)),
            ("answer", brand.can_on(Can::Answer, os)),
            ("talk", brand.can_on(Can::TurnEnd, os)),
            ("tools", fitted(Fitting::Tools)),
        ] {
            if has {
                features.add(feature, None);
            }
        }
        return features;
    }
    // Live status comes from its sessions, or from its hooks alone (TRAE,
    // whose conversations are sealed).
    if agent.sessions || agent.hooks.is_some() {
        features.add("live", None);
    }
    let hooks_ask = agent.hooks.is_some_and(|hooks| hooks.permission.is_some());
    let channel_asks = agent
        .channel
        .is_some_and(|channel| channel.carries.contains(&Carries::Requests));
    if hooks_ask || channel_asks {
        features.add("answer", why(Use::Requests));
    }
    if crate::delivery::takes_messages_on(agent.id, os) {
        features.add("talk", why(Use::Messages));
    }
    let tools = match agent.id {
        "claude" => Some(crate::hud_tools::Client::ClaudeCode),
        "trae-cn" => Some(crate::hud_tools::Client::TraeCn),
        id => crate::hud_tools::Client::from_id(id),
    };
    if tools.is_some() {
        features.add("tools", None);
    }
    features
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_hud_agents::antigravity::routes::{AGY, LANGUAGE_SERVER};
    use agent_hud_agents::Os;

    fn client_features_on(os: Os, access: Access) -> HashMap<String, Vec<String>> {
        features_on(os, access)
            .map(|(id, features)| (id, features.can))
            .collect()
    }

    /// Antigravity's answers and messages come with either route, each by
    /// its own means; with none on, each says why it is closed.
    #[test]
    fn a_closed_feature_is_not_listed_and_says_why() {
        let closed = |why| vec![("answer", why), ("talk", why)];
        for (route, can, shut) in [
            (None, vec!["live", "tools"], closed(Why::Off)),
            (Some(&AGY), vec!["live", "answer", "talk", "tools"], vec![]),
            (
                Some(&LANGUAGE_SERVER),
                vec!["live", "answer", "talk", "tools"],
                vec![],
            ),
        ] {
            let all: HashMap<_, _> = features_on(Os::MacOs, Access::with_route(route)).collect();
            for id in split::ids("antigravity") {
                assert_eq!(all[id].can, can, "{id}");
                assert_eq!(all[id].closed, shut, "{id}");
            }
            // Closed to agents alone, so it is no switch of the person's.
            assert!(all["kimi"].closed.is_empty());
        }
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
        // Antigravity too, on its language server's route
        // (`a_closed_feature_is_not_listed_and_says_why`).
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
