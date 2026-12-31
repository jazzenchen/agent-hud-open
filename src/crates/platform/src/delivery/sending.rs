//! Sending one message: checked, journaled before any client is asked, and
//! read back or withdrawn by its request identity.
use super::driver::Seize;
use super::journal::{digest, read_attempt, write_attempt, Attempt};
use super::way::way_of;
use super::*;
use agent_hud_agents::brand::Means;
use std::{fs, path::Path, sync::PoisonError};

mod minimax;
mod receipts;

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
        self.send_linked(request, asked, now, None)
    }

    /// Carry an existing message id to subscribers without changing request identity.
    pub fn send_linked(
        &self,
        request: SendRequest,
        asked: Asked<'_>,
        now: SystemTime,
        message_id: Option<&str>,
    ) -> Result<Receipt> {
        self.send_checked(request, asked, now, message_id, false)
    }

    /// Send only to an existing Agent HUD writer. Never take over a session,
    /// queue a takeover or fall back to an external client.
    pub fn send_managed(
        &self,
        request: SendRequest,
        asked: Asked<'_>,
        now: SystemTime,
    ) -> Result<Receipt> {
        self.send_checked(request, asked, now, None, true)
    }

    fn send_checked(
        &self,
        request: SendRequest,
        asked: Asked<'_>,
        now: SystemTime,
        message_id: Option<&str>,
        managed: bool,
    ) -> Result<Receipt> {
        if let Some(refused) = self.codex_turn_refused(&request) {
            return Err(refused);
        }
        let taken = request.provider == Provider::Codex
            && self.taken_over(Provider::Codex, &request.session_id);
        validate(&request, taken)?;
        let gate = self.gate(request.provider, &request.session_id);
        let _guard = gate
            .lock()
            .map_err(|_| Failure::Unavailable("session gate".into()))?;
        // An ordinary send might have gone to another client. Its receipt
        // must not stand in for a managed one, even with identical words.
        let identity = if managed {
            serde_json::to_vec(&("managed", &request))
        } else {
            serde_json::to_vec(&request)
        };
        let fingerprint = digest(&identity.map_err(|e| Failure::Protocol(e.to_string()))?);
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
        // one (Codex, which takes none, said so in `validate`): a permission
        // mode alone into a session reached through its client's ACP server,
        // which the next words set first (`acp::AcpDriver::want_mode`).
        let acp_mode = request.reasoning_effort.is_none()
            && request.permission.is_some()
            && self.to_server(request.provider, &request.session_id);
        if request.sets_session()
            && !acp_mode
            && !taken
            && !self.claude_sets_effort(&request, asked.by)
        {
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
        let receipt = Receipt {
            provider: request.provider,
            session_id: request.session_id.clone(),
            thread_id: target.thread_id.clone(),
            request_id: request.request_id.clone(),
            client_request_id: format!("agent-hud:{}", request.request_id),
            turn_id: None,
            channel: None,
            owner_client_id: None,
            state: DeliveryState::Uncertain,
            at_ms: millis(now),
            reason: Some("Submission attempt recorded; no acceptance confirmed".into()),
        };
        // Persist before any mutation. A crash can leave an uncertain attempt, never a
        // fresh send with the same identity. The journal intentionally stores no text.
        let attempt = Attempt {
            trace: (request.operation != Operation::Interrupt)
                .then(|| lifecycle::Trace::new(&request.text, message_id, receipt.at_ms)),
            fingerprint,
            receipt,
            settled: false,
        };
        let required = managed.then(|| self.managed_way(&request)).transpose()?;
        let seized = match self.seizes(&request, &target, asked.by) {
            Seize::AfterTurn | Seize::Now if managed => {
                return Err(Failure::Unavailable(undelivered::MANAGED_BUSY.into()))
            }
            Seize::AfterTurn => {
                return self.keep(&request, &target, asked, (&file, attempt), message_id)
            }
            Seize::Now => self.seize(&request),
            Seize::No => Ok(()),
        };
        // A session that could not be taken over and that no program takes
        // the message in fails with why it was not taken over.
        self.check_ready(&request, asked, now)
            .map_err(|not| seized.err().unwrap_or(not))?;
        write_attempt(&file, &attempt, true)?;
        events::submitted(&file, &request, asked, message_id);
        self.hand(&request, &target, asked, (&file, attempt), now, required)
    }

    fn managed_way(&self, request: &SendRequest) -> Result<Means> {
        let session = &request.session_id;
        match request.provider {
            Provider::Claude if self.claude_sessions.owns(session) => Ok(Means::Run),
            Provider::Codex if self.taken_over(Provider::Codex, session) => Ok(Means::Run),
            Provider::Antigravity if self.managed_antigravity_ready(session) == Some(true) => {
                Ok(Means::Acp)
            }
            _ => Err(Failure::Unavailable(
                "Agent HUD does not manage this session".into(),
            )),
        }
    }
    /// Whether the client can be handed `request` now.
    pub(super) fn check_ready(
        &self,
        request: &SendRequest,
        asked: Asked<'_>,
        now: SystemTime,
    ) -> Result<()> {
        if request.provider == Provider::Claude {
            if self.claude_sessions.owns(&request.session_id) {
                return claude::managed::check(request);
            }
            self.check_slash(request, asked.by)?;
            ClaudeChannel::new(self.paths.claude_channel.clone()).check_request(request, now)?;
        }
        if request.provider == Provider::DeepSeek {
            self.deepseek()?.check_request(request, now)?;
        }
        if request.provider.uses_hook_channel() {
            self.hook_channel().check_hook_request(request)?;
        }
        Ok(())
    }
    /// Hands `request` over, its attempt recorded in `file`, and records what
    /// came of it.
    pub(super) fn hand(
        &self,
        request: &SendRequest,
        target: &SessionTarget,
        asked: Asked<'_>,
        (file, mut attempt): (&Path, Attempt),
        now: SystemTime,
        required: Option<Means>,
    ) -> Result<Receipt> {
        let mut receipt = attempt.receipt.clone();
        // An agent with a brand goes the way its brand says, by what the
        // message asks for; the others by their own arm below.
        // A session Agent HUD started with the client's own server is
        // that server's; a way behind a switch is on as the rules in use
        // say (the saved switches, outside tests).
        let codex_turn = if request.provider == Provider::Codex
            && matches!(request.operation, Operation::Steer | Operation::Interrupt)
        {
            self.codex_turn(&request.session_id)
        } else {
            None
        };
        let ours = if let Some(route) = required {
            // Ownership can have changed since the attempt was recorded.
            self.managed_way(request) == Ok(route)
        } else {
            codex_turn.is_some()
                || (request.provider == Provider::Codex
                    && self.taken_over(Provider::Codex, &request.session_id))
                || (request.provider == Provider::Claude
                    && self.claude_sessions.owns(&request.session_id))
                || self.to_server(request.provider, &request.session_id)
        };
        let service_on =
            closed_entirely(self.access, Provider::Antigravity, Use::LocalService).is_none();
        let on = |switch: &agent_hud_agents::brand::Switch| {
            if switch.id == agent_hud_agents::antigravity::brand::LANGUAGE_SERVER.id {
                service_on
            } else {
                crate::brand::switched_on(switch)
            }
        };
        let way = way_of(request, ours, asked.by, codex_turn.as_deref(), &on);
        let sent = match request.provider {
            _ if required.is_some_and(|route| !ours || way != Some(Ok(route))) => {
                Err(Failure::Unavailable("Managed route is unavailable".into()))
            }
            Provider::Gemini => match way {
                Some(Ok(Means::Accessibility))
                    if request.model.is_none()
                        && request.images.is_empty()
                        && matches!(
                            request.operation,
                            Operation::Automatic | Operation::Enqueue
                        ) =>
                {
                    gemini::submit(
                        Some(&request.session_id),
                        &request.text,
                        request.expected_turn_id.as_deref(),
                    )
                    .map(|(_, turn)| {
                        receipt.channel = Some(Means::Accessibility);
                        receipt.state = DeliveryState::Started;
                        receipt.turn_id = Some(turn);
                        receipt.reason = None;
                        receipt.clone()
                    })
                }
                _ => Err(Failure::Unsupported(
                    "Gemini Desktop supports ordinary text only".into(),
                )),
            },
            Provider::Claude => match way {
                Some(Ok(Means::Run)) => self
                    .claude_sessions
                    .send_in(request, Some(&self.manager_folders))
                    .map(|(state, turn)| {
                        receipt.state = state;
                        receipt.turn_id = turn;
                        receipt.channel = Some(Means::Run);
                        receipt.reason = None;
                        receipt.clone()
                    }),
                Some(Ok(Means::Plugin)) => ClaudeChannel::new(self.paths.claude_channel.clone())
                    .leave(request, now)
                    .map(|(state, turn)| {
                        receipt.state = state;
                        receipt.channel = Some(Means::Plugin);
                        receipt.turn_id = turn;
                        receipt.reason = None;
                        receipt.clone()
                    }),
                Some(Err(why)) => Err(Failure::Unsupported(why)),
                _ => Err(Failure::Unsupported("Claude has no such way".into())),
            },
            // Codex's transport is asked only where the brand has a way.
            Provider::Codex => match way {
                Some(Err(why)) => Err(Failure::Unsupported(why)),
                Some(Ok(Means::Run))
                    if matches!(request.operation, Operation::Steer | Operation::Interrupt) =>
                {
                    codex::managed::control(&self.paths.codex_data, request).map(|turn| {
                        receipt.turn_id = Some(turn);
                        receipt.channel = Some(Means::Run);
                        receipt.reason = None;
                        receipt.state = if request.operation == Operation::Interrupt {
                            DeliveryState::Interrupted
                        } else {
                            DeliveryState::Steered
                        };
                        receipt.clone()
                    })
                }
                // Do not let a concurrent hand-back switch this send to the desktop queue.
                _ if required.is_some() => self.send_to_owned_codex(target, request),
                _ => self.send_to_codex(target, request),
            },
            // Its ACP server for the sessions Agent HUD started with it;
            // its language server, while that switch is on, for the rest.
            Provider::Antigravity if self.gemini_antigravity(&request.session_id) => {
                if request.model.is_some()
                    || !request.images.is_empty()
                    || !matches!(request.operation, Operation::Automatic | Operation::Enqueue)
                {
                    Err(Failure::Unsupported(
                        "Gemini Antigravity supports ordinary text only".into(),
                    ))
                } else {
                    crate::os::gemini::embedded::send(&request.session_id, &request.text).map(
                        |()| {
                            receipt.channel = Some(Means::Accessibility);
                            receipt.state = DeliveryState::Started;
                            receipt.reason = None;
                            receipt.clone()
                        },
                    )
                }
            }
            Provider::Antigravity => match way {
                Some(Ok(Means::Acp)) => self.send_to_started(request, &receipt, asked),
                Some(Ok(Means::LanguageServer)) => {
                    self.antigravity.deliver(target, request, self.timeout)
                }
                Some(Err(why)) => Err(Failure::Unsupported(why)),
                _ => Err(Failure::Unsupported("Antigravity has no such way".into())),
            },
            Provider::MiniMaxCode => self.send_to_minimax(request, asked.by).map(|()| {
                receipt.state = DeliveryState::Started;
                receipt.channel = Some(Means::Acp);
                receipt.reason = None;
                receipt.clone()
            }),
            Provider::DeepSeek => match way {
                Some(Err(why)) => Err(Failure::Unsupported(why)),
                _ => self.deepseek(),
            }
            .and_then(|channel| channel.leave(request, now))
            .map(|(state, turn)| {
                receipt.state = state;
                receipt.channel = Some(Means::Plugin);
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
                            .leave_asked(&key, request, asked.by, now)
                    })
                    .map(|state| {
                        receipt.state = state;
                        receipt.reason = None;
                        receipt.clone()
                    })
            }
        };
        match sent {
            Ok(value) => receipt = value,
            Err(error) => {
                receipt.state = if error == Failure::AcceptanceUncertain {
                    DeliveryState::Uncertain
                } else {
                    DeliveryState::Failed
                };
                receipt.reason = Some(error.to_string());
            }
        }
        // Managed Claude owns the queue. Its accepted steer has no plugin
        // file and must not expire as a missing plugin acknowledgement.
        if receipt.provider == Provider::Claude && receipt.channel == Some(Means::Run) {
            attempt.settled = true;
        }
        attempt.receipt = receipt.clone();
        // The transport has already been called. If recording its result fails,
        // we cannot safely report a refusal: a recipient may have taken it.
        // The initial journal entry was written as uncertain before the call.
        if write_attempt(file, &attempt, false).is_err() {
            receipt.state = DeliveryState::Uncertain;
            receipt.reason =
                Some("Submission outcome could not be saved; do not retry automatically".into());
        }
        Ok(receipt)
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

/// `taken`: a Codex thread Agent HUD took over, which takes a model,
/// thinking level and permission level with each message.
fn validate(request: &SendRequest, taken: bool) -> Result<()> {
    if !valid_session_id(request.provider, &request.session_id)
        || !valid_name(&request.request_id)
        || (request.operation != Operation::Interrupt && request.text.trim().is_empty())
        || request.text.len() > 1024 * 1024
    {
        return Err(Failure::InvalidInput("session/request/text".into()));
    }
    // Codex says itself what it never takes, before anything is recorded.
    if let Some(why) = (request.provider == Provider::Codex
        && !taken
        && !matches!(request.operation, Operation::Steer | Operation::Interrupt))
    .then(|| codex::refusal(request))
    .flatten()
    {
        return Err(why);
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
