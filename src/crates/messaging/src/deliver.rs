//! A sending call in three steps, so a slow client never holds every other
//! call (Open #192): `begin` checks and plans under the messages' lock,
//! `Pending::deliver` hands the words over with the lock let go, and
//! `finish` records what became of them under the lock again. A Codex
//! message on Windows starts a Codex app-server of its own, which can take a
//! minute; meanwhile other sessions list, send and ask as usual.
//!
//! Three things hold as when one lock covered the whole call:
//! - a call that comes again while it is delivered waits for it, then
//!   answers from the journal: it sends once;
//! - `call_result` for a call being delivered waits for its record;
//! - a second message into the same session waits until the first is
//!   handed over, so they reach it in the order they were sent.
use super::*;
use agent_hud_core::naming::surfaces::Surface;
use agent_hud_platform::delivery::acp::standing::Prompted;
use agent_hud_platform::delivery::{
    DeliveryState, Operation, Receipt, SendRequest, SessionTarget, StartOffer,
};

/// What a call's first step leaves to do.
pub enum Step {
    /// The call's answer: it sent nothing, or what it sent was known.
    Answer(Result<Value>),
    /// The requesting Codex thread has read a reply that may still be queued.
    Consume(Value, Box<SendRequest>),
    /// A delivery it must not overtake is under way: begin again once one ends.
    Wait,
    /// The session it goes to is archived: restore it with the lock let go,
    /// then begin again. Where that fails, `not_restored` is the answer.
    Restore(SessionTarget),
    /// Words to hand over with the lock let go, then `finish`.
    Deliver(Box<Pending>),
}

pub(crate) enum Work {
    Send {
        clients: Arc<LocalClients>,
        request: SendRequest,
        /// For a reply steered into the turn waiting for it, or a message
        /// Agent HUD steers itself ("always"): the same words queued, with
        /// their fingerprint, should that turn have ended.
        fallback: Option<Box<(SendRequest, String)>>,
        /// The sender's earlier messages these words replace, taken back
        /// first (`replaces`).
        replaces: Box<replaces::Replaces>,
    },
    Start {
        starts: Arc<SessionStarts>,
        clients: Arc<LocalClients>,
        follow: Follow,
        request: StartRequest,
        offers: Vec<StartOffer>,
    },
    /// A queued message handed to its idle session over ACP (`wake`).
    Wake {
        clients: Arc<LocalClients>,
        provider: Provider,
        folder: PathBuf,
        /// What the session's log said of its prompts when it was planned.
        prompted: Prompted,
    },
}

/// A message planned under the lock, delivered outside it.
pub struct Pending {
    pub(crate) work: Work,
    /// The journal's record, written once the delivery says how it went.
    pub(crate) message: Message,
    /// The sender's words, told on with the record and not kept (none for a
    /// wake, whose message has its record already).
    pub(crate) text: String,
    pub(crate) surface: Surface,
    pub(crate) language: Language,
    /// A reply that went back to its parent's sender settles the parent.
    pub(crate) settles: Option<String>,
    /// Sender, recipient and from-left of the paper plane; none for a follow-up.
    pub(crate) plane: Option<(Party, Party, bool)>,
    /// For an agent's own message: what it needs to wait for the person
    /// should it not go in (`held`).
    pub(crate) draft: Option<Draft>,
    /// A message that waited for the person, which they send now.
    pub(crate) again: bool,
    /// The session's last turn was stopped (`codex_stopped`), so Codex may
    /// hold what is put into its queue.
    pub(crate) stopped: bool,
}

/// What the client said to a delivery.
pub enum Delivered {
    Sent(std::result::Result<Receipt, String>),
    /// A reply meant for a waiting turn, queued once that turn had ended,
    /// with the request id and the fingerprint of the words that went.
    Queued(std::result::Result<Receipt, String>, String, String),
    Started(std::result::Result<StartReceipt, String>),
}

impl Pending {
    /// Hands the words over. Runs with the messages' lock let go. What an
    /// agent's call or Agent HUD's follow-up planned is asked for by an agent,
    /// also where it goes as the user's own words ("Send as me").
    pub fn deliver(&self, now: i64) -> Delivered {
        let send = |clients: &LocalClients, request: &SendRequest| {
            let asked = Asked {
                by: By::Agent,
                agent: Some(&self.message.to.client),
            };
            clients
                .send_linked(
                    request.clone(),
                    asked,
                    std::time::SystemTime::now(),
                    Some(&self.message.id),
                )
                .map_err(|e| e.to_string())
        };
        match &self.work {
            Work::Send {
                clients,
                request,
                fallback,
                replaces,
            } => {
                replaces.withdraw(clients);
                let receipt = send(clients, request);
                if let Ok(receipt) = &receipt {
                    clients.delivered(receipt, &self.surface, now);
                }
                // The waiting turn ended before the reply reached it: nothing
                // went in, so it is queued as any reply. Only a receipt that
                // proves nothing got it counts: one whose answer was lost may
                // have gone in, and a reply goes once.
                let missed = receipt
                    .as_ref()
                    .is_ok_and(|receipt| held::proves_unsent(receipt, true));
                if let (true, Some((queued, fingerprint))) = (missed, fallback.as_deref()) {
                    let receipt = send(clients, queued);
                    if let Ok(receipt) = &receipt {
                        clients.delivered(receipt, &self.surface, now);
                    }
                    return Delivered::Queued(
                        receipt,
                        queued.request_id.clone(),
                        fingerprint.clone(),
                    );
                }
                Delivered::Sent(receipt)
            }
            Work::Start {
                starts,
                clients,
                follow,
                request,
                offers,
            } => {
                let mut receipt = starts
                    .start_linked(request.clone(), offers, By::Agent, Some(&self.message.id))
                    .map_err(|e| e.to_string());
                let mut first_error = None;
                if let Ok(receipt) = &receipt {
                    clients.started(receipt, &self.surface, now);
                    if receipt.handoff_pending {
                        follow(receipt.clone());
                    }
                    // TRAE CN's start created and registered a new idle task;
                    // its body goes only through the ordinary HUD delivery, to
                    // exactly that id. The envelope id is this start's message
                    // id, so the real hook's `delivered` links back to it.
                    if receipt.provider == Provider::Trae
                        && receipt.state == "started"
                        && request.provider == Provider::Trae
                    {
                        if let Some(session) = receipt.session_id.clone() {
                            clients.add_targets(vec![SessionTarget {
                                provider: Provider::Trae,
                                session_id: session.clone(),
                                thread_id: None,
                                parent_id: None,
                            }]);
                            let first = SendRequest {
                                provider: Provider::Trae,
                                session_id: session,
                                request_id: self.message.id.clone(),
                                text: request.text.clone(),
                                form: self.message.form,
                                operation: Operation::Automatic,
                                expected_turn_id: None,
                                model: None,
                                reasoning_effort: None,
                                permission: None,
                                images: Vec::new(),
                            };
                            match send(clients, &first) {
                                Ok(sent) => {
                                    clients.delivered(&sent, &self.surface, now);
                                    // Ordinary sends return a receipt even when
                                    // the queue refused or the outcome is uncertain.
                                    match sent.state {
                                        DeliveryState::Failed
                                        | DeliveryState::Refused
                                        | DeliveryState::Cancelled
                                        | DeliveryState::Expired
                                        | DeliveryState::Interrupted => {
                                            first_error = Some(format!(
                                                "New TRAE CN task {} was created, but its first message was refused: {}",
                                                receipt.session_id.as_deref().unwrap_or(""),
                                                sent.reason.as_deref().unwrap_or("not accepted")
                                            ));
                                        }
                                        DeliveryState::Uncertain => {
                                            first_error = Some(format!(
                                                "New TRAE CN task {} was created, but its first message outcome is uncertain: {}",
                                                receipt.session_id.as_deref().unwrap_or(""),
                                                sent.reason.as_deref().unwrap_or("no confirmation")
                                            ));
                                        }
                                        _ => {}
                                    }
                                }
                                Err(error) => {
                                    // The native task exists and was registered:
                                    // never create another or guess a session.
                                    first_error = Some(format!(
                                        "New TRAE CN task {} was created, but its first message was not accepted: {error}",
                                        receipt.session_id.as_deref().unwrap_or("")
                                    ));
                                }
                            }
                        }
                    }
                }
                // A first message that could not be queued never erases the
                // already created and registered session, and never starts a
                // second one. Keep that id and its journal record as uncertain.
                if let (Some(error), Ok(started)) = (first_error, &mut receipt) {
                    started.state = "uncertain".into();
                    started.reason = Some(error);
                }
                Delivered::Started(receipt)
            }
            Work::Wake {
                clients,
                provider,
                folder,
                prompted,
            } => {
                let (session, request) = (&self.message.to.session_id, &self.message.request_id);
                let woken = clients.wake(*provider, session, request, folder, prompted);
                Delivered::Sent(woken.map_err(|e| e.to_string()))
            }
        }
    }

    /// Where the words go: a session, or a new one of a client.
    pub(crate) fn target(&self) -> (&str, &str) {
        (&self.message.to.client, &self.message.to.session_id)
    }
}

impl Messaging {
    /// A tool call from start to end on this thread, the lock never let go:
    /// for tests and callers that hold no lock of their own.
    pub fn call(&mut self, params: &Value, host: &Host<'_>, now: i64) -> Result<Value> {
        match self.begin(params, host, now) {
            Step::Answer(answer) => answer,
            Step::Consume(answer, request) => {
                let taken = self.clients.consume_codex_reply(&request);
                Ok(self.finish_read(answer, &request, taken))
            }
            Step::Wait => Err("A delivery is still under way".into()),
            Step::Restore(_) => Ok(not_restored(host.snapshot)),
            Step::Deliver(pending) => {
                let delivered = pending.deliver(now);
                self.finish(*pending, delivered)
            }
        }
    }

    /// The 5-second look from start to end, the lock never let go.
    pub fn maintain(&mut self, host: &Host<'_>, now: i64) {
        for pending in self.plan_maintenance(host, now) {
            let delivered = pending.deliver(now);
            let _ = self.finish(pending, delivered);
        }
    }

    /// The call's first step, under the lock.
    pub fn begin(&mut self, params: &Value, host: &Host<'_>, now: i64) -> Step {
        let name = params["name"].as_str().unwrap_or("");
        let call = params["call"].as_str().filter(|call| !call.is_empty());
        if let Some(call) = call {
            if self.flying.iter().any(|(c, _)| c.as_deref() == Some(call)) {
                return Step::Wait;
            }
        }
        let sending = sends_message(name);
        match self.answer(params, host, now) {
            Ok(Prepared::Answer(answer)) => {
                Step::Answer(Ok(if sending { handed(answer) } else { answer }))
            }
            Err(error) => Step::Answer(Err(error)),
            Ok(Prepared::Consume(answer, request)) => Step::Consume(answer, request),
            Ok(Prepared::Wait) => Step::Wait,
            Ok(Prepared::Restore(session)) => Step::Restore(session),
            Ok(Prepared::Deliver(pending)) => {
                self.fly_out(call, &pending);
                Step::Deliver(pending)
            }
        }
    }

    /// The call's last step, under the lock again: the journal's record and
    /// the plane. A sending call's answer, as `handed` puts it.
    pub fn finish(&mut self, pending: Pending, delivered: Delivered) -> Result<Value> {
        // A wake's message has its record already.
        if let Work::Wake { .. } = pending.work {
            return Ok(self.record_wake(&pending.message, pending.language, &delivered));
        }
        let Pending {
            mut message,
            text,
            language,
            settles,
            plane,
            draft,
            again,
            stopped,
            work,
            ..
        } = pending;
        if let Some(at) = self.flying.iter().position(|(call, target)| {
            *call == message.call
                && target.as_ref().map(|(c, s)| (c.as_str(), s.as_str()))
                    == (!message.to.session_id.is_empty())
                        .then_some((message.to.client.as_str(), message.to.session_id.as_str()))
        }) {
            self.flying.remove(at);
        }
        let start = message.kind == Kind::Start;
        let (state, reason) = match &delivered {
            Delivered::Sent(receipt) => {
                if message.to.client == "gemini" {
                    message.turn =
                        receipt
                            .as_ref()
                            .ok()
                            .and_then(|r| r.turn_id.clone())
                            .map(|id| journal::Turn {
                                id: Some(id),
                                cursor: 0,
                            });
                }
                message.steered_into = receipt
                    .as_ref()
                    .ok()
                    .filter(|r| r.state == DeliveryState::Steered)
                    .and_then(|r| r.turn_id.clone());
                send_outcome(receipt, language)
            }
            Delivered::Queued(receipt, request_id, fingerprint) => {
                message.request_id = request_id.clone();
                message.fingerprint = fingerprint.clone();
                send_outcome(receipt, language)
            }
            Delivered::Started(receipt) => match receipt {
                Ok(receipt) => {
                    message.to.session_id = receipt.session_id.clone().unwrap_or_default();
                    let state = match receipt.state.as_str() {
                        "started" => "started",
                        "uncertain" => "uncertain",
                        _ => "refused",
                    };
                    let reason = receipt.reason.as_deref();
                    (state, reason.map(plain))
                }
                Err(error) => ("refused", Some(plain(error))),
            },
        };
        message.state = state.into();
        message.reason = reason
            .clone()
            .or_else(|| self.waits_for_its_hook(&message, language));
        message.code = outcome_code(&delivered, state);
        // Its record and the person's are kept together, then the journal's.
        if again && start {
            return self.finish_redirect(message, language);
        }
        if let (true, Some(draft)) = (again, &draft) {
            if let Some((bubble, to, left)) = plane.filter(|_| state != "refused") {
                (self.fly)(flight(&bubble, &to, left, false, false));
            }
            self.finish_try(message, draft, language);
            return Ok(Value::Null);
        }
        let waits = draft
            .filter(|_| !held::for_sender(&delivered))
            .is_some_and(|draft| self.keep(&mut message, &draft, &text, language));
        let state = message.state.clone();
        let held = waits.then(|| message.id.clone());
        if state != "refused" {
            if let Some(parent) = settles.as_deref() {
                self.journal.settle(parent, &message.id);
                if !message.never_went() {
                    self.drop_old_replies(message.sent_at_ms);
                    if let Some(original) = self.journal.find(parent) {
                        let queued = match &work {
                            Work::Send { request, .. }
                                if state == "queued"
                                    && request.provider == Provider::Codex
                                    && request.operation == Operation::Enqueue
                                    && request.form == PromptForm::Labelled
                                    && request.request_id == message.id
                                    && message.request_id == message.id
                                    && message.reply_to.is_some() =>
                            {
                                Some(Box::new(request.clone()))
                            }
                            _ => None,
                        };
                        self.kept.remember(original, &message, &text, queued);
                    }
                }
            }
        }
        let recipient = message.to.clone();
        let mut answer = receipt(&message, waits, language);
        // Only in this answer: the record outlives the stop, and the outbox
        // looks again (`sent::held_by_codex`).
        if stopped && in_codex_queue(&delivered) {
            answer["reason"] = words::codex_queue_held(language, message.held_in()).into();
        }
        if let Work::Send { replaces, .. } = &work {
            self.replace_all(replaces, &mut answer, &message.id, language);
        }
        // Words that went in, or may have, to a session with no tool to
        // reply with.
        let went_in = !matches!(state.as_str(), "refused" | "held" | "cancelled");
        if went_in && self.without_tools(&recipient.client, &recipient.session_id) {
            let note = words::deepseek_no_tools(language);
            answer["note"] = match answer["note"].as_str() {
                Some(before) => format!("{before} {note}"),
                None => note,
            }
            .into();
        }
        self.journal.add(message, &text);
        if let Some((sender, to, from_left)) = plane {
            let to = if start { recipient } else { to };
            (self.fly)(Flight {
                held,
                ..flight(&sender, &to, from_left, start, state == "refused")
            });
        }
        Ok(handed(answer))
    }
}

/// What `send` and `start` leave to their call.
/// The answer to a message whose session (`Step::Restore`) stayed archived.
pub fn not_restored(snapshot: &Value) -> Value {
    let why = words::still_archived(language(snapshot));
    handed(refused_as(super::reason::UNREACHABLE, &why))
}

pub(crate) enum Prepared {
    Answer(Value),
    Consume(Value, Box<SendRequest>),
    Wait,
    Restore(SessionTarget),
    Deliver(Box<Pending>),
}
impl From<Value> for Prepared {
    fn from(answer: Value) -> Self {
        Self::Answer(answer)
    }
}
