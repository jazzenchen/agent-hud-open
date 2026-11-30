//! Delivery rules and recorded callback routing for MausBot assignments.
use super::*;

impl Messaging {
    pub(crate) fn mausbot_worker_folder(
        &self,
        caller: &Caller,
        target: &Value,
        steer: bool,
    ) -> std::result::Result<Option<PathBuf>, &'static str> {
        let client = target["source"].as_str().unwrap_or_default();
        let session = target["id"].as_str().unwrap_or_default();
        if steer || !worker(client) {
            return Err("MausBot assignments go to Codex, Antigravity or DeepSeek Harness as queued messages");
        }
        let route = self
            .journal
            .messages()
            .rev()
            .find(|message| {
                message.kind == Kind::Start
                    && message.from.client == CLIENT
                    && message.from.session_id == caller.session_id
                    && same_identity(
                        (&message.to.client, &message.to.session_id),
                        (client, session),
                    )
                    && !matches!(message.state.as_str(), "refused" | "expired" | "uncertain")
            })
            .and_then(|message| message.mausbot_route.as_ref())
            .ok_or("Reuse a worker session started by this MausBot conversation")?;
        if route.folder.as_deref().is_some_and(|folder| {
            !target["cwd"]
                .as_str()
                .is_some_and(|cwd| same_folder(Path::new(cwd), folder))
        }) {
            return Err("The recipient's workspace does not match this MausBot task");
        }
        Ok(route.folder.clone())
    }

    pub(crate) fn mausbot_route_enabled(&self, message: &Message) -> bool {
        message.from.client != CLIENT
            || Pairing::load(&self.mausbot_pairing).is_ok_and(|pairing| {
                message.mausbot_route.as_ref().is_some_and(|route| {
                    pairing.route_identity(&message.from.session_id).is_some()
                        && pairing.route_identity(&route.reply).is_some()
                })
            })
    }

    /// The role restriction follows a work message, keeping the same worker's
    /// ordinary HUD exchanges available on its own user turns.
    pub(crate) fn mausbot_assignment(&self, caller: &Caller, host: &Host<'_>) -> bool {
        if !worker(&caller.client) {
            return false;
        }
        let mut assignments = self
            .journal
            .received(&caller.client, &caller.session_id)
            .filter(|message| {
                message.from.client == CLIENT
                    && message.state != "expired"
                    && self.mausbot_route_enabled(message)
            })
            .peekable();
        if assignments.peek().is_none() {
            return false;
        }
        let live = find_in(host.snapshot, &caller.client, &caller.session_id)
            .map(|session| &session["liveFacts"]);
        match transcript::current_prompt(host, caller) {
            Some(Some(prompt)) => {
                assignments.any(|message| transcript::is_message(&prompt, message))
            }
            Some(None) => false,
            None => live.is_some_and(|facts| {
                assignments.any(|message| {
                    facts["delivered"] == message.id
                        || facts["prompt"]
                            .as_str()
                            .is_some_and(|prompt| transcript::is_words(prompt, message))
                })
            }),
        }
    }

    pub(crate) fn send_to_mausbot(
        &self,
        caller: &Caller,
        arguments: &Value,
        target: &str,
        host: &Host<'_>,
        now: i64,
        language: Language,
    ) -> Result<Prepared> {
        if !worker(&caller.client) {
            return Ok(
                refused("Only Codex, Antigravity or DeepSeek Harness can send to MausBot").into(),
            );
        }
        if !target
            .split_once('/')
            .is_some_and(|(bot, thread)| id(bot) && id(thread))
        {
            return Ok(refused("Use mausbot:<bot-id>/<thread-id> as the recipient").into());
        }
        if arguments["delivery"] == "steer"
            || !arguments["model"].is_null()
            || arguments["require_reply"] == true
        {
            return Ok(
                refused("A direct MausBot message takes a recipient and queued text").into(),
            );
        }
        let (chain, count) = self.next_pass(caller, host, None);
        if let Some(limit) = self.preferences.limit.filter(|limit| count > *limit) {
            return Ok(refused(&words::limit(language, limit)).into());
        }
        let from = party(host.snapshot, &caller.client, &caller.session_id);
        self.prepare_mausbot_delivery(
            caller,
            arguments,
            from,
            target,
            None,
            (chain, count),
            now,
            language,
        )
    }

    pub(crate) fn reply_to_mausbot(
        &self,
        caller: &Caller,
        arguments: &Value,
        parent: &Message,
        now: i64,
        language: Language,
    ) -> Result<Prepared> {
        if !worker(&caller.client) || matches!(parent.state.as_str(), "refused" | "expired") {
            return Ok(refused("This session cannot reply to that MausBot assignment").into());
        }
        let Some(route) = &parent.mausbot_route else {
            return Ok(refused(NO_ROUTE).into());
        };
        if arguments["to"].as_str().is_some_and(|named| {
            !named.is_empty() && direct_target(named).unwrap_or(named) != route.reply
        }) || arguments["delivery"] == "steer"
            || !arguments["model"].is_null()
            || arguments["require_reply"] == true
        {
            return Ok(refused("Reply to MausBot with reply_to and text").into());
        }
        self.prepare_mausbot_delivery(
            caller,
            arguments,
            parent.to.clone(),
            &route.reply,
            Some(parent),
            (Some(parent.chain.clone()), parent.count + 1),
            now,
            language,
        )
    }

    fn prepare_mausbot_delivery(
        &self,
        caller: &Caller,
        arguments: &Value,
        from: Party,
        target: &str,
        parent: Option<&Message>,
        (chain, count): (Option<String>, u32),
        now: i64,
        language: Language,
    ) -> Result<Prepared> {
        let to = Party {
            client: CLIENT.into(),
            session_id: target.into(),
            title: None,
        };
        let text = arguments["text"].as_str().ok_or("text is required")?;
        if let Some(reason) = check_text(text, language) {
            return Ok(refused(&reason).into());
        }
        if self.delivering_to(CLIENT, &to.session_id) {
            return Ok(Prepared::Wait);
        }
        let (payload, request_id) = if let Some(parent) = parent {
            let original = parent.follows.as_deref().unwrap_or(&parent.id);
            let payload = format!(
                "[Agent HUD · {} · re {original}]\n\n{}",
                from.client,
                text.trim()
            );
            let request_id = format!("hud-{}", transcript::fingerprint(&payload));
            (payload, request_id)
        } else {
            let signature = json!([from.client, from.session_id, target, text.trim()]);
            let request_id = format!("hud-{}", transcript::fingerprint(&signature.to_string()));
            let payload = format!(
                "[Agent HUD · {} · {request_id}]\n\n{}",
                from.client,
                text.trim()
            );
            (payload, request_id)
        };
        if let Some(sent) = self.journal.messages().rev().find(|sent| {
            sent.to.client == to.client
                && sent.to.session_id == to.session_id
                && sent.request_id == request_id
                && !matches!(sent.state.as_str(), "refused" | "uncertain")
        }) {
            return Ok(receipt(sent).into());
        }
        let id = message_id();
        let reply_to = parent.map(|message| message.id.clone());
        let left = chain.as_deref().map(|chain| {
            let fallback =
                parent.map_or(from.session_id.as_str(), |message| &message.from.session_id);
            self.left_of(chain, fallback)
        });
        let from_left = left.is_none_or(|left| same_session(&left, &from.session_id));
        let message = Message {
            id: id.clone(),
            kind: Kind::Send,
            chain: chain.unwrap_or(id),
            count,
            from: from.clone(),
            to: to.clone(),
            form: PromptForm::Labelled,
            reply_to: reply_to.clone(),
            request_id: request_id.clone(),
            sent_at_ms: now,
            cursor: None,
            fingerprint: transcript::fingerprint(&payload),
            state: "queued".into(),
            reason: None,
            turn: None,
            answered: true,
            replied_by: None,
            steered_into: None,
            call: self.calling.clone(),
            asked: false,
            ended_at_ms: None,
            checked: false,
            followed: false,
            follows: None,
            mausbot_route: None,
        };
        Ok(Prepared::Deliver(Box::new(deliver::Pending {
            work: deliver::Work::MausBot(Reply {
                pairing: self.mausbot_pairing.clone(),
                session: to.session_id.clone(),
                send_id: request_id,
                text: payload,
            }),
            message,
            surface: caller.surface(),
            steer: false,
            language,
            settles: reply_to,
            plane: Some((from, to, from_left)),
        })))
    }
}
