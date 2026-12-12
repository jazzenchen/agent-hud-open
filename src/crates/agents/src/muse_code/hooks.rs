//! Muse Code's hooks, in the Claude Code shape its `settings.json` takes:
//! `{hooks: {Event: [{matcher, hooks: [{type, command, timeout}]}]}}` with
//! the timeout in seconds, and a Claude-shaped payload whose
//! `transcript_path` is null. `UserPromptSubmit` says a turn runs and
//! `Stop` ends it; the stop hook is also how a message from another agent
//! goes in, answered `{"decision":"block","reason":<text>}` to continue
//! the session with the text (platform `hooks::completion`).
//!
//! Nothing here is verified on a real machine yet: the payload fields and
//! the continuation answer follow Muse Code's documented Claude-shaped
//! contract and need a live check before this is called Verified.
use crate::hooks::{stop, Began, Begin, Completed, Completion, Hooks, Layout, POSIX_ONLY};
use crate::{text, Location};
use serde_json::Value;

pub static HOOKS: Hooks = Hooks {
    settings: Some(Location::config_home(&["muse"], "settings.json")),
    aliases: &[],
    environment: &[],
    layout: Layout::Groups,
    permission: None,
    completion: Some(Completion {
        begin: Some(Begin {
            events: &["UserPromptSubmit"],
            read: began,
        }),
        event: "Stop",
        timeout: 10,
        read: completed,
        enrich: None,
        reply: None,
    }),
    origin: None,
    attention: false,
    compaction: None,
    rewake: None,
    // Its sessions are `muse-code:<uuid>`, as its transcript reader names
    // them; a payload's `session_id` is the bare uuid.
    prefixed_sessions: true,
    session: Some(session),
    launch: POSIX_ONLY,
};

/// The session a payload names, before the `muse-code:` prefix; a payload
/// that already carries the prefix names the same session.
fn session(payload: &Value) -> Option<String> {
    let id = text(&payload["session_id"])?;
    Some(id.strip_prefix("muse-code:").unwrap_or(id).to_owned())
}

fn began(payload: &Value) -> Option<Began> {
    if payload["hook_event_name"] != "UserPromptSubmit" {
        return None;
    }
    Some(Began {
        session: session(payload)?,
        turn: text(&payload["prompt_id"])
            .map(str::to_owned)
            .unwrap_or_else(|| "turn".into()),
        workspace: text(&payload["cwd"]).map(str::to_owned),
        waiting: false,
    })
}

fn completed(payload: &Value, now_ms: i64) -> Option<Completed> {
    let mut done = stop(payload, now_ms, true)?;
    done.session = session(payload)?;
    Some(done)
}

#[cfg(test)]
mod tests {
    use crate::parse_event;
    use serde_json::json;

    #[test]
    fn a_prompt_runs_a_turn_and_a_stop_ends_it_under_the_transcript_id() {
        let now = 1_790_000_000_000;
        let prompt = json!({"hook_event_name":"UserPromptSubmit","session_id":"abc-123","prompt":"hi","cwd":"/w","transcript_path":null});
        let event = parse_event("muse-code", "--completion-hook", &prompt, now)
            .unwrap()
            .unwrap();
        assert_eq!(event.session_id, "muse-code:abc-123");
        assert_eq!(event.kind, "session-observation");
        let stop = json!({"hook_event_name":"Stop","session_id":"muse-code:abc-123","stop_hook_active":false,"cwd":"/w"});
        let event = parse_event("muse-code", "--completion-hook", &stop, now)
            .unwrap()
            .unwrap();
        assert_eq!(event.kind, "completion");
        assert_eq!(event.session_id, "muse-code:abc-123");
    }
}
