//! The app's side of the helper's lines: it starts the helper with the
//! first order, gives each order its deadline, and ends the helper. What the
//! helper says back is followed in `events`.
use super::{
    wire::{Order, PROTOCOL},
    AcpError, AgentAbout, Launch, Permissions, TurnEnd,
};
use agent_hud_core::l10n::tr;
use std::{
    collections::HashMap,
    io::Write,
    process::Child,
    sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

mod events;

/// How often the helper starts in one run: once, and once more should it
/// stop.
const LAUNCHES: u64 = 2;
/// How long an order may take: enough to start the helper and the agent, to
/// try protocol v2, to start the agent again for v1 and to open a session.
pub(super) const DEADLINE: Duration = crate::delivery::DELIVERY_TIMEOUT;
/// How long the helper has to say what became of an order that was given
/// up. It answers that at once, so one that does not hangs.
const GIVE_UP_WAIT: Duration = Duration::from_secs(5);
/// How many of a session's turn ends are kept.
pub(super) const ENDS: usize = 8;
/// How long quitting waits for the helper, which gives its agents up to five
/// seconds (`src/apps/acp/src/agents.rs`), before it is killed.
const QUIT_WAIT: Duration = Duration::from_secs(6);

type Answer = Result<Option<String>, AcpError>;

/// Told, on a thread of its own, that no turn Agent HUD sent runs in a
/// client's session any more.
pub(crate) type Idle = Arc<dyn Fn(&str, &str) + Send + Sync>;

pub(super) struct Client {
    idle: Mutex<Option<Idle>>,
    permissions: Arc<dyn Permissions>,
    launch: Arc<dyn Launch>,
    grace: Duration,
    deadline: Duration,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    helper: Option<Running>,
    /// How often the helper started.
    launches: u64,
    /// Numbers the orders.
    ordered: u64,
    /// The orders not replied to yet.
    waiting: HashMap<u64, mpsc::Sender<Answer>>,
    /// The sessions a turn Agent HUD sent runs in, by client and session,
    /// as the helper last said.
    turns: HashMap<(String, String), Option<String>>,
    /// How the last turns Agent HUD sent ended in each session, the oldest
    /// first, with when the app heard of it; they outlast the helper.
    ends: HashMap<(String, String), Vec<(u64, TurnEnd)>>,
    /// What each client's server last said of itself.
    about: HashMap<String, AgentAbout>,
    /// Why no helper starts any more in this run.
    off: Option<String>,
    quitting: bool,
}

/// A started helper: which of them, its input and its process.
struct Running {
    launch: u64,
    orders: Orders,
    process: Option<Child>,
}

/// The helper's input: lines, and None to close it. A thread of its own
/// writes them, so a helper that takes none holds nobody up.
#[derive(Clone)]
struct Orders(mpsc::Sender<Option<Vec<u8>>>);

impl Orders {
    fn new(mut input: Box<dyn Write + Send>) -> Self {
        let (orders, lines) = mpsc::channel::<Option<Vec<u8>>>();
        std::thread::spawn(move || {
            while let Ok(Some(mut line)) = lines.recv() {
                line.push(b'\n');
                if input.write_all(&line).and_then(|()| input.flush()).is_err() {
                    break;
                }
            }
        });
        Self(orders)
    }

    /// A helper that is gone takes nothing, which its closed output tells.
    fn write(&self, line: Vec<u8>) {
        let _ = self.0.send(Some(line));
    }

    fn close(&self) {
        let _ = self.0.send(None);
    }
}

/// For an order that never reached the helper.
fn stopped() -> AcpError {
    AcpError::Failed("the ACP helper stopped".into())
}

/// For an order it may have carried out.
fn unanswered() -> AcpError {
    AcpError::Uncertain("the ACP helper stopped before it answered".into())
}

fn line(order: &Order) -> Result<Vec<u8>, AcpError> {
    serde_json::to_vec(order).map_err(|error| AcpError::Failed(error.to_string()))
}

impl Client {
    pub fn new(
        permissions: Arc<dyn Permissions>,
        launch: Arc<dyn Launch>,
        grace: Duration,
        deadline: Duration,
    ) -> Self {
        Self {
            idle: Mutex::default(),
            permissions,
            launch,
            grace,
            deadline,
            state: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn turn_runs(&self, client: &str, session: &str) -> bool {
        let turn = (client.to_owned(), session.to_owned());
        self.lock().turns.contains_key(&turn)
    }

    pub fn turn_id(&self, client: &str, session: &str) -> Option<String> {
        self.lock()
            .turns
            .get(&(client.into(), session.into()))
            .cloned()
            .flatten()
    }

    pub fn turns(&self, client: &str) -> Vec<(String, String)> {
        self.lock()
            .turns
            .iter()
            .filter(|((who, _), _)| who == client)
            .filter_map(|((_, id), turn)| Some((id.clone(), turn.as_ref()?.clone())))
            .collect()
    }

    /// What `client`'s server last said of itself, in this run.
    pub fn about(&self, client: &str) -> Option<AgentAbout> {
        self.lock().about.get(client).cloned()
    }

    /// Orders the turn in `session` stopped, where one runs.
    pub fn cancel(&self, client: &str, session: &str, expected: Option<&str>) -> bool {
        let state = self.lock();
        let turn = (client.to_owned(), session.to_owned());
        let Some(helper) = state.helper.as_ref().filter(|_| {
            state
                .turns
                .get(&turn)
                .is_some_and(|id| expected.is_none() || id.as_deref() == expected)
        }) else {
            return false;
        };
        let (client, session) = turn;
        if let Ok(line) = line(&Order::Cancel { client, session }) {
            helper.orders.write(line);
        }
        true
    }

    /// Has `told` told whenever a turn Agent HUD sent ends.
    pub fn on_idle(&self, told: Idle) {
        *self.idle.lock().unwrap_or_else(PoisonError::into_inner) = Some(told);
    }

    /// Tells that no turn runs in `session` any more, off this thread.
    pub(super) fn went_idle(&self, client: String, session: String) {
        let told = self.idle.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(told) = told.clone() {
            std::thread::spawn(move || told(&client, &session));
        }
    }

    /// How the turns Agent HUD sent into `session` ended, the oldest first.
    pub fn ends(&self, client: &str, session: &str) -> Vec<(u64, TurnEnd)> {
        let turn = (client.to_owned(), session.to_owned());
        self.lock().ends.get(&turn).cloned().unwrap_or_default()
    }

    pub fn off(&self) -> Option<String> {
        let off = self.lock().off.clone();
        off.or_else(|| self.launch.missing())
    }

    /// Sends the order `order` makes of its number, starting the helper when
    /// none runs, and waits for its reply. One not replied to within the
    /// deadline is given up: the helper then says whether its words had left,
    /// and one that does not even say that hangs, and is ended.
    pub fn order(self: &Arc<Self>, order: impl FnOnce(u64) -> Order) -> Answer {
        self.order_for(None, order)
    }

    /// Check a pinned control in the same critical section that publishes
    /// it to the helper. A queued prompt cannot take its place in between.
    pub fn order_for(
        self: &Arc<Self>,
        expected: Option<(&str, &str, &str)>,
        order: impl FnOnce(u64) -> Order,
    ) -> Answer {
        let (reply, answer) = mpsc::channel();
        let (id, launch, orders) = {
            let mut state = self.lock();
            if let Some((client, session, turn)) = expected {
                let live = state
                    .turns
                    .get(&(client.into(), session.into()))
                    .and_then(|id| id.as_deref());
                if live != Some(turn) {
                    return Err(AcpError::Failed("staleTurn".into()));
                }
            }
            state.ordered += 1;
            let id = state.ordered;
            let line = line(&order(id))?;
            let (launch, orders) = self.running(&mut state)?;
            state.waiting.insert(id, reply);
            orders.write(line);
            (id, launch, orders)
        };
        if let Ok(answer) = answer.recv_timeout(self.deadline) {
            return answer;
        }
        orders.write(line(&Order::GiveUp { id })?);
        if let Ok(answer) = answer.recv_timeout(GIVE_UP_WAIT) {
            return answer;
        }
        self.ended(launch, None, unanswered());
        answer.recv().unwrap_or_else(|_| Err(unanswered()))
    }

    /// The running helper and its input; starts it when none runs.
    fn running(self: &Arc<Self>, state: &mut State) -> Result<(u64, Orders), AcpError> {
        if state.quitting {
            return Err(stopped());
        }
        if let Some(off) = &state.off {
            return Err(AcpError::Unsupported(off.clone()));
        }
        if let Some(helper) = &state.helper {
            return Ok((helper.launch, helper.orders.clone()));
        }
        let hello = line(&Order::Hello {
            protocol: PROTOCOL,
            grace_ms: self.grace.as_millis() as u64,
        })?;
        let helper = self.launch.launch().map_err(AcpError::Unsupported)?;
        state.launches += 1;
        let launch = state.launches;
        let orders = Orders::new(helper.orders);
        orders.write(hello);
        // It notes the helper's end only once the state is let go, so
        // after the helper is noted below.
        let (client, answers) = (self.clone(), orders.clone());
        std::thread::spawn(move || client.read(launch, helper.events, &answers));
        state.helper = Some(Running {
            launch,
            orders: orders.clone(),
            process: helper.process,
        });
        Ok((launch, orders))
    }

    /// The helper started `launch`th ended, hangs, or is refused for `off`:
    /// its turns are over with it, and its orders get `error`.
    fn ended(&self, launch: u64, off: Option<String>, error: AcpError) {
        let helper = {
            let mut state = self.lock();
            if state.helper.as_ref().is_none_or(|h| h.launch != launch) {
                return;
            }
            for (_, reply) in state.waiting.drain() {
                let _ = reply.send(Err(error.clone()));
            }
            state.turns.clear();
            if off.is_some() {
                state.off = off;
            } else if !state.quitting && launch == LAUNCHES {
                state.off = Some(tr!(
                    "Agent HUD's ACP helper stopped twice. Restart Agent HUD to use it again."
                ));
            }
            state.helper.take()
        };
        if let Some(helper) = helper {
            helper.end();
        }
    }

    /// Tells the helper to stop and waits for it to end, `QUIT_WAIT` at
    /// most. Nothing is ordered after.
    pub fn stop(&self) {
        let helper = {
            let mut state = self.lock();
            state.quitting = true;
            let helper = state.helper.as_ref();
            helper.map(|helper| (helper.launch, helper.orders.clone()))
        };
        let Some((launch, orders)) = helper else {
            return;
        };
        if let Ok(line) = line(&Order::Stop) {
            orders.write(line);
        }
        orders.close();
        let deadline = Instant::now() + QUIT_WAIT;
        while self.lock().helper.is_some() {
            if Instant::now() >= deadline {
                return self.ended(launch, None, unanswered());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Running {
    /// Makes sure its process is gone: one whose output ended has exited or
    /// is about to, and one that hangs or is refused is killed.
    fn end(self) {
        if let Some(mut process) = self.process {
            let _ = process.kill();
            let _ = process.wait();
        }
        self.orders.close();
    }
}
