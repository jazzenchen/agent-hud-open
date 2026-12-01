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
        self.journal.pending() || self.wakeable().next().is_some()
    }
    /// The 5-second look under the lock; the checks and follow-ups it plans
    /// are delivered with the lock let go, then `finish`ed.
    pub fn plan_maintenance(&mut self, host: &Host<'_>, now: i64) -> Vec<Pending> {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        let clients = self.clients.clone();
        let mut planned = Vec::new();
        let mut changed = self.journal.prune(now);
        changed |= self.fly_answers(host, now);
        changed |= self.follow_ups(host, now, &mut planned);
        for message in self.journal.messages_mut() {
            if message.kind != Kind::Send
                || !Provider::parse(&message.to.client).is_some_and(Provider::queues_in_channel)
                || !matches!(message.state.as_str(), "queued" | "taken")
            {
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
                    message.reason = receipt.reason.clone();
                    message.code = delivery::undelivered::code(&receipt).map(str::to_owned);
                    changed = true;
                }
            }
        }
        changed |= self.note_hook_failures();
        if changed {
            self.journal.save();
        }
        self.plan_wakes(host, now, &mut planned);
        planned
    }
}
