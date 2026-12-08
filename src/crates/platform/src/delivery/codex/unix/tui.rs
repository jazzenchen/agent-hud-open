//! Sends into a thread a Codex CLI terminal (TUI) has loaded, through the
//! shared daemon: the thread must be loaded and its TUI's loopback listener
//! alive before any turn is started, steered or interrupted.
use super::*;
use std::net::{SocketAddr, TcpStream};

/// Whether a Codex in a terminal has `thread` loaded now, its listener alive:
/// a message to it may name a model, thinking and permission level.
pub(crate) fn attached(data: &Path, thread: &str, timeout: Duration) -> bool {
    Cli::connect(
        &data.join("app-server-control/app-server-control.sock"),
        timeout,
    )
    .and_then(|mut connection| attach(&mut connection, thread))
    .is_ok_and(|terminal| terminal)
}

/// Whether the daemon has `thread` loaded now, whether or not a terminal is
/// on it.
pub(crate) fn loaded(data: &Path, thread: &str, timeout: Duration) -> bool {
    Cli::connect(
        &data.join("app-server-control/app-server-control.sock"),
        timeout,
    )
    .and_then(|mut connection| attach(&mut connection, thread))
    .is_ok()
}

/// Whether a Codex in a terminal has `thread` loaded now (`attached`).
pub(in crate::delivery) fn takes_choices(data: &Path, thread: &str) -> bool {
    valid_uuid(thread) && attached(data, thread, Duration::from_millis(1500))
}

/// Whether the shared daemon has `thread` loaded, a terminal on it or not
/// (`loaded`): one Agent HUD started there has none, and is stopped.
pub(in crate::delivery) fn daemon_holds(data: &Path, thread: &str) -> bool {
    valid_uuid(thread) && loaded(data, thread, Duration::from_millis(1500))
}

pub(super) fn cli(
    data: &Path,
    target: &SessionTarget,
    request: &SendRequest,
    thread: &str,
    timeout: Duration,
) -> Result<Receipt> {
    let mut connection = Cli::connect(
        &data.join("app-server-control/app-server-control.sock"),
        timeout,
    )?;
    let input = super::turns::turn_input(request);
    let message_id = format!("agent-hud:{}", request.request_id);
    let terminal = attach(&mut connection, thread)?;
    let mut selected = request.operation;
    let mut expected = request.expected_turn_id.clone();
    if selected == Operation::Automatic
        || (matches!(selected, Operation::Interrupt | Operation::Steer) && expected.is_none())
    {
        let state = connection.request(
            "thread/read",
            json!({"threadId":thread,"includeTurns":false}),
            false,
        )?;
        if state["thread"]["id"]
            .as_str()
            .and_then(|id| uuid::Uuid::parse_str(id).ok())
            != uuid::Uuid::parse_str(thread).ok()
        {
            return Err(Failure::Protocol("CLI thread identity".into()));
        }
        match state["thread"]["status"]["type"].as_str() {
            Some("idle") if selected == Operation::Automatic => selected = Operation::Start,
            Some("idle") if selected == Operation::Steer => {
                return Err(Failure::Rejected(NO_TURN_TO_STEER.into()))
            }
            Some("active") => {
                let page=connection.request("thread/turns/list",json!({"threadId":thread,"limit":1,"sortDirection":"desc","itemsView":"notLoaded"}),false)?;
                let turn = page["data"]
                    .as_array()
                    .and_then(|v| v.first())
                    .ok_or_else(|| Failure::Protocol("CLI active turn".into()))?;
                if turn["status"] != "inProgress" {
                    return Err(Failure::Protocol("CLI active turn status".into()));
                }
                expected = Some(
                    turn["id"]
                        .as_str()
                        .filter(|v| !v.is_empty())
                        .ok_or_else(|| Failure::Protocol("CLI turn identity".into()))?
                        .into(),
                );
                if selected == Operation::Automatic {
                    selected = Operation::Steer;
                }
            }
            Some("systemError") => {
                return Err(Failure::Rejected(
                    "The CLI thread is in an error state".into(),
                ))
            }
            _ => return Err(Failure::Unavailable("No current CLI turn".into())),
        }
    }
    // A thread the daemon runs with no terminal on it (one Agent HUD
    // started there) takes a message into its turn in progress, and is
    // stopped; everything else waits in Codex's queue, as before.
    if !terminal && !matches!(selected, Operation::Steer | Operation::Interrupt) {
        return Err(Failure::Unavailable(NO_TERMINAL.into()));
    }
    let choices = request.model.is_some() || request.sets_session();
    if choices && selected != Operation::Start {
        return Err(Failure::Unsupported(
            "A turn in progress keeps its model, thinking and permission level; send it once the turn ends".into(),
        ));
    }
    let mut start = json!({"threadId":thread,"clientUserMessageId":message_id,"input":input});
    super::turns::turn_choices(&mut start, request);
    let (state, turn) = match selected {
        Operation::Start => connection.mutation("turn/start", start, |value| {
            Ok((
                DeliveryState::Started,
                Some(nonempty(&value["turn"]["id"])?),
            ))
        }),
        Operation::Steer => {
            let expected =
                expected.ok_or_else(|| Failure::InvalidInput("expectedTurnId".into()))?;
            connection.mutation("turn/steer",json!({"threadId":thread,"expectedTurnId":expected,"clientUserMessageId":message_id,"input":input}),|value|{
                let turn=nonempty(&value["turnId"])?;if turn!=expected{return Err(Failure::Protocol("Steer turn changed".into()));}Ok((DeliveryState::Steered,Some(turn)))})
        }
        Operation::Interrupt => {
            let expected =
                expected.ok_or_else(|| Failure::InvalidInput("expectedTurnId".into()))?;
            connection.mutation(
                "turn/interrupt",
                json!({"threadId":thread,"turnId":expected}),
                |_| Ok((DeliveryState::Interrupted, Some(expected))),
            )
        }
        _ => Err(Failure::Unsupported("CLI operation".into())),
    }?;
    Ok(base_receipt(target, request, state, turn, None))
}
const NO_TERMINAL: &str = "No attached native CLI TUI";

/// The thread is loaded in the shared daemon. True where a terminal's Codex
/// (its `codex_tui` server) is attached to it, its loopback listener alive;
/// false where the daemon runs it with no terminal, as it does a thread
/// Agent HUD started there: the daemon is its writer, and takes a steer for
/// it from any connection (Linux, Codex 0.174, 2026-12-06).
fn attach(connection: &mut Cli, thread: &str) -> Result<bool> {
    let mut cursor: Option<String> = None;
    let mut loaded = false;
    let mut seen = std::collections::HashSet::new();
    loop {
        let page = connection.request(
            "thread/loaded/list",
            cursor
                .as_ref()
                .map(|cursor| json!({"cursor":cursor}))
                .unwrap_or_else(|| json!({})),
            false,
        )?;
        let ids = page["data"]
            .as_array()
            .ok_or_else(|| Failure::Protocol("CLI loaded threads".into()))?;
        if ids
            .iter()
            .filter_map(Value::as_str)
            .any(|id| uuid::Uuid::parse_str(id).ok() == uuid::Uuid::parse_str(thread).ok())
        {
            loaded = true;
            break;
        }
        cursor = page["nextCursor"].as_str().map(str::to_owned);
        let Some(next) = &cursor else {
            break;
        };
        if !seen.insert(next.clone()) {
            return Err(Failure::Protocol("CLI repeated page cursor".into()));
        }
    }
    if !loaded {
        return Err(Failure::Unavailable("No loaded CLI thread".into()));
    }
    let inventory = connection.request(
        "mcpServerStatus/list",
        json!({"threadId":thread,"serverName":"codex_tui","detail":"toolsAndAuthOnly","limit":1}),
        false,
    )?;
    let servers = inventory["data"].as_array().filter(|v| v.len() == 1);
    let Some(servers) = servers.filter(|v| v[0]["name"] == "codex_tui") else {
        return Ok(false);
    };
    let origin = servers[0]["httpOrigin"]
        .as_str()
        .ok_or_else(|| Failure::Protocol("CLI TUI origin".into()))?;
    let port = loopback_port(origin)?;
    let remaining = connection.socket.get_ref().inner.remaining();
    if remaining.is_zero() {
        return Err(Failure::TimedOut);
    }
    TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), remaining)
        .map_err(|_| Failure::Unavailable("CLI TUI listener is not alive".into()))?;
    Ok(true)
}
fn nonempty(value: &Value) -> Result<String> {
    value
        .as_str()
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| Failure::Protocol("Native turn identity".into()))
}
fn loopback_port(origin: &str) -> Result<u16> {
    let value = origin
        .strip_prefix("http://127.0.0.1:")
        .ok_or_else(|| Failure::Unavailable("CLI TUI must be loopback HTTP".into()))?;
    let value = value.strip_suffix('/').unwrap_or(value);
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Failure::Unavailable("Invalid CLI TUI origin".into()));
    }
    value
        .parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .ok_or_else(|| Failure::Unavailable("Invalid CLI TUI port".into()))
}
