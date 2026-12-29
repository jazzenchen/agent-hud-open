//! What was sent, for the call whose own answer was lost (the relay timed out)
//! and that must know whether the words went and where: `list_sent_messages`,
//! newest first and only the caller's own, and the relay's `call_result`.
use super::*;

/// How many rows a call gets when it names no limit, and the most it may ask
/// for.
const DEFAULT_LIMIT: u64 = 20;
const MAX_LIMIT: u64 = 100;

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

    pub(crate) fn sent(
        &self,
        caller: Option<&Caller>,
        arguments: &Value,
        host: &Host<'_>,
    ) -> Value {
        let Some(caller) = caller else {
            return refused(&words::no_caller(language(host.snapshot)));
        };
        let limit = arguments["limit"]
            .as_u64()
            .unwrap_or(DEFAULT_LIMIT)
            .clamp(1, MAX_LIMIT) as usize;
        let since = arguments["since"].as_i64();
        // Newest first by the time each was sent; equal times keep the
        // newest record first, as the journal writes them in order.
        let mut messages = self
            .journal
            .messages()
            .rev()
            .filter(|message| {
                message.from.client == caller.client
                    && same_session(&message.from.session_id, &caller.session_id)
            })
            .filter(|message| since.is_none_or(|since| message.sent_at_ms >= since))
            .collect::<Vec<_>>();
        messages.sort_by_key(|message| std::cmp::Reverse(message.sent_at_ms));
        messages.truncate(limit);
        let language = language(host.snapshot);
        let rows = messages
            .into_iter()
            .map(|message| {
                let progress =
                    Provider::parse(&message.to.client).and_then(|provider| match message.kind {
                        Kind::Start => self.starts.start_progress(provider, &message.request_id),
                        Kind::Send => self.clients.send_progress(
                            provider,
                            &message.to.session_id,
                            &message.request_id,
                        ),
                    });
                let confirmed = progress
                    .as_ref()
                    .is_some_and(|p| p["turnId"].is_string() || p["endedAtMs"].is_number());
                let reason = if confirmed
                    || progress
                        .as_ref()
                        .is_some_and(|p| p["wakeRequested"] == true)
                {
                    None
                } else {
                    held_by_codex(message, host.snapshot, language)
                        .or_else(|| message.reason.clone())
                };
                let state = match message.state.as_str() {
                    "queued" | "taken" | "uncertain" if confirmed => "started",
                    state => state,
                };
                let mut row = json!({
                    "id": message.id.as_str(),
                    "kind": message.kind,
                    "to": {
                        "client": message.to.client.as_str(),
                        "sessionId": message.to.session_id.as_str(),
                        "title": message.to.title.as_deref(),
                    },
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
                if message.to.client == "gemini" && !message.stands_still() {
                    if let Some(found) = transcript::answer(host, message).filter(|f| f.done) {
                        let ended = found.ended_at.as_ref().and_then(Value::as_str).map(transcript::at);
                        row["execution"] = json!({
                            "state": if found.answer.is_some() { "completed" } else { "interrupted" },
                            "turnId": found.turn.id, "endedAtMs": ended, "wakeRequested": false
                        });
                        if let Some(answer) = found.answer {
                            row["answer"] = Value::String(answer);
                        }
                    }
                }
                row
            })
            .collect::<Vec<_>>();
        json!({"messages": rows, "count": rows.len(), "kept": "messages are kept for a week"})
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
