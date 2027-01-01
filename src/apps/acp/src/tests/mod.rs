//! The whole helper but its process: a fake agent on one side, and on the
//! other the app, which writes its orders and reads the events as lines.
mod fake;
mod grok;
mod steer;
mod turns;

use crate::{
    link::{spawn_connector, Connector},
    serve::serve,
    wire::*,
};
use agent_client_protocol::v1::schema::SessionUpdate;
use fake::{Fake, Offers, Stall};
use serde_json::json;
use std::{
    io::{pipe, BufRead, BufReader, PipeWriter, Write},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// Longer than any test: no process ends for lack of orders, and no prompt
/// counts as taken for lack of an answer.
const LONG: Duration = Duration::from_secs(600);

/// What most agents show first of a turn.
fn says() -> SessionUpdate {
    use agent_client_protocol::v1::schema::ContentChunk;
    SessionUpdate::AgentMessageChunk(ContentChunk::new("Well".into()))
}

/// What the person does with a question.
#[derive(Clone, Copy)]
enum Person {
    Chooses(&'static str),
    Cancels,
    IsAway,
}

/// The app at the other end of the helper's lines, which keeps every event.
struct App {
    orders: Arc<Mutex<Option<PipeWriter>>>,
    events: Arc<Mutex<Vec<Event>>>,
    helper: JoinHandle<Result<(), String>>,
    reader: JoinHandle<()>,
    sent: Mutex<u64>,
}

impl App {
    fn new(connect: Connector, grace: Duration, person: Person) -> Self {
        let hello = Order::Hello {
            protocol: PROTOCOL,
            grace_ms: grace.as_millis() as u64,
        };
        Self::greeting(&hello, connect, person, LONG)
    }

    /// `quiet` is how long an agent that shows nothing has to turn a prompt
    /// down.
    fn greeting(hello: &Order, connect: Connector, person: Person, quiet: Duration) -> Self {
        let (input, orders) = pipe().unwrap();
        let (output, told) = pipe().unwrap();
        let helper = std::thread::spawn(move || {
            let orders = BufReader::new(input);
            serve(orders, told, connect, quiet)
        });
        let orders = Arc::new(Mutex::new(Some(orders)));
        let events = Arc::new(Mutex::new(Vec::new()));
        let (answers, kept) = (orders.clone(), events.clone());
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let event: Event = serde_json::from_str(&line.unwrap()).unwrap();
                let answer = match (&event, person) {
                    (Event::Ask { ask, .. }, Person::Chooses(id)) => Some((*ask, Some(id.into()))),
                    (Event::Ask { ask, .. }, Person::Cancels) => Some((*ask, None)),
                    _ => None,
                };
                kept.lock().unwrap().push(event);
                if let Some((ask, option)) = answer {
                    write(&answers, &Order::Answer { ask, option });
                }
            }
        });
        write(&orders, hello);
        Self {
            orders,
            events,
            helper,
            reader,
            sent: Mutex::new(0),
        }
    }

    fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().clone()
    }

    /// Sends the order `order` makes of a new number, which it returns.
    fn place(&self, order: impl FnOnce(u64) -> Order) -> u64 {
        let mut sent = self.sent.lock().unwrap();
        *sent += 1;
        write(&self.orders, &order(*sent));
        *sent
    }

    /// Waits for the reply to the order `number`.
    fn reply(&self, number: u64) -> Result<Option<String>, AcpError> {
        until("the reply", || replies(&self.events(), number).len() == 1);
        replies(&self.events(), number).remove(0)
    }

    fn order(&self, order: impl FnOnce(u64) -> Order) -> Result<Option<String>, AcpError> {
        self.reply(self.place(order))
    }

    fn start(&self, text: &str) -> String {
        self.try_start(kimi(), text).unwrap().unwrap()
    }

    fn try_start(&self, command: AgentCommand, text: &str) -> Result<Option<String>, AcpError> {
        self.try_start_with(command, text, Vec::new())
    }

    fn try_start_with(
        &self,
        command: AgentCommand,
        prompt: &str,
        options: Vec<crate::wire::SessionOption>,
    ) -> Result<Option<String>, AcpError> {
        self.order(|id| Order::Start {
            id,
            command,
            folder: std::env::temp_dir(),
            prompt: prompt.into(),
            options,
        })
    }

    fn send(&self, session: &str, text: &str) -> Result<Option<String>, AcpError> {
        self.order(sending(session, text))
    }

    /// Whether a turn runs in `session`, as the helper last said.
    fn running(&self, session: &str) -> bool {
        let said = |event| match event {
            Event::Running {
                session, running, ..
            } => Some((session, running)),
            _ => None,
        };
        let mut said = self.events().into_iter().rev().filter_map(said);
        said.find(|(id, _)| id == session)
            .is_some_and(|(_, running)| running)
    }

    /// Asks the helper to stop, and waits for it to end.
    fn stop(self) -> Result<(), String> {
        write(&self.orders, &Order::Stop);
        self.ended()
    }

    /// Goes away, as when the app quits or crashes, and waits for the helper
    /// to end.
    fn crash(self) -> Result<(), String> {
        self.orders.lock().unwrap().take();
        self.ended()
    }

    fn ended(self) -> Result<(), String> {
        let ended = self.helper.join().unwrap();
        drop(self.orders);
        self.reader.join().unwrap();
        ended
    }
}

/// The replies to the order `number`.
fn replies(events: &[Event], number: u64) -> Vec<Result<Option<String>, AcpError>> {
    let reply = |event: &Event| match event {
        Event::Reply { id, outcome } if *id == number => Some(match outcome.clone() {
            Outcome::Ok(session) => Ok(session),
            Outcome::Error(error) => Err(error),
        }),
        _ => None,
    };
    events.iter().filter_map(reply).collect()
}

fn sending(session: &str, text: &str) -> impl FnOnce(u64) -> Order {
    let (session, text) = (session.to_owned(), text.to_owned());
    move |id| Order::Send {
        id,
        command: kimi(),
        session,
        folder: std::env::temp_dir(),
        prompt: text.as_str().into(),
        options: Vec::new(),
    }
}

fn write(orders: &Mutex<Option<PipeWriter>>, order: &Order) {
    let mut line = serde_json::to_vec(order).unwrap();
    line.push(b'\n');
    if let Some(orders) = orders.lock().unwrap().as_mut() {
        // The helper may have refused the hello and ended.
        let _ = orders.write_all(&line);
    }
}

fn kimi() -> AgentCommand {
    AgentCommand {
        client: "kimi".into(),
        executable: "kimi".into(),
        arguments: vec!["acp".into()],
        environment: Default::default(),
        stale: mark(
            &["session.stale"],
            &["session was updated by another client"],
        ),
        in_use: mark(
            &["session.occupied", "turn.agent_busy"],
            &["session", "in use"],
        ),
        oldest: None,
        grace_ms: None,
        lock: None,
        v1: false,
    }
}

/// How an agent's error is told.
fn mark(codes: &[&str], words: &[&str]) -> ErrorMark {
    let owned = |list: &[&str]| list.iter().map(|text| text.to_string()).collect();
    ErrorMark {
        codes: owned(codes),
        words: owned(words),
    }
}

/// The app over `fake`, the person allowing once.
fn drive(fake: &Arc<Fake>, grace: Duration) -> App {
    App::new(fake.connector(), grace, Person::Chooses("allow_once"))
}

/// Waits up to ten seconds for `done`.
fn until(what: &str, done: impl Fn() -> bool) {
    let began = Instant::now();
    while !done() {
        let waited = began.elapsed();
        assert!(
            waited < Duration::from_secs(10),
            "waited too long for {what}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn saw(fake: &Fake, line: &str) -> bool {
    fake.count(line) > 0
}

#[test]
fn a_permission_request_goes_to_the_person_and_their_answer_to_the_agent() {
    for (person, heard) in [
        (Person::Chooses("allow_once"), "chose allow_once"),
        (Person::Cancels, "cancelled"),
    ] {
        let fake = Fake::new(Offers {
            ask: true,
            ..Offers::default()
        });
        let app = App::new(fake.connector(), LONG, person);
        let session = app.start("list files");
        until("the turn's end", || !app.running(&session));
        assert_eq!(fake.count(heard), 1, "{:?}", fake.log());
        let choice = |id: &str, name: &str, kind| PermissionChoice {
            id: id.into(),
            name: name.into(),
            kind,
        };
        let question = PermissionAsk {
            interaction: None,
            client: "kimi".into(),
            session,
            title: "Run ls".into(),
            kind: Some("execute".into()),
            input: json!({ "command": "ls" }),
            options: vec![
                choice("allow_once", "Allow", ChoiceKind::AllowOnce),
                choice("reject_once", "Reject", ChoiceKind::RejectOnce),
            ],
            call: Some("call_1".into()),
        };
        let events = app.events();
        assert!(events.contains(&Event::Ask { ask: 1, question }));
        // An answered question is not withdrawn.
        assert!(!events.contains(&Event::Withdrawn { ask: 1 }));
        app.stop().unwrap();
    }
}

#[test]
fn a_question_left_open_is_withdrawn_when_the_connection_ends() {
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let app = App::new(fake.connector(), LONG, Person::IsAway);
    app.start("list files");
    let asked = |event: &Event| matches!(event, Event::Ask { ask: 1, .. });
    until("the question", || app.events().iter().any(asked));
    let events = app.events.clone();
    assert!(!app.events().contains(&Event::Withdrawn { ask: 1 }));
    app.stop().unwrap();
    assert!(events
        .lock()
        .unwrap()
        .contains(&Event::Withdrawn { ask: 1 }));
    assert_eq!(fake.count("cancelled") + fake.count("chose allow_once"), 0);
}

/// One process serves the sends that come within the grace of each other,
/// and the grace begins with the last one's end.
#[test]
fn a_process_stays_up_for_the_grace_after_its_last_turn() {
    let grace = Duration::from_secs(1);
    let fake = Fake::new(Offers {
        shows: Some(says),
        ..Offers::default()
    });
    let app = drive(&fake, grace);
    let one = app.start("one");
    until("the first turn's end", || !app.running(&one));
    let release = fake.hold();
    let two = app.start("two");
    // Most of the first one's grace.
    std::thread::sleep(Duration::from_millis(700));
    let ended = Instant::now();
    release.send(()).unwrap();
    until("the second turn's end", || !app.running(&two));
    // The v2 attempt, then the one v1 process.
    assert_eq!((fake.count("connect"), fake.count("gone")), (2, 1));
    until("the process's end", || fake.count("gone") == 2);
    assert!(ended.elapsed() >= grace, "{:?}", ended.elapsed());
    app.stop().unwrap();
}

/// An agent whose command names a grace of its own stays up that long, and
/// not as long as the others.
#[test]
fn an_agent_stays_up_for_the_grace_its_command_names() {
    let fake = Fake::new(Offers {
        shows: Some(says),
        ..Offers::default()
    });
    // The others stay a minute; this one, a tenth of a second.
    let app = drive(&fake, Duration::from_secs(60));
    let brief = AgentCommand {
        grace_ms: Some(100),
        ..kimi()
    };
    let one = app.try_start(brief, "one").unwrap().unwrap();
    until("the turn's end", || !app.running(&one));
    until("the process's end", || fake.count("gone") == 2);
    // And one that names a longer grace outlasts the others' own.
    let fake = Fake::new(Offers {
        shows: Some(says),
        ..Offers::default()
    });
    let app = drive(&fake, Duration::from_millis(100));
    let lasting = AgentCommand {
        grace_ms: Some(60_000),
        ..kimi()
    };
    let one = app.try_start(lasting, "one").unwrap().unwrap();
    until("the turn's end", || !app.running(&one));
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(fake.count("gone"), 1, "{:?}", fake.log());
    app.stop().unwrap();
}

/// An agent whose command names a lock is run by one helper at a time: a
/// second is told so before anything is started, and runs it once the
/// first's process is gone.
#[test]
fn an_agent_with_a_lock_is_run_by_one_helper_at_a_time() {
    let folder = std::env::temp_dir().join(format!("agent-hud-acp-lock-{}", std::process::id()));
    let locked = || AgentCommand {
        lock: Some(folder.join("own/agent-hud.lock")),
        grace_ms: Some(60_000),
        ..kimi()
    };
    let (first, second) = (Fake::new(Offers::default()), Fake::new(Offers::default()));
    let one = drive(&first, LONG);
    assert!(one.try_start(locked(), "one").is_ok());
    let other = drive(&second, LONG);
    let refused = other.try_start(locked(), "two");
    let Err(AcpError::Unsupported(words)) = &refused else {
        panic!("{refused:?}");
    };
    assert!(words.contains("another copy of Agent HUD"), "{words}");
    assert_eq!(second.count("connect"), 0, "{:?}", second.log());
    // Without the lock it is no business of the first's.
    assert!(other.try_start(kimi(), "three").is_ok());
    one.stop().unwrap();
    assert!(other.try_start(locked(), "four").is_ok());
    other.stop().unwrap();
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_second_send_while_the_turn_runs_is_refused() {
    let fake = Fake::new(Offers {
        resume: true,
        shows: Some(says),
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let release = fake.hold();
    let session = app.start("one");
    let busy = app.send(&session, "two");
    assert_eq!(busy, Err(AcpError::Failed("a turn is running".into())));
    assert!(app.running(&session));
    release.send(()).unwrap();
    until("the first turn's end", || !app.running(&session));
    app.send(&session, "two").unwrap();
    until("the second prompt", || saw(&fake, "prompt session_1 two"));
    app.stop().unwrap();
}

#[test]
fn a_v2_agent_is_spoken_to_in_v2_and_a_turn_ends_when_its_session_goes_idle() {
    let fake = Fake::new(Offers {
        v2: true,
        ask: true,
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let release = fake.hold();
    let session = app.start("hello");
    until("the permission answer", || saw(&fake, "chose allow_once"));
    assert!(app.running(&session));
    release.send(()).unwrap();
    until("the idle session", || !app.running(&session));
    let asked = app.events().into_iter().find_map(|event| match event {
        Event::Ask { question, .. } => Some(question),
        _ => None,
    });
    let asked = asked.unwrap();
    assert_eq!(asked.title, "Run ls");
    assert_eq!(asked.kind.as_deref(), Some("execute"));
    assert_eq!(asked.input, json!({ "command": "ls" }));

    app.send("session_old", "hi").unwrap();
    assert!(saw(&fake, "resume session_old"));
    until("the idle session", || !app.running("session_old"));
    assert_eq!(fake.count("connect"), 1);
    assert!(saw(&fake, "close session_1") && saw(&fake, "close session_old"));
    app.stop().unwrap();
}

#[test]
fn an_agent_that_answers_v2_with_v1_is_spoken_to_in_v1_from_then_on() {
    let fake = Fake::new(Offers {
        close: true,
        ..Offers::default()
    });
    let app = drive(&fake, Duration::from_millis(50));
    app.start("one");
    // The v2 attempt ended, and a second process was spoken to in v1.
    assert_eq!(fake.count("connect"), 2);
    until("the process's end", || fake.count("gone") == 2);
    app.start("two");
    assert_eq!(fake.count("connect"), 3);
    assert_eq!(fake.count("initialize"), 3);
    until("the second prompt", || saw(&fake, "prompt session_2 two"));
    app.stop().unwrap();
}

#[test]
fn an_agent_that_does_not_start_fails_the_order() {
    let app = App::new(spawn_connector(), LONG, Person::IsAway);
    let command = AgentCommand {
        executable: PathBuf::from("agent-hud-no-such-agent"),
        ..kimi()
    };
    let failed = app.try_start(command, "hello");
    let Err(AcpError::Failed(words)) = &failed else {
        panic!("{failed:?}");
    };
    assert!(words.starts_with("kimi: "), "{words}");
    app.stop().unwrap();
}

#[test]
fn when_the_app_goes_away_the_sessions_are_closed_and_the_helper_ends() {
    let fake = Fake::new(Offers {
        close: true,
        shows: Some(says),
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let _running = fake.hold();
    app.start("hello");
    app.crash().unwrap();
    assert_eq!(fake.count("close session_1"), 1);
    until("the process's end", || fake.count("gone") == 2);
}

#[test]
fn an_agent_that_hangs_is_killed_and_the_helper_still_ends_in_five_seconds() {
    let fake = Fake::new(Offers {
        close: true,
        hangs: true,
        shows: Some(says),
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let _running = fake.hold();
    app.start("hello");
    let began = Instant::now();
    app.stop().unwrap();
    let took = began.elapsed();
    assert!(took < Duration::from_secs(5), "{took:?}");
    until("the process's end", || fake.count("gone") == 2);
}

#[test]
fn an_app_that_speaks_another_protocol_is_refused() {
    let fake = Fake::new(Offers::default());
    let hello = Order::Hello {
        protocol: PROTOCOL + 1,
        grace_ms: 0,
    };
    for first in [hello, Order::Stop] {
        let app = App::greeting(&first, fake.connector(), Person::IsAway, LONG);
        let events = app.events.clone();
        let refused = app.ended().unwrap_err();
        assert!(refused.contains("hello"), "{refused}");
        // Its own hello is all it said, so the app can tell why it ended.
        let told = events.lock().unwrap();
        assert_eq!(*told, [Event::Hello { protocol: PROTOCOL }]);
    }
    assert_eq!(fake.count("connect"), 0);
}

#[test]
fn an_order_given_up_before_its_words_left_fails_and_the_stuck_agent_is_replaced() {
    let fake = Fake::new(Offers {
        stalls: Some(Stall::Initialize),
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let stuck = app.place(sending("session_old", "one"));
    until("the agent", || saw(&fake, "initialize"));
    app.place(|_| Order::GiveUp { id: stuck });
    let failed = app.reply(stuck);
    assert!(matches!(failed, Err(AcpError::Failed(_))), "{failed:?}");
    until("the stuck process's end", || saw(&fake, "gone"));
    // The next order starts another process, which works.
    assert_eq!(app.start("two"), "session_1");
    until("the prompt", || saw(&fake, "prompt session_1 two"));
    assert!(!saw(&fake, "prompt session_old one"));
    let events = app.events.clone();
    app.stop().unwrap();
    assert_eq!(replies(&events.lock().unwrap(), stuck).len(), 1);
}

#[test]
fn an_order_given_up_while_its_session_opens_never_sends_its_words() {
    let fake = Fake::new(Offers {
        resume: true,
        close: true,
        shows: Some(says),
        stalls: Some(Stall::Open),
        ..Offers::default()
    });
    let app = drive(&fake, Duration::from_millis(50));
    // Another session is open and in a turn, so the process is not stuck.
    let release = fake.hold();
    let other = app.start("other");
    let opening = app.place(sending("session_old", "one"));
    until("the opening", || saw(&fake, "resume session_old"));
    app.place(|_| Order::GiveUp { id: opening });
    let failed = app.reply(opening);
    assert!(matches!(failed, Err(AcpError::Failed(_))), "{failed:?}");
    assert!(app.running(&other));
    // It opens after all: nothing is said in it, and it is closed.
    fake.go_on();
    until("the close", || saw(&fake, "close session_old"));
    assert!(!saw(&fake, "prompt session_old one"));
    assert!(app.running(&other));
    release.send(()).unwrap();
    let events = app.events.clone();
    app.stop().unwrap();
    assert_eq!(replies(&events.lock().unwrap(), opening).len(), 1);
}

#[test]
fn an_order_whose_words_left_is_uncertain_when_it_is_given_up_or_the_helper_stops() {
    let offers = || Offers {
        v2: true,
        stalls: Some(Stall::Prompt),
        ..Offers::default()
    };
    let fake = Fake::new(offers());
    let app = drive(&fake, LONG);
    let sent = app.place(sending("session_old", "one"));
    until("the prompt", || saw(&fake, "prompt session_old one"));
    app.place(|_| Order::GiveUp { id: sent });
    let given_up = app.reply(sent);
    assert!(
        matches!(given_up, Err(AcpError::Uncertain(_))),
        "{given_up:?}"
    );
    app.stop().unwrap();

    let fake = Fake::new(offers());
    let app = drive(&fake, LONG);
    let sent = app.place(sending("session_old", "one"));
    until("the prompt", || saw(&fake, "prompt session_old one"));
    let events = app.events.clone();
    app.stop().unwrap();
    let replies = replies(&events.lock().unwrap(), sent);
    let [Err(AcpError::Uncertain(_))] = &replies[..] else {
        panic!("{replies:?}");
    };
}

/// It may have taken the prompt before it crashed.
#[test]
fn an_order_whose_agent_crashes_with_its_words_is_uncertain() {
    for v2 in [false, true] {
        let fake = Fake::new(Offers {
            v2,
            resume: true,
            stalls: Some(Stall::Crash),
            ..Offers::default()
        });
        let app = drive(&fake, LONG);
        let sent = app.place(sending("session_old", "one"));
        let crashed = app.reply(sent);
        assert_eq!(fake.count("prompt session_old one"), 1);
        assert!(
            matches!(crashed, Err(AcpError::Uncertain(_))),
            "{crashed:?}"
        );
        app.stop().unwrap();
    }
}

#[test]
fn an_order_whose_words_have_not_left_when_the_helper_stops_fails() {
    let fake = Fake::new(Offers {
        stalls: Some(Stall::Initialize),
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let stuck = app.place(sending("session_old", "one"));
    until("the agent", || saw(&fake, "initialize"));
    let events = app.events.clone();
    app.stop().unwrap();
    let replies = replies(&events.lock().unwrap(), stuck);
    let [Err(AcpError::Failed(_))] = &replies[..] else {
        panic!("{replies:?}");
    };
}

#[test]
fn a_fresh_send_uses_neither_the_started_server_nor_a_previous_turns_history() {
    let fake = Fake::new(Offers {
        resume: true,
        shows: Some(says),
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let own = app.start("ours");
    until("first idle", || !app.running(&own));
    let initial = fake.count("connect");
    let path = std::env::temp_dir().join(format!("acp-terminal-{}.lock", std::process::id()));
    let file = std::fs::File::create(&path).unwrap();
    let send = || {
        app.order(|id| Order::Send {
            id,
            command: AgentCommand {
                grace_ms: Some(0),
                lock: Some(path.clone()),
                ..kimi()
            },
            session: "external".into(),
            folder: std::env::temp_dir(),
            prompt: "continue".into(),
            options: Vec::new(),
        })
    };
    file.try_lock().unwrap();
    assert!(send().is_err());
    file.unlock().unwrap();
    for n in 1..=2 {
        send().unwrap();
        until("external idle", || !app.running("external"));
        file.try_lock().unwrap();
        file.unlock().unwrap();
        assert_eq!(fake.count("connect"), initial + n);
    }
    app.send(&own, "another").unwrap();
    assert_eq!(fake.count("connect"), initial + 2);
    app.stop().unwrap();
    drop(file);
    std::fs::remove_file(path).unwrap();
}
