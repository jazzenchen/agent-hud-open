//! Sending one message: checked, journaled before any client is asked, and
//! read back or withdrawn by its request identity.
use super::journal::{digest, read_attempt, write_attempt, Attempt};
use super::way::way_of;
use super::*;
use agent_hud_agents::brand::Means;
use std::{fs, sync::PoisonError};

impl LocalClients {
    pub fn send(&self, request: SendRequest) -> Result<Receipt> {
        self.send_at(request, SystemTime::now())
    }
    pub fn send_at(&self, request: SendRequest, now: SystemTime) -> Result<Receipt> {
        self.send_as(request, Asked::default(), now)
    }
    /// Sends for `asked`, which is no part of the request: the same request
    /// is one attempt whoever asks. `send` and `send_at` say nothing of it.
    pub fn send_as(
        &self,
        request: SendRequest,
        asked: Asked<'_>,
        now: SystemTime,
    ) -> Result<Receipt> {
        self.send_with(request, asked, now, true)
    }
    /// `send_as`, but a steer is never left for a Codex turn's hooks: for one
    /// the caller queues itself should no turn take it, such as a reply
    /// steered into the turn that waits for it.
    pub fn send_past_hooks(&self, request: SendRequest, asked: Asked<'_>) -> Result<Receipt> {
        self.send_with(request, asked, SystemTime::now(), false)
    }
    fn send_with(
        &self,
        request: SendRequest,
        asked: Asked<'_>,
        now: SystemTime,
        hooks: bool,
    ) -> Result<Receipt> {
        validate(&request)?;
        let gate = self.gate(request.provider, &request.session_id);
        let _guard = gate
            .lock()
            .map_err(|_| Failure::Unavailable("session gate".into()))?;
        let fingerprint =
            digest(&serde_json::to_vec(&request).map_err(|e| Failure::Protocol(e.to_string()))?);
        let file = self.attempt_path(request.provider, &request.session_id, &request.request_id);
        if let Some(attempt) = read_attempt(&file)? {
            if attempt.fingerprint != fingerprint {
                return Err(Failure::IdentityConflict);
            }
            // An entry that failed only this availability check, before any
            // queue write, is a proven non-send: only that one may be retried
            // under its original identity.
            if attempt.receipt.provider == Provider::Claude
                && attempt.receipt.state == DeliveryState::Failed
                && attempt.receipt.reason
                    == Some(Failure::Unavailable(claude::UNAVAILABLE_REASON.into()).to_string())
            {
                fs::remove_file(&file)?;
            } else {
                return self.refresh_receipt(attempt, &file, now);
            }
        }
        // After the lookup: an attempt made before the use was closed still
        // reads as it went.
        let asked = Asked {
            agent: asked
                .agent
                .or_else(|| asked::session_agent(request.provider, &request.session_id)),
            ..asked
        };
        check_open(self.access, request.provider, Use::Messages, asked)?;
        // A thinking or permission level goes only where its route applies
        // one: Codex's, which says itself when it cannot; and a permission
        // mode alone into a session reached through its client's ACP server,
        // which the next words set first (`acp::AcpDriver::want_mode`).
        let acp_mode = request.reasoning_effort.is_none()
            && request.permission.is_some()
            && self.to_server(request.provider, &request.session_id);
        if request.sets_session() && request.provider != Provider::Codex && !acp_mode {
            return Err(Failure::Unsupported(format!(
                "A message to {} cannot set a thinking or permission level",
                request.provider.as_str()
            )));
        }
        let target = self
            .targets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|target| {
                target.provider == request.provider
                    && (target.session_id == request.session_id
                        || (request.provider == Provider::Antigravity
                            && antigravity_cascade_id(&target.session_id)
                                == antigravity_cascade_id(&request.session_id))
                        || (request.provider == Provider::DeepSeek
                            && deepseek::bare(&target.session_id)
                                == deepseek::bare(&request.session_id))
                        || (request.provider.uses_hook_channel()
                            && hook_session_key(request.provider, &target.session_id)
                                == hook_session_key(request.provider, &request.session_id)))
                    && target.parent_id.is_none()
            })
            .cloned()
            .ok_or_else(|| Failure::Unavailable("Unknown or child session target".into()))?;
        if request.provider == Provider::Claude {
            ClaudeChannel::new(self.paths.claude_channel.clone()).check_request(&request, now)?;
        }
        if request.provider == Provider::DeepSeek {
            self.deepseek()?.check_request(&request, now)?;
        }
        if request.provider.uses_hook_channel() {
            self.hook_channel().check_hook_request(&request)?;
        }
        let mut receipt = Receipt {
            provider: request.provider,
            session_id: request.session_id.clone(),
            thread_id: target.thread_id.clone(),
            request_id: request.request_id.clone(),
            client_request_id: format!("agent-hud:{}", request.request_id),
            turn_id: None,
            owner_client_id: None,
            state: DeliveryState::Uncertain,
            at_ms: millis(now),
            reason: Some("Submission attempt recorded; no acceptance confirmed".into()),
        };
        // Persist before any mutation. A crash can leave an uncertain attempt, never a
        // fresh send with the same identity. The journal intentionally stores no text.
        let mut attempt = Attempt {
            fingerprint,
            receipt: receipt.clone(),
            settled: false,
        };
        write_attempt(&file, &attempt, true)?;
        // An agent with a brand goes the way its brand says, by what the
        // message asks for; the others by their own arm below.
        // A session Agent HUD started with the client's own server is
        // that server's; a way behind a switch is on as the rules in use
        // say (the saved switches, outside tests).
        let ours = self.to_server(request.provider, &request.session_id);
        let service_on =
            closed_entirely(self.access, Provider::Antigravity, Use::LocalService).is_none();
        let on = |switch: &agent_hud_agents::brand::Switch| {
            if switch.id == agent_hud_agents::antigravity::brand::LANGUAGE_SERVER.id {
                service_on
            } else {
                crate::brand::switched_on(switch)
            }
        };
        let way = way_of(&request, ours, &on);
        let sent = match request.provider {
            Provider::Claude => match way {
                Some(Ok(Means::Plugin)) => ClaudeChannel::new(self.paths.claude_channel.clone())
                    .leave(&request, now)
                    .map(|state| {
                        receipt.state = state;
                        receipt.reason = None;
                        receipt.clone()
                    }),
                Some(Err(why)) => Err(Failure::Unsupported(why)),
                _ => Err(Failure::Unsupported("Claude has no such way".into())),
            },
            // Codex's own transport proves which of the brand's ways has
            // the thread; it is asked only where the brand has a way.
            Provider::Codex => match way {
                Some(Err(why)) => Err(Failure::Unsupported(why)),
                _ => self
                    .codex
                    .deliver(&self.paths.codex_data, &target, &request, self.timeout)
                    .or_else(|error| match hooks {
                        true => self.leave_steer(&target, &request, error, now),
                        false => Err(error),
                    }),
            },
            // Its ACP server for the sessions Agent HUD started with it;
            // its language server, while that switch is on, for the rest.
            Provider::Antigravity => match way {
                Some(Ok(Means::Acp)) => self.send_to_started(&request, &receipt),
                Some(Ok(Means::LanguageServer)) => {
                    self.antigravity.deliver(&target, &request, self.timeout)
                }
                Some(Err(why)) => Err(Failure::Unsupported(why)),
                _ => Err(Failure::Unsupported("Antigravity has no such way".into())),
            },
            Provider::DeepSeek => match way {
                Some(Err(why)) => Err(Failure::Unsupported(why)),
                _ => self.deepseek(),
            }
            .and_then(|channel| channel.leave(&request, now))
            .map(|(state, turn)| {
                receipt.state = state;
                receipt.turn_id = turn;
                receipt.reason = None;
                receipt.clone()
            }),
            Provider::Cursor
            | Provider::Trae
            | Provider::WorkBuddy
            | Provider::ZCode
            | Provider::Qoder
            | Provider::Kimi
            | Provider::Pi
            | Provider::OpenCode => {
                // Only the session's own completion hook takes it, when a turn
                // ends; nothing here reaches into the client.
                hook_session_key(request.provider, &request.session_id)
                    .ok_or_else(|| Failure::InvalidInput("identity".into()))
                    .and_then(|key| {
                        self.hook_channel()
                            .leave_asked(&key, &request, asked.by, now)
                    })
                    .map(|state| {
                        receipt.state = state;
                        receipt.reason = None;
                        receipt.clone()
                    })
            }
        };
        match sent {
            Ok(value) => {
                // The level the message set, where it went (Codex's turn; an
                // ACP session's driver keeps its own).
                if let Some(level) = &request.permission {
                    if request.provider == Provider::Codex {
                        self.note_mode(request.provider, &request.session_id, level);
                    }
                }
                receipt = value
            }
            Err(error) => {
                receipt.state = if error == Failure::AcceptanceUncertain {
                    DeliveryState::Uncertain
                } else {
                    DeliveryState::Failed
                };
                receipt.reason = Some(error.to_string());
            }
        }
        attempt.receipt = receipt.clone();
        // The transport has already been called. If recording its result fails,
        // we cannot safely report a refusal: a recipient may have taken it.
        // The initial journal entry was written as uncertain before the call.
        if write_attempt(&file, &attempt, false).is_err() {
            receipt.state = DeliveryState::Uncertain;
            receipt.reason =
                Some("Submission outcome could not be saved; do not retry automatically".into());
        }
        Ok(receipt)
    }
    pub fn receipt(
        &self,
        provider: Provider,
        session_id: &str,
        request_id: &str,
    ) -> Result<Option<Receipt>> {
        if !(valid_name(session_id) || valid_session_id(provider, session_id))
            || !valid_name(request_id)
        {
            return Err(Failure::InvalidInput("identity".into()));
        }
        let gate = self.gate(provider, session_id);
        let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
        let file = self.attempt_path(provider, session_id, request_id);
        read_attempt(&file)?
            .map(|attempt| self.refresh_receipt(attempt, &file, SystemTime::now()))
            .transpose()
    }
    pub fn cancel(
        &self,
        provider: Provider,
        session_id: &str,
        request_id: &str,
    ) -> Result<Receipt> {
        if !(valid_name(session_id) || valid_session_id(provider, session_id))
            || !valid_name(request_id)
        {
            return Err(Failure::InvalidInput("identity".into()));
        }
        let gate = self.gate(provider, session_id);
        let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
        let file = self.attempt_path(provider, session_id, request_id);
        let mut attempt =
            read_attempt(&file)?.ok_or_else(|| Failure::Unavailable("Unknown request".into()))?;
        if let Some(state) = self.cancel_hook_steer(&attempt.receipt) {
            attempt.receipt.state = state?;
            write_attempt(&file, &attempt, false)?;
            return Ok(attempt.receipt);
        }
        attempt.receipt.state = match provider {
            Provider::Claude => ClaudeChannel::new(self.paths.claude_channel.clone())
                .cancel(session_id, request_id)?,
            Provider::DeepSeek => self.deepseek()?.cancel(session_id, request_id)?,
            Provider::Cursor
            | Provider::Trae
            | Provider::WorkBuddy
            | Provider::ZCode
            | Provider::Qoder
            | Provider::Kimi
            | Provider::Pi
            | Provider::OpenCode => {
                let key = hook_session_key(provider, session_id)
                    .ok_or_else(|| Failure::InvalidInput("identity".into()))?;
                self.hook_channel().cancel(&key, request_id)?
            }
            Provider::Codex | Provider::Antigravity => {
                return Err(Failure::Unsupported("Accepted Codex input cannot be withdrawn; interrupt its exact current turn with a new request identity".into()));
            }
        };
        write_attempt(&file, &attempt, false)?;
        Ok(attempt.receipt)
    }
    /// The session's gate: sends, reads and withdrawals of one session go
    /// one at a time, in order.
    pub(super) fn gate(&self, provider: Provider, session: &str) -> Arc<Mutex<()>> {
        self.gates
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(format!("{provider:?}:{session}"))
            .or_default()
            .clone()
    }
    pub(super) fn deepseek(&self) -> Result<&DeepSeekChannel> {
        self.deepseek
            .as_ref()
            .ok_or_else(|| Failure::Unavailable(deepseek::UNAVAILABLE_REASON.into()))
    }
}

fn validate(request: &SendRequest) -> Result<()> {
    if !valid_session_id(request.provider, &request.session_id)
        || !valid_name(&request.request_id)
        || (request.operation != Operation::Interrupt && request.text.trim().is_empty())
        || request.text.len() > 1024 * 1024
    {
        return Err(Failure::InvalidInput("session/request/text".into()));
    }
    // A steer names the turn it expects, or none: then it goes into the turn
    // in progress when the client is asked, and is refused when there is none.
    // Only a client that finds that turn itself takes one naming none.
    if request.operation == Operation::Steer {
        match request.expected_turn_id.as_deref() {
            Some(id) if id.trim().is_empty() => {
                return Err(Failure::InvalidInput("expectedTurnId".into()))
            }
            None if !request.provider.takes_steer() => {
                return Err(Failure::Unsupported(format!(
                    "{} sessions take no message into a turn in progress",
                    request.provider.as_str()
                )))
            }
            _ => {}
        }
    }
    Ok(())
}
