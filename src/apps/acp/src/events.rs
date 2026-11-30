//! What the helper tells the app, and the questions it has the app ask.
use crate::wire::{AcpError, Event, Outcome, PermissionAsk};
use futures::channel::oneshot;
use std::{
    collections::HashMap,
    io::Write,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// The helper's output: one event a line, in the order they happened.
#[derive(Clone)]
pub struct Events(Arc<Mutex<Box<dyn Write + Send>>>);

impl Events {
    pub fn new(output: impl Write + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(Box::new(output))))
    }

    /// Writes `event`. Fails only once the app is gone, and then the end of
    /// the input ends the helper as well.
    pub fn tell(&self, event: &Event) {
        let mut output = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = serde_json::to_vec(event)
            .map_err(std::io::Error::from)
            .and_then(|mut line| {
                line.push(b'\n');
                output.write_all(&line)
            })
            .and_then(|()| output.flush());
    }
}

/// The orders the app waits for, by number. Each gets one reply.
pub struct Replies {
    events: Events,
    waited: Mutex<HashMap<u64, Waited>>,
}

struct Waited {
    client: String,
    /// Its words have left for the agent, or are about to, and the agent
    /// has not turned them down.
    left: bool,
}

impl Replies {
    pub fn new(events: Events) -> Arc<Self> {
        Arc::new(Self {
            events,
            waited: Mutex::default(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u64, Waited>> {
        self.waited.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where the reply to the order `id`, for `client`'s agent, goes.
    pub fn expect(self: &Arc<Self>, id: u64, client: &str) -> Reply {
        let client = client.to_owned();
        let waited = Waited {
            client,
            left: false,
        };
        self.lock().insert(id, waited);
        Reply {
            replies: self.clone(),
            id,
        }
    }

    /// Replies to the order `id`, which the app waits for no longer. The
    /// client whose agent it was for, when its words had not left.
    pub fn give_up(&self, id: u64) -> Option<String> {
        let waited = self.lock().remove(&id)?;
        self.unanswered(id, &waited, "has not answered in time");
        (!waited.left).then_some(waited.client)
    }

    /// Replies to an order nobody answered, because its agent `did` so.
    fn unanswered(&self, id: u64, waited: &Waited, did: &str) {
        let words = format!("{} {did}", waited.client);
        self.tell(
            id,
            Err(match waited.left {
                true => AcpError::Uncertain(words),
                false => AcpError::Failed(words),
            }),
        );
    }

    fn tell(&self, id: u64, outcome: Result<Option<String>, AcpError>) {
        let outcome = outcome.map_or_else(Outcome::Error, Outcome::Ok);
        self.events.tell(&Event::Reply { id, outcome });
    }
}

/// Where an order's one reply goes. Dropped before it is sent, as when the
/// agent's connection ends first, it says so.
pub struct Reply {
    replies: Arc<Replies>,
    id: u64,
}

impl Reply {
    /// The order's words are about to leave for the agent. False when the
    /// app gave the order up: then they must not.
    pub fn leave(&self) -> bool {
        match self.replies.lock().get_mut(&self.id) {
            Some(waited) => {
                waited.left = true;
                true
            }
            None => false,
        }
    }

    /// The agent turned the order's words down: it is as if they had never
    /// left, until they leave again.
    pub fn came_back(&self) {
        if let Some(waited) = self.replies.lock().get_mut(&self.id) {
            waited.left = false;
        }
    }

    pub fn send(self, outcome: Result<Option<String>, AcpError>) {
        let waited = self.replies.lock().remove(&self.id);
        if waited.is_some() {
            self.replies.tell(self.id, outcome);
        }
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        let waited = self.replies.lock().remove(&self.id);
        if let Some(waited) = waited {
            let did = "ended its connection before it answered";
            self.replies.unanswered(self.id, &waited, did);
        }
    }
}

/// The questions the app has been asked and not answered, by number.
pub struct Asks {
    events: Events,
    state: Mutex<Open>,
}

#[derive(Default)]
struct Open {
    asked: u64,
    answers: HashMap<u64, oneshot::Sender<Option<String>>>,
}

impl Asks {
    pub fn new(events: Events) -> Arc<Self> {
        Arc::new(Self {
            events,
            state: Mutex::default(),
        })
    }

    /// Has the app put `question` to the person.
    pub fn ask(self: &Arc<Self>, question: PermissionAsk) -> Asked {
        let (sender, answer) = oneshot::channel();
        let ask = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.asked += 1;
            let ask = state.asked;
            state.answers.insert(ask, sender);
            ask
        };
        self.events.tell(&Event::Ask { ask, question });
        Asked {
            asks: self.clone(),
            ask,
            answer,
        }
    }

    /// The person's answer to the question `ask`, unless it was withdrawn.
    pub fn answer(&self, ask: u64, option: Option<String>) {
        if let Some(answer) = self.take(ask) {
            let _ = answer.send(option);
        }
    }

    fn take(&self, ask: u64) -> Option<oneshot::Sender<Option<String>>> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.answers.remove(&ask)
    }
}

/// A question being asked. Dropped before its answer came, as when the
/// agent's connection ends, it is withdrawn.
pub struct Asked {
    asks: Arc<Asks>,
    ask: u64,
    pub answer: oneshot::Receiver<Option<String>>,
}

impl Drop for Asked {
    fn drop(&mut self) {
        if self.asks.take(self.ask).is_some() {
            self.asks.events.tell(&Event::Withdrawn { ask: self.ask });
        }
    }
}
