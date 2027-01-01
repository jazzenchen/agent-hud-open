//! Send an unsent message to a fresh session through the ordinary start path.
//! Preserve its id for replies and never replay an interrupted start.
use super::super::*;
use super::*;

impl Messaging {
    pub(super) fn can_redirect(&self, row: &Held) -> bool {
        let client = &row.message.to.client;
        row.stage == Stage::Parked
            && self.preferences.enabled
            && !self.doubtful(row)
            && Provider::parse(client).is_some_and(|p| {
                p.abilities().starts == Starts::Agents
                    || (client == "trae-cn" && self.starts.starts_trae_cn())
            })
            && self
                .closed(client, Use::Starts, By::Agent, Language::En)
                .is_none()
            && (client != "deepseek" || self.preferences.deepseek)
    }

    pub(super) fn redirect(
        &mut self,
        mut row: Held,
        host: &Host<'_>,
        now: i64,
    ) -> Result<HeldStep> {
        let from = &row.message.from;
        let caller = Caller {
            client: from.client.clone(),
            session_id: from.session_id.clone(),
            turn_id: None,
        };
        let args = json!({"client":row.message.to.client, "text":row.text});
        let pending = match self.start(&caller, None, &args, host, now, Some(&row.message))? {
            Prepared::Deliver(pending) => pending,
            Prepared::Answer(answer) => {
                return Err(answer["reason"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| words::held_changed(language(host.snapshot))))
            }
            _ => return Err(words::held_changed(language(host.snapshot))),
        };
        row.stage = Stage::Starting;
        row.tries += 1;
        row.at_ms = now;
        self.held.put(row)?;
        self.fly_out(pending.message.call.as_deref(), &pending);
        Ok(HeldStep::Deliver(pending))
    }

    pub(crate) fn finish_redirect(
        &mut self,
        message: Message,
        language: Language,
    ) -> Result<Value> {
        let Some(mut row) = self.held.get(&message.id).cloned() else {
            return Ok(Value::Null);
        };
        let now = message.sent_at_ms;
        match message.state.as_str() {
            "started" => {
                let id = message.id.clone();
                self.tell(&message, Outcome::Sent, now);
                self.journal.again(message, &row.text);
                self.held.remove(&id);
            }
            "refused" => {
                row.stage = Stage::Parked;
                row.code = Some(reason::CANNOT_START.into());
                self.held.put(row)?;
                return Err(message
                    .reason
                    .unwrap_or_else(|| words::held_changed(language)));
            }
            _ => {
                row.stage = Stage::Unsure;
                row.code = Some(undelivered::MAY_HAVE_RUN.into());
                let mut message = message;
                if message.to.session_id.is_empty() {
                    message.to = row.message.to;
                }
                row.message = message;
                self.journal.again(row.message.clone(), &row.text);
                self.held.put(row)?;
            }
        }
        Ok(Value::Null)
    }
}
