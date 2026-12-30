//! Agent messages (`agent_hud_messaging`): the tool group through which agents
//! message, start and read other agent sessions on this computer. Its calls
//! come from the local tools channel and run on the caller's thread, never
//! with the application's lock held. A look every 5 seconds, while a message
//! still waits for something, captures deliveries and throws planes back.
//!
//! The sends go through the product's own senders when it has some
//! (`ProductExtension::delivery`), else through the host's: the app's data
//! folder keeps their receipts, and the host follows a started Claude job
//! into the desktop app itself.
use crate::service::fair::Fair;
use crate::{backend::Backend, extension::Delivery, tools::Published};
use agent_hud_messaging::{
    hand_over, not_restored, Delivered, Flight, Host, Messaging, Pending, Places, Preferences,
    Step, Turns, PERSON,
};
use agent_hud_runtime::delivery::{
    Handoffs, LocalClients, SessionDrivers, SessionStarts, SessionTarget,
};
use agent_hud_runtime::hooks::custom_bridge::{
    load_attachments, BridgeCommand, BridgeHub, CommandRecord, DEFAULT_COMMAND_TIMEOUT,
};
use serde_json::{json, Value};
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::AtomicU64, mpsc, Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError, Weak,
    },
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime},
};

mod held;
mod own;
mod query;
use own::own_delivery;

const LOOK: Duration = Duration::from_secs(5);
/// How long one look's queries may wait for the application's data in all.
/// A look holds the messages while it reads, so a collection pass that runs
/// for seconds must not hold up the calls behind it (Open #211): once this
/// is spent, a query answers `QUERY_BUSY` and the look tries again next time.
const LOOK_WAIT: Duration = Duration::from_secs(2);
/// How often a query with a bounded wait tries the application's lock again.
const RETRY: Duration = Duration::from_millis(20);

/// The host's own senders: their receipts, and the Claude jobs it follows.
struct Own {
    clients: Arc<LocalClients>,
    starts: SessionStarts,
    handoffs: Mutex<Handoffs>,
}

pub(crate) struct AgentMessages {
    lifecycle: Arc<agent_hud_runtime::delivery::Lifecycle>,
    starts: Arc<SessionStarts>,
    messaging: Mutex<Messaging>,
    /// Told each time a delivery made with the lock let go is recorded, for
    /// calls that wait on it (Open #192).
    delivered: Condvar,
    conversations: Option<Arc<dyn Turns>>,
    /// The senders in use: the product's, or the host's own.
    clients: Arc<LocalClients>,
    own: Option<Arc<Own>>,
    backend: Weak<Fair<Backend>>,
    published: Published,
    looks: Mutex<Option<(mpsc::Sender<()>, JoinHandle<()>)>>,
    app: tauri::AppHandle,
    /// What waits for the person as the HUD last heard it
    /// (`Messaging::held_revision`).
    held_heard: AtomicU64,
    /// Bidirectional bridge to connected external `custom-*` agents.
    custom_bridge: Arc<BridgeHub>,
}

impl AgentMessages {
    /// Agent messages over the product's senders, else the host's own in
    /// `data` (the app's data folder; the demo's own folder in the demo),
    /// which put the permission requests of what they drive over ACP to the
    /// person as `requests`.
    pub(crate) fn start(
        app: &tauri::AppHandle,
        backend: Weak<Fair<Backend>>,
        published: Published,
        product: Option<Delivery>,
        channel: &crate::tools::ToolsChannel,
        requests: agent_hud_runtime::Requests,
        custom_bridge: Arc<BridgeHub>,
    ) -> Result<Arc<Self>, String> {
        let (delivery, own) = match product {
            Some(delivery) => (delivery, None),
            None => own_delivery(app, channel.directory.clone(), requests)?,
        };
        let places = Places {
            codex_data: delivery.starts.codex_data.clone(),
            applications: delivery.starts.codex_applications(),
            codex_command: delivery.starts.codex().is_some(),
        };
        let lifecycle = agent_hud_runtime::delivery::Lifecycle::install(
            &delivery.clients,
            &delivery.start_receipts,
        );
        if let Some(app_backend) = backend.upgrade() {
            app_backend
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .runtime
                .observe_turns(lifecycle.clone());
        }
        let starts = SessionStarts::new(delivery.starts, delivery.start_receipts)
            .map_err(|error| error.to_string())?
            .with_deepseek_channel(delivery.clients.deepseek_channel())
            .with_acp(delivery.clients.acp())
            .with_kap(delivery.clients.kap());
        let clients = delivery.clients.clone();
        let messaging = Messaging::new(
            &delivery.directory,
            places,
            delivery.clients,
            starts,
            delivery.follow,
            channel.flight_publisher(),
        )
        .keeping(delivery.exchanges)
        .with_custom_bridge(Arc::clone(&custom_bridge));
        let owner = Arc::new(Self {
            lifecycle,
            starts: messaging.starts(),
            messaging: Mutex::new(messaging),
            delivered: Condvar::new(),
            conversations: delivery.conversations,
            clients,
            own,
            backend,
            published,
            looks: Mutex::new(None),
            app: app.clone(),
            held_heard: AtomicU64::new(0),
            custom_bridge,
        });
        let (stop, stopped) = mpsc::channel::<()>();
        let looker = Arc::downgrade(&owner);
        let thread = std::thread::Builder::new()
            .name("agenthud-messages".into())
            .spawn(move || {
                while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(LOOK) {
                    match looker.upgrade() {
                        Some(owner) => owner.look(),
                        None => break,
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        *owner.looks.lock().unwrap_or_else(PoisonError::into_inner) = Some((stop, thread));
        Ok(owner)
    }

    /// The group's tools while it is on, as the relay lists them: the
    /// messages' own, and the one that proposes sessions to archive.
    pub(crate) fn tools(snapshot: &Value) -> Value {
        let mut tools = Messaging::tools(&Preferences::read(&snapshot["settings"]));
        if let Some(listed) = tools["tools"]
            .as_array_mut()
            .filter(|tools| !tools.is_empty())
        {
            if let Some(start) = listed.iter_mut().find(|t| t["name"] == "start_session") {
                let mut custom_ids: Vec<String> = snapshot["customAgentIcons"]
                    .as_object()
                    .into_iter()
                    .flat_map(|map| map.keys().cloned())
                    .collect();
                if let Some(reports) = snapshot["customAgentReports"].as_object() {
                    for id in reports.keys() {
                        if !custom_ids.contains(id) {
                            custom_ids.push(id.clone());
                        }
                    }
                }
                custom_ids.sort();
                let custom_hint = if custom_ids.is_empty() {
                    "or any enabled custom-* agent plugin ID from list_sessions.startFolders (e.g. custom-muse, custom-chatgpt, custom-gemini)".to_owned()
                } else {
                    format!(
                        "or any enabled custom-* agent plugin ID from list_sessions.startFolders (active: {})",
                        custom_ids.join(", ")
                    )
                };
                start["inputSchema"]["properties"]["client"] = json!({
                    "type": "string",
                    "minLength": 1,
                    "description": format!("Built-in client (claude, codex, antigravity, deepseek, kimi, gemini) {custom_hint}.")
                });
                if let Some(desc) = start["description"].as_str() {
                    start["description"] = json!(format!(
                        "{desc} Also supports connected custom-* agent plugins listed in list_sessions.startFolders."
                    ));
                }
            }
            listed.push(crate::session_actions::tool());
        } else if snapshot["settings"]["hudTools"] == true {
            tools["tools"] = serde_json::json!([Messaging::session_tool()]);
        }
        tools
    }

    /// The senders into sessions on this computer.
    pub(crate) fn clients(&self) -> Arc<LocalClients> {
        self.clients.clone()
    }

    /// What acts on a session in its own agent.
    pub(crate) fn drivers(&self) -> Arc<SessionDrivers> {
        self.lock().drivers()
    }

    /// One tool call from the relay: `{name, arguments, caller}`. Its words
    /// are handed over with the messages' lock let go, so a slow client (a
    /// Codex app-server started for one message on Windows) holds up only
    /// the calls that must wait for it: the same call, `call_result` for it,
    /// and the next message into the same session. One that is archived is
    /// restored first (`restore`), with the lock let go as well.
    pub(crate) fn call(
        &self,
        params: &Value,
        restore: &dyn Fn(&SessionTarget) -> bool,
    ) -> Result<Value, String> {
        let snapshot = self.snapshot()?;
        // Route send_message / start_session / get_message targeting custom-*
        // bridges directly, without holding the Messaging lock while waiting.
        let app_for_flight = self.app.clone();
        if let Some(result) = dispatch_custom_bridge_if_enabled(
            &snapshot["settings"],
            &self.custom_bridge,
            params,
            DEFAULT_COMMAND_TIMEOUT,
            Arc::new(move |flight| crate::activity::publish(&app_for_flight, "hud:flight", &flight)),
        ) {
            return result;
        }
        // The sender's commit, with the messages not yet locked (#105).
        let params = &agent_hud_messaging::with_sender_commit(params, &snapshot);
        let query = self.query();
        let host = Host {
            snapshot: &snapshot,
            query: &query,
            conversations: self.conversations.as_deref(),
        };
        // A `get_message` that asks to wait reads again each time a call
        // ends (a reply kept is one) until something other than waiting
        // comes, or its time is up.
        if let Some(wait) = agent_hud_messaging::replies_wait(params) {
            let until = Instant::now() + wait;
            let mut messaging = self.lock();
            loop {
                let now = chrono::Utc::now().timestamp_millis();
                let answer = messaging.call(params, &host, now)?;
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() || agent_hud_messaging::replies_settled(&answer) {
                    return Ok(answer);
                }
                messaging = self
                    .delivered
                    .wait_timeout(messaging, left.min(Duration::from_secs(1)))
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        }
        let now = chrono::Utc::now().timestamp_millis();
        let mut messaging = self.lock();
        let mut restored = false;
        loop {
            match messaging.begin(params, &host, now) {
                Step::Answer(mut answer) => {
                    if params["name"] == "list_messages" {
                        if let Ok(ref mut value) = answer {
                            merge_custom_messages(
                                &self.custom_bridge,
                                &params["arguments"],
                                value,
                            );
                        }
                    }
                    // A reply kept for its sender ends a wait for it.
                    self.delivered.notify_all();
                    self.tell_held(&mut messaging, &host);
                    return answer;
                }
                Step::Wait => {
                    messaging = self
                        .delivered
                        .wait(messaging)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                Step::Restore(session) => {
                    drop(messaging);
                    if restored || !restore(&session) {
                        return Ok(not_restored(&snapshot));
                    }
                    restored = true;
                    messaging = self.lock();
                }
                Step::Deliver(pending) => {
                    drop(messaging);
                    let delivered = deliver(&pending, now);
                    let mut messaging = self.lock();
                    let answer = messaging.finish(*pending, delivered);
                    self.delivered.notify_all();
                    self.tell_held(&mut messaging, &host);
                    return answer;
                }
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, Messaging> {
        self.messaging
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `work` with the group's senders and this moment's facts, for the
    /// person's own words from the HUD's clipboard window, which do not need
    /// the group switched on.
    pub(crate) fn as_user<T>(
        &self,
        work: impl FnOnce(&mut Messaging, &Host<'_>) -> T,
    ) -> Result<T, String> {
        let snapshot = self.snapshot()?;
        let query = self.query();
        let host = Host {
            snapshot: &snapshot,
            query: &query,
            conversations: self.conversations.as_deref(),
        };
        let mut messaging = self
            .messaging
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Ok(work(&mut messaging, &host))
    }

    /// The 5-second look: the host's own senders' receipts and moves, and
    /// the messages that still wait for something while the group is on.
    /// While it is off, only those that wait for the person.
    /// While a call holds the messages (a slow send, say), this round is
    /// skipped rather than waited for; the next comes 5 seconds later.
    fn look(self: &Arc<Self>) {
        if let Some(own) = &self.own {
            let _ = own.clients.maintain(SystemTime::now());
            own.handoffs
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .hand_off_stopped(&own.starts, |session| own.clients.waits_for(session));
        }
        let Ok(snapshot) = self.snapshot() else {
            return;
        };
        self.lifecycle
            .maintain(&self.clients, &self.starts, |provider, session| {
                agent_hud_messaging::find_in(&snapshot, provider.as_str(), session)
            });
        let on = Preferences::read(&snapshot["settings"]).enabled;
        let mut messaging = match self.messaging.try_lock() {
            Ok(messaging) => messaging,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        let now = chrono::Utc::now().timestamp_millis();
        let waits = messaging.waiting() || messaging.rejoining(now);
        if !(messaging.holding() || on && waits) {
            return;
        }
        let query = self.query_until(Some(Instant::now() + LOOK_WAIT));
        let host = Host {
            snapshot: &snapshot,
            query: &query,
            conversations: self.conversations.as_deref(),
        };
        let planned = messaging.plan_maintenance(&host, now);
        self.tell_held(&mut messaging, &host);
        drop(messaging);
        if planned.is_empty() {
            return;
        }
        let owner = Arc::clone(self);
        hand_over(planned, now, deliver, move |pending, delivered| {
            let _ = owner.lock().finish(pending, delivered);
            owner.delivered.notify_all();
            let _ = owner.held(None, &|_| false);
        });
    }

    pub(crate) fn stop(&self) {
        let looks = self
            .looks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some((stop, thread)) = looks {
            let _ = stop.send(());
            let _ = thread.join();
        }
        // Closes the sessions open over ACP and ends the ACP helper.
        self.clients.stop();
    }
}

/// Hands `pending`'s words over. A delivery that panics is recorded as
/// refused, so whatever waits on it is let go.
fn deliver(pending: &Pending, now: i64) -> Delivered {
    catch_unwind(AssertUnwindSafe(|| pending.deliver(now)))
        .unwrap_or_else(|_| Delivered::Sent(Err("The delivery stopped unexpectedly".into())))
}

/// Splits `"custom-<slug>:<native_session_id>"` into `(agent_id, native_session_id)`.
pub(crate) fn split_custom_session(id: &str) -> Option<(&str, &str)> {
    let (agent_id, native) = id.split_once(':')?;
    if agent_id.starts_with("custom-") && agent_id.len() > "custom-".len() && !native.is_empty() {
        Some((agent_id, native))
    } else {
        None
    }
}

/// Routes `send_message`, `start_session`, and `get_message` through `BridgeHub`
/// when agent messaging is enabled in `settings` (following `Preferences::read`,
/// which defaults enabled even when the legacy `agentMessages` key is absent).
pub(crate) fn dispatch_custom_bridge_if_enabled(
    settings: &Value,
    bridge: &Arc<BridgeHub>,
    params: &Value,
    default_wait: Duration,
    fly: Arc<dyn Fn(Flight) + Send + Sync>,
) -> Option<Result<Value, String>> {
    if !Preferences::read(settings).enabled {
        return None;
    }
    dispatch_custom_bridge_with_flight(bridge, params, default_wait, fly)
}

fn command_record_to_tool_json(rec: &CommandRecord) -> Value {
    let session_id = rec.session_id.as_deref().filter(|s| !s.is_empty());
    let to = match session_id {
        Some(sid) => json!({
            "client": rec.agent_id,
            "sessionId": format!("{}:{sid}", rec.agent_id),
        }),
        None => json!({
            "client": rec.agent_id,
        }),
    };
    if rec.state == "pending" {
        let mut out = json!({
            "ok": true,
            "id": rec.id,
            "state": "pending",
            "delivered": true,
            "to": to,
            "from": rec.from,
            "createdAt": rec.created_at_ms,
            "updatedAt": rec.updated_at_ms,
            "note": "Call get_message(id, wait: 20) to check for the reply.",
        });
        if let Some(sid) = session_id {
            out["session_id"] = json!(sid);
        }
        return out;
    }
    let ok = rec.state != "failed";
    let mut out = json!({
        "ok": ok,
        "id": rec.id,
        "state": rec.state,
        "delivered": ok,
        "to": to,
        "from": rec.from,
        "createdAt": rec.created_at_ms,
        "updatedAt": rec.updated_at_ms,
    });
    if let Some(sid) = session_id {
        out["session_id"] = json!(sid);
    }
    if let Some(reply) = rec.reply.as_deref().filter(|s| !s.is_empty()) {
        out["reply"] = json!(reply);
    }
    if !rec.files.is_empty() {
        out["files"] = json!(rec.files);
    }
    if let Some(error) = rec.error.as_deref().filter(|s| !s.is_empty()) {
        out["error"] = json!(error);
    }
    if rec.require_reply && matches!(rec.state.as_str(), "delivered" | "started") {
        out["note"] = json!("Call get_message(id, wait: 20) to check for the reply.");
    }
    out
}

/// Merges recent custom-bridge command records into a `list_messages` tool
/// response, sorted newest-first and respecting `limit`.
pub(crate) fn merge_custom_messages(bridge: &BridgeHub, args: &Value, answer: &mut Value) {
    let limit = args["limit"]
        .as_u64()
        .map(|n| n.clamp(1, 100) as usize)
        .unwrap_or(20);
    let since = args["since"].as_i64();
    let custom = bridge.recent_commands(limit);
    if custom.is_empty() {
        return;
    }
    let Some(list) = answer["messages"].as_array_mut() else {
        return;
    };
    for rec in custom {
        if since.is_some_and(|min_ms| rec.created_at_ms < min_ms) {
            continue;
        }
        if list.iter().any(|item| item["id"] == rec.id) {
            continue;
        }
        let mut row = command_record_to_tool_json(&rec);
        row["sentAt"] = json!(rec.created_at_ms);
        if let Some(text) = &rec.text {
            row["text"] = json!(text);
        }
        list.push(row);
    }
    let ts = |item: &Value| {
        item["sentAt"]
            .as_i64()
            .or_else(|| item["createdAt"].as_i64())
            .or_else(|| item["sentAtMs"].as_i64())
            .unwrap_or(0)
    };
    list.sort_by(|a, b| ts(b).cmp(&ts(a)));
    list.truncate(limit);
}

fn custom_flight(
    caller: &Value,
    to_client: &str,
    to_session: &str,
    arrives: bool,
) -> (Flight, Flight) {
    let from_client = caller["client"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(PERSON);
    let from_session = caller["sessionId"].as_str().unwrap_or_default();
    let mut ends = [
        format!("{from_client}:{from_session}"),
        format!("{to_client}:{to_session}"),
    ];
    ends.sort();
    let lane = ends.join("|");
    let outbound = Flight {
        lane: lane.clone(),
        from: from_client.to_owned(),
        to: to_client.to_owned(),
        from_left: from_client != PERSON,
        arrives,
        falls: false,
        held: None,
    };
    let inbound = Flight {
        lane,
        from: to_client.to_owned(),
        to: from_client.to_owned(),
        from_left: false,
        arrives: false,
        falls: false,
        held: None,
    };
    (outbound, inbound)
}

pub(crate) fn parse_attachment_paths(args: &Value) -> Result<Vec<String>, String> {
    match args.get("files") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "files entries must be file path strings".to_owned())
            })
            .collect(),
        Some(_) => Err("files must be an array of local file paths".into()),
    }
}

/// Routes `send_message`, `start_session`, and `get_message` tool calls
/// targeting a `custom-<slug>` agent with an active bridge connection (or a
/// tracked custom-bridge command ID) through `BridgeHub`. Returns `None` if
/// the call does not target a custom bridge.
#[cfg(test)]
pub(crate) fn dispatch_custom_bridge(
    bridge: &Arc<BridgeHub>,
    params: &Value,
    timeout: Duration,
) -> Option<Result<Value, String>> {
    dispatch_custom_bridge_with_flight(bridge, params, timeout, Arc::new(|_| {}))
}

pub(crate) fn dispatch_custom_bridge_with_flight(
    bridge: &Arc<BridgeHub>,
    params: &Value,
    default_wait: Duration,
    fly: Arc<dyn Fn(Flight) + Send + Sync>,
) -> Option<Result<Value, String>> {
    let name = params["name"].as_str()?;
    let args = &params["arguments"];
    let caller = &params["caller"];
    match name {
        "get_message" => {
            let id = args["id"].as_str().filter(|s| !s.is_empty())?;
            let wait_secs = args["wait"].as_u64().unwrap_or(0).min(20);
            let rec = bridge.wait_for_reply(id, Duration::from_secs(wait_secs))?;
            Some(Ok(command_record_to_tool_json(&rec)))
        }
        "send_message" => {
            let to = args["to"].as_str()?;
            let (agent_id, native_session_id) = split_custom_session(to)?;
            if !bridge.is_connected(agent_id) {
                return None;
            }
            let text = match args["text"].as_str().filter(|s| !s.is_empty()) {
                Some(t) => t.to_owned(),
                None => return Some(Err("text is required".into())),
            };
            let attachments = match parse_attachment_paths(args).and_then(|p| load_attachments(&p)) {
                Ok(list) => list,
                Err(error) => return Some(Err(error)),
            };
            let want_reply = args["require_reply"].as_bool().unwrap_or(false);
            let (outbound, inbound) = custom_flight(caller, agent_id, native_session_id, false);
            let from_label = outbound.from.clone();
            fly(outbound);
            let fly_done = Arc::clone(&fly);
            let on_reply: Arc<dyn Fn(&CommandRecord) + Send + Sync> = Arc::new(move |rec| {
                if rec.state == "replied" {
                    fly_done(inbound.clone());
                }
            });
            let started = match bridge.start_command_async(
                agent_id,
                BridgeCommand {
                    action: "send_message".into(),
                    session_id: Some(native_session_id.to_owned()),
                    text: Some(text),
                    title: None,
                    require_reply: false,
                    timeout_ms: None,
                    attachments,
                },
                &from_label,
                want_reply,
                default_wait,
                Some(on_reply),
            ) {
                Ok(rec) => rec,
                Err(error) => return Some(Err(error)),
            };
            let current = bridge
                .wait_command(&started.id, default_wait)
                .unwrap_or(started);
            Some(Ok(command_record_to_tool_json(&current)))
        }
        "start_session" => {
            let client = args["client"].as_str()?;
            if !client.starts_with("custom-") || !bridge.is_connected(client) {
                return None;
            }
            let text = match args["text"].as_str().filter(|s| !s.is_empty()) {
                Some(t) => t.to_owned(),
                None => return Some(Err("text is required".into())),
            };
            let title = args["title"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let attachments = match parse_attachment_paths(args).and_then(|p| load_attachments(&p)) {
                Ok(list) => list,
                Err(error) => return Some(Err(error)),
            };
            let want_reply = args["require_reply"].as_bool().unwrap_or(false);
            let (outbound, inbound) = custom_flight(caller, client, "", true);
            let from_label = outbound.from.clone();
            fly(outbound);
            let fly_done = Arc::clone(&fly);
            let on_reply: Arc<dyn Fn(&CommandRecord) + Send + Sync> = Arc::new(move |rec| {
                if rec.state == "replied" {
                    fly_done(inbound.clone());
                }
            });
            let started = match bridge.start_command_async(
                client,
                BridgeCommand {
                    action: "start_session".into(),
                    session_id: None,
                    text: Some(text),
                    title,
                    require_reply: false,
                    timeout_ms: None,
                    attachments,
                },
                &from_label,
                want_reply,
                default_wait,
                Some(on_reply),
            ) {
                Ok(rec) => rec,
                Err(error) => return Some(Err(error)),
            };
            let current = bridge
                .wait_command(&started.id, default_wait)
                .unwrap_or(started);
            Some(Ok(command_record_to_tool_json(&current)))
        }
        _ => None,
    }
}

/// `mutex` once it is free within `wait`, trying again every `RETRY`; none
/// when another holder kept it all that time.
pub(crate) fn lock_within<T>(mutex: &Mutex<T>, wait: Duration) -> Option<MutexGuard<'_, T>> {
    let deadline = Instant::now() + wait;
    loop {
        match mutex.try_lock() {
            Ok(guard) => return Some(guard),
            Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => {}
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        std::thread::sleep(left.min(RETRY));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collaboration_tools_share_one_discovery_entry_and_distinct_destinations() {
        let catalog = AgentMessages::tools(
            &serde_json::json!({"settings":{"hudTools":true,"agentMessages":true}}),
        );
        let tools = catalog["tools"].as_array().unwrap();
        let names = tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect::<Vec<_>>();
        // read_session is registered by the MCP relay next to these eight.
        assert_eq!(
            names,
            [
                "list_sessions",
                "list_models",
                "send_message",
                "start_session",
                "reply_message",
                "get_message",
                "list_messages",
                "archive_sessions"
            ]
        );
        let schema = |name: &str| &tools.iter().find(|t| t["name"] == name).unwrap()["inputSchema"];
        assert_eq!(
            schema("send_message")["required"],
            serde_json::json!(["to", "text"])
        );
        assert!(schema("send_message")["properties"]
            .get("reply_to")
            .is_none());
        assert_eq!(
            schema("reply_message")["required"],
            serde_json::json!(["reply_to", "text"])
        );
        assert!(schema("reply_message")["properties"].get("to").is_none());
        assert_eq!(schema("get_message")["required"], serde_json::json!(["id"]));
        // start_session accepts arbitrary custom-* plugin IDs (no rigid enum) and both
        // send_message / start_session advertise optional `files` attachments.
        assert!(schema("start_session")["properties"]["client"]
            .get("enum")
            .is_none());
        assert_eq!(
            schema("start_session")["properties"]["client"]["type"],
            "string"
        );
        assert!(schema("start_session")["properties"]["client"]["description"]
            .as_str()
            .unwrap()
            .contains("custom-"));
        assert_eq!(
            schema("send_message")["properties"]["files"]["type"],
            "array"
        );
        assert_eq!(
            schema("start_session")["properties"]["files"]["type"],
            "array"
        );
    }

    #[test]
    fn a_bounded_wait_takes_a_free_lock_and_gives_up_on_a_held_one() {
        let data = Mutex::new(1);
        assert_eq!(lock_within(&data, Duration::ZERO).map(|n| *n), Some(1));
        let held = data.lock().unwrap();
        let started = Instant::now();
        assert!(lock_within(&data, Duration::from_millis(60)).is_none());
        assert!(started.elapsed() >= Duration::from_millis(60));
        drop(held);
    }

    #[test]
    fn a_bounded_wait_takes_a_lock_freed_in_time() {
        let data = Arc::new(Mutex::new(1));
        let (taken, take) = mpsc::channel();
        let holder = {
            let data = data.clone();
            std::thread::spawn(move || {
                let _held = data.lock().unwrap();
                taken.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(50));
            })
        };
        take.recv().unwrap();
        assert_eq!(
            lock_within(&data, Duration::from_secs(5)).map(|n| *n),
            Some(1)
        );
        holder.join().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn custom_bridge_end_to_end_event_and_outbound_commands() {
        use agent_hud_runtime::hooks::{custom_bridge, Hooks};
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::UnixStream;

        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let mut hooks = Hooks::start(
            data.clone(),
            agent_hud_runtime::Requests::default(),
            Arc::new(|| {}),
        )
        .unwrap();
        hooks
            .custom_agents(&json!({"change": {"id": "custom-muse", "name": "Muse"}}))
            .unwrap();
        hooks.start_custom_bridge().unwrap();
        let hub = hooks.custom_bridge();

        let mut client = UnixStream::connect(custom_bridge::socket_path(&data)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(client.try_clone().unwrap());

        let send = |stream: &mut UnixStream, v: &Value| {
            let mut b = serde_json::to_vec(v).unwrap();
            b.push(b'\n');
            stream.write_all(&b).unwrap();
            stream.flush().unwrap();
        };
        let recv = |r: &mut BufReader<UnixStream>| -> Value {
            let mut line = String::new();
            assert!(r.read_line(&mut line).unwrap() > 0);
            serde_json::from_str(&line).unwrap()
        };

        // 1. Handshake
        send(
            &mut client,
            &json!({
                "type": "hello",
                "agent_id": "custom-muse",
                "name": "Muse",
                "version": 1,
                "capabilities": {
                    "send": true,
                    "start": true,
                    "interrupt": true,
                    "focus": true,
                    "quota": true
                }
            }),
        );
        let ack = recv(&mut reader);
        assert_eq!(ack["type"], "hello_ack");
        assert_eq!(ack["ok"], true);

        // 2. Upstream session.created event reaches Hooks::drain_events
        send(
            &mut client,
            &json!({
                "type": "event",
                "event": {
                    "type": "session.created",
                    "session_id": "conv-1",
                    "title": "Design review"
                }
            }),
        );
        let event = (0..100)
            .find_map(|_| {
                let mut drained = hooks.drain_events();
                if drained.is_empty() {
                    std::thread::sleep(Duration::from_millis(10));
                    None
                } else {
                    Some(drained.remove(0))
                }
            })
            .expect("expected custom-muse session.created event");
        assert_eq!(event.source, "custom-muse");
        assert_eq!(event.session_id, "custom-muse:conv-1");
        assert_eq!(event.data["outcome"], "created");

        // 3. Outbound send_message through host dispatch_custom_bridge
        let hub_send = Arc::clone(&hub);
        let send_handle = std::thread::spawn(move || {
            dispatch_custom_bridge(
                &hub_send,
                &json!({
                    "name": "send_message",
                    "arguments": {
                        "to": "custom-muse:conv-1",
                        "text": "Summarize the findings"
                    }
                }),
                Duration::from_secs(5),
            )
            .expect("should route to custom-muse")
            .unwrap()
        });
        let cmd = recv(&mut reader);
        assert_eq!(cmd["type"], "command");
        assert_eq!(cmd["action"], "send_message");
        assert_eq!(cmd["session_id"], "conv-1");
        assert_eq!(cmd["text"], "Summarize the findings");
        let cmd_id = cmd["id"].as_str().unwrap().to_owned();
        send(
            &mut client,
            &json!({
                "type": "command_result",
                "id": cmd_id,
                "ok": true,
                "session_id": "conv-1"
            }),
        );
        let send_res = send_handle.join().unwrap();
        assert_eq!(send_res["ok"], true);
        assert_eq!(send_res["state"], "delivered");
        assert_eq!(send_res["to"]["sessionId"], "custom-muse:conv-1");

        // 4. Outbound start_session through host dispatch_custom_bridge
        let hub_start = Arc::clone(&hub);
        let start_handle = std::thread::spawn(move || {
            dispatch_custom_bridge(
                &hub_start,
                &json!({
                    "name": "start_session",
                    "arguments": {
                        "client": "custom-muse",
                        "text": "Start a new research thread",
                        "title": "Research"
                    }
                }),
                Duration::from_secs(5),
            )
            .expect("should route start_session to custom-muse")
            .unwrap()
        });
        let cmd2 = recv(&mut reader);
        assert_eq!(cmd2["type"], "command");
        assert_eq!(cmd2["action"], "start_session");
        assert_eq!(cmd2["text"], "Start a new research thread");
        assert_eq!(cmd2["title"], "Research");
        let cmd2_id = cmd2["id"].as_str().unwrap().to_owned();
        send(
            &mut client,
            &json!({
                "type": "command_result",
                "id": cmd2_id,
                "ok": true,
                "session_id": "conv-2"
            }),
        );
        let start_res = start_handle.join().unwrap();
        assert_eq!(start_res["ok"], true);
        assert_eq!(start_res["state"], "started");
        assert_eq!(start_res["to"]["sessionId"], "custom-muse:conv-2");

        // 5. Non-custom or unconnected target returns None (falls through)
        assert!(dispatch_custom_bridge(
            &hub,
            &json!({"name": "send_message", "arguments": {"to": "codex:abc", "text": "hi"}}),
            Duration::from_secs(1),
        )
        .is_none());
        assert!(dispatch_custom_bridge(
            &hub,
            &json!({"name": "send_message", "arguments": {"to": "custom-other:abc", "text": "hi"}}),
            Duration::from_secs(1),
        )
        .is_none());

        hooks.stop();
    }

    #[cfg(unix)]
    #[test]
    fn custom_bridge_routes_under_default_preferences_with_icon_registration() {
        use agent_hud_runtime::hooks::{custom_bridge, Hooks};
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::UnixStream;

        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let mut hooks = Hooks::start(
            data.clone(),
            agent_hud_runtime::Requests::default(),
            Arc::new(|| {}),
        )
        .unwrap();
        hooks.start_custom_bridge().unwrap();
        let hub = hooks.custom_bridge();

        let mut client = UnixStream::connect(custom_bridge::socket_path(&data)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(client.try_clone().unwrap());
        let send = |stream: &mut UnixStream, v: &Value| {
            let mut b = serde_json::to_vec(v).unwrap();
            b.push(b'\n');
            stream.write_all(&b).unwrap();
            stream.flush().unwrap();
        };
        let recv = |r: &mut BufReader<UnixStream>| -> Value {
            let mut line = String::new();
            assert!(r.read_line(&mut line).unwrap() > 0);
            serde_json::from_str(&line).unwrap()
        };

        // Connect before enabling (auto-discovery), then enable via Settings with icon.
        send(
            &mut client,
            &json!({
                "type": "hello",
                "agent_id": "custom-muse",
                "name": "Muse",
                "icon": "data:image/png;base64,iVBORw0KGgo=",
                "version": 1,
                "capabilities": { "send": true, "start": true }
            }),
        );
        let ack = recv(&mut reader);
        assert_eq!(ack["ok"], true);
        assert_eq!(ack["enabled"], false);
        assert!(!hub.is_connected("custom-muse"));

        hooks
            .custom_agents(&json!({
                "change": {
                    "id": "custom-muse",
                    "name": "Muse",
                    "icon": "data:image/png;base64,iVBORw0KGgo="
                }
            }))
            .unwrap();
        hub.notify_registration_changed(Some("custom-muse"));
        let status = recv(&mut reader);
        assert_eq!(status["type"], "status");
        assert_eq!(status["enabled"], true);
        assert!(hub.is_connected("custom-muse"));

        // Omitted `agentMessages` key uses default Preferences (enabled: true).
        let default_settings = json!({});
        assert!(Preferences::read(&default_settings).enabled);

        let hub_send = Arc::clone(&hub);
        let handle = std::thread::spawn(move || {
            dispatch_custom_bridge_if_enabled(
                &default_settings,
                &hub_send,
                &json!({
                    "name": "send_message",
                    "arguments": { "to": "custom-muse:default", "text": "Ping Muse" }
                }),
                Duration::from_secs(5),
                Arc::new(|_| {}),
            )
            .expect("should route custom-muse under default Preferences")
            .unwrap()
        });

        let cmd = recv(&mut reader);
        assert_eq!(cmd["type"], "command");
        assert_eq!(cmd["action"], "send_message");
        assert_eq!(cmd["session_id"], "default");
        assert_eq!(cmd["text"], "Ping Muse");
        send(
            &mut client,
            &json!({
                "type": "command_result",
                "id": cmd["id"],
                "ok": true,
                "session_id": "default"
            }),
        );
        let res = handle.join().unwrap();
        assert_eq!(res["ok"], true);
        assert_eq!(res["state"], "delivered");
        assert_eq!(res["to"]["sessionId"], "custom-muse:default");

        // Async event-driven require_reply: send_message returns "delivered" immediately
        // upon fast delivery ack, then a later `session.turn.completed` event with
        // `message` + `files` transitions it to "replied", wakes `get_message(id, wait: 5)`,
        // emits the return `hud:flight`, and appears in `list_messages`.
        let hub_reply = Arc::clone(&hub);
        let flights = Arc::new(Mutex::new(Vec::<Flight>::new()));
        let flights_cb = Arc::clone(&flights);
        let reply_handle = std::thread::spawn(move || {
            dispatch_custom_bridge_with_flight(
                &hub_reply,
                &json!({
                    "name": "send_message",
                    "caller": { "client": "codex", "sessionId": "abc" },
                    "arguments": {
                        "to": "custom-muse:default",
                        "text": "Draw a cat and tell me 2+2",
                        "require_reply": true
                    }
                }),
                Duration::from_secs(5),
                Arc::new(move |flight| flights_cb.lock().unwrap().push(flight)),
            )
            .expect("should route require_reply send_message")
            .unwrap()
        });
        let reply_cmd = recv(&mut reader);
        assert_eq!(reply_cmd["type"], "command");
        assert_eq!(reply_cmd["action"], "send_message");
        assert!(reply_cmd.get("require_reply").is_none());
        send(
            &mut client,
            &json!({
                "type": "command_result",
                "id": reply_cmd["id"],
                "ok": true,
                "session_id": "default"
            }),
        );
        let delivered_res = reply_handle.join().unwrap();
        assert_eq!(delivered_res["ok"], true);
        assert_eq!(delivered_res["state"], "delivered");
        assert!(delivered_res["note"]
            .as_str()
            .unwrap()
            .contains("get_message"));
        let cmd_id = delivered_res["id"].as_str().unwrap().to_owned();

        // get_message(id, wait: 5) waits until session.turn.completed arrives.
        let hub_get = Arc::clone(&hub);
        let get_id = cmd_id.clone();
        let get_handle = std::thread::spawn(move || {
            dispatch_custom_bridge(
                &hub_get,
                &json!({
                    "name": "get_message",
                    "arguments": { "id": get_id, "wait": 5 }
                }),
                Duration::from_secs(5),
            )
            .expect("get_message should match custom-bridge id")
            .unwrap()
        });
        std::thread::sleep(Duration::from_millis(60));
        send(
            &mut client,
            &json!({
                "type": "event",
                "event": {
                    "type": "session.turn.completed",
                    "session_id": "default",
                    "message": "4 — and here is your cat!",
                    "files": [{
                        "path": "/Users/test/Downloads/agent-hud/custom-muse/default/cat.png",
                        "name": "cat.png",
                        "mime": "image/png",
                        "kind": "image"
                    }]
                }
            }),
        );
        let collected = get_handle.join().unwrap();
        assert_eq!(collected["ok"], true);
        assert_eq!(collected["state"], "replied");
        assert_eq!(collected["reply"], "4 — and here is your cat!");
        assert_eq!(
            collected["files"][0]["path"],
            "/Users/test/Downloads/agent-hud/custom-muse/default/cat.png"
        );
        assert!((0..100).any(|_| {
            if flights.lock().unwrap().len() == 2 {
                true
            } else {
                std::thread::sleep(Duration::from_millis(5));
                false
            }
        }));
        let flown = flights.lock().unwrap();
        assert_eq!(flown.len(), 2);
        assert_eq!(flown[0].from, "codex");
        assert_eq!(flown[0].to, "custom-muse");
        assert!(flown[0].from_left);
        assert_eq!(flown[1].from, "custom-muse");
        assert_eq!(flown[1].to, "codex");
        assert!(!flown[1].from_left);
        assert_eq!(flown[0].lane, flown[1].lane);

        // Multimodal attachment send_message + list_messages merge.
        let sample_png = dir.path().join("diagram.png");
        std::fs::write(&sample_png, b"\x89PNG\r\n\x1a\nmock").unwrap();
        let sample_path = sample_png.to_string_lossy().into_owned();
        let hub_files = Arc::clone(&hub);
        let files_handle = std::thread::spawn(move || {
            dispatch_custom_bridge(
                &hub_files,
                &json!({
                    "name": "send_message",
                    "arguments": {
                        "to": "custom-muse:default",
                        "text": "Edit this diagram",
                        "files": [sample_path]
                    }
                }),
                Duration::from_secs(5),
            )
            .expect("should route multimodal send_message")
            .unwrap()
        });
        let files_cmd = recv(&mut reader);
        assert_eq!(files_cmd["type"], "command");
        assert_eq!(files_cmd["attachments"][0]["name"], "diagram.png");
        assert_eq!(files_cmd["attachments"][0]["mime"], "image/png");
        send(
            &mut client,
            &json!({
                "type": "command_result",
                "id": files_cmd["id"],
                "ok": true,
                "session_id": "default"
            }),
        );
        let files_res = files_handle.join().unwrap();
        assert_eq!(files_res["ok"], true);
        assert_eq!(files_res["state"], "delivered");

        let mut list_answer = json!({ "messages": [] });
        merge_custom_messages(&hub, &json!({ "limit": 10 }), &mut list_answer);
        let msgs = list_answer["messages"].as_array().unwrap();
        assert!(msgs.iter().any(|m| {
            m["id"] == cmd_id
                && m["state"] == "replied"
                && m["reply"] == "4 — and here is your cat!"
        }));

        // Ephemeral start_session ID ("tab-123") gets matched and updated to real
        // conversation ID ("real-conv-abc") when session.turn.completed arrives.
        let hub_start = Arc::clone(&hub);
        let start_handle = std::thread::spawn(move || {
            dispatch_custom_bridge(
                &hub_start,
                &json!({
                    "name": "start_session",
                    "caller": { "client": "pi", "sessionId": "pi-1" },
                    "arguments": {
                        "client": "custom-muse",
                        "text": "Draw a dog",
                        "require_reply": true
                    }
                }),
                Duration::from_secs(5),
            )
            .expect("should route start_session")
            .unwrap()
        });
        let start_cmd = recv(&mut reader);
        assert_eq!(start_cmd["action"], "start_session");
        send(
            &mut client,
            &json!({
                "type": "command_result",
                "id": start_cmd["id"],
                "ok": true,
                "session_id": "tab-123"
            }),
        );
        let started_res = start_handle.join().unwrap();
        assert_eq!(started_res["state"], "started");
        assert_eq!(started_res["session_id"], "tab-123");
        let start_id = started_res["id"].as_str().unwrap().to_owned();

        send(
            &mut client,
            &json!({
                "type": "event",
                "event": {
                    "type": "session.turn.completed",
                    "session_id": "real-conv-abc",
                    "message": "Here is your dog!"
                }
            }),
        );
        let completed_start = dispatch_custom_bridge(
            &hub,
            &json!({
                "name": "get_message",
                "arguments": { "id": start_id, "wait": 5 }
            }),
            Duration::from_secs(5),
        )
        .expect("get_message should find start_session record")
        .unwrap();
        assert_eq!(completed_start["state"], "replied");
        assert_eq!(completed_start["session_id"], "real-conv-abc");
        assert_eq!(completed_start["to"]["sessionId"], "custom-muse:real-conv-abc");
        assert_eq!(completed_start["reply"], "Here is your dog!");

        hooks.stop();
    }
}
