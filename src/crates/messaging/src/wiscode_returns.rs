//! An explicitly requested result goes to the original sender when
//! WisCode's native delivery journal confirms the exact completed task.
use super::*;

impl Messaging {
    pub(crate) fn plan_wiscode_answer(
        &mut self,
        host: &Host<'_>,
        now: i64,
        planned: &mut Vec<deliver::Pending>,
    ) -> bool {
        if !self.preferences.enabled {
            return false;
        }
        let pending = self
            .journal
            .messages()
            .filter(|message| {
                message.wiscode_return
                    && !message.answered
                    && message.to.client == "wiscode"
                    && matches!(message.state.as_str(), "queued" | "started" | "taken")
                    && (1_000..2 * 3_600_000).contains(&now.saturating_sub(message.sent_at_ms))
            })
            .collect::<Vec<_>>();
        if pending.is_empty() {
            return false;
        }
        // At most one native read in a maintenance pass. A task that cannot
        // yet be read won't keep other ready replies from their turn.
        let message = pending[(now.div_euclid(5_000) as usize) % pending.len()].clone();
        let reply_id = format!("wiscode-return-{}", message.id);
        if let Some(record) = self.journal.find(&reply_id) {
            let reason = record.reason.clone();
            return self.finish_wiscode_return(&message.id, reason);
        }
        let Ok(Some(reply)) = self
            .clients
            .wiscode_answer(&message.to.session_id, &message.request_id)
        else {
            return false;
        };
        // The native response is from the exact session in the original
        // delivery. send resolves reply_to to that original sender.
        let caller = Caller {
            client: message.to.client.clone(),
            session_id: message.to.session_id.clone(),
            turn_id: None,
        };
        let extras = self.live_extras(host);
        self.sync_targets(host, &extras);
        match self.send(
            &caller,
            send::Origin::WisCodeReply(reply_id),
            &json!({"text": reply, "reply_to": message.id}),
            host,
            &extras,
            now,
        ) {
            Ok(deliver::Prepared::Deliver(pending)) => {
                self.fly_out(None, &pending);
                planned.push(*pending);
                false
            }
            Ok(deliver::Prepared::Wait) => false,
            Ok(deliver::Prepared::Answer(result)) => self
                .finish_wiscode_return(&message.id, result["reason"].as_str().map(str::to_owned)),
            Err(reason) => self.finish_wiscode_return(&message.id, Some(reason)),
        }
    }

    fn finish_wiscode_return(&mut self, id: &str, reason: Option<String>) -> bool {
        let Some(message) = self.journal.messages_mut().find(|message| message.id == id) else {
            return false;
        };
        message.answered = true;
        if let Some(reason) = reason {
            message.reason = Some(reason);
        }
        true
    }
}
