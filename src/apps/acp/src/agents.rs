//! The agents this helper runs: one process each, on a thread of its own,
//! for every order for that agent. A session is open in it only for its
//! order (`turns`). The process stays up for the grace period after the
//! last one, so that the next need not start it again.
//!
//! The agent picks the protocol version. Each process is first spoken to in
//! v2; an agent that answers with v1 is started again and spoken to in v1,
//! and from then on, for the rest of this run, straight away.
mod stops;

use crate::{
    events::{Asks, Events, Reply},
    link::{Connector, Link},
    v1, v2,
    wire::{AcpError, AgentCommand, Event, SessionOption},
};
use futures::{
    channel::{mpsc, oneshot},
    future::{self, Either},
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    pin::pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// How long quitting gives the agents to close their sessions and exit, and
/// then to be gone once their processes are killed.
const CLOSE_WAIT: Duration = Duration::from_secs(4);
const KILL_WAIT: Duration = Duration::from_millis(500);

/// What an agent's connection is asked to do.
pub enum Job {
    /// A new session in `folder`, `text` its first prompt; replied to with
    /// its id once the agent took that.
    Start {
        folder: PathBuf,
        prompt: crate::wire::Prompt,
        options: Vec<SessionOption>,
        reply: Reply,
    },
    /// `text` into the existing `session`; replied to once the agent took
    /// it.
    Send {
        session: String,
        folder: PathBuf,
        prompt: crate::wire::Prompt,
        options: Vec<SessionOption>,
        reply: Reply,
    },
    /// Open this session, cancel the turn another run left in it, and
    /// close it; replied to once that is done.
    Halt {
        session: String,
        folder: PathBuf,
        reply: Reply,
    },
    /// `text` as a second prompt into the turn that runs in this open
    /// session; replied to once the agent took it.
    Steer {
        session: String,
        text: String,
        reply: Reply,
    },
    /// Stop the turn that runs in this session.
    Cancel(String),
    /// Close these sessions and end the connection: the helper exits.
    Stop(Vec<String>),
}

pub type Jobs = mpsc::UnboundedReceiver<Job>;

pub struct Agents {
    pub asks: Arc<Asks>,
    /// How long a process stays up after its last order.
    pub grace: Duration,
    /// How long an agent that shows nothing of a turn has to turn its
    /// prompt down.
    pub quiet: Duration,
    events: Events,
    connect: Connector,
    state: Mutex<State>,
}

#[derive(Default)]
pub struct State {
    pub agents: HashMap<String, Process>,
    /// Agents that answered a v2 `initialize` with v1, spoken to in v1 for
    /// the rest of this run.
    v1: HashSet<String>,
    /// Tells a process from a later one for the same agent.
    started: u64,
}

/// A running agent process.
pub struct Process {
    pub id: u64,
    pub(crate) jobs: mpsc::UnboundedSender<Job>,
    thread: JoinHandle<()>,
    /// Ends its connection at once, which kills the process.
    kill: oneshot::Sender<()>,
    /// The sessions with an order under way, by id, and whether its words
    /// have left, so that a turn runs there.
    pub turns: HashMap<String, bool>,
    /// The sessions a second prompt went into, each with how many of those
    /// have not ended: the order whose turn ends while one is under way
    /// leaves the session open for it.
    pub steers: HashMap<String, usize>,
    /// The sessions whose turn ended and which are being closed: no second
    /// prompt goes into them.
    pub closing: HashSet<String>,
    /// `Start`s whose session the agent has not made yet.
    pub starting: usize,
    /// Counts the orders done with, so a grace period knows whether another
    /// was meanwhile.
    pub rests: u64,
}

/// A send that cannot reuse cached history has its own process. The
/// events and permission cards still use the original provider id.
pub fn send_key(command: &AgentCommand, session: &str) -> String {
    if command.grace_ms == Some(0) {
        format!("{}/{session}", command.client)
    } else {
        command.client.clone()
    }
}

impl State {
    pub fn active(&mut self, client: &str, session: &str) -> Option<&mut Process> {
        let key = format!("{client}/{session}");
        if self.agents.contains_key(&key) {
            self.agents.get_mut(&key)
        } else {
            self.agents.get_mut(client)
        }
    }
}

impl Agents {
    pub fn new(
        events: Events,
        asks: Arc<Asks>,
        connect: Connector,
        grace: Duration,
        quiet: Duration,
    ) -> Arc<Self> {
        Arc::new(Self {
            asks,
            grace,
            quiet,
            events,
            connect,
            state: Mutex::default(),
        })
    }

    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells the app whether a turn Agent HUD sent runs in `session`. Told
    /// while the record is locked, so the app hears every change in order.
    pub fn tell(&self, client: &str, session: &str, running: bool, turn_id: Option<&str>) {
        self.events.tell(&Event::Running {
            client: client.to_owned(),
            session: session.to_owned(),
            running,
            turn_id: turn_id.map(str::to_owned),
        });
    }

    /// A new session in `folder` with `text` as its first prompt.
    pub fn start(
        self: &Arc<Self>,
        command: AgentCommand,
        folder: PathBuf,
        prompt: crate::wire::Prompt,
        options: Vec<SessionOption>,
        reply: Reply,
    ) {
        let mut state = self.lock();
        let process = self.process(&mut state, command.client.clone(), command);
        process.starting += 1;
        // Nothing takes it only once the thread has failed; `reply` says so.
        let job = Job::Start {
            folder,
            prompt,
            options,
            reply,
        };
        let _ = process.jobs.unbounded_send(job);
    }

    /// `text` into the existing session `session`. One order at a time:
    /// refused until the one before is done with.
    pub fn send(
        self: &Arc<Self>,
        command: AgentCommand,
        session: String,
        folder: PathBuf,
        prompt: crate::wire::Prompt,
        options: Vec<SessionOption>,
        reply: Reply,
    ) {
        let mut state = self.lock();
        let process = self.process(&mut state, send_key(&command, &session), command);
        if process.turns.contains_key(&session) {
            return reply.send(Err(AcpError::Failed("a turn is running".into())));
        }
        process.turns.insert(session.clone(), false);
        let job = Job::Send {
            session,
            folder,
            prompt,
            options,
            reply,
        };
        let _ = process.jobs.unbounded_send(job);
    }

    /// The process of `command`'s agent, started when none runs.
    fn process<'a>(
        self: &Arc<Self>,
        state: &'a mut State,
        key: String,
        command: AgentCommand,
    ) -> &'a mut Process {
        let State {
            agents, started, ..
        } = state;
        agents.entry(key.clone()).or_insert_with(|| {
            *started += 1;
            let (jobs, inbox) = mpsc::unbounded();
            let (kill, killed) = oneshot::channel();
            let (agents, id) = (self.clone(), *started);
            Process {
                id,
                jobs,
                thread: std::thread::spawn(move || run(agents, command, key, id, inbox, killed)),
                kill,
                turns: HashMap::new(),
                steers: HashMap::new(),
                closing: HashSet::new(),
                starting: 0,
                rests: 0,
            }
        })
    }

    /// An order for `client`'s agent was given up before its words left.
    /// An agent in which no turn runs got nowhere with it, so its process
    /// is killed and the next order starts another.
    pub fn gave_up(&self, client: &str) {
        let mut state = self.lock();
        let process = state.agents.get(client);
        if process.is_some_and(|p| !p.turns.values().any(|running| *running)) {
            let stuck = state.agents.remove(client);
            let _ = stuck.map(|process| process.kill.send(()));
        }
    }

    /// Has every process close its sessions and end, and kills those that
    /// have not within `CLOSE_WAIT`.
    pub fn stop(&self) {
        let agents = std::mem::take(&mut self.lock().agents);
        let (threads, kills): (Vec<_>, Vec<_>) = agents
            .into_values()
            .map(|process| {
                let sessions = process.turns.into_keys().collect();
                let _ = process.jobs.unbounded_send(Job::Stop(sessions));
                (process.thread, process.kill)
            })
            .unzip();
        ended_within(&threads, CLOSE_WAIT);
        for kill in kills {
            let _ = kill.send(());
        }
        ended_within(&threads, KILL_WAIT);
    }
}

/// Waits for `threads` to end, `wait` at most.
fn ended_within(threads: &[JoinHandle<()>], wait: Duration) {
    let deadline = Instant::now() + wait;
    while !threads.iter().all(JoinHandle::is_finished) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The thread of one agent process: connects, speaks the version the agent
/// picks and serves jobs until none are left, then forgets the process and
/// fails the jobs still queued. `killed` ends it at once.
fn run(
    agents: Arc<Agents>,
    command: AgentCommand,
    key: String,
    id: u64,
    mut jobs: Jobs,
    killed: oneshot::Receiver<()>,
) {
    let link = Link::new(&agents, &command, key, id);
    // Held until this process of the agent is done with.
    let _held = match crate::lock::held(&command) {
        Ok(held) => held,
        Err(error) => {
            async_io::block_on(crate::turns::refuse(&link, &mut jobs, error));
            return link.end(|_| true);
        }
    };
    let serving = async {
        loop {
            let transport = (agents.connect)(&command);
            if command.v1 || agents.lock().v1.contains(&command.client) {
                return v1::serve(&link, transport, &mut jobs).await;
            }
            if v2::serve(&link, transport, &mut jobs).await? {
                return Ok(());
            }
            agents.lock().v1.insert(command.client.clone());
        }
    };
    let killed = async {
        // A process forgotten as usual drops its side without killing.
        if killed.await.is_err() {
            future::pending::<()>().await;
        }
    };
    let ended = async_io::block_on(async {
        match future::select(pin!(serving), pin!(killed)).await {
            Either::Left((ended, _)) => ended,
            Either::Right(_) => Ok(()),
        }
    });
    drop(_held);
    link.end(|_| true);
    let Err(error) = ended else {
        // Jobs still queued say the connection ended as they are dropped.
        return;
    };
    let reason = AcpError::Failed(format!("{}: {error}", command.client));
    while let Ok(job) = jobs.try_recv() {
        if let Job::Start { reply, .. }
        | Job::Send { reply, .. }
        | Job::Steer { reply, .. }
        | Job::Halt { reply, .. } = job
        {
            reply.send(Err(reason.clone()));
        }
    }
}
