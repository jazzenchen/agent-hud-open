//! Antigravity CLI's ACP server, `agy acp`. Google's terms, as revised on
//! 2026-12-01, allow a client to run the unmodified one, for an agent too
//! (<https://antigravity.google/terms>). It is driven nowhere, as starting
//! it is not known to be safe (`WHY_NOT`).
use crate::acp::{Acp, Mark};
use crate::{PerOs, Support};

/// - From 1.5.17 on, users report that any `agy` that starts, an `agy acp`
///   too, can resume conversations another live one still runs in the same
///   data folder. It concerns that whole folder, so a check of the session a
///   message is for is no help. Nothing in the changelog up to 1.5.21 says
///   this was fixed
///   (<https://github.com/google-antigravity/antigravity-cli/issues/1872>,
///   and 1884, 1935 and 1994 there). An `agy` the person starts could take
///   over a turn Agent HUD runs the same way.
/// - Nothing found in Google's documents says that a session open in the
///   person's `agy` is locked, or how the server refuses one that is busy or
///   has changed.
///
/// So no message goes in this way, and there is no turn of Agent HUD's to
/// stop or to ask permission for. Once both are settled, check these too
/// before it is driven:
/// - Before 1.5.20 the server lists the desktop app's conversations and
///   opens them (1672 there): whose a session is needs a proof of its own.
///   Never give it another data folder.
/// - The `agy` found by name may be the desktop IDE's launcher, which is
///   not the command line.
/// - It runs slash commands it finds anywhere in a prompt (1898 there).
///   `delivery::acp` refuses only those at the start.
/// - Closing a session, as the helper does after each turn, stops its
///   background tasks (2018 there).
/// - `delivery::acp`'s cards follow automatic approval and do not read
///   `Use::Requests`, and the helper has no order to cancel a turn.
pub const WHY_NOT: &str =
    "Starting Antigravity's command line can disturb conversations it already runs.";

pub static ACP: Acp = Acp {
    name: "Antigravity CLI",
    // Nothing else: above all not `--dangerously-skip-permissions`, nor
    // another data folder.
    arguments: &["acp"],
    server_session,
    session,
    stale: UNKNOWN,
    in_use: UNKNOWN,
    driven: PerOs {
        macos: Support::Unsupported(WHY_NOT),
        linux: Support::Unsupported(WHY_NOT),
        windows: Support::Unsupported(WHY_NOT),
    },
};

/// No error of the server's is known for this, and a mark with neither codes
/// nor words matches none.
const UNKNOWN: Mark = Mark {
    codes: &[],
    words: &[],
};

fn session(server: &str) -> String {
    format!("antigravity:{server}")
}

fn server_session(session: &str) -> &str {
    session.strip_prefix("antigravity:").unwrap_or(session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Os;

    #[test]
    fn it_is_the_plain_server_and_driven_nowhere() {
        assert_eq!(ACP.arguments, ["acp"]);
        for os in [Os::MacOs, Os::Windows, Os::Linux] {
            assert!(ACP.driven.on(os).value().is_none(), "{os:?}");
        }
        assert_eq!(session("a"), "antigravity:a");
        assert_eq!(server_session("antigravity:a"), "a");
        assert_eq!(server_session("a"), "a");
    }
}
