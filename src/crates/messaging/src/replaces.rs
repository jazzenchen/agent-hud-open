//! `send_message`'s `replaces` (Open #145): the sender's own earlier
//! messages to the same session that the new one makes stale. Each that
//! still waits where Agent HUD can take it back is withdrawn before the new
//! one is handed over: from a plugin's or a hook's channel, from Harness's
//! own queue through its plugin, or from the person's bubble. The answer
//! says what became of each. When the new message is not handed over now,
//! nothing is withdrawn from a client: one that waits for the person still
//! takes the place of what the person has from this sender, and one that is
//! refused changes nothing.
use super::*;
use agent_hud_platform::delivery::{undelivered, TakenBack};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// The most messages one call replaces.
const MOST: usize = 20;
/// How long the withdrawals of one call wait for the clients to say how
/// they went: a plugin's withdrawal stands five seconds.
const WAIT: Duration = Duration::from_secs(12);

/// What became of a replaced message, as its sender is told.
pub(crate) mod outcome {
    /// Taken back: it will not go in.
    pub const WITHDRAWN: &str = "withdrawn";
    /// It had gone in already.
    pub const DELIVERED: &str = "delivered";
    /// It never went in, nor will: refused, cancelled or expired.
    pub const NOT_DELIVERED: &str = "notDelivered";
    /// Its client's own queue has it, which Agent HUD cannot take it out of
    /// (Codex, Antigravity): it still goes in.
    pub const IN_CLIENT_QUEUE: &str = "inClientQueue";
    /// Nothing could tell: it may still go in.
    pub const UNKNOWN: &str = "unknown";
}

/// A message to take back from its client.
pub(crate) struct Withdraw {
    id: String,
    provider: Provider,
    session: String,
    request: String,
}

/// The withdrawals one call plans, and what became of them.
#[derive(Default)]
pub(crate) struct Replaces {
    /// To take back from a client, with the lock let go.
    planned: Vec<Withdraw>,
    /// Kept for the person only: let go under the lock, at the end.
    bubble: Vec<String>,
    /// Known before anything was tried.
    known: Vec<(String, &'static str)>,
    done: Mutex<Vec<(String, &'static str)>>,
}

impl Replaces {
    /// Only what waits for the person: for a message that waits there too.
    pub(crate) fn bubble_only(&self) -> Self {
        Self {
            bubble: self.bubble.clone(),
            ..Self::default()
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.planned.is_empty() && self.bubble.is_empty() && self.known.is_empty()
    }

    /// Takes the planned messages back, waiting at most `WAIT` in all for
    /// the clients to say. Runs with the messages' lock let go.
    pub(crate) fn withdraw(&self, clients: &LocalClients) {
        let end = Instant::now() + WAIT;
        let mut done = Vec::new();
        for planned in &self.planned {
            let outcome = loop {
                let now = SystemTime::now();
                match clients.take_back(planned.provider, &planned.session, &planned.request, now) {
                    Ok(TakenBack::Yes | TakenBack::Refused(_)) => break outcome::WITHDRAWN,
                    Ok(TakenBack::No) => break outcome::DELIVERED,
                    Ok(TakenBack::NotYet) if Instant::now() < end => {
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    Ok(TakenBack::NotYet | TakenBack::Unknown) | Err(_) => break outcome::UNKNOWN,
                }
            };
            done.push((planned.id.clone(), outcome));
        }
        *self
            .done
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = done;
    }
}

impl Messaging {
    /// Plans `replaces` for a message from `caller` to the session `to` of
    /// `client`. Refused, with why, when it names anything but the caller's
    /// own messages to that session.
    pub(crate) fn plan_replaces(
        &self,
        arguments: &Value,
        caller: &Caller,
        (client, to): (&str, &str),
        language: Language,
    ) -> std::result::Result<Replaces, String> {
        let mut replaces = Replaces::default();
        let ids = match &arguments["replaces"] {
            Value::Null => return Ok(replaces),
            Value::Array(ids) => ids,
            _ => return Err(words::replaces_list(language)),
        };
        if ids.len() > MOST {
            return Err(words::replaces_list(language));
        }
        let mut seen = std::collections::BTreeSet::new();
        for id in ids {
            let id = id.as_str().ok_or_else(|| words::replaces_list(language))?;
            if !seen.insert(id) {
                continue;
            }
            let mine = self.journal.find(id).filter(|message| {
                message.kind == Kind::Send
                    && same_identity(
                        (&message.from.client, &message.from.session_id),
                        (&caller.client, &caller.session_id),
                    )
                    && same_identity((&message.to.client, &message.to.session_id), (client, to))
            });
            let Some(message) = mine else {
                return Err(words::replaces_not_yours(language, id));
            };
            let id = id.to_owned();
            let provider = Provider::parse(&message.to.client);
            let channel = provider.is_some_and(Provider::queues_in_channel);
            let withdraw = |message: &Message| Withdraw {
                id: id.clone(),
                provider: provider.expect("a channel's provider"),
                session: message.to.session_id.clone(),
                request: message.request_id.clone(),
            };
            if let Some(row) = self.held.get(&id) {
                match row.stage {
                    held::Stage::Parked => replaces.bubble.push(id),
                    held::Stage::Queued if channel => replaces.planned.push(withdraw(message)),
                    held::Stage::TooLate => replaces.known.push((id, outcome::DELIVERED)),
                    _ => replaces.known.push((id, outcome::UNKNOWN)),
                }
                continue;
            }
            let known = match message.state.as_str() {
                "queued" | "taken" if channel => {
                    replaces.planned.push(withdraw(message));
                    continue;
                }
                "queued" | "taken" => outcome::IN_CLIENT_QUEUE,
                "started" | "steered" | "kept" => outcome::DELIVERED,
                "refused" | "cancelled" | "expired" | "held" => outcome::NOT_DELIVERED,
                _ => outcome::UNKNOWN,
            };
            replaces.known.push((id, known));
        }
        Ok(replaces)
    }

    /// For a message `by` that was handed over: what it replaces.
    pub(crate) fn replace_all(
        &mut self,
        replaces: &Replaces,
        answer: &mut Value,
        by: &str,
        language: Language,
    ) {
        if !replaces.is_empty() {
            answer["replaced"] = self.settle_replaces(replaces, by, language);
        }
    }

    /// For a message `by` that waits for the person: what it replaces there
    /// is let go, and nothing else is withdrawn.
    pub(crate) fn replace_in_bubble(
        &mut self,
        replaces: &Replaces,
        answer: &mut Value,
        by: &str,
        language: Language,
    ) {
        let bubble = replaces.bubble_only();
        if !bubble.is_empty() {
            answer["replaced"] = self.settle_replaces(&bubble, by, language);
        }
    }

    /// Records what became of the replaced messages, once `by` was handed
    /// over: each one withdrawn reads cancelled, and leaves the person's
    /// bubble. Their outcomes, in the order the call named them.
    pub(crate) fn settle_replaces(
        &mut self,
        replaces: &Replaces,
        by: &str,
        language: Language,
    ) -> Value {
        let done = replaces
            .done
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let bubble = replaces
            .bubble
            .iter()
            .map(|id| (id.clone(), outcome::WITHDRAWN));
        let mut all = replaces.known.clone();
        all.extend(bubble);
        all.extend(done);
        for (id, outcome) in &all {
            if *outcome != outcome::WITHDRAWN {
                continue;
            }
            self.held.remove(id);
            let why = Some(words::replaced_by(language, by));
            let code = Some(agent_hud_platform::delivery::undelivered::CANCELLED);
            self.journal.mark(id, "cancelled", why, code);
        }
        let rows = all
            .iter()
            .map(|(id, outcome)| json!({"id": id, "outcome": outcome}));
        Value::Array(rows.collect())
    }
}

/// Withdrawal plan for a revoked external coordinator. Holds no live lock,
/// allowing the same provider-specific withdrawal protocol as replacements.
pub struct CoordinatorWithdrawal(Replaces);

impl CoordinatorWithdrawal {
    pub fn withdraw(&self, clients: &LocalClients) {
        self.0.withdraw(clients);
    }
}

impl Messaging {
    /// Invalidate only messages belonging to this exact grant. Parked work
    /// cannot be resent; queued work is withdrawn where supported. Once an
    /// external client has accepted a message, withdrawal is not guaranteed.
    pub fn plan_coordinator_withdrawal(
        &mut self,
        grant: &str,
        snapshot: &Value,
    ) -> CoordinatorWithdrawal {
        let language = language(snapshot);
        let mut plan = Replaces::default();
        let messages: Vec<_> = self
            .journal
            .messages()
            .filter(|m| {
                m.kind == Kind::Send
                    && m.from.client == "external-coordinator"
                    && m.from.session_id == grant
                    && (matches!(m.state.as_str(), "queued" | "taken" | "held")
                        || self.held.get(&m.id).is_some())
            })
            .cloned()
            .collect();
        for message in messages {
            let id = &message.id;
            let parked = self
                .held
                .get(id)
                .is_some_and(|row| row.stage == held::Stage::Parked && !self.doubtful(row));
            self.held.remove(id);
            if parked {
                self.journal.mark(
                    id,
                    "cancelled",
                    Some(words::held_cancelled(language)),
                    Some(undelivered::CANCELLED),
                );
                plan.known.push((id.clone(), outcome::WITHDRAWN));
                continue;
            }
            // Stop Agent HUD from offering another send. Do not claim a
            // cancellation unless the recipient's own protocol confirms it.
            self.journal.mark(
                id,
                "uncertain",
                Some(words::held_unsure(language)),
                Some(undelivered::MAY_HAVE_RUN),
            );
            if let Some(provider) = Provider::parse(&message.to.client) {
                plan.planned.push(Withdraw {
                    id: id.clone(),
                    provider,
                    session: message.to.session_id,
                    request: message.request_id,
                });
            } else {
                plan.known.push((id.clone(), outcome::UNKNOWN));
            }
        }
        CoordinatorWithdrawal(plan)
    }

    pub fn finish_coordinator_withdrawal(
        &mut self,
        plan: &CoordinatorWithdrawal,
        snapshot: &Value,
    ) -> Value {
        let language = language(snapshot);
        let mut outcomes = plan.0.known.clone();
        outcomes.extend(
            plan.0
                .done
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        );
        for (id, result) in &outcomes {
            if *result == outcome::WITHDRAWN {
                self.journal.mark(
                    id,
                    "cancelled",
                    Some(words::held_cancelled(language)),
                    Some(undelivered::CANCELLED),
                );
            }
        }
        json!({"withdrawn":outcomes.iter().filter(|(_,result)| *result == outcome::WITHDRAWN).count(),
            "mayStillRun":outcomes.iter().filter(|(_,result)| *result != outcome::WITHDRAWN).count()})
    }
}
