//! Restore the in-memory watch from the same two records that guard retries.
use super::*;
use agent_hud_agents::brand::Means;

#[derive(Deserialize)]
struct Start {
    trace: Trace,
    receipt: StartReceipt,
}

pub(super) enum Saved {
    Changed,
    Unchanged,
    Consumed,
}

fn consumed(attempt: &journal::Attempt) -> bool {
    attempt.trace.as_ref().is_some_and(Trace::is_consumed)
        || (attempt.settled
            && attempt.receipt.provider == Provider::Codex
            && attempt.receipt.state == DeliveryState::Taken)
}

impl Watch {
    pub(super) fn read(path: &Path, fresh: bool) -> Option<Self> {
        if path.file_name()?.to_str()?.starts_with("start-") {
            let Start { trace, receipt: r } = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
            if trace.outcome.is_some() || !matches!(r.state.as_str(), "started" | "uncertain") {
                return None;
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
        if consumed(&attempt) {
            return None;
        }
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
    pub(super) fn save(&self, clients: &LocalClients, path: &Path) -> Result<Saved> {
        if self.start {
            let _guard = start_guard();
            let mut value: Value = serde_json::from_slice(&fs::read(path)?)
                .map_err(|e| Failure::Protocol(e.to_string()))?;
            value["trace"] = serde_json::json!(self.trace);
            atomic_json(path, &value)?;
            changed(path, self.provider, &self.session);
            if let (Some(turn), Ok(receipt)) = (
                &self.trace.turn,
                serde_json::from_value::<StartReceipt>(value["receipt"].clone()),
            ) {
                events::start_confirmed(path, &receipt, turn);
            }
            Ok(Saved::Changed)
        } else {
            let gate = clients.gate(self.provider, &self.session);
            let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(mut attempt) = journal::read_attempt(path)? {
                if consumed(&attempt) {
                    return Ok(Saved::Consumed);
                }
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
                        return Ok(Saved::Unchanged);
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
                return Ok(Saved::Changed);
            }
            Ok(Saved::Unchanged)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attempt(trace: Option<Trace>, settled: bool, state: DeliveryState) -> journal::Attempt {
        journal::Attempt {
            trace,
            fingerprint: String::new(),
            receipt: Receipt {
                channel: Some(Means::Queue),
                provider: Provider::Codex,
                session_id: "session".into(),
                thread_id: None,
                request_id: "m-1".into(),
                client_request_id: "agent-hud:m-1".into(),
                turn_id: None,
                owner_client_id: None,
                state,
                at_ms: 0,
                reason: None,
            },
            settled,
        }
    }

    #[test]
    fn consumed_codex_replies_are_not_watched_again() {
        let mut trace = Trace::new("reply", Some("m-1"), 0);
        assert!(!consumed(&attempt(
            Some(trace.clone()),
            false,
            DeliveryState::Queued
        )));
        trace.taken_without_turn();
        assert!(consumed(&attempt(
            Some(trace),
            false,
            DeliveryState::Queued
        )));
        assert!(consumed(&attempt(None, true, DeliveryState::Taken)));
        assert!(!consumed(&attempt(None, true, DeliveryState::Started)));
        assert!(!consumed(&attempt(None, false, DeliveryState::Taken)));
    }

    #[test]
    fn a_stale_watch_cannot_overwrite_a_consumed_codex_reply() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("data");
        let paths = LocalClientPaths {
            claude_channel: root.join("claude"),
            codex_data: root.join("codex"),
            receipts: root.join("receipts"),
        };
        let clients = LocalClients::new(paths, Vec::new()).unwrap();
        let path = clients.attempt_path(Provider::Codex, "session", "m-1");
        let mut trace = Trace::new("reply", Some("m-1"), 0);
        trace.taken_without_turn();
        journal::write_attempt(
            &path,
            &attempt(Some(trace), true, DeliveryState::Taken),
            true,
        )
        .unwrap();
        let stale = Watch {
            acp_since: None,
            provider: Provider::Codex,
            session: "session".into(),
            trace: Trace::new("reply", Some("m-1"), 0),
            thread: None,
            request: "m-1".into(),
            start: false,
            held: false,
        };
        assert!(matches!(stale.save(&clients, &path), Ok(Saved::Consumed)));
        let kept = journal::read_attempt(&path).unwrap().unwrap();
        assert!(kept.trace.as_ref().is_some_and(Trace::is_consumed));
        assert_eq!(kept.receipt.state, DeliveryState::Taken);
    }
}
