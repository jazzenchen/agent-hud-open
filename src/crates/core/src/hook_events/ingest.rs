//! Taking hook events in: dropping evidence past its window, and keeping
//! the newest event of each kind a client's hooks report for a session.
use super::{valid, HookEvidence, COMPACTION, DAY, FUTURE};
use agent_hud_agents::{HookEvent, COMPLETION_SOURCES};

const ANSWERS: usize = 2;
const ANSWER_KEEP_MS: i64 = 2 * 3_600_000 + 10 * 60_000;

fn newer(slot: &mut Option<HookEvent>, event: &HookEvent) -> bool {
    if slot.as_ref().is_some_and(|old| {
        old.at_ms > event.at_ms || (old.at_ms == event.at_ms && old.data == event.data)
    }) {
        return false;
    }
    *slot = Some(event.clone());
    true
}
fn newer_observation(slot: &mut Option<HookEvent>, event: &HookEvent) -> bool {
    let mut merged = event.clone();
    if let Some(old) = slot.as_ref() {
        let same_turn = old.data["turnId"] == event.data["turnId"]
            || event.data["turnId"].is_null()
            || old.data["turnId"].is_null();
        if same_turn {
            // A fresh prompt (or a hand-over delivery) starts new attribution:
            // only the folder carries over, never the previous message's id,
            // words or answer.
            let fresh = !merged.data["prompt"].is_null() || !merged.data["delivered"].is_null();
            let keys: &[&str] = if event.source != "trae-cn" {
                &["prompt", "message", "turnId", "startedAtMs"]
            } else if fresh {
                &["workspace"]
            } else {
                &[
                    "prompt",
                    "message",
                    "turnId",
                    "startedAtMs",
                    "delivered",
                    "workspace",
                ]
            };
            for key in keys {
                if merged.data[key].is_null() && !old.data[key].is_null() {
                    merged.data[key] = old.data[key].clone();
                }
            }
        }
    }
    newer(slot, &merged)
}

impl HookEvidence {
    pub(crate) fn ingest(&mut self, events: &[HookEvent], now: i64) -> bool {
        let mut changed = false;
        self.completions
            .retain(|_, at| *at > now.saturating_sub(30 * DAY));
        for entry in self
            .sessions
            .values_mut()
            .flat_map(|sessions| sessions.values_mut())
        {
            for (slot, retention) in [
                (&mut entry.attention, DAY),
                (&mut entry.compaction, COMPACTION),
                (&mut entry.completion, 30 * DAY),
                (&mut entry.observation, 30 * DAY),
            ] {
                if slot
                    .as_ref()
                    .is_some_and(|event| !valid(event, now, retention))
                {
                    *slot = None;
                    changed = true;
                }
            }
        }
        self.sessions.retain(|_, sessions| {
            sessions.retain(|_, s| {
                s.origin.is_some()
                    || s.delivery.is_some()
                    || s.attention.is_some()
                    || s.compaction.is_some()
                    || s.completion.is_some()
                    || s.observation.is_some()
            });
            !sessions.is_empty()
        });
        for event in events {
            if event.source.is_empty()
                || event.session_id.is_empty()
                || !event.data.is_object()
                || event.at_ms > now.saturating_add(FUTURE)
                // Origin is the latest persistent host observation, not a lease.
                // Its explicit no-target record must also survive across restarts,
                // and so must a delivery, which names a session's first prompt.
                || (!matches!(event.kind.as_str(), "origin" | "delivery")
                    && !valid(event, now, 30 * DAY))
            {
                continue;
            }
            // What each client's hooks report, from its descriptor.
            let hooks = agent_hud_agents::hooks::hooks_by_id(&event.source);
            let supported = match event.kind.as_str() {
                "origin" => hooks.is_some_and(|hooks| hooks.origin.is_some()),
                "delivery" => agent_hud_agents::by_id(&event.source).is_some(),
                "session-observation" | "session-forget" => {
                    agent_hud_agents::by_id(&event.source)
                        .is_some_and(|agent| agent.observer.is_some())
                        || hooks.is_some_and(|hooks| {
                            hooks.completion.as_ref().is_some_and(|c| c.begin.is_some())
                        })
                }
                "attention" => hooks.is_some_and(|hooks| hooks.attention),
                "compaction" => hooks.is_some_and(|hooks| hooks.compaction.is_some()),
                "completion" => COMPLETION_SOURCES.contains(&event.source.as_str()),
                _ => false,
            };
            if !supported {
                continue;
            }
            if event.kind == "attention" && !valid(event, now, DAY)
                || event.kind == "compaction" && !valid(event, now, COMPACTION)
            {
                continue;
            }
            if event.kind == "completion" {
                let Some(turn) = event.data["turnId"].as_str().filter(|s| !s.is_empty()) else {
                    continue;
                };
                let key = (event.source.clone(), event.session_id.clone(), turn.into());
                if self.completions.contains_key(&key) {
                    continue;
                }
                self.completions.insert(key, event.at_ms);
            }
            let entry = self
                .sessions
                .entry(event.source.clone())
                .or_default()
                .entry(event.session_id.clone())
                .or_default();
            changed |= match event.kind.as_str() {
                "origin" => newer(&mut entry.origin, event),
                "delivery" => newer(&mut entry.delivery, event),
                "attention" => newer(&mut entry.attention, event),
                "compaction" => newer(&mut entry.compaction, event),
                "completion" if event.source != "trae-cn" => newer(&mut entry.completion, event),
                "completion" => {
                    let mut completion = event.clone();
                    if let Some(observed) = entry
                        .observation
                        .as_ref()
                        .filter(|observed| observed.at_ms <= event.at_ms)
                    {
                        for key in ["delivered", "prompt", "startedAtMs", "workspace"] {
                            if completion.data[key].is_null() && !observed.data[key].is_null() {
                                completion.data[key] = observed.data[key].clone();
                            }
                        }
                    }
                    let completed_id = completion.data["delivered"]
                        .as_str()
                        .filter(|id| !id.is_empty())
                        .map(str::to_owned);
                    let duplicate = completed_id.as_ref().is_some_and(|id| {
                        entry
                            .answers
                            .iter()
                            .any(|answer| answer.data["delivered"].as_str() == Some(id))
                    });
                    let mut added = if duplicate {
                        false
                    } else {
                        newer(&mut entry.completion, &completion)
                    };
                    if !duplicate {
                        entry
                            .answers
                            .retain(|answer| answer.at_ms > now.saturating_sub(ANSWER_KEEP_MS));
                        if completed_id.is_some()
                            && completion.data["message"]
                                .as_str()
                                .is_some_and(|text| !text.trim().is_empty())
                        {
                            // The first Stop answer for a delivery is final;
                            // a repeated Stop never rewrites it (or the
                            // live completion it belongs to).
                            entry.answers.push(completion);
                            entry.answers.sort_by_key(|answer| answer.at_ms);
                            if entry.answers.len() > ANSWERS {
                                let extra = entry.answers.len() - ANSWERS;
                                entry.answers.drain(0..extra);
                            }
                            added = true;
                        }
                    }
                    added
                }
                "session-observation" => {
                    let mut added = false;
                    if event.source == "trae-cn"
                        && event.data["prompt"]
                            .as_str()
                            .is_some_and(|text| !text.trim().is_empty())
                        && event.data["delivered"]
                            .as_str()
                            .is_some_and(|id| !id.is_empty())
                    {
                        let previous = entry
                            .observation
                            .as_ref()
                            .and_then(|old| old.data["delivered"].as_str())
                            .map(str::to_owned);
                        if previous.is_some()
                            && previous.as_deref() != event.data["delivered"].as_str()
                        {
                            entry.handoff = true;
                            added = true;
                        }
                    }
                    added |= newer_observation(&mut entry.observation, event);
                    added
                }
                "session-forget"
                    if entry
                        .observation
                        .as_ref()
                        .is_some_and(|old| old.data["turnId"] == event.data["turnId"]) =>
                {
                    entry.observation = None;
                    true
                }
                _ => false,
            };
        }
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }
}
