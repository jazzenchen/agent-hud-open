//! Replies kept for a sender whose client takes no messages from Agent HUD
//! (Antigravity on its `agy` route, say): no reply can be delivered into its
//! session, so one to a message it sent asking for a reply (`pick_up`) is
//! kept here, words and all, for an hour after it came, and the sender reads
//! it with `get_replies` in a turn of its own (Open #221). Kept in memory
//! only: quitting Agent HUD drops them, and the sender asks again.
use super::*;

/// How long a kept reply stays after it came.
pub(crate) const KEPT_MS: i64 = 60 * 60_000;
/// How long a message with no reply yet is listed by a `get_replies` that
/// names none: a recipient may work for hours before it answers.
const LISTED_MS: i64 = 24 * 60 * 60_000;
/// The longest a `get_replies` call waits for a reply, in seconds: well
/// under the relay's and the MCP clients' own waits for a call.
pub const MOST_WAIT_S: u64 = 20;

/// What the sender of a message that asked for a reply is told to do.
const PICK_UP: &str = "This session takes no messages from Agent HUD, so a reply to this message is kept for you instead: call get_replies with this id to read it. A reply is kept for an hour after it comes.";
/// What the one who replied is told.
const KEPT: &str = "Kept for its sender, which takes no messages from Agent HUD, to read with get_replies within an hour.";

pub(crate) struct Reply {
    /// The message it answers; a follow-up's, the message followed up.
    parent: String,
    id: String,
    from: Party,
    text: String,
    sent_at_ms: i64,
    /// A `get_replies` gave it to its sender already: it is not given again
    /// unless the sender asks for it (`again`), so no reply is acted on twice.
    read: bool,
}

/// The replies kept, oldest first.
#[derive(Default)]
pub(crate) struct Kept(Vec<Reply>);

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
            reason: Some(KEPT.into()),
            code: None,
            turn: None,
            // No turn of the sender's begins with it: no answer is looked for.
            answered: true,
            replied_by: None,
            steered_into: None,
            steer_waits: false,
            call: self.calling.clone(),
            asked: false,
            ended_at_ms: None,
            checked: false,
            followed: false,
            follows: None,
            pick_up: false,
        };
        self.kept.0.push(Reply {
            parent: parent.follows.clone().unwrap_or_else(|| parent.id.clone()),
            id: id.clone(),
            from: sender.clone(),
            text: text.to_owned(),
            sent_at_ms: now,
            read: false,
        });
        self.journal.settle(&parent.id, &id);
        let answer = receipt(&message, false);
        self.journal.add(message, text);
        let from_left = same_session(&left, &caller.session_id);
        (self.fly)(flight(&sender, &parent.from, from_left, false, false));
        answer
    }

    /// `get_replies`: for each message `caller` sent that asked for a reply
    /// to be kept (the one named by `id`, else every one with a reply still
    /// kept, or with none yet and sent in the last day), how it stands:
    /// waiting, replied (with the words of the replies not given before),
    /// read (every reply was given before), expired, or refused. `again`
    /// gives the replies given before too.
    pub(crate) fn get_replies(
        &mut self,
        caller: Option<&Caller>,
        arguments: &Value,
        host: &Host<'_>,
        now: i64,
    ) -> Value {
        let Some(caller) = caller else {
            return refused(&words::no_caller(language(host.snapshot)));
        };
        self.drop_old_replies(now);
        let own = |message: &Message| {
            message.from.client == caller.client
                && same_session(&message.from.session_id, &caller.session_id)
        };
        let ids = match arguments["id"].as_str().filter(|id| !id.is_empty()) {
            Some(id) => match self.journal.find(id).filter(|message| own(message)) {
                Some(message) => vec![message.id.clone()],
                None => {
                    return json!({"messages": [], "reason": format!("This session sent no message with id {id} that Agent HUD still knows.")});
                }
            },
            None => self
                .journal
                .messages()
                .filter(|message| own(message) && message.pick_up && message.follows.is_none())
                .filter(|message| {
                    self.kept.0.iter().any(|reply| reply.parent == message.id)
                        || message.replied_by.is_none() && message.sent_at_ms >= now - LISTED_MS
                })
                .map(|message| message.id.clone())
                .collect(),
        };
        let again = arguments["again"] == true;
        let mut read = Vec::new();
        let rows = ids
            .iter()
            .filter_map(|id| self.journal.find(id))
            .map(|message| {
                let replies = self
                    .kept
                    .0
                    .iter()
                    .filter(|reply| reply.parent == message.id)
                    .collect::<Vec<_>>();
                let given = replies
                    .iter()
                    .copied()
                    .filter(|reply| again || !reply.read)
                    .collect::<Vec<_>>();
                read.extend(given.iter().map(|reply| reply.id.clone()));
                self.reply_row(message, &given, replies.len() - given.len())
            })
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
        json!({"messages": rows, "count": rows.len()})
    }

    /// `replies` are those given now; `before` were given to an earlier call.
    fn reply_row(&self, message: &Message, replies: &[&Reply], before: usize) -> Value {
        let mut row = json!({
            "id": message.id.as_str(),
            "to": {
                "client": message.to.client.as_str(),
                "sessionId": message.to.session_id.as_str(),
                "title": message.to.title.as_deref(),
            },
            "sentAtMs": message.sent_at_ms,
        });
        let state = if !message.pick_up {
            row["note"] =
                "A reply to this message comes into your session as a new turn; none is kept here."
                    .into();
            "notKept"
        } else if message.state == "held" {
            row["waitsForUser"] = true.into();
            "waiting"
        } else if message.never_went() {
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
            row["note"] = "Every reply kept for this message was given to you before. Pass again: true to read them again; a wait waits for a further reply.".into();
            "read"
        } else if message.replied_by.is_some() {
            row["note"] = "A reply came and was dropped: it is kept an hour, and none is kept once Agent HUD quits. Ask again if it still matters.".into();
            "expired"
        } else {
            row["note"] =
                "No reply yet. Call get_replies again later; do not send the message again.".into();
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
pub(crate) fn pick_up_receipt(message: &Message, answer: &mut Value) {
    if message.pick_up {
        answer["id"] = message.id.as_str().into();
        answer["replies"] = "pickUp".into();
        answer["note"] = PICK_UP.into();
    }
}

/// How long a `get_replies` call waits for a reply to come, when it asks to
/// wait: `wait` seconds, `MOST_WAIT_S` at most.
pub fn replies_wait(params: &Value) -> Option<std::time::Duration> {
    (params["name"] == "get_replies")
        .then(|| params["arguments"]["wait"].as_u64())
        .flatten()
        .filter(|wait| *wait > 0)
        .map(|wait| std::time::Duration::from_secs(wait.min(MOST_WAIT_S)))
}

/// Whether a `get_replies` answer has news, so a call that waits ends:
/// anything but waiting, or replies read before with nothing new.
pub fn replies_settled(answer: &Value) -> bool {
    answer["messages"].as_array().is_none_or(|rows| {
        rows.iter()
            .any(|row| !matches!(row["state"].as_str(), Some("waiting" | "read")))
    })
}
