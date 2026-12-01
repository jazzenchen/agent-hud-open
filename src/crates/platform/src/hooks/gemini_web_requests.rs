//! Short-lived browser actions Agent HUD asks of the active Gemini Web bridge
//! through `hook-channel/requests/gemini-web/`: focusing a conversation tab
//! (`open_session`) and opening a new conversation with its first message
//! (`start_session`).
use serde_json::{json, Value};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// How long an observer heartbeat stands; matches `hooks::mailbox::PRESENCE`.
const PRESENCE: Duration = Duration::from_secs(75);
const FOCUS_LIFETIME: Duration = Duration::from_secs(10);
const START_LIFETIME: Duration = Duration::from_secs(60);

/// Result of asking the Gemini Web bridge to start a new conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartOutcome {
    Started(String),
    Refused(String),
    Unavailable(String),
    Uncertain,
}

/// Valid bare Gemini Web conversation id (as `extension/page.js` accepts).
pub fn valid_conversation_id(id: &str) -> bool {
    (6..=116).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn valid_request_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 116
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn millis(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn requests_dir(data: &Path) -> PathBuf {
    data.join("hook-channel")
        .join("requests")
        .join("gemini-web")
}

fn write_atomic(path: &Path, value: &Value) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let bytes = serde_json::to_vec(value)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

/// Whether an active `gemini-web` observer bridge is running now.
pub fn observer_alive(data: &Path, now: SystemTime) -> bool {
    let dir = data.join("hook-channel").join("observers");
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let now = millis(now);
    entries.flatten().any(|entry| {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            return false;
        }
        let Ok(bytes) = fs::read(&path) else {
            return false;
        };
        let Ok(note) = serde_json::from_slice::<Value>(&bytes) else {
            return false;
        };
        note["client"] == "gemini-web"
            && note["at"]
                .as_i64()
                .is_some_and(|at| at <= now + 60_000 && now - at <= PRESENCE.as_millis() as i64)
            && note["pid"]
                .as_i64()
                .and_then(|pid| i32::try_from(pid).ok())
                .is_some_and(|pid| pid > 1 && crate::os::process_runs(pid, None))
    })
}

/// Asks the running Gemini Web bridge to focus `id` (or open it in the served
/// Chrome profile). Returns `Ok(false)` when no bridge runs or it did not
/// confirm within `timeout`, so the caller can fall back to opening the URL.
pub fn ask_focus(data: &Path, id: &str, timeout: Duration) -> Result<bool, String> {
    if !valid_conversation_id(id) {
        return Ok(false);
    }
    let now = SystemTime::now();
    if !observer_alive(data, now) {
        return Ok(false);
    }
    let req_id = format!("focus-{}", uuid::Uuid::new_v4());
    let path = requests_dir(data).join(format!("{req_id}.json"));
    let at = millis(now);
    let payload = json!({
        "id": req_id,
        "action": "focus",
        "session": id,
        "at": at,
        "expiresAt": at.saturating_add(FOCUS_LIFETIME.as_millis() as i64),
    });
    if write_atomic(&path, &payload).is_err() {
        return Ok(false);
    }
    let deadline = Instant::now() + timeout;
    let mut focused = false;
    while Instant::now() < deadline {
        if let Ok(bytes) = fs::read(&path) {
            if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
                if value.get("doneAt").is_some() {
                    focused = true;
                    break;
                }
                if value.get("refused").is_some() || value.get("expiredAt").is_some() {
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(path.with_extension("claim"));
    Ok(focused)
}

/// Asks the running Gemini Web bridge to open a new Gemini conversation,
/// submit `text` as its first prompt, and report back the conversation id.
pub fn ask_start(data: &Path, request_id: &str, text: &str, timeout: Duration) -> StartOutcome {
    if !valid_request_id(request_id) {
        return StartOutcome::Refused("Invalid Gemini Web start request id".into());
    }
    let now = SystemTime::now();
    if !observer_alive(data, now) {
        return StartOutcome::Unavailable(
            "Gemini Web bridge is not connected; keep a Gemini tab open in Chrome".into(),
        );
    }
    let path = requests_dir(data).join(format!("{request_id}.json"));
    let at = millis(now);
    let payload = json!({
        "id": request_id,
        "action": "start",
        "text": text,
        "at": at,
        "expiresAt": at.saturating_add(START_LIFETIME.as_millis() as i64),
    });
    if let Err(error) = write_atomic(&path, &payload) {
        return StartOutcome::Unavailable(format!("Could not queue Gemini Web start: {error}"));
    }
    let deadline = Instant::now() + timeout;
    let mut taken = false;
    while Instant::now() < deadline {
        if let Ok(bytes) = fs::read(&path) {
            if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
                if value.get("takenAt").is_some() {
                    taken = true;
                }
                if let Some(reason) = value["refused"].as_str() {
                    return StartOutcome::Refused(reason.to_owned());
                }
                if let Some(session) = value["sessionId"]
                    .as_str()
                    .filter(|s| valid_conversation_id(s))
                {
                    if value.get("doneAt").is_some() {
                        return StartOutcome::Started(format!("gemini-web:{session}"));
                    }
                }
                if value.get("expiredAt").is_some() {
                    return StartOutcome::Unavailable(
                        "Gemini Web bridge did not pick up the start request in time".into(),
                    );
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    if taken {
        StartOutcome::Uncertain
    } else {
        StartOutcome::Unavailable(
            "Gemini Web bridge did not answer the start request in time".into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_observer(data: &Path) {
        let dir = data.join("hook-channel").join("observers");
        crate::os::private_directory(&dir).unwrap();
        let note = json!({
            "client": "gemini-web",
            "pid": std::process::id(),
            "at": millis(SystemTime::now()),
            "sessions": ["conv123456"],
        });
        fs::write(dir.join("gemini-web@self.json"), note.to_string()).unwrap();
    }

    #[test]
    fn focus_and_start_round_trip_through_request_files() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        crate::os::private_directory(&data).unwrap();
        assert!(!observer_alive(&data, SystemTime::now()));
        write_observer(&data);
        assert!(observer_alive(&data, SystemTime::now()));

        // Simulate bridge settling a start request written by ask_start.
        let data_bg = data.clone();
        let handle = std::thread::spawn(move || {
            let file = requests_dir(&data_bg).join("req-test-1.json");
            for _ in 0..50 {
                if let Ok(bytes) = fs::read(&file) {
                    let mut v: Value = serde_json::from_slice(&bytes).unwrap();
                    v["takenAt"] = json!(1);
                    v["sessionId"] = json!("newconv9988");
                    v["doneAt"] = json!(2);
                    write_atomic(&file, &v).unwrap();
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let outcome = ask_start(&data, "req-test-1", "Hello Gemini", Duration::from_secs(3));
        handle.join().unwrap();
        assert_eq!(
            outcome,
            StartOutcome::Started("gemini-web:newconv9988".into())
        );
    }
}
