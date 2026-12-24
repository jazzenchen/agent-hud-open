//! What was sent, kept a week: who to whom, the chain and pass, where the
//! answer is. Never the words: only their fingerprint.
use super::exchanges::Teller;
use super::journal_file::JournalFile;
use super::snapshot::codex_stopped;
use super::starters::Starters;
use agent_hud_platform::delivery::{undelivered, PromptForm, Provider};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

const KEPT_MS: i64 = 7 * 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Send,
    Start,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Party {
    pub client: String,
    /// Empty for a session a start has not named yet.
    pub session_id: String,
    #[serde(default)]
    pub title: Option<String>,
}
/// The turn a message began in its recipient, and the transcript page it was
/// found on, where the next read starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    pub id: Option<String>,
    pub cursor: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub kind: Kind,
    /// The first message's id: a chain is passes with no word from the user.
    pub chain: String,
    /// This message's pass in its chain, from 1.
    pub count: u32,
    pub from: Party,
    pub to: Party,
    pub form: PromptForm,
    #[serde(default)]
    pub reply_to: Option<String>,
    /// The local clients' request identity: the message id for a send, the
    /// start's own for a start.
    pub request_id: String,
    pub sent_at_ms: i64,
    /// Where the recipient's transcript ended when it was sent.
    #[serde(default)]
    pub cursor: Option<u64>,
    /// SHA-256 of the words delivered, trimmed: recognises them in the
    /// recipient's transcript when they carry no label.
    pub fingerprint: String,
    pub state: String,
    #[serde(default)]
    pub reason: Option<String>,
    /// `reason` as a code (`delivery::undelivered`, `exchanges::reason`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default)]
    pub turn: Option<Turn>,
    /// The plane was thrown back for its answer (or it is too old to be, or
    /// its turn ended with nothing to read).
    #[serde(default)]
    pub answered: bool,
    /// The message its recipient answered it with (send_message reply_to):
    /// that message's id, never its words.
    #[serde(default)]
    pub replied_by: Option<String>,
    /// The turn in progress a steer went into (`delivery: steer`). It began
    /// before the send, so its answer is looked for there, not in a turn
    /// that began after.
    #[serde(default)]
    pub steered_into: Option<String>,
    /// The relay's own name for the tool call that sent it, when it gave
    /// one: a caller whose answer was lost asks what became of the call by
    /// it, and a call that comes twice sends once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
    /// Its words ended with the reply line: the sender waits for an answer,
    /// and Agent HUD follows up when none comes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
    /// When its own turn ended with no reply, while a follow-up may be due.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<i64>,
    /// The sender's one reminder was scheduled or is no longer relevant.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reply_timeout_handled: bool,
    /// The check steered into its turn while that turn still ran was sent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checked: bool,
    /// The follow-up queued after its turn ended with no reply was sent, or
    /// is no longer owed: that end is too long ago, or its client was off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub followed: bool,
    /// On a follow-up: the message it follows up. Agent HUD sent it on the
    /// sender's behalf; it is no pass of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    /// It asked for a reply, and its sender's client takes no messages from
    /// Agent HUD: a reply to it is kept for the sender to pick up with
    /// `get_replies` (`pick_up`), not delivered.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pick_up: bool,
}
impl Message {
    /// It did not go in, as far as anyone can tell, so no turn and no answer
    /// is looked for.
    pub fn stands_still(&self) -> bool {
        let state = self.state.as_str();
        state == "expired" || state == "uncertain" || self.never_went()
    }
    /// Nothing got it: refused, withdrawn, or waiting for the person.
    pub fn never_went(&self) -> bool {
        matches!(self.state.as_str(), "refused" | "held" | "cancelled")
    }
    /// The program its Codex session was open in when it was queued, where
    /// that is known (`undelivered::held_by`).
    pub fn held_in(&self) -> Option<&str> {
        undelivered::held_by(self.code.as_deref()?)?
    }
    /// It went into the queue of a Codex session whose last turn has been
    /// stopped since, or was before, and no turn has begun after it.
    pub fn held_by_codex(&self, session: &Value) -> bool {
        self.state == "queued"
            && self.turn.is_none()
            && codex_stopped(session).is_some_and(|began| began > 0 && began < self.sent_at_ms)
    }
    /// Sent into a client's own channel (Claude Code's, Harness's), and
    /// not yet read back as taken or started (`maintain`).
    pub fn capture_due(&self) -> bool {
        self.kind == Kind::Send
            && matches!(self.state.as_str(), "queued" | "taken")
            && Provider::parse(&self.to.client).is_some_and(Provider::queues_in_channel)
    }
    /// An Agent HUD notice (no answer is awaited) whose delivery is still
    /// to be read. A sender's message keeps the look going until it is
    /// answered anyway, by which time its delivery was read.
    pub fn notice_unread(&self) -> bool {
        self.from.client == agent_hud_core::naming::surfaces::AGENT_HUD && self.capture_due()
    }
    /// A transcript answer ends the HUD flight, but only an explicit reply
    /// settles the sender's request. Never time out a still-queued delivery.
    pub fn awaits_reply(&self) -> bool {
        self.asked
            && !self.pick_up
            && !self.reply_timeout_handled
            && self.replied_by.is_none()
            && !self.stands_still()
            && (self.turn.is_some() || matches!(self.state.as_str(), "started" | "steered"))
    }
    /// Its turn ended with no reply and the follow-up is still to send.
    pub fn follow_up_due(&self) -> bool {
        self.asked && !self.followed && self.replied_by.is_none() && self.ended_at_ms.is_some()
    }
}

pub struct Journal {
    file: JournalFile,
    /// Oldest first.
    messages: Vec<Message>,
    teller: Teller,
    /// Who started which session, kept past this journal's week.
    starters: Starters,
}
impl Journal {
    pub fn load(path: PathBuf) -> Self {
        let mut starters = Starters::load(path.with_file_name("started-by.json"));
        let (file, messages) = JournalFile::open(path);
        starters.note(&messages);
        Self {
            file,
            messages,
            teller: Teller::default(),
            starters,
        }
    }
    /// Has `teller` tell of every record, these first.
    pub(crate) fn keep(&mut self, teller: Teller) {
        self.teller = teller;
        self.teller.tell(&self.messages, None);
    }
    pub(crate) fn teller(&self) -> &Teller {
        &self.teller
    }
    pub fn save(&mut self) {
        self.file.save(&mut self.messages);
        self.starters.note(&self.messages);
        self.teller.tell(&self.messages, None);
    }
    /// Adds a message, whose `words` are told on and not kept.
    pub fn add(&mut self, message: Message, words: &str) {
        let id = message.id.clone();
        self.messages.push(message);
        self.file.save(&mut self.messages);
        self.starters.note(&self.messages);
        self.teller.tell(&self.messages, Some((&id, words)));
    }
    pub fn find(&self, id: &str) -> Option<&Message> {
        self.messages.iter().find(|message| message.id == id)
    }
    /// Every message kept, oldest first.
    pub fn messages(&self) -> impl DoubleEndedIterator<Item = &Message> {
        self.messages.iter()
    }
    /// The message the relay's call `call` sent.
    pub fn by_call(&self, call: &str) -> Option<&Message> {
        self.messages
            .iter()
            .rev()
            .find(|message| message.call.as_deref() == Some(call))
    }
    /// What `session` was sent and did not refuse, newest first.
    pub fn received<'a>(
        &'a self,
        client: &'a str,
        session: &'a str,
    ) -> impl Iterator<Item = &'a Message> + 'a {
        self.messages.iter().rev().filter(move |message| {
            message.to.client == client
                && super::same_session(&message.to.session_id, session)
                && !message.never_went()
        })
    }
    /// Messages not yet answered nor ended without one, owed a follow-up,
    /// or Agent HUD notices whose delivery is still to be read from the
    /// client's channel: a notice waits for no answer, but stays `queued`
    /// for good if nothing reads that it was taken before the channel
    /// forgets it.
    pub fn pending(&self) -> bool {
        self.messages.iter().any(|message| {
            (!message.answered
                || message.follow_up_due()
                || message.notice_unread()
                || message.awaits_reply())
                && !message.stands_still()
        })
    }
    /// The ids of replies: messages that went back to the sender of the
    /// message they answer (send_message with reply_to).
    pub fn replies(&self) -> std::collections::BTreeSet<String> {
        self.messages
            .iter()
            .filter(|message| {
                message
                    .reply_to
                    .as_deref()
                    .and_then(|parent| self.find(parent))
                    .is_some_and(|parent| {
                        super::same_identity(
                            (&parent.from.client, &parent.from.session_id),
                            (&message.to.client, &message.to.session_id),
                        )
                    })
            })
            .map(|message| message.id.clone())
            .collect()
    }
    /// Sets how the message `id` stands, why, and that as a code; false
    /// when the journal has forgotten it.
    pub fn mark(
        &mut self,
        id: &str,
        state: &str,
        reason: Option<String>,
        code: Option<&str>,
    ) -> bool {
        let Some(kept) = self.messages.iter_mut().find(|kept| kept.id == id) else {
            return false;
        };
        (kept.state, kept.reason) = (state.into(), reason);
        kept.code = code.map(str::to_owned);
        self.save();
        true
    }
    /// Records `message` as sent last, whether or not the journal still has
    /// its record. Its `words` are told on only where it has not.
    pub fn again(&mut self, message: Message, words: &str) {
        if self.find(&message.id).is_none() {
            return self.add(message, words);
        }
        self.messages.retain(|kept| kept.id != message.id);
        self.messages.push(message);
        self.save();
    }
    /// `parent` was answered by `reply`; a reply to a follow-up answers the
    /// message it follows up as well.
    pub fn settle(&mut self, parent: &str, reply: &str) {
        let Some(parent) = self.messages.iter_mut().find(|m| m.id == parent) else {
            return;
        };
        parent.answered = true;
        parent.replied_by.get_or_insert_with(|| reply.to_owned());
        if let Some(followed) = parent.follows.clone() {
            if let Some(original) = self.messages.iter_mut().find(|m| m.id == followed) {
                original.answered = true;
                original.replied_by.get_or_insert_with(|| reply.to_owned());
            }
        }
    }
    pub fn messages_mut(&mut self) -> impl Iterator<Item = &mut Message> {
        self.messages.iter_mut()
    }
    /// Forgets messages older than a week; true when any went.
    pub fn prune(&mut self, now: i64) -> bool {
        let before = self.messages.len();
        self.messages
            .retain(|message| message.sent_at_ms >= now - KEPT_MS);
        self.messages.len() != before
    }
}
