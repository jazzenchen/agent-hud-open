//! What the callback listener does with a callback, on either transport:
//! waits for the HUD's answer to a permission request, takes over an event
//! the callback could not write itself, and tells whether a request settles
//! in the client's own transcript.
use super::{now_ms, reminders, reviewer};
use agent_hud_agents::HookEvent;
use agent_hud_core::requests::Requests;

/// Waits for the HUD's answer to a permission request a client's hook sent,
/// while `keep_waiting` holds and until the request's deadline. None when the
/// request is not one, its reviewer is not the user, or no answer came.
pub(super) fn wait_for_answer(
    data: &std::path::Path,
    requests: &Requests,
    reminders: &reminders::Reminders,
    source: &str,
    flag: &str,
    payload: &serde_json::Value,
    keep_waiting: impl Fn() -> bool,
) -> Option<serde_json::Value> {
    if source.starts_with("custom-") {
        let ticket = super::custom::ask(data, source, payload, requests)?;
        let id = ticket.id.clone();
        let answer = wait(requests, ticket, keep_waiting, now_ms);
        requests.settle_native(&id);
        return answer;
    }
    let request = agent_hud_agents::parse_request(source, payload).ok()??;
    if request.requires_user_reviewer && !reviewer::is_user(requests, &request.source, payload) {
        return None;
    }
    // Approved automatically for its client: the HUD's Allow, with no card.
    // Questions and plans still wait for the user.
    if request.kind == "permission"
        && requests.auto_approves(&request.source, payload[super::CLIENT_KEY].as_str())
    {
        return request
            .response(&serde_json::json!({"kind":"allow"}))
            .ok()
            .flatten();
    }
    reminders.record(source, flag, payload);
    let ticket = requests.register(request, now_ms());
    wait(requests, ticket, keep_waiting, now_ms)
}
fn wait(
    requests: &Requests,
    ticket: agent_hud_core::requests::Ticket,
    keep_waiting: impl Fn() -> bool,
    now_ms: impl Fn() -> i64,
) -> Option<serde_json::Value> {
    let response = loop {
        if !keep_waiting() {
            break None;
        }
        match ticket
            .response
            .recv_timeout(std::time::Duration::from_millis(100))
        {
            Ok(response) => break response,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break None,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                let now = now_ms();
                // An answer can remove the card just after the poll timed
                // out. Both answering and expiry send the result through
                // the ticket, so keep reading it even if the card is gone.
                if requests.deadline(&ticket.id).is_some_and(|end| now >= end) {
                    requests.expire(now);
                }
            }
        }
    };
    requests.cancel(&ticket.id);
    response
}

/// The event a callback hands over the channel because it could not write
/// it to the inbox (`entry`): only one the named client's hooks report.
pub(crate) fn handed_event(source: &str, payload: &serde_json::Value) -> Option<HookEvent> {
    let event: HookEvent = serde_json::from_value(payload.get("event")?.clone()).ok()?;
    let (id, _) = agent_hud_agents::hooks::hooks_of(source).ok()?;
    let reported = matches!(
        event.kind.as_str(),
        "origin" | "thread" | "attention" | "compaction" | "completion" | "session-observation"
    );
    (event.source == id && reported).then_some(event)
}

/// Whether the client's transcript shows a permission request answered in
/// its own window, so a waiting callback can stop waiting for the HUD.
pub(crate) fn settles_in_transcript(source: &str) -> bool {
    agent_hud_agents::hooks::hooks_of(source)
        .ok()
        .and_then(|(_, hooks)| hooks.permission.as_ref())
        .is_some_and(|permission| permission.settles_in_transcript)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_hud_core::requests::AutoApprove;
    use serde_json::json;

    fn claude_asks(client: Option<&str>) -> serde_json::Value {
        let mut payload = json!({"session_id": "s1", "cwd": "/w",
            "hook_event_name": "PermissionRequest", "tool_name": "Bash",
            "tool_input": {"command": "cargo test"}});
        if let Some(client) = client {
            payload[super::super::CLIENT_KEY] = json!(client);
        }
        payload
    }

    #[test]
    fn an_answer_between_a_poll_timeout_and_the_deadline_check_reaches_the_hook() {
        let requests = Requests::default();
        let request = agent_hud_agents::parse_request("claude", &claude_asks(None))
            .unwrap()
            .unwrap();
        let ticket = requests.register(request, 0);
        let id = ticket.id.clone();
        let reply = wait(
            &requests,
            ticket,
            || true,
            || {
                // The poll timed out. Answer before the listener checks the
                // deadline. The card is gone but its channel holds the reply.
                requests.answer(&id, &json!({"kind":"allow"}), 1).unwrap();
                assert_eq!(requests.deadline(&id), None);
                2
            },
        );
        assert_eq!(
            reply.unwrap()["hookSpecificOutput"]["decision"]["behavior"],
            "allow"
        );
    }

    #[test]
    fn a_callback_deadline_closes_the_request_as_a_timeout_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = agent_hud_core::AgentHudCore::new(vec![], dir.path().join("data"));
        let (tx, rx) = std::sync::mpsc::channel();
        core.on_standard_event(move |event| tx.send(event).unwrap());
        let requests = core.requests();
        requests.set_hold_ms(1);
        assert!(wait_for_answer(
            std::path::Path::new("."),
            &requests,
            &reminders::Reminders::default(),
            "claude",
            "--permission-hook",
            &claude_asks(None),
            || true
        )
        .is_none());
        let open = rx.try_recv().unwrap();
        let close = rx.try_recv().unwrap();
        assert_eq!(
            open.metadata()["request_id"],
            close.metadata()["request_id"]
        );
        assert_eq!(close.metadata()["answered_by"], "timeout");
        assert!(rx.try_recv().is_err());
    }

    /// Approved automatically: Claude Code hears Allow at once, with no
    /// card; a client it is off for still waits for the user.
    #[test]
    fn an_approved_client_hears_allow_at_once() {
        let requests = Requests::default();
        let reminders = reminders::Reminders::default();
        requests.set_auto_approve(AutoApprove::from_settings(&json!({
            "autoApprove": true,
            "autoApproveOff": ["claude-desktop"],
        })));
        let ask = |client| {
            wait_for_answer(
                std::path::Path::new("."),
                &requests,
                &reminders,
                "claude",
                "--permission-hook",
                &claude_asks(client),
                || false,
            )
        };
        let reply = ask(Some("claude")).unwrap();
        assert_eq!(reply["hookSpecificOutput"]["decision"]["behavior"], "allow");
        // Off for Claude Desktop: no answer comes, the user is asked.
        assert!(ask(Some("claude-desktop")).is_none());
        requests.set_auto_approve(AutoApprove::default());
        assert!(ask(Some("claude")).is_none());
    }
}
