//! What each client can do with Agent HUD, as Settings → Agents lists it:
//! `live` status from its sessions, requests `answer`ed in the HUD, messages
//! between agents (`talk`) and HUD `tools`. Platform knows which clients
//! take messages and HUD tools, so it says; a client split off an agent
//! (`agents::split`) can do what its agent can.
use agent_hud_agents::access::Why;
use agent_hud_agents::{split, ALL};
use std::collections::HashMap;

/// What each client can do now, by its id.
pub fn client_features() -> HashMap<String, Vec<String>> {
    features_on(crate::os::OS)
        .map(|(id, features)| (id, features.can))
        .collect()
}

/// What each client could do and Agent HUD has closed, with why, by its id.
pub fn closed_features() -> HashMap<String, Vec<(&'static str, Why)>> {
    features_on(crate::os::OS)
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

fn features_on(os: agent_hud_agents::Os) -> impl Iterator<Item = (String, Features)> {
    ALL.iter().flat_map(move |agent| {
        let features = agent_features(agent, os);
        split::source_ids(agent.id).map(move |id| (id.to_owned(), features.clone()))
    })
}

fn agent_features(agent: &agent_hud_agents::Agent, os: agent_hud_agents::Os) -> Features {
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
    }
    features
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_hud_agents::Os;

    fn client_features_on(os: Os) -> HashMap<String, Vec<String>> {
        features_on(os)
            .map(|(id, features)| (id, features.can))
            .collect()
    }

    /// Antigravity's answers and messages are its brand's: there whatever
    /// routes a rule names, on every one of its clients, with nothing closed.
    #[test]
    fn a_brands_features_are_what_its_ways_do() {
        let all: HashMap<_, _> = features_on(Os::MacOs).collect();
        for id in split::ids("antigravity") {
            assert_eq!(all[id].can, ["live", "answer", "talk", "tools"], "{id}");
            assert!(all[id].closed.is_empty(), "{id}");
        }
        // Closed to agents alone, so it is no switch of the person's.
        assert!(all["kimi"].closed.is_empty());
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
        assert_eq!(features["grok-cli"], ["live", "answer", "talk", "tools"]);
        assert_eq!(features["grok-bot"], ["live"]);
        // TRAE's conversations are sealed: its hooks alone say what a
        // session does, where Agent HUD puts them in.
        let hooks = crate::hooks::launches_here("trae");
        assert_eq!(features["trae"].contains(&"live".to_owned()), hooks);
    }

    #[test]
    fn talk_matches_os_hook_support_for_every_message_client() {
        let posix_only = ["codebuddy", "kimi"];
        // Antigravity too, on its language server's route
        // (`a_closed_feature_is_not_listed_and_says_why`).
        let everywhere = [
            "grok-cli",
            "cursor",
            "trae",
            "trae-cn",
            "claude",
            "codex",
            "deepseek",
            "pi",
            "opencode",
            "workbuddy",
            "zcode",
            "qoder",
            "qoder-cn",
            "qoder-work",
        ];
        for os in [Os::MacOs, Os::Linux, Os::Windows] {
            let features = client_features_on(os);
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
