//! An agent's connection: its transport, and what its tasks need of the
//! helper's record of their agent.
use crate::{
    agents::{Agents, Process},
    wire::{AgentCommand, ChoiceKind, PermissionAsk, TurnEnd},
};
use agent_client_protocol::{AcpAgent, AcpAgentConfig, Client, DynConnectTo, RequestCancellation};
use futures::future::{self, Either};
use serde::{de::DeserializeOwned, Serialize};
use std::{
    future::Future,
    pin::pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// Makes the transport for one agent connection: the helper starts the
/// agent's command; tests hand back an in-memory peer driven by a fake agent.
pub type Connector = Box<dyn Fn(&AgentCommand) -> DynConnectTo<Client> + Send + Sync>;

/// Starts the agent's command as a child process whose stdin and stdout
/// carry the protocol. The SDK reads its stderr as it comes, so the pipe
/// never fills, and keeps only a short tail for the error when it fails.
pub fn spawn_connector() -> Connector {
    Box::new(|command: &AgentCommand| {
        let config = AcpAgentConfig::new(&command.executable)
            .args(&command.arguments)
            .envs(&command.environment);
        DynConnectTo::new(AcpAgent::new(config))
    })
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `value` as another type of the same wire form.
fn same_form<T: DeserializeOwned>(value: &impl Serialize) -> Option<T> {
    let form = serde_json::to_value(value).ok()?;
    serde_json::from_value(form).ok()
}

/// A protocol enum's wire name ("execute").
pub fn wire_name(value: &impl Serialize) -> Option<String> {
    same_form(value)
}

/// What an option of either protocol version does when chosen.
pub fn choice_kind(kind: &impl Serialize) -> ChoiceKind {
    same_form(kind).unwrap_or(ChoiceKind::Other(String::new()))
}

/// A connection's way to the helper's record of its process.
#[derive(Clone)]
pub struct Link {
    agents: Arc<Agents>,
    command: Arc<AgentCommand>,
    pub client: Arc<str>,
    key: Arc<str>,
    id: u64,
}

impl Link {
    pub fn new(agents: &Arc<Agents>, command: &AgentCommand, key: String, id: u64) -> Self {
        Self {
            agents: agents.clone(),
            command: Arc::new(command.clone()),
            client: command.client.as_str().into(),
            key: key.into(),
            id,
        }
    }

    pub fn command(&self) -> &AgentCommand {
        &self.command
    }

    /// Changes the process's record, while it is still the agent's process.
    fn with<T>(&self, change: impl FnOnce(&mut Process) -> T) -> Option<T> {
        let mut state = self.agents.lock();
        let process = state.agents.get_mut(&*self.key);
        process.filter(|p| p.id == self.id).map(change)
    }

    /// Forgets the process when `idle` says so of it: that drops its job
    /// channel, which ends its connection.
    pub fn end(&self, idle: impl FnOnce(&Process) -> bool) {
        let mut state = self.agents.lock();
        let process = state.agents.get(&*self.key);
        if process.filter(|p| p.id == self.id).is_some_and(idle) {
            let forgotten = state.agents.remove(&*self.key);
            for (session, running) in forgotten.iter().flat_map(|p| &p.turns) {
                if *running {
                    self.agents.tell(&self.client, session, false, None);
                }
            }
        }
    }

    /// A start has its session now, or the agent made none.
    pub fn made(&self, session: Option<&str>) {
        self.with(|process| {
            process.starting -= 1;
            process
                .turns
                .extend(session.map(|session| (session.to_owned(), false)));
        });
    }

    /// A turn Agent HUD sent runs in `session` from now on, or it was turned
    /// down.
    pub fn running(&self, session: &str, running: bool, turn_id: Option<&str>) {
        self.with(|process| {
            if let Some(turn) = process.turns.get_mut(session) {
                *turn = running;
                self.agents.tell(&self.client, session, running, turn_id);
            }
        });
    }

    /// The agent's server said this of itself.
    pub fn about(&self, about: crate::wire::AgentAbout) {
        self.with(|_| self.agents.tell_about(&self.client, about));
    }

    /// Whether a second prompt went into `session` and has not ended: the
    /// turn is its now.
    pub fn steered(&self, session: &str) -> bool {
        let steers = self.with(|process| process.steers.get(session).copied());
        steers.flatten().unwrap_or(0) > 0
    }

    /// A second prompt into `session` ended, or was turned down. True when
    /// another is still under way, which the session is left to.
    pub fn steer_over(&self, session: &str) -> bool {
        let left = self.with(|process| {
            let left = process
                .steers
                .get(session)
                .map_or(0, |count| count.saturating_sub(1));
            match left {
                0 => process.steers.remove(session),
                _ => process.steers.insert(session.to_owned(), left),
            };
            left
        });
        left.unwrap_or(0) > 0
    }

    /// The turn Agent HUD sent into `session` ended so.
    pub fn ended(&self, session: &str, end: TurnEnd) {
        self.with(|process| {
            process.closing.insert(session.to_owned());
            self.agents.tell_end(&self.client, session, end);
        });
    }

    /// The order for `session` is done with, and the session closed.
    pub fn over(&self, session: &str) {
        self.with(|process| {
            if self.key != self.client {
                // Let run() drop the connection and its lock before end()
                // wakes the queue. Never reuse the process even briefly.
                process.jobs.close_channel();
                return;
            }
            process.closing.remove(session);
            if process.turns.remove(session) == Some(true) {
                self.agents.tell(&self.client, session, false, None);
            }
        });
    }

    /// Keeps the process for the grace period after an order, its command's
    /// own where it names one, and ends it when none is under way then and
    /// none was done with meanwhile.
    pub async fn rest(&self) {
        if self.key != self.client {
            return;
        }
        let rests = self.with(|process| {
            process.rests += 1;
            process.rests
        });
        let Some(rests) = rests else {
            return;
        };
        let own = self.command.grace_ms.map(Duration::from_millis);
        async_io::Timer::after(own.unwrap_or(self.agents.grace)).await;
        self.end(|process| {
            process.turns.is_empty() && process.starting == 0 && process.rests == rests
        });
    }

    /// How long an agent that shows nothing of a turn has to turn its
    /// prompt down.
    pub fn quiet(&self) -> Duration {
        self.agents.quiet
    }

    /// Has the app put `question` to the person: the chosen option's id, or
    /// None to cancel. It is withdrawn when the agent cancels its request
    /// (`cancellation`), or with this future when the connection ends.
    pub fn ask(
        &self,
        question: PermissionAsk,
        cancellation: RequestCancellation,
    ) -> impl Future<Output = Option<String>> + Send + 'static {
        let mut asked = self.agents.asks.ask(question);
        async move {
            match future::select(&mut asked.answer, pin!(cancellation.cancelled())).await {
                Either::Left((answer, _)) => answer.ok().flatten(),
                Either::Right(_) => None,
            }
        }
    }
}
