//! A connection to Codex's own local daemon. The desktop owns no HUD
//! process and HUD owns no daemon. One observer reports which native turns
//! this server can actually control, regardless of who started them.
use super::*;
use process::StdioServer;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
    time::Instant,
};

#[cfg(target_os = "macos")]
#[path = "shared_macos.rs"]
mod host;
#[cfg(not(target_os = "macos"))]
#[path = "shared_other.rs"]
mod host;

#[derive(Default)]
struct Snapshot {
    loaded: BTreeSet<String>,
    turns: BTreeMap<String, String>,
}

struct Share {
    data: PathBuf,
    seen: Mutex<Snapshot>,
    published: bool,
}

static ACTIVE: Mutex<Option<Arc<Share>>> = Mutex::new(None);

fn active(data: &Path) -> Option<Arc<Share>> {
    ACTIVE
        .lock()
        .ok()?
        .as_ref()
        .filter(|s| s.data == data)
        .cloned()
}

fn open(data: &Path, timeout: Duration) -> Result<StdioServer> {
    StdioServer::connected(host::frames(data, timeout)?, timeout)
}

pub(in crate::delivery) fn connect(data: &Path, timeout: Duration) -> Option<Result<StdioServer>> {
    let share = active(data)?;
    Some(open(&share.data, timeout))
}

pub(in crate::delivery) fn loaded(data: &Path, thread: &str) -> bool {
    active(data).is_some_and(|s| s.seen.lock().is_ok_and(|seen| seen.loaded.contains(thread)))
}

pub(in crate::delivery) fn current(data: &Path, thread: &str) -> Option<String> {
    active(data)?.seen.lock().ok()?.turns.get(thread).cloned()
}

pub(in crate::delivery) fn turns(data: &Path) -> BTreeMap<String, String> {
    active(data)
        .and_then(|s| s.seen.lock().ok().map(|v| v.turns.clone()))
        .unwrap_or_default()
}

/// Called only from desktop startup and the local Settings action. Do not
/// publish a launch setting until the server answers the required RPCs.
pub fn configure_codex_sharing(on: bool) -> std::result::Result<(), String> {
    let mut slot = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
    if !on {
        if let Some(share) = slot.as_ref() {
            if share.published {
                host::withdraw(&share.data)?;
            }
            *slot = None;
        }
        return Ok(());
    }
    if slot.is_some() {
        return Ok(());
    }
    let data = crate::clients::codex::data_directory()?;
    let mut server = host::ready(&data)?;
    let loaded = loaded_ids(&mut server).map_err(|e| e.to_string())?;
    let share = Arc::new(Share {
        published: host::publish(&data)?,
        data,
        seen: Mutex::new(Snapshot::default()),
    });
    *slot = Some(share.clone());
    std::thread::spawn(move || watch(share, server, loaded));
    Ok(())
}

/// Never send daemon stop, thread unsubscribe or turn interrupt on HUD exit.
pub fn stop_codex_sharing() {
    if let Err(error) = configure_codex_sharing(false) {
        eprintln!("Codex sharing: {error}");
    }
}

fn loaded_ids(server: &mut StdioServer) -> Result<BTreeSet<String>> {
    let mut threads = BTreeSet::new();
    let mut cursor = None::<String>;
    loop {
        let page = server.request("thread/loaded/list", json!({"limit":100,"cursor":cursor}))?;
        let ids = page["data"]
            .as_array()
            .ok_or_else(|| Failure::Protocol("Codex loaded threads".into()))?;
        threads.extend(
            ids.iter()
                .filter_map(Value::as_str)
                .filter(|id| valid_uuid(id))
                .map(str::to_owned),
        );
        let Some(next) = page["nextCursor"].as_str().filter(|s| !s.is_empty()) else {
            break;
        };
        if Some(next) == cursor.as_deref() {
            return Err(Failure::Protocol("Codex loaded threads cursor".into()));
        }
        cursor = Some(next.to_owned());
    }
    Ok(threads)
}

/// Read just the most recent turn, without resuming a thread, taking its
/// writer lock or loading messages and tool output.
fn latest(server: &mut StdioServer, thread: &str) -> Result<Option<(String, String)>> {
    let page = server.request(
        "thread/turns/list",
        json!({
            "threadId":thread, "limit":1, "sortDirection":"desc", "itemsView":"notLoaded"
        }),
    )?;
    Ok(page["data"]
        .as_array()
        .and_then(|rows| rows.first())
        .and_then(|turn| {
            Some((
                turn["id"].as_str()?.to_owned(),
                turn["status"].as_str()?.to_owned(),
            ))
        }))
}

fn refresh(server: &mut StdioServer, loaded: BTreeSet<String>) -> Result<Snapshot> {
    let mut turns = BTreeMap::new();
    for thread in &loaded {
        match latest(server, thread) {
            Ok(Some((id, status))) if status == "inProgress" => {
                turns.insert(thread.clone(), id);
            }
            Ok(_) | Err(Failure::Rejected(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(Snapshot { loaded, turns })
}

// A lost daemon must not leave future Desktop launches pointing at a
// dead socket. Serialize publication with switch-off and app shutdown.
fn set_reachable(share: &Arc<Share>, reachable: bool) {
    if !share.published {
        return;
    }
    let slot = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
    if !slot.as_ref().is_some_and(|s| Arc::ptr_eq(s, share)) {
        return;
    }
    let result = if reachable {
        host::publish(&share.data).map(|_| ())
    } else {
        host::withdraw(&share.data)
    };
    if let Err(error) = result {
        eprintln!("Codex sharing: {error}");
    }
}

fn watch(share: Arc<Share>, mut server: StdioServer, mut ids: BTreeSet<String>) {
    let current = || active(&share.data).is_some_and(|s| Arc::ptr_eq(&share, &s));
    while current() {
        let update = refresh(&mut server, std::mem::take(&mut ids));
        let failed = update.is_err();
        *share.seen.lock().unwrap_or_else(|e| e.into_inner()) = update.unwrap_or_default();
        if !failed {
            // Thread status is broadcast even to clients that did not start
            // the turn. Reconcile periodically to cover missed events.
            let until = Instant::now() + Duration::from_secs(5);
            while current() && Instant::now() < until {
                match server.frame(Duration::from_millis(350)) {
                    Ok(Some(event))
                        if matches!(
                            event["method"].as_str(),
                            Some(
                                "thread/status/changed"
                                    | "thread/started"
                                    | "thread/closed"
                                    | "turn/started"
                                    | "turn/completed"
                            )
                        ) =>
                    {
                        break
                    }
                    Ok(_) => continue,
                    Err(_) => break,
                }
            }
            if !current() {
                return;
            }
            if let Ok(next) = loaded_ids(&mut server) {
                ids = next;
                continue;
            }
        }
        *share.seen.lock().unwrap_or_else(|e| e.into_inner()) = Snapshot::default();
        set_reachable(&share, false);
        while current() {
            std::thread::sleep(Duration::from_secs(2));
            if !current() {
                return;
            }
            if let Ok(mut new) = open(&share.data, Duration::from_secs(5)) {
                if let Ok(next) = loaded_ids(&mut new) {
                    set_reachable(&share, true);
                    server = new;
                    ids = next;
                    break;
                }
            }
        }
    }
}

pub(super) fn control(data: &Path, request: &SendRequest) -> Result<String> {
    let stale = || Failure::Rejected("staleTurn".into());
    let thread = &request.session_id;
    let expected = request.expected_turn_id.as_deref().ok_or_else(stale)?;
    if current(data, thread).as_deref() != Some(expected) {
        return Err(stale());
    }
    let mut server = connect(data, Duration::from_secs(8)).ok_or_else(stale)??;
    // Never use an old status snapshot as authority to stop a newer turn.
    let Some((id, status)) = latest(&mut server, thread)? else {
        return Err(stale());
    };
    if id != expected || status != "inProgress" {
        return Err(stale());
    }
    if request.operation == Operation::Steer {
        let value = server.mutation(
            "turn/steer",
            json!({"threadId":thread,"expectedTurnId":id,
            "input":[{"type":"text","text":request.text}]}),
        )?;
        if value["turnId"] != id {
            return Err(Failure::AcceptanceUncertain);
        }
    } else if request.operation == Operation::Interrupt {
        server.mutation("turn/interrupt", json!({"threadId":thread,"turnId":id}))?;
        let until = Instant::now() + Duration::from_secs(8);
        loop {
            let Some((last, state)) =
                latest(&mut server, thread).map_err(|_| Failure::AcceptanceUncertain)?
            else {
                return Err(Failure::AcceptanceUncertain);
            };
            if last != id {
                return Err(Failure::AcceptanceUncertain);
            }
            if state == "interrupted" {
                break;
            }
            if state != "inProgress" {
                return Err(stale());
            }
            if Instant::now() >= until {
                return Err(Failure::AcceptanceUncertain);
            }
            std::thread::sleep(Duration::from_millis(80));
        }
    } else {
        return Err(stale());
    }
    Ok(id)
}
