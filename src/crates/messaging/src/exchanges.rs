//! What a product may keep of the messages: each one as it stands, told each
//! time the journal's record of it changes. A message's words come with the first telling only; the
//! journal keeps none, and without a product's store nobody does.
use super::journal::{Kind, Message};
use super::*;
use std::collections::HashMap;

/// Why a message was not sent, beside the codes of
/// `agent_hud_platform::delivery::undelivered`: short codes that stay the
/// same across versions, which a reader puts in people's words.
pub mod reason {
    /// Agent HUD has closed this use of the client.
    pub const CLOSED: &str = "closed";
    /// A sub-agent asked, or was the one written to.
    pub const SUB_AGENT: &str = "subAgent";
    /// No session has this id, or the message it answers is not known.
    pub const UNKNOWN: &str = "unknownSession";
    /// The client, or its session as it is now, takes no such message.
    pub const UNSUPPORTED: &str = "unsupported";
    /// The session could not be reached when it was to be sent.
    pub const UNREACHABLE: &str = "unreachable";
    /// The chain of messages was passed on as often as the user allows.
    pub const PASS_LIMIT: &str = "passLimit";
    /// No session could be started, or not in that folder.
    pub const CANNOT_START: &str = "cannotStart";
    /// The call itself was wrong: its words, its model, its recipient.
    pub const INVALID: &str = "invalid";
    /// A delivery hook ran and could not read the messages it was to hand
    /// over; the message still waits.
    pub const HOOK_FAILED: &str = "hookFailed";
}

/// One message as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exchange {
    pub id: String,
    /// It began a session, rather than going into one.
    pub start: bool,
    pub from: Party,
    /// Its session is empty where it is not known: a start not named yet, or
    /// a message refused before its recipient was found.
    pub to: Party,
    /// It went in as the user's own words, with no label.
    pub as_user: bool,
    pub reply_to: Option<String>,
    /// On Agent HUD's follow-up: the message it follows up.
    pub follows: Option<String>,
    pub replied_by: Option<String>,
    /// Its sender asked for a reply.
    pub asked: bool,
    pub sent_at_ms: i64,
    /// When its own turn ended with no reply.
    pub ended_at_ms: Option<i64>,
    /// The recipient's turn it is in, once found.
    pub turn: Option<String>,
    pub fingerprint: String,
    /// queued, taken, started, steered, refused, expired or uncertain; held
    /// while nothing has it and it waits for the person (`held`), and
    /// cancelled once they withdrew it. One they send is queued again.
    pub state: String,
    /// The code of why, where it did not go in or may not have.
    pub reason: Option<String>,
}

/// A product's store of messages (`Messaging::keeping`). It is told with the
/// messages locked, so it must be quick, and calls nothing here.
pub trait Exchanges: Send + Sync {
    /// `exchange` is new or changed. The same may be told again, as after a
    /// launch. `words` are its sender's, only when it is new.
    fn changed(&self, exchange: &Exchange, words: Option<&str>);
}

impl From<&Message> for Exchange {
    fn from(message: &Message) -> Self {
        Self {
            id: message.id.clone(),
            start: message.kind == Kind::Start,
            from: message.from.clone(),
            to: message.to.clone(),
            as_user: message.form == PromptForm::Own,
            reply_to: message.reply_to.clone(),
            follows: message.follows.clone(),
            replied_by: message.replied_by.clone(),
            asked: message.asked,
            sent_at_ms: message.sent_at_ms,
            ended_at_ms: message.ended_at_ms,
            turn: message
                .steered_into
                .clone()
                .or_else(|| message.turn.as_ref().and_then(|turn| turn.id.clone())),
            fingerprint: message.fingerprint.clone(),
            state: message.state.clone(),
            reason: message.code.clone(),
        }
    }
}

/// Tells a product's store what changed since it was last told.
#[derive(Default)]
pub(crate) struct Teller {
    store: Option<Arc<dyn Exchanges>>,
    told: HashMap<String, Exchange>,
}

impl Teller {
    pub(crate) fn new(store: Arc<dyn Exchanges>) -> Self {
        Self {
            store: Some(store),
            told: HashMap::new(),
        }
    }

    /// The journal's records as they now stand; `new` is the one just added,
    /// with its words.
    pub(crate) fn tell(&mut self, messages: &[Message], new: Option<(&str, &str)>) {
        let Some(store) = &self.store else {
            return;
        };
        for message in messages {
            let exchange = Exchange::from(message);
            if self.told.get(&message.id) == Some(&exchange) {
                continue;
            }
            let words = new.filter(|(id, _)| *id == message.id);
            store.changed(&exchange, words.map(|(_, words)| words));
            self.told.insert(message.id.clone(), exchange);
        }
        self.told
            .retain(|id, _| messages.iter().any(|message| &message.id == id));
    }
}

impl Messaging {
    /// Has `store` told of every message, those the journal holds first.
    pub fn keeping(mut self, store: Option<Arc<dyn Exchanges>>) -> Self {
        if let Some(store) = store {
            self.journal.keep(Teller::new(store));
        }
        self
    }

    /// Refusals have the same identity and visibility rules as other receipts.
    pub(crate) fn record_refusal(
        &mut self,
        caller: &Caller,
        params: &Value,
        answer: &mut Value,
        (host, extras): (&Host<'_>, &[Value]),
        now: i64,
    ) {
        if answer["state"] != "refused" || answer.get("id").is_some() {
            return;
        }
        let (Some(code), Some(text)) = (
            answer["code"].as_str(),
            params["arguments"]["text"].as_str(),
        ) else {
            return;
        };
        let arguments = &params["arguments"];
        let start = params["name"] == "start_session";
        let reply_to = arguments["reply_to"].as_str().filter(|id| !id.is_empty());
        let named = arguments["to"].as_str().filter(|to| !to.is_empty());
        let nobody = |client: &str, session: &str| Party {
            client: client.into(),
            session_id: session.into(),
            title: None,
        };
        let to = if start {
            nobody(arguments["client"].as_str().unwrap_or_default(), "")
        } else if let Some(to) = named {
            match find_any(host.snapshot, extras, to) {
                Some(found) => party_any(
                    host.snapshot,
                    extras,
                    found["source"].as_str().unwrap_or_default(),
                    found["id"].as_str().unwrap_or(to),
                ),
                None => nobody("", to),
            }
        } else {
            reply_to
                .and_then(|parent| self.journal.find(parent))
                .filter(|parent| {
                    same_identity(
                        (&parent.to.client, &parent.to.session_id),
                        (&caller.client, &caller.session_id),
                    )
                })
                .map_or_else(|| nobody("", ""), |parent| parent.from.clone())
        };
        let call = params["call"].as_str().filter(|call| !call.is_empty());
        if let Some(prior) = call.and_then(|call| self.journal.by_call(call)) {
            answer["id"] = json!(prior.id);
            return;
        }
        let id = message_id();
        let message = Message {
            id: id.clone(),
            chain: id.clone(),
            count: 0,
            kind: if start { Kind::Start } else { Kind::Send },
            from: party_any(host.snapshot, extras, &caller.client, &caller.session_id),
            to,
            form: PromptForm::Labelled,
            reply_to: reply_to.map(str::to_owned),
            follows: None,
            replied_by: None,
            asked: false,
            sent_at_ms: now,
            ended_at_ms: None,
            turn: None,
            fingerprint: transcript::fingerprint(text),
            state: "refused".into(),
            reason: answer["reason"].as_str().map(str::to_owned),
            code: Some(code.into()),
            cursor: None,
            request_id: id.clone(),
            answered: true,
            steered_into: None,
            call: call.map(str::to_owned),
            reply_timeout_handled: false,
            checked: false,
            followed: false,
            pick_up: false,
        };
        self.journal.add(message, text);
        answer["id"] = json!(id);
    }

    /// Puts what a delivery hook could not read on the oldest message that
    /// waits for it, until that message's state changes. True when one did.
    pub(crate) fn note_hook_failures(&mut self) -> bool {
        let mut changed = false;
        for key in self.clients.take_hook_failures() {
            let waiting = self.journal.messages_mut().find(|message| {
                message.kind == Kind::Send
                    && message.state == "queued"
                    && Provider::parse(&message.to.client).is_some_and(|provider| {
                        provider.uses_hook_channel()
                            && delivery::hook_session_key(provider, &message.to.session_id)
                                .as_deref()
                                == Some(key.as_str())
                    })
            });
            if let Some(message) = waiting {
                message.code = Some(reason::HOOK_FAILED.into());
                changed = true;
            }
        }
        changed
    }
}
