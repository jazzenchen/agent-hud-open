//! A sending call's last step (`deliver`): what became of the words,
//! recorded under the messages' lock again.
use super::*;
use crate::deliver::Work;

impl Messaging {
    /// The call's last step, under the lock again: the journal's record and
    /// the plane. A sending call's answer, as `handed` puts it.
    pub fn finish(&mut self, pending: Pending, delivered: Delivered) -> Result<Value> {
        // A wake's message has its record already.
        if let Work::Wake { .. } = pending.work {
            return Ok(self.record_wake(&pending.message, pending.language, &delivered));
        }
        // Words that wait for a Codex turn's hooks are queued, if at all, as
        // the queued copy: that is what a transcript would show.
        let queued_print = match &pending.work {
            Work::Send {
                fallback: Some((_, print)),
                ..
            } => Some(print.clone()),
            _ => None,
        };
        let Pending {
            mut message,
            text,
            steer,
            language,
            settles,
            plane,
            draft,
            again,
            ..
        } = pending;
        if let Some(at) = self.flying.iter().position(|(call, target)| {
            *call == message.call
                && target.as_ref().map(|(c, s)| (c.as_str(), s.as_str()))
                    == (!message.to.session_id.is_empty())
                        .then_some((message.to.client.as_str(), message.to.session_id.as_str()))
        }) {
            self.flying.remove(at);
        }
        let start = message.kind == Kind::Start;
        let (state, reason) = match &delivered {
            Delivered::Sent(receipt) => {
                let took = self.took(&mut message, receipt, steer, language);
                match queued_print.filter(|_| message.steer_waits) {
                    Some(print) => {
                        message.fingerprint = print;
                        (took.0, Some(words::steer_waits_then_queued(language)))
                    }
                    None => took,
                }
            }
            Delivered::Queued(receipt, request_id, fingerprint) => {
                message.request_id = request_id.clone();
                message.fingerprint = fingerprint.clone();
                self.took(&mut message, receipt, false, language)
            }
            Delivered::Started(receipt) => match receipt {
                Ok(receipt) => {
                    message.to.session_id = receipt.session_id.clone().unwrap_or_default();
                    let state = match receipt.state.as_str() {
                        "started" => "started",
                        "uncertain" => "uncertain",
                        _ => "refused",
                    };
                    let reason = receipt.reason.as_deref();
                    (state, reason.map(|reason| start_reason(reason, language)))
                }
                Err(error) => ("refused", Some(start_reason(error, language))),
            },
        };
        message.state = state.into();
        message.reason = reason
            .clone()
            .or_else(|| self.waits_for_its_hook(&message, language));
        message.code = outcome_code(&delivered, state);
        // Its record and the person's are kept together, then the journal's.
        if let (true, Some(draft)) = (again, &draft) {
            if let Some((bubble, to, left)) = plane.filter(|_| state != "refused") {
                (self.fly)(flight(&bubble, &to, left, false, false));
            }
            self.finish_try(message, draft, language);
            return Ok(Value::Null);
        }
        let waits = draft
            .filter(|_| !held::for_sender(&delivered))
            .is_some_and(|draft| self.keep(&mut message, &draft, &text, language));
        let state = message.state.clone();
        let held = waits.then(|| message.id.clone());
        if state != "refused" {
            if let Some(parent) = settles.as_deref() {
                self.journal.settle(parent, &message.id);
            }
        }
        let recipient = message.to.clone();
        let answer = receipt(&message, waits, language);
        self.journal.add(message, &text);
        if let Some((sender, to, from_left)) = plane {
            let to = if start { recipient } else { to };
            (self.fly)(Flight {
                held,
                ..flight(&sender, &to, from_left, start, state == "refused")
            });
        }
        Ok(handed(answer))
    }
}
