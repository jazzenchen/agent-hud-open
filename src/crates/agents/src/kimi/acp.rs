//! Kimi Code's ACP server, `kimi acp`, for what its hooks cannot do.
use crate::acp::{Acp, Mark};
use crate::{PerOs, Support};

/// Its errors are 2.8.1's, which a real one gave, but for `session.occupied`,
/// found in Kimi Code Desktop alone.
pub static ACP: Acp = Acp {
    name: "Kimi Code CLI",
    arguments: &["acp"],
    server_session,
    session,
    stale: Mark {
        codes: &["session.stale"],
        words: &["session was updated by another client"],
    },
    // A session whose own turn runs is busy just the same, and Kimi says so
    // before it begins another (`turn.agent_busy`, from a real one), with the
    // code of a request it could not read. Both words, since "address
    // already in use" is another matter, after which a prompt may have gone
    // in.
    in_use: Mark {
        codes: &["session.occupied", "turn.agent_busy"],
        words: &["session", "in use"],
    },
    driven: PerOs {
        macos: Support::Verified(()),
        // No real one was run there.
        linux: Support::Unverified(()),
        // Nor have its hooks, which a message waits for, a launch here.
        windows: Support::Unsupported("Agent HUD does not drive Kimi Code CLI on Windows yet."),
    },
};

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
    /// has a definition, as its terms allow one since 2026-12-01
    /// (<https://antigravity.google/terms>), and is driven nowhere
    /// (`antigravity::acp`).
    #[test]
    fn only_kimi_is_driven_and_on_the_systems_it_was() {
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
        assert_eq!(driven, ["kimi"]);
        for agent in ALL.iter().filter(|agent| agent.acp.is_some()) {
            assert!(agent.program.is_some(), "{}", agent.id);
        }
        let on = |os| ACP.driven.on(os).value().is_some();
        assert!(on(Os::MacOs) && on(Os::Linux) && !on(Os::Windows));
        assert!(ACP.driven.macos.writes() && !ACP.driven.linux.writes());
    }
}
