//! What was sent, kept a week: who to whom, the chain and pass, where the
//! answer is. Never the words: only their fingerprint.
use agent_hud_platform::delivery::{self, PromptForm, Provider};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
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
    /// The check steered into its turn while that turn still ran was sent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checked: bool,
    /// The first definite failure already granted the running check its one retry.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub check_retry_used: bool,
    /// The follow-up queued after its turn ended with no reply was sent, or
    /// is no longer owed: that end is too long ago, or its client was off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub followed: bool,
    /// The first definite failure already granted the queued follow-up its one retry.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follow_up_retry_used: bool,
    /// On a follow-up: the message it follows up. Agent HUD sent it on the
    /// sender's behalf; it is no pass of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
}
impl Message {
    /// Its turn ended with no reply and the follow-up is still to send.
    pub fn follow_up_due(&self) -> bool {
        self.asked && !self.followed && self.replied_by.is_none() && self.ended_at_ms.is_some()
    }

    pub fn awaiting_reply_delivery(&self, now: i64) -> bool {
        self.reply_to.is_some()
            && matches!(self.state.as_str(), "queued" | "taken" | "uncertain")
            && now.saturating_sub(self.sent_at_ms) <= super::MESSAGE_WAIT_MS
    }
}

#[derive(Default, Serialize, Deserialize)]
struct File {
    messages: Vec<Message>,
}

pub struct Journal {
    path: PathBuf,
    /// Oldest first.
    messages: Vec<Message>,
    /// Backing up an unreadable journal failed. Never write to it this run.
    write_blocked: bool,
    /// A failed save leaves the in-memory changes for the next maintenance pass.
    save_error: Option<String>,
}
impl Journal {
    pub fn load(path: PathBuf) -> Self {
        let read = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<File>(&bytes).map_err(|error| error.to_string()),
            Err(error)
                if error.kind() == ErrorKind::NotFound
                    && fs::symlink_metadata(&path)
                        .is_err_and(|error| error.kind() == ErrorKind::NotFound) =>
            {
                Ok(File::default())
            }
            Err(error) => Err(error.to_string()),
        };
        let mut journal = Self {
            path,
            messages: Vec::new(),
            write_blocked: false,
            save_error: None,
        };
        match read {
            Ok(file) => journal.messages = file.messages,
            Err(error) => journal.back_up(&error),
        }
        journal
    }

    fn back_up(&mut self, read_error: &str) {
        let mut backup = self.path.as_os_str().to_os_string();
        backup.push(format!(
            ".corrupt-{}-{}",
            chrono::Utc::now().timestamp_millis(),
            uuid::Uuid::new_v4()
        ));
        let backup = PathBuf::from(backup);
        let result = fs::symlink_metadata(&self.path).and_then(|metadata| {
            if metadata.is_dir() {
                return Err(std::io::Error::other("journal path is a directory"));
            }
            fs::rename(&self.path, &backup)
        });
        match result {
            Ok(()) => eprintln!(
                "Agent HUD messaging: unreadable journal backed up at {}: {read_error}",
                backup.display()
            ),
            Err(error) => {
                self.write_blocked = true;
                eprintln!(
                    "Agent HUD messaging: keeping messages in memory; could not read {} ({read_error}) or back it up ({error})",
                    self.path.display()
                );
            }
        }
    }

    pub fn save(&mut self) -> Result<(), String> {
        if self.write_blocked {
            return Err("The unreadable message journal could not be backed up".into());
        }
        delivery::atomic_json(
            &self.path,
            &File {
                messages: self.messages.clone(),
            },
        )
        .map_err(|error| error.to_string())?;
        self.save_error = None;
        Ok(())
    }

    pub fn note_save_failure(&mut self, error: String) {
        if !self.write_blocked && self.save_error.as_ref() != Some(&error) {
            eprintln!(
                "Agent HUD messaging: could not save {}: {error}",
                self.path.display()
            );
            self.save_error = Some(error);
        }
    }

    pub fn needs_save(&self) -> bool {
        self.save_error.is_some()
    }

    pub fn persistence_failed(&self) -> bool {
        self.write_blocked || self.needs_save()
    }

    pub fn add(&mut self, message: Message) {
        self.messages.push(message);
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
                && message.state != "refused"
        })
    }
    /// Whether answers, follow-ups, or actionable delivery receipts still need work.
    pub fn pending(&self, now: i64) -> bool {
        self.messages.iter().any(|message| {
            message.awaiting_reply_delivery(now)
                || self.awaiting_follow_up_receipt(message, now)
                || ((!message.answered || message.follow_up_due())
                    && !matches!(message.state.as_str(), "refused" | "expired" | "uncertain"))
        })
    }

    fn awaiting_follow_up_receipt(&self, message: &Message, now: i64) -> bool {
        matches!(message.state.as_str(), "queued" | "taken")
            && message
                .follows
                .as_deref()
                .and_then(|id| self.find(id))
                .is_some_and(|parent| {
                    parent.replied_by.is_none()
                        && parent.ended_at_ms.is_some_and(|ended| {
                            now.saturating_sub(ended) <= super::follow_up::FOLLOW_UP_LATEST_MS
                        })
                })
            && Provider::parse(&message.to.client).is_some_and(Provider::queues_in_channel)
    }

    /// The message this reply goes back to, once it reaches its sender.
    pub fn reply_target(&self, reply: &Message) -> Option<&Message> {
        self.find(reply.reply_to.as_deref()?).filter(|parent| {
            super::same_identity(
                (&parent.from.client, &parent.from.session_id),
                (&reply.to.client, &reply.to.session_id),
            )
        })
    }

    /// Messages with a reply still in transit, including replies to their
    /// follow-ups.
    pub fn pending_reply_targets(&self, now: i64) -> BTreeSet<String> {
        self.messages
            .iter()
            .filter(|message| message.awaiting_reply_delivery(now))
            .filter_map(|message| self.reply_target(message))
            .flat_map(|parent| [Some(parent.id.clone()), parent.follows.clone()])
            .flatten()
            .collect()
    }
    /// The ids of replies: messages that went back to the sender of the
    /// message they answer (send_message with reply_to).
    pub fn replies(&self) -> BTreeSet<String> {
        self.messages
            .iter()
            .filter(|message| self.reply_target(message).is_some())
            .map(|message| message.id.clone())
            .collect()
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
