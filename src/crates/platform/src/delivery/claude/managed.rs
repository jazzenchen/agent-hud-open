//! One stream-json child for a Claude session taken over by this app.
//! Only its actor touches stdin. A submitted UUID echoed before the original
//! result joins that turn; a replay after the result begins a different turn.
use super::*;
use crate::delivery::process::{CommandPlan, StdioServer};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    process::Stdio,
    sync::{mpsc, Mutex, MutexGuard},
    time::Instant,
};

const ACK: Duration = Duration::from_secs(12);
type Answer = (DeliveryState, Option<String>);
type Reply = mpsc::Sender<Result<Answer>>;

#[derive(Default)]
pub(in crate::delivery) struct Pool(Mutex<HashMap<String, Arc<Session>>>);

struct Session {
    input: mpsc::Sender<Action>,
    state: Arc<Mutex<State>>,
}

enum Action {
    Send(Box<SendRequest>, Instant, Reply),
    Release(mpsc::Sender<bool>),
}

#[derive(Clone, Default)]
struct State {
    active: Option<String>,
    // --resume also replays *historical* user messages. Only an echo of
    // a prompt submitted by this stream may start a running turn.
    pending: Option<String>,
    stopped: Option<String>,
    closed: bool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(in crate::delivery) fn supported(
    runner: &dyn crate::delivery::process::ProcessRunner,
    probe: &CommandPlan,
) -> Result<bool> {
    if !runner.local_stdio() {
        return Ok(false);
    }
    let version = runner.run(probe)?;
    Ok(version.code == Some(0)
        && String::from_utf8_lossy(&version.stdout)
            .split_whitespace()
            .next()
            .is_some_and(|v| {
                use agent_hud_agents::brand::install::version_numbers;
                let minimum = agent_hud_agents::claude::brand::MANAGED.oldest.unwrap();
                version_numbers(v) >= version_numbers(minimum)
            }))
}

pub(in crate::delivery) fn arguments(id: &str, resume: bool) -> Vec<String> {
    [
        "-p",
        if resume { "--resume" } else { "--session-id" },
        id,
        "--verbose",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--replay-user-messages",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

// The native session-action handler and Remote each construct LocalClients.
// They must address the same actor, but never cross a profile boundary.
pub(in crate::delivery) fn for_channel(channel: &std::path::Path) -> Arc<Pool> {
    use std::sync::{LazyLock, Weak};
    static POOLS: LazyLock<Mutex<HashMap<PathBuf, Weak<Pool>>>> = LazyLock::new(Default::default);
    let mut pools = lock(&POOLS);
    pools.retain(|_, value| value.strong_count() > 0);
    if let Some(pool) = pools.get(channel).and_then(Weak::upgrade) {
        return pool;
    }
    let pool = Arc::new(Pool::default());
    pools.insert(channel.to_owned(), Arc::downgrade(&pool));
    pool
}

impl Pool {
    fn get(&self, id: &str) -> Option<Arc<Session>> {
        let mut sessions = lock(&self.0);
        if sessions.get(id).is_some_and(|s| lock(&s.state).closed) {
            sessions.remove(id);
        }
        sessions.get(id).cloned()
    }

    pub(in crate::delivery) fn owns(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    pub(in crate::delivery) fn turn(&self, id: &str) -> Option<String> {
        lock(&self.get(id)?.state).active.clone()
    }

    pub(in crate::delivery) fn stopped(&self, id: &str, prompt: &str) -> bool {
        self.get(id)
            .is_some_and(|s| lock(&s.state).stopped.as_deref() == Some(prompt))
    }

    pub(in crate::delivery) fn project(
        &self,
        turns: &mut std::collections::BTreeMap<String, String>,
    ) {
        for (id, session) in lock(&self.0).iter() {
            let state = lock(&session.state);
            if state.closed {
                continue;
            }
            // Invalidate the cached row on idle takeover and hand-back too.
            // This map is for change detection only. Only turn() goes on the wire.
            let value = state
                .active
                .clone()
                .or_else(|| state.stopped.as_ref().map(|s| format!("stopped:{s}")))
                .unwrap_or_else(|| "managed:idle".into());
            turns.insert(id.clone(), value);
        }
    }

    pub(in crate::delivery) fn start(&self, id: &str, plan: &CommandPlan) -> Result<()> {
        let mut command = crate::os::engine_command(&plan.executable, &plan.arguments)
            .map_err(Failure::Unsupported)?;
        command
            .envs(&plan.environment)
            .env_remove("CLAUDECODE")
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(dir) = &plan.directory {
            command.current_dir(dir);
        }
        let mut io = StdioServer::piped(command, ACK)?;
        let deadline = Instant::now() + plan.timeout;
        io.post(json!({"type":"control_request","request_id":"init","request":{"subtype":"initialize"}}),deadline)?;
        loop {
            let frame = io
                .frame(deadline.saturating_duration_since(Instant::now()))?
                .ok_or(Failure::TimedOut)?;
            verify(id, &frame)?;
            if frame["type"] == "control_response" && frame["response"]["request_id"] == "init" {
                if frame["response"]["subtype"] != "success" {
                    return Err(Failure::Rejected("Claude refused initialization".into()));
                }
                break;
            }
        }
        let (input, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::default()));
        let mut sessions = lock(&self.0);
        if sessions.get(id).is_some_and(|s| !lock(&s.state).closed) {
            return Err(Failure::Rejected("Claude session already managed".into()));
        }
        let name = id.to_owned();
        let shared = state.clone();
        std::thread::Builder::new()
            .name("claude-session".into())
            .spawn(move || {
                let _ = run(&mut io, &name, rx, &shared);
                lock(&shared).closed = true;
            })?;
        sessions.insert(id.into(), Arc::new(Session { input, state }));
        Ok(())
    }

    pub(in crate::delivery) fn send(&self, request: &SendRequest) -> Result<Answer> {
        let session = self.get(&request.session_id).ok_or_else(closed)?;
        let (tx, rx) = mpsc::channel();
        session
            .input
            .send(Action::Send(
                Box::new(request.clone()),
                Instant::now() + ACK,
                tx,
            ))
            .map_err(|_| closed())?;
        rx.recv_timeout(ACK + Duration::from_secs(1))
            .map_err(|_| Failure::AcceptanceUncertain)?
    }

    pub(in crate::delivery) fn release(&self, id: &str) -> Result<bool> {
        let Some(session) = self.get(id) else {
            return Ok(false);
        };
        let (tx, rx) = mpsc::channel();
        session
            .input
            .send(Action::Release(tx))
            .map_err(|_| closed())?;
        if !rx.recv_timeout(ACK).map_err(|_| Failure::TimedOut)? {
            return Err(Failure::Rejected("The session's turn has not ended".into()));
        }
        Ok(true)
    }
}

fn closed() -> Failure {
    Failure::Unavailable("Claude stream closed".into())
}

fn verify(id: &str, frame: &Value) -> Result<()> {
    if frame["session_id"]
        .as_str()
        .is_some_and(|s| !s.is_empty() && s != id)
    {
        return Err(Failure::IdentityConflict);
    }
    Ok(())
}

pub(in crate::delivery) fn check(r: &SendRequest) -> Result<()> {
    if !r.images.is_empty()
        || r.permission.is_some()
        || r.text.trim_start().starts_with('/')
        || (matches!(r.operation, Operation::Steer | Operation::Interrupt)
            && (r.model.is_some() || r.reasoning_effort.is_some()))
        || r.operation == Operation::Start
    {
        return Err(Failure::Unsupported(
            "Managed Claude takes text and optional model and effort at turn start".into(),
        ));
    }
    if r.reasoning_effort
        .as_deref()
        .is_some_and(|level| !super::EFFORTS.contains(&level))
        || r.model
            .as_deref()
            .is_some_and(|model| !models::valid_model_id(model))
    {
        return Err(Failure::InvalidInput(
            "Invalid Claude model or effort".into(),
        ));
    }
    if r.operation == Operation::Interrupt && (!r.text.is_empty() || !r.images.is_empty()) {
        return Err(Failure::InvalidInput(
            "A stop accepts only a turn identity".into(),
        ));
    }
    Ok(())
}

fn run(
    io: &mut StdioServer,
    id: &str,
    rx: mpsc::Receiver<Action>,
    shared: &Mutex<State>,
) -> Result<()> {
    let mut state = State::default();
    loop {
        let wait = if state.active.is_some() {
            Duration::from_millis(20)
        } else {
            Duration::from_millis(400)
        };
        let action = rx.recv_timeout(wait);
        while let Some(event) = io.frame(Duration::ZERO)? {
            verify(id, &event)?;
            state.observe(&event);
        }
        *lock(shared) = state.clone();
        match action {
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Ok(Action::Release(reply)) => {
                if state.active.is_some() {
                    let _ = reply.send(false);
                    continue;
                }
                io.finish_within(Duration::from_secs(3));
                lock(shared).closed = true;
                let _ = reply.send(true);
                return Ok(());
            }
            Ok(Action::Send(request, until, reply)) => {
                let result = dispatch(io, id, &mut state, &request, until);
                *lock(shared) = state.clone();
                let fatal = matches!(result, Err(Failure::IdentityConflict));
                let _ = reply.send(result);
                if fatal {
                    break;
                }
            }
        }
    }
    Ok(())
}

impl State {
    /// Only the submitted command can acknowledge a send. The replay may
    /// arrive with the first model output, long after execution started.
    /// A steer still needs its replay to tell which turn accepted it.
    fn observe(&mut self, event: &Value) -> bool {
        if event["type"] == "result" {
            self.active = None;
            return false;
        }
        let Some(pending) = self.pending.as_deref() else {
            return false;
        };
        let started = self.active.is_none()
            && event["type"] == "command_lifecycle"
            && event["state"] == "started"
            && event["command_uuid"].as_str() == Some(pending);
        let replay = event["type"] == "user"
            && event["isReplay"] == true
            && event["uuid"].as_str() == Some(pending);
        if !started && !replay {
            return false;
        }
        let submitted = self.pending.take();
        if self.active.is_none() {
            self.active = submitted;
            self.stopped = None;
        }
        true
    }
}

fn validate_turn(active: Option<&str>, expected: Option<&str>, steer: bool) -> Result<()> {
    if active.is_none() && steer {
        return Err(Failure::Rejected(NO_TURN_TO_STEER.into()));
    }
    if active.is_none() || expected.is_some_and(|id| Some(id) != active) {
        return Err(Failure::Rejected("The Claude turn has changed".into()));
    }
    Ok(())
}

fn model_applied(asked: &str, actual: &Value) -> bool {
    // Claude resolves its aliases through account and provider settings.
    actual.as_str().is_some_and(|model| {
        !model.is_empty()
            && (matches!(asked, "opus" | "sonnet" | "haiku" | "default" | "fable")
                || asked.eq_ignore_ascii_case(model))
    })
}

// Keep settings on the same stream as the user message. A control response
// acknowledges settings only, never acceptance of the following prompt.
fn configure(
    io: &mut StdioServer,
    id: &str,
    state: &mut State,
    r: &SendRequest,
    deadline: Instant,
) -> Result<()> {
    if r.model.is_none() && r.reasoning_effort.is_none() {
        return Ok(());
    }
    let mut settings = json!({});
    if let Some(model) = &r.model {
        settings["model"] = json!(model);
    }
    if let Some(level) = &r.reasoning_effort {
        settings["effortLevel"] = json!(level);
        // A user-configured environment default otherwise wins over effortLevel.
        // This overlay is scoped to this stream, never the user's settings file.
        settings["env"] = json!({"CLAUDE_CODE_EFFORT_LEVEL":level});
    }
    let mut control = |request: Value| -> Result<Value> {
        let key = uuid::Uuid::new_v4().to_string();
        io.post(
            json!({"type":"control_request","request_id":key,"request":request}),
            deadline,
        )?;
        loop {
            let event = io
                .frame(deadline.saturating_duration_since(Instant::now()))?
                .ok_or(Failure::TimedOut)?;
            verify(id, &event)?;
            state.observe(&event);
            if state.active.is_some() {
                return Err(Failure::Rejected("Claude turn still running".into()));
            }
            if event["type"] == "control_response" && event["response"]["request_id"] == key {
                if event["response"]["subtype"] != "success" {
                    return Err(Failure::Rejected("Claude refused session settings".into()));
                }
                return Ok(event["response"]["response"]["applied"].clone());
            }
            if Instant::now() >= deadline {
                return Err(Failure::TimedOut);
            }
        }
    };
    control(json!({"subtype":"apply_flag_settings","settings":settings}))?;
    let applied = control(json!({"subtype":"get_settings"}))?;
    if r.reasoning_effort
        .as_deref()
        .is_some_and(|e| applied["effort"].as_str() != Some(e))
        || r.model
            .as_deref()
            .is_some_and(|asked| !model_applied(asked, &applied["model"]))
    {
        return Err(Failure::Rejected(
            "Claude did not apply the requested model or effort".into(),
        ));
    }
    Ok(())
}

fn dispatch(
    io: &mut StdioServer,
    id: &str,
    state: &mut State,
    r: &SendRequest,
    deadline: Instant,
) -> Result<Answer> {
    check(r)?;
    let stop = r.operation == Operation::Interrupt;
    let steer = r.operation == Operation::Steer;
    let target = state.active.clone();
    if stop || steer {
        validate_turn(target.as_deref(), r.expected_turn_id.as_deref(), steer)?;
    } else if target.is_some() {
        return Err(Failure::Rejected("Claude turn still running".into()));
    }
    if Instant::now() >= deadline {
        return Err(Failure::TimedOut);
    }
    configure(io, id, state, r, deadline)?;
    let key = uuid::Uuid::new_v4().to_string();
    let mut message = json!({"type":"user","uuid":key,"session_id":id,"parent_tool_use_id":null,
        "message":{"role":"user","content":r.text}});
    if stop {
        message =
            json!({"type":"control_request","request_id":key,"request":{"subtype":"interrupt"}});
    } else if steer {
        // 2.1.353 cancels the original command for "now". "next" joins
        // the next model step without losing the current tool result.
        message["priority"] = json!("next");
    }
    if !stop {
        state.pending = Some(key.clone());
    }
    io.post(message, deadline)
        .map_err(|_| Failure::AcceptanceUncertain)?;
    let mut accepted = false;
    let mut cancelled = false;
    let mut queued = false;
    // A slow tool can keep an accepted steer in Claude's own queue beyond
    // the acknowledgement deadline. It is taken, not yet joined to a turn.
    let timeout = |queued| {
        if queued {
            Ok((DeliveryState::Taken, None))
        } else {
            Err(Failure::AcceptanceUncertain)
        }
    };
    loop {
        let Some(event) = io
            .frame(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| Failure::AcceptanceUncertain)?
        else {
            return timeout(queued);
        };
        verify(id, &event)?;
        if steer && event["type"] == "command_lifecycle" && event["command_uuid"] == key {
            queued = event["state"] == "queued";
        }
        let joined = state.active.is_some() && state.active == target;
        let acknowledged = state.observe(&event);
        if stop {
            if event["type"] == "control_response" && event["response"]["request_id"] == key {
                if event["response"]["subtype"] != "success" {
                    return Err(Failure::Rejected("Claude refused interrupt".into()));
                }
                accepted = true;
            }
            if event["type"] == "command_lifecycle"
                && event["command_uuid"].as_str() == target.as_deref()
            {
                if event["state"] == "completed" {
                    return Err(Failure::Rejected("Claude turn already completed".into()));
                }
                cancelled |= event["state"] == "cancelled";
            }
            if accepted && cancelled {
                state.active = None;
                state.stopped = target.clone();
                return Ok((DeliveryState::Interrupted, target));
            }
        } else if acknowledged {
            if joined && steer {
                return Ok((DeliveryState::Steered, target));
            }
            return Ok((DeliveryState::Started, Some(key)));
        }
        if Instant::now() >= deadline {
            return timeout(queued);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_turn_starts_can_configure_managed_claude() {
        let mut request: SendRequest = serde_json::from_value(json!({
            "provider":"claude","sessionId":"test","requestId":"request","text":"hello",
            "model":"my-model","reasoningEffort":"high"
        }))
        .unwrap();
        assert!(check(&request).is_ok());
        assert!(model_applied("sonnet", &json!("provider-sonnet")));
        assert!(!model_applied("my-model", &json!("other")));
        assert!(!model_applied("sonnet", &Value::Null));
        request.operation = Operation::Steer;
        assert!(check(&request).is_err());
        request.operation = Operation::Automatic;
        request.permission = Some("auto".into());
        assert!(check(&request).is_err());
        request.permission = None;
        request.reasoning_effort = Some("bogus".into());
        assert!(check(&request).is_err());
        request.reasoning_effort = None;
        request.text = "/model sonnet".into();
        assert!(check(&request).is_err());
    }

    #[test]
    fn native_actions_and_remote_share_one_owner_per_profile() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("a");
        let a = for_channel(&profile);
        assert!(Arc::ptr_eq(&a, &for_channel(&profile)));
        assert!(!Arc::ptr_eq(&a, &for_channel(&dir.path().join("b"))));
        let state = Arc::new(Mutex::new(State::default()));
        let (input, _) = mpsc::channel();
        lock(&a.0).insert(
            "qa".into(),
            Arc::new(Session {
                input,
                state: state.clone(),
            }),
        );
        let mut projected = Default::default();
        a.project(&mut projected);
        assert!(projected.contains_key("qa"));
        assert!(a.turn("qa").is_none());
        lock(&state).closed = true;
        let mut released = Default::default();
        a.project(&mut released);
        assert!(released.is_empty());
    }

    #[test]
    fn starting_the_submitted_command_confirms_before_model_output() {
        let mut state = State {
            pending: Some("sent".into()),
            ..Default::default()
        };
        let command =
            |id, status| json!({"type":"command_lifecycle","command_uuid":id,"state":status});
        assert!(!state.observe(&command("other", "started")));
        assert!(!state.observe(&command("sent", "queued")));
        assert!(state.observe(&command("sent", "started")));
        assert_eq!(state.active.as_deref(), Some("sent"));
        state.pending = Some("steer".into());
        assert!(!state.observe(&command("steer", "started")));
        assert!(!state.observe(&json!({"type":"user","isReplay":true,"uuid":"sent"})));
        assert!(state.observe(&json!({"type":"user","isReplay":true,"uuid":"steer"})));
        assert_eq!(state.active.as_deref(), Some("sent"));
        state.observe(&json!({"type":"result"}));
        assert!(!state.observe(&command("sent", "started")));
        assert!(state.active.is_none());
    }

    #[test]
    fn replay_joins_only_before_result() {
        let mut state = State::default();
        let replay = |id| json!({"type":"user","isReplay":true,"uuid":id});
        state.observe(&replay("historic"));
        assert!(state.active.is_none());
        state.pending = Some("original".into());
        state.observe(&replay("original"));
        state.pending = Some("correction".into());
        state.observe(&replay("correction"));
        assert_eq!(state.active.as_deref(), Some("original"));
        state.observe(&json!({"type":"result"}));
        state.observe(&replay("original"));
        assert!(state.active.is_none());
        state.pending = Some("late".into());
        state.observe(&replay("late"));
        assert_eq!(state.active.as_deref(), Some("late"));
    }

    #[test]
    fn stale_controls_cannot_target_a_replacement_or_be_requeued() {
        for steer in [true, false] {
            assert!(matches!(validate_turn(Some("new"), Some("old"), steer),
                Err(Failure::Rejected(message)) if message != NO_TURN_TO_STEER));
        }
        assert!(validate_turn(None, None, false).is_err());
        assert!(verify("one", &json!({"session_id":"two"})).is_err());
    }
}
