//! User decisions, expired deliveries and missing replies, told to the sender:
//! one notice for each sender, once the person has gone on to something
//! else, so ten clicks make one turn. It is no pass of its own, but stays in
//! the chain and at the pass of what it tells of: a sender that answers it
//! with another message counts on from there. A notice that cannot go in is
//! let go; `list_sent_messages` says the same.
use super::super::*;
use serde::Serialize;

const REPLY_TIMEOUT_MS: i64 = 60 * 60_000;

/// How long after the person's last decision the notice goes.
pub(crate) const QUIET_MS: i64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Outcome {
    Expired,
    NoReply,
    Sent,
    Cancelled,
    /// Let go with nobody knowing whether it went in.
    Unsure,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Told {
    pub id: String,
    pub from: Party,
    pub to: Party,
    pub chain: String,
    pub count: u32,
    pub outcome: Outcome,
    pub at_ms: i64,
}

pub(crate) struct ToldStore {
    path: PathBuf,
    rows: Vec<Told>,
}

impl ToldStore {
    pub fn load(path: PathBuf) -> Self {
        let rows = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { path, rows }
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    fn keep(&mut self, rows: Vec<Told>) {
        self.rows = rows;
        let _ = delivery::atomic_json(&self.path, &self.rows);
    }
}

impl Messaging {
    /// Schedule once, after delivery reconciliation. Skip stale reminders
    /// outside the same two hours used to track the recipient's turn.
    pub(crate) fn reply_timeouts(&mut self, now: i64) -> bool {
        let mut changed = false;
        let mut due = Vec::new();
        for message in self.journal.messages_mut().filter(|m| m.awaits_reply()) {
            let age = now - message.sent_at_ms;
            if age < REPLY_TIMEOUT_MS && self.preferences.enabled {
                continue;
            }
            message.reply_timeout_handled = true;
            changed = true;
            if self.preferences.enabled && age <= crate::flights::TRACK_MS {
                due.push(message.clone());
            }
        }
        for message in due {
            self.tell(&message, Outcome::NoReply, now);
        }
        changed
    }

    /// Keep only the latest outcome if the user acts during the quiet period.
    pub(crate) fn tell(&mut self, message: &Message, outcome: Outcome, now: i64) {
        let mut rows = std::mem::take(&mut self.told.rows);
        rows.retain(|row| row.id != message.id);
        rows.push(Told {
            id: message.id.clone(),
            from: message.from.clone(),
            to: message.to.clone(),
            chain: message.chain.clone(),
            count: message.count,
            outcome,
            at_ms: now,
        });
        self.told.keep(rows);
    }

    /// Plans the notices now due. They are let go as they are planned: one
    /// cut short is never sent twice.
    pub(crate) fn plan_told(
        &mut self,
        host: &Host<'_>,
        now: i64,
        planned: &mut Vec<deliver::Pending>,
    ) {
        if self.told.is_empty() {
            return;
        }
        let mut rows = std::mem::take(&mut self.told.rows);
        rows.retain(|row| {
            row.outcome != Outcome::NoReply
                || self
                    .journal
                    .find(&row.id)
                    .is_some_and(|m| m.replied_by.is_none() && !m.stands_still())
        });
        if !self.preferences.enabled {
            return self.told.keep(Vec::new());
        }
        let loaded = self.loaded();
        let mut left = rows.clone();
        let mut due = Vec::new();
        while let Some(first) = left.first().map(|told| told.from.clone()) {
            let from = |told: &Told| {
                same_identity(
                    (&told.from.client, &told.from.session_id),
                    (&first.client, &first.session_id),
                )
            };
            let (same, others): (Vec<_>, Vec<_>) = left.into_iter().partition(from);
            left = others;
            let quiet = same.iter().all(|told| now - told.at_ms >= QUIET_MS);
            if quiet && !self.delivering_to(&first.client, &first.session_id) {
                due.push(same);
            }
        }
        let rows = rows
            .into_iter()
            .filter(|told| !due.iter().flatten().any(|gone| gone.id == told.id))
            .collect();
        self.told.keep(rows);
        for told in due {
            if let Some(notice) = self.notice(host, &told, &loaded, now) {
                self.fly_out(None, &notice);
                planned.push(notice);
            }
        }
    }

    /// The notice of `told`, all from one sender; None where its session
    /// takes no message now.
    fn notice(
        &self,
        host: &Host<'_>,
        told: &[Told],
        loaded: &std::collections::BTreeSet<String>,
        now: i64,
    ) -> Option<deliver::Pending> {
        let language = language(host.snapshot);
        // The pass counts on from the furthest of them.
        let last = told.iter().max_by_key(|told| told.count)?;
        let client = last.from.client.as_str();
        let row = find_in(host.snapshot, client, &last.from.session_id)?;
        let session = row["id"].as_str()?.to_owned();
        let rows = (row, host.snapshot);
        let (reachable, _) = self.reachable((client, &session), By::Agent, loaded, rows, language);
        if reachable == false {
            return None;
        }
        let id = message_id();
        let lines = told
            .iter()
            .map(|told| (told.id.as_str(), &told.to, told.outcome))
            .collect::<Vec<_>>();
        let text = words::told(language, &id, &lines);
        let request = SendRequest {
            provider: Provider::parse(client)?,
            session_id: session.clone(),
            request_id: id.clone(),
            text: text.clone(),
            form: PromptForm::Labelled,
            operation: Operation::Enqueue,
            expected_turn_id: None,
            model: None,
            images: Vec::new(),
            permission: None,
            reasoning_effort: None,
        };
        let message = Message {
            id: id.clone(),
            kind: Kind::Send,
            chain: last.chain.clone(),
            count: last.count,
            // Agent HUD's own: no session sent it, so none lists it.
            from: Party {
                client: agent_hud_core::naming::surfaces::AGENT_HUD.into(),
                session_id: String::new(),
                title: None,
            },
            to: Party {
                session_id: session,
                ..last.from.clone()
            },
            form: PromptForm::Labelled,
            reply_to: None,
            request_id: id,
            sent_at_ms: now,
            cursor: None,
            fingerprint: transcript::fingerprint(&text),
            state: "queued".into(),
            reason: None,
            code: None,
            turn: None,
            // No answer to it is waited for.
            answered: true,
            replied_by: None,
            steered_into: None,
            call: None,
            asked: false,
            ended_at_ms: None,
            reply_timeout_handled: false,
            checked: false,
            followed: false,
            follows: None,
            pick_up: false,
        };
        Some(deliver::Pending {
            work: deliver::Work::Send {
                clients: self.clients.clone(),
                request,
                fallback: None,
                replaces: Default::default(),
            },
            message,
            text,
            surface: agent_hud_core::naming::surfaces::Surface::new(
                agent_hud_core::naming::surfaces::Category::Desktop,
                agent_hud_core::naming::surfaces::AGENT_HUD,
            ),
            language,
            settles: None,
            plane: None,
            draft: None,
            again: false,
            stopped: false,
        })
    }
}
