//! Replies kept for a sender whose client takes no messages from Agent HUD
//! (Antigravity on its `agy` route, say): no reply can be delivered into its
//! session, so one to a message it sent asking for a reply (`pick_up`) is
//! kept here, words and all, for an hour after it came, and the sender reads
//! it with `get_message` in a turn of its own (Open #221). Kept in memory
//! only: quitting Agent HUD drops them, and the sender asks again.
use super::*;

/// How long a kept reply stays after it came.
pub(crate) const KEPT_MS: i64 = 60 * 60_000;
/// The longest a `get_message` call waits for a reply, in seconds: well
/// under the relay's and the MCP clients' own waits for a call.
pub const MOST_WAIT_S: u64 = 20;

pub(crate) struct Reply {
    /// The message it answers; a follow-up's, the message followed up.
    parent: String,
    id: String,
    from: Party,
    text: String,
    /// Exact labelled push. Only the recipient reading the body can claim
    /// this once, while the reply is still in memory.
    queued: Option<Box<SendRequest>>,
    sent_at_ms: i64,
    /// A `get_message` gave it to its sender already: it is not given again
    /// unless the sender asks for it (`again`), so no reply is acted on twice.
    read: bool,
}

/// The replies kept, oldest first.
#[derive(Default)]
pub(crate) struct Kept(Vec<Reply>);

impl Kept {
    /// Only explicit replies are readable. Like pickup replies, pushed replies
    /// can be checked by the original sender for one hour, in memory only.
    pub(super) fn remember(
        &mut self,
        parent: &Message,
        reply: &Message,
        text: &str,
        queued: Option<Box<SendRequest>>,
    ) {
        self.0.push(Reply {
            parent: parent.follows.clone().unwrap_or_else(|| parent.id.clone()),
            id: reply.id.clone(),
            from: reply.from.clone(),
            text: text.to_owned(),
            queued,
            sent_at_ms: reply.sent_at_ms,
            read: false,
        });
    }

    pub(super) fn text(&self, id: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|reply| reply.id == id)
            .map(|reply| reply.text.as_str())
    }

    pub(super) fn claim_push(&mut self, id: &str, text: &str) -> Option<Box<SendRequest>> {
        self.0
            .iter_mut()
            .find(|reply| reply.id == id && reply.text == text)?
            .queued
            .take()
    }
}

impl Messaging {
    /// Keeps `text`, a reply from `caller` to `parent`, for the parent's
    /// sender. Its record goes in the journal as any message's does, and it
    /// settles the parent; no pass limit holds it, since it starts no turn.
    pub(crate) fn keep_reply(
        &mut self,
        caller: &Caller,
        parent: &Message,
        text: &str,
        (host, extras): (&Host<'_>, &[Value]),
        now: i64,
    ) -> Value {
        self.drop_old_replies(now);
        let (chain, count) = self.next_pass(caller, host, Some(parent));
        let left = chain
            .as_deref()
            .map(|chain| self.left_of(chain, &caller.session_id))
            .unwrap_or_else(|| caller.session_id.clone());
        let sender = party_any(host.snapshot, extras, &caller.client, &caller.session_id);
        let id = message_id();
        let message = Message {
            id: id.clone(),
            kind: Kind::Send,
            chain: chain.unwrap_or_else(|| id.clone()),
            count,
            from: sender.clone(),
            to: parent.from.clone(),
            form: PromptForm::Labelled,
            reply_to: Some(parent.id.clone()),
            request_id: id.clone(),
            sent_at_ms: now,
            cursor: None,
            fingerprint: transcript::fingerprint(text),
            state: "kept".into(),
            reason: Some(words::reply_kept(language(host.snapshot))),
            code: None,
            turn: None,
            // No turn of the sender's begins with it: no answer is looked for.
            answered: true,
            replied_by: None,
            steered_into: None,
            call: self.calling.clone(),
            asked: false,
            ended_at_ms: None,
            reply_timeout_handled: false,
            checked: false,
            followed: false,
            follows: None,
            pick_up: false,
        };
        self.kept.remember(parent, &message, text, None);
        self.journal.settle(&parent.id, &id);
        let answer = receipt(&message, false, language(host.snapshot));
        self.journal.add(message, text);
        let from_left = same_session(&left, &caller.session_id);
        (self.fly)(flight(&sender, &parent.from, from_left, false, false));
        answer
    }

    /// Only the original sender can collect a kept reply. Follow-ups
    /// point at the same mailbox as the message they followed.
    pub(super) fn pick_up(&mut self, message: &Message, again: bool, snapshot: &Value) -> Value {
        let parent = message.follows.as_ref().unwrap_or(&message.id);
        let mut before = 0;
        let given = self
            .kept
            .0
            .iter()
            .filter(|reply| reply.parent == *parent)
            .filter(|reply| {
                if !again && reply.read {
                    before += 1;
                    return false;
                }
                true
            })
            .collect::<Vec<_>>();
        let row = self.reply_row(message, &given, before, snapshot);
        let read = given
            .iter()
            .map(|reply| reply.id.clone())
            .collect::<Vec<_>>();
        // Given once, a reply is read: the next call leaves it out, and its
        // record says its sender took it. It stays for `again` until its hour
        // is over.
        for reply in self
            .kept
            .0
            .iter_mut()
            .filter(|reply| read.contains(&reply.id))
        {
            reply.read = true;
        }
        for id in read {
            if self
                .journal
                .find(&id)
                .is_some_and(|reply| reply.state == "kept")
            {
                self.journal.mark(&id, "taken", None, None);
            }
        }
        row
    }

    /// `replies` are those given now; `before` were given to an earlier call.
    fn reply_row(
        &self,
        message: &Message,
        replies: &[&Reply],
        before: usize,
        snapshot: &Value,
    ) -> Value {
        let language = language(snapshot);
        let mut row = json!({});
        let state = if message.state == "held" {
            row["waitsForUser"] = true.into();
            "waiting"
        } else if message.never_went() || message.state == "expired" {
            row["reason"] = message.reason.as_deref().into();
            "refused"
        } else if !replies.is_empty() {
            row["replies"] = replies
                .iter()
                .map(|reply| {
                    json!({
                        "id": reply.id.as_str(),
                        "from": {
                            "client": reply.from.client.as_str(),
                            "sessionId": reply.from.session_id.as_str(),
                            "title": reply.from.title.as_deref(),
                        },
                        "text": reply.text.as_str(),
                        "sentAtMs": reply.sent_at_ms,
                    })
                })
                .collect();
            if before > 0 {
                row["readBefore"] = before.into();
            }
            "replied"
        } else if before > 0 {
            row["readBefore"] = before.into();
            row["note"] = words::replies_read(language).into();
            "read"
        } else if message.replied_by.is_some() {
            row["note"] = words::reply_expired(language).into();
            "expired"
        } else if message.ended_at_ms.is_some() {
            "endedWithoutReply"
        } else {
            row["note"] = words::no_reply_yet(language).into();
            if let Some(why) = sent::held_by_codex(message, snapshot, language) {
                row["reason"] = why.into();
            }
            "waiting"
        };
        row["state"] = state.into();
        row
    }

    /// Forgets replies kept longer than an hour; one never read is marked
    /// expired in the journal.
    pub(crate) fn drop_old_replies(&mut self, now: i64) {
        let (old, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.kept.0)
            .into_iter()
            .partition(|reply| reply.sent_at_ms < now - KEPT_MS);
        self.kept.0 = kept;
        for reply in old {
            if self
                .journal
                .find(&reply.id)
                .is_some_and(|kept| kept.state == "kept")
            {
                self.journal.mark(&reply.id, "expired", None, None);
            }
        }
    }
}

/// What a sending call's receipt adds for a message whose reply is kept.
pub(crate) fn pick_up_receipt(message: &Message, answer: &mut Value, language: Language) {
    if message.pick_up {
        answer["replies"] = "pickUp".into();
        answer["note"] = words::pick_up(language).into();
    }
}

/// How long a `get_message` call waits for a reply to come, when it asks to
/// wait: `wait` seconds, `MOST_WAIT_S` at most.
pub fn replies_wait(params: &Value) -> Option<std::time::Duration> {
    (params["name"] == "get_message")
        .then(|| params["arguments"]["wait"].as_u64())
        .flatten()
        .filter(|wait| *wait > 0)
        .map(|wait| std::time::Duration::from_secs(wait.min(MOST_WAIT_S)))
}

/// Whether a `get_message` answer has news, so a call that waits ends:
/// anything but waiting, or replies read before with nothing new.
pub fn replies_settled(answer: &Value) -> bool {
    !matches!(answer["reply"]["state"].as_str(), Some("waiting" | "read"))
}
