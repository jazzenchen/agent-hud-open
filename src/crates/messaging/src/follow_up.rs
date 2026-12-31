//! Following up a message that asked for a reply, on the sender's behalf, so
//! a sender never waits on a recipient that finished without answering.
//! Twice at most for each message, and neither is a pass of its own:
//! - while the message's own turn still runs `RUNNING_CHECK_MS` after it was
//!   sent, a short check steered into that turn (the clients that take a
//!   steer, `Abilities::steer`), saying the sender waits for a reply;
//! - a minute after its own turn ended with no reply, a follow-up queued as
//!   the recipient's next turn, asking for that reply now. Only while that
//!   end is recent (`FOLLOW_UP_LATEST_MS`): one that ended longer ago, as
//!   while messages were off or the app was closed, or whose client the user
//!   turned off, is let go, not sent late.
//!
//! Both are labelled as Agent HUD's, name the message they follow up, and ask
//! for the reply with `reply_to` that message, so the reply settles it.
use super::*;

/// How long the message's own turn runs before Agent HUD steers a check in.
pub(crate) const RUNNING_CHECK_MS: i64 = 10 * 60_000;
/// How long after the message's own turn ended a follow-up may still go:
/// five minutes past the minute it waits for the reply.
pub(crate) const FOLLOW_UP_LATEST_MS: i64 = ANSWER_WAIT_MS + 5 * 60_000;

impl Messaging {
    /// Plans the checks and follow-ups now due, each to be delivered with
    /// the lock let go (`Pending`). A message is marked checked or followed
    /// here, so the next look plans it no second time; one whose recipient
    /// still takes a delivery waits for the next look. True when the journal
    /// changed.
    pub(crate) fn follow_ups(
        &mut self,
        host: &Host<'_>,
        now: i64,
        planned: &mut Vec<deliver::Pending>,
    ) -> bool {
        if !self.preferences.enabled {
            return false;
        }
        let mut due = Vec::new();
        let mut let_go = Vec::new();
        for message in self.journal.messages() {
            if !message.asked || message.follows.is_some() || message.replied_by.is_some() {
                continue;
            }
            // A reply is followed up like any message once it asked (sent
            // with `require_reply`); one that did not ask is skipped above,
            // so two agents still do not answer each other without end.
            let owed = !message.to.session_id.is_empty()
                && !message.stands_still()
                && self.allows(&message.to.client)
                && (message.pick_up
                    || self.takes_replies(&message.from.client, &message.from.session_id));
            if message.follow_up_due() {
                let waited = now - message.ended_at_ms.unwrap_or(now);
                if !owed
                    || waited > FOLLOW_UP_LATEST_MS
                    || self.codex_interrupted(host, message, waited > ANSWER_WAIT_MS)
                {
                    let_go.push((message.id.clone(), owed));
                } else if waited > ANSWER_WAIT_MS {
                    due.push((message.id.clone(), false));
                }
            } else if owed
                && !message.checked
                && !message.answered
                && message.ended_at_ms.is_none()
                && message.steered_into.is_none()
                && now - message.sent_at_ms >= RUNNING_CHECK_MS
                && self.own_turn_runs(host, message)
            {
                due.push((message.id.clone(), true));
            }
        }
        // Owed no more: marked followed, so nothing waits on it.
        for (id, owed) in &let_go {
            if let Some(kept) = self.journal.messages_mut().find(|m| &m.id == id) {
                kept.followed = true;
                // Missing the recipient's short follow-up window does not
                // cancel the sender's separate one-hour reminder.
                if !owed {
                    kept.reply_timeout_handled = true;
                }
            }
        }
        let mut changed = !let_go.is_empty();
        for (id, steer) in due {
            let Some(message) = self.journal.find(&id).cloned() else {
                continue;
            };
            if self.delivering_to(&message.to.client, &message.to.session_id) {
                continue;
            }
            let follow_up = self.follow_up(host, &message, steer, now);
            if let Some(kept) = self.journal.messages_mut().find(|m| m.id == id) {
                if steer {
                    kept.checked = true;
                } else {
                    kept.followed = true;
                }
            }
            self.fly_out(None, &follow_up);
            planned.push(follow_up);
            changed = true;
        }
        changed
    }

    /// A stop must not wake the recipient again a minute later. Remember a
    /// matching live outcome immediately. Before sending, also check the
    /// request's receipt in case the snapshot has moved on to another turn.
    fn codex_interrupted(&self, host: &Host<'_>, message: &Message, due: bool) -> bool {
        if message.to.client != "codex" {
            return false;
        }
        let Some(id) = message
            .turn
            .as_ref()
            .and_then(|t| t.id.as_deref())
            .filter(|id| !id.is_empty())
        else {
            return false;
        };
        let stopped = find_in(host.snapshot, "codex", &message.to.session_id).is_some_and(|s| {
            let live = &s["liveFacts"];
            live["turnId"] == id && live["outcome"] == "interrupted"
        });
        stopped
            || (due
                && self
                    .message_progress(message)
                    .is_some_and(|p| p["turnId"] == id && p["state"] == "interrupted"))
    }

    /// Whether messages go into this client's sessions: the user lets them,
    /// and Agent HUD has not closed them.
    fn allows(&self, client: &str) -> bool {
        match client {
            _ if self
                .closed(client, Use::Messages, By::Agent, Language::En)
                .is_some() =>
            {
                false
            }
            "claude" => self.preferences.claude,
            "deepseek" => self.preferences.deepseek,
            _ => true,
        }
    }

    /// Whether the recipient takes a steer now, as `list_sessions` says
    /// (`steerable`), and is running the message's own turn, not waiting on
    /// an approval or a question.
    fn own_turn_runs(&self, host: &Host<'_>, message: &Message) -> bool {
        let Some(session) = find_in(host.snapshot, &message.to.client, &message.to.session_id)
        else {
            return false;
        };
        if session["state"] != "running" {
            return false;
        }
        let (client, id) = (&message.to.client, &message.to.session_id);
        if !self
            .steerable(client, id, session, &self.loaded(), language(host.snapshot))
            .0
        {
            return false;
        }
        let live = &session["liveFacts"];
        if live["delivered"].as_str() == Some(message.id.as_str())
            || live["prompt"]
                .as_str()
                .is_some_and(|prompt| transcript::is_words(prompt, message))
        {
            return true;
        }
        // Read the conversation only for a turn that began after the send,
        // which a queued message's own turn did: an older one is not it.
        let began = live["turnStartedAt"]
            .as_str()
            .map(transcript::at)
            .unwrap_or(0);
        began >= message.sent_at_ms - transcript::SLACK_MS
            && transcript::answer(host, message).is_some_and(|found| !found.done)
    }

    /// The check (`steer`) or the follow-up for `message`, to deliver, and
    /// the journal's record of it: the message's chain and pass, as it is no
    /// pass of its own, and settled from the start, as no answer to it is
    /// waited for but the reply to the message it follows up.
    fn follow_up(
        &self,
        host: &Host<'_>,
        message: &Message,
        steer: bool,
        now: i64,
    ) -> deliver::Pending {
        let language = language(host.snapshot);
        let id = message_id();
        let client = message.to.client.as_str();
        let delivered = words::follow_up(language, client, &id, &message.id, steer);
        let request = SendRequest {
            provider: provider(client),
            session_id: message.to.session_id.clone(),
            request_id: id.clone(),
            text: delivered.clone(),
            form: PromptForm::Labelled,
            operation: if steer {
                Operation::Steer
            } else {
                Operation::Enqueue
            },
            expected_turn_id: None,
            model: None,
            images: Vec::new(),
            permission: None,
            reasoning_effort: None,
        };
        let record = Message {
            id: id.clone(),
            kind: Kind::Send,
            chain: message.chain.clone(),
            count: message.count,
            from: message.from.clone(),
            to: message.to.clone(),
            form: PromptForm::Labelled,
            reply_to: None,
            request_id: id,
            sent_at_ms: now,
            cursor: None,
            fingerprint: transcript::fingerprint(&delivered),
            state: "queued".into(),
            reason: None,
            code: None,
            turn: None,
            answered: true,
            replied_by: None,
            steered_into: None,
            call: None,
            asked: false,
            ended_at_ms: None,
            reply_timeout_handled: false,
            checked: false,
            followed: false,
            follows: Some(message.id.clone()),
            pick_up: message.pick_up,
        };
        deliver::Pending {
            work: deliver::Work::Send {
                clients: self.clients.clone(),
                request,
                fallback: None,
                replaces: Default::default(),
            },
            message: record,
            text: delivered,
            surface: agent_hud_core::naming::surfaces::Surface::new(
                agent_hud_core::naming::surfaces::Category::Mcp,
                &message.from.client,
            ),
            language,
            settles: None,
            plane: None,
            draft: None,
            again: false,
            stopped: false,
        }
    }
}
