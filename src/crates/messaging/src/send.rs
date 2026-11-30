//! `send_message`: checks, delivery and the journal's record of what was sent.
use super::*;
use deliver::{Pending, Work};

impl Messaging {
    pub(crate) fn send(
        &mut self,
        caller: &Caller,
        commit: Option<&Commit>,
        arguments: &Value,
        host: &Host<'_>,
        extras: &[Value],
        now: i64,
    ) -> Result<Prepared> {
        let language = language(host.snapshot);
        let text = arguments["text"].as_str().ok_or("text is required")?;
        if is_sub_agent(host.snapshot, caller) {
            return Ok(refused(&words::from_sub_agent(language)).into());
        }
        if let Some(reason) = self.reply_cannot_return(caller, arguments, language) {
            return Ok(refused(&reason).into());
        }
        let reply_to = arguments["reply_to"].as_str().filter(|id| !id.is_empty());
        // Queued by default; a steer goes into the recipient's turn in progress.
        let steer = match arguments["delivery"].as_str() {
            None | Some("queue") => false,
            Some("steer") => true,
            Some(_) => return Err("delivery is queue or steer".into()),
        };
        // A reply goes back to whoever sent the message it answers.
        let replied = reply_to
            .and_then(|parent| self.journal.find(parent))
            .cloned();
        if let Some(parent) = reply_to {
            if replied.as_ref().is_none_or(|message| {
                !same_identity(
                    (&message.to.client, &message.to.session_id),
                    (&caller.client, &caller.session_id),
                )
            }) {
                return Ok(refused(&words::unknown_reply(language, parent)).into());
            }
        }
        let named = arguments["to"].as_str().filter(|to| !to.is_empty());
        if let Some(parent) = replied
            .as_ref()
            .filter(|parent| parent.from.client == mausbot::CLIENT)
        {
            return self.reply_to_mausbot(caller, arguments, parent, now, language);
        }
        if self.mausbot_assignment(caller, host) {
            return Ok(refused(mausbot::WORKER_REPLY_ONLY).into());
        }
        if let Some(target) = named.and_then(mausbot::direct_target) {
            if let Some(parent) = &replied {
                return Ok(refused(&words::conflicting_targets(
                    language,
                    target,
                    &parent.from.session_id,
                ))
                .into());
            }
            return self.send_to_mausbot(caller, arguments, target, host, now, language);
        }
        if named.is_none() && replied.is_none() {
            return Err("to is required, unless reply_to names a message you received".into());
        }
        let mut owned_extras;
        let extras = if let Some(row) = replied
            .as_ref()
            .and_then(|parent| self.reply_extra(host, extras, &parent.from))
        {
            owned_extras = extras.to_vec();
            owned_extras.push(row);
            self.sync_targets(host, &owned_extras);
            owned_extras.as_slice()
        } else {
            extras
        };
        // A reply and a target that name different sessions: the caller has
        // two answers to where this goes. Sending it to `to` and filing it as
        // a reply to the other party's message was the wrong one, silently.
        if let (Some(target), Some(parent)) = (named, replied.as_ref()) {
            if let Some(found) = find_any(host.snapshot, extras, target) {
                let found_id = found["id"].as_str().unwrap_or(target);
                let found_client = found["source"].as_str().unwrap_or_default();
                if !same_identity(
                    (found_client, found_id),
                    (parent.from.client.as_str(), parent.from.session_id.as_str()),
                ) {
                    return Ok(refused(&words::conflicting_targets(
                        language,
                        found_id,
                        &parent.from.session_id,
                    ))
                    .into());
                }
            }
        }
        if let Some(reason) = check_text(text, language) {
            return Ok(refused(&reason).into());
        }
        // A reply goes to the very session that sent its parent, in that
        // session's client; a `to` names a session of whichever client has it.
        let target = match (named, &replied) {
            (Some(to), _) => find_any(host.snapshot, extras, to),
            (None, Some(parent)) => find_in_any(
                host.snapshot,
                extras,
                &parent.from.client,
                &parent.from.session_id,
            ),
            (None, None) => None,
        };
        let Some(target) = target else {
            return Ok(refused(&words::unknown(language)).into());
        };
        let to = target["id"].as_str().unwrap_or_default();
        let client = target["source"].as_str().unwrap_or_default();
        let mut route = mausbot::route(caller, arguments);
        let mausbot = route.is_some();
        if let Some(route) = route.as_mut() {
            match self.mausbot_worker_folder(caller, target, steer) {
                Ok(folder) => route.folder = folder,
                Err(reason) => return Ok(refused(reason).into()),
            }
        }
        // A message still being handed into this session goes in first.
        if self.delivering_to(client, to) {
            return Ok(Prepared::Wait);
        }
        if same_identity((client, to), (&caller.client, &caller.session_id)) {
            return Ok(refused(&words::to_self(language)).into());
        }
        if Provider::parse(client).is_none() {
            return Ok(refused(&words::other_client(language)).into());
        }
        if !target["parentId"].is_null() {
            return Ok(refused(&words::child(language)).into());
        }
        // Only a client that takes a message into a turn in progress gets a
        // steer (Open #68); a reply takes none (Agent HUD steers it below when its
        // sender's turn waits for it), and a session waiting on
        // an approval or a question would not read one until it is answered.
        if steer {
            if !Provider::parse(client).is_some_and(Provider::takes_steer) {
                return Ok(refused(&words::steer_unsupported(language, client)).into());
            }
            if reply_to.is_some() {
                return Ok(refused(&words::steer_reply(language)).into());
            }
            if state(target) == "waitingForApproval" {
                return Ok(refused(&words::steer_waiting(language)).into());
            }
        }
        // A model only when named, and only where a message can switch it.
        let model = match self.named_model(client, arguments, true, language) {
            Ok(model) => model,
            Err(reason) => return Ok(refused(&reason).into()),
        };
        let sender = party_any(host.snapshot, extras, &caller.client, &caller.session_id);
        let recipient = party_any(host.snapshot, extras, client, to);
        // One that cannot take it now is refused before anything is queued.
        if let (Value::Bool(false), reason) = self.reachable(
            (client, to),
            By::Agent,
            &self.loaded(),
            (target, host.snapshot),
            language,
        ) {
            (self.fly)(flight(&sender, &recipient, true, false, true));
            return Ok(refused(&reason).into());
        }
        let (chain, count) = self.next_pass(caller, host, replied.as_ref());
        let left = chain
            .as_deref()
            .map(|chain| self.left_of(chain, &caller.session_id))
            .unwrap_or_else(|| caller.session_id.clone());
        let from_left = same_session(&left, &caller.session_id);
        if let Some(limit) = self.preferences.limit.filter(|limit| count > *limit) {
            (self.fly)(flight(&sender, &recipient, from_left, false, true));
            return Ok(refused(&words::limit(language, limit)).into());
        }
        let id = message_id();
        // A reply whose parent's sender is still in the turn that sent the
        // parent goes into that turn: the turn waits for it, and a queued
        // reply would wait for the turn to end. Agent HUD decides this, not
        // the agent; should the turn end first, it is queued after all.
        let into_waiting = !steer
            && Provider::parse(client).is_some_and(Provider::takes_steer)
            && replied
                .as_ref()
                .is_some_and(|parent| waits_for_reply(target, parent, client, to));
        let steer = steer || into_waiting;
        // Another agent's words never read as the user's in the middle of a
        // turn: a steer carries Agent HUD's label even under "Send as me".
        let (form, ask) = if mausbot {
            (PromptForm::Labelled, arguments["require_reply"] != false)
        } else {
            self.shape(&caller.client, arguments, steer)
        };
        // A steer the agent chose itself ends with its own last line, which
        // asks for no reply, in place of the reply line.
        let own_steer = steer && self.preferences.steer_on_own;
        let from = sender.clone();
        let delivered = words::compose(
            language,
            form,
            ask && !own_steer,
            &from,
            client,
            &id,
            reply_to,
            commit,
            text,
        );
        // What is queued should the waiting turn end before it is steered.
        let queued = into_waiting.then(|| delivered.clone());
        let delivered = match (steer, own_steer) {
            (true, true) => {
                words::steer_last_line(language, client, &id, words::steered(language, delivered))
            }
            (true, false) => words::steered(language, delivered),
            _ => delivered,
        };
        // Where the recipient's transcript ends now: its answer is after this.
        // The store finds the answer by when it was sent instead.
        let cursor = match transcript::stored(host, client) {
            Some(_) => None,
            None => transcript::end(host.query, to),
        };
        let request = SendRequest {
            provider: provider(client),
            session_id: to.into(),
            request_id: id.clone(),
            text: delivered.clone(),
            form,
            // A steer names no turn: it goes into the one in progress, if any.
            operation: if steer {
                Operation::Steer
            } else {
                Operation::Enqueue
            },
            expected_turn_id: None,
            model,
        };
        let fallback = queued.map(|text| {
            let fingerprint = transcript::fingerprint(&text);
            // A request id of its own: the client has seen the steer's.
            let request = SendRequest {
                request_id: format!("{id}-queued"),
                text,
                operation: Operation::Enqueue,
                ..request.clone()
            };
            (request, fingerprint)
        });
        // A reply that goes back to its parent's sender settles the parent:
        // the journal names this reply, and its plane is the one back, so the
        // end of the turn that sent it throws no second.
        let settles = replied
            .filter(|parent| {
                same_identity((&parent.from.client, &parent.from.session_id), (client, to))
            })
            .map(|parent| parent.id);
        let message = Message {
            id: id.clone(),
            kind: Kind::Send,
            chain: chain.unwrap_or_else(|| id.clone()),
            count,
            from,
            to: party_any(host.snapshot, extras, client, to),
            form,
            reply_to: reply_to.map(str::to_owned),
            request_id: id.clone(),
            sent_at_ms: now,
            cursor,
            fingerprint: transcript::fingerprint(&delivered),
            state: "queued".into(),
            reason: None,
            turn: None,
            answered: false,
            replied_by: None,
            steered_into: None,
            call: self.calling.clone(),
            asked: ask && !own_steer,
            ended_at_ms: None,
            checked: false,
            followed: false,
            follows: None,
            mausbot_route: route,
        };
        Ok(Prepared::Deliver(Box::new(Pending {
            work: Work::Send {
                clients: self.clients.clone(),
                request,
                fallback,
            },
            message,
            surface: caller.surface(),
            steer,
            language,
            settles,
            plane: Some((sender, recipient, from_left)),
        })))
    }
}

/// Whether `target`, the sender of the message `parent` that a reply
/// answers, is still in the turn that sent it: running a turn that began no
/// later than the message went out.
fn waits_for_reply(target: &Value, parent: &Message, client: &str, to: &str) -> bool {
    same_identity((&parent.from.client, &parent.from.session_id), (client, to))
        && state(target) == "running"
        && target["liveFacts"]["turnStartedAt"]
            .as_str()
            .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
            .is_some_and(|began| began.timestamp_millis() <= parent.sent_at_ms)
}
