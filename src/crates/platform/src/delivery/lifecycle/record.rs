//! Restore the in-memory watch from the same two records that guard retries.
use super::*;
use agent_hud_agents::brand::Means;

#[derive(Deserialize)]
struct Start {
    trace: Trace,
    receipt: StartReceipt,
}

impl Watch {
    pub(super) fn read(path: &Path, fresh: bool) -> Option<Self> {
        if path.file_name()?.to_str()?.starts_with("start-") {
            let Start {
                mut trace,
                receipt: r,
            } = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
            if trace.outcome.is_some() || !matches!(r.state.as_str(), "started" | "uncertain") {
                return None;
            }
            if let Some(turn) = r.turn_id {
                trace.turn = Some(turn);
            }
            return Some(Self {
                provider: r.provider,
                session: r.session_id?,
                thread: r.thread_id,
                request: r.request_id,
                start: true,
                acp_since: (fresh && r.channel == Some(Means::Acp) && r.state == "started")
                    .then_some(trace.submitted),
                held: r.provider == Provider::Codex
                    && r.channel == Some(Means::Queue)
                    && r.reason.as_deref().and_then(undelivered::held_by).is_some(),
                trace,
            });
        }
        let attempt = journal::read_attempt(path).ok()??;
        let mut trace = attempt.trace?;
        let r = attempt.receipt;
        if trace.outcome.is_some()
            || r.state == DeliveryState::Interrupted
            || undelivered::code(&r).is_some_and(|code| {
                !matches!(code, undelivered::TIMED_OUT | undelivered::MAY_HAVE_RUN)
            })
        {
            return None;
        }
        let started = matches!(r.state, DeliveryState::Started | DeliveryState::Steered);
        let held = r.provider == Provider::Codex && undelivered::waiting_code(&r).is_some();
        if started {
            trace.turn = r.turn_id;
        }
        Some(Self {
            provider: r.provider,
            session: r.session_id,
            thread: r.thread_id,
            request: r.request_id,
            start: false,
            held,
            trace,
            acp_since: (fresh && started && r.channel == Some(Means::Acp)).then_some(r.at_ms),
        })
    }
}

impl Watch {
    pub(super) fn save(&self, clients: &LocalClients, path: &Path) -> Result<()> {
        if self.start {
            let _guard = start_guard();
            let mut value: Value = serde_json::from_slice(&fs::read(path)?)
                .map_err(|e| Failure::Protocol(e.to_string()))?;
            let mut trace = self.trace.clone();
            if value["receipt"]["turnId"].is_string() {
                trace.turn = None;
            }
            value["trace"] = serde_json::json!(trace);
            atomic_json(path, &value)?;
            changed(path, self.provider, &self.session);
            if let (Some(turn), Ok(receipt)) = (
                &self.trace.turn,
                serde_json::from_value::<StartReceipt>(value["receipt"].clone()),
            ) {
                events::start_confirmed(path, &receipt, turn);
            }
        } else {
            let gate = clients.gate(self.provider, &self.session);
            let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(mut attempt) = journal::read_attempt(path)? {
                let r = &mut attempt.receipt;
                if self.trace.wake_requested
                    && self.trace.turn.is_none()
                    && undelivered::waiting_code(r).is_none()
                {
                    return Err(Failure::AcceptanceUncertain);
                }
                if self.trace.wake_requested && self.trace.turn.is_none() {
                    r.reason = None;
                }
                if self.trace.turn.is_some() {
                    if r.turn_id.is_some() && r.turn_id != self.trace.turn {
                        return Ok(());
                    }
                    if matches!(
                        r.state,
                        DeliveryState::Queued
                            | DeliveryState::Uncertain
                            | DeliveryState::Waiting
                            | DeliveryState::Taken
                    ) || matches!(
                        undelivered::code(r),
                        Some(undelivered::TIMED_OUT | undelivered::MAY_HAVE_RUN)
                    ) {
                        r.state = DeliveryState::Started;
                        r.reason = None;
                    }
                    if r.turn_id.is_none() {
                        r.turn_id = self.trace.turn.clone();
                    }
                }
                let mut trace = self.trace.clone();
                trace.turn = None; // The send receipt already owns the turn id.
                attempt.trace = Some(trace);
                journal::write_attempt(path, &attempt, false)?;
            }
        }
        Ok(())
    }
}
