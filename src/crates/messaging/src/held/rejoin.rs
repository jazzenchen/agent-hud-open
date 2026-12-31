//! A message held because its session could not be reached goes in by
//! itself once that session takes messages again, as a Claude Code session
//! the desktop app paused does once its plugin checks in (Open #239). Agent
//! HUD tries it once, within a day unless explicitly queued. Otherwise, and
//! after a try that did not go in, it waits for the person as before.
use super::super::*;
use super::*;

/// How long after its sending a held message may still go in by itself.
const REJOIN_MS: i64 = 24 * 60 * 60_000;

impl Held {
    /// An explicit wait survives restarts. Automatic retries are limited to
    /// recent messages for which no delivery has been attempted.
    pub(crate) fn may_rejoin(&self, now: i64) -> bool {
        self.shown
            && self.stage == Stage::Parked
            && (self.code.as_deref() == Some(shown::WAITING)
                || (self.tries == 0
                    && self.code.as_deref() == Some(reason::UNREACHABLE)
                    && now - self.sent_at_ms < REJOIN_MS))
    }
}

impl Messaging {
    /// Whether a held message may still go in by itself at `now`: while
    /// agent messages are on, the look goes on for it.
    pub fn rejoining(&self, now: i64) -> bool {
        self.held.rows().iter().any(|row| row.may_rejoin(now))
    }

    /// Plans the messages whose sessions take messages again. One its
    /// sender's chain has passed on too often still waits for the person.
    pub(crate) fn plan_rejoins(
        &mut self,
        host: &Host<'_>,
        now: i64,
        planned: &mut Vec<deliver::Pending>,
    ) {
        let rows = self.held.rows().iter();
        let rows = rows.filter(|row| row.may_rejoin(now));
        let rows = rows.cloned().collect::<Vec<_>>();
        if rows.is_empty() {
            return;
        }
        let extras = self.held_targets(host, rows.iter());
        let loaded = self.loaded();
        for row in rows {
            let to = (&row.message.to.client, &row.message.to.session_id);
            if self.delivering_to(to.0, to.1) {
                continue;
            }
            let requested = row.code.as_deref() == Some(shown::WAITING);
            let limit = self.preferences.limit;
            if !requested && limit.is_some_and(|limit| row.message.count > limit) {
                continue;
            }
            if !self
                .ways(&row, host, &extras, &loaded)
                .is_some_and(|ways| ways.may_rejoin)
            {
                continue;
            }
            if let Ok(pending) = self.plan_try(row, false, None, requested, host, now) {
                planned.push(pending);
            }
        }
    }
}
