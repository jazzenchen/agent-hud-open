//! `start_session`: a new session whose first message is the caller's.
use super::*;
use deliver::{Pending, Work};

impl Messaging {
    pub(crate) fn start(
        &mut self,
        caller: &Caller,
        commit: Option<&Commit>,
        arguments: &Value,
        host: &Host<'_>,
        now: i64,
    ) -> Result<Prepared> {
        let language = language(host.snapshot);
        let client = arguments["client"].as_str().ok_or("client is required")?;
        let text = arguments["text"].as_str().ok_or("text is required")?;
        if is_sub_agent(host.snapshot, caller) {
            return Ok(refused(&words::from_sub_agent(language)).into());
        }
        if let Some(reason) = self.closed(client, Use::Starts, By::Agent, language) {
            return Ok(refused(&reason).into());
        }
        if !Provider::parse(client).is_some_and(|p| p.abilities().starts == Starts::Agents) {
            return Ok(refused(&words::other_client(language)).into());
        }
        // "Send messages" off on the Harness plugin's row: the first message
        // would go in through that plugin.
        if client == "deepseek" && !self.preferences.deepseek {
            return Ok(refused(DEEPSEEK_MESSAGES_OFF).into());
        }
        if client == "gemini-web" && !self.preferences.gemini_web {
            return Ok(refused(GEMINI_WEB_MESSAGES_OFF).into());
        }
        if let Some(reason) = self.reply_cannot_return(caller, arguments, language) {
            return Ok(refused(&reason).into());
        }
        if let Some(reason) = check_text(text, language) {
            return Ok(refused(&reason).into());
        }
        let model = match self.named_model(client, arguments, false, language) {
            Ok(model) => model,
            Err(reason) => return Ok(refused(&reason).into()),
        };
        let reasoning_effort = match arguments.get("reasoningEffort") {
            None => None,
            Some(value) => match value
                .as_str()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                Some(effort) => Some(effort.to_owned()),
                None => return Ok(refused("reasoningEffort must be a non-empty string").into()),
            },
        };
        let provider = provider(client);
        let offers = self
            .starts
            .offers_by(&all_sessions(host.snapshot), By::Agent);
        let Some(offer) = offers.iter().find(|offer| offer.provider == provider) else {
            return Ok(refused(&if let Some(off) = self.clients.acp_off(provider) {
                words::acp_cannot_start(language, client, &off)
            } else if client == "deepseek" {
                words::deepseek_cannot_start(language)
            } else {
                words::cannot_start(language, client)
            })
            .into());
        };
        let folder = match arguments["folder"].as_str() {
            Some(folder) => folder.to_owned(),
            None if client == "gemini-web" => String::new(),
            None => find_in(host.snapshot, &caller.client, &caller.session_id)
                .and_then(|session| session["cwd"].as_str())
                .and_then(|cwd| self.starts.offered_folder(cwd))
                .unwrap_or_default(),
        };
        let offered = if folder.is_empty() {
            offer.without_folder
        } else {
            offer.folders.contains(&folder)
        };
        if !offered {
            return Ok(refused(&words::folder(language, &folder, &offer.folders)).into());
        }
        let (chain, count) = self.next_pass(caller, host, None);
        let sender = party(host.snapshot, &caller.client, &caller.session_id);
        let newcomer = Party {
            client: client.into(),
            session_id: String::new(),
            title: None,
        };
        let from_left = chain
            .as_deref()
            .map(|chain| self.left_of(chain, &caller.session_id))
            .is_none_or(|left| same_session(&left, &caller.session_id));
        if let Some(limit) = self.preferences.limit.filter(|limit| count > *limit) {
            (self.fly)(flight(&sender, &newcomer, from_left, true, true));
            return Ok(refused(&words::limit(language, limit)).into());
        }
        let id = message_id();
        let (form, ask) = self.shape(&caller.client, arguments, false);
        let from = party(host.snapshot, &caller.client, &caller.session_id);
        let delivered = words::compose(language, form, ask, &from, client, &id, None, commit, text);
        let request_id = uuid::Uuid::new_v4().to_string();
        let request = StartRequest {
            provider,
            request_id: request_id.clone(),
            text: delivered.clone(),
            folder,
            title: Some(text.to_owned()),
            model,
            reasoning_effort,
        };
        let message = Message {
            id: id.clone(),
            kind: Kind::Start,
            chain: chain.unwrap_or_else(|| id.clone()),
            count,
            from,
            to: newcomer.clone(),
            form,
            reply_to: None,
            request_id,
            sent_at_ms: now,
            cursor: Some(0),
            fingerprint: transcript::fingerprint(&delivered),
            state: "started".into(),
            reason: None,
            turn: None,
            answered: false,
            replied_by: None,
            steered_into: None,
            call: self.calling.clone(),
            asked: ask,
            ended_at_ms: None,
            checked: false,
            followed: false,
            follows: None,
        };
        Ok(Prepared::Deliver(Box::new(Pending {
            work: Work::Start {
                starts: self.starts.clone(),
                clients: self.clients.clone(),
                follow: self.follow.clone(),
                request,
                offers,
            },
            message,
            surface: caller.surface(),
            steer: false,
            language,
            settles: None,
            plane: Some((sender, newcomer, from_left)),
        })))
    }
}
