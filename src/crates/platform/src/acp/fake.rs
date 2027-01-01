//! An ACP helper in memory, with the agent behind it: a thread that reads
//! the app's lines and answers them as `agent-hud-acp` would. The real
//! helper's own tests (`src/apps/acp/src/tests`) check it against agents
//! that speak the protocol.
use super::{
    helper::{Helper, Launch},
    wire::{Event, Order, Outcome, PROTOCOL},
    AcpError, TurnEnd,
};
#[path = "fake_cards.rs"]
mod cards;
use cards::question;
use std::{
    collections::HashMap,
    io::{pipe, BufRead, BufReader, PipeWriter, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

/// What a fake helper and its agent do.
#[derive(Default)]
pub struct Offers {
    /// Opening an existing session fails as Kimi Code's does when another
    /// instance holds it.
    pub in_use: bool,
    /// Every turn asks permission to run `ls`, and ends with the answer.
    pub ask: bool,
    /// The helper is not packaged.
    pub missing: bool,
    /// The helper speaks this protocol instead of the app's.
    pub protocol: Option<u32>,
    /// The helper ends before it says anything.
    pub silent: bool,
}

/// A fake helper. Its log is what it saw, in order: "launch", "hello
/// 120000" (the grace in milliseconds), "new session_1", "open session_1"
/// (with each send), "prompt session_1 hello" (words it took), "stall
/// session_1", "refused session_1", "give up", "chose
/// allow_once" or "cancelled" (an answer), "stop", and "gone" (its input or
/// itself ended).
#[derive(Default)]
pub struct Fake {
    offers: Offers,
    log: Mutex<Vec<String>>,
    dies: AtomicBool,
    stalls: Mutex<HashMap<String, Stall>>,
    refusals: Mutex<HashMap<String, AcpError>>,
    ends: Mutex<HashMap<String, TurnEnd>>,
}

/// How a fake helper leaves a send unanswered until it is given up.
#[derive(Clone, Copy, PartialEq)]
pub enum Stall {
    /// Its words have not left: giving it up fails it.
    Opening,
    /// Its words have left: giving it up makes it uncertain.
    Prompting,
    /// The helper hangs: it does not even answer that.
    Hanging,
    /// The helper does nothing more until `go_on`, then goes on as usual.
    Paused,
}

struct Launcher(Arc<Fake>);

impl Launch for Launcher {
    fn missing(&self) -> Option<String> {
        let missing = self.0.offers.missing;
        missing.then(|| "The test's helper is missing".to_owned())
    }

    fn launch(&self) -> Result<Helper, String> {
        if let Some(missing) = self.missing() {
            return Err(missing);
        }
        self.0.note("launch");
        let (input, orders) = pipe().map_err(|error| error.to_string())?;
        let (output, events) = pipe().map_err(|error| error.to_string())?;
        let fake = self.0.clone();
        std::thread::spawn(move || {
            fake.follow(BufReader::new(input), events);
            fake.note("gone");
        });
        Ok(Helper {
            orders: Box::new(orders),
            events: Box::new(output),
            process: None,
        })
    }
}

impl Fake {
    pub fn new(offers: Offers) -> Arc<Self> {
        Arc::new(Self {
            offers,
            ..Self::default()
        })
    }

    /// What starts this helper for an `Acp`.
    pub fn launcher(self: &Arc<Self>) -> Arc<dyn Launch> {
        Arc::new(Launcher(self.clone()))
    }

    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    pub fn count(&self, line: &str) -> usize {
        self.log().iter().filter(|seen| *seen == line).count()
    }

    /// Sends into `session` stall from now on.
    pub fn stall(&self, session: &str, how: Stall) {
        self.stalls.lock().unwrap().insert(session.into(), how);
    }

    /// Sends into `session` go through again.
    pub fn go_on(&self, session: &str) {
        self.stalls.lock().unwrap().remove(session);
    }

    /// Its agent took none of what is sent into `session` from now on, and
    /// the helper says so with `error`.
    pub fn refuse(&self, session: &str, error: AcpError) {
        self.refusals.lock().unwrap().insert(session.into(), error);
    }

    /// The turns its agent takes in `session` from now on end so.
    pub fn end(&self, session: &str, end: TurnEnd) {
        self.ends.lock().unwrap().insert(session.into(), end);
    }

    /// Its agent takes what is sent into `session` again.
    pub fn refusals_end(&self, session: &str) {
        self.refusals.lock().unwrap().remove(session);
    }

    /// The helper ends at the next order, without a reply.
    pub fn die_at_the_next_order(&self) {
        self.dies.store(true, Ordering::SeqCst);
    }

    fn note(&self, line: impl Into<String>) {
        self.log.lock().unwrap().push(line.into());
    }

    fn follow(&self, orders: impl BufRead, mut events: PipeWriter) {
        if self.offers.silent {
            return;
        }
        // The app may have gone away.
        let mut tell = |event: Event| {
            let mut line = serde_json::to_vec(&event).unwrap();
            line.push(b'\n');
            let _ = events.write_all(&line);
        };
        tell(Event::Hello {
            protocol: self.offers.protocol.unwrap_or(PROTOCOL),
        });
        let mut made = 0;
        // The sessions whose turn waits for an answer, by question.
        let mut asking: HashMap<u64, (String, String)> = HashMap::new();
        let mut asked = 0;
        // The sends that stall, by order.
        let mut stalled: HashMap<u64, Stall> = HashMap::new();
        for line in orders.lines().map_while(Result::ok) {
            let order = serde_json::from_str(&line).unwrap();
            let (id, client, session, text, turn_id) = match order {
                Order::Hello { grace_ms, .. } => {
                    self.note(format!("hello {grace_ms}"));
                    continue;
                }
                Order::Stop => return self.note("stop"),
                Order::GiveUp { id } => {
                    self.note("give up");
                    let error = match stalled.remove(&id) {
                        Some(Stall::Opening) => AcpError::Failed("not opened in time".into()),
                        Some(Stall::Prompting) => AcpError::Uncertain("no answer".into()),
                        Some(Stall::Hanging | Stall::Paused) | None => continue,
                    };
                    let outcome = Outcome::Error(error);
                    tell(Event::Reply { id, outcome });
                    continue;
                }
                Order::Halt { id, session, .. } => {
                    self.note(format!("halt {session}"));
                    let refusal = self.refusals.lock().unwrap().get(&session).cloned();
                    let outcome = refusal.map_or(Outcome::Ok(None), Outcome::Error);
                    tell(Event::Reply { id, outcome });
                    continue;
                }
                // A second prompt: taken, and the turn runs on.
                Order::Steer { id, session, .. } => {
                    self.note(format!("steer {session}"));
                    tell(Event::Reply {
                        id,
                        outcome: Outcome::Ok(None),
                    });
                    continue;
                }
                Order::Cancel { client, session } => {
                    self.note(format!("cancel {session}"));
                    let asked = asking
                        .iter()
                        .find(|(_, turn)| **turn == (client.clone(), session.clone()));
                    if let Some(ask) = asked.map(|(ask, _)| *ask) {
                        asking.remove(&ask);
                        let end = TurnEnd {
                            stop: Some("cancelled".into()),
                            ..TurnEnd::default()
                        };
                        tell(Event::Ended {
                            client: client.clone(),
                            session: session.clone(),
                            end,
                        });
                        tell(turn(&client, &session, false, None));
                    }
                    continue;
                }
                Order::Answer { ask, option } => {
                    self.note(option.map_or("cancelled".into(), |id| format!("chose {id}")));
                    if let Some((client, session)) = asking.remove(&ask) {
                        tell(turn(&client, &session, false, None));
                    }
                    continue;
                }
                _ if self.dies.swap(false, Ordering::SeqCst) => return,
                Order::Start {
                    id,
                    command,
                    prompt,
                    options,
                    ..
                } => {
                    made += 1;
                    for option in options {
                        self.note(format!("set {} {}", option.id, option.value));
                    }
                    for image in prompt.images {
                        self.note(format!("image {}", image.mime_type));
                    }
                    (id, command.client, None, prompt.text, prompt.turn_id)
                }
                Order::Send {
                    id,
                    command,
                    session,
                    prompt,
                    options,
                    folder,
                } => {
                    if command.grace_ms == Some(0) {
                        self.note(format!(
                            "fresh {:?} {} {} {}",
                            command.arguments,
                            command.oldest.as_deref().unwrap_or_default(),
                            command.lock.unwrap_or_default().display(),
                            folder.display()
                        ));
                    }
                    for option in options {
                        self.note(format!("set {} {}", option.id, option.value));
                    }
                    for image in prompt.images {
                        self.note(format!("image {}", image.mime_type));
                    }
                    (
                        id,
                        command.client,
                        Some(session),
                        prompt.text,
                        prompt.turn_id,
                    )
                }
            };
            let stall = || {
                let stalls = self.stalls.lock().unwrap();
                stalls.get(session.as_ref()?).copied()
            };
            if let Some(how) = stall() {
                self.note(format!("stall {}", session.clone().unwrap_or_default()));
                if how != Stall::Paused {
                    stalled.insert(id, how);
                    continue;
                }
                while stall() == Some(Stall::Paused) {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
            let outcome = session.is_none().then(|| format!("session_{made}"));
            let session = session.or(outcome.clone()).unwrap();
            let how = if outcome.is_some() { "new" } else { "open" };
            self.note(format!("{how} {session}"));
            if outcome.is_none() && self.offers.in_use {
                let words = "This session is in use by another Kimi Code CLI instance.";
                let outcome = Outcome::Error(AcpError::InUse(words.into()));
                tell(Event::Reply { id, outcome });
                continue;
            }
            tell(turn(&client, &session, true, turn_id));
            let refusal = self.refusals.lock().unwrap().get(&session).cloned();
            if let Some(error) = refusal {
                self.note(format!("refused {session}"));
                tell(turn(&client, &session, false, None));
                let outcome = Outcome::Error(error);
                tell(Event::Reply { id, outcome });
                continue;
            }
            self.note(format!("prompt {session} {text}"));
            tell(Event::Reply {
                id,
                outcome: Outcome::Ok(outcome),
            });
            if self.offers.ask {
                asked += 1;
                let question = question(&client, &session);
                asking.insert(asked, (client, session));
                tell(Event::Ask {
                    ask: asked,
                    question,
                });
            } else {
                let end = self.ends.lock().unwrap().get(&session).cloned();
                if let Some(end) = end {
                    tell(Event::Ended {
                        client: client.clone(),
                        session: session.clone(),
                        end,
                    });
                }
                tell(turn(&client, &session, false, None));
            }
        }
    }
}

fn turn(client: &str, session: &str, running: bool, turn_id: Option<String>) -> Event {
    Event::Running {
        client: client.into(),
        session: session.into(),
        running,
        turn_id,
    }
}
