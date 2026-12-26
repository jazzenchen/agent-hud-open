//! In-memory turn store for Gemini Desktop in open-source builds (when no
//! product extension provides a persistent conversation sink/store).
use agent_hud_messaging::{StoredTurn, Turns};
use agent_hud_runtime::conversation_feed::{Batch, ConversationSink, Fact, Role};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{Mutex, PoisonError},
    time::SystemTime,
};

const MAX_SESSIONS: usize = 100;
const MAX_TURNS_PER_SESSION: usize = 50;

#[derive(Default)]
pub(crate) struct GeminiTurnStore {
    sessions: Mutex<BTreeMap<String, Vec<StoredTurn>>>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

impl ConversationSink for GeminiTurnStore {
    fn deliver(&self, batch: Batch) -> Result<(), String> {
        if batch.source != "gemini" || batch.session.is_empty() {
            return Ok(());
        }
        let mut map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        if !map.contains_key(&batch.session) && map.len() >= MAX_SESSIONS {
            if let Some(oldest) = map.keys().next().cloned() {
                map.remove(&oldest);
            }
        }
        let turns = map.entry(batch.session).or_default();
        for fact in batch.facts {
            match fact {
                Fact::TurnStarted {
                    turn,
                    prompt,
                    at_ms,
                    ..
                } => {
                    if let Some(existing) = turns.iter_mut().find(|t| t.id == turn) {
                        if prompt.is_some() {
                            existing.prompt = prompt;
                        }
                        if existing.started_at_ms.is_none() {
                            existing.started_at_ms = at_ms.or_else(|| Some(now_ms()));
                        }
                    } else {
                        turns.push(StoredTurn {
                            id: turn,
                            prompt,
                            started_at_ms: at_ms.or_else(|| Some(now_ms())),
                            ended_at_ms: None,
                            replies: Vec::new(),
                        });
                        if turns.len() > MAX_TURNS_PER_SESSION {
                            let drop_n = turns.len() - MAX_TURNS_PER_SESSION;
                            turns.drain(0..drop_n);
                        }
                    }
                }
                Fact::Item(item)
                    if item.role == Role::Assistant && !item.text.trim().is_empty() =>
                {
                    let idx = item
                        .turn
                        .as_deref()
                        .and_then(|id| turns.iter().position(|t| t.id == id))
                        .or_else(|| turns.len().checked_sub(1));
                    if let Some(i) = idx {
                        turns[i].replies.push(item.text);
                    }
                }
                Fact::TurnEnded { turn, at_ms, .. } => {
                    let idx = turns
                        .iter()
                        .position(|t| t.id == turn)
                        .or_else(|| turns.len().checked_sub(1));
                    if let Some(i) = idx {
                        turns[i].ended_at_ms = at_ms.or_else(|| Some(now_ms()));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn positions(&self) -> Result<HashMap<PathBuf, u64>, String> {
        Ok(HashMap::new())
    }
}

impl Turns for GeminiTurnStore {
    fn handles(&self, client: &str) -> bool {
        client == "gemini"
    }

    fn session_turns(
        &self,
        client: &str,
        session: &str,
        since_ms: Option<i64>,
        limit: usize,
        replies: bool,
    ) -> Option<Vec<StoredTurn>> {
        if client != "gemini" {
            return None;
        }
        let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(all) = map.get(session) else {
            return Some(Vec::new());
        };
        let mut out: Vec<StoredTurn> = match since_ms {
            Some(since) => all
                .iter()
                .filter(|t| t.started_at_ms.unwrap_or(i64::MAX) >= since)
                .take(limit)
                .cloned()
                .collect(),
            None => {
                let start = all.len().saturating_sub(limit);
                all[start..].to_vec()
            }
        };
        if !replies {
            for turn in &mut out {
                turn.replies.clear();
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_hud_runtime::conversation_feed::{Item, Kind};

    #[test]
    fn records_and_returns_gemini_turn_and_reply() {
        let store = GeminiTurnStore::default();
        assert!(store.handles("gemini"));
        assert!(!store.handles("claude"));
        assert_eq!(store.session_turns("claude", "s1", None, 10, true), None);

        store
            .deliver(Batch {
                source: "gemini".into(),
                session: "gemini:c_1234567890abcdef".into(),
                path: PathBuf::from("gemini:c_1234567890abcdef"),
                end_offset: 1,
                facts: vec![Fact::TurnStarted {
                    turn: "t-1".into(),
                    prompt: Some("hello".into()),
                    origin: None,
                    at_ms: Some(1000),
                }],
            })
            .unwrap();
        store
            .deliver(Batch {
                source: "gemini".into(),
                session: "gemini:c_1234567890abcdef".into(),
                path: PathBuf::from("gemini:c_1234567890abcdef"),
                end_offset: 2,
                facts: vec![
                    Fact::Item(Item {
                        turn: Some("t-1".into()),
                        id: "t-1".into(),
                        order: 1,
                        role: Role::Assistant,
                        kind: Kind::Text,
                        text: "你好".into(),
                        detail: None,
                        at_ms: Some(2000),
                    }),
                    Fact::TurnEnded {
                        turn: "t-1".into(),
                        at_ms: Some(2000),
                        outcome: Some("completed".into()),
                    },
                ],
            })
            .unwrap();

        let turns = store
            .session_turns("gemini", "gemini:c_1234567890abcdef", Some(500), 10, true)
            .unwrap();
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].id, "t-1");
        assert_eq!(turns[0].prompt.as_deref(), Some("hello"));
        assert_eq!(turns[0].ended_at_ms, Some(2000));
        assert_eq!(turns[0].replies, vec!["你好".to_string()]);
    }
}
