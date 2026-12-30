//! What Agent HUD's call-note hook (`--call-note-hook`) leaves the app: which
//! session of a client whose calls and environment name no session is calling
//! one of the messaging tools. The client's own `PreToolUse` payload says
//! both — the session and the arguments the relay is about to be asked with —
//! and the note waits in the hook channel's `calls/<pid>/` beside the
//! observers' notes, under each process that may have started the relay.
//! `hooks::mailbox` reads the one the relay's parent names. Nothing is ever
//! guessed: a note is the client's own word, read only for the call it
//! describes.
//!
//! A note is named after the client's id for that call, so the `PostToolUse`
//! of a second call of the same tool in the same session clears its own note
//! and not the first one's. `PostToolUseFailure` clears it too: a call that
//! failed still ends. The folder of a process that is gone is taken when the
//! next note is written, so the folders do not pile up.
use crate::os::ProcessAncestor;
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use agent_hud_agents::hooks::CALL_NOTE_TOOLS as TOOLS;
/// Notes older than this are pruned when the next one is written: no reader
/// looks past the call that just began, and the folder stays small.
const PRUNE_AFTER: i64 = 600_000;

fn millis(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// The messaging tool a payload's `tool_name` names: the client carries the
/// MCP server's name in front (`mcp__agent-hud__send_message`), and only
/// Agent HUD's own server counts — another server's `send_message` sends no
/// Agent HUD message, and the relay is asked with the bare name.
fn tool(name: &str) -> Option<&'static str> {
    let rest = name.strip_prefix("mcp__").unwrap_or(name);
    let (server, bare) = rest.split_once("__")?;
    if server.replace('-', "_") != "agent_hud" || bare.contains("__") {
        return None;
    }
    TOOLS.iter().copied().find(|&candidate| candidate == bare)
}

/// Maximum byte length accepted for Cursor's opaque `tool_use_id`.
const MAX_CURSOR_CALL_ID_BYTES: usize = 512;

/// The client's own id for the call, safe as a file name, if the payload
/// carries one (used by non-Cursor clients whose filenames embed the id).
fn call(payload: &Value) -> Option<&str> {
    payload["tool_use_id"]
        .as_str()
        .filter(|id| crate::claude_plugin::valid_name(id))
}

/// Cursor's `tool_use_id` treated as an opaque byte string (never placed in
/// paths or logs — only hashed via length-prefixed SHA-256). Accepts any
/// non-blank string within `MAX_CURSOR_CALL_ID_BYTES` without trimming or
/// normalizing.
fn cursor_call_id(payload: &Value) -> Option<&str> {
    let id = payload["tool_use_id"].as_str()?;
    let bytes = id.len();
    (bytes > 0 && bytes <= MAX_CURSOR_CALL_ID_BYTES && !id.trim().is_empty()).then_some(id)
}

/// A note's file name: the client's id for the call when it gives one, so
/// only that call's note is cleared, else the time it was written.
fn name(payload: &Value, at: i64) -> String {
    match call(payload) {
        Some(id) => format!("{id}.json"),
        None => format!("note-{at}-{}.json", std::process::id()),
    }
}

/// Every process's calls folder under the channel.
fn folders(data: &Path) -> PathBuf {
    data.join("hook-channel/calls")
}

/// Exact MCP server names accepted for Cursor's `beforeMCPExecution` /
/// `afterMCPExecution` payloads (no arbitrary prefix/suffix matching).
const CURSOR_MCP_SERVERS: &[&str] = &["agent-hud", "agent_hud", "user-agent-hud"];

/// Resolves the messaging tool for `source`:
/// - Cursor's `beforeMCPExecution` / `afterMCPExecution` carry bare `tool_name`
///   plus `mcp_server_name`; `mcp_server_name` must match `CURSOR_MCP_SERVERS`
///   exactly. Payloads without `mcp_server_name` (such as `preToolUse`'s
///   `MCP:send_message`) are strictly refused.
/// - Other clients use the existing `mcp__agent-hud__<tool>` naming check.
fn tool_for(source: &str, payload: &Value) -> Option<&'static str> {
    if source == "cursor" {
        let server = payload["mcp_server_name"].as_str()?;
        if !CURSOR_MCP_SERVERS.contains(&server) {
            return None;
        }
        let bare = payload["tool_name"].as_str()?;
        return TOOLS.iter().copied().find(|&candidate| candidate == bare);
    }
    payload["tool_name"].as_str().and_then(tool)
}

/// Cursor identifies its desktop chat by conversation_id even if a separate
/// session_id is present. Never substitute one for the other.
fn session_raw(source: &str, payload: &Value) -> Option<String> {
    let field = if source == "cursor" {
        "conversation_id"
    } else {
        "session_id"
    };
    let raw = payload[field].as_str()?;
    crate::claude_plugin::valid_name(raw).then(|| raw.to_owned())
}

/// Normalizes `tool_input`: Cursor's `beforeMCPExecution` / `afterMCPExecution`
/// carry `tool_input` as a JSON-encoded object string (refused if invalid JSON
/// or missing). Other clients keep `payload["tool_input"]` untouched.
fn arguments(source: &str, payload: &Value) -> Option<Value> {
    if source == "cursor" {
        return match &payload["tool_input"] {
            Value::String(text) => {
                let parsed: Value = serde_json::from_str(text).ok()?;
                parsed.is_object().then_some(parsed)
            }
            Value::Object(_) => Some(payload["tool_input"].clone()),
            _ => None,
        };
    }
    Some(payload["tool_input"].clone())
}

/// Collision-free, case-insensitive-safe file name for Cursor notes using
/// length-prefixed `(raw, id)` SHA-256 digest, avoiding both hyphen ambiguity
/// (`a-b`+`c` vs `a`+`b-c`) and Windows case-folding collisions (`Abc` vs `abc`).
fn cursor_file_name(raw: &str, id: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(format!("{}:{raw}:{}:{id}", raw.len(), id.len()).as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    format!("cursor-{hex}.json")
}

/// A note's file name:
/// - For Cursor, always isolate by length-prefixed `(session, call_id)` hash
///   so two chats under a shared parent can never collide or overwrite each
///   other, and missing/invalid `tool_use_id` is refused.
/// - For other clients, preserve the existing `<id>.json` / `note-<at>-<pid>.json` naming.
fn name_for(source: &str, raw: &str, payload: &Value, at: i64) -> Option<String> {
    if source == "cursor" {
        let id = cursor_call_id(payload)?;
        return Some(cursor_file_name(raw, id));
    }
    Some(name(payload, at))
}

/// Writes the note for `payload`, a `PreToolUse` / `beforeMCPExecution` of a
/// messaging tool, under each process that may have started the relay. A
/// payload of another event, a tool that sends nothing, or a session the
/// payload does not name safely, writes nothing.
pub(super) fn record(
    data: &Path,
    source: &str,
    payload: &Value,
    parents: &dyn Fn() -> Vec<ProcessAncestor>,
    now: SystemTime,
) {
    let Some(tool) = tool_for(source, payload) else {
        return;
    };
    let Some(raw) = session_raw(source, payload) else {
        return;
    };
    let Some(arguments) = arguments(source, payload) else {
        return;
    };
    let at = millis(now);
    let Some(file) = name_for(source, &raw, payload, at) else {
        return;
    };
    let note = json!({
        "tool": tool,
        "arguments": arguments,
        "sessionId": agent_hud_agents::hooks::session_id(source, &raw),
        "at": at,
    });
    let mut pids = super::entry::ancestor_pids(&parents());
    pids.dedup();
    take_gone(data, &pids);
    for pid in pids {
        let folder = folders(data).join(pid.to_string());
        prune(&folder, at);
        if crate::os::private_directory(&folder).is_ok() {
            let _ = write(&folder.join(&file), note.to_string().as_bytes());
        }
    }
}

/// Writes `bytes` to `path` through a private temporary file beside it, so a
/// reader never sees half a note.
fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let written = crate::os::private_file(&temporary, true)
        .and_then(|mut file| file.write_all(bytes))
        .and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// All copies of the note for this call across the process folders.
fn named(data: &Path, id: &str) -> Vec<PathBuf> {
    let file = format!("{id}.json");
    notes(data)
        .filter(|path| path.file_name().is_some_and(|name| name == file.as_str()))
        .collect()
}

/// Every note under every process's calls folder.
fn notes(data: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(folders(data))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .flat_map(|folder| {
            fs::read_dir(folder)
                .into_iter()
                .flatten()
                .flatten()
                .map(|note| note.path())
        })
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
}

/// Removes the note a `PostToolUse` or `PostToolUseFailure` names, from every
/// process's calls folder: only the note of that call, so a second call of the
/// same tool in the same session keeps its own. An already cleared call is a
/// no-op. Only an event without a call id can match by tool, session and arguments.
pub(super) fn clear(data: &Path, source: &str, payload: &Value) {
    let Some(tool) = tool_for(source, payload) else {
        return;
    };
    let Some(raw) = session_raw(source, payload) else {
        return;
    };
    let session = agent_hud_agents::hooks::session_id(source, &raw);
    if source == "cursor" {
        // Cursor requires a valid opaque tool_use_id and clears only its own
        // length-prefixed session+call isolated file; missing/invalid IDs never bulk-delete.
        let Some(id) = cursor_call_id(payload) else {
            return;
        };
        let file = cursor_file_name(&raw, id);
        for path in notes(data) {
            if path.file_name().is_some_and(|n| n == file.as_str()) {
                let _ = fs::remove_file(path);
            }
        }
        return;
    }
    if let Some(id) = call(payload) {
        for path in named(data, id) {
            let _ = fs::remove_file(path);
        }
        return;
    }
    let Some(arguments) = arguments(source, payload) else {
        return;
    };
    for path in notes(data) {
        let matched = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|n| {
                n["tool"].as_str() == Some(tool)
                    && n["sessionId"].as_str() == Some(&session)
                    && n["arguments"] == arguments
            });
        if matched {
            let _ = fs::remove_file(&path);
        }
    }
}

/// Takes the calls folders of processes that are gone: no hook runs from such
/// a process again and no relay is started by it, so nothing is written to or
/// read from its folder anymore. The processes the next note goes under stay,
/// and so does a folder not named after a pid.
fn take_gone(data: &Path, keep: &[u32]) {
    let gone = fs::read_dir(folders(data))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter_map(|path| {
            let pid = path.file_name()?.to_str()?.parse::<u32>().ok()?;
            Some((path, pid))
        })
        .filter(|(_, pid)| !keep.contains(pid) && !crate::os::process_runs(*pid as i32, None))
        .map(|(path, _)| path)
        .collect::<Vec<_>>();
    for path in gone {
        let _ = fs::remove_dir_all(path);
    }
}

/// Takes the notes of `folder` that no reader can look for anymore.
fn prune(folder: &Path, now: i64) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let stale = path.extension().is_some_and(|ext| ext == "json")
            && fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .and_then(|note| note["at"].as_i64())
                .is_some_and(|at| now - at > PRUNE_AFTER);
        if stale {
            let _ = fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;

    /// The hook's own process, its parent and grandparent: the note goes
    /// under each.
    fn ancestors() -> Vec<ProcessAncestor> {
        let mine = std::process::id();
        vec![
            ProcessAncestor {
                pid: Some(mine),
                executable: "hook".into(),
                arguments: vec![],
                bundle: None,
            },
            ProcessAncestor {
                pid: Some(5759),
                executable: "app-helper".into(),
                arguments: vec![],
                bundle: None,
            },
            ProcessAncestor {
                pid: Some(5777),
                executable: "app".into(),
                arguments: vec![],
                bundle: None,
            },
        ]
    }

    fn none() -> Vec<ProcessAncestor> {
        Vec::new()
    }

    fn wrote(data: &Path, pid: u32) -> Vec<Value> {
        let folder = data.join("hook-channel/calls").join(pid.to_string());
        match fs::read_dir(&folder) {
            Ok(entries) => entries
                .flatten()
                .filter_map(|entry| fs::read(entry.path()).ok())
                .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
                .collect(),
            Err(_) => vec![],
        }
    }

    fn record_at(data: &Path, parents: &dyn Fn() -> Vec<ProcessAncestor>, payload: Value) {
        record(
            data,
            "workbuddy",
            &payload,
            parents,
            SystemTime::UNIX_EPOCH + Duration::from_millis(1_760_000_000_000),
        );
    }

    #[test]
    fn a_messaging_call_leaves_its_session_under_every_process_that_may_have_started_the_relay() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let arguments = json!({"to":"workbuddy:other","text":"hi"});
        record_at(
            &data,
            &ancestors,
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"mcp__agent-hud__send_message","tool_input":arguments,"cwd":"/w"}),
        );
        for pid in [std::process::id(), 5759, 5777] {
            let notes = wrote(&data, pid);
            assert_eq!(notes.len(), 1, "pid {pid}");
            assert_eq!(notes[0]["tool"], "send_message");
            assert_eq!(notes[0]["arguments"], arguments);
            assert_eq!(notes[0]["sessionId"], "workbuddy:conv-3");
            assert_eq!(notes[0]["at"], 1_760_000_000_000i64);
        }
    }

    #[test]
    fn a_tool_that_sends_nothing_or_a_session_it_does_not_name_safely_writes_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        for payload in [
            // Another tool, however the client names it.
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"mcp__agent-hud__get_hud","tool_input":{}}),
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"Read","tool_input":{}}),
            // Another MCP server's tool of the same name: not Agent HUD's.
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"mcp__slack__send_message","tool_input":{}}),
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"mcp__agent_hud_extra__send_message","tool_input":{}}),
            // A bare name is the client's own tool.
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"send_message","tool_input":{}}),
            // Not the tool event at all.
            json!({"hook_event_name":"Stop","session_id":"conv-3"}),
            // A session the payload leaves out, or one unsafe as a file name.
            json!({"hook_event_name":"PreToolUse","tool_name":"mcp__agent-hud__send_message","tool_input":{}}),
            json!({"hook_event_name":"PreToolUse","session_id":"../../conv","tool_name":"mcp__agent-hud__send_message","tool_input":{}}),
            json!({"hook_event_name":"PreToolUse","session_id":"","tool_name":"mcp__agent-hud__send_message","tool_input":{}}),
        ] {
            record_at(&data, &ancestors, payload);
        }
        assert!(wrote(&data, std::process::id()).is_empty());
        assert!(wrote(&data, 5759).is_empty());
    }

    #[test]
    fn session_tools_accept_only_agent_hud_call_notes() {
        for name in [
            "reply_message",
            "get_message",
            "list_messages",
            "list_sessions",
            "archive_sessions",
        ] {
            assert_eq!(tool(&format!("mcp__agent_hud__{name}")), Some(name));
            assert_eq!(tool(&format!("mcp__other__{name}")), None);
        }
    }

    #[test]
    fn a_start_session_call_is_noted_the_same_way_and_no_ancestors_write_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        record_at(
            &data,
            &none,
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"start_session","tool_input":{}}),
        );
        // No ancestor process, and a bare name that is no Agent HUD server's:
        // nothing is written either way.
        assert!(wrote(&data, std::process::id()).is_empty());
        record_at(
            &data,
            &ancestors,
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"start_session","tool_input":{}}),
        );
        assert!(wrote(&data, std::process::id()).is_empty());
        record_at(
            &data,
            &ancestors,
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"mcp__agent-hud__start_session","tool_input":{"text":"hello"},"cwd":"/w"}),
        );
        for pid in [std::process::id(), 5759, 5777] {
            let notes = wrote(&data, pid);
            assert_eq!(notes.len(), 1, "pid {pid}");
            assert_eq!(notes[0]["tool"], "start_session");
            assert_eq!(notes[0]["sessionId"], "workbuddy:conv-3");
        }
    }

    #[test]
    fn the_second_call_of_a_session_keeps_its_note_when_the_first_ends() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        for (id, text) in [("call-1", "one"), ("call-2", "two")] {
            record_at(
                &data,
                &ancestors,
                json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"mcp__agent-hud__send_message","tool_use_id":id,"tool_input":{"to":"x","text":text},"cwd":"/w"}),
            );
        }
        assert_eq!(wrote(&data, 5759).len(), 2);
        // The first call ends: only its note goes.
        clear(
            &data,
            "workbuddy",
            &json!({"hook_event_name":"PostToolUse","session_id":"conv-3","tool_name":"mcp__agent-hud__send_message","tool_use_id":"call-1","tool_input":{"to":"x","text":"one"}}),
        );
        let left = wrote(&data, 5759);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0]["arguments"]["text"], "two");
        for pid in [std::process::id(), 5777] {
            assert_eq!(wrote(&data, pid).len(), 1, "pid {pid}");
        }
    }

    #[test]
    fn a_failed_call_clears_its_note_too() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        record_at(
            &data,
            &ancestors,
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"mcp__agent-hud__send_message","tool_use_id":"call-9","tool_input":{"to":"x"},"cwd":"/w"}),
        );
        assert_eq!(wrote(&data, 5759).len(), 1);
        clear(
            &data,
            "workbuddy",
            &json!({"hook_event_name":"PostToolUseFailure","session_id":"conv-3","tool_name":"mcp__agent-hud__send_message","tool_use_id":"call-9","tool_input":{"to":"x"}}),
        );
        for pid in [std::process::id(), 5759, 5777] {
            assert!(wrote(&data, pid).is_empty(), "pid {pid}");
        }
    }

    #[test]
    fn a_note_without_a_call_id_is_cleared_by_its_tool_and_session() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        record_at(
            &data,
            &ancestors,
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"mcp__agent-hud__send_message","tool_input":{},"cwd":"/w"}),
        );
        assert_eq!(wrote(&data, 5759).len(), 1);
        clear(
            &data,
            "workbuddy",
            &json!({"hook_event_name":"PostToolUse","session_id":"conv-3","tool_name":"mcp__agent-hud__send_message","tool_input":{}}),
        );
        assert!(wrote(&data, 5759).is_empty());
    }

    #[test]
    fn an_old_note_leaves_when_the_next_one_is_written() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let folder = data.join("hook-channel/calls/5759");
        // The folder the hook writes into must be this user's own, as the
        // hook makes it: under an elevated token (CI's Windows runner) a
        // plain one belongs to Administrators and is refused.
        crate::os::private_directory(&folder).unwrap();
        let old = folder.join("old.json");
        let fresh = folder.join("fresh.json");
        fs::write(
            &old,
            json!({"tool":"send_message","arguments":{},"sessionId":"workbuddy:a","at":1_759_940_000_000i64}).to_string(),
        )
        .unwrap();
        fs::write(
            &fresh,
            json!({"tool":"send_message","arguments":{},"sessionId":"workbuddy:b","at":1_759_999_400_000i64}).to_string(),
        )
        .unwrap();
        record_at(
            &data,
            &ancestors,
            json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"mcp__agent-hud__send_message","tool_input":{}}),
        );
        assert!(!old.exists());
        assert!(fresh.exists());
        assert_eq!(wrote(&data, 5759).len(), 2);
    }

    #[test]
    fn the_folder_of_a_process_that_is_gone_leaves_when_the_next_note_is_written() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let call = json!({"hook_event_name":"PreToolUse","session_id":"conv-3","tool_name":"mcp__agent-hud__send_message","tool_use_id":"call-0","tool_input":{},"cwd":"/w"});
        // A hook that ran from a process of its own, as they all do: its note
        // is under that process's folder alone.
        let hook = || {
            vec![ProcessAncestor {
                pid: Some(999_999_999),
                executable: "hook".into(),
                arguments: vec![],
                bundle: None,
            }]
        };
        record_at(&data, &hook, call.clone());
        let gone = data.join("hook-channel/calls/999999999");
        assert!(gone.join("call-0.json").exists());
        // This test's process runs, and is not one the next note goes under.
        let running = data
            .join("hook-channel/calls")
            .join(std::process::id().to_string());
        crate::os::private_directory(&running).unwrap();
        fs::write(running.join("call-0.json"), "{}").unwrap();
        let others = || ancestors().into_iter().skip(1).collect();
        record_at(&data, &others, call);
        assert!(!gone.exists());
        assert!(running.join("call-0.json").exists());
        for pid in [5759, 5777] {
            assert_eq!(wrote(&data, pid).len(), 1, "pid {pid}");
        }
    }
    #[test]
    fn cursor_before_mcp_execution_requires_server_and_conversation_and_clears_by_call_and_session()
    {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let now = SystemTime::now();
        let args = json!({"to":"codex:33333333-3333-4333-8333-333333333333","text":"hello"});
        // Realistic Grok Build 3.36.4 beforeMCPExecution payload: user-level MCP
        // reports `mcp_server_name: "user-agent-hud"`.
        let begin = json!({
            "hook_event_name": "beforeMCPExecution",
            "conversation_id": "11111111-1111-4111-8111-111111111111",
            "session_id": "11111111-1111-4111-8111-111111111111",
            "mcp_server_name": "user-agent-hud",
            "tool_use_id": "call-example",
            "tool_name": "send_message",
            "tool_input": args.to_string(),
        });
        record(&data, "cursor", &begin, &ancestors, now);
        assert_eq!(
            crate::hooks::mailbox::caller_note(&data, 5759, "send_message", &args, now),
            crate::hooks::mailbox::CallerNote::Found(
                "cursor:11111111-1111-4111-8111-111111111111".into()
            )
        );
        // Legacy exact allowlist entries ("agent-hud", "agent_hud") remain accepted.
        for legacy in ["agent-hud", "agent_hud"] {
            let legacy_payload = json!({
                "hook_event_name": "beforeMCPExecution",
                "conversation_id": "11111111-1111-4111-8111-111111111111",
                "mcp_server_name": legacy,
                "tool_use_id": format!("call-{legacy}"),
                "tool_name": "send_message",
                "tool_input": args.to_string(),
            });
            record(&data, "cursor", &legacy_payload, &ancestors, now);
            clear(&data, "cursor", &legacy_payload);
        }
        // preToolUse's MCP:send_message carries no mcp_server_name -> strictly refused.
        let pre_no_server = json!({
            "hook_event_name": "preToolUse",
            "conversation_id": "11111111-1111-4111-8111-111111111111",
            "tool_use_id": "call-pre",
            "tool_name": "MCP:send_message",
            "tool_input": args,
        });
        record(&data, "cursor", &pre_no_server, &ancestors, now);
        // Similar third-party server names (prefix/suffix/variants) -> strictly refused.
        for foreign_server in [
            "other-server",
            "fake-user-agent-hud",
            "user-agent-hud-evil",
            "project-agent-hud",
            "my-agent-hud",
            "user_agent_hud",
            "agent-hud-2",
        ] {
            let other_server = json!({
                "hook_event_name": "beforeMCPExecution",
                "conversation_id": "11111111-1111-4111-8111-111111111111",
                "mcp_server_name": foreign_server,
                "tool_use_id": format!("call-{foreign_server}"),
                "tool_name": "send_message",
                "tool_input": args.to_string(),
            });
            record(&data, "cursor", &other_server, &ancestors, now);
        }
        // Missing conversation_id (even with session_id) -> refused.
        let missing_conv = json!({
            "hook_event_name": "beforeMCPExecution",
            "session_id": "11111111-1111-4111-8111-111111111111",
            "mcp_server_name": "agent-hud",
            "tool_use_id": "call-no-conv",
            "tool_name": "send_message",
            "tool_input": args.to_string(),
        });
        record(&data, "cursor", &missing_conv, &ancestors, now);
        // Malformed tool_input JSON string -> refused.
        let bad_input = json!({
            "hook_event_name": "beforeMCPExecution",
            "conversation_id": "11111111-1111-4111-8111-111111111111",
            "mcp_server_name": "agent-hud",
            "tool_use_id": "call-bad-json",
            "tool_name": "send_message",
            "tool_input": "{not-json",
        });
        record(&data, "cursor", &bad_input, &ancestors, now);
        assert_eq!(wrote(&data, 5759).len(), 1);

        // Missing or invalid tool_use_id is refused for Cursor (never writes a temp note).
        let missing_id = json!({
            "hook_event_name": "beforeMCPExecution",
            "conversation_id": "11111111-1111-4111-8111-111111111111",
            "mcp_server_name": "agent-hud",
            "tool_name": "send_message",
            "tool_input": args.to_string(),
        });
        record(&data, "cursor", &missing_id, &ancestors, now);
        assert_eq!(wrote(&data, 5759).len(), 1);

        // Missing tool_use_id on afterMCPExecution must NOT bulk-delete existing notes.
        let missing_id_end = json!({
            "hook_event_name": "afterMCPExecution",
            "conversation_id": "11111111-1111-4111-8111-111111111111",
            "mcp_server_name": "agent-hud",
            "tool_name": "send_message",
            "tool_input": args.to_string(),
        });
        clear(&data, "cursor", &missing_id_end);
        assert_eq!(wrote(&data, 5759).len(), 1);

        // Two different Cursor chats sharing the SAME tool_use_id under the same parent
        // write distinct session+call files without overwriting each other, and conflict.
        let second_chat_same_id = json!({
            "hook_event_name": "beforeMCPExecution",
            "conversation_id": "22222222-2222-4222-8222-222222222222",
            "mcp_server_name": "agent-hud",
            "tool_use_id": "call-example",
            "tool_name": "send_message",
            "tool_input": args.to_string(),
        });
        record(&data, "cursor", &second_chat_same_id, &ancestors, now);
        assert_eq!(wrote(&data, 5759).len(), 2);
        assert_eq!(
            crate::hooks::mailbox::caller_note(&data, 5759, "send_message", &args, now),
            crate::hooks::mailbox::CallerNote::Conflict
        );

        // Missing afterMCPExecution expires cleanly after 120s TTL.
        assert_eq!(
            crate::hooks::mailbox::caller_note(
                &data,
                5759,
                "send_message",
                &args,
                now + Duration::from_secs(121)
            ),
            crate::hooks::mailbox::CallerNote::None
        );

        // Clearing the second chat's call leaves the first chat's note intact and uniquely resolvable.
        let second_chat_end = json!({
            "hook_event_name": "afterMCPExecution",
            "conversation_id": "22222222-2222-4222-8222-222222222222",
            "mcp_server_name": "agent-hud",
            "tool_use_id": "call-example",
            "tool_name": "send_message",
            "tool_input": args.to_string(),
        });
        clear(&data, "cursor", &second_chat_end);
        assert_eq!(wrote(&data, 5759).len(), 1);
        assert_eq!(
            crate::hooks::mailbox::caller_note(&data, 5759, "send_message", &args, now),
            crate::hooks::mailbox::CallerNote::Found(
                "cursor:11111111-1111-4111-8111-111111111111".into()
            )
        );

        // afterMCPExecution with matching call_id AND conversation_id clears the first chat too.
        let end = json!({
            "hook_event_name": "afterMCPExecution",
            "conversation_id": "11111111-1111-4111-8111-111111111111",
            "mcp_server_name": "user-agent-hud",
            "tool_use_id": "call-example",
            "tool_name": "send_message",
            "tool_input": args.to_string(),
        });
        clear(&data, "cursor", &end);
        assert_eq!(
            crate::hooks::mailbox::caller_note(&data, 5759, "send_message", &args, now),
            crate::hooks::mailbox::CallerNote::None
        );
    }

    #[test]
    fn cursor_note_filenames_avoid_hyphen_ambiguity_and_windows_case_collisions() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let now = SystemTime::now();
        let args = json!({"to":"codex:1","text":"collision-test"});

        // Hyphen ambiguity: ("a-b", "c") vs ("a", "b-c")
        assert_ne!(cursor_file_name("a-b", "c"), cursor_file_name("a", "b-c"));
        // Windows case-insensitivity: ("Conv-A", "Call-1") vs ("conv-a", "call-1")
        assert_ne!(
            cursor_file_name("Conv-A", "Call-1").to_ascii_lowercase(),
            cursor_file_name("conv-a", "call-1").to_ascii_lowercase()
        );

        let pairs = [
            ("a-b", "c"),
            ("a", "b-c"),
            ("Conv-A", "Call-1"),
            ("conv-a", "call-1"),
        ];
        for (conv, call_id) in pairs {
            let p = json!({
                "hook_event_name": "beforeMCPExecution",
                "conversation_id": conv,
                "mcp_server_name": "user-agent-hud",
                "tool_use_id": call_id,
                "tool_name": "send_message",
                "tool_input": args.to_string(),
            });
            record(&data, "cursor", &p, &ancestors, now);
        }
        assert_eq!(wrote(&data, 5759).len(), 4);

        // Clearing each pair removes only its own file without touching the others.
        for (remaining, (conv, call_id)) in [3usize, 2, 1, 0].into_iter().zip(pairs) {
            let p = json!({
                "hook_event_name": "afterMCPExecution",
                "conversation_id": conv,
                "mcp_server_name": "user-agent-hud",
                "tool_use_id": call_id,
                "tool_name": "send_message",
                "tool_input": args.to_string(),
            });
            clear(&data, "cursor", &p);
            assert_eq!(wrote(&data, 5759).len(), remaining);
        }
    }

    #[test]
    fn cursor_opaque_tool_use_id_supports_spaces_newlines_punctuation_and_rejects_invalid() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let now = SystemTime::now();
        let conv = "11111111-1111-4111-8111-111111111111";
        let args = json!({"to":"codex:target-1","text":"opaque-id-test"});

        // 85-byte opaque ASCII id containing spaces, newline, tab, colons, slashes and dots.
        let opaque_id = "call:opaque/with spaces\tand\nnewline..#1234567890-abcdefghijklmnopqrstuvwxyz-end-85chr";
        assert_eq!(opaque_id.len(), 85);
        assert!(!crate::claude_plugin::valid_name(opaque_id));

        let begin = |id: Value| {
            json!({
                "hook_event_name": "beforeMCPExecution",
                "conversation_id": conv,
                "mcp_server_name": "user-agent-hud",
                "tool_use_id": id,
                "tool_name": "send_message",
                "tool_input": args.to_string(),
            })
        };
        let end = |id: Value| {
            json!({
                "hook_event_name": "afterMCPExecution",
                "conversation_id": conv,
                "mcp_server_name": "user-agent-hud",
                "tool_use_id": id,
                "tool_name": "send_message",
                "tool_input": args.to_string(),
            })
        };

        // 1) Opaque 85-byte id records cleanly, matches caller_note, and never leaks into filename.
        record(&data, "cursor", &begin(json!(opaque_id)), &ancestors, now);
        assert_eq!(wrote(&data, 5759).len(), 1);
        let dir_entries: Vec<String> = fs::read_dir(data.join("hook-channel/calls/5759"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(dir_entries.len(), 1);
        let fname = &dir_entries[0];
        assert!(fname.starts_with("cursor-") && fname.ends_with(".json") && fname.len() == 76);
        assert_eq!(
            crate::hooks::mailbox::caller_note(&data, 5759, "send_message", &args, now),
            crate::hooks::mailbox::CallerNote::Found(format!("cursor:{conv}"))
        );

        // 2) Distinct raw bytes (no trimming/normalization): "id", "id ", " id" never collide.
        for variant in ["id", "id ", " id"] {
            record(&data, "cursor", &begin(json!(variant)), &ancestors, now);
        }
        assert_eq!(wrote(&data, 5759).len(), 4);

        // 3) Invalid ids (missing/null/number/empty/whitespace-only/over-limit) are rejected
        //    on both record and clear (never writing or deleting existing notes).
        let over_limit = "x".repeat(MAX_CURSOR_CALL_ID_BYTES + 1);
        for bad in [
            Value::Null,
            json!(12345),
            json!(""),
            json!("   \t\r\n "),
            json!(over_limit),
        ] {
            record(&data, "cursor", &begin(bad.clone()), &ancestors, now);
            clear(&data, "cursor", &end(bad));
        }
        assert_eq!(wrote(&data, 5759).len(), 4);

        // 4) Clearing each distinct raw id removes only its own note; clearing all reaches None.
        for (left, raw_id) in [(3usize, "id"), (2, "id "), (1, " id"), (0, opaque_id)] {
            clear(&data, "cursor", &end(json!(raw_id)));
            assert_eq!(wrote(&data, 5759).len(), left);
        }
        assert_eq!(
            crate::hooks::mailbox::caller_note(&data, 5759, "send_message", &args, now),
            crate::hooks::mailbox::CallerNote::None
        );
    }

    mod concurrent_calls;
}
