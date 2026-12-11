//! A message to a thread Agent HUD took over (`SessionStarts::take_over`):
//! it runs in Agent HUD's own `codex exec resume`, never in Codex's queue,
//! which would wake the desktop app to take the thread back.
use super::*;

/// Runs `request` in a `codex exec resume` of Agent HUD's own, for a thread
/// it took over; refused while another program holds the thread again.
pub(in crate::delivery) fn deliver_own(
    runner: &dyn process::ProcessRunner,
    data: &Path,
    target: &SessionTarget,
    request: &SendRequest,
    queue: Option<&QueueRoute>,
) -> Result<Receipt> {
    // A thread Agent HUD has takes a model, thinking level and permission
    // level with each message; never a steer or a stop (Open: later).
    if matches!(request.operation, Operation::Steer | Operation::Interrupt) {
        return Err(Failure::Unsupported(QUEUE_ONLY.into()));
    }
    let thread = target
        .thread_id
        .as_deref()
        .filter(|thread| valid_uuid(thread))
        .ok_or_else(|| Failure::InvalidInput("Codex thread identity".into()))?;
    let route = queue
        .ok_or_else(|| Failure::Unavailable("No Codex command line to run the message".into()))?;
    if thread_open(data, thread) {
        return Err(Failure::Unavailable(
            "Another program opened the thread again".into(),
        ));
    }
    let settings = exec::settings(request);
    exec::run_resumed(runner, route, data, thread, &request.text, &settings)?;
    Ok(Receipt {
        provider: Provider::Codex,
        session_id: target.session_id.clone(),
        thread_id: target.thread_id.clone(),
        request_id: request.request_id.clone(),
        client_request_id: format!("agent-hud:{}", request.request_id),
        turn_id: None,
        owner_client_id: None,
        state: DeliveryState::Started,
        at_ms: millis(SystemTime::now()),
        reason: Some(exec::RUNNING.into()),
    })
}

impl LocalClients {
    /// Hands `request` to its Codex thread: through Agent HUD's own `codex
    /// exec resume` where Agent HUD took the thread over, else the usual way.
    pub(in crate::delivery) fn send_to_codex(
        &self,
        target: &SessionTarget,
        request: &SendRequest,
    ) -> Result<Receipt> {
        let data = &self.paths.codex_data;
        if self.taken_over(Provider::Codex, &request.session_id) {
            return self.codex.deliver_own(data, target, request, self.timeout);
        }
        self.codex.deliver(data, target, request, self.timeout)
    }
}
