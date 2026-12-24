//! The look every 5 seconds: what became of the messages that still wait.
use super::*;

impl Messaging {
    /// Captures each waiting Claude Code or DeepSeek Harness message's state
    /// while the plugin's file still says it (its files go a minute after
    /// they are taken), and forgets messages older than a week.
    /// Whether any message still waits for something maintenance does: its
    /// delivery to be captured, its answer to be thrown back, or its session
    /// to be opened for it.
    pub fn waiting(&self) -> bool {
        self.journal.pending() || self.holding() || self.wakeable().next().is_some()
    }
    /// The 5-second look under the lock; the checks and follow-ups it plans
    /// are delivered with the lock let go, then `finish`ed.
    pub fn plan_maintenance(&mut self, host: &Host<'_>, now: i64) -> Vec<Pending> {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        let clients = self.clients.clone();
        let mut planned = Vec::new();
        // Until a call names the sessions, as after the app opens, none reads
        // loaded: a waiting message would seem stuck.
        if self.holding() || self.rejoining(now) {
            clients.add_targets(sessions_targets(host.snapshot));
        }
        // While agent messages are off, only what the person has goes on.
        if !self.preferences.enabled {
            let held_changed = self.look_at_held(host, now);
            if self.reply_timeouts(now) || held_changed {
                self.journal.save();
            }
            self.plan_told(host, now, &mut planned);
            return planned;
        }
        let mut changed = self.journal.prune(now);
        // A regular Chat can answer without a connector. Only a requested answer
        // goes back, through the same checked reply_to route as a tool reply.
        let mut replies = Vec::new();
        for m in self.journal.messages_mut().filter(|m| {
            m.to.client == "gemini"
                && !m.answered
                && !m.stands_still()
                && m.replied_by.is_none()
                && !m.to.session_id.is_empty()
        }) {
            let Some(found) = transcript::answer(host, m).filter(|f| f.done) else {
                continue;
            };
            m.turn = Some(found.turn);
            m.answered = true;
            m.followed = true;
            changed = true;
            if m.asked && now - m.sent_at_ms < 120_000 {
                if let Some(text) = found.answer {
                    replies.push((
                        Caller {
                            client: m.to.client.clone(),
                            session_id: m.to.session_id.clone(),
                            turn_id: None,
                        },
                        json!({"reply_to":m.id,"text":text}),
                    ));
                }
            }
        }
        for (caller, args) in replies {
            if let Ok(Prepared::Deliver(pending)) = self.send(&caller, None, &args, host, &[], now)
            {
                planned.push(*pending);
            }
        }
        changed |= self.fly_answers(host, now);
        changed |= self.follow_ups(host, now, &mut planned);
        for message in self.journal.messages_mut() {
            if !message.capture_due() {
                continue;
            }
            if let Ok(Some(receipt)) = clients.receipt(
                provider(&message.to.client),
                &message.to.session_id,
                &message.request_id,
            ) {
                let state = delivered(receipt.state).to_owned();
                if state != message.state {
                    message.state = state;
                    // Claude Code takes a steer in once the tool calls under
                    // way are done: only now is the turn it went into known.
                    if receipt.state == DeliveryState::Steered {
                        message.steered_into = receipt.turn_id.clone();
                    }
                    message.reason = receipt.reason.clone();
                    message.code = delivery::undelivered::code(&receipt).map(str::to_owned);
                    changed = true;
                }
            }
        }
        changed |= self.note_hook_failures();
        changed |= self.look_at_held(host, now);
        changed |= self.reply_timeouts(now);
        if changed {
            self.journal.save();
        }
        self.plan_rejoins(host, now, &mut planned);
        self.plan_told(host, now, &mut planned);
        self.plan_wakes(host, now, &mut planned);
        planned
    }
}
