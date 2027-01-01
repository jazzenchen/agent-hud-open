//! `start_session`: a new session whose first message is the caller's.
use super::*;
use agent_hud_platform::delivery::undelivered::MESSAGES_OFF;
use deliver::{Pending, Work};
use exchanges::reason;

impl Messaging {
    pub(crate) fn start(
        &mut self,
        caller: &Caller,
        commit: Option<&Commit>,
        arguments: &Value,
        host: &Host<'_>,
        now: i64,
        redirected: Option<&Message>,
    ) -> Result<Prepared> {
        let language = language(host.snapshot);
        let client = arguments["client"].as_str().ok_or("client is required")?;
        let text = arguments["text"].as_str().ok_or("text is required")?;
        if is_sub_agent(host.snapshot, caller) {
            return Ok(refused_as(reason::SUB_AGENT, &words::from_sub_agent(language)).into());
        }
        if let Some(why) = self.closed(client, Use::Starts, By::Agent, language) {
            return Ok(refused_as(reason::CLOSED, &why).into());
        }
        let supported = Provider::parse(client).is_some_and(|p| {
            p.abilities().starts == Starts::Agents
                || (client == "trae-cn" && p == Provider::Trae && self.starts.starts_trae_cn())
        });
        if !supported {
            return Ok(refused_as(reason::UNSUPPORTED, &words::other_client(language)).into());
        }
        // "Send messages" off on the Harness plugin's row: the first message
        // would go in through that plugin.
        if client == "deepseek" && !self.preferences.deepseek {
            return Ok(refused_as(MESSAGES_OFF, DEEPSEEK_MESSAGES_OFF).into());
        }
        if let Some(why) = check_text(text, language) {
            return Ok(refused_as(reason::INVALID, &why).into());
        }
        let model = match self.named_model(client, arguments, false, language) {
            Ok(model) => model,
            Err(why) => return Ok(refused_as(reason::INVALID, &why).into()),
        };
        let reasoning_effort = match arguments.get("reasoningEffort") {
            None => None,
            Some(value) => match value
                .as_str()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                Some(effort) => Some(effort.to_owned()),
                None => {
                    return Ok(refused_as(
                        reason::INVALID,
                        "reasoningEffort must be a non-empty string",
                    )
                    .into())
                }
            },
        };
        // One of the levels list_sessions names for the client; the start
        // checks it against what its way takes. None runs in the client's
        // own default.
        let permission = match arguments.get("permission") {
            None => None,
            Some(value) => match value.as_str().map(str::trim).filter(|v| !v.is_empty()) {
                Some(level) => Some(level.to_owned()),
                None => {
                    return Ok(
                        refused_as(reason::INVALID, "permission must be a non-empty string").into(),
                    )
                }
            },
        };
        let provider = provider(client);
        let offers = self.starts.offers_kept(
            &all_sessions(host.snapshot),
            By::Agent,
            &self.preferences.start_folders,
        );
        let Some(offer) = offers.iter().find(|offer| offer.provider == provider) else {
            let why = if let Some(off) = self.clients.kap_off(provider) {
                words::kap_cannot_start(language, &words::kap_off(language, off))
            } else if let Some(off) = self.clients.acp_off(provider) {
                words::acp_cannot_start(language, client, &off)
            } else if client == "deepseek" {
                words::deepseek_cannot_start(language)
            } else if let Some(install) = self
                .starts
                .missing(provider)
                .and_then(|missing| missing.install)
            {
                words::not_installed(language, client, &install)
            } else {
                words::cannot_start(language, client)
            };
            return Ok(refused_as(reason::CANNOT_START, &why).into());
        };
        let asked = match arguments["folder"].as_str() {
            None if client == "gemini" => String::new(),
            Some(folder) => folder.to_owned(),
            None => find_in(host.snapshot, &caller.client, &caller.session_id)
                .and_then(|session| session["cwd"].as_str())
                .and_then(|cwd| self.starts.offered_folder(cwd))
                .unwrap_or_default(),
        };
        // The caller's client may spell an offered folder another way: the real
        // path behind a directory junction, another letter case, or a trailing
        // separator. Start in the offered spelling, which is the one the client
        // being started knows.
        let known = self.starts.offered_named(&asked, &offer.folders);
        // A held message can come from an unrelated project. Only an implicit
        // folder may fall back to the new client's own task directory.
        let folder = match &known {
            Some(folder) => folder.clone(),
            None if redirected.is_some()
                && arguments.get("folder").is_none()
                && offer.without_folder =>
            {
                String::new()
            }
            None => asked.clone(),
        };
        let offered = if folder.is_empty() {
            offer.without_folder
        } else {
            known.is_some()
        };
        if !offered {
            let kept = &self.preferences.start_folders;
            let why = match self.starts.kept_refusal(provider, kept, &asked) {
                Some(why) => words::kept_folder(language, client, &asked, why, &offer.folders),
                None => words::folder(language, &asked, &offer.folders),
            };
            return Ok(refused_as(reason::CANNOT_START, &why).into());
        }
        let (chain, count) = if redirected.is_some() {
            (None, 1)
        } else {
            self.next_pass(caller, host, None)
        };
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
            return Ok(refused_as(reason::PASS_LIMIT, &words::limit(language, limit)).into());
        }
        let id = redirected.map(|m| m.id.clone()).unwrap_or_else(message_id);
        let (form, ask) = redirected
            .map(|m| (m.form, m.asked))
            .unwrap_or_else(|| self.shape(arguments, caller.client == "lan"));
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
            app: None,
            permission,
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
            code: None,
            turn: None,
            answered: false,
            replied_by: None,
            steered_into: None,
            call: redirected.map_or_else(|| self.calling.clone(), |m| m.call.clone()),
            asked: ask,
            ended_at_ms: None,
            reply_timeout_handled: false,
            checked: false,
            followed: false,
            follows: None,
            pick_up: caller.client == "lan"
                || (ask && !self.takes_replies(&caller.client, &caller.session_id)),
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
            text: text.to_owned(),
            surface: caller.surface(),
            language,
            settles: None,
            plane: Some((sender, newcomer, from_left)),
            draft: None,
            again: redirected.is_some(),
            stopped: false,
        })))
    }
}
