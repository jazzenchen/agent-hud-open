//! `send_message`: checks, delivery and the journal's record of what was sent.
use super::*;
use deliver::{Pending, Work};
use exchanges::reason;
use send_checks::conflicting;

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
            return Ok(refused_as(reason::SUB_AGENT, &words::from_sub_agent(language)).into());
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
                return Ok(
                    refused_as(reason::UNKNOWN, &words::unknown_reply(language, parent)).into(),
                );
            }
        }
        let named = arguments["to"].as_str().filter(|to| !to.is_empty());
        if named.is_none() && replied.is_none() {
            return Err("to is required, unless reply_to names a message you received".into());
        }
        let mut added = replied
            .as_ref()
            .and_then(|parent| self.reply_extra(host, extras, &parent.from))
            .into_iter()
            .collect::<Vec<_>>();
        // A `to` the recent list leaves out may still name a session the
        // app's index knows (Open #232).
        let indexed = named
            .filter(|to| find_any(host.snapshot, extras, to).is_none())
            .and_then(|to| self.indexed_session(host, None, to));
        let from_index = indexed.is_some();
        added.extend(indexed);
        let owned_extras;
        let extras = if added.is_empty() {
            extras
        } else {
            owned_extras = [extras, added.as_slice()].concat();
            self.sync_targets(host, &owned_extras);
            owned_extras.as_slice()
        };
        if let Some(refused) = conflicting(named, replied.as_ref(), (host, extras), language) {
            return Ok(refused);
        }
        if let Some(why) = check_text(text, language) {
            return Ok(refused_as(reason::INVALID, &why).into());
        }
        // A reply to a sender that takes no messages is kept for it to pick
        // up, not delivered.
        if let Some(parent) = replied.as_ref().filter(|parent| parent.pick_up) {
            if steer {
                return Ok(refused_as(reason::UNSUPPORTED, &words::steer_reply(language)).into());
            }
            return Ok(self
                .keep_reply(caller, parent, text, (host, extras), now)
                .into());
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
            return Ok(refused_as(reason::UNKNOWN, &words::unknown(language)).into());
        };
        let to = target["id"].as_str().unwrap_or_default();
        let client = target["source"].as_str().unwrap_or_default();
        if caller.client == "external-coordinator" &&
            (arguments["expected_source"].as_str() != Some(client)
                || target["archived"] == true || steer || reply_to.is_some())
        {
            return Err("External coordinator target or delivery is not authorized".into());
        }

        // A message still being handed into this session goes in first.
        if self.delivering_to(client, to) {
            return Ok(Prepared::Wait);
        }
        if same_identity((client, to), (&caller.client, &caller.session_id)) {
            return Ok(refused_as(reason::INVALID, &words::to_self(language)).into());
        }
        if let Some(why) = self.never_reached(client, to, language) {
            return Ok(refused_as(reason::UNSUPPORTED, &why).into());
        }
        if !target["parentId"].is_null() {
            return Ok(refused_as(reason::SUB_AGENT, &words::child(language)).into());
        }
        // The recipient takes no messages from other agents: refused, and
        // nothing is kept for the person to send later.
        let recipient_agent = agent_hud_platform::brand::agent_of(client);
        if !self.preferences.takes_agents(recipient_agent) {
            let why = words::agents_off(language, client);
            return Ok(refused_as(delivery::undelivered::MESSAGES_OFF, &why).into());
        }
        // Only a client that takes a steer now gets one (Open #68); not a reply (steered
        // below if its sender's turn waits), nor a session waiting on an answer.
        if steer {
            if Provider::parse(client) == Some(Provider::Codex) {
                return Ok(self.codex_steer_refused(to, target, language).into());
            }
            if !self.takes_steer(client, to) {
                return Ok(refused_as(
                    reason::UNSUPPORTED,
                    &words::steer_unsupported(language, client),
                )
                .into());
            }
            if reply_to.is_some() {
                return Ok(refused_as(reason::UNSUPPORTED, &words::steer_reply(language)).into());
            }
            if state(target) == "waitingForApproval" {
                return Ok(refused_as(reason::UNSUPPORTED, &words::steer_waiting(language)).into());
            }
        }
        // The sender's own stale messages to this session (`replaces`).
        let replaces = match self.plan_replaces(arguments, caller, (client, to), language) {
            Ok(replaces) => replaces,
            Err(why) => return Ok(refused_as(reason::INVALID, &why).into()),
        };
        // A model only when named, and only where a message can switch it.
        let model = match self.named_model(client, arguments, true, language) {
            Ok(model) => model,
            Err(why) => return Ok(refused_as(reason::INVALID, &why).into()),
        };
        let sender = party_any(host.snapshot, extras, &caller.client, &caller.session_id);
        let recipient = party_any(host.snapshot, extras, client, to);
        // The person has these very words from here to there: a second try
        // is told so, and nothing more is sent or kept.
        if let Some(kept) = self.held_already(&sender, &recipient, text) {
            return Ok(receipt(kept, true, language).into());
        }
        // One whose recipient cannot take it now waits for the person, and
        // nothing is queued.
        let rows = (target, host.snapshot);
        let origin = replied
            .as_ref()
            .and_then(|p| p.call.as_deref())
            .filter(|call| self.clients.bound_reply(client, to, call));
        // A Task reply must never become an ordinary send after expiry.
        if client == "gemini" && replied.is_some() && origin.is_none() {
            return Ok(refused_as(
                reason::UNREACHABLE,
                "Gemini Task binding unavailable. Nothing sent.",
            )
            .into());
        }
        let (reachable, why) = if origin.is_some()
            && self
                .closed(client, Use::Messages, By::Agent, language)
                .is_none()
        {
            (json!(true), String::new())
        } else {
            self.reachable((client, to), By::Agent, &self.loaded(), rows, language)
        };
        // An older session found only in the index that cannot take it now
        // is told so: nothing is held for the person (Open #232).
        if from_index && reachable == false {
            return Ok(refused_as(reason::UNREACHABLE, &why).into());
        }
        // An archived session is restored before its message: no agent does
        // that for one, and some drop the message.
        if target["archived"] == true {
            return Ok(Prepared::Restore(SessionTarget {
                provider: provider(client),
                session_id: to.into(),
                thread_id: None,
                parent_id: None,
            }));
        }
        let mut barrier = (reachable == false).then(|| (reason::UNREACHABLE, why.clone()));
        let stuck = reachable.is_null().then_some(why);
        let (chain, count) = self.next_pass(caller, host, replied.as_ref());
        let left = chain
            .as_deref()
            .map(|chain| self.left_of(chain, &caller.session_id))
            .unwrap_or_else(|| caller.session_id.clone());
        let from_left = same_session(&left, &caller.session_id);
        if let Some(limit) = self.preferences.limit.filter(|limit| count > *limit) {
            barrier.get_or_insert_with(|| (reason::PASS_LIMIT, words::limit(language, limit)));
        }
        let id = message_id();
        // A message the agent left queued that Agent HUD steers itself
        // (`steers_itself`), and queues after all should that turn end first.
        let external = caller.client == "external-coordinator";
        let itself = !external
            && !steer
            && self.steers_itself(client, to, target, replied.as_ref(), language);
        let steer = steer || itself;
        // Another agent's words never read as the user's in the middle of a
        // turn: a steer carries Agent HUD's label even under "Send as me".
        let (form, ask) = self.shape(arguments, steer || external);
        // A steer the agent chose itself ends with its own last line, which
        // asks for no reply, in place of the reply line.
        let own_steer = steer && self.preferences.steering == Steering::OnOwn;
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
        // What is queued should the waiting turn end before it is steered,
        // or should the person send it later.
        let plain = delivered.clone();
        let queued = itself.then(|| delivered.clone());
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
            expected_turn_id: origin.map(str::to_owned),
            model,
            images: Vec::new(),
            permission: None,
            reasoning_effort: None,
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
            Box::new((request, fingerprint))
        });
        let draft = Draft {
            request: SendRequest {
                text: plain,
                operation: Operation::Enqueue,
                ..request.clone()
            },
            stuck,
        };
        // A reply that goes back to its parent's sender settles the parent:
        // the journal names this reply, and its plane is the one back, so the
        // end of the turn that sent it throws no second.
        let settles = replied
            .filter(|parent| {
                same_identity((&parent.from.client, &parent.from.session_id), (client, to))
            })
            .map(|parent| parent.id);
        let mut message = Message {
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
            code: None,
            turn: None,
            answered: false,
            replied_by: None,
            steered_into: None,
            call: self.calling.clone(),
            asked: ask && !own_steer,
            ended_at_ms: None,
            reply_timeout_handled: false,
            checked: false,
            followed: false,
            follows: None,
            pick_up: ask && !own_steer && !self.takes_replies(&caller.client, &caller.session_id),
        };
        if let Some((code, why)) = barrier {
            message.code = Some(code.into());
            let held = self.hold(&mut message, &draft, text, 0, Some(why.clone()), language);
            (self.fly)(Flight {
                held: held.then(|| message.id.clone()),
                ..flight(&sender, &recipient, from_left, false, !held)
            });
            if !held {
                return Ok(refused_as(code, &why).into());
            }
            // A reply the person has is a reply: its parent's recipient is
            // not asked for another.
            if let Some(parent) = &settles {
                self.journal.settle(parent, &message.id);
            }
            let mut answer = receipt(&message, true, language);
            self.replace_in_bubble(&replaces, &mut answer, &message.id, language);
            self.journal.add(message, text);
            return Ok(answer.into());
        }
        Ok(Prepared::Deliver(Box::new(Pending {
            work: Work::Send {
                clients: self.clients.clone(),
                request,
                fallback,
                replaces: Box::new(replaces),
            },
            message,
            text: text.to_owned(),
            surface: caller.surface(),
            language,
            settles,
            plane: Some((sender, recipient, from_left)),
            draft: Some(draft),
            again: false,
            stopped: codex_stopped(target).is_some(),
        })))
    }
}
