//! Codex Desktop owner operations, shared by its Unix socket and Windows pipe.
//! The wire methods are the installed desktop app's own; no app-server is
//! started or resumed to stand in for a conversation already running.
use super::*;
use crate::clients::codex::desktop_io::{DesktopIpc, IpcError};
use serde_json::{json, Value};
use std::path::Path;

impl From<IpcError> for Failure {
    fn from(value: IpcError) -> Self {
        match value {
            IpcError::Unavailable => Self::Unavailable("Native owner socket".into()),
            IpcError::TimedOut => Self::TimedOut,
            IpcError::Protocol => Self::Protocol("Desktop IPC".into()),
            IpcError::Rejected(reason) => Self::Rejected(reason),
        }
    }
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

/// Whether the desktop app has `thread` open now; false where it does not
/// answer. Asked where a terminal's Codex may hold it instead.
#[cfg(unix)]
pub(super) fn owns(data: &Path, thread: &str, timeout: Duration) -> bool {
    owner_of(data, thread, timeout).is_some()
}

/// Whether the desktop app is running a turn of `thread` now, read from the
/// app's own state of it (followed for one snapshot, then left); false
/// where it does not have the thread open or does not say.
pub(super) fn running_a_turn(data: &Path, thread: &str, timeout: Duration) -> bool {
    let Some((mut connection, client, owner)) = owner_of(data, thread, timeout) else {
        return false;
    };
    desktop_snapshot(&mut connection, &client, &owner, thread)
        .is_ok_and(|state| turn_in_progress(&state))
}

/// Whether the app's state of a thread has a turn in progress.
pub(super) fn turn_in_progress(state: &Value) -> bool {
    super::current_desktop_turn(state)
        .ok()
        .flatten()
        .is_some_and(|(_, status)| status == "inProgress")
}

pub(super) fn base_receipt(
    target: &SessionTarget,
    request: &SendRequest,
    state: DeliveryState,
    turn: Option<String>,
    owner: Option<String>,
) -> Receipt {
    Receipt {
        provider: Provider::Codex,
        session_id: target.session_id.clone(),
        thread_id: target.thread_id.clone(),
        request_id: request.request_id.clone(),
        client_request_id: format!("agent-hud:{}", request.request_id),
        turn_id: turn,
        owner_client_id: owner,
        state,
        at_ms: millis(SystemTime::now()),
        reason: None,
    }
}
pub(super) fn deliver(
    data: &Path,
    target: &SessionTarget,
    request: &SendRequest,
    thread: &str,
    timeout: Duration,
) -> Result<Option<Receipt>> {
    let mut connection =
        match DesktopIpc::connect(&crate::clients::codex::desktop_io::endpoint(data), timeout) {
            Ok(value) => value,
            Err(IpcError::Unavailable) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
    let initialized = connection.request(
        "initialize",
        0,
        "initializing-client",
        None,
        json!({"clientType":"agent-hud"}),
        None,
    )?;
    let client = initialized["result"]["clientId"]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| Failure::Protocol("Desktop initialization identity".into()))?
        .to_string();
    let discovery = match connection.request(
        "thread-owner-discovery",
        1,
        &client,
        None,
        json!({"hostId":"local","conversationId":thread}),
        None,
    ) {
        Ok(value) => value,
        Err(IpcError::Rejected(reason)) if reason == "no-client-found" => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let owner = discovery["handledByClientId"]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| Failure::Protocol("Desktop owner identity".into()))?
        .to_string();
    if request.operation == Operation::Interrupt {
        return Err(Failure::Unsupported("The original Desktop adapter exposes no verified interrupt operation; CLI fallback is forbidden while Desktop owns the thread".into()));
    }
    // The turn a steer goes into: the one it names, or else the one in progress.
    let mut expected = request.expected_turn_id.clone();
    let selected = if request.operation == Operation::Automatic {
        let state = desktop_snapshot(&mut connection, &client, &owner, thread)?;
        if super::current_desktop_turn(&state)?.is_some_and(|(_, status)| status == "inProgress") {
            Operation::Steer
        } else {
            Operation::Start
        }
    } else {
        if request.operation == Operation::Steer {
            let state = desktop_snapshot(&mut connection, &client, &owner, thread)?;
            let current = super::current_desktop_turn(&state)?
                .filter(|(_, status)| status == "inProgress")
                .map(|(turn, _)| turn);
            match (&expected, current) {
                (None, Some(turn)) => expected = Some(turn),
                (None, None) => return Err(Failure::Rejected(NO_TURN_TO_STEER.into())),
                (Some(named), Some(turn)) if *named == turn => {}
                _ => {
                    return Err(Failure::Rejected(
                        "Desktop no longer owns the expected active turn".into(),
                    ))
                }
            }
        }
        request.operation
    };
    connection.renew(timeout);
    let message_id = format!("agent-hud:{}", request.request_id);
    let input = json!([{"type":"text","text":request.text,"text_elements":[]}]);
    let (method, version, params) = match selected {
        Operation::Start => (
            "thread-follower-start-turn",
            2,
            json!({"conversationId":thread,"turnStart":{"request":{"threadId":thread,"clientUserMessageId":message_id,"input":input},"context":{"inheritThreadSettings":true}}}),
        ),
        Operation::Steer => (
            "thread-follower-steer-turn",
            1,
            json!({"conversationId":thread,"clientUserMessageId":message_id,"input":input,"attachments":[],"restoreMessage":{"id":message_id,"text":request.text,"createdAt":millis(SystemTime::now()),"context":{"prompt":request.text,"addedFiles":[],"fileAttachments":[],"ideContext":null,"imageAttachments":[],"commentAttachments":[]}}}),
        ),
        _ => return Err(Failure::Unsupported("Desktop operation".into())),
    };
    let mut wrote = false;
    let response = connection
        .request(
            method,
            version,
            &client,
            Some(&owner),
            params,
            Some(&mut || wrote = true),
        )
        .map_err(|error| match &error {
            IpcError::Rejected(reason)
                if !matches!(
                    reason.as_str(),
                    "request-timeout" | "server-closed" | "client-disconnected"
                ) =>
            {
                Failure::from(error)
            }
            _ if wrote => Failure::AcceptanceUncertain,
            _ => Failure::from(error),
        })?;
    if response["handledByClientId"] != owner {
        return Err(Failure::AcceptanceUncertain);
    }
    let accepted = &response["result"]["result"];
    let turn = if selected == Operation::Start {
        accepted["turn"]["id"].as_str()
    } else {
        accepted["turnId"].as_str()
    }
    .filter(|v| !v.is_empty())
    .ok_or(Failure::AcceptanceUncertain)?;
    if request.operation == Operation::Steer && expected.as_deref() != Some(turn) {
        return Err(Failure::AcceptanceUncertain);
    }
    Ok(Some(base_receipt(
        target,
        request,
        if selected == Operation::Steer {
            DeliveryState::Steered
        } else {
            DeliveryState::Started
        },
        Some(turn.into()),
        Some(owner),
    )))
}
fn desktop_snapshot(
    connection: &mut DesktopIpc,
    client: &str,
    owner: &str,
    thread: &str,
) -> Result<Value> {
    let follow = |value| json!({"type":"broadcast","method":"thread-stream-following-changed","version":1,"sourceClientId":client,"targetClientIds":[owner],"params":{"hostId":"local","conversationId":thread,"following":value}});
    connection.post(follow(true))?;
    let result = (|| loop {
        let value = connection.receive_with_limit(64 * 1024 * 1024)?;
        if connection.decline_discovery(&value)? {
            continue;
        }
        if value["type"] != "broadcast"
            || value["method"] != "thread-stream-state-changed"
            || value["sourceClientId"] != owner
            || value["params"]["hostId"] != "local"
            || value["params"]["conversationId"] != thread
        {
            continue;
        }
        // 13 is what Codex in ChatGPT.app 157 sends; its state carries the
        // canonical turn history `current_desktop_turn` already reads.
        if !matches!(value["version"].as_i64(), Some(11 | 13)) {
            return Err(Failure::Protocol("Desktop stream version".into()));
        }
        let change = &value["params"]["change"];
        if change["type"] != "snapshot" {
            continue;
        }
        if !change["conversationState"].is_object() {
            return Err(Failure::Protocol("Desktop state".into()));
        }
        return Ok(change["conversationState"].clone());
    })();
    // No standing subscription or second state collector is retained by sending.
    let _ = connection.post(follow(false));
    result
}

#[cfg(test)]
mod tests {
    use super::turn_in_progress;
    use serde_json::json;

    /// With the command line alone chosen, a thread is refused only while
    /// the desktop app runs a turn of it: an idle one open in the app goes
    /// into Codex's queue, and a state the app does not give refuses nothing.
    #[test]
    fn only_a_turn_in_progress_counts_as_busy() {
        let running = json!({"turns": [{"id": "t1", "status": "completed"}, {"id": "t2", "status": "inProgress"}]});
        assert!(turn_in_progress(&running));
        let idle = json!({"turns": [{"id": "t1", "status": "completed"}]});
        assert!(!turn_in_progress(&idle));
        assert!(!turn_in_progress(&json!({"turns": []})));
        assert!(!turn_in_progress(&json!({})));
    }
}
