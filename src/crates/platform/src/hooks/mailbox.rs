//! What Agent HUD's observers in Pi and OpenCode leave in the hook channel
//! for the app (`agents/src/hooks/mailbox.js`): which sessions a running
//! process can take messages for (`observers/`), and which session is
//! calling one of Agent HUD's MCP tools from that process (`calls/<pid>/`).
//! The messages themselves wait in `prompts/` like any hook client's, and
//! the observer claims them as `ClaudeChannel::take_next` does.
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// How long an observer's word that it holds a session stands: it says so
/// again every 20 (Pi) or 30 (OpenCode) seconds while its process runs.
const PRESENCE: Duration = Duration::from_secs(75);
/// How long a note of a call stands: the call reaches the app within it.
const CALL: Duration = Duration::from_secs(120);

fn channel(data: &Path) -> PathBuf {
    data.join("hook-channel")
}

fn millis(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn json_files(folder: &Path) -> impl Iterator<Item = (PathBuf, Value)> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter(|path| fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= 64 * 1024))
        .filter_map(|path| {
            let value = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
            Some((path, value))
        })
}

/// Whether an observer of `client` that still runs said lately that it can
/// take messages for `session` (Agent HUD's id, with or without the client's
/// prefix): the session then takes one at once, even while it is idle.
pub(crate) fn standing(data: &Path, client: &str, session: &str, now: SystemTime) -> bool {
    let raw = session
        .strip_prefix(client)
        .and_then(|rest| rest.strip_prefix(':'))
        .unwrap_or(session);
    let now = millis(now);
    json_files(&channel(data).join("observers")).any(|(_, note)| {
        note["client"] == client
            && note["at"]
                .as_i64()
                .is_some_and(|at| at <= now + 60_000 && now - at <= PRESENCE.as_millis() as i64)
            && note["sessions"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(raw)))
            && note["pid"]
                .as_i64()
                .and_then(|pid| i32::try_from(pid).ok())
                .is_some_and(|pid| pid > 1 && crate::os::process_runs(pid, None))
    })
}

/// The session calling Agent HUD's MCP tool `tool` from the process `parent`
/// (the relay's parent), as the observer in that process or the client's own
/// call-note hook noted it: Agent HUD's id of the session (`pi:<id>`,
/// `opencode:<id>`, `workbuddy:<id>`).
///
/// A call note must name the arguments the relay was asked with: a client
/// that notes its calls leaves one note per call, and one whose call failed or
/// whose hook timed out leaves none. Reading a lone note with other arguments
/// as the caller would credit the session of a call that never reached the
/// relay with one that did. An observer's word still stands for its process,
/// so a lone observer note names its session.
/// Result of resolving a caller from call-notes or observers under the
/// relay's direct parent process.
#[derive(Debug, PartialEq, Eq)]
pub enum CallerNote {
    /// No call-note or observer note matched under `parent`.
    None,
    /// Every matching note under `parent` agreed on this single session.
    Found(String),
    /// Conflicting sessions matched under `parent`, or a call-note client had
    /// active notes for this tool without a unique exact-argument match.
    /// Callers MUST be refused anonymously and MUST NOT fall back to `hook_caller`.
    Conflict,
}

/// Resolves the session calling Agent HUD's MCP tool `tool` from the process
/// `parent` (the relay's direct parent).
pub fn caller_note(
    data: &Path,
    parent: u32,
    tool: &str,
    arguments: &Value,
    now: SystemTime,
) -> CallerNote {
    let now = millis(now);
    let notes = json_files(&channel(data).join("calls").join(parent.to_string()))
        .filter(|(_, note)| {
            note["tool"] == tool
                && note["at"]
                    .as_i64()
                    .is_some_and(|at| at <= now + 60_000 && now - at <= CALL.as_millis() as i64)
        })
        .filter_map(|(_, note)| {
            let session = note["sessionId"].as_str()?;
            let (client, raw) = session.split_once(':')?;
            let provider = crate::delivery::Provider::parse(client)?;
            if !(provider.uses_observer() || provider.notes_calls()) {
                return None;
            }
            if !crate::claude_plugin::valid_name(raw) {
                return None;
            }
            let exact = note["arguments"] == *arguments;
            Some((session.to_owned(), provider.notes_calls(), exact))
        })
        .collect::<Vec<_>>();
    let only = |sessions: Vec<&String>, block_on_conflict: bool| -> CallerNote {
        match sessions.as_slice() {
            [] => CallerNote::None,
            [first, rest @ ..] if rest.iter().all(|s| s == first) => {
                CallerNote::Found((*first).clone())
            }
            _ if block_on_conflict => CallerNote::Conflict,
            _ => CallerNote::None,
        }
    };
    let same = notes
        .iter()
        .filter(|(_, _, exact)| *exact)
        .map(|(session, _, _)| session)
        .collect::<Vec<_>>();
    if !same.is_empty() {
        let has_cursor = same.iter().any(|s| s.starts_with("cursor:"));
        return only(same, has_cursor);
    }
    // Only Cursor blocks fallback on an active unmatched call-note; other
    // notes_calls clients (WorkBuddy/ZCode) keep their existing fallback semantics.
    if notes
        .iter()
        .any(|(session, notes_calls, _)| *notes_calls && session.starts_with("cursor:"))
    {
        return CallerNote::Conflict;
    }
    // Without a note naming these arguments, only an observer's word stands.
    only(
        notes
            .iter()
            .filter(|(_, notes_calls, _)| !notes_calls)
            .map(|(session, _, _)| session)
            .collect(),
        false,
    )
}

pub fn caller(
    data: &Path,
    parent: u32,
    tool: &str,
    arguments: &Value,
    now: SystemTime,
) -> Option<String> {
    match caller_note(data, parent, tool, arguments, now) {
        CallerNote::Found(session) => Some(session),
        CallerNote::None | CallerNote::Conflict => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(folder: &Path, name: &str, value: Value) {
        fs::create_dir_all(folder).unwrap(); // plain directory
        fs::write(folder.join(name), value.to_string()).unwrap();
    }

    #[test]
    fn a_running_observer_holds_the_sessions_it_named_lately() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let observers = data.join("hook-channel/observers");
        let now = SystemTime::now();
        let pid = std::process::id();
        put(
            &observers,
            "pi@1.json",
            json!({"pid":pid,"at":millis(now),"client":"pi","sessions":["a1"]}),
        );
        assert!(standing(&data, "pi", "pi:a1", now));
        assert!(standing(&data, "pi", "a1", now));
        assert!(!standing(&data, "pi", "pi:b2", now));
        assert!(!standing(&data, "opencode", "opencode:a1", now));
        // Said too long ago: not held.
        assert!(!standing(
            &data,
            "pi",
            "pi:a1",
            now + Duration::from_secs(120)
        ));
        // Said by a process that is gone: no longer held once the OS reports it exited.
        let gone = 999_999_999;
        put(
            &observers,
            "pi@1.json",
            json!({"pid":gone,"at":millis(now),"client":"pi","sessions":["a1"]}),
        );
        assert!(!crate::os::process_runs(gone, None));
        assert!(!standing(&data, "pi", "pi:a1", now));
    }

    #[test]
    fn the_note_of_a_call_names_its_session_unless_two_could_be_calling() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let calls = data.join("hook-channel/calls/4242");
        let now = SystemTime::now();
        let at = millis(now);
        let send = json!({"to":"x","text":"hi"});
        put(
            &calls,
            "a.json",
            json!({"tool":"send_message","arguments":send,"sessionId":"opencode:ses_1","at":at}),
        );
        assert_eq!(
            caller(&data, 4242, "send_message", &send, now).as_deref(),
            Some("opencode:ses_1")
        );
        // Another process, another tool, or an old note: no caller.
        assert_eq!(caller(&data, 7, "send_message", &send, now), None);
        assert_eq!(caller(&data, 4242, "list_sessions", &json!({}), now), None);
        assert_eq!(
            caller(
                &data,
                4242,
                "send_message",
                &send,
                now + Duration::from_secs(200)
            ),
            None
        );
        // Arguments a client changed on the way still find the only caller.
        assert_eq!(
            caller(&data, 4242, "send_message", &json!({"to":"x"}), now).as_deref(),
            Some("opencode:ses_1")
        );
        // Two sessions calling with other arguments: unknown; the same ones decide.
        put(
            &calls,
            "b.json",
            json!({"tool":"send_message","arguments":{"to":"y"},"sessionId":"opencode:ses_2","at":at}),
        );
        assert_eq!(
            caller(&data, 4242, "send_message", &json!({"to":"z"}), now),
            None
        );
        assert_eq!(
            caller(&data, 4242, "send_message", &send, now).as_deref(),
            Some("opencode:ses_1")
        );
        // A client Agent HUD does not hand messages through an observer is never named.
        put(
            &calls,
            "c.json",
            json!({"tool":"list_sessions","arguments":{},"sessionId":"omp:s","at":at}),
        );
        assert_eq!(caller(&data, 4242, "list_sessions", &json!({}), now), None);
    }

    #[test]
    fn a_call_note_with_other_arguments_names_no_session_even_when_it_is_the_only_one() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let calls = data.join("hook-channel/calls/4242");
        let now = SystemTime::now();
        let at = millis(now);
        // The session's earlier call was refused or failed: its note stays
        // until it ages out, and says nothing about the call now being made.
        put(
            &calls,
            "call-1.json",
            json!({"tool":"send_message","arguments":{"to":"y","text":"earlier"},"sessionId":"workbuddy:conv-1","at":at}),
        );
        assert_eq!(
            caller(
                &data,
                4242,
                "send_message",
                &json!({"to":"x","text":"now"}),
                now
            ),
            None
        );
        // The note of the call the relay is asked about names it.
        put(
            &calls,
            "call-2.json",
            json!({"tool":"send_message","arguments":{"to":"x","text":"now"},"sessionId":"workbuddy:conv-2","at":at}),
        );
        assert_eq!(
            caller(
                &data,
                4242,
                "send_message",
                &json!({"to":"x","text":"now"}),
                now
            )
            .as_deref(),
            Some("workbuddy:conv-2")
        );
    }

    #[test]
    fn a_call_note_of_a_client_that_notes_its_calls_names_its_session() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let calls = data.join("hook-channel/calls/4242");
        let now = SystemTime::now();
        let at = millis(now);
        let send = json!({"to":"pi:x","text":"hi"});
        put(
            &calls,
            "w.json",
            json!({"tool":"send_message","arguments":send,"sessionId":"workbuddy:conv-3","at":at}),
        );
        assert_eq!(
            caller(&data, 4242, "send_message", &send, now).as_deref(),
            Some("workbuddy:conv-3")
        );
        // A client that notes no calls of its own is never named.
        put(
            &calls,
            "x.json",
            json!({"tool":"start_session","arguments":{},"sessionId":"trae:conv-1","at":at}),
        );
        assert_eq!(caller(&data, 4242, "start_session", &json!({}), now), None);
    }

    #[test]
    fn caller_note_resolves_shared_node_parent_and_blocks_conflicts_and_expiry() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let now = SystemTime::now();
        let at = millis(now);
        let send = json!({"to":"codex:target-1","text":"hello"});

        // Observed on Windows 3.36.4: Cursor's node.exe is direct parent of
        // both MCP relay and hook PowerShell -> unique match resolves.
        put(
            &data.join("hook-channel/calls/4200"),
            "c1.json",
            json!({"tool":"send_message","arguments":send,"sessionId":"cursor:chat-alpha","at":at}),
        );
        assert_eq!(
            caller_note(&data, 4200, "send_message", &send, now),
            CallerNote::Found("cursor:chat-alpha".into())
        );

        // Argument mismatch on call-note client -> Conflict (blocks fallback).
        assert_eq!(
            caller_note(
                &data,
                4200,
                "send_message",
                &json!({"to":"codex:target-1","text":"other"}),
                now
            ),
            CallerNote::Conflict
        );

        // Concurrent same-argument conflict under shared parent -> Conflict.
        put(
            &data.join("hook-channel/calls/4200"),
            "c2.json",
            json!({"tool":"send_message","arguments":send,"sessionId":"cursor:chat-beta","at":at}),
        );
        assert_eq!(
            caller_note(&data, 4200, "send_message", &send, now),
            CallerNote::Conflict
        );

        // Expired notes (>120s) are ignored -> None.
        let later = now + Duration::from_secs(121);
        assert_eq!(
            caller_note(&data, 4200, "send_message", &send, later),
            CallerNote::None
        );
    }
}
