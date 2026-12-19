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

/// The messaging tools a caller is needed for; the descriptors' matcher runs
/// the hook for these alone.
const TOOLS: &[&str] = &["send_message", "start_session"];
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

/// The client's own id for the call, safe as a file name, if the payload
/// carries one.
fn call(payload: &Value) -> Option<&str> {
    payload["tool_use_id"]
        .as_str()
        .filter(|id| crate::claude_plugin::valid_name(id))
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

/// Writes the note for `payload`, a `PreToolUse` of a messaging tool, under
/// each process that may have started the relay. A payload of another event,
/// a tool that sends nothing, or a session the payload does not name safely,
/// writes nothing.
pub(super) fn record(
    data: &Path,
    source: &str,
    payload: &Value,
    parents: &dyn Fn() -> Vec<ProcessAncestor>,
    now: SystemTime,
) {
    let Some(tool) = payload["tool_name"].as_str().and_then(tool) else {
        return;
    };
    let Some(raw) = payload["session_id"]
        .as_str()
        .filter(|id| crate::claude_plugin::valid_name(id))
    else {
        return;
    };
    let at = millis(now);
    let note = json!({
        "tool": tool,
        "arguments": payload["tool_input"].clone(),
        "sessionId": agent_hud_agents::hooks::session_id(source, raw),
        "at": at,
    });
    let file = name(payload, at);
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

/// The notes a payload's call left, from every process's calls folder: those
/// the `record()` wrote for this call.
fn named(data: &Path, payload: &Value) -> Vec<PathBuf> {
    let Some(file) = call(payload).map(|id| format!("{id}.json")) else {
        return Vec::new();
    };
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
/// same tool in the same session keeps its own. A payload without the call id
/// falls back to the `(tool, session)` pair, which is all it says.
pub(super) fn clear(data: &Path, source: &str, payload: &Value) {
    let Some(tool) = payload["tool_name"].as_str().and_then(tool) else {
        return;
    };
    let Some(raw) = payload["session_id"]
        .as_str()
        .filter(|id| crate::claude_plugin::valid_name(id))
    else {
        return;
    };
    let called = named(data, payload);
    if !called.is_empty() {
        for path in called {
            let _ = fs::remove_file(path);
        }
        return;
    }
    let session = agent_hud_agents::hooks::session_id(source, raw);
    let arguments = &payload["tool_input"];
    for path in notes(data) {
        let matched = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|n| {
                n["tool"].as_str() == Some(tool)
                    && n["sessionId"].as_str() == Some(&session)
                    && n["arguments"] == *arguments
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
}
