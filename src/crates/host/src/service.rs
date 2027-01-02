//! The data service: the Backend, the hooks, the product extension and the
//! phone share, started with the collector worker and stopped on exit.
use crate::{
    backend::Backend, claude_plugin, coordinator, extension, messages, phones,
    session_actions::SessionActions, tools,
};
use agent_hud_runtime::Runtime;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Condvar, Mutex, PoisonError, RwLock,
};
use tauri::Manager;

mod collector;
pub(crate) mod fair;
use fair::Fair;

pub(crate) struct Service {
    pub(crate) backend: Arc<Fair<Backend>>,
    pub(crate) latest_snapshot: Arc<RwLock<Option<Arc<serde_json::Value>>>>,
    pub(crate) stopped: Arc<AtomicBool>,
    pub(crate) wake: Arc<(Mutex<u8>, Condvar)>,
    pub(crate) hooks: Arc<Mutex<agent_hud_runtime::hooks::Hooks>>,
    pub(crate) custom_bridge: Arc<agent_hud_runtime::hooks::custom_bridge::BridgeHub>,
    pub(crate) local_agents: Arc<agent_hud_runtime::hooks::custom_bridge::LocalAgentManager>,
    pub(crate) hook_actions: Arc<Mutex<()>>,
    pub(crate) extension: Option<Arc<dyn extension::ProductExtension>>,
    pub(crate) share: Option<Arc<agent_hud_share::PhoneShare>>,
    /// Taken before the backend for collection passes and quota edits.
    /// Other UI requests need not wait for an account reading in progress.
    pub(crate) collection: agent_hud_runtime::CollectionGate,
}

/// Wake bits of the collector worker: file changes, or a request to publish.
pub(crate) const DATA: u8 = 1;
pub(crate) const REQUEST: u8 = 2;

pub(crate) fn wake_collector(wake: &(Mutex<u8>, Condvar), bits: u8) {
    let mut changed = wake.0.lock().unwrap_or_else(PoisonError::into_inner);
    *changed |= bits;
    wake.1.notify_one();
}

impl Service {
    /// Ask the collector worker to republish, under the collection gate. A UI
    /// request never reads sources itself, so it cannot overlap an account read.
    pub(crate) fn request_pass(&self) {
        wake_collector(&self.wake, REQUEST);
    }
    pub(crate) fn start(
        app: tauri::AppHandle,
        mut runtime: Runtime,
        extension: Option<Arc<dyn extension::ProductExtension>>,
        tools_directory: std::path::PathBuf,
        share_directory: Option<std::path::PathBuf>,
    ) -> Result<Self, String> {
        let hooks = runtime.hooks_handle();
        let collection = runtime.collection_gate();
        let wake = Arc::new((Mutex::new(0u8), Condvar::new()));
        let watcher_wake = Arc::clone(&wake);
        runtime.set_change_waker(Arc::new(move || wake_collector(&watcher_wake, DATA)));
        let request_wake = Arc::clone(&wake);
        runtime.set_request_waker(Arc::new(move || wake_collector(&request_wake, REQUEST)));
        let latest_snapshot = Arc::new(RwLock::new(None));
        let backend = Arc::new(Fair::new(Backend {
            runtime,
            snapshot: None,
            latest_snapshot: Arc::clone(&latest_snapshot),
            projected: None,
            error: None,
            tools: None,
            messages: None,
            actions: None,
            extension: extension.clone(),
            share: None,
        }));
        let tools = Arc::new(tools::ToolsChannel::new(
            app.clone(),
            Arc::downgrade(&backend),
            Arc::clone(&latest_snapshot),
            tools_directory.clone(),
        ));
        backend.lock().unwrap_or_else(PoisonError::into_inner).tools = Some(Arc::clone(&tools));
        let share = phones::start(
            share_directory,
            extension.as_deref(),
            Arc::downgrade(&backend),
        );
        backend.lock().unwrap_or_else(PoisonError::into_inner).share = share.clone();
        // Whoever sends puts the permission requests of what it drives over
        // ACP to the person.
        let (requests, custom_bridge, local_agents) = {
            let mut hooks = hooks.lock().unwrap_or_else(PoisonError::into_inner);
            let bridge = hooks.custom_bridge();
            let local_agents = hooks.local_agents();
            let app_for_bridge = app.clone();
            bridge.set_on_change(Arc::new(move || {
                crate::activity::publish(
                    &app_for_bridge,
                    "custom-bridge:changed",
                    &serde_json::json!({}),
                );
            }));
            if !app.state::<crate::AppState>().demo {
                if let Err(error) = hooks.start_custom_bridge() {
                    eprintln!("Agent HUD custom bridge: {error}");
                }
                crate::custom_bridge_host::reconcile_all(&tools_directory);
                local_agents.reconcile();
            }
            (hooks.requests(), bridge, local_agents)
        };
        if !app.state::<crate::AppState>().demo {
            agent_hud_runtime::delivery::bind_codex_requests(requests.clone());
        }
        if let Some(product) = &extension {
            let snapshots = Arc::downgrade(&backend);
            let queries = snapshots.clone();
            let answers = snapshots.clone();
            let actions = snapshots.clone();
            let events = app.clone();
            let updates = app.clone();
            let routes = app.clone();
            product.start(extension::HostContext {
                snapshot: Arc::new(move || {
                    let backend = snapshots.upgrade().ok_or("Application is stopping")?;
                    let backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
                    backend
                        .snapshot
                        .as_ref()
                        .map(|snapshot| snapshot.as_ref().clone())
                        .ok_or("Application data is loading".into())
                }),
                query: Arc::new(move |method, params| {
                    let backend = queries.upgrade().ok_or("Application is stopping")?;
                    let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
                    backend.runtime.local_query(method, params)
                }),
                answer: Arc::new(move |id, decision| {
                    let backend = answers.upgrade().ok_or("Application is stopping")?;
                    let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
                    backend.runtime.request(
                        "answer_request",
                        serde_json::json!({"id":id,"decision":decision,"answeredBy":"phone"}),
                    )
                }),
                session_action: Arc::new(move |action, params| {
                    let actions = actions.upgrade().ok_or("Application is stopping")?;
                    let actions = actions
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .actions
                        .clone()
                        .ok_or("Application data is loading")?;
                    actions.act(action, &params)
                }),
                publish: Arc::new(move |value| {
                    use tauri::Emitter;
                    let _ = events.emit("product:event", value);
                }),
                update: Arc::new(move |notice| coordinator::update_notice(&updates, notice)),
                web_routes: Arc::new(move |list| coordinator::web_routes(&routes, list)),
                requests: requests.clone(),
            })?;
        }
        // Agent messages, over the product's senders when it has some.
        let messages = messages::AgentMessages::start(
            &app,
            Arc::downgrade(&backend),
            Arc::clone(&latest_snapshot),
            extension.as_ref().and_then(|product| product.delivery()),
            &tools,
            requests.clone(),
            Arc::clone(&custom_bridge),
        )?;
        let actions = SessionActions::start(
            app.clone(),
            Arc::downgrade(&backend),
            (messages.clients(), messages.drivers()),
            requests,
            app.state::<crate::AppState>().demo,
        )?;
        // Reverse RPC: enabled custom-* bridges can call Agent HUD messaging
        // tools (`list_sessions`, `send_message`, `start_session`, `get_message`,
        // `list_models`) through the same AgentMessages policy & delivery path.
        {
            let local_messages = Arc::downgrade(&messages);
            let restore_actions = Arc::downgrade(&actions);
            custom_bridge.set_hud_call_handler(Arc::new(move |agent_id, method, arguments| {
                let messages = local_messages.upgrade().ok_or("Application is stopping")?;
                let params = serde_json::json!({
                    "name": method,
                    "arguments": arguments,
                    "caller": {
                        "client": agent_id,
                        "sessionId": agent_hud_runtime::hooks::custom_bridge::caller_session_id(agent_id),
                        "turnId": null,
                    },
                });
                messages.call(&params, &|session| {
                    restore_actions.upgrade().is_some_and(|actions| {
                        actions
                            .ready(
                                session.provider.as_str(),
                                &session.session_id,
                                agent_hud_runtime::delivery::By::Agent,
                            )
                            .is_ok()
                    })
                })
            }));
        }
        if let Some(product) = &extension {
            let local = Arc::downgrade(&messages);
            let restore = Arc::downgrade(&actions);
            let data = Arc::downgrade(&backend);
            let published = latest_snapshot.clone();
            if let Some(route) = product.device_transport(Arc::new(move |name, params| {
                let snapshot = published
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone()
                    .ok_or("Application data is loading")?;
                if name == "read_session" {
                    if snapshot["settings"]["hudTools"] != true {
                        return Err("Session reading is disabled".into());
                    }
                    let data = data.upgrade().ok_or("Application is stopping")?;
                    let mut owner = data.lock().unwrap_or_else(PoisonError::into_inner);
                    return owner
                        .runtime
                        .local_query("session_detail", params["arguments"].clone());
                }
                local
                    .upgrade()
                    .ok_or("Application is stopping")?
                    .call(&params, &|s| {
                        restore.upgrade().is_some_and(|actions| {
                            actions
                                .ready(
                                    s.provider.as_str(),
                                    &s.session_id,
                                    agent_hud_runtime::delivery::By::Agent,
                                )
                                .is_ok()
                        })
                    })
            })) {
                tools.attach_devices(route);
            }
        }
        tools.set_owners(Arc::clone(&messages), Arc::clone(&actions));
        {
            let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
            backend.messages = Some(messages);
            backend.actions = Some(actions.clone());
        }
        // Before the first collection pass, so a Claude desktop question the
        // app can answer never shows first as one it cannot: the product's own
        // way into sessions, else Agent HUD's Claude Code plugin.
        let replies = match extension
            .as_ref()
            .and_then(|product| product.session_replies())
        {
            Some(replies) => replies,
            None => app.state::<claude_plugin::ClaudePlugin>().replies()?,
        };
        backend
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .runtime
            .set_session_replies(Some(replies));
        let stopped = Arc::new(AtomicBool::new(false));
        if let Some(sink) = extension
            .as_ref()
            .and_then(|product| product.conversation_sink())
        {
            if !app.state::<crate::AppState>().demo {
                agent_hud_runtime::install_gemini(Arc::downgrade(&latest_snapshot), sink.clone());
            }
            let directory = Arc::downgrade(&backend);
            let stop = Arc::clone(&stopped);
            std::thread::Builder::new()
                .name("agenthud-conversations".into())
                .spawn(move || {
                    let mut feed = agent_hud_runtime::ConversationFeed::default();
                    while !stop.load(Ordering::Acquire) {
                        let Some(owner) = directory.upgrade() else {
                            break;
                        };
                        let sources = owner
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .runtime
                            .conversation_sources();
                        drop(owner);
                        feed.poll(sources, &sink);
                        std::thread::sleep(std::time::Duration::from_secs(2));
                    }
                })
                .map_err(|e| e.to_string())?;
        }
        let worker_backend = Arc::clone(&backend);
        let worker_stopped = Arc::clone(&stopped);
        let worker_wake = Arc::clone(&wake);
        let worker_collection = Arc::clone(&collection);
        std::thread::Builder::new()
            .name("agenthud-data".into())
            .spawn(move || {
                collector::run(
                    app,
                    worker_backend,
                    worker_stopped,
                    worker_wake,
                    worker_collection,
                )
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            backend,
            latest_snapshot,
            stopped,
            wake,
            hooks,
            custom_bridge,
            local_agents,
            hook_actions: Arc::new(Mutex::new(())),
            extension,
            share,
            collection,
        })
    }

    /// On exit: the collector, the product, the share, the hooks, agent
    /// messages, the local tools and the account readers stop.
    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        if let Some(extension) = &self.extension {
            extension.stop();
        }
        if let Some(share) = &self.share {
            share.stop();
        }
        {
            let _changed = self.wake.0.lock().unwrap_or_else(PoisonError::into_inner);
            self.wake.1.notify_one();
        }
        // No Backend lock is held while hooks cancel connections
        // and join their own IPC workers.
        {
            let _action = self
                .hook_actions
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            self.hooks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .stop();
        }
        let messages = self
            .backend
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .messages
            .clone();
        if let Some(messages) = messages {
            messages.stop();
        }
        let backend = self.backend.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tools) = &backend.tools {
            tools.stop();
        }
        backend.runtime.stop_accounts();
    }
}
