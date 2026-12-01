//! What the person is shown of the messages that wait for them, and what
//! they do with one. Who asks stays the agent whose words they are
//! (`By::Agent`): a click passes no rule that is closed to agents.
use super::super::*;
use super::*;
use std::time::SystemTime;

/// The most of a message's words the person is shown.
const SHOWN_TEXT: usize = 20_000;

/// What a click leaves to do.
pub enum HeldStep {
    Done,
    /// A delivery into the same session is under way: try again once it ends.
    Wait,
    /// Words to hand over with the lock let go, then `finish`.
    Deliver(Box<deliver::Pending>),
}

/// How a message nothing has could be sent now.
struct Ways {
    steer: bool,
    /// Why its session would take nothing while it is queued, if so.
    stuck: Option<String>,
}

impl Messaging {
    /// The messages that wait for the person, newest first, each with what
    /// they can do with it now.
    pub fn held_view(&mut self, host: &Host<'_>) -> Value {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        let shown = |row: &&Held| row.shown && row.stage != Stage::Taken;
        if !self.held.rows().iter().any(|row| shown(&row)) {
            return json!({"messages": []});
        }
        let extras = self.live_extras(host);
        self.sync_targets(host, &extras);
        let loaded = self.loaded();
        let rows = self.held.rows().iter().rev().filter(shown).map(|row| {
            let Message { id, from, to, .. } = &row.message;
            json!({
                "id": id,
                "sentAtMs": row.message.sent_at_ms,
                "from": {"client": from.client, "title": from.title},
                "to": {"client": to.client, "title": to.title, "sessionId": to.session_id},
                "text": row.text.chars().take(SHOWN_TEXT).collect::<String>(),
                "reason": row.reason,
                "stage": row.stage,
                "actions": self.actions(row, host, &extras, &loaded),
            })
        });
        json!({"messages": rows.collect::<Vec<_>>()})
    }

    fn actions(
        &self,
        row: &Held,
        host: &Host<'_>,
        extras: &[Value],
        loaded: &std::collections::BTreeSet<String>,
    ) -> Vec<&'static str> {
        let mut actions = Vec::new();
        if let Some(ways) = self.ways(row, host, extras, loaded) {
            if ways.steer {
                actions.push("steer");
            }
            actions.push("queue");
        }
        let to = &row.message.to;
        let known = find_in(host.snapshot, &to.client, &to.session_id).is_some();
        let last = match row.stage {
            Stage::Queued | Stage::Parked => "cancel",
            Stage::Unsure => "dismiss",
            Stage::Taken | Stage::Withdrawing | Stage::Sending => return Vec::new(),
        };
        if known {
            actions.push("open");
        }
        actions.push(last);
        actions
    }

    /// How `row` could be sent now; None when it cannot be. Only a message
    /// nothing has is ever sent.
    fn ways(
        &self,
        row: &Held,
        host: &Host<'_>,
        extras: &[Value],
        loaded: &std::collections::BTreeSet<String>,
    ) -> Option<Ways> {
        if row.stage != Stage::Parked || !self.preferences.enabled {
            return None;
        }
        let client = row.message.to.client.as_str();
        let provider = Provider::parse(client)?;
        let session = find_in_any(host.snapshot, extras, client, &row.message.to.session_id)?;
        let id = session["id"].as_str()?;
        let language = language(host.snapshot);
        let rows = (session, host.snapshot);
        let (reachable, reason) = self.reachable((client, id), By::Agent, loaded, rows, language);
        if reachable == false {
            return None;
        }
        Some(Ways {
            // Not into a Codex turn: no agent's words are steered there, and
            // the person sending them on does not make them the person's.
            steer: provider != Provider::Codex
                && self.steerable(client, id, session, loaded, language).0,
            stuck: (reachable.is_null() && provider.queues_in_channel()).then_some(reason),
        })
    }

    /// The person's click on the message `id`: `queue`, `steer`, `cancel`,
    /// or `dismiss` for one nobody can tell the fate of.
    pub fn held_act(
        &mut self,
        id: &str,
        action: &str,
        host: &Host<'_>,
        now: i64,
    ) -> Result<HeldStep> {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        let language = language(host.snapshot);
        // Gone meanwhile: delivered, or handled on another screen.
        let Some(row) = self.held.get(id).filter(|row| row.shown).cloned() else {
            return Err(words::held_gone(language));
        };
        match (action, row.stage) {
            ("cancel", Stage::Queued) => {
                let to = &row.message.to;
                if self.delivering_to(&to.client, &to.session_id) {
                    return Ok(HeldStep::Wait);
                }
                self.withdraw(row, host, now).map(|()| HeldStep::Done)
            }
            ("cancel", Stage::Parked) => {
                self.decided(&row, Outcome::Cancelled, now);
                Ok(HeldStep::Done)
            }
            ("dismiss", Stage::Unsure) => {
                self.decided(&row, Outcome::Unsure, now);
                Ok(HeldStep::Done)
            }
            ("queue" | "steer", Stage::Parked) => self.send_held(row, action == "steer", host, now),
            _ => Err(words::held_changed(language)),
        }
    }

    /// Withdraws a message its recipient's channel has. Kept as being
    /// withdrawn before that is tried, so a look goes on with it.
    pub(crate) fn withdraw(&mut self, mut row: Held, host: &Host<'_>, now: i64) -> Result<()> {
        let language = language(host.snapshot);
        let provider = provider(&row.message.to.client);
        if row.stage != Stage::Withdrawing {
            (row.stage, row.at_ms) = (Stage::Withdrawing, now);
            self.held.put(row.clone())?;
        }
        let (session, request) = (&row.message.to.session_id, &row.request.request_id);
        let taken = self
            .clients
            .take_back(provider, session, request, SystemTime::now());
        match taken {
            Ok(delivery::TakenBack::Yes | delivery::TakenBack::Refused(_)) => {
                self.decided(&row, Outcome::Cancelled, now);
                Ok(())
            }
            Ok(delivery::TakenBack::No) => {
                self.held.remove(&row.message.id);
                Err(words::held_taken(language))
            }
            Ok(delivery::TakenBack::NotYet) => Ok(()),
            Ok(delivery::TakenBack::Unknown) | Err(_) => {
                let reason = words::held_unsure(language);
                self.keep_as(row, Stage::Unsure, reason, host, now);
                Ok(())
            }
        }
    }

    /// Lets a message go as the person decided, and notes it for its sender.
    fn decided(&mut self, row: &Held, outcome: Outcome, now: i64) {
        if outcome == Outcome::Cancelled {
            self.journal.mark(&row.message.id, "cancelled", None);
        }
        self.held.remove(&row.message.id);
        self.tell(&row.message, outcome, now);
    }

    /// Plans the person's send of a message nothing has. Its request id is
    /// saved before it is used: a send the app stops in the middle of is
    /// settled by that id's receipt (`settle_try`), never made twice.
    fn send_held(
        &mut self,
        mut row: Held,
        steer: bool,
        host: &Host<'_>,
        now: i64,
    ) -> Result<HeldStep> {
        let language = language(host.snapshot);
        let extras = self.live_extras(host);
        self.sync_targets(host, &extras);
        let Some(ways) = self
            .ways(&row, host, &extras, &self.loaded())
            .filter(|ways| ways.steer || !steer)
        else {
            return Err(words::held_changed(language));
        };
        let to = row.message.to.clone();
        if self.delivering_to(&to.client, &to.session_id) {
            return Ok(HeldStep::Wait);
        }
        let request_id = row.next_request();
        row.tries += 1;
        row.request.request_id = request_id.clone();
        let mut request = row.request.clone();
        if steer {
            request.text = self.steered_words(&row, language);
            request.form = PromptForm::Labelled;
            request.operation = Operation::Steer;
            request.model = None;
        }
        let message = &mut row.message;
        message.form = request.form;
        message.fingerprint = transcript::fingerprint(&request.text);
        message.request_id = request_id;
        message.sent_at_ms = now;
        message.cursor = match transcript::stored(host, &to.client) {
            Some(_) => None,
            None => transcript::end(host.query, &to.session_id),
        };
        // The person's click is their word: the passes count from it.
        message.chain = message.id.clone();
        message.count = 1;
        message.state = "queued".into();
        message.reason = None;
        (message.turn, message.steered_into) = (None, None);
        (row.stage, row.at_ms) = (Stage::Sending, now);
        self.held.put(row.clone())?;
        let bubble = Party {
            client: HELD.into(),
            session_id: String::new(),
            title: None,
        };
        let pending = deliver::Pending {
            surface: agent_hud_core::naming::surfaces::Surface::new(
                agent_hud_core::naming::surfaces::Category::Mcp,
                &row.message.from.client,
            ),
            work: deliver::Work::Send {
                clients: self.clients.clone(),
                request,
                fallback: None,
            },
            steer,
            language,
            settles: None,
            plane: Some((bubble, to, true)),
            draft: Some(Draft {
                text: row.text,
                request: row.request,
                stuck: ways.stuck,
            }),
            again: true,
            message: row.message,
        };
        self.fly_out(pending.message.call.as_deref(), &pending);
        Ok(HeldStep::Deliver(Box::new(pending)))
    }

    /// The words of `row` as a steer: labelled, whatever it is queued as.
    /// Another agent's words never read as the user's in a turn.
    fn steered_words(&self, row: &Held, language: Language) -> String {
        let message = &row.message;
        let labelled = match row.request.form {
            PromptForm::Labelled => row.request.text.clone(),
            PromptForm::Own => words::compose(
                language,
                PromptForm::Labelled,
                false,
                &message.from,
                &message.to.client,
                &message.id,
                message.reply_to.as_deref(),
                None,
                &row.text,
            ),
        };
        words::steered(language, labelled)
    }

    /// What became of the person's send: it is in, its channel has it, or
    /// it waits for them again.
    pub(crate) fn finish_try(&mut self, message: Message, draft: &Draft, language: Language) {
        let Some(mut row) = self.held.get(&message.id).cloned() else {
            return;
        };
        let now = message.sent_at_ms;
        let channel = provider(&message.to.client).queues_in_channel();
        let reason = message.reason.clone();
        let reason = reason.map(|reason| words::held_because(language, reason));
        row.message = message;
        row.at_ms = now;
        row.stuck_ms = None;
        let sent = match row.message.state.as_str() {
            "refused" if self.proven_unsent(&row.message) => {
                row.stage = Stage::Parked;
                row.message.state = "held".into();
                let why = reason.as_deref().unwrap_or_default();
                row.message.reason = Some(words::held(language, why));
                row.reason = reason;
                false
            }
            "refused" | "uncertain" => {
                row.stage = Stage::Unsure;
                row.message.state = "uncertain".into();
                row.message.reason = Some(words::held_unsure(language));
                row.reason = row.message.reason.clone();
                false
            }
            "queued" if channel => {
                row.stage = Stage::Queued;
                row.shown = draft.stuck.is_some();
                row.reason = draft.stuck.clone();
                true
            }
            _ => {
                self.held.remove(&row.message.id);
                self.tell(&row.message, Outcome::Sent, now);
                return self.journal.again(row.message);
            }
        };
        if sent {
            self.tell(&row.message, Outcome::Sent, now);
        }
        self.journal.again(row.message.clone());
        // Not saved, it stays as being sent, and its receipt settles it.
        let _ = self.held.put(row);
    }

    /// Settles a send the app stopped in the middle of by what its receipt
    /// says. True when the journal changed.
    pub(crate) fn settle_try(&mut self, row: Held, host: &Host<'_>, now: i64) -> bool {
        use DeliveryState::*;
        let language = language(host.snapshot);
        let provider = provider(&row.message.to.client);
        let session = row.message.to.session_id.clone();
        let Ok(receipt) = self
            .clients
            .receipt(provider, &session, &row.request.request_id)
        else {
            return false;
        };
        match receipt.map(|receipt| receipt.state) {
            // It never began.
            None => {
                let reason = words::held_stopped(language);
                self.keep_as(row, Stage::Parked, reason, host, now)
            }
            Some(Refused | Failed) if self.proven_unsent(&row.message) => {
                let reason = words::held_stopped(language);
                self.keep_as(row, Stage::Parked, reason, host, now)
            }
            // The next look settles it as any queued message.
            Some(Waiting | CancelRequested | Taken | Expired | Cancelled)
                if provider.queues_in_channel() =>
            {
                let reason = words::held_in_queue(language);
                self.tell(&row.message, Outcome::Sent, now);
                self.keep_as(row, Stage::Queued, reason, host, now)
            }
            Some(Queued | Steered | Started | Taken | Interrupted) => {
                let mut message = row.message.clone();
                message.state = "queued".into();
                message.reason = None;
                self.held.remove(&message.id);
                self.tell(&message, Outcome::Sent, now);
                self.journal.again(message);
                true
            }
            Some(_) => {
                let reason = words::held_unsure(language);
                self.keep_as(row, Stage::Unsure, reason, host, now)
            }
        }
    }
}
