//! Messages that wait for the person: what an agent sent and its recipient
//! did not take. The HUD shows them in a bubble beside the requests, and the
//! person sends or withdraws each one; until then they stay.
//!
//! Two kinds wait here:
//! - one that went nowhere: its recipient cannot take it now, the pass limit
//!   was reached, or the client turned it down;
//! - one left in its recipient's channel that nothing there will take until
//!   the person does something, as a Cursor session that is idle. It still
//!   goes in by itself if the session takes it in time, and then leaves.
//!
//! No message may go in twice. `Stage` says what may have the words, and
//! only a `Parked` one, which nothing has, is ever sent. A queued one is
//! first taken back (`LocalClients::take_back`), and each try the person
//! asks for keeps its request id before it is made (`act`). Where nobody can
//! tell, the message says so and is never sent again.
//!
//! The words are kept in a file of its own for each message, deleted once it
//! is delivered or withdrawn.
mod act;
mod look;
mod rejoin;
mod send;
mod store;
mod takeover;
mod told;

pub use act::HeldStep;
pub(crate) use store::{shown, Held, HeldStore, Stage, RULES};
pub(crate) use told::{Outcome, ToldStore};

use super::*;
use agent_hud_platform::delivery::undelivered;
use deliver::Delivered;

/// The bubble as a flight's end: where a message that was not taken goes,
/// and where one the person sends comes from.
pub const HELD: &str = "held";

/// What an agent's message needs to wait for the person.
#[derive(Clone)]
pub(crate) struct Draft {
    /// The message queued: never a steer, whose moment has passed by then.
    pub request: SendRequest,
    /// Why its session would take nothing while it waits there, if so.
    pub stuck: Option<String>,
}

impl Messaging {
    /// The message the person already has that says what `text` says, from
    /// the same session to the same one: a sender that tries again is told
    /// of it, and it is not kept twice.
    pub(crate) fn held_already(&self, from: &Party, to: &Party, text: &str) -> Option<&Message> {
        let same = |a: &Party, b: &Party| {
            same_identity((&a.client, &a.session_id), (&b.client, &b.session_id))
        };
        // One that went in is no reason to keep another back.
        let has = |row: &&Held| row.shown && row.stage != Stage::TooLate;
        let mut rows = self.held.rows().iter().filter(has);
        rows.find(|row| {
            same(&row.message.from, from)
                && same(&row.message.to, to)
                && row.text.trim() == text.trim()
        })
        .map(|row| &row.message)
    }

    /// Keeps what became of a delivery for the person, where it is theirs: a
    /// message its recipient did not take, in its sender's own `words`. True
    /// when they see it now.
    pub(crate) fn keep(
        &mut self,
        message: &mut Message,
        draft: &Draft,
        words: &str,
        language: Language,
    ) -> bool {
        let channel = Provider::parse(&message.to.client).is_some_and(Provider::queues_in_channel);
        match message.state.as_str() {
            "refused" => {
                let why = message.reason.clone();
                let why = why.map(|reason| words::held_because(language, reason));
                self.hold(message, draft, words, 1, why, language)
            }
            "queued" if channel => self.follow_queued(message, draft, words, language),
            _ => false,
        }
    }

    /// Keeps a message that did not go in for the person. `tries`: how many
    /// request ids were used for it. False, and it is refused as it always
    /// was, when there is no room or it cannot be saved.
    pub(crate) fn hold(
        &mut self,
        message: &mut Message,
        draft: &Draft,
        words: &str,
        tries: u32,
        reason: Option<String>,
        language: Language,
    ) -> bool {
        let before = (
            message.state.clone(),
            message.reason.clone(),
            message.code.clone(),
        );
        let parked = words::held_code(language, message.reason.as_deref())
            .map(str::to_owned)
            .or_else(|| message.code.clone());
        // Refused, as its receipt reads, but did nothing get it? Its sender
        // hears the same as the person.
        let (stage, reason, code) = if tries == 0 || self.proven_unsent(message) {
            let why = reason.as_deref().unwrap_or_default();
            message.state = "held".into();
            message.reason = Some(words::held(language, why));
            (Stage::Parked, reason, parked)
        } else {
            message.state = "uncertain".into();
            message.reason = Some(words::held_unsure(language));
            message.code = Some(undelivered::MAY_HAVE_RUN.into());
            let code = message.code.clone();
            (Stage::Unsure, message.reason.clone(), code)
        };
        let row = Held {
            message: message.clone(),
            sent_at_ms: message.sent_at_ms,
            text: words.to_owned(),
            request: draft.request.clone(),
            tries,
            stage,
            at_ms: message.sent_at_ms,
            reason,
            code,
            shown: true,
            stuck_ms: None,
            rules: RULES,
        };
        let kept = self.held.add(row);
        if !kept {
            (message.state, message.reason, message.code) = before;
        }
        kept
    }

    /// Follows a message left in its recipient's channel: it waits for the
    /// person at once when its session takes nothing now, and later should
    /// that come to be so. True when it waits for them now.
    pub(crate) fn follow_queued(
        &mut self,
        message: &mut Message,
        draft: &Draft,
        words: &str,
        language: Language,
    ) -> bool {
        let mut request = draft.request.clone();
        request.request_id = message.request_id.clone();
        let told = draft.stuck.as_deref().map(|stuck| {
            let told = words::held_queued(language, stuck);
            message.reason.replace(told)
        });
        let kept = self.held.add(Held {
            message: message.clone(),
            sent_at_ms: message.sent_at_ms,
            text: words.to_owned(),
            request,
            tries: 1,
            stage: Stage::Queued,
            at_ms: message.sent_at_ms,
            reason: draft.stuck.clone(),
            code: message.code.clone(),
            shown: draft.stuck.is_some(),
            stuck_ms: None,
            rules: RULES,
        });
        if let (false, Some(before)) = (kept, told) {
            message.reason = before;
            return false;
        }
        kept && draft.stuck.is_some()
    }

    /// Whether nothing can have got the last try at `message`: it never
    /// began, or its client was not there or turned it down. Not after a
    /// failure such as a timeout, when it may have.
    pub(crate) fn proven_unsent(&self, message: &Message) -> bool {
        self.unsent_by(message, true)
    }

    /// `proven_unsent` for `row` by the rules it was kept by: before
    /// `RULES` 1, an Antigravity refusal proves nothing.
    pub(crate) fn proven_unsent_row(&self, row: &Held) -> bool {
        let trusted =
            row.rules >= RULES || provider(&row.message.to.client) != Provider::Antigravity;
        self.unsent_by(&row.message, trusted)
    }

    /// Whether `row` is offered to send again only on a refusal that proves
    /// nothing: an older Agent HUD kept it so. It is never sent again.
    pub(crate) fn doubtful(&self, row: &Held) -> bool {
        row.rules < RULES
            && row.stage == Stage::Parked
            && row.tries > 0
            && !self.proven_unsent_row(row)
    }

    /// `proven_unsent`, with a refusal counting only where `refusals`.
    fn unsent_by(&self, message: &Message, refusals: bool) -> bool {
        let Some(provider) = Provider::parse(&message.to.client) else {
            return false;
        };
        let session = &message.to.session_id;
        match self.clients.receipt(provider, session, &message.request_id) {
            Ok(None) => true,
            Ok(Some(receipt)) => proves_unsent(&receipt, refusals),
            Err(_) => false,
        }
    }

    /// Whether the person has `message` to send or cancel.
    pub(crate) fn waits(&self, message: &Message) -> bool {
        self.held.get(&message.id).is_some_and(|row| row.shown)
    }

    /// Whether a message still waits for a look: it is in a channel, being
    /// withdrawn or sent, or its sender is still to be told.
    pub fn holding(&self) -> bool {
        !self.told.is_empty() || self.held.rows().iter().any(|row| !row.stage.rests())
    }

    /// Changes whenever what the person is shown may have: for the host to
    /// tell the HUD.
    pub fn held_revision(&self) -> u64 {
        self.held.revision()
    }
}

/// Whether `receipt` proves that nothing got its message: its client was
/// not there, turned it down (where `refusals` count), or was never asked.
/// A timeout, a lost connection or an answer that could not be read proves
/// nothing: the client may have it. The one rule for sending again.
pub(crate) fn proves_unsent(receipt: &delivery::Receipt, refusals: bool) -> bool {
    match undelivered::code(receipt) {
        Some(undelivered::REFUSED) => refusals,
        Some(
            undelivered::CLIENT_CLOSED
            | undelivered::NOT_STARTED_HERE
            | undelivered::LANGUAGE_SERVER_OFF,
        ) => true,
        _ => never_tried(receipt),
    }
}

/// A failure found before any client was asked.
fn never_tried(receipt: &delivery::Receipt) -> bool {
    let reason = receipt.reason.as_deref().unwrap_or_default();
    let kind = reason.split('(').next().unwrap_or_default();
    receipt.state == DeliveryState::Failed && matches!(kind, "Unsupported" | "InvalidInput")
}

/// Whether a message was turned down for what it says or asks for, before
/// its client was asked: too long, a slash command, a model or a steer it
/// takes none of. Only its sender can put that right, so it is told why and
/// the person is not asked. So is one refused because Agent HUD has closed
/// the recipient's access (`check_open`): it never enters the bubble (owner,
/// 2026-12-03).
pub(crate) fn for_sender(delivered: &Delivered) -> bool {
    let (Delivered::Sent(Err(error)) | Delivered::Queued(Err(error), ..)) = delivered else {
        return false;
    };
    matches!(
        error.split('(').next(),
        Some("InvalidInput" | "Rejected" | "Unsupported" | "IdentityConflict")
    )
}
