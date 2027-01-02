//! Public local MCP channel, attached to the application's existing owners.
use super::{
    backend::Backend, messages::AgentMessages, presentation::Presentation,
    session_actions::SessionActions,
};
use crate::service::fair::Fair;
use agent_hud_runtime::{
    delivery::By,
    local_tools::{self, Server},
};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock, PoisonError, RwLock, Weak,
    },
};
use tauri::Manager;

mod caller;
mod devices;
use caller::with_caller;
enum ChannelState {
    Disabled,
    Listening(Server),
    Failed(String),
}
impl ChannelState {
    fn configure(
        &mut self,
        enabled: bool,
        start: impl FnOnce() -> Result<Server, String>,
    ) -> Value {
        if !enabled {
            *self = Self::Disabled;
        } else if matches!(*self, Self::Disabled) {
            *self = match start() {
                Ok(server) => Self::Listening(server),
                Err(error) => Self::Failed(error),
            };
        }
        let (listening, notice) = match &*self {
            Self::Disabled => (false, None),
            Self::Listening(server) if server.is_listening() => (true, None),
            Self::Listening(_) => (
                false,
                Some("The local tools channel stopped; reopen it in Settings"),
            ),
            Self::Failed(error) => (false, Some(error.as_str())),
        };
        json!({"supported":local_tools::supported(),"enabled":enabled,"listening":listening,"notice":notice})
    }
}
/// The snapshot the last pass published, read without the application's
/// lock (`Service::latest_snapshot`).
pub(crate) type Published = Arc<RwLock<Option<Arc<Value>>>>;

pub(super) struct ToolsChannel {
    app: tauri::AppHandle,
    backend: Weak<Fair<Backend>>,
    published: Published,
    pub(super) devices: Arc<OnceLock<crate::extension::Query>>,
    /// Agent messages, once they have started: kept here so a call to them
    /// never takes the application's lock to find them.
    messages: Arc<OnceLock<Arc<AgentMessages>>>,
    actions: Arc<OnceLock<Arc<SessionActions>>>,
    pub(super) directory: PathBuf,
    state: Mutex<ChannelState>,
    /// The agent-messages tools last kept for relays that cannot ask the app.
    kept: Mutex<Option<Value>>,
}
impl ToolsChannel {
    pub(super) fn new(
        app: tauri::AppHandle,
        backend: Weak<Fair<Backend>>,
        published: Published,
        directory: PathBuf,
    ) -> Self {
        Self {
            app,
            backend,
            published,
            devices: Arc::default(),
            messages: Arc::new(OnceLock::new()),
            actions: Arc::new(OnceLock::new()),
            directory,
            state: Mutex::new(ChannelState::Disabled),
            kept: Mutex::new(None),
        }
    }
    pub(super) fn set_owners(&self, messages: Arc<AgentMessages>, actions: Arc<SessionActions>) {
        let _ = self.messages.set(messages);
        let _ = self.actions.set(actions);
    }
    /// Keeps the agent-messages tools as a relay would be told them now. A
    /// relay a client starts while the app is away (an update stops them all)
    /// lists these, and Codex reads a relay's tools only when it starts one.
    pub(super) fn keep_host_tools(&self, snapshot: &Value) {
        let tools = devices::catalog(snapshot, self.devices.get().is_some());
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.as_ref() != Some(&tools)
            && local_tools::save_host_tools(&self.directory, &tools).is_ok()
        {
            *kept = Some(tools);
        }
    }
    pub(super) fn configure(&self, enabled: bool) -> Value {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.configure(enabled, || {
            let owners = Owners {
                devices: self.devices.clone(),
                backend: self.backend.clone(),
                published: Arc::clone(&self.published),
                messages: Arc::clone(&self.messages),
                actions: Arc::clone(&self.actions),
            };
            let app = self.app.clone();
            let handler = Arc::new(move |request: Value, active: &AtomicBool| {
                let id = request.get("id").cloned().unwrap_or(Value::Null);
                match handle(&app, &owners, &request, active) {
                    Ok(result) => json!({"id":id,"result":result}),
                    Err(error) => {
                        json!({"id":id,"error":{"code":"tools_unavailable","message":error}})
                    }
                }
            });
            Server::start(&self.directory, handler)
        })
    }
    pub(super) fn stop(&self) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = ChannelState::Disabled;
    }
}

/// What a tool call reads: the published snapshot and agent messages without
/// the application's lock, the Backend only for what needs its runtime.
struct Owners {
    devices: Arc<OnceLock<crate::extension::Query>>,
    backend: Weak<Fair<Backend>>,
    published: Published,
    messages: Arc<OnceLock<Arc<AgentMessages>>>,
    actions: Arc<OnceLock<Arc<SessionActions>>>,
}

/// One call from the relay. A read of what the last pass published (the
/// snapshot, the agent-messages tools and calls) never waits for a
/// collection pass, which can run for seconds on a large ledger (Open #211);
/// `refresh`, queries of the ledger and changes take the lock, after the pass
/// under way.
fn handle(
    app: &tauri::AppHandle,
    owners: &Owners,
    request: &Value,
    active: &AtomicBool,
) -> Result<Value, String> {
    let backend = owners
        .backend
        .upgrade()
        .ok_or("The application is stopping")?;
    let method = request["method"]
        .as_str()
        .ok_or("Tool method is required")?;
    let params = request.get("params").cloned().unwrap_or(json!({}));
    let published = owners
        .published
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if !active.load(Ordering::Acquire) {
        return Err("Local tools are disabled".into());
    }
    if HOST_METHODS.contains(&method) {
        if method == "host_tools" {
            return Ok(devices::catalog(
                published.as_deref().unwrap_or(&Value::Null),
                owners.devices.get().is_some(),
            ));
        }
        let plugin = app.state::<super::deepseek_plugin::DeepSeekPlugin>();
        let data = agent_hud_runtime::local_tools_directory().ok();
        let params = with_caller(
            (plugin.channel(), data.as_deref()),
            published.as_deref(),
            params,
            std::time::SystemTime::now(),
        );
        let params = if let Some(hint) = params["geminiTaskHint"].as_str() {
            if !matches!(
                params["name"].as_str(),
                Some("send_message" | "start_session")
            ) || !published
                .as_ref()
                .is_some_and(|s| s["settings"]["agentMessages"] == true)
            {
                return Err("Agent messaging is disabled".into());
            }
            let id = agent_hud_runtime::gemini_task_origin(
                hint,
                params["call"].as_str().ok_or("Missing call id")?,
            )?;
            let mut bound = params;
            bound.as_object_mut().unwrap().remove("geminiTaskHint");
            bound["caller"] = json!({"client":"gemini","sessionId":id});
            bound
        } else {
            params
        };
        let params = devices::local_target(params);
        if let Some(answer) = devices::dispatch(
            owners.devices.get(),
            &params,
            published.as_deref().unwrap_or(&Value::Null),
        ) {
            return answer;
        }
        if SessionActions::answers(&params) {
            // It waits for the person, and takes none of the messages' lock.
            let on = published
                .as_deref()
                .is_some_and(|snapshot| snapshot["settings"]["agentMessages"] == true);
            return match owners.actions.get().filter(|_| on) {
                Some(actions) => actions.propose(&params),
                None => Err("Local tools are disabled".into()),
            };
        }
        return owners
            .messages
            .get()
            .ok_or("Application data is loading")?
            .call(&params, &|session| match owners.actions.get() {
                Some(actions) => actions
                    .ready(session.provider.as_str(), &session.session_id, By::Agent)
                    .is_ok(),
                None => false,
            });
    }
    let published = published.ok_or("Application data is loading")?;
    if published["settings"]["hudTools"] != true {
        return Err("Local tools are disabled".into());
    }
    let mut params = params;
    if method == "session_detail" && params["device"] == "local" {
        params.as_object_mut().unwrap().remove("device");
    }
    if method == "session_detail" && params.get("device").is_some() {
        return owners.devices.get().ok_or("Device transport unavailable")?(
            "read_session",
            json!({"arguments":params}),
        );
    }
    match method {
        "snapshot" => return Ok(published.as_ref().clone()),
        "get_hud_screenshot" => return super::picture::capture(app, params),
        _ => {}
    }
    let mut owner = backend.lock().unwrap_or_else(PoisonError::into_inner);
    let snapshot = owner
        .snapshot
        .as_ref()
        .ok_or("Application data is loading")?;
    match method {
        "refresh" => Ok(snapshot.as_ref().clone()),
        "statistics" | "session_detail" | "sessions" => owner.runtime.local_query(method, params),
        "set_setting" => {
            let key = params["key"]
                .as_str()
                .ok_or("Presentation preference is required")?;
            let value = params.get("value").ok_or("Preference value is required")?;
            let settings = owner.runtime.set_presentation(key, value)?;
            owner.replace_settings(settings);
            owner.publish_snapshot(app);
            if let Some(view) = app.state::<Presentation>().manual_app_edit(key) {
                crate::coordinator::presentation_changed(app, &view);
            }
            Ok(owner.snapshot.as_ref().unwrap().as_ref().clone())
        }
        "get_hud" | "draft_hud" | "discard_hud_draft" | "finish_hud_edit" => {
            let snapshot = Arc::clone(snapshot);
            // The models and agents the token chart can draw, from the ledger over its
            // longest period, 30 days: what get_hud offers and a proposal may name.
            // Read before the owner lock is released; never invented from the HUD tail.
            let catalog = token_catalog(&snapshot["generatedAt"]).map(|range| {
                owner
                    .runtime
                    .local_query("statistics", range)
                    .unwrap_or_else(|error| json!({"error": error}))
            });
            drop(owner);
            let presentation = app.state::<Presentation>();
            let result = presentation.tool(method, params, &snapshot, catalog.as_ref())?;
            if method != "get_hud" {
                crate::coordinator::presentation_changed(app, &presentation.view());
            }
            Ok(result)
        }
        _ => Err("Unknown local application tool".into()),
    }
}

/// What the relay asks of agent messages: their tools while they are on, and
/// running one.
const HOST_METHODS: [&str; 2] = ["host_tools", "host_tool"];

/// Whether the channel listens: while agents may arrange the HUD or message
/// each other.
pub(super) fn channel_wanted(settings: &Value) -> bool {
    settings["hudTools"] == true || settings["agentMessages"] == true
}

/// The statistics query for the token chart's catalog: the 30 days up to the
/// snapshot, the chart's longest period. Nil without a readable snapshot time.
fn token_catalog(generated_at: &Value) -> Option<Value> {
    let to = chrono::DateTime::parse_from_rfc3339(generated_at.as_str()?).ok()?;
    let from = to - chrono::Duration::days(30);
    Some(
        json!({"from":from.to_rfc3339(),"to":to.to_rfc3339(),"bucketMinutes":1440,"timeZone":"UTC"}),
    )
}

#[cfg(test)]
mod tests {
    use super::caller::hook_caller;
    use super::*;

    #[test]
    fn a_harness_caller_comes_from_the_plugins_note_and_parent_never_reaches_the_tools() {
        use agent_hud_runtime::deepseek_plugin::DeepSeekChannel;
        let temp = tempfile::tempdir().unwrap();
        let channel = DeepSeekChannel::new(temp.path().to_path_buf());
        let notes = temp.path().join("calls/777");
        std::fs::create_dir_all(&notes).unwrap();
        std::fs::write(
            notes.join("n.json"),
            json!({"tool":"some_tool","arguments":{"text":"hi"},"sessionId":"session-a","at":1})
                .to_string(),
        )
        .unwrap();
        let now = std::time::SystemTime::now();
        let call = |parent: Value, caller: Value| json!({"name":"some_tool","arguments":{"text":"hi"},"caller":caller,"parent":parent});
        assert_eq!(
            with_caller((&channel, None), None, call(json!(777), Value::Null), now),
            json!({"name":"some_tool","arguments":{"text":"hi"},"caller":{"client":"deepseek","sessionId":"session-a","turnId":null}})
        );
        // Another host, or a parent that is not a process id: the caller stays unknown.
        for parent in [json!(778), json!("777")] {
            assert_eq!(
                with_caller((&channel, None), None, call(parent, Value::Null), now),
                json!({"name":"some_tool","arguments":{"text":"hi"},"caller":null})
            );
        }
        // A caller the client named itself is kept.
        let codex = json!({"client":"codex","sessionId":"t","turnId":null});
        assert_eq!(
            with_caller((&channel, None), None, call(json!(777), codex.clone()), now)["caller"],
            codex
        );
        // A Harness host opened from a Claude Code session carries that
        // session's id into its relay; the plugin's note names the caller.
        let claude = json!({"client":"claude","sessionId":"c","turnId":null});
        assert_eq!(
            with_caller(
                (&channel, None),
                None,
                call(json!(777), claude.clone()),
                now
            )["caller"],
            json!({"client":"deepseek","sessionId":"session-a","turnId":null})
        );
        // Claude Code itself: no plugin notes under its process.
        assert_eq!(
            with_caller(
                (&channel, None),
                None,
                call(json!(778), claude.clone()),
                now
            )["caller"],
            claude
        );
        // Other host methods pass as they came.
        assert_eq!(
            with_caller((&channel, None), None, json!({}), now),
            json!({})
        );
    }

    #[test]
    fn the_channel_listens_while_agents_may_arrange_the_hud_or_message() {
        assert!(!channel_wanted(&json!({})));
        assert!(!channel_wanted(
            &json!({"hudTools":false,"agentMessages":false})
        ));
        assert!(channel_wanted(&json!({"hudTools":true})));
        assert!(channel_wanted(&json!({"agentMessages":true})));
    }

    #[test]
    fn only_the_two_host_methods_are_agent_messages() {
        // Every other method that comes through the tools channel is HUD
        // tools', where an unknown one is refused.
        for method in ["host_tools", "host_tool"] {
            assert!(HOST_METHODS.contains(&method));
        }
        for method in ["status", "snapshot", "get_hud", "send_message"] {
            assert!(!HOST_METHODS.contains(&method));
        }
    }

    #[test]
    fn a_hook_clients_call_is_named_by_the_process_its_session_runs_from() {
        let session = |id: &str, source: &str, state: &str, pids: Value| json!({"id":id,"source":source,"state":"idle","parentId":null,"hooks":{"pids":pids,"state":state}});
        let snapshot = json!({"sessions":[
            // Two command-line sessions, one process each.
            session("kimi:session_a:main","kimi","running",json!([801, 800])),
            session("kimi:session_b:main","kimi","idle",json!([811, 810])),
            // A desktop app's chats, all from one process.
            session("trae:x","trae","idle",json!([900, 901])),
            session("trae:y","trae","running",json!([900, 901])),
            session("trae:z","trae","running",json!([900, 901])),
            session("cursor:q","cursor","idle",json!([950])),
            session("cursor:r","cursor","idle",json!([950])),
        ]});
        let named = |parent| hook_caller(&[parent], &snapshot).map(|c| c["sessionId"].clone());
        assert_eq!(named(800), Some(json!("kimi:session_a:main")));
        assert_eq!(named(810), Some(json!("kimi:session_b:main")));
        // Two TRAE chats mid-turn: which one called is unknown.
        assert_eq!(named(900), None);
        // None mid-turn: unknown too.
        assert_eq!(named(950), None);
        assert_eq!(named(1234), None);
        let one_running = json!({"sessions":[
            session("trae:x","trae","idle",json!([900])),
            session("trae:y","trae","running",json!([900])),
        ]});
        assert_eq!(
            hook_caller(&[900], &one_running),
            Some(json!({"client":"trae","sessionId":"trae:y","turnId":null}))
        );
        // TRAE runs its hooks from one helper and its MCP servers from
        // another: they meet at the app's own process, above both.
        let helpers = json!({"sessions":[
            session("trae:y","trae","running",json!([7024, 7023, 5781, 5759])),
            session("kimi:session_c:main","kimi","idle",json!([601, 600])),
        ]});
        assert_eq!(
            hook_caller(&[5777, 5759], &helpers).map(|c| c["sessionId"].clone()),
            Some(json!("trae:y"))
        );
        // The nearest process decides: a session started by the relay's own
        // parent wins over the app above it.
        assert_eq!(
            hook_caller(&[600, 5759], &helpers).map(|c| c["sessionId"].clone()),
            Some(json!("kimi:session_c:main"))
        );
        // Kimi started from a Claude Code shell inherits Claude Code's session
        // id; its own hooks win over it. Codex's own naming stays.
        let channel = agent_hud_runtime::deepseek_plugin::DeepSeekChannel::new(
            tempfile::tempdir().unwrap().keep(),
        );
        let call = |caller: Value| json!({"name":"send_message","arguments":{},"caller":caller,"parent":800});
        let now = std::time::SystemTime::now();
        let claude = json!({"client":"claude","sessionId":"c","turnId":null});
        assert_eq!(
            with_caller((&channel, None), Some(&snapshot), call(claude.clone()), now)["caller"]
                ["sessionId"],
            "kimi:session_a:main"
        );
        let codex = json!({"client":"codex","sessionId":"t","turnId":null});
        assert_eq!(
            with_caller((&channel, None), Some(&snapshot), call(codex.clone()), now)["caller"],
            codex
        );
        let elsewhere = json!({"name":"x","arguments":{},"caller":claude.clone(),"parent":4242});
        assert_eq!(
            with_caller((&channel, None), Some(&snapshot), elsewhere, now)["caller"],
            claude
        );
    }

    #[test]
    fn trae_cn_parallel_replies_bind_only_to_each_sessions_delivered_message() {
        use agent_hud_runtime::deepseek_plugin::DeepSeekChannel;
        let temp = tempfile::tempdir().unwrap();
        let channel = DeepSeekChannel::new(temp.path().join("ds"));
        let now = std::time::SystemTime::now();
        let session = |id: &str, delivered: &str, state: &str| {
            json!({
                "id": id, "source": "trae-cn", "state": state, "parentId": null, "project": "shared",
                "liveFacts": {"delivered": delivered},
                "hooks": {"pids": [7024, 7023, 5781, 5759], "state": state}
            })
        };
        let snapshot = json!({"sessions": [
            session("trae-cn:one", "m-one", "running"),
            session("trae-cn:two", "m-two", "running"),
        ]});
        let call = |reply_to: &str| {
            json!({"name": "reply_message", "arguments": {"reply_to": reply_to, "text": "done"},
                   "caller": null, "parent": 5759})
        };
        let caller = |reply_to: &str| {
            with_caller((&channel, None), Some(&snapshot), call(reply_to), now)["caller"].clone()
        };
        // Two simultaneously running chats: each reply resolves by its own
        // Hook observation naming that exact delivered message.
        assert_eq!(
            caller("m-one"),
            json!({"client": "trae-cn", "sessionId": "trae-cn:one", "turnId": null})
        );
        assert_eq!(
            caller("m-two"),
            json!({"client": "trae-cn", "sessionId": "trae-cn:two", "turnId": null})
        );
        // Unknown reply_to: no guessed running chat, anonymous refusal.
        assert_eq!(caller("m-other"), Value::Null);
        // A reply_to with no delivered evidence on either running chat.
        let no_delivery = json!({"sessions": [
            session("trae-cn:one", "m-old", "running"),
            session("trae-cn:two", "m-two", "running"),
        ]});
        assert_eq!(
            with_caller((&channel, None), Some(&no_delivery), call("m-other"), now)["caller"],
            Value::Null
        );
        // Two chats claiming the same delivered message are ambiguous.
        let duplicate = json!({"sessions": [
            session("trae-cn:one", "m-same", "running"),
            session("trae-cn:two", "m-same", "running"),
        ]});
        assert_eq!(
            with_caller((&channel, None), Some(&duplicate), call("m-same"), now)["caller"],
            Value::Null
        );
        // An idle chat's delivered id does not authorize a reply.
        let idle = json!({"sessions": [
            session("trae-cn:one", "m-one", "idle"),
            session("trae-cn:two", "m-two", "running"),
        ]});
        assert_eq!(
            with_caller((&channel, None), Some(&idle), call("m-one"), now)["caller"],
            Value::Null
        );
        // A waiting (in-turn attention) chat with exact evidence still binds.
        let waiting = json!({"sessions": [
            session("trae-cn:one", "m-one", "running"),
            session("trae-cn:two", "m-two", "waiting"),
        ]});
        assert_eq!(
            with_caller((&channel, None), Some(&waiting), call("m-two"), now)["caller"]
                ["sessionId"],
            "trae-cn:two"
        );
        // A different process tree has no TRAE CN Hook evidence.
        let elsewhere = json!({"name": "reply_message",
            "arguments": {"reply_to": "m-one", "text": "done"}, "caller": null, "parent": 4242});
        assert_eq!(
            with_caller((&channel, None), Some(&snapshot), elsewhere, now)["caller"],
            Value::Null
        );
        // send_message has no reply_to identity evidence: two running chats
        // remain anonymous rather than guessing one.
        let send = json!({"name": "send_message", "arguments": {"to": "codex:x", "text": "hi"},
                          "caller": null, "parent": 5759});
        assert_eq!(
            with_caller((&channel, None), Some(&snapshot), send, now)["caller"],
            Value::Null
        );
    }

    #[test]
    fn cursor_requires_unique_call_note_and_never_falls_back_to_hook_caller() {
        use agent_hud_runtime::deepseek_plugin::DeepSeekChannel;
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let channel = DeepSeekChannel::new(temp.path().join("ds"));
        let now = std::time::SystemTime::now();
        let at = now
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let args = json!({"to":"codex:target-1","text":"hello"});
        // Snapshot shows one running Cursor chat on PID 950: hook_caller alone
        // would guess it, so with_caller must NOT fall back for Cursor.
        let snapshot = json!({"sessions":[
            {"id":"cursor:chat-beta","source":"cursor","state":"running","parentId":null,"hooks":{"pids":[950],"state":"running"}}
        ]});
        let call = || json!({"name":"send_message","arguments":args,"caller":null,"parent":950});

        // 1) No call note at all -> refuses anonymously (does not guess cursor:chat-beta).
        assert_eq!(
            with_caller((&channel, Some(&data)), Some(&snapshot), call(), now)["caller"],
            Value::Null
        );

        // 2) Mismatched call note -> Conflict -> refuses anonymously without fallback.
        let pid_dir = data.join("hook-channel/calls/950");
        std::fs::create_dir_all(&pid_dir).unwrap();
        std::fs::write(
            pid_dir.join("c-other.json"),
            json!({"tool":"send_message","arguments":{"to":"codex:target-1","text":"diff"},"sessionId":"cursor:chat-alpha","at":at}).to_string(),
        )
        .unwrap();
        assert_eq!(
            with_caller((&channel, Some(&data)), Some(&snapshot), call(), now)["caller"],
            Value::Null
        );

        // 3) Exact unique call note -> resolves exact session (not the snapshot's other chat).
        std::fs::write(
            pid_dir.join("c-exact.json"),
            json!({"tool":"send_message","arguments":args,"sessionId":"cursor:chat-alpha","at":at})
                .to_string(),
        )
        .unwrap();
        assert_eq!(
            with_caller((&channel, Some(&data)), Some(&snapshot), call(), now)["caller"],
            json!({"client":"cursor","sessionId":"cursor:chat-alpha","turnId":null})
        );

        // 4) Concurrent same-argument call note from another chat -> Conflict -> refuses anonymously.
        std::fs::write(
            pid_dir.join("c-race.json"),
            json!({"tool":"send_message","arguments":args,"sessionId":"cursor:chat-beta","at":at})
                .to_string(),
        )
        .unwrap();
        assert_eq!(
            with_caller((&channel, Some(&data)), Some(&snapshot), call(), now)["caller"],
            Value::Null
        );

        // 5) After clearing both exact notes (or expiry), refuses anonymously again.
        std::fs::remove_file(pid_dir.join("c-exact.json")).unwrap();
        std::fs::remove_file(pid_dir.join("c-race.json")).unwrap();
        assert_eq!(
            with_caller((&channel, Some(&data)), Some(&snapshot), call(), now)["caller"],
            Value::Null
        );

        // 6) Regression: non-Cursor notes_calls clients (e.g. WorkBuddy) preserve
        // their original fallback to hook_caller when no call-note matches.
        let wb_snapshot = json!({"sessions":[
            {"id":"workbuddy:wb-1","source":"workbuddy","state":"running","parentId":null,"hooks":{"pids":[960],"state":"running"}}
        ]});
        let wb_dir = data.join("hook-channel/calls/960");
        std::fs::create_dir_all(&wb_dir).unwrap();
        std::fs::write(
            wb_dir.join("wb-other.json"),
            json!({"tool":"send_message","arguments":{"to":"codex:1","text":"other"},"sessionId":"workbuddy:wb-2","at":at}).to_string(),
        )
        .unwrap();
        let wb_call = json!({"name":"send_message","arguments":args,"caller":null,"parent":960});
        assert_eq!(
            with_caller((&channel, Some(&data)), Some(&wb_snapshot), wb_call, now)["caller"],
            json!({"client":"workbuddy","sessionId":"workbuddy:wb-1","turnId":null})
        );
    }
}
