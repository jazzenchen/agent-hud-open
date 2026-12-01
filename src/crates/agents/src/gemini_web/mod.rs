//! Gemini on the web (gemini.google.com), through Agent HUD's Gemini Web
//! bridge (`src/apps/gemini-web`): a browser extension that reads and writes
//! the page, and its native messaging host, which keeps the mailbox
//! (`hooks/mailbox.js`) and records each turn as an observer does. It keeps
//! no log Agent HUD reads: its sessions are the bridge's turn records
//! (`core::hook_events::extra_sessions`), one per conversation, named by the
//! conversation's id in its address (`gemini.google.com/app/<id>`).
use crate::hooks::Observer;
use crate::{Agent, Discovery, Location};

/// The bridge's folder: its turn records, its settings, and the note of
/// Agent HUD's hook channel a product build writes for it.
const ENV: &[&str] = &["AGENT_HUD_GEMINI_WEB_DIR"];
const FOLDER: &[&str] = &[".agenthud/gemini-web"];

static DISCOVERY: Discovery = Discovery {
    storage: &[Location::home(ENV, FOLDER, "")],
    settings: &[Location::home(ENV, FOLDER, "config.json")],
    sessions: &[Location::home(ENV, FOLDER, "turns")],
    session_target: Some(session_target),
    ..Discovery::NONE
};

fn session_target(
    id: &str,
    _cwd: Option<&str>,
    _client: Option<&str>,
) -> Option<serde_json::Value> {
    let raw = id.strip_prefix("gemini-web:")?;
    let valid = (6..=116).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    valid.then(|| serde_json::json!({"kind": "gemini-web-conversation", "id": raw}))
}

pub static AGENT: Agent = Agent {
    id: "gemini-web",
    name: "Gemini Web",
    sessions: false,
    hooks: None,
    observer: Some(&OBSERVER),
    acp: None,
    channel: None,
    program: None,
    replies: None,
    turns: None,
    items: None,
    sources: crate::everywhere(&[]),
    discovery: &DISCOVERY,
};

/// The bridge records each turn as Pi's extension does (`parse_observation`):
/// running while Gemini answers, completed with the reply's words, ended
/// when a message it took could not be put to Gemini.
static OBSERVER: Observer = Observer {
    turns: Location::home(ENV, FOLDER, "turns"),
    script: Location::home(ENV, FOLDER, "channel.mjs"),
    marker: "// Agent HUD Gemini Web channel\n",
    body: include_str!("channel.mjs"),
    at_key: "observedAtMs",
    states: true,
};

#[cfg(test)]
mod tests;
