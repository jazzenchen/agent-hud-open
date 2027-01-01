//! Drives a coding agent through its own Agent Client Protocol server
//! (`kimi acp`, `agy acp`) for what its hooks and plugins cannot do: start a
//! session, or put a message into one that sits idle. Kimi Code CLI was the
//! first; Antigravity CLI's server is given a data folder of its own.
//!
//! The protocol itself is spoken by a helper, `agent-hud-acp`
//! (`src/apps/acp`), which runs the agents; here are the orders to it and
//! the events from it (`wire`). It starts with the first order. One process
//! per agent carries out every order for it, and stays up for the grace
//! period after the last one. A session is open in it only from its order
//! to its turn's end, since another client may use it between turns.
//!
//! Nothing here sets a mode or approves a tool: every permission request
//! goes to the person through [`Permissions`].
mod client;
/// A helper in memory for tests, here and in other crates' (`fixtures`).
#[cfg(any(test, feature = "fixtures"))]
pub mod fake;
mod helper;
#[cfg(test)]
mod tests;
mod wire;

use client::{Client, DEADLINE};
pub(crate) use helper::is_helper;
pub use helper::{Helper, Launch, PackagedHelper};
use std::{path::Path, sync::Arc, time::Duration};
use wire::Order;
pub use wire::{
    AcpError, AgentAbout, AgentCommand, ChoiceKind, ErrorMark, Interaction, PermissionAsk,
    PermissionChoice, SessionOption, TurnEnd,
};
pub(crate) use wire::{Image, Prompt};

/// Agent HUD's sessions in agents it drives over the protocol. One per app,
/// shared. Only `delivery` has one: what it does with it first asks Agent
/// HUD's rules (`agents::access`), which nothing here does.
pub struct Acp {
    client: Arc<Client>,
}

/// Puts an agent's permission requests to the person.
pub trait Permissions: Send + Sync {
    /// Asks the person; returns the chosen option id, or None to cancel. Is
    /// called on a thread of its own, so it may block for minutes; once
    /// `withdrawn` says so, nobody waits for the answer any more.
    fn ask(&self, ask: PermissionAsk, withdrawn: Withdrawn) -> Option<String>;
}

/// Whether the agent stopped waiting for an answer to a permission request:
/// it withdrew the request, or its connection or the helper ended.
pub struct Withdrawn(Box<dyn Fn() -> bool + Send + Sync>);

impl Withdrawn {
    pub fn new(check: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self(Box::new(check))
    }

    pub fn is_withdrawn(&self) -> bool {
        (self.0)()
    }
}

impl Acp {
    /// `grace` is how long an agent's process stays up after its last order.
    pub(crate) fn new(
        permissions: Arc<dyn Permissions>,
        launch: Arc<dyn Launch>,
        grace: Duration,
    ) -> Arc<Self> {
        Self::with_deadline(permissions, launch, grace, DEADLINE)
    }

    /// `deadline` is how long an order may take before it is given up.
    fn with_deadline(
        permissions: Arc<dyn Permissions>,
        launch: Arc<dyn Launch>,
        grace: Duration,
        deadline: Duration,
    ) -> Arc<Self> {
        Arc::new(Self {
            client: Arc::new(Client::new(permissions, launch, grace, deadline)),
        })
    }

    /// A new session in `folder` (absolute) with `text` as its first prompt,
    /// `options` set on it first.
    /// Returns the session id once the agent took the prompt; the turn runs
    /// on.
    /// An order that takes a minute is given up, here and in `send`:
    /// `Uncertain` when its words may have left for the agent.
    pub(crate) fn start(
        &self,
        command: &AgentCommand,
        folder: &Path,
        prompt: impl Into<Prompt>,
        options: &[SessionOption],
    ) -> Result<String, AcpError> {
        let session = self.client.order(|id| Order::Start {
            id,
            command: command.clone(),
            folder: folder.into(),
            prompt: prompt.into(),
            options: options.to_vec(),
        })?;
        session.ok_or_else(|| AcpError::Failed("the agent named no session".into()))
    }

    /// `text` into the existing session `session`, opened in `folder` for
    /// it, `options` set on it first (a mode the person changed it to).
    /// Returns once the agent took the prompt; the turn runs on. While a
    /// turn Agent HUD sent still runs there it refuses, so the caller can
    /// queue the text instead.
    pub(crate) fn send(
        &self,
        command: &AgentCommand,
        session: &str,
        folder: &Path,
        prompt: impl Into<Prompt>,
        options: &[SessionOption],
    ) -> Result<(), AcpError> {
        let sent = self.client.order(|id| Order::Send {
            id,
            command: command.clone(),
            session: session.into(),
            folder: folder.into(),
            prompt: prompt.into(),
            options: options.to_vec(),
        });
        sent.map(drop)
    }

    /// `text` as a second prompt into the turn Agent HUD sent that runs in
    /// `session`. Returns once the agent took it.
    pub(crate) fn steer(
        &self,
        command: &AgentCommand,
        session: &str,
        text: &str,
        expected: Option<&str>,
    ) -> Result<(), AcpError> {
        let pinned = expected.map(|turn| (command.client.as_str(), session, turn));
        let sent = self.client.order_for(pinned, |id| Order::Steer {
            id,
            command: command.clone(),
            session: session.into(),
            text: text.into(),
        });
        sent.map(drop)
    }

    /// Has `command`'s agent stop the turn an earlier run left in `session`:
    /// it is opened in `folder`, cancelled and closed.
    pub(crate) fn halt(
        &self,
        command: &AgentCommand,
        session: &str,
        folder: &Path,
    ) -> Result<(), AcpError> {
        let halted = self.client.order(|id| Order::Halt {
            id,
            command: command.clone(),
            session: session.into(),
            folder: folder.into(),
        });
        halted.map(drop)
    }

    /// Asks `client`'s agent to stop the turn Agent HUD sent that runs in
    /// `session`. False where none runs, as the helper last said: nothing
    /// is asked then. The turn's end says how it ended.
    pub(crate) fn cancel(&self, client: &str, session: &str) -> bool {
        self.client.cancel(client, session, None)
    }

    pub(crate) fn cancel_turn(&self, client: &str, session: &str, turn: &str) -> bool {
        self.client.cancel(client, session, Some(turn))
    }
    pub(crate) fn turn_id(&self, client: &str, session: &str) -> Option<String> {
        self.client.turn_id(client, session)
    }
    pub(crate) fn turns(&self, client: &str) -> Vec<(String, String)> {
        self.client.turns(client)
    }

    /// Whether a turn Agent HUD sent still runs in `session`.
    pub fn running(&self, client: &str, session: &str) -> bool {
        self.client.turn_runs(client, session)
    }

    /// What `client`'s server said of itself when it was last started in
    /// this run: its version, what it offers and how it is signed in to.
    pub fn about(&self, client: &str) -> Option<AgentAbout> {
        self.client.about(client)
    }

    /// Has `told` told, on a thread of its own, whenever a turn Agent HUD
    /// sent ends: the client and its session.
    pub(crate) fn on_idle(&self, told: client::Idle) {
        self.client.on_idle(told);
    }

    /// How the last turns Agent HUD sent into `session` ended, the oldest
    /// first, each with when the app heard of it (milliseconds).
    pub fn ends(&self, client: &str, session: &str) -> Vec<(u64, TurnEnd)> {
        self.client.ends(client, session)
    }

    /// Why no agent can be driven now, for the person: this copy of Agent
    /// HUD has no helper, has another version's, or its helper stopped
    /// twice. None while one can.
    pub fn off(&self) -> Option<String> {
        self.client.off()
    }

    /// Has the helper close every open session and end every agent, waiting
    /// a few seconds at most for it: for when the app quits.
    pub fn stop(&self) {
        self.client.stop();
    }
}
