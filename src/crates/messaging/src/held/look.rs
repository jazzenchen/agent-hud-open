//! What the 5-second look does for the messages that wait for the person:
//! lets go of those delivered, and shows those that turn out to be stuck.
use super::super::*;
use super::*;

/// How long a queued message's session takes nothing before the person is
/// shown it: a plugin checks in every few seconds, and a rewake hook leaves
/// for a moment as each turn ends.
const STUCK_MS: i64 = 30_000;
/// How long a message that reads taken may still be given back or turned
/// down: a sender that claims one says more within five minutes.
pub(super) const TAKEN_MS: i64 = 6 * 60_000;

impl Messaging {
    /// True when the journal changed.
    pub(crate) fn look_at_held(&mut self, host: &Host<'_>, now: i64) -> bool {
        let older = self.look_at_older(host, now);
        let rows = self.held.rows().iter();
        let rows = rows.filter(|row| !row.stage.rests());
        let rows = rows.cloned().collect::<Vec<_>>();
        if rows.is_empty() {
            return older;
        }
        let loaded = self.loaded();
        let mut changed = older;
        for row in rows {
            let to = (&row.message.to.client, &row.message.to.session_id);
            // Its own delivery, or another into its session, is under way.
            if self.delivering_to(to.0, to.1) {
                continue;
            }
            changed |= match row.stage {
                Stage::Queued | Stage::Taken => self.look_in_channel(row, host, &loaded, now),
                Stage::Starting => false,
                // A send the app stopped in the middle of.
                Stage::Sending => self.settle_try(row, host, now),
                Stage::Parked | Stage::Unsure | Stage::TooLate => false,
            };
        }
        changed
    }

    /// The rows an older Agent HUD offered to send again, by today's rules:
    /// one it kept on an Antigravity refusal may have gone in, so it becomes
    /// one nobody can tell the fate of, never sent again. True when the
    /// journal changed.
    fn look_at_older(&mut self, host: &Host<'_>, now: i64) -> bool {
        let older = self.held.rows().iter();
        let older = older.filter(|row| row.rules < RULES && row.stage == Stage::Parked);
        let mut changed = false;
        for mut row in older.cloned().collect::<Vec<_>>() {
            let doubtful = self.doubtful(&row);
            row.rules = RULES;
            if doubtful {
                let why = words::held_unsure(language(host.snapshot));
                let why = (why, Some(undelivered::MAY_HAVE_RUN));
                changed |= self.keep_as(row, Stage::Unsure, why, host, now);
            } else {
                let _ = self.held.put(row);
            }
        }
        changed
    }

    /// How `row` stands in its recipient's channel.
    fn look_in_channel(
        &mut self,
        mut row: Held,
        host: &Host<'_>,
        loaded: &std::collections::BTreeSet<String>,
        now: i64,
    ) -> bool {
        use DeliveryState::*;
        // Its turn or its reply was found: it went in, whatever its file
        // says, and even where that is gone.
        let found = self.journal.find(&row.message.id);
        if found.is_some_and(|found| found.turn.is_some() || found.replied_by.is_some()) {
            self.held.remove(&row.message.id);
            return false;
        }
        let found_state = found.map(|found| found.state.clone()).unwrap_or_default();
        let language = language(host.snapshot);
        let provider = provider(&row.message.to.client);
        let session = row.message.to.session_id.clone();
        let Ok(receipt) = self
            .clients
            .receipt(provider, &session, &row.request.request_id)
        else {
            return false;
        };
        let state = receipt.as_ref().map(|receipt| receipt.state);
        match state {
            Some(Started | Steered | Interrupted) => {
                self.held.remove(&row.message.id);
                false
            }
            Some(Taken) if row.stage == Stage::Taken => {
                if now - row.at_ms > TAKEN_MS {
                    self.held.remove(&row.message.id);
                }
                false
            }
            Some(Taken) => {
                (row.stage, row.at_ms) = (Stage::Taken, now);
                let _ = self.held.put(row);
                false
            }
            Some(Waiting | CancelRequested | Queued) => {
                if row.stage == Stage::Taken {
                    // Given back: its channel has it again.
                    (row.stage, row.at_ms) = (Stage::Queued, now);
                    let _ = self.held.put(row);
                    return false;
                }
                self.look_stuck(row, host, loaded, now)
            }
            // Handed over by Agent HUD itself, which cannot say how it went:
            // like any other such send, its sender can look it up.
            Some(Uncertain) if found_state == "uncertain" => {
                self.held.remove(&row.message.id);
                false
            }
            // The app stopped as it left the message: the file says more, or
            // its hour passes.
            Some(Uncertain) => false,
            // Past its hour, withdrawn or turned down, and then only once
            // nothing can have it: a receipt alone does not prove that.
            Some(Expired | Cancelled | Refused | Failed) | None => {
                let request = row.request.request_id.clone();
                let at = std::time::SystemTime::now();
                match self.clients.take_back(provider, &session, &request, at) {
                    Ok(delivery::TakenBack::Yes) => {
                        let reason = words::held_expired(language, &row.message.to.client);
                        let why = (reason, Some(undelivered::NOT_TAKEN));
                        self.keep_as(row, Stage::Parked, why, host, now)
                    }
                    Ok(delivery::TakenBack::Refused(reason)) => {
                        let why = (plain(&reason), Some(undelivered::REFUSED));
                        self.keep_as(row, Stage::Parked, why, host, now)
                    }
                    Ok(delivery::TakenBack::No) => {
                        self.held.remove(&row.message.id);
                        false
                    }
                    Ok(delivery::TakenBack::NotYet) => false,
                    Ok(delivery::TakenBack::Unknown) | Err(_) => {
                        let why = (
                            words::held_unsure(language),
                            Some(undelivered::MAY_HAVE_RUN),
                        );
                        self.keep_as(row, Stage::Unsure, why, host, now)
                    }
                }
            }
        }
    }

    /// Shows a queued message once its session has taken nothing for a
    /// while. One already shown stays until it is delivered, so it does not
    /// come and go with each of the session's turns.
    fn look_stuck(
        &mut self,
        mut row: Held,
        host: &Host<'_>,
        loaded: &std::collections::BTreeSet<String>,
        now: i64,
    ) -> bool {
        if row.shown {
            return false;
        }
        let client = row.message.to.client.clone();
        // Not in the snapshot: nothing says that it takes none.
        let Some(session) = find_in(host.snapshot, &client, &row.message.to.session_id) else {
            return false;
        };
        let id = session["id"].as_str().unwrap_or_default();
        let language = language(host.snapshot);
        let rows = (session, host.snapshot);
        let (reachable, reason) = self.reachable((&client, id), By::Agent, loaded, rows, language);
        let since = (reachable != true).then(|| row.stuck_ms.unwrap_or(now));
        if since.is_some_and(|since| now - since >= STUCK_MS) {
            // What a hook could not do still holds while it waits there.
            let found = self.journal.find(&row.message.id);
            let code = found.and_then(|found| found.code.clone());
            return self.keep_as(row, Stage::Queued, (reason, code.as_deref()), host, now);
        }
        if since != row.stuck_ms {
            row.stuck_ms = since;
            let _ = self.held.put(row);
        }
        false
    }

    /// Shows `row` at `stage` with `reason`, which `code` says for a product. One the person did not see yet
    /// flies to the bubble from the session that did not take it. True when
    /// the journal changed.
    pub(crate) fn keep_as(
        &mut self,
        mut row: Held,
        stage: Stage,
        (reason, code): (String, Option<&str>),
        host: &Host<'_>,
        now: i64,
    ) -> bool {
        let language = language(host.snapshot);
        let appears = !row.shown;
        let told = match stage {
            Stage::Queued => Some(words::held_queued(language, &reason)),
            Stage::Unsure => Some(reason.clone()),
            // Its sender was told that it was queued, and it went in.
            Stage::TooLate => None,
            _ => Some(words::held(language, &reason)),
        };
        if row.stage != stage {
            (row.stage, row.at_ms) = (stage, now);
        }
        row.shown = true;
        row.reason = Some(reason);
        row.code = code.map(str::to_owned);
        // How the journal's record stands now; one that went in keeps what
        // its own look found.
        let state = match stage {
            Stage::Parked => Some("held"),
            Stage::Unsure => Some("uncertain"),
            Stage::Queued => Some("queued"),
            _ => None,
        };
        if let Some(state) = state {
            row.message.state = state.into();
            row.message.reason = told.clone();
            row.message.code = code.map(str::to_owned);
        }
        let (id, to) = (row.message.id.clone(), row.message.to.clone());
        let expired = (stage == Stage::Parked && code == Some(undelivered::NOT_TAKEN))
            .then(|| row.message.clone());
        if self.held.put(row).is_err() {
            return false;
        }
        if let Some(message) = expired {
            self.tell(&message, Outcome::Expired, now);
        }
        if appears {
            (self.fly)(flights::to_bubble(&to, &id));
        }
        state.is_some_and(|state| self.journal.mark(&id, state, told, code))
    }
}
