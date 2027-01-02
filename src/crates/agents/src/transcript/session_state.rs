//! The one state machine every agent's live log goes through: running,
//! waiting, idle or unverified, when that next changes on its own, and the
//! facts and times a session shows.
use super::live::{Call, LiveLog, Work};
use serde_json::{json, Value};

const QUIET_MS: i64 = 120_000;
const ABANDONED_MS: i64 = 1_800_000;
/// Maximum forward clock drift still treated as plausible current activity.
pub const MAX_FUTURE_SKEW_MS: i64 = 60_000;

fn plausible(at: i64, now: i64) -> bool {
    at <= now.saturating_add(MAX_FUTURE_SKEW_MS)
}

fn within_window(at: i64, now: i64, window: i64) -> bool {
    plausible(at, now) && now.saturating_sub(at) < window
}

impl LiveLog {
    /// Newest plausible lifecycle timestamp (`<= now + MAX_FUTURE_SKEW_MS`),
    /// recovering valid earlier turn, message or tool timestamps when a single
    /// record carries an anomalous future date.
    pub fn plausible_last_event(&self, now: i64) -> Option<i64> {
        let raw = self.last_event()?;
        if plausible(raw, now) {
            return Some(raw);
        }
        let turns = self
            .turns
            .iter()
            .flat_map(|turn| turn.started.into_iter().chain([turn.observed]));
        let activity = self.activity.iter().flat_map(|activity| {
            activity
                .tool_at
                .into_iter()
                .chain(activity.calls.iter().map(|call| call.at))
                .chain(activity.standing_question.iter().map(|call| call.at))
                .chain(activity.async_questions.iter().map(|call| call.at))
        });
        self.last_event
            .into_iter()
            .chain(self.last_plausible_observed)
            .chain(self.last_message_at)
            .chain(self.started_at)
            .chain(turns)
            .chain(activity)
            .filter(|at| plausible(*at, now))
            .max()
    }

    pub fn session_state(&self, now: i64, source: &str, subagents_at: Option<i64>) -> &'static str {
        if self.last_event().filter(|_| !self.is_internal).is_none() {
            // Claude and Codex record every turn, so a session of theirs with no event is unknown.
            // Sources read from a database (Antigravity) or whose session never prompted (DeepSeek)
            // carry no lifecycle: nothing says work is in flight, so they are idle, not out of date,
            // and their mark must not rest as a faded "no news" logo.
            return if self.is_internal
                || source == "codex"
                || crate::transcript::claude_lines(source)
            {
                "unverified"
            } else {
                "idle"
            };
        }
        if self.activity.as_ref().is_some_and(|activity| {
            !activity.async_questions.is_empty()
                || activity
                    .standing_question
                    .as_ref()
                    .is_some_and(|call| within_window(call.at, now, ABANDONED_MS))
        }) {
            return "waiting";
        }
        let last = self.plausible_last_event(now);
        let turn = self.turns.back();
        let fresh_child = subagents_at.is_some_and(|at| within_window(at, now, ABANDONED_MS));
        let in_flight = match turn {
            Some(turn) if !turn.running => fresh_child,
            Some(turn) => {
                last.is_some_and(|last| {
                    within_window(
                        last,
                        now,
                        if crate::transcript::claude_lines(source) && turn.started.is_none() {
                            QUIET_MS
                        } else {
                            ABANDONED_MS
                        },
                    )
                }) || fresh_child
            }
            None => last.is_some_and(|last| within_window(last, now, QUIET_MS)) || fresh_child,
        };
        if !in_flight {
            return "idle";
        }
        if self.requests(now).next().is_some() {
            "waiting"
        } else {
            "running"
        }
    }

    /// The first time after `now` at which `session_state`, or the requests
    /// this log shows, can change with no new event: a question or request
    /// lapsing, a turn going quiet or abandoned, a sub-agent going stale.
    pub fn next_change(&self, now: i64, source: &str, subagents_at: Option<i64>) -> Option<i64> {
        let mut times = self
            .expiring_requests()
            .filter(|call| plausible(call.at, now))
            .filter_map(|call| call.at.checked_add(ABANDONED_MS))
            .chain(
                subagents_at
                    .filter(|at| plausible(*at, now))
                    .and_then(|at| at.checked_add(ABANDONED_MS)),
            )
            .collect::<Vec<_>>();
        if let Some(last) = (!self.is_internal)
            .then(|| self.plausible_last_event(now))
            .flatten()
        {
            match self.turns.back() {
                Some(turn) if !turn.running => {}
                Some(turn)
                    if !(crate::transcript::claude_lines(source) && turn.started.is_none()) =>
                {
                    if let Some(due) = last.checked_add(ABANDONED_MS) {
                        times.push(due);
                    }
                }
                _ => {
                    if let Some(due) = last.checked_add(QUIET_MS) {
                        times.push(due);
                    }
                }
            }
        }
        times.into_iter().filter(|at| *at > now).min()
    }

    fn expiring_requests(&self) -> impl Iterator<Item = &Call> {
        self.activity
            .iter()
            .flat_map(|activity| activity.calls.iter().chain(&activity.standing_question))
            .filter(|call| call.request.is_some())
    }

    fn async_questions(&self) -> impl Iterator<Item = &Call> {
        self.activity
            .iter()
            .flat_map(|activity| &activity.async_questions)
    }

    fn blocking_requests(&self, now: i64) -> impl Iterator<Item = &Call> {
        self.expiring_requests()
            .filter(move |call| within_window(call.at, now, ABANDONED_MS))
    }

    fn requests(&self, now: i64) -> impl Iterator<Item = &Call> {
        self.blocking_requests(now).chain(self.async_questions())
    }

    /// Whether the session has asked its person something since `at`: a
    /// question or an approval its log still has open.
    pub fn asked_since(&self, at: i64) -> bool {
        self.expiring_requests()
            .chain(self.async_questions())
            .any(|call| call.at > at)
    }

    pub fn clock_fingerprint(&self, now: i64) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        for call in self.requests(now) {
            call.id.hash(&mut hash);
        }
        hash.finish()
    }

    pub fn facts(
        &self,
        id: &str,
        source: &str,
        now: i64,
        subagents_at: Option<i64>,
    ) -> Option<Value> {
        let turn = self.turns.back();
        let observed = self.last_event().into_iter().chain(subagents_at).max()?;
        let child_working = subagents_at.is_some();
        let request = |call: &Call, blocking: bool| {
            let mut row = json!({"id":format!("log:{source}:{id}:{}",call.id),"sessionId":id,"kind":call.request,"at":crate::iso(call.at)});
            if !blocking {
                row["isBlocking"] = json!(false);
            }
            if call.request.as_deref() == Some("question") {
                if source == "codex" {
                    row["itemId"] = if blocking {
                        json!(call.id)
                    } else {
                        row["questionItemId"] = json!(call.id);
                        call.questions
                            .first()
                            .map(|q| q["itemId"].clone())
                            .unwrap_or_default()
                    };
                }
                if !call.questions.is_empty() {
                    row["questions"] = json!(call.questions);
                }
            }
            row
        };
        let requests = self
            .blocking_requests(now)
            .map(|c| request(c, true))
            .chain(self.async_questions().map(|c| request(c, false)))
            .collect::<Vec<_>>();
        let activity = self.activity.as_ref().map(|activity| {
            let open = activity.calls.iter().rev().find(|call| call.work.is_some_and(Work::shown)).or_else(|| activity.calls.last());
            json!({"work":activity.work,"openCall":open.map(|call| json!({"work":call.work,"at":crate::iso(call.at)})),"toolAt":activity.tool_at.and_then(crate::iso),"delegating":subagents_at.is_some() || activity.calls.iter().any(|call|call.work==Some(Work::Agents)),"awaitsModel":activity.awaits_model(),"retrying":activity.retrying,"compactingSince":null})
        });
        let turn_id = turn.and_then(|turn| {
            turn.id.clone().or_else(|| {
                (!turn.running && turn.outcome.as_deref() == Some("completed"))
                    .then(|| format!("completed-{}", turn.observed))
            })
        });
        Some(
            json!({"turnId":turn_id,"turnStartedAt":turn.and_then(|turn|turn.started).and_then(crate::iso),"outcome":turn.filter(|turn|!turn.running && !child_working).and_then(|turn|turn.outcome.as_ref()),"endedAt":turn.filter(|turn|!turn.running && !child_working).and_then(|turn|crate::iso(turn.observed)),"message":turn.and_then(|turn|turn.message.as_ref()),"limitedUntil":turn.and_then(|turn|turn.limited_until).and_then(crate::iso),"observedAt":crate::iso(observed),"lastEventAt":crate::iso(observed),"activity":activity,"requests":requests}),
        )
    }

    pub fn activity_at(&self, fallback: Option<i64>, child: Option<i64>) -> Option<i64> {
        self.last_event()
            .into_iter()
            .chain(child)
            .max()
            .or(fallback)
    }

    pub fn started_at(&self) -> Option<i64> {
        self.started_at
            .or_else(|| self.turns.front().and_then(|turn| turn.started))
    }

    pub fn last_event(&self) -> Option<i64> {
        self.last_event
            .into_iter()
            .chain(self.turns.back().map(|turn| turn.observed))
            .max()
    }
}

#[cfg(test)]
#[path = "session_state_tests.rs"]
mod tests;
