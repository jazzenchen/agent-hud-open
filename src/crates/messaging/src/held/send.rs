//! The person's send of a message nothing has: planned, ended, and settled
//! after the app stopped in the middle of it.
use super::super::*;
use super::*;

impl Messaging {
    pub(super) fn can_wait(&self, row: &Held) -> bool {
        row.stage == Stage::Parked
            && self.preferences.enabled
            && !self.doubtful(row)
            && (row.message.to.client != "deepseek" || self.preferences.deepseek)
            && row.code.as_deref() != Some(shown::WAITING)
            && self
                .closed(
                    &row.message.to.client,
                    Use::Messages,
                    By::Agent,
                    Language::En,
                )
                .is_none()
    }

    /// Plans the person's send of a message nothing has. Its request id is
    /// saved before it is used: a send the app stops in the middle of is
    /// settled by that id's receipt (`settle_try`), never made twice.
    pub(super) fn send_held(
        &mut self,
        row: Held,
        steer: bool,
        host: &Host<'_>,
        now: i64,
    ) -> Result<HeldStep> {
        let language = language(host.snapshot);
        if row.code.as_deref() == Some(shown::WAITING) {
            return Err(words::held_changed(language));
        }
        let extras = self.held_targets(host, std::iter::once(&row));
        let Some(ways) = self
            .ways(&row, host, &extras, &self.loaded())
            .filter(|ways| ways.steer || !steer)
        else {
            if !steer && self.can_wait(&row) && !self.archived_to(&row, host, &extras) {
                let mut row = row;
                row.code = Some(shown::WAITING.into());
                row.at_ms = now;
                self.held.put(row)?;
                return Ok(HeldStep::Done);
            }
            return Err(words::held_changed(language));
        };
        let to = row.message.to.clone();
        if self.delivering_to(&to.client, &to.session_id) {
            return Ok(HeldStep::Wait);
        }
        let pending = self.plan_try(row, steer, ways.stuck, true, host, now)?;
        Ok(HeldStep::Deliver(Box::new(pending)))
    }

    /// Plans one more try at `row`: the person's click (`person`), or Agent
    /// HUD's own once the session it could not reach takes messages again
    /// (`rejoin`). Only the person's counts the passes from it.
    pub(super) fn plan_try(
        &mut self,
        mut row: Held,
        steer: bool,
        stuck: Option<String>,
        person: bool,
        host: &Host<'_>,
        now: i64,
    ) -> Result<deliver::Pending> {
        let language = language(host.snapshot);
        let to = row.message.to.clone();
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
        if person {
            message.chain = message.id.clone();
            message.count = 1;
        }
        message.state = "queued".into();
        (message.reason, message.code) = (None, None);
        (message.turn, message.steered_into) = (None, None);
        (row.stage, row.at_ms) = (Stage::Sending, now);
        self.held.put(row.clone())?;
        // It leaves the bubble it waited in, whoever sends it.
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
                replaces: Default::default(),
            },
            language,
            settles: None,
            plane: Some((bubble, to, true)),
            text: row.text,
            draft: Some(Draft {
                request: row.request,
                stuck,
            }),
            again: true,
            stopped: false,
            message: row.message,
        };
        self.fly_out(pending.message.call.as_deref(), &pending);
        Ok(pending)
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
        words::steered(language, labelled, &row.text)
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
        let parked = words::held_code(language, reason.as_deref())
            .map(str::to_owned)
            .or_else(|| message.code.clone());
        let reason = reason.map(|reason| words::held_because(language, reason));
        row.message = message;
        row.at_ms = now;
        row.stuck_ms = None;
        // This try was made, and its receipt written, by today's rules.
        row.rules = RULES;
        let sent = match row.message.state.as_str() {
            "refused" if self.proven_unsent(&row.message) => {
                row.stage = Stage::Parked;
                row.message.state = "held".into();
                let why = reason.as_deref().unwrap_or_default();
                row.message.reason = Some(words::held(language, why));
                row.reason = reason;
                row.code = parked;
                false
            }
            "refused" | "uncertain" => {
                row.stage = Stage::Unsure;
                row.message.state = "uncertain".into();
                row.message.reason = Some(words::held_unsure(language));
                row.message.code = Some(undelivered::MAY_HAVE_RUN.into());
                row.reason = row.message.reason.clone();
                row.code = row.message.code.clone();
                false
            }
            "queued" if channel => {
                row.stage = Stage::Queued;
                row.shown = draft.stuck.is_some();
                row.reason = draft.stuck.clone();
                row.code = row.message.code.clone();
                true
            }
            _ => {
                self.held.remove(&row.message.id);
                self.tell(&row.message, Outcome::Sent, now);
                return self.journal.again(row.message, &row.text);
            }
        };
        if sent {
            self.tell(&row.message, Outcome::Sent, now);
        }
        self.journal.again(row.message.clone(), &row.text);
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
                let why = (
                    words::held_stopped(language),
                    Some(undelivered::APP_PROBLEM),
                );
                self.keep_as(row, Stage::Parked, why, host, now)
            }
            Some(Refused | Failed) if self.proven_unsent_row(&row) => {
                let why = (
                    words::held_stopped(language),
                    Some(undelivered::APP_PROBLEM),
                );
                self.keep_as(row, Stage::Parked, why, host, now)
            }
            // The next look settles it as any queued message.
            Some(Waiting | CancelRequested | Taken | Expired | Cancelled)
                if provider.queues_in_channel() =>
            {
                let why = (words::held_in_queue(language), None);
                self.tell(&row.message, Outcome::Sent, now);
                self.keep_as(row, Stage::Queued, why, host, now)
            }
            Some(Queued | Steered | Started | Taken | Interrupted) => {
                let mut message = row.message.clone();
                message.state = "queued".into();
                (message.reason, message.code) = (None, None);
                let id = message.id.clone();
                self.tell(&message, Outcome::Sent, now);
                self.journal.again(message, &row.text);
                self.held.remove(&id);
                true
            }
            Some(_) => {
                let why = (
                    words::held_unsure(language),
                    Some(undelivered::MAY_HAVE_RUN),
                );
                self.keep_as(row, Stage::Unsure, why, host, now)
            }
        }
    }
}
