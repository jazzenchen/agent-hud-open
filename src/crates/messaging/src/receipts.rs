//! What became of messages already handed over, read back each 5-second
//! look: a channel's receipt, or a reply seen in its recipient's
//! conversation. A confirmed reply settles the message it answers; one that
//! failed or expired lets that message be followed up.
use super::*;

impl Messaging {
    /// Reconcile replies before checking for missing ones.
    pub(crate) fn refresh_deliveries(&mut self, host: &Host<'_>, now: i64) -> bool {
        let mut changed = false;
        let mut confirmed_replies = Vec::new();
        let mut failed_replies = Vec::new();
        let mut failed_follow_ups = Vec::new();
        for message in self.journal.messages_mut() {
            if message.kind != Kind::Send {
                continue;
            }
            let checking_reply = message.awaiting_reply_delivery(now);
            let receipt = if Provider::parse(&message.to.client)
                .is_some_and(Provider::queues_in_channel)
                && (checking_reply || matches!(message.state.as_str(), "queued" | "taken"))
            {
                self.clients
                    .receipt(
                        provider(&message.to.client),
                        &message.to.session_id,
                        &message.request_id,
                    )
                    .ok()
                    .flatten()
            } else {
                None
            };
            if let Some(receipt) = receipt {
                let state = if checking_reply {
                    reply_delivery_state(&receipt)
                } else {
                    delivered(receipt.state)
                };
                if state != message.state {
                    message.state = state.into();
                    message.reason = receipt.reason.clone();
                    if matches!(state, "refused" | "expired") {
                        failed_follow_ups.extend(message.follows.iter().cloned());
                    }
                    changed = true;
                }
            }
            if !checking_reply {
                continue;
            }
            // A client's own queue may have no delivery receipt. Look for the
            // reply itself in the recipient's conversation.
            if message.awaiting_reply_delivery(now) {
                if let Some(turn) = transcript::received(host, message) {
                    message.state = "started".into();
                    message.reason = None;
                    message.turn = Some(turn);
                    changed = true;
                }
            }
            if matches!(message.state.as_str(), "started" | "steered") {
                confirmed_replies.push(message.id.clone());
            } else if matches!(message.state.as_str(), "refused" | "expired") {
                failed_replies.push(message.id.clone());
            }
        }
        for reply in confirmed_replies {
            if let Some(parent) = self
                .journal
                .find(&reply)
                .and_then(|message| self.journal.reply_target(message))
                .map(|parent| parent.id.clone())
            {
                self.settle(&parent, &reply);
            }
        }
        for reply in failed_replies {
            self.reopen_follow_up(&reply, now);
        }
        // Running checks have a synchronous steer outcome. Only queued
        // follow-ups can fail later when their channel receipt is refreshed.
        for parent in failed_follow_ups {
            self.retry_failed_follow_up(&parent, false);
        }
        changed
    }

    /// A reply that was waiting to reach its sender and then failed or
    /// expired. A queued reply can take up to an hour to expire, long after
    /// the follow-up window (`FOLLOW_UP_LATEST_MS`) of the message it
    /// answers has closed: without this, that message would be let go and
    /// its sender never hear back. Its clock is moved so the follow-up is
    /// due at once: the minute it normally waits is for a reply to arrive,
    /// and this one is known not to. A follow-up already sent is not sent
    /// twice (`followed`).
    fn reopen_follow_up(&mut self, reply: &str, now: i64) {
        let Some(parent) = self
            .journal
            .find(reply)
            .and_then(|message| self.journal.reply_target(message))
        else {
            return;
        };
        // A reply to a follow-up answers the message it follows up.
        let original = parent.follows.clone().unwrap_or_else(|| parent.id.clone());
        let due = now - ANSWER_WAIT_MS - 1;
        if let Some(message) = self.journal.messages_mut().find(|m| m.id == original) {
            if let Some(ended) = message.ended_at_ms.as_mut() {
                *ended = (*ended).max(due);
            }
        }
    }
}
