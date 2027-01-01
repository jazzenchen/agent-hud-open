//! A message into a session that sits idle. It waits in the hook
//! channel as for any hook client; Agent HUD claims it there first, so the
//! session's own stop hook can never hand it over a second time, then sends
//! it through the client's ACP server. One the server turned down goes back and
//! waits for the stop hook as before; one that may have gone in never does.
use super::{session_of, AcpDriver, IN_USE};
use crate::acp::AcpError;
use crate::delivery::journal::{read_attempt, write_attempt};
use crate::delivery::*;
use agent_hud_agents::acp::standing::{Event, Prompted};
use agent_hud_agents::brand::Means;
use std::{path::Path, sync::PoisonError};

impl LocalClients {
    /// The clients driven through their ACP servers, for sends here and for
    /// starts (`SessionStarts::with_acp`).
    /// The driver keeps the folders of the sessions it starts in Agent
    /// HUD's data folder, so set that (`recording_deliveries`) first.
    pub fn with_acp(mut self, acp: Option<AcpDriver>) -> Self {
        let kept = self.data().join("acp-sessions");
        self.acp = acp.map(|acp| {
            let _ = acp.manager_folders.set(self.manager_folders.clone());
            acp.keeping(kept)
        });
        self
    }

    pub fn acp(&self) -> Option<AcpDriver> {
        self.acp.clone()
    }

    /// The driver, for a client whose sessions Agent HUD opens over ACP.
    fn drives(&self, provider: Provider) -> Option<&AcpDriver> {
        self.acp.as_ref().filter(|_| provider.over_acp())
    }

    /// Whether Agent HUD opens `provider`'s idle sessions over ACP now: its
    /// command line and Agent HUD's ACP helper are there.
    pub fn wakes_over_acp(&self, provider: Provider) -> bool {
        self.drives(provider).is_some_and(|acp| acp.ready(provider))
    }

    /// Why `provider`, installed and driven over ACP, cannot be now, for the
    /// person: this copy of Agent HUD has no ACP helper, say.
    pub fn acp_off(&self, provider: Provider) -> Option<String> {
        self.drives(provider).and_then(|acp| acp.off(provider))
    }

    /// The client the session is proven to be, by its hooks and Agent HUD's
    /// own sends as they are on disk now, and by what its log says of its
    /// prompts (`agents::acp::standing`). One that is not known is never the
    /// command line.
    pub fn proven_client(&self, provider: Provider, session: &str, prompted: &Prompted) -> Client {
        let proven = provider.over_acp()
            && session_of(provider, session).is_some_and(|session| {
                let session = (provider.as_str(), session.as_str());
                crate::hooks::standing(self.data(), session).proven(prompted)
            });
        if proven {
            Client::Cli
        } else {
            Client::Other
        }
    }

    /// Whether Agent HUD has closed waking `provider`'s idle sessions to
    /// `by` (`Use::Wake`). What takes a message when a turn ends stays open.
    pub fn wake_closed(&self, provider: Provider, by: By) -> bool {
        let asked = Asked {
            by,
            agent: Some(provider.as_str()),
        };
        closed(self.access, provider, Use::Wake, asked).is_some()
    }

    /// Who asked for the message `request_id` to `session`, as its own file
    /// in the hook channel says; an agent, where it does not.
    pub fn asked_by(&self, provider: Provider, session: &str, request_id: &str) -> By {
        hook_session_key(provider, session)
            .map(|key| self.hook_channel().asked_by(&key, request_id))
            .unwrap_or_default()
    }

    /// Whether Agent HUD may open the idle `session` over ACP now for `by`,
    /// who asks: it is proven to be a client that has that way in, Agent HUD
    /// has not closed it to them, and it works here. Nothing else decides it:
    /// planning a wake and listing sessions ask this, and `wake`, the one way
    /// for a message to get there, asks it again right before it claims the
    /// message. A rule only closes: none proves anything of a session.
    /// Over KAP (`LocalClients::with_kap`) any session of the client will
    /// do: its server says itself when another process holds one.
    pub fn may_wake(&self, provider: Provider, session: &str, prompted: &Prompted, by: By) -> bool {
        if let Some(kap) = self.kap_drives(provider) {
            return !self.wake_closed(provider, by) && kap.ready();
        }
        let client = self.proven_client(provider, session, prompted);
        provider.abilities_of(client).idle == Idle::Acp
            && !self.wake_closed(provider, by)
            && self.wakes_over_acp(provider)
    }

    /// Notes what Agent HUD itself did in `session` over ACP.
    pub(in crate::delivery) fn note_acp(&self, provider: Provider, session: &str, event: Event) {
        if let Some(session) = session_of(provider, session).filter(|_| provider.over_acp()) {
            let session = (provider.as_str(), session.as_str());
            let _ = crate::hooks::note_turn(self.data(), session, event, crate::hooks::now_ms());
        }
    }

    /// How things stand with `provider`'s ACP server: whether it can be
    /// driven now, why not (Agent HUD's helper, or the client's own
    /// server), and what the server said of itself. None for a client Agent
    /// HUD drives through no ACP server here.
    pub fn acp_status(&self, provider: Provider) -> Option<super::AcpStatus> {
        self.acp.as_ref().and_then(|acp| acp.status(provider))
    }

    /// Whether a turn Agent HUD sent over ACP still runs in `session`.
    pub fn acp_running(&self, provider: Provider, session: &str) -> bool {
        self.drives(provider)
            .is_some_and(|acp| acp.running(provider, session))
    }

    /// Hands the waiting message `request_id` to the idle `session` through
    /// its client's ACP server, opening it in `folder`: started once the
    /// server took it; waiting again, with the reason, when it turned it
    /// down; uncertain when nobody can tell, and then it is never sent
    /// again. It is left as it is, with no reason, where it may not go this
    /// way (`may_wake`): Agent HUD has closed that to whoever asked for it,
    /// as its own file says, or the person has gone on in another client
    /// since it was planned. `prompted` is what the session's log said then.
    /// The send can take a minute, so the session's gate is let go for it:
    /// the claim alone keeps the message from anyone else, and reads and
    /// withdrawals of the session's messages go on meanwhile.
    pub fn wake(
        &self,
        provider: Provider,
        session: &str,
        request_id: &str,
        folder: &Path,
        prompted: &Prompted,
    ) -> Result<Receipt> {
        if let Some(kap) = self.kap_drives(provider).cloned() {
            // No folder: Kimi's server opens the session where it is kept.
            let send = |text: &str| {
                let sent = kap.send(session, request_id, text);
                sent.map(|_| ()).map_err(crate::delivery::kap::as_acp)
            };
            return self.hand_over(provider, (session, request_id), prompted, Means::Kap, send);
        }
        let acp = self
            .drives(provider)
            .ok_or_else(|| Failure::Unsupported("No ACP server drives this client".into()))?
            .clone();
        let send = |text: &str| acp.send(provider, session, folder, text);
        self.hand_over(provider, (session, request_id), prompted, Means::Acp, send)
    }

    /// Claims the waiting message `request_id`, sends it with `send`, and
    /// says what became of it. ACP notes the turn as Agent HUD's own
    /// over ACP (`Event::Sent`), which only ACP's proof of a session reads.
    fn hand_over(
        &self,
        provider: Provider,
        (session, request_id): (&str, &str),
        prompted: &Prompted,
        transport: Means,
        send: impl FnOnce(&str) -> std::result::Result<(), AcpError>,
    ) -> Result<Receipt> {
        let key = hook_session_key(provider, session)
            .ok_or_else(|| Failure::InvalidInput("identity".into()))?;
        let gate = self.gate(provider, session);
        let file = self.attempt_path(provider, session, request_id);
        let channel = self.hook_channel();
        let (mut attempt, text) = {
            let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
            let attempt = read_attempt(&file)?
                .ok_or_else(|| Failure::Unavailable("Unknown request".into()))?;
            let now = SystemTime::now();
            // Who asked for the very message claimed below. A wake that claims
            // the next one waiting instead must read who asked for that one.
            let by = self.asked_by(provider, session, request_id);
            let claimed = match self.may_wake(provider, session, prompted, by) {
                true => channel.claim(&key, request_id, now)?,
                false => None,
            };
            match claimed {
                Some(text) => (attempt, text),
                // It may not go this way now, its hook took it meanwhile,
                // or it was withdrawn or expired.
                None => return self.refresh_receipt(attempt, &file, now),
            }
        };
        // It is claimed, and nothing has gone to the agent: this is the last
        // place where refusing can still put it back, as `back` does below.
        let sent = send(&text);
        let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
        let back = |reason: String| match channel.put_back(&key, request_id) {
            Ok(()) => (DeliveryState::Waiting, Some(reason)),
            // The agent did not take it, and now its stop hook cannot.
            Err(error) => (DeliveryState::Failed, Some(format!("{reason}; {error}"))),
        };
        let (state, reason) = match sent {
            Ok(()) => {
                // Only the file's own note of it: the receipt says it too.
                let _ = channel.started(&key, request_id, SystemTime::now());
                attempt.receipt.channel = Some(transport);
                if transport == Means::Acp {
                    self.note_acp(provider, session, Event::Sent);
                }
                (DeliveryState::Started, None)
            }
            Err(AcpError::Uncertain(_)) => {
                attempt.receipt.channel = Some(transport);
                attempt.settled = true;
                let reason = Failure::AcceptanceUncertain.to_string();
                (DeliveryState::Uncertain, Some(reason))
            }
            Err(AcpError::InUse(_)) => back(IN_USE.into()),
            Err(
                AcpError::Unsupported(words)
                | AcpError::Failed(words)
                | AcpError::Old(words)
                | AcpError::SignedOut(words),
            ) => back(words),
        };
        attempt.receipt.state = state;
        attempt.receipt.reason = reason;
        // What became of it is known even when it cannot be saved, and the
        // claim still keeps it from being sent again.
        let _ = write_attempt(&file, &attempt, false);
        Ok(attempt.receipt)
    }

    /// Whether a message to `provider` goes to its ACP server alone, into a
    /// session Agent HUD started with it: for a client whose other sessions
    /// are reached through its own local service (Antigravity), while that
    /// is closed. The service is then never asked, whether or not the
    /// server can be driven.
    pub fn to_started_alone(&self, provider: Provider) -> bool {
        provider == Provider::Grok
            || (!provider.over_acp()
                && closed_entirely(self.access, provider, Use::LocalService).is_some())
    }

    /// Whether such a message can go now: the client's command line may be
    /// run, and its server and Agent HUD's ACP helper are there.
    pub(in crate::delivery) fn sends_to_started(&self, provider: Provider) -> bool {
        self.to_started_alone(provider) && self.server_ready(provider)
    }

    /// Sends through ACP to a managed session or resumes a saved CLI
    /// conversation on a person's request. A refusal never falls back to
    /// another store. Only a turn we are driving can be steered or stopped.
    pub(in crate::delivery) fn send_to_started(
        &self,
        request: &SendRequest,
        receipt: &Receipt,
        asked: Asked<'_>,
    ) -> Result<Receipt> {
        let name = super::name(request.provider);
        let absent = || Failure::Unavailable(format!("Agent HUD does not drive {name} here"));
        let acp = self.acp.as_ref().ok_or_else(absent)?;
        let terminal =
            request.provider == Provider::Antigravity && self.external_cli(&request.session_id);
        if terminal {
            check_open(self.access, request.provider, Use::CommandLine, asked)?;
            if asked.by == By::Agent
                || (!matches!(request.operation, Operation::Steer | Operation::Interrupt)
                    && !self.takes_over(request.provider))
            {
                return Err(Failure::Unavailable(format!(
                    "{}: terminal takeover unavailable",
                    undelivered::NOT_STARTED_HERE
                )));
            }
        }
        let here = terminal || self.started_here(request.provider, &request.session_id);
        if !self.sends_to_started(request.provider)
            && !(here && self.server_ready(request.provider))
        {
            // Why not, where there is a reason the person can act on: the
            // server is too old, or Agent HUD's helper is not there.
            let why = acp.why_not(request.provider).map(Failure::Unavailable);
            return Err(why.unwrap_or_else(absent));
        }
        if request.operation == Operation::Interrupt {
            // The server ends the turn at once, and with it the commands it
            // runs, those in the background too (`acp-cancel`).
            return match acp.cancel(
                request.provider,
                &request.session_id,
                request.expected_turn_id.as_deref(),
            ) {
                true => Ok(Receipt {
                    state: DeliveryState::Interrupted,
                    reason: None,
                    channel: Some(Means::Acp),
                    ..receipt.clone()
                }),
                false => Err(Failure::Unavailable(format!(
                    "No turn Agent HUD sent runs in this {name} session."
                ))),
            };
        }
        if request.operation == Operation::Steer {
            if request.provider == Provider::Grok && request.needs_new_turn() {
                return Err(Failure::Unsupported(
                    "Grok interjections take plain text only".into(),
                ));
            }
            return super::steer::second_prompt(acp, request, name, receipt);
        }
        if request.model.is_some() && !request.provider.abilities().model_per_message {
            return Err(Failure::Unsupported(format!(
                "A message to {name} cannot name a model"
            )));
        }
        // A mode the person changed the session to: these words, or the
        // first that go after the turn running now, set it first.
        if let Some(mode) = &request.permission {
            if request.provider == Provider::Grok && !matches!(mode.as_str(), "default" | "plan") {
                return Err(Failure::Unsupported("Unknown Grok mode".into()));
            }
            acp.want_mode(request.provider, &request.session_id, mode);
        }
        // One prompt at a time: while a turn Agent HUD sent runs there, this
        // one waits for its end (`acp::queue`).
        let (provider, session) = (request.provider, request.session_id.as_str());
        let record = self.attempt_path(provider, session, &request.request_id);
        if !terminal && acp.running(provider, session) && acp.wait_for_idle(request, record.clone())
        {
            return Ok(Receipt {
                state: DeliveryState::Queued,
                reason: None,
                channel: Some(Means::Acp),
                ..receipt.clone()
            });
        }
        let sent = if terminal {
            acp.resume_terminal(session, &request.text)
        } else {
            acp.send_to_own(request, Some(&record))
        };
        match sent {
            Ok(()) => Ok(Receipt {
                state: DeliveryState::Started,
                reason: None,
                channel: Some(Means::Acp),
                ..receipt.clone()
            }),
            Err(AcpError::Uncertain(_)) => Err(Failure::AcceptanceUncertain),
            Err(AcpError::Unsupported(words) | AcpError::Old(words)) => {
                Err(Failure::Unsupported(words))
            }
            // Not one it started, and one of the apps' conversations, which
            // only the language server reaches: its code says the switch
            // that opens it.
            Err(AcpError::Failed(words))
                if words.starts_with(undelivered::NOT_STARTED_HERE)
                    && provider == Provider::Antigravity
                    && self.antigravity_refusal(session) == Some(undelivered::LANGUAGE_SERVER_OFF) =>
            {
                Err(Failure::Unavailable(format!(
                    "{}: only {name}'s language server reaches this conversation, and the person has it off in Agent HUD (Settings → Agents → {name})",
                    undelivered::LANGUAGE_SERVER_OFF
                )))
            }
            Err(AcpError::InUse(words) | AcpError::Failed(words) | AcpError::SignedOut(words)) => {
                Err(Failure::Unavailable(words))
            }
        }
    }

    /// Ends what Agent HUD drives over ACP, closing the sessions it opened:
    /// for when the app quits.
    pub fn stop(&self) {
        if let Some(acp) = &self.acp {
            acp.stop();
        }
    }
}
