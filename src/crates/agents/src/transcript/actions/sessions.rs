//! A session the agent starts, offers or proposes through the Claude desktop
//! app (`mcp__ccd_session__start_session`), and a proposal it withdraws
//! (`dismiss_task`). The app draws these as cards its user clicks; nothing of
//! the card reaches a hook, so a reader learns of it only from the call.
//!
//! The action is `{"session":{…}}`:
//!
//! - a new task: `title`, `brief` (the start of what the new session is told),
//!   `initiation` as the agent gave it (`own_initiative` is a card the user may
//!   start, `offer` asks "New session" or "Do it here", `user_asked` starts it
//!   at once);
//! - `start`: a proposal started by its id (`task_…`);
//! - `dismiss`: a proposal withdrawn by its id.
//!
//! What the app answered is read by `said` into the call's result.
use serde_json::{json, Value};

use super::{clip, text_of};

/// The app's own MCP server for sessions; Agent HUD's own `start_session`
/// shares the tool's name, so the whole name is matched.
const SERVER: &str = "mcp__ccd_session__";
/// The most of a new session's brief that is kept.
pub(super) const BRIEF_BYTES: usize = 600;
/// The most of a title that is kept.
const TITLE_BYTES: usize = 200;

/// The action of a call to the app's session tools, or None for any other
/// tool.
pub(super) fn actions(name: &str, arguments: &Value) -> Option<Vec<Value>> {
    let tool = name.strip_prefix(SERVER)?;
    let session = match tool {
        "start_session" => match text_of(arguments, &["proposal_id"]) {
            // A proposal started, or an offer's brief written after the user
            // chose a new session: the card it names is the one meant.
            Some(id) => json!({"start":id}),
            None => {
                let mut session = json!({});
                let title = text_of(arguments, &["title", "name"]);
                session["title"] = json!(clip(title.unwrap_or_default(), TITLE_BYTES));
                if let Some(brief) = text_of(arguments, &["prompt"]) {
                    session["brief"] = json!(clip(brief, BRIEF_BYTES));
                }
                if let Some(initiation) = text_of(arguments, &["initiation"]) {
                    session["initiation"] = json!(initiation);
                }
                session
            }
        },
        "dismiss_task" => json!({"dismiss":text_of(arguments, &["task_id"])?}),
        _ => return None,
    };
    Some(vec![json!({"session":session})])
}

/// What the app answered a session call, as fields of its result: `proposal`,
/// the card's id; `outcome`, one of `proposed` (a card waits), `opening` (the
/// user chose a new session), `here` (the user chose to do it in this one),
/// `closed` (the user sent a message instead of answering) or `started`;
/// `session`, the app's id of a session started; and for a refusal,
/// `refusal`: `ownWords` where the app starts sessions only on words its user
/// typed in its own window, which no message sent from elsewhere is.
/// Nothing for an answer in none of the app's words: the result of a call
/// is not told which tool made it, so only these words are read.
pub(super) fn said(text: &str, failed: bool) -> Option<Value> {
    let text = text.trim_start();
    let mut said = json!({});
    if failed {
        if !text.starts_with("Start sessions only on the user's own words") {
            return None;
        }
        said["refusal"] = json!("ownWords");
        return Some(said);
    }
    let outcome = if text.starts_with("Proposed \"") {
        "proposed"
    } else if text.starts_with("Started session \"") {
        "started"
    } else if text.starts_with("The user chose \"New session\"") {
        "opening"
    } else if text.starts_with("The user chose \"Do it here\"") {
        "here"
    } else if text.starts_with("The user did not answer the card") {
        "closed"
    } else {
        return None;
    };
    said["outcome"] = json!(outcome);
    if let Some(id) = between(text, "(task_id: ", &[')']) {
        said["proposal"] = json!(id);
    }
    if let Some(id) = between(text, "(session_id: ", &[',', ')']) {
        said["session"] = json!(id);
    }
    Some(said)
}

/// The id written after `open` up to `close`, where it is a plain id.
fn between<'a>(text: &'a str, open: &str, close: &[char]) -> Option<&'a str> {
    let rest = &text[text.find(open)? + open.len()..];
    let id = &rest[..rest.find(close)?];
    let plain = !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    plain.then_some(id)
}

#[cfg(test)]
#[path = "sessions_tests.rs"]
mod tests;
