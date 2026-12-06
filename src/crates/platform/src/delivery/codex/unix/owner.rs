//! Whether the Codex desktop app has a thread open, asked on its owner
//! socket where an app that still answers it runs (ChatGPT.app 157 and the
//! Codex app before it). Asked only with the desktop app alone chosen.
use super::Failure;
use crate::clients::codex::desktop_io::DesktopIpc;
use agent_hud_agents::brand::{Kind, Reason};
use serde_json::json;
use std::{path::Path, time::Duration};

/// Whether the desktop app has `thread` open now; false where it does not
/// answer. Nothing is written.
pub(super) fn app_has_open(data: &Path, thread: &str, timeout: Duration) -> bool {
    owner_of(data, thread, timeout).is_some()
}

/// Why a message does not go where only the desktop app is chosen and a
/// Codex in a terminal holds the thread.
pub(super) fn held_in_a_terminal() -> Failure {
    Failure::Unsupported(Reason::NotChosen.told(Some(Kind::Desktop)))
}

/// The desktop app's owner channel for `thread`, where the app has it
/// open: the connection, Agent HUD's client id and the owner's. Nothing is
/// written.
fn owner_of(data: &Path, thread: &str, timeout: Duration) -> Option<(DesktopIpc, String, String)> {
    let endpoint = crate::clients::codex::desktop_io::endpoint(data);
    let mut connection = DesktopIpc::connect(&endpoint, timeout).ok()?;
    let hello = json!({"clientType":"agent-hud"});
    let initialized = connection
        .request("initialize", 0, "initializing-client", None, hello, None)
        .ok()?;
    let client = initialized["result"]["clientId"]
        .as_str()
        .filter(|v| !v.is_empty())?
        .to_owned();
    let ask = json!({"hostId":"local","conversationId":thread});
    let found = connection
        .request("thread-owner-discovery", 1, &client, None, ask, None)
        .ok()?;
    let owner = found["handledByClientId"]
        .as_str()
        .filter(|v| !v.is_empty())?
        .to_owned();
    Some((connection, client, owner))
}
