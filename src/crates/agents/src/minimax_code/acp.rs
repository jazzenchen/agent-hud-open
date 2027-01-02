//! Official MiniMax Code ACP, resuming the existing local session by its id.
use crate::acp::{Acp, Mark};
use crate::{PerOs, Support};

pub const OLDEST: &str = "0.8.5";
const HERE_ONLY: &str = "MiniMax Code messaging is available on Windows.";

pub static ACP: Acp = Acp {
    name: "MiniMax Code",
    arguments: &["acp"],
    server_session: |id| id.strip_prefix("minimax-code:").unwrap_or(id),
    session: |id| format!("minimax-code:{id}"),
    stale: None,
    in_use: Some(Mark {
        codes: &[],
        words: &["session", "busy"],
    }),
    v1: true,
    driven: PerOs {
        macos: Support::Unsupported(HERE_ONLY),
        linux: Support::Unsupported(HERE_ONLY),
        windows: Support::Unverified(()),
    },
    environment: &[],
    oldest: Some(OLDEST),
    stays: Some(std::time::Duration::from_secs(5)),
    lock: None,
    command_line: crate::acp::first_found,
    options: |_| Vec::new(),
    sign_in: None,
    always: false,
    question: crate::acp::no_question,
    failure: crate::acp::no_failure,
};
