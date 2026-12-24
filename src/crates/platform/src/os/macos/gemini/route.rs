//! Join only explicitly submitted prompts to their native Chat turn. The encrypted
//! cache supplies identities, never message text. The product owns conversation storage.
use super::*;
use crate::delivery::Failure;
use agent_hud_agents::gemini::{valid_id, BUNDLE, CACHE_PATH};
use agent_hud_core::conversation_feed::{Batch, Fact, Item, Kind, Role, Sink};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{mpsc, Arc, OnceLock, RwLock, Weak},
    time::SystemTime,
};

type Snapshot = Weak<RwLock<Option<Arc<Value>>>>;
static HOST: OnceLock<(Snapshot, Sink)> = OnceLock::new();
pub fn install_gemini(latest: Snapshot, sink: Sink) {
    let _ = HOST.set((latest, sink));
}
pub(super) fn enabled(snapshot: &Value) -> bool {
    agent_hud_agents::gemini::window_access(&snapshot["settings"])
        && snapshot["providers"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|p| p["id"] == "gemini" && p["enabled"] == true && p["detected"] == true)
        })
}
pub(crate) fn available(id: Option<&str>) -> bool {
    let Some(latest) = HOST.get().and_then(|h| h.0.upgrade()) else {
        return false;
    };
    let Ok(guard) = latest.read() else {
        return false;
    };
    guard.as_ref().is_some_and(|s| {
        enabled(s)
            && id.is_none_or(|id| {
                id.strip_prefix("gemini:").is_some_and(valid_id)
                    && s["sessions"].as_array().is_some_and(|rows| {
                        rows.iter()
                            .any(|r| r["source"] == "gemini" && r["id"] == id)
                    })
            })
    }) && gemini_accessibility(false)
}
pub(crate) fn submit(
    id: Option<&str>,
    message: &str,
    origin: Option<&str>,
) -> Result<(String, String), Failure> {
    let binding = match origin {
        Some(call) => Some(
            lookup(id.unwrap_or_default(), call)
                .ok_or_else(|| Failure::Unavailable("Gemini Task binding expired".into()))?,
        ),
        None => None,
    };
    let (tx, rx) = mpsc::channel();
    let id = id.map(str::to_owned);
    let text = message.to_owned();
    std::thread::Builder::new()
        .name("gemini-chat".into())
        .spawn(move || {
            let ack = |result| {
                let _ = tx.send(result);
            };
            if let Err(reason) = chat::run(id.as_deref(), &text, binding, &ack) {
                ack(Err(if reason == chat::UNCERTAIN {
                    Failure::AcceptanceUncertain
                } else {
                    Failure::Unavailable(reason)
                }));
            }
        })
        .map_err(|e| Failure::Unavailable(e.to_string()))?;
    rx.recv().unwrap_or(Err(Failure::AcceptanceUncertain))
}

type Index = BTreeMap<String, i64>;
const INVALID: &str =
    "Gemini conversation could not be identified. Open it in Gemini Desktop and refresh.";
fn index(path: &PathBuf) -> Result<Index, String> {
    use rusqlite::{Connection, OpenFlags};
    let db =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|_| INVALID)?;
    let mut q=db.prepare("SELECT ZCHATUUID,COUNT(*) FROM ZCHATMESSAGESTOREDMODEL WHERE ZISUSERTURN=1 GROUP BY ZCHATUUID").map_err(|_|INVALID)?;
    let rows = q
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        .map_err(|_| INVALID)?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|_| INVALID.into())
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
pub(super) struct Route {
    path: PathBuf,
    before: Index,
    requested: Option<String>,
    at: i64,
    pub turn: String,
    accepted: Option<(String, i64)>,
}
fn store_path() -> Result<PathBuf, String> {
    let home = crate::os::home_dir()?;
    let mut profiles = std::fs::read_dir(home.join(CACHE_PATH))
        .map_err(|_| INVALID)?
        .flatten()
        .map(|p| p.path().join("ChatInfo2.store"))
        .filter(|p| p.is_file());
    let path = profiles.next().ok_or(INVALID)?;
    if profiles.next().is_some() {
        return Err("Multiple Gemini profiles. Cannot safely select a chat.".into());
    }
    Ok(path)
}
fn task_dir(path: &std::path::Path, raw: &str) -> Result<bool, String> {
    let profile = path.parent().and_then(|p| p.file_name()).ok_or(INVALID)?;
    Ok(crate::os::home_dir()?
        .join(".gemini/tasks/users")
        .join(profile)
        .join(raw)
        .is_dir())
}

#[derive(Clone)]
pub(super) struct Binding {
    pub id: String,
    pub anchor: u64,
    created: Instant,
}
static TASKS: std::sync::Mutex<BTreeMap<String, Binding>> = std::sync::Mutex::new(BTreeMap::new());
fn lookup(id: &str, call: &str) -> Option<Binding> {
    TASKS
        .lock()
        .ok()?
        .get(call)
        .filter(|b| b.id == id && b.created.elapsed() < Duration::from_secs(3600))
        .cloned()
}
pub(crate) fn bound(id: &str, call: &str) -> bool {
    lookup(id, call).is_some() && available(Some(id))
}
pub(super) fn bind(call: &str, id: String, anchor: u64) -> Result<String, String> {
    let mut map = TASKS.lock().map_err(|_| INVALID)?;
    map.retain(|_, v| v.created.elapsed() < Duration::from_secs(3600));
    if let Some(old) = map.get(call) {
        return if old.id == id && old.anchor == anchor {
            Ok(id)
        } else {
            Err(INVALID.into())
        };
    }
    map.insert(
        call.into(),
        Binding {
            id: id.clone(),
            anchor,
            created: Instant::now(),
        },
    );
    Ok(id)
}

// Only an outstanding user turn, including Gemini's approval event, can
// originate a tool call. An older completed task must never win by recency.
pub(super) fn pending() -> Result<Vec<String>, String> {
    use rusqlite::{Connection, OpenFlags};
    let path = store_path()?;
    let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| INVALID)?;
    let mut query = db
        .prepare(
            "SELECT ZCHATUUID FROM ZCHATMESSAGESTOREDMODEL
      WHERE ZCREATEDTIME > ?1 AND COALESCE(ZMESSAGEUUID,'') NOT GLOB 'think*'
      GROUP BY ZCHATUUID HAVING
      MAX(CASE WHEN ZISUSERTURN=1 THEN ZCREATEDTIME END) >
      COALESCE(MAX(CASE WHEN ZISUSERTURN=0 THEN ZCREATEDTIME END),0)",
        )
        .map_err(|_| INVALID)?;
    let rows = query
        .query_map([now() / 1000 - 978307200 - 300], |r| r.get::<_, String>(0))
        .map_err(|_| INVALID)?;
    let mut tasks = Vec::new();
    for raw in rows {
        let raw = raw.map_err(|_| INVALID)?;
        if valid_id(&raw) && task_dir(&path, &raw)? {
            tasks.push(format!("gemini:{raw}"));
        }
    }
    Ok(tasks)
}

impl Route {
    pub fn prepare(session: Option<&str>, task: bool) -> Result<Self, String> {
        let path = store_path()?;
        let before = index(&path)?;
        let requested = if let Some(id) = session {
            let raw = id
                .strip_prefix("gemini:")
                .filter(|v| valid_id(v))
                .ok_or(INVALID)?;
            if !before.contains_key(raw) || (task && !task_dir(&path, raw)?) {
                return Err(INVALID.into());
            }
            Some(raw.to_owned())
        } else {
            None
        };
        Ok(Self {
            path,
            before,
            requested,
            at: now(),
            turn: uuid::Uuid::new_v4().to_string(),
            accepted: None,
        })
    }
    pub fn open(&self) -> Result<i64, String> {
        let id = self.requested.as_ref().ok_or(INVALID)?;
        let url = crate::session_url(&serde_json::json!({"kind":"gemini-conversation","id":id}))
            .ok_or(INVALID)?;
        if !crate::os::open_url_in_app(BUNDLE, &url) {
            return Err(INVALID.into());
        }
        Ok(self.before[id])
    }
    pub fn check(&self) -> bool {
        let Ok(after) = index(&self.path) else {
            return false;
        };
        match &self.accepted {
            Some((id, n)) => after.get(id) == Some(n),
            None => after == self.before,
        }
    }
    pub fn observe(&mut self, prompt: &str) -> Result<Option<String>, String> {
        let after = index(&self.path)?;
        if after == self.before {
            return Ok(None);
        }
        let (id, n) = identify(&self.before, &after, self.requested.as_deref()).ok_or(INVALID)?;
        self.accepted = Some((id.clone(), n));
        self.write(vec![Fact::TurnStarted {
            turn: self.turn.clone(),
            prompt: Some(prompt.to_owned()),
            origin: None,
            at_ms: Some(self.at),
        }])?;
        Ok(Some(format!("gemini:{id}")))
    }
    fn write(&self, facts: Vec<Fact>) -> Result<(), String> {
        let (id, n) = self.accepted.as_ref().ok_or(INVALID)?;
        HOST.get().ok_or(INVALID)?.1.deliver(Batch {
            source: "gemini".into(),
            session: format!("gemini:{id}"),
            path: self.path.join(id),
            end_offset: *n as u64 * 2
                + u64::from(matches!(facts.last(), Some(Fact::TurnEnded { .. }))),
            facts,
        })
    }
    pub fn finish(&self, answer: Option<String>, accepted_task: bool) -> Result<(), String> {
        let at_ms = Some(now());
        let mut facts = vec![];
        let outcome = if let Some(text) = answer {
            facts.push(Fact::Item(Item {
                turn: Some(self.turn.clone()),
                id: self.turn.clone(),
                order: 1,
                role: Role::Assistant,
                kind: Kind::Text,
                text,
                detail: None,
                at_ms,
            }));
            "completed"
        } else if accepted_task {
            "completed"
        } else {
            "interrupted"
        };
        facts.push(Fact::TurnEnded {
            turn: self.turn.clone(),
            at_ms,
            outcome: Some(outcome.into()),
        });
        self.write(facts)
    }
}
fn identify(before: &Index, after: &Index, expected: Option<&str>) -> Option<(String, i64)> {
    let mut changes = after.iter().filter(|(id, n)| before.get(*id) != Some(*n));
    let (id, n) = changes.next()?;
    if changes.next().is_some() || !valid_id(id) || before.keys().any(|k| !after.contains_key(k)) {
        return None;
    }
    match expected {
        Some(wanted) if wanted == id && *n == before.get(id)? + 1 => Some((id.clone(), *n)),
        None if !before.contains_key(id) && *n == 1 => Some((id.clone(), *n)),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simultaneous_calls_cannot_swap_or_rebind_tasks() {
        let a = "gemini:c_1234567812345678";
        let b = "gemini:c_0000000000000000";
        let calls = [
            uuid::Uuid::new_v4().to_string(),
            uuid::Uuid::new_v4().to_string(),
        ];
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for (i, (own, other)) in [(a, b), (b, a)].into_iter().enumerate() {
                let barrier = &barrier;
                let call = &calls[i];
                let wrong = &calls[1 - i];
                scope.spawn(move || {
                    bind(call, own.into(), 42).unwrap();
                    barrier.wait();
                    assert!(lookup(own, call).is_some());
                    assert!(lookup(own, wrong).is_none());
                    assert!(lookup(other, call).is_none());
                    assert!(bind(call, other.into(), 42).is_err());
                    assert!(bind(call, own.into(), 43).is_err());
                });
            }
        });
    }

    #[test]
    fn identifies_only_one_matching_native_turn() {
        let a = "c_1234567812345678";
        let b = "c_0000000000000000";
        let one = Index::from([(a.into(), 1)]);
        let two = Index::from([(a.into(), 2)]);
        assert!(identify(&Index::new(), &one, None).is_some());
        assert!(identify(&one, &two, Some(a)).is_some());
        assert!(identify(&one, &two, Some(b)).is_none());
        assert!(identify(&one, &two, None).is_none());
        let both = Index::from([(a.into(), 2), (b.into(), 1)]);
        assert!(identify(&one, &both, Some(a)).is_none());
        assert!(identify(&one, &both, None).is_none());
    }
}
