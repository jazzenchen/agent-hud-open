//! What the person is shown of the messages that wait for them, and what
//! they do with one. Who asks stays the agent whose words they are
//! (`By::Agent`): a click passes no rule that is closed to agents.
use super::super::*;
use super::*;
use agent_hud_platform::delivery::Takeover;
use std::time::{Duration, Instant, SystemTime};

/// The most of a message's words the person is shown.
const SHOWN_TEXT: usize = 20_000;
/// The longest the bubble waits for the app's index to say whether a
/// session it no longer lists is archived.
const ARCHIVED_WAIT: Duration = Duration::from_millis(500);

/// What a click leaves to do.
pub enum HeldStep {
    Done,
    /// A delivery into the same session is under way: try again once it ends.
    Wait,
    /// Its session to take over with the lock let go, so that the message can
    /// be sent. Where that fails, `not_taken` is what the person is told.
    Take(SessionTarget),
    /// Words to hand over with the lock let go, then `finish`.
    Deliver(Box<deliver::Pending>),
}

/// How a message nothing has could be sent now.
pub(super) struct Ways {
    pub steer: bool,
    /// Why its session would take nothing while it is queued, if so.
    pub stuck: Option<String>,
}

impl Messaging {
    /// The messages that wait for the person, newest first, each with what
    /// they can do with it now.
    pub fn held_view(&mut self, host: &Host<'_>) -> Value {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        let shown = |row: &&Held| row.shown && row.stage != Stage::Taken;
        if !self.held.rows().iter().any(|row| shown(&row)) {
            return json!({"messages": []});
        }
        let extras = self.live_extras(host);
        self.sync_targets(host, &extras);
        let loaded = self.loaded();
        let rows = self.held.rows().iter().rev().filter(shown).map(|row| {
            let Message { id, from, to, .. } = &row.message;
            let ways = self.ways(row, host, &extras, &loaded);
            // A session archived since takes nothing, and taking it over
            // would bring it back: the row says so and offers neither.
            let archived = ways.is_none() && self.archived_to(row, host, &extras);
            let takeover = match archived {
                true => None,
                false => self.held_takeover(row, ways.is_some()),
            };
            let actions = self.actions(row, host, ways.as_ref(), takeover.as_ref());
            // Why it waits, for the person's screen to word; the reason is
            // its sender's, never shown.
            let code = match archived {
                true => shown::ARCHIVED.to_owned(),
                false => row.shown_code(),
            };
            json!({
                "id": id,
                "sentAtMs": row.sent_at_ms,
                "from": {"client": from.client, "title": from.title},
                "to": {"client": to.client, "title": to.title, "sessionId": to.session_id},
                "text": row.text.chars().take(SHOWN_TEXT).collect::<String>(),
                "code": code,
                "stage": row.stage,
                "actions": actions,
                "takeover": takeover,
            })
        });
        json!({"messages": rows.collect::<Vec<_>>()})
    }

    fn actions(
        &self,
        row: &Held,
        host: &Host<'_>,
        ways: Option<&Ways>,
        takeover: Option<&Takeover>,
    ) -> Vec<&'static str> {
        let mut actions = Vec::new();
        // A session another program let go of is taken over first, where
        // nothing else would send the message.
        if takeover.is_some_and(|takeover| takeover.may_take()) {
            actions.push("takeOver");
        }
        if let Some(ways) = ways {
            if ways.steer {
                actions.push("steer");
            }
            actions.push("queue");
        }
        let to = &row.message.to;
        let known = find_in(host.snapshot, &to.client, &to.session_id).is_some();
        let last = match row.stage {
            Stage::Queued | Stage::Parked => "cancel",
            Stage::Unsure | Stage::TooLate => "dismiss",
            Stage::Taken | Stage::Withdrawing | Stage::Sending => return Vec::new(),
        };
        if known {
            actions.push("open");
        }
        actions.push(last);
        actions
    }

    /// How `row` could be sent now; None when it cannot be. Only a message
    /// nothing has is ever sent.
    pub(super) fn ways(
        &self,
        row: &Held,
        host: &Host<'_>,
        extras: &[Value],
        loaded: &std::collections::BTreeSet<String>,
    ) -> Option<Ways> {
        if row.stage != Stage::Parked || !self.preferences.enabled || self.doubtful(row) {
            return None;
        }
        let client = row.message.to.client.as_str();
        let provider = Provider::parse(client)?;
        let session = find_in_any(host.snapshot, extras, client, &row.message.to.session_id)?;
        let id = session["id"].as_str()?;
        let language = language(host.snapshot);
        let rows = (session, host.snapshot);
        let (reachable, reason) = self.reachable((client, id), By::Agent, loaded, rows, language);
        if reachable == false {
            return None;
        }
        Some(Ways {
            // The person's click is the person asking for the steer, into a
            // Codex turn as any other (Open #86).
            steer: self.steerable(client, id, session, loaded, language).0,
            stuck: (reachable.is_null() && provider.queues_in_channel()).then_some(reason),
        })
    }

    /// Whether `row`'s session was archived since it was written to: one the
    /// lists leave out is looked up in the app's index, no longer than
    /// `ARCHIVED_WAIT`, which then says nothing of it.
    fn archived_to(&self, row: &Held, host: &Host<'_>, extras: &[Value]) -> bool {
        if !matches!(row.stage, Stage::Parked | Stage::Queued) || self.doubtful(row) {
            return false;
        }
        let to = &row.message.to;
        if let Some(session) = find_in_any(host.snapshot, extras, &to.client, &to.session_id) {
            return session["archived"] == true;
        }
        let now = Instant::now();
        let index = &self.extra_cache;
        let head = index.session_detail(
            host,
            &to.client,
            &to.session_id,
            now,
            Some(now + ARCHIVED_WAIT),
        );
        head.is_some_and(|session| session["archived"] == true)
    }

    /// The person's click on the message `id`: `queue`, `steer`, `cancel`,
    /// or `dismiss` for one nobody can tell the fate of.
    pub fn held_act(
        &mut self,
        id: &str,
        action: &str,
        host: &Host<'_>,
        now: i64,
    ) -> Result<HeldStep> {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        let language = language(host.snapshot);
        // Gone meanwhile: delivered, or handled on another screen.
        let Some(row) = self.held.get(id).filter(|row| row.shown).cloned() else {
            return Err(words::held_gone(language));
        };
        match (action, row.stage) {
            ("cancel", Stage::Queued) => {
                let to = &row.message.to;
                if self.delivering_to(&to.client, &to.session_id) {
                    return Ok(HeldStep::Wait);
                }
                self.withdraw(row, host, now)?;
                Ok(HeldStep::Done)
            }
            ("cancel", Stage::Parked) => {
                self.decided(&row, Outcome::Cancelled, language, now);
                Ok(HeldStep::Done)
            }
            ("dismiss", Stage::Unsure) => {
                self.decided(&row, Outcome::Unsure, language, now);
                Ok(HeldStep::Done)
            }
            ("dismiss", Stage::TooLate) => {
                self.held.remove(id);
                Ok(HeldStep::Done)
            }
            ("queue" | "steer", Stage::Parked) => self.send_held(row, action == "steer", host, now),
            // Never into a session archived since the row was shown.
            ("takeOver", Stage::Parked | Stage::Queued) if !self.archived_to(&row, host, &[]) => {
                self.held_session(&row, language)
            }
            _ => Err(words::held_changed(language)),
        }
    }

    /// Withdraws a message its recipient's channel has. Kept as being
    /// withdrawn before that is tried, so a look goes on with it. One that
    /// went in first stays to say so.
    pub(crate) fn withdraw(&mut self, mut row: Held, host: &Host<'_>, now: i64) -> Result<()> {
        let language = language(host.snapshot);
        let provider = provider(&row.message.to.client);
        if row.stage != Stage::Withdrawing {
            (row.stage, row.at_ms) = (Stage::Withdrawing, now);
            self.held.put(row.clone())?;
        }
        let (session, request) = (&row.message.to.session_id, &row.request.request_id);
        let taken = self
            .clients
            .take_back(provider, session, request, SystemTime::now());
        match taken {
            Ok(delivery::TakenBack::Yes | delivery::TakenBack::Refused(_)) => {
                self.decided(&row, Outcome::Cancelled, language, now);
                Ok(())
            }
            Ok(delivery::TakenBack::No) => {
                // Taken, but not yet in: it may still be given back or turned
                // down, and is then withdrawn after all.
                let receipt = self.clients.receipt(provider, session, request);
                let taking = matches!(receipt, Ok(Some(r)) if r.state == DeliveryState::Taken);
                if !taking || now - row.at_ms > look::TAKEN_MS {
                    let why = (words::held_taken(language), None);
                    self.keep_as(row, Stage::TooLate, why, host, now);
                }
                Ok(())
            }
            Ok(delivery::TakenBack::NotYet) => Ok(()),
            Ok(delivery::TakenBack::Unknown) | Err(_) => {
                let why = (
                    words::held_unsure(language),
                    Some(undelivered::MAY_HAVE_RUN),
                );
                self.keep_as(row, Stage::Unsure, why, host, now);
                Ok(())
            }
        }
    }

    /// Lets a message go as the person decided, and notes it for its sender.
    /// A cancelled one says why wherever its sender looks (`get_replies`,
    /// `list_sent_messages`).
    fn decided(&mut self, row: &Held, outcome: Outcome, language: Language, now: i64) {
        if outcome == Outcome::Cancelled {
            let code = Some(undelivered::CANCELLED);
            let why = Some(words::held_cancelled(language));
            self.journal.mark(&row.message.id, "cancelled", why, code);
        }
        self.held.remove(&row.message.id);
        self.tell(&row.message, outcome, now);
    }
}
