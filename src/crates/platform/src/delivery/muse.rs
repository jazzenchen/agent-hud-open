//! Personal Muse's bridge folder: `~/.local/share/muse-hud-bridge/`, which
//! the agent itself maintains. It writes `status.json` (heartbeat, title,
//! quota — read by the agents crate's account reader and by messaging's
//! live extras) and claims messages from `inbox/`, deleting each file it
//! has taken. Agent HUD writes one file per message there and never
//! expires one: the agent polls from the cloud, on its own schedule.
use super::*;
use serde_json::{json, Value};
use std::{fs, path::Path};

/// The bridge folder under `home`, honouring `XDG_DATA_HOME` as the
/// account reader's data-home base does.
pub fn muse_bridge_directory(home: &Path) -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".local").join("share"))
        .join("muse-hud-bridge")
}

/// What the bridge's status file says about the one session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MuseStatus {
    pub title: Option<String>,
    pub state: Option<String>,
    pub model: Option<String>,
    /// The heartbeat, epoch milliseconds.
    pub updated_at_ms: Option<i64>,
}

/// The status the bridge last wrote in `directory`; none where it has not
/// reported or the file does not read as one.
pub fn muse_status(directory: &Path) -> Option<MuseStatus> {
    let bytes = fs::read(directory.join("status.json")).ok()?;
    if bytes.len() > 256 * 1024 {
        return None;
    }
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    if !value.is_object() {
        return None;
    }
    let text = |key: &str| {
        value[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    Some(MuseStatus {
        title: text("title"),
        state: text("state"),
        model: text("model"),
        updated_at_ms: instant(&value["updated_at"]),
    })
}

/// An instant as RFC 3339 text or epoch milliseconds (or seconds).
fn instant(value: &Value) -> Option<i64> {
    if let Some(text) = value.as_str() {
        return chrono::DateTime::parse_from_rfc3339(text.trim())
            .ok()
            .map(|at| at.timestamp_millis());
    }
    let number = value.as_f64()?;
    Some(if number > 1e12 {
        number as i64
    } else {
        (number * 1000.0) as i64
    })
}

fn inbox_file(directory: &Path, request_id: &str) -> Option<PathBuf> {
    valid_name(request_id).then(|| directory.join("inbox").join(format!("{request_id}.json")))
}

/// Leaves `request` in the bridge inbox for the agent to claim. The file
/// is the message as the agent reads it: who sent it, the words as
/// composed for it, and the id a reply names (`reply_to`).
pub(super) fn leave(
    directory: &Path,
    request: &SendRequest,
    now: SystemTime,
) -> Result<DeliveryState> {
    let file = inbox_file(directory, &request.request_id)
        .ok_or_else(|| Failure::InvalidInput("identity".into()))?;
    let sender = request.sender.as_ref();
    let message = json!({
        "id": request.request_id,
        "from": sender.map(|sender| json!({
            "client": sender.client,
            "session_id": sender.session_id,
        })),
        "from_title": sender.and_then(|sender| sender.title.clone()),
        "text": request.text,
        "reply_to": request.request_id,
        "created_at": chrono::DateTime::<chrono::Utc>::from(now).to_rfc3339(),
    });
    atomic_json(&file, &message)?;
    Ok(DeliveryState::Waiting)
}

/// What became of a message left in the inbox: still there is waiting,
/// gone is claimed by the agent. It never expires here.
pub(super) fn state(
    directory: &Path,
    request_id: &str,
) -> Result<Option<(DeliveryState, Option<String>)>> {
    let Some(file) = inbox_file(directory, request_id) else {
        return Ok(None);
    };
    Ok(Some(if file.is_file() {
        (DeliveryState::Waiting, None)
    } else {
        (DeliveryState::Taken, None)
    }))
}

/// Takes back a message the agent has not claimed yet.
pub(super) fn cancel(directory: &Path, request_id: &str) -> Result<DeliveryState> {
    let file = inbox_file(directory, request_id)
        .ok_or_else(|| Failure::InvalidInput("identity".into()))?;
    match fs::remove_file(&file) {
        Ok(()) => Ok(DeliveryState::Cancelled),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(DeliveryState::Taken),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> SendRequest {
        SendRequest {
            provider: Provider::Muse,
            session_id: "muse:xixi".into(),
            request_id: "msg-1".into(),
            text: "hello".into(),
            form: PromptForm::Labelled,
            operation: Operation::Enqueue,
            expected_turn_id: None,
            model: None,
            reasoning_effort: None,
            permission: None,
            images: Vec::new(),
            sender: Some(RequestSender {
                client: "codex".into(),
                session_id: "thread-1".into(),
                title: Some("Fix it".into()),
            }),
        }
    }

    #[test]
    fn a_message_waits_in_the_inbox_until_claimed_or_taken_back() {
        let home = tempfile::tempdir().unwrap();
        let directory = home.path().join("muse-hud-bridge");
        let now = SystemTime::now();
        assert_eq!(
            leave(&directory, &request(), now).unwrap(),
            DeliveryState::Waiting
        );
        let file = directory.join("inbox/msg-1.json");
        let value: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(value["id"], "msg-1");
        assert_eq!(value["from"]["client"], "codex");
        assert_eq!(value["from"]["session_id"], "thread-1");
        assert_eq!(value["from_title"], "Fix it");
        assert_eq!(value["text"], "hello");
        assert_eq!(value["reply_to"], "msg-1");
        assert!(value["created_at"].as_str().is_some());
        assert_eq!(
            state(&directory, "msg-1").unwrap().unwrap().0,
            DeliveryState::Waiting
        );
        // Claimed: the agent deletes the file it took.
        fs::remove_file(&file).unwrap();
        assert_eq!(
            state(&directory, "msg-1").unwrap().unwrap().0,
            DeliveryState::Taken
        );
        assert_eq!(cancel(&directory, "msg-1").unwrap(), DeliveryState::Taken);
        leave(&directory, &request(), now).unwrap();
        assert_eq!(
            cancel(&directory, "msg-1").unwrap(),
            DeliveryState::Cancelled
        );
        assert!(!file.exists());
    }

    #[test]
    fn the_status_file_reads_as_the_bridge_wrote_it() {
        let home = tempfile::tempdir().unwrap();
        let directory = home.path().join("muse-hud-bridge");
        assert!(muse_status(&directory).is_none());
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("status.json"),
            r#"{"version":1,"updated_at":"2026-12-12T17:00:00+08:00","title":"嘻嘻","state":"idle","model":"Muse Spark"}"#,
        )
        .unwrap();
        let status = muse_status(&directory).unwrap();
        assert_eq!(status.title.as_deref(), Some("嘻嘻"));
        assert_eq!(status.state.as_deref(), Some("idle"));
        assert!(status.updated_at_ms.is_some());
    }
}
