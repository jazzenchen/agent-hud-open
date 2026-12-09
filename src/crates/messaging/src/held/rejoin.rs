//! A message held because its session could not be reached goes in by
//! itself once that session takes messages again, as a Claude Code session
//! the desktop app paused does once its plugin checks in (Open #239). Agent
//! HUD tries it once, and only within a day of its sending; otherwise, and
//! after a try that did not go in, it waits for the person as before.
use super::super::*;
use super::*;

/// How long after its sending a held message may still go in by itself.
const REJOIN_MS: i64 = 24 * 60 * 60_000;

impl Held {
    /// Whether this row may go in by itself once its session can take it:
    /// nothing was ever tried for it, and it waits only because its session
    /// could not be reached.
    pub(crate) fn may_rejoin(&self, now: i64) -> bool {
        self.shown
            && self.stage == Stage::Parked
            && self.tries == 0
            && self.code.as_deref() == Some(reason::UNREACHABLE)
            && now - self.sent_at_ms < REJOIN_MS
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
        let language = language(host.snapshot);
        let loaded = self.loaded();
        for row in rows {
            let to = (&row.message.to.client, &row.message.to.session_id);
            if self.delivering_to(to.0, to.1) {
                continue;
            }
            let limit = self.preferences.limit;
            if limit.is_some_and(|limit| row.message.count > limit) {
                continue;
            }
            let Some(session) = find_in(host.snapshot, to.0, to.1) else {
                continue;
            };
            let id = session["id"].as_str().unwrap_or_default().to_owned();
            let rows = (session, host.snapshot);
            let (reachable, _) = self.reachable((to.0, &id), By::Agent, &loaded, rows, language);
            if reachable != true {
                continue;
            }
            if let Ok(pending) = self.plan_try(row, false, None, false, host, now) {
                planned.push(pending);
            }
        }
    }
}
