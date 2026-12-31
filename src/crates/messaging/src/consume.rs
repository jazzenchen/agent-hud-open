//! A pushed reply can arrive before the turn that asked for it has ended.
//! When that turn reads the body itself, don't run the queued copy as a
//! second turn. A listing, a status-only answer or a different session's read
//! never claims the push.
use super::*;

impl Messaging {
    pub(super) fn prepare_read(&mut self, caller: &Caller, row: Value) -> Prepared {
        match self.claim_read(caller, &row) {
            Some(request) => Prepared::Consume(row, request),
            None => Prepared::Answer(row),
        }
    }

    fn claim_read(&mut self, caller: &Caller, row: &Value) -> Option<Box<SendRequest>> {
        if caller.client != "codex" || row["replyMode"] != "push" {
            return None;
        }
        // Only get_message includes the body, either with the original
        // outgoing message or on the incoming reply itself.
        let shown = match row["direction"].as_str()? {
            "sent" if row["reply"]["state"] == "replied" => &row["reply"],
            "received" if row["state"] == "queued" => row,
            _ => return None,
        };
        let text = shown["text"].as_str().filter(|s| !s.is_empty())?;
        let reply = self.journal.find(shown["id"].as_str()?)?;
        let parent = self.journal.find(reply.reply_to.as_deref()?)?;
        // The same session as the row's direction already reads it: a client
        // may spell its own id as the snapshot does not (`uuid:main`, a client
        // prefix), and the row and its body are readable under any spelling.
        // Claiming one spelling only would leave the body read while the copy
        // waiting in the thread ran a second turn (`same_session`).
        let owns = |p: &Party| {
            same_identity(
                (&p.client, &p.session_id),
                (&caller.client, &caller.session_id),
            )
        };
        if !owns(&reply.to)
            || !owns(&parent.from)
            || !same_identity(
                (&reply.from.client, &reply.from.session_id),
                (&parent.to.client, &parent.to.session_id),
            )
            || parent.pick_up
            || parent.replied_by.as_deref() != Some(reply.id.as_str())
            || reply.state != "queued"
            || reply.turn.is_some()
            || reply.ended_at_ms.is_some()
            || reply.request_id != reply.id
        {
            return None;
        }
        if row["direction"] == "sent"
            && row["id"] != parent.id
            && parent.follows.as_deref() != row["id"].as_str()
        {
            return None;
        }
        self.kept
            .claim_push(&reply.id, text)
            .filter(|r| same_session(&r.session_id, &caller.session_id) && r.request_id == reply.id)
    }

    /// Only a positive acknowledgement changes the receipt, never the
    /// original order. The body stays available for the usual hour.
    pub fn finish_read(&mut self, mut row: Value, request: &SendRequest, taken: bool) -> Value {
        if !taken {
            return row;
        }
        let id = &request.request_id;
        if let Some(reply) = self.journal.messages_mut().find(|r| &r.id == id) {
            if reply.state != "queued" || reply.turn.is_some() {
                return row;
            }
            reply.answered = true;
        }
        if self.journal.mark(id, "taken", None, None) {
            if row["direction"] == "sent" {
                row["reply"]["delivery"] = "taken".into();
            } else {
                row["state"] = "taken".into();
                row["delivered"] = true.into();
                row["reason"] = Value::Null;
                row["code"] = Value::Null;
            }
        }
        row
    }
}
