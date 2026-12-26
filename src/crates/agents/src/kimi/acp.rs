//! Kimi Code's ACP server, `kimi acp`, for what its hooks cannot do.
use crate::acp::{Acp, Asked, Mark};
use crate::{PerOs, Support};

/// Its errors are 2.8.1's, which a real one gave, but for `session.occupied`,
/// found in Kimi Code Desktop alone.
pub static ACP: Acp = Acp {
    name: "Kimi Code CLI",
    arguments: &["acp"],
    server_session,
    session,
    stale: Some(Mark {
        codes: &["session.stale"],
        words: &["session was updated by another client"],
    }),
    // A session whose own turn runs is busy just the same, and Kimi says so
    // before it begins another (`turn.agent_busy`, from a real one), with the
    // code of a request it could not read. Both words, since "address
    // already in use" is another matter, after which a prompt may have gone
    // in.
    in_use: Some(Mark {
        codes: &["session.occupied", "turn.agent_busy"],
        words: &["session", "in use"],
    }),
    // It answers a v2 `initialize` with v1 today; asked each run, as it may
    // come to speak v2.
    v1: false,
    driven: PerOs {
        macos: Support::Verified(()),
        // No real one was run there.
        linux: Support::Unverified(()),
        // Nor have its hooks, which a message waits for, a launch here.
        windows: Support::Unsupported("Agent HUD does not drive Kimi Code CLI on Windows yet."),
    },
    environment: &[],
    oldest: None,
    stays: None,
    lock: None,
    command_line: crate::acp::first_found,
    options,
    sign_in: None,
    always: true,
    question: crate::acp::no_question,
    failure: crate::acp::no_failure,
};

/// `model`, then `thinking`, whose values depend on the model, then `mode`
/// (`configOptions` of `session/new`).
fn options(asked: &Asked) -> Vec<(&'static str, String)> {
    [
        ("model", asked.model),
        ("thinking", asked.effort),
        ("mode", asked.permission),
    ]
    .into_iter()
    .filter_map(|(id, value)| Some((id, value?.to_owned())))
    .collect()
}

/// Kimi's reader names a session `kimi:<session>:main`.
fn session(server: &str) -> String {
    format!("kimi:{server}:main")
}

fn server_session(session: &str) -> &str {
    let bare = session.strip_prefix("kimi:").unwrap_or(session);
    bare.strip_suffix(":main").unwrap_or(bare)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Os, ALL};

    #[test]
    fn a_session_has_one_id_here_and_one_on_the_server() {
        assert_eq!(session("session_9"), "kimi:session_9:main");
        assert_eq!(server_session("kimi:session_9:main"), "session_9");
        assert_eq!(server_session("session_9"), "session_9");
    }

    /// A client is driven only once it is chosen here by name. Antigravity
    /// is since `agy acp` was run with a data folder of its own
    /// (`antigravity::acp`).
    #[test]
    fn only_these_are_driven_and_kimi_on_the_systems_it_was() {
        let driven = ALL.iter().filter(|agent| agent.acp.is_some());
        let driven = driven.filter(|agent| {
            let on = |os| {
                agent
                    .acp
                    .is_some_and(|acp| acp.driven.on(os).value().is_some())
            };
            [Os::MacOs, Os::Linux, Os::Windows].into_iter().any(on)
        });
        let driven = driven.map(|agent| agent.id).collect::<Vec<_>>();
        assert_eq!(driven, ["antigravity", "kimi", "minimax-code"]);
        for agent in ALL.iter().filter(|agent| agent.acp.is_some()) {
            assert!(agent.program.is_some(), "{}", agent.id);
        }
        let on = |os| ACP.driven.on(os).value().is_some();
        assert!(on(Os::MacOs) && on(Os::Linux) && !on(Os::Windows));
        assert!(ACP.driven.macos.writes() && !ACP.driven.linux.writes());
    }

    #[test]
    fn a_start_sets_what_it_names_in_kimis_order() {
        let asked = Asked {
            model: Some("k2"),
            effort: None,
            permission: Some("plan"),
        };
        assert_eq!(
            options(&asked),
            [("model", "k2".to_owned()), ("mode", "plan".to_owned())]
        );
    }
}
