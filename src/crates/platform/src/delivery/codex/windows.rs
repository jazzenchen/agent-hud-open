//! Codex on Windows: the desktop app's owner pipe, and Codex's queue through
//! a short-lived app-server, which takes a message or a start whenever the
//! pipe is not there. Windows has no shared CLI daemon, so a thread only a
//! terminal CLI holds takes no steer here, and nothing is interrupted.
use super::*;

/// Agent HUD sends to Codex on this host.
pub(crate) const SUPPORTED: bool = true;
/// No shared CLI daemon runs on Windows.
pub(crate) const SHARED_DAEMON: bool = false;

/// Never answers here: Windows has no shared daemon.
pub(crate) fn daemon_answers(_data: &Path) -> bool {
    false
}

/// Nothing to start here.
pub(crate) fn start_daemon(_codex: &Path) -> std::result::Result<(), String> {
    Err("Codex has no shared background service on Windows".into())
}
/// A new thread's first message goes through Codex's queue here, which the
/// app that opens the thread runs in its own model: none can be named.
pub(crate) const MODEL_AT_START: bool = false;
/// What a send may ask for: start and steer through the desktop app, a start
/// through Codex's queue without it, and the queue itself. Interrupt is not offered.
pub(crate) const OPERATIONS: &[Operation] = &[
    Operation::Automatic,
    Operation::Start,
    Operation::Steer,
    Operation::Enqueue,
];

/// Whether the desktop app's owner pipe answers a connection, closed at
/// once. The current desktop app no longer opens it (#178).
pub(super) fn steer_owner(data: &Path) -> bool {
    use crate::clients::codex::desktop_io::{endpoint, LocalSocket};
    LocalSocket::connect(&endpoint(data), Duration::from_millis(300)).is_ok()
}

/// Windows has no shared daemon to take a message's choices.
pub(super) fn takes_choices(_data: &Path, _thread: &str) -> bool {
    false
}

/// Nor a daemon to hold a thread.
pub(super) fn daemon_holds(_data: &Path, _thread: &str) -> bool {
    false
}

pub(super) fn deliver(
    data: &Path,
    target: &SessionTarget,
    request: &SendRequest,
    timeout: Duration,
    queue: Option<&QueueRoute>,
) -> Result<Receipt> {
    let thread = target
        .thread_id
        .as_deref()
        .filter(|thread| valid_uuid(thread))
        .ok_or_else(|| Failure::InvalidInput("Codex thread identity".into()))?;
    // Windows has no shared daemon: the desktop app and the queue run a
    // message in their own model and settings.
    if request.model.is_some() || request.sets_session() {
        return Err(Failure::Unsupported(
            "Codex on Windows runs a message in the desktop app's own model and settings".into(),
        ));
    }
    use agent_hud_agents::brand::Kind;
    let pinned = crate::delivery::codex_chosen::pinned();
    // Only the desktop app chosen: its pipe, else Codex's queue as below,
    // which the app runs; both are the app's. Neither steers nor stops.
    if pinned == Some(Kind::Desktop)
        && matches!(request.operation, Operation::Steer | Operation::Interrupt)
    {
        return Err(crate::delivery::codex_chosen::not_on_chosen(Kind::Desktop));
    }
    // Only the command line chosen: Codex's queue alone, which neither
    // steers nor stops a turn.
    if pinned == Some(Kind::Cli)
        && matches!(request.operation, Operation::Steer | Operation::Interrupt)
    {
        return Err(crate::delivery::codex_chosen::not_on_chosen(Kind::Cli));
    }
    // Any thread goes into Codex's queue, as below; one the desktop app has
    // open runs there after its current turn (owner, 「保持现状」).
    if request.operation != Operation::Enqueue && pinned != Some(Kind::Cli) {
        // Only a proven absence before anything was written lets a message go
        // another way, as on macOS and Linux. The current desktop app no
        // longer opens its pipe (#178): a message or a start then goes into
        // Codex's queue, which the app that has the thread open takes as its
        // next turn. A steer has nowhere else to go.
        let direct =
            super::desktop::deliver(data, target, request, thread, timeout).and_then(|receipt| {
                receipt.ok_or_else(|| {
                    Failure::Unavailable(
                        "No active Codex Desktop owner; Windows CLI owner control is unavailable"
                            .into(),
                    )
                })
            });
        match direct {
            Err(Failure::Unavailable(_))
                if matches!(request.operation, Operation::Automatic | Operation::Start) => {}
            result => return result,
        }
    }
    let route = queue.ok_or_else(|| Failure::Unavailable("Codex executable".into()))?;
    let message_id = format!("agent-hud:{}", request.request_id);
    enqueue_stdio(route, data, thread, &request.text, &message_id, timeout)?;
    Ok(Receipt {
        provider: Provider::Codex,
        session_id: target.session_id.clone(),
        thread_id: target.thread_id.clone(),
        request_id: request.request_id.clone(),
        client_request_id: message_id,
        turn_id: None,
        owner_client_id: None,
        state: DeliveryState::Queued,
        at_ms: millis(SystemTime::now()),
        reason: super::queued_reason(data, thread, &route.applications),
    })
}

/// Windows has no shared CLI daemon to start a thread in: the caller starts
/// it through a short-lived app-server, with or without the desktop app.
pub(crate) fn start_in_daemon(
    _data: &Path,
    _folder: &Path,
    _request: &StartRequest,
    _message_id: &str,
    _timeout: Duration,
) -> Option<Result<StartReceipt>> {
    None
}

/// Queues a new thread's first message through a short-lived app-server.
pub(crate) fn queue_created(
    route: &QueueRoute,
    data: &Path,
    thread: &str,
    text: &str,
    message_id: &str,
    timeout: Duration,
) -> Result<()> {
    enqueue_stdio(route, data, thread, text, message_id, timeout)
}

/// Codex keeps what is queued after a turn that was stopped; with no shared
/// daemon here nothing releases it.
pub(crate) fn release_queue(_data: &Path, _thread: &str) -> bool {
    false
}
