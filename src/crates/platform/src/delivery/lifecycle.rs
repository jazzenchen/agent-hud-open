//! Correlate committed turn facts with the original request. Only the receipt
//! persists. The collector never reads a receipt or runs a client.
use super::*;
use agent_hud_core::conversation_feed::{Fact, Role, TurnObserver};
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    path::Path,
    sync::{MutexGuard, PoisonError, Weak},
};

mod progress;
mod record;
mod recovery;
// The product and the open host can own different senders. Route writes by
// receipt directory, including writes made by asynchronous ACP callbacks.
static ACTIVE: Mutex<Vec<Weak<Lifecycle>>> = Mutex::new(Vec::new());
static START: Mutex<()> = Mutex::new(());
pub(super) fn start_guard() -> MutexGuard<'static, ()> {
    START.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(super) struct Trace {
    prompt_hash: String,
    message_id: Option<String>,
    submitted: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    started_at_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    outcome: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ended_at_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    wake_requested: bool,
}
impl Trace {
    pub(super) fn taken_without_turn(&mut self) {
        self.outcome = Some("taken".into());
    }

    pub(super) fn is_consumed(&self) -> bool {
        self.outcome.as_deref() == Some("taken")
    }

    pub(super) fn waiting_for(&self, message: &str) -> bool {
        self.message_id.as_deref() == Some(message)
            && self.turn.is_none()
            && self.started_at_ms.is_none()
            && self.outcome.is_none()
            && self.ended_at_ms.is_none()
            && !self.wake_requested
    }

    pub(super) fn new(text: &str, id: Option<&str>, submitted: u64) -> Self {
        Self {
            prompt_hash: journal::digest(text.trim().as_bytes()),
            message_id: id.map(str::to_owned),
            submitted,
            turn: None,
            started_at_ms: None,
            outcome: None,
            ended_at_ms: None,
            wake_requested: false,
        }
    }
}

#[derive(Clone)]
struct Watch {
    acp_since: Option<u64>,
    provider: Provider,
    session: String,
    trace: Trace,
    thread: Option<String>,
    request: String,
    start: bool,
    held: bool,
}
impl Watch {
    fn matches(&self, p: Provider, s: &str) -> bool {
        same(self.provider, &self.session, p, s)
    }
}

#[derive(Clone)]
struct Seen {
    provider: Provider,
    session: String,
    turn: String,
    at: Option<i64>,
    started_at_ms: Option<i64>,
    prompt: Option<String>,
    end: Option<String>,
}
#[derive(Default)]
struct Index {
    dirty: HashMap<PathBuf, (Provider, String)>,
    starting: HashMap<PathBuf, Provider>,
    reading: HashMap<PathBuf, (Provider, String)>,
    pending: HashMap<PathBuf, Watch>,
    facts: Vec<Seen>,
}
pub struct Lifecycle {
    sends: PathBuf,
    starts: PathBuf,
    index: Mutex<Index>,
}

fn same(p: Provider, id: &str, other: Provider, s: &str) -> bool {
    fn bare(id: &str, p: Provider) -> &str {
        let id = id
            .split_once(':')
            .filter(|(prefix, _)| Provider::parse(prefix) == Some(p))
            .map_or(id, |(_, tail)| tail);
        id.strip_suffix(":main").unwrap_or(id)
    }
    p == other && bare(id, p) == bare(s, p)
}
fn owner(path: &Path) -> Option<Arc<Lifecycle>> {
    ACTIVE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter_map(Weak::upgrade)
        .find(|owner| {
            path.parent()
                .is_some_and(|p| p == owner.sends || p == owner.starts)
        })
}
pub(super) fn starting(path: &Path, provider: Provider) -> impl Drop + '_ {
    struct Starting<'a>(&'a Path);
    impl Drop for Starting<'_> {
        fn drop(&mut self) {
            if let Some(owner) = owner(self.0) {
                owner.lock().starting.remove(self.0);
            }
        }
    }
    if let Some(owner) = owner(path) {
        owner.lock().starting.insert(path.to_owned(), provider);
    }
    Starting(path)
}
pub(super) fn changed(path: &Path, provider: Provider, session: &str) {
    if let Some(owner) = owner(path).filter(|_| !session.is_empty()) {
        owner
            .lock()
            .dirty
            .insert(path.to_owned(), (provider, session.into()));
    }
}
impl TurnObserver for Lifecycle {
    fn interested(&self, source: &str, session: &str) -> bool {
        let Some(p) = Provider::parse(source) else {
            return false;
        };
        let index = self.lock();
        index.starting.values().any(|provider| *provider == p)
            || index
                .dirty
                .values()
                .chain(index.reading.values())
                .any(|(provider, id)| same(*provider, id, p, session))
            || index.pending.values().any(|w| w.matches(p, session))
    }
    fn observe(
        &self,
        source: &str,
        session: &str,
        facts: &[Fact],
        started: &dyn Fn(&str) -> Option<i64>,
    ) {
        if !self.interested(source, session) {
            return;
        }
        let Some(provider) = Provider::parse(source) else {
            return;
        };
        let mut seen = Vec::new();
        for fact in facts {
            let (turn, at, prompt, end) = match fact {
                Fact::TurnStarted {
                    turn,
                    at_ms,
                    prompt: Some(text),
                    ..
                } => (turn, at_ms.or_else(|| started(turn)), Some(text), None),
                Fact::Item(item) if item.role == Role::User && item.turn.is_some() => (
                    item.turn.as_ref().unwrap(),
                    item.at_ms,
                    Some(&item.text),
                    None,
                ),
                Fact::TurnEnded {
                    turn,
                    at_ms,
                    outcome,
                } => (
                    turn,
                    *at_ms,
                    None,
                    Some(outcome.clone().unwrap_or_else(|| "ended".into())),
                ),
                _ => continue,
            };
            seen.push(Seen {
                provider,
                session: session.into(),
                turn: turn.clone(),
                at,
                // A user item can arrive mid-turn. Only use the turn's own clock.
                started_at_ms: match fact {
                    Fact::TurnStarted { .. } => at,
                    Fact::Item(_) => started(turn),
                    _ => None,
                },
                prompt: prompt.map(|text| {
                    journal::digest(crate::claude_plugin::unwrap_prompt(text).trim().as_bytes())
                }),
                end,
            });
        }
        self.lock().facts.extend(seen);
    }
}
impl Lifecycle {
    fn lock(&self) -> MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn install(clients: &LocalClients, starts: &Path) -> Arc<Self> {
        let owner = Arc::new(Self {
            sends: clients.paths.receipts.clone(),
            starts: starts.into(),
            index: Mutex::default(),
        });
        {
            let mut active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
            active.retain(|entry| {
                entry
                    .upgrade()
                    .is_some_and(|other| other.sends != owner.sends)
            });
            active.push(Arc::downgrade(&owner));
        }
        for dir in [&owner.sends, &owner.starts] {
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|s| s == "json")
                    && entry
                        .metadata()
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|m| m.elapsed().ok())
                        .is_none_or(|age| age < journal::RECEIPT_WINDOW)
                {
                    if let Some(w) = Watch::read(&path, false) {
                        owner.lock().pending.insert(path, w);
                    }
                }
            }
        }
        owner.refresh();
        owner
    }
    fn refresh(&self) {
        // Leave the interest visible while reading so the collector cannot
        // miss a fast turn between the write and this look.
        let paths = {
            let mut index = self.lock();
            index.reading = std::mem::take(&mut index.dirty);
            index.reading.keys().cloned().collect::<Vec<_>>()
        };
        for path in paths {
            let row = Watch::read(&path, true);
            let mut index = self.lock();
            index.reading.remove(&path);
            if let Some(w) = row {
                index.pending.insert(path, w);
            } else {
                index.pending.remove(&path);
            }
        }
    }

    /// Called by the existing five-second look, outside the backend and messaging locks.
    pub fn maintain<'a>(
        &self,
        clients: &LocalClients,
        starts: &SessionStarts,
        live: impl Fn(Provider, &str) -> Option<&'a Value>,
    ) {
        self.refresh();
        let (facts, mut paths) = {
            let mut index = self.lock();
            if index.pending.is_empty() && index.dirty.is_empty() && index.starting.is_empty() {
                index.facts.clear();
                return;
            }
            let paths = index
                .pending
                .iter()
                .map(|(k, w)| (w.trace.submitted, k.clone()))
                .collect::<Vec<_>>();
            let facts = std::mem::take(&mut index.facts);
            // A start can span several looks before the client gives it a session.
            let keep = facts
                .iter()
                .filter(|fact| {
                    index.starting.values().any(|p| *p == fact.provider)
                        || index
                            .dirty
                            .values()
                            .any(|(p, s)| same(*p, s, fact.provider, &fact.session))
                })
                .cloned()
                .collect();
            index.facts = keep;
            (facts, paths)
        };
        paths.sort();
        let mut claimed = HashSet::new();
        let mut wakes = HashSet::new();
        let now = millis(SystemTime::now());
        for (_, path) in paths {
            let Some(mut w) = self.lock().pending.get(&path).cloned() else {
                continue;
            };
            if w.trace.is_consumed() {
                self.lock().pending.remove(&path);
                continue;
            }
            if now.saturating_sub(w.trace.submitted) > journal::RECEIPT_WINDOW.as_millis() as u64 {
                self.lock().pending.remove(&path);
                continue;
            }
            let current = if w.held || w.trace.turn.is_some() || w.trace.message_id.is_some() {
                live(w.provider, &w.session)
            } else {
                None
            };
            let mut update = false;
            for (i, f) in facts.iter().enumerate() {
                if !w.matches(f.provider, &f.session) {
                    continue;
                }
                if let Some(outcome) = &f.end {
                    if w.trace.turn.as_ref() == Some(&f.turn) {
                        w.trace.outcome = Some(outcome.clone());
                        w.trace.ended_at_ms = f.at;
                        update = true;
                        break;
                    }
                } else if w.trace.turn.is_none()
                    && f.prompt.as_ref() == Some(&w.trace.prompt_hash)
                    && f.at.is_some_and(|at| at >= w.trace.submitted as i64)
                    && claimed.insert(i)
                {
                    w.trace.turn = Some(f.turn.clone());
                    update = true;
                }
                if w.trace.started_at_ms.is_none() && w.trace.turn.as_ref() == Some(&f.turn) {
                    if let Some(at) = f.started_at_ms {
                        w.trace.started_at_ms = Some(at);
                        update = true;
                    }
                }
            }
            if let Some((at, outcome, _)) = w.acp_since.and_then(|since| {
                clients
                    .acp
                    .as_ref()?
                    .ended_since(w.provider, &w.session, since)
            }) {
                w.trace.outcome = Some(outcome.into());
                w.trace.ended_at_ms = Some(at as i64);
                update = true;
            }
            if let Some(row) = current {
                let l = &row["liveFacts"];
                if let Some(turn) = l["turnId"].as_str() {
                    if w.trace.turn.is_none()
                        && w.trace.message_id.is_some()
                        && w.trace.message_id.as_deref() == l["delivered"].as_str()
                    {
                        w.trace.turn = Some(turn.into());
                        update = true;
                    }
                    if w.trace.turn.as_deref() == Some(turn) && w.trace.started_at_ms.is_none() {
                        if let Some(at) = l["turnStartedAt"]
                            .as_str()
                            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                        {
                            w.trace.started_at_ms = Some(at.timestamp_millis());
                            update = true;
                        }
                    }
                    if w.trace.turn.as_deref() == Some(turn)
                        && w.trace.outcome.is_none()
                        && l["endedAt"].is_string()
                    {
                        w.trace.outcome = Some(l["outcome"].as_str().unwrap_or("ended").into());
                        w.trace.ended_at_ms = l["endedAt"]
                            .as_str()
                            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                            .map(|t| t.timestamp_millis());
                        update = true;
                    }
                }
            }
            let held = w.held;
            let wake = w.recoverable(clients, starts, current);
            if held && !w.held {
                if let Some(pending) = self.lock().pending.get_mut(&path) {
                    pending.held = false;
                }
            }
            if wake.is_some() {
                w.trace.wake_requested = true;
                update = true
            }
            if update {
                match w.save(clients, &path) {
                    Ok(record::Saved::Consumed) => {
                        self.lock().pending.remove(&path);
                    }
                    Ok(_) => {
                        self.lock().pending.remove(&path);
                        if let Some(thread) = wake {
                            wakes.insert(thread);
                        }
                    }
                    Err(_) => {
                        self.lock().facts.extend(
                            facts
                                .iter()
                                .filter(|f| w.matches(f.provider, &f.session))
                                .cloned(),
                        );
                    }
                }
            }
        }
        // Save every request in the group before opening the thread.
        for thread in wakes {
            recovery::wake(clients, starts, &thread);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consumed_or_wake_requested_replies_are_no_longer_waiting() {
        let mut trace = Trace::new("reply", Some("m-1"), 1);
        assert!(trace.waiting_for("m-1"));
        assert!(!trace.waiting_for("m-2"));
        trace.taken_without_turn();
        assert!(trace.is_consumed());
        assert!(!trace.waiting_for("m-1"));

        let mut wake = Trace::new("reply", Some("m-1"), 1);
        wake.wake_requested = true;
        assert!(!wake.waiting_for("m-1"));
    }
}
