//! One ephemeral owner for requests waiting on the user. Client adapters own
//! decoding/encoding; transports own connections. No request body is persisted.
use agent_hud_agents::Request;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{mpsc, Arc, Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

mod answer;
mod auto;
mod deliveries;
mod events;
pub(crate) use events::End;
mod views;

pub use auto::AutoApprove;

type Wake = Arc<dyn Fn() + Send + Sync>;

/// The deadline of a request that waits until its client stops asking.
const NEVER: i64 = i64::MAX;

#[derive(Clone)]
pub struct Requests(Arc<Shared>);

struct Shared {
    state: Mutex<State>,
    wake: Mutex<Option<Wake>>,
}
struct State {
    events: events::Events,
    epoch: u128,
    sequence: u64,
    revision: u64,
    hold_ms: u64,
    pending: VecDeque<Pending>,
    dismissed: HashSet<String>,
    reviewers: HashMap<(String, String, String), Reviewer>,
    deliveries: VecDeque<Value>,
    native_waiting: HashMap<String, HashSet<String>>,
    /// Which clients' permission requests are allowed at once.
    auto: AutoApprove,
}
struct Reviewer {
    value: Option<String>,
    at: i64,
}
// Only a handful of requests wait at a time, so the larger variant stays inline.
#[allow(clippy::large_enum_variant)]
enum Content {
    Hook(Request),
    Native(Value),
}
struct Pending {
    id: String,
    content: Content,
    created_ms: i64,
    deadline_ms: i64,
    /// It waits the time the person set (`approvalWaitMinutes`): a hook,
    /// which holds its client, or a native card registered held.
    timed: bool,
    sender: mpsc::Sender<Option<Value>>,
}
pub struct Ticket {
    pub id: String,
    pub response: mpsc::Receiver<Option<Value>>,
    pub deadline_ms: i64,
}

impl Default for Requests {
    fn default() -> Self {
        Self(Arc::new(Shared {
            state: Mutex::new(State {
                events: events::Events::default(),
                epoch: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos(),
                sequence: 0,
                revision: 0,
                hold_ms: 600_000,
                pending: VecDeque::new(),
                dismissed: HashSet::new(),
                reviewers: HashMap::new(),
                deliveries: VecDeque::new(),
                native_waiting: HashMap::new(),
                auto: AutoApprove::default(),
            }),
            wake: Mutex::new(None),
        }))
    }
}

impl Requests {
    pub fn set_waker(&self, wake: Wake) {
        *self.0.wake.lock().unwrap_or_else(PoisonError::into_inner) = Some(wake);
    }
    fn wake(&self) {
        self.dispatch_events();
        let wake = self
            .0
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = wake {
            wake();
        }
    }
    pub fn register(&self, request: Request, now_ms: i64) -> Ticket {
        let (sender, response) = mpsc::channel();
        let ticket = {
            let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.sequence = state.sequence.wrapping_add(1);
            let id = format!("hook:{}:{}:{}", request.source, state.epoch, state.sequence);
            let deadline_ms = now_ms.saturating_add(state.hold_ms as i64);
            state.open(Pending {
                id: id.clone(),
                content: Content::Hook(request),
                created_ms: now_ms,
                deadline_ms,
                timed: true,
                sender,
            });
            Ticket {
                id,
                response,
                deadline_ms,
            }
        };
        self.wake();
        ticket
    }
    /// Native adapters provide the standardized display and receive the user's
    /// standardized decision. Their source-specific reply remains in the adapter.
    /// The client asks in its own window and keeps waiting there, so the card
    /// stays until its adapter settles it (answered, or no longer asked).
    pub fn register_native(&self, id: String, view: Value, now_ms: i64) -> Option<Ticket> {
        self.native(id, view, now_ms, false)
    }
    /// A native card that waits only the time the person set, as a hook's
    /// does: for a client with no window of its own to answer in (an agent
    /// Agent HUD drives over ACP), whose request is then turned down.
    pub fn register_native_held(&self, id: String, view: Value, now_ms: i64) -> Option<Ticket> {
        self.native(id, view, now_ms, true)
    }
    fn native(&self, id: String, mut view: Value, now_ms: i64, timed: bool) -> Option<Ticket> {
        let (sender, response) = mpsc::channel();
        let ticket = {
            let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.dismissed.contains(&id) || state.pending.iter().any(|p| p.id == id) {
                return None;
            }
            // A permission its client approves automatically: allowed at
            // once, with no card, and never shown again.
            if view["kind"].as_str().unwrap_or("permission") == "permission"
                && view["requiresHuman"] != true
                && state.auto.approves(
                    view["source"].as_str().unwrap_or_default(),
                    view["client"].as_str(),
                )
            {
                state.dismissed.insert(id.clone());
                let _ = sender.send(Some(auto::allow()));
                return Some(Ticket {
                    id,
                    response,
                    deadline_ms: now_ms,
                });
            }
            let deadline_ms = if timed {
                now_ms.saturating_add(state.hold_ms as i64)
            } else {
                NEVER
            };
            view["id"] = Value::String(id.clone());
            state.open(Pending {
                id: id.clone(),
                content: Content::Native(view),
                created_ms: now_ms,
                deadline_ms,
                timed,
                sender,
            });
            Ticket {
                id,
                response,
                deadline_ms,
            }
        };
        self.wake();
        Some(ticket)
    }
    /// Gives a waiting native request its adapter's newer card, such as a
    /// reason it can only be answered in the client that changed; its wait
    /// and its ticket stay.
    pub fn refresh_native(&self, id: &str, mut view: Value) {
        let changed = {
            let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
            view["id"] = Value::String(id.into());
            match state.pending.iter_mut().find(|p| p.id == id) {
                Some(Pending {
                    content: Content::Native(shown),
                    ..
                }) if *shown != view => {
                    *shown = view;
                    state.revision = state.revision.wrapping_add(1);
                    true
                }
                _ => false,
            }
        };
        if changed {
            self.wake();
        }
    }
    pub fn cancel(&self, id: &str) {
        self.remove(id, End::Cancelled);
    }
    fn remove(&self, id: &str, end: End<'_>) {
        let removed = {
            let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
            let item = state
                .pending
                .iter()
                .position(|p| p.id == id)
                .and_then(|index| state.pending.remove(index));
            if let Some(pending) = &item {
                state
                    .events
                    .record(pending, chrono::Utc::now().timestamp_millis(), Some(end));
                state.revision = state.revision.wrapping_add(1);
            }
            item
        };
        if let Some(item) = removed {
            let _ = item.sender.send(None);
            self.wake();
        }
    }
    /// Explicit source settlement removes a dismissal as well as its live card.
    pub fn settle_native(&self, id: &str) {
        self.remove(id, End::Settled);
        self.0
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dismissed
            .remove(id);
    }
    pub fn expire(&self, now_ms: i64) {
        let expired = {
            let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
            let mut expired = Vec::new();
            let mut index = 0;
            while index < state.pending.len() {
                if state.pending[index].deadline_ms <= now_ms {
                    let item = state.pending.remove(index).expect("pending index exists");
                    if matches!(&item.content, Content::Native(_)) {
                        state.dismissed.insert(item.id.clone());
                    }
                    state.events.record(&item, now_ms, Some(End::Timeout));
                    expired.push(item);
                } else {
                    index += 1;
                }
            }
            if !expired.is_empty() {
                state.revision = state.revision.wrapping_add(1);
            }
            expired
        };
        if !expired.is_empty() {
            for item in expired {
                let _ = item.sender.send(None);
            }
            self.wake();
        }
    }
    pub fn clear(&self) {
        let (pending, changed) = {
            let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
            let changed = !state.pending.is_empty() || !state.native_waiting.is_empty();
            if changed {
                state.revision = state.revision.wrapping_add(1);
            }
            state.native_waiting.clear();
            state.dismissed.clear();
            let pending = std::mem::take(&mut state.pending);
            let now = chrono::Utc::now().timestamp_millis();
            for item in &pending {
                state.events.record(item, now, Some(End::Cleared));
            }
            (pending, changed)
        };
        for item in pending {
            let _ = item.sender.send(None);
        }
        if changed {
            self.wake();
        }
    }
    pub fn set_hold_ms(&self, hold_ms: u64) {
        let changed = {
            let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.hold_ms == hold_ms {
                false
            } else {
                state.hold_ms = hold_ms;
                for item in state.pending.iter_mut().filter(|item| item.timed) {
                    item.deadline_ms = item.created_ms.saturating_add(hold_ms as i64);
                }
                true
            }
        };
        if changed {
            self.wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A card the client asks in its own window (Antigravity, Codex Desktop,
    /// DeepSeek) outlasts the wait time: it leaves when its adapter settles it.
    #[test]
    fn a_native_card_stays_past_the_wait_time_until_it_is_settled() {
        let requests = Requests::default();
        requests.set_hold_ms(60_000);
        let question = json!({"source":"antigravity","kind":"question"});
        let ticket = requests.register_native("q".into(), question, 0).unwrap();
        requests.expire(24 * 3_600_000);
        assert_eq!(requests.views(24 * 3_600_000).len(), 1);
        assert!(ticket.response.try_recv().is_err());
        assert_eq!(requests.next_deadline(), None);
        requests.settle_native("q");
        assert!(requests.views(24 * 3_600_000).is_empty());
    }

    /// A card that shows what comes of its answer stays, and is answered
    /// once; it leaves when its adapter has shown all of it.
    #[test]
    fn a_card_that_stays_is_answered_once_and_shows_what_comes_of_it() {
        let requests = Requests::default();
        let card = json!({"source":"claude","sessionId":"s","kind":"question","stays":true,
            "archive":{"sessions":[{"source":"codex","id":"a"}]}});
        let ticket = requests.register_native("a".into(), card, 0).unwrap();
        assert_eq!(requests.waiting_at("claude", "s"), Some(0));
        let yes = json!({"kind":"archive","sessions":[{"source":"codex","id":"a"}]});
        requests.answer("a", &yes, 1).unwrap();
        assert_eq!(ticket.response.try_recv(), Ok(Some(yes.clone())));
        assert_eq!(requests.views(1)[0]["answered"], true);
        assert_eq!(requests.waiting_at("claude", "s"), None, "nobody is asked");
        assert!(requests.answer("a", &yes, 2).is_err());
        assert!(requests.answer("a", &json!({"kind":"leave"}), 2).is_err());
        requests.settle_native("a");
        assert!(requests.views(3).is_empty());
        // One that is left goes at once.
        let card = json!({"source":"claude","kind":"question","stays":true});
        let ticket = requests.register_native("b".into(), card, 4).unwrap();
        requests.answer("b", &json!({"kind":"leave"}), 5).unwrap();
        assert_eq!(ticket.response.try_recv(), Ok(None));
        assert!(requests.views(5).is_empty());
    }

    /// A held card waits the time the person set, which a change re-times,
    /// and is then taken away with no answer and never shown again.
    #[test]
    fn a_held_native_card_expires_after_the_wait_time() {
        let requests = Requests::default();
        requests.set_hold_ms(60_000);
        let call = json!({"source":"kimi","kind":"permission"});
        let ticket = requests
            .register_native_held("k".into(), call.clone(), 1_000)
            .unwrap();
        assert_eq!(requests.deadline("k"), Some(61_000));
        assert_eq!(requests.next_deadline(), Some(61_000));
        requests.set_hold_ms(180_000);
        assert_eq!(requests.next_deadline(), Some(181_000));
        requests.expire(180_999);
        assert_eq!(requests.views(180_999).len(), 1);
        requests.expire(181_000);
        assert!(requests.views(181_000).is_empty());
        assert_eq!(ticket.response.try_recv(), Ok(None));
        assert_eq!(requests.next_deadline(), None);
        assert!(requests
            .register_native_held("k".into(), call, 2_000)
            .is_none());
    }
}
