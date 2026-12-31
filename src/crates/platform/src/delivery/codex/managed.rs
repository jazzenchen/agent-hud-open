//! Keep one connection for each HUD turn. For a Desktop turn the shared
//! daemon checks the native turn id before accepting a control.
use super::*;
use process::StdioServer;
use serde_json::json;
use std::{path::PathBuf, sync::mpsc};

struct Control {
    operation: Operation,
    text: String,
    reply: mpsc::Sender<Result<()>>,
}
struct Live {
    data: PathBuf,
    thread: String,
    turn: String,
    sender: mpsc::Sender<Control>,
}
static LIVE: Mutex<Vec<Live>> = Mutex::new(Vec::new());

pub(in crate::delivery) fn turns(data: &Path) -> std::collections::BTreeMap<String, String> {
    let mut turns = shared::turns(data);
    turns.extend(
        LIVE.lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|live| live.data == data)
            .map(|live| (live.thread.clone(), live.turn.clone())),
    );
    turns
}

pub(super) fn owns(data: &Path, thread: &str, turn: &str) -> bool {
    LIVE.lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|live| live.data == data && live.thread == thread && live.turn == turn)
}

pub(in crate::delivery) fn current(data: &Path, thread: &str) -> Option<String> {
    LIVE.lock()
        .ok()?
        .iter()
        .find(|live| live.data == data && live.thread == thread)
        .map(|live| live.turn.clone())
        .or_else(|| shared::current(data, thread))
}

pub(in crate::delivery) fn control(data: &Path, request: &SendRequest) -> Result<String> {
    let stale = || Failure::Rejected("staleTurn".into());
    let turn = request.expected_turn_id.as_deref().ok_or_else(stale)?;
    let sender = LIVE
        .lock()
        .map_err(|_| stale())?
        .iter()
        .find(|live| live.data == data && live.thread == request.session_id && live.turn == turn)
        .map(|live| live.sender.clone());
    let Some(sender) = sender else {
        return shared::control(data, request);
    };
    let (reply, answer) = mpsc::channel();
    sender
        .send(Control {
            operation: request.operation,
            text: request.text.clone(),
            reply,
        })
        .map_err(|_| stale())?;
    answer
        .recv_timeout(crate::delivery::DELIVERY_TIMEOUT)
        .map_err(|_| Failure::AcceptanceUncertain)??;
    Ok(turn.to_owned())
}

pub(in crate::delivery) fn start(
    server: StdioServer,
    data: &Path,
    thread: &str,
    text: &str,
    requests: Option<agent_hud_core::requests::Requests>,
) -> Result<String> {
    start_in(server, data, thread, text, requests, None)
}

pub(super) fn start_in(
    mut server: StdioServer,
    data: &Path,
    thread: &str,
    text: &str,
    requests: Option<agent_hud_core::requests::Requests>,
    folder: Option<&Path>,
) -> Result<String> {
    server.begin_turn();
    let mut params = json!({"threadId":thread,"input":[{"type":"text","text":text}]});
    if let Some(cwd) = folder {
        params["cwd"] = json!(cwd);
    }
    let value = server.mutation("turn/start", params)?;
    let turn = value["turn"]["id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(Failure::AcceptanceUncertain)?
        .to_owned();
    server
        .bind_turn(requests.map(|requests| approvals::Approvals::new(requests, thread, &turn)))?;
    let (sender, commands) = mpsc::channel();
    let owner = Live {
        data: data.to_owned(),
        thread: thread.into(),
        turn: turn.clone(),
        sender,
    };
    let (data, thread, id) = (owner.data.clone(), owner.thread.clone(), turn.clone());
    LIVE.lock()
        .map_err(|_| Failure::AcceptanceUncertain)?
        .push(owner);
    std::thread::spawn(move || {
        let mut finished = None;
        while let Ok(None) = server.completion(&thread, &id, Duration::from_millis(75)) {
            let Ok(command) = commands.try_recv() else {
                continue;
            };
            let stop = command.operation == Operation::Interrupt;
            let mut ended = false;
            let result = if stop {
                server
                    .mutation("turn/interrupt", json!({"threadId":thread,"turnId":id}))
                    .and_then(|_| server.completion(&thread, &id, Duration::from_secs(8)))
                    .and_then(|status| {
                        ended = status.is_some();
                        match status.as_deref() {
                            Some("interrupted") => Ok(()),
                            Some(_) => Err(Failure::Rejected("staleTurn".into())),
                            None => Err(Failure::AcceptanceUncertain),
                        }
                    })
            } else {
                server.mutation("turn/steer",json!({"threadId":thread,"expectedTurnId":id,"input":[{"type":"text","text":command.text}]}))
                    .and_then(|value| if value["turnId"] == id { Ok(()) } else { Err(Failure::AcceptanceUncertain) })
            };
            if ended {
                finished = Some((command.reply, result));
                break;
            }
            let _ = command.reply.send(result);
        }
        server.finish();
        LIVE.lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|live| live.data != data || live.thread != thread || live.turn != id);
        if let Some((reply, result)) = finished {
            let _ = reply.send(result);
        }
    });
    Ok(turn)
}
