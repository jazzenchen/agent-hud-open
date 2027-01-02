//! A connection to Codex's own local daemon. HUD owns no daemon.
//! One observer reports which native turns
//! this server can actually control, regardless of who started them.
#[cfg(any(windows, test))]
#[path = "shared_bridge.rs"]
mod bridge;
#[cfg(any(windows, test))]
#[path = "shared_proxy.rs"]
mod proxy;
#[cfg(any(target_os = "macos", windows, test))]
#[path = "shared_ws.rs"]
mod ws;

use super::*;
use agent_hud_core::requests::Requests;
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
#[cfg(windows)]
#[path = "shared_windows.rs"]
mod host;
#[cfg(windows)]
pub use host::{desktop_bridge, launch_shared_desktop};
#[cfg(target_os = "linux")]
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

// Startup probes Codex outside the lock. A later Settings action or shutdown
// invalidates the probe, even when no connection has been published yet.
#[derive(Default)]
struct Sharing {
    requests: Option<Requests>,
    active: Option<Arc<Share>>,
    revision: u64,
    // Shutdown leaves the saved switch on. A failed startup, unlike a
    // shutdown, should still let the Windows launch button retry.
    stopped: bool,
}

impl Sharing {
    fn begin(&mut self, startup: bool) -> Option<u64> {
        if startup && self.revision != 0 {
            return None;
        }
        self.revision += 1;
        Some(self.revision)
    }
}
#[cfg(any(windows, test))]
mod launch {
    use super::*;
    impl Sharing {
        pub(super) fn begin_launch(&mut self, enabled: bool) -> Option<u64> {
            if self.stopped || !enabled {
                return None;
            }
            self.begin(false)
        }

        pub(super) fn can_launch(&self, revision: u64, data: &Path) -> bool {
            self.revision == revision && self.active.as_ref().is_some_and(|s| s.data == data)
        }
    }
}

static SHARING: Mutex<Sharing> = Mutex::new(Sharing {
    requests: None,
    active: None,
    revision: 0,
    stopped: false,
});

fn active(data: &Path) -> Option<Arc<Share>> {
    SHARING
        .lock()
        .ok()?
        .active
        .as_ref()
        .filter(|s| s.data == data)
        .cloned()
}

pub(in crate::delivery) fn enabled(data: &Path) -> bool {
    active(data).is_some()
}

fn open(data: &Path, timeout: Duration) -> Result<StdioServer> {
    StdioServer::connected(host::frames(data, timeout)?, timeout)
}

pub(in crate::delivery) fn connect(data: &Path, timeout: Duration) -> Option<Result<StdioServer>> {
    let share = active(data)?;
    Some(open(&share.data, timeout))
}

/// A user starting a turn may restart a lost daemon. Passive observation
/// and controls on a previous turn must never spawn a new daemon.
pub(in crate::delivery) fn for_turn(data: &Path, timeout: Duration) -> Option<Result<StdioServer>> {
    let share = active(data)?;
    Some(host::ready(&share.data, timeout).map_err(Failure::Io))
}

pub(in crate::delivery) fn loaded(data: &Path, thread: &str) -> bool {
    active(data).is_some_and(|s| s.seen.lock().is_ok_and(|seen| seen.loaded.contains(thread)))
}

/// The native queue belongs to Codex. Only an affirmative delete releases
/// the input for reuse, even if a preceding list showed it waiting.
pub(in crate::delivery) fn withdraw(data: &Path, thread: &str, message: &str) -> Result<TakenBack> {
    let mut server = connect(data, Duration::from_secs(8)).ok_or_else(stale)??;
    withdraw_on(&mut server, thread, message)
}

fn withdraw_on(server: &mut StdioServer, thread: &str, message: &str) -> Result<TakenBack> {
    let mut cursor = None::<String>;
    let mut found = None;
    let mut cursors = BTreeSet::new();
    loop {
        let page = server.request(
            "thread/queue/list",
            json!({"threadId":thread,"cursor":cursor,"limit":100}),
        )?;
        let entries = page["data"]
            .as_array()
            .ok_or_else(|| Failure::Protocol("Codex queue".into()))?;
        for entry in entries
            .iter()
            .filter(|e| e["clientUserMessageId"] == message)
        {
            let Some(id) = entry["id"].as_str().filter(|id| !id.is_empty()) else {
                return Ok(TakenBack::Unknown);
            };
            if found.replace(id.to_owned()).is_some() {
                return Ok(TakenBack::Unknown);
            }
        }
        match &page["nextCursor"] {
            Value::Null => break,
            Value::String(next) if cursors.insert(next.clone()) => cursor = Some(next.clone()),
            _ => return Err(Failure::Protocol("Codex queue cursor".into())),
        }
    }
    let Some(id) = found else {
        return Ok(TakenBack::Unknown);
    };
    let result = server.mutation(
        "thread/queue/delete",
        json!({"threadId":thread,"queuedSubmissionId":id}),
    )?;
    Ok(if result["deleted"] == true {
        TakenBack::Yes
    } else {
        TakenBack::Unknown
    })
}

pub(in crate::delivery) fn current(data: &Path, thread: &str) -> Option<String> {
    active(data)?.seen.lock().ok()?.turns.get(thread).cloned()
}

pub(in crate::delivery) fn turns(data: &Path) -> BTreeMap<String, String> {
    active(data)
        .and_then(|s| s.seen.lock().ok().map(|v| v.turns.clone()))
        .unwrap_or_default()
}

/// The desktop host owns the request registry, including after a Settings
/// toggle or a daemon reconnect. Metadata-only clients never subscribe.
pub fn bind_codex_requests(requests: Requests) {
    SHARING.lock().unwrap_or_else(|e| e.into_inner()).requests = Some(requests);
}

/// Only the desktop host restores sharing, after checking hooks and MCP.
pub fn restore_codex_sharing() {
    if crate::brand::switched_on(&crate::delivery::CODEX_SHARING) {
        if let Err(error) = configure(true, true) {
            eprintln!("Codex sharing: {error}");
        }
    }
}

pub fn configure_codex_sharing(on: bool) -> std::result::Result<(), String> {
    configure(on, false)
}

fn configure(on: bool, startup: bool) -> std::result::Result<(), String> {
    let mut state = SHARING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(revision) = state.begin(startup) else {
        return Ok(());
    };
    state.stopped = !on;
    if !on {
        if let Some(share) = state.active.as_ref() {
            if share.published {
                host::withdraw(&share.data)?;
            }
            state.active = None;
        }
        return Ok(());
    }
    if state.active.is_some() {
        return Ok(());
    }
    drop(state);
    prepare(crate::clients::codex::data_directory()?, revision)
}

fn prepare(data: PathBuf, revision: u64) -> std::result::Result<(), String> {
    let mut server = host::ready(&data, Duration::from_secs(5))?;
    let loaded = loaded_ids(&mut server).map_err(|e| e.to_string())?;
    let mut state = SHARING.lock().unwrap_or_else(|e| e.into_inner());
    if state.revision != revision || state.active.is_some() {
        return Ok(());
    }
    let share = Arc::new(Share {
        published: host::publish(&data)?,
        data,
        seen: Mutex::new(Snapshot::default()),
    });
    state.active = Some(share.clone());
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
    let state = SHARING.lock().unwrap_or_else(|e| e.into_inner());
    if !state.active.as_ref().is_some_and(|s| Arc::ptr_eq(s, share)) {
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

#[path = "shared_requests.rs"]
mod subscriptions;

fn watch(share: Arc<Share>, mut server: StdioServer, mut ids: BTreeSet<String>) {
    let current = || active(&share.data).is_some_and(|s| Arc::ptr_eq(&share, &s));
    let mut subscriptions = subscriptions::Subscriptions::default();
    while current() {
        let update = refresh(&mut server, std::mem::take(&mut ids));
        let failed = update.is_err();
        *share.seen.lock().unwrap_or_else(|e| e.into_inner()) = update.unwrap_or_default();
        if !failed {
            subscriptions.follow(&share);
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

fn stale() -> Failure {
    Failure::Rejected("staleTurn".into())
}

pub(super) fn control(data: &Path, request: &SendRequest) -> Result<String> {
    let thread = &request.session_id;
    let expected = request.expected_turn_id.as_deref().ok_or_else(stale)?;
    if current(data, thread).as_deref() != Some(expected) {
        return Err(stale());
    }
    let mut server = connect(data, Duration::from_secs(8)).ok_or_else(stale)??;
    control_on(&mut server, request)
}

fn control_on(server: &mut StdioServer, request: &SendRequest) -> Result<String> {
    let thread = &request.session_id;
    // Another app-server may have taken the thread since the last event.
    // Reading a turn from shared history alone does not prove ownership.
    if !loaded_ids(server)?.contains(thread) {
        return Err(stale());
    }
    let Some((id, status)) = latest(server, thread)? else {
        return Err(stale());
    };
    if request.expected_turn_id.as_deref() != Some(id.as_str()) || status != "inProgress" {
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
                latest(server, thread).map_err(|_| Failure::AcceptanceUncertain)?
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

#[cfg(test)]
#[test]
fn a_user_choice_or_shutdown_supersedes_an_unfinished_startup_probe() {
    let mut state = Sharing::default();
    let probe = state.begin(true).unwrap();
    state.begin(false).unwrap();
    assert_ne!(state.revision, probe);
    assert!(state.begin(true).is_none());
    let mut stopped = Sharing::default();
    stopped.begin(false).unwrap();
    assert!(stopped.begin(true).is_none());
    assert!(stopped.begin(false).is_some());
}

#[test]
fn desktop_launch_cannot_outlive_switch_off_or_shutdown() {
    let mut state = Sharing::default();
    let data = Path::new("profile");
    state.begin(true).unwrap(); // Startup probe failed.
    assert!(state.begin_launch(false).is_none());
    let launch = state.begin_launch(true).unwrap();
    assert!(!state.can_launch(launch, data));
    state.active = Some(Arc::new(Share {
        data: data.into(),
        seen: Mutex::default(),
        published: false,
    }));
    assert!(state.can_launch(launch, data));
    assert!(!state.can_launch(launch, Path::new("other")));
    state.begin(false).unwrap();
    state.stopped = true;
    assert!(!state.can_launch(launch, data));
    assert!(state.begin_launch(true).is_none());
    state.stopped = false;
    let retry = state.begin_launch(true).unwrap();
    assert!(!state.can_launch(launch, data));
    assert!(state.can_launch(retry, data));
}
