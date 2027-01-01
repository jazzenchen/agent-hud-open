//! Per-session history and the relay's call recovery. The journal stores no bodies.
use super::*;

fn direction(message: &Message, caller: &Caller) -> Option<&'static str> {
    let own = |party: &Party| {
        !party.session_id.is_empty()
            && same_identity(
                (&party.client, &party.session_id),
                (&caller.client, &caller.session_id),
            )
    };
    if own(&message.from) {
        Some("sent")
    } else if own(&message.to) && message.form == PromptForm::Labelled && !message.never_went() {
        Some("received")
    } else {
        None
    }
}

impl Messaging {
    /// What became of the relay's sending call `call`, asked when its answer
    /// never reached the relay. Asked while the call is still delivered, it
    /// waits for it (`begin`). `found` with the answer the call
    /// gave when it sent a message; else nothing was sent, and nothing will
    /// be: a call that has not begun yet is refused when it does.
    pub(crate) fn call_result(&mut self, call: &str) -> Value {
        if let Some(message) = self.journal.by_call(call) {
            // No snapshot is at hand: the app's language.
            let language = agent_hud_core::l10n::current();
            let answer = receipt(message, self.waits(message), language);
            return json!({"found": true, "result": handed(answer)});
        }
        if !self.given_up.iter().any(|given_up| given_up == call) {
            if self.given_up.len() >= GIVEN_UP_KEPT {
                self.given_up.pop_front();
            }
            self.given_up.push_back(call.to_owned());
        }
        json!({"found": false})
    }

    pub(super) fn list_messages(
        &self,
        caller: &Caller,
        args: &Value,
        host: &Host<'_>,
    ) -> Result<Value> {
        let filter = args["direction"].as_str().unwrap_or("all");
        if !matches!(filter, "sent" | "received" | "all") {
            return Err("direction must be sent, received or all".into());
        }
        let limit = args["limit"].as_u64().unwrap_or(20).clamp(1, 100) as usize;
        let offset = args["offset"].as_u64().unwrap_or(0) as usize;
        let since = args["since"].as_i64();
        let mut messages = self
            .journal
            .messages()
            .rev()
            .filter(|message| since.is_none_or(|since| message.sent_at_ms >= since))
            .filter_map(|message| direction(message, caller).map(|d| (message, d)))
            .filter(|(_, d)| filter == "all" || *d == filter)
            .collect::<Vec<_>>();
        messages.sort_by_key(|(message, _)| std::cmp::Reverse(message.sent_at_ms));
        let next = offset.saturating_add(limit);
        let rows = messages
            .iter()
            .skip(offset)
            .take(limit)
            .map(|(message, dir)| self.message_row(message, dir, host, false))
            .collect::<Vec<_>>();
        Ok(
            json!({"messages":rows,"count":rows.len(),"nextOffset":(next<messages.len()).then_some(next)}),
        )
    }

    pub(super) fn get_message(
        &mut self,
        caller: &Caller,
        args: &Value,
        host: &Host<'_>,
        now: i64,
    ) -> Result<Value> {
        let id = args["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or("id is required")?;
        self.drop_old_replies(now);
        let Some((message, dir)) = self
            .journal
            .find(id)
            .and_then(|m| direction(m, caller).map(|d| (m, d)))
        else {
            return Ok(refused_as(
                "unknownMessage",
                &words::no_such_sent(language(host.snapshot), id),
            ));
        };
        // An external coordinator is granted its own receipts and explicit
        // pickup replies, not transcript-derived answers or received messages.
        if caller.client == "external-coordinator" {
            if dir != "sent" || message.from.session_id != caller.session_id {
                return Ok(refused_as(
                    "unknownMessage",
                    &words::no_such_sent(language(host.snapshot), id),
                ));
            }
            let mut row = self.message_row(message, dir, host, false);
            if message.pick_up {
                let message = message.clone();
                row["reply"] = self.pick_up(&message, args["again"] == true, host.snapshot);
            }
            return Ok(row);
        }
        let mut row = self.message_row(message, dir, host, true);
        if dir == "sent" && message.pick_up {
            let message = message.clone();
            row["reply"] = self.pick_up(&message, args["again"] == true, host.snapshot);
        }
        Ok(row)
    }

    pub(super) fn message_progress(&self, message: &Message) -> Option<Value> {
        Provider::parse(&message.to.client)
            .filter(|_| {
                !message.never_went() && !matches!(message.state.as_str(), "kept" | "expired")
            })
            .and_then(|provider| match message.kind {
                Kind::Start => self.starts.start_progress(provider, &message.request_id),
                Kind::Send => self.clients.send_progress(
                    provider,
                    &message.to.session_id,
                    &message.request_id,
                ),
            })
    }

    fn message_row(
        &self,
        message: &Message,
        direction: &str,
        host: &Host<'_>,
        detail: bool,
    ) -> Value {
        let language = language(host.snapshot);
        let progress = self.message_progress(message);
        let confirmed = message.turn.is_some()
            || progress
                .as_ref()
                .is_some_and(|p| p["turnId"].is_string() || p["endedAtMs"].is_number());
        let reason = if confirmed
            || progress
                .as_ref()
                .is_some_and(|p| p["wakeRequested"] == true)
        {
            None
        } else {
            held_by_codex(message, host.snapshot, language).or_else(|| message.reason.clone())
        };
        let state = match message.state.as_str() {
            "queued" | "taken" | "uncertain" if confirmed => "started",
            state => state,
        };
        let mut row = json!({
            "id": message.id.as_str(),
            "kind": message.kind,
            "direction": direction,
            "from": message.from,
            "to": message.to,
            "repliedBy":message.replied_by,
            "replyMode":if message.pick_up { "pickUp" } else { "push" },
            "code":if confirmed { None } else { message.code.as_deref() },
            "state": state,
            "execution": progress,
            "sentAtMs": message.sent_at_ms,
            "repliedAtMs": message.replied_by.as_deref()
                .and_then(|id| self.journal.find(id))
                .map(|reply| reply.sent_at_ms),
            "replyTo": message.reply_to.as_deref(),
            // Agent HUD's follow-up on the sender's behalf, and the
            // message it follows up.
            "follows": message.follows.as_deref(),
            "pass": message.count,
            "reason": reason,
            "waitsForUser": self.waits(message),
        });
        if detail && direction == "sent" && message.to.client == "gemini" && !message.stands_still()
        {
            if let Some(found) = transcript::answer(host, message).filter(|f| f.done) {
                let ended = found
                    .ended_at
                    .as_ref()
                    .and_then(Value::as_str)
                    .map(transcript::at);
                row["execution"] = json!({
                    "state": if found.answer.is_some() { "completed" } else { "interrupted" },
                    "turnId": found.turn.id, "endedAtMs": ended, "wakeRequested": false
                });
                if let Some(answer) = found.answer {
                    row["answer"] = Value::String(answer);
                }
            }
        }
        if message.ended_at_ms.is_some() && row["execution"]["endedAtMs"].is_null()
            || row["execution"].is_null() && message.turn.is_some()
        {
            row["execution"] = json!({"state":if message.ended_at_ms.is_some() {"ended"} else {"started"},
                "endedAtMs":message.ended_at_ms,"turnId":message.turn.as_ref().and_then(|t|t.id.as_deref())});
        }
        row["delivered"] = delivery_confirmed(state);
        if detail
            && direction == "received"
            && message.reply_to.is_some()
            && message.state != "kept"
        {
            if let Some(text) = self.kept.text(&message.id) {
                row["text"] = json!(text);
            }
        }
        if detail && !(direction == "sent" && message.pick_up) {
            let reply = message
                .replied_by
                .as_deref()
                .and_then(|id| self.journal.find(id));
            row["reply"] = match reply {
                Some(reply) => {
                    let mut info = json!({"state":"replied", "id":reply.id,"delivery":reply.state,"sentAtMs":reply.sent_at_ms});
                    if direction == "sent" && !reply.never_went() {
                        if let Some(text) = self.kept.text(&reply.id) {
                            info["text"] = json!(text);
                        }
                    }
                    info
                }
                None if message.never_went() || message.state == "expired" => {
                    json!({"state":"unavailable"})
                }
                None if message.asked && row["execution"]["endedAtMs"].is_number() => {
                    json!({"state":"endedWithoutReply"})
                }
                None if message.asked => json!({"state":"waiting"}),
                None => json!({"state":"notRequested"}),
            };
        }
        row
    }
}

/// Why `message` still waits, where its Codex session's last turn was
/// stopped: the stop may have come after the sending call was answered.
pub(crate) fn held_by_codex(
    message: &Message,
    snapshot: &Value,
    language: Language,
) -> Option<String> {
    find_in(snapshot, &message.to.client, &message.to.session_id)
        .filter(|session| message.held_by_codex(session))
        .map(|_| words::codex_queue_held(language, message.held_in()))
}
