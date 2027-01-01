use super::{
    fake::{Fake, Offers, Stall},
    wire::{Event, Outcome},
    *,
};
use serde_json::json;
use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

/// Answers a question with `answer`, or while there is none waits until it
/// is withdrawn; keeps what was asked and how many were withdrawn.
#[derive(Default)]
struct Person {
    answer: Mutex<Option<Option<String>>>,
    asked: Mutex<Vec<PermissionAsk>>,
    withdrawn: Mutex<usize>,
}

impl Permissions for Person {
    fn ask(&self, ask: PermissionAsk, withdrawn: Withdrawn) -> Option<String> {
        self.asked.lock().unwrap().push(ask);
        loop {
            if let Some(answer) = self.answer.lock().unwrap().clone() {
                return answer;
            }
            if withdrawn.is_withdrawn() {
                *self.withdrawn.lock().unwrap() += 1;
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

const GRACE: Duration = Duration::from_secs(120);

fn kimi() -> AgentCommand {
    AgentCommand {
        client: "kimi".into(),
        executable: "kimi".into(),
        arguments: vec!["acp".into()],
        environment: Default::default(),
        stale: ErrorMark {
            codes: vec!["stale".into()],
            words: vec!["changed".into()],
        },
        in_use: ErrorMark::default(),
        oldest: None,
        grace_ms: None,
        lock: None,
        v1: false,
    }
}

fn folder() -> PathBuf {
    std::env::temp_dir()
}

fn drive(fake: &Arc<Fake>) -> (Arc<Acp>, Arc<Person>) {
    let person = Arc::new(Person::default());
    (Acp::new(person.clone(), fake.launcher(), GRACE), person)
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

/// What an order sent to no helper gets: it was not done.
fn gone() -> AcpError {
    AcpError::Failed("the ACP helper stopped".into())
}

/// Whether an order's outcome is unknown.
fn uncertain<T>(answer: &Result<T, AcpError>) -> bool {
    matches!(answer, Err(AcpError::Uncertain(_)))
}

#[test]
fn the_helper_starts_with_the_first_order_and_tells_where_its_turns_run() {
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let (acp, person) = drive(&fake);
    assert!(!acp.running("kimi", "session_1"));
    assert!(fake.log().is_empty());
    assert_eq!(
        acp.start(&kimi(), &folder(), "one", &[]),
        Ok("session_1".into())
    );
    // Known from the events before the reply: nothing more is asked.
    assert!(acp.running("kimi", "session_1"));
    assert!(!acp.running("codex", "session_1"));
    *person.answer.lock().unwrap() = Some(Some("allow_once".into()));
    until("the turn's end", || !acp.running("kimi", "session_1"));
    assert_eq!(
        acp.send(&kimi(), "session_1", &folder(), "two", &[]),
        Ok(())
    );
    let begins = [
        "launch",
        "hello 120000",
        "new session_1",
        "prompt session_1 one",
    ];
    assert_eq!(fake.log()[..4], begins);
    assert_eq!((fake.count("launch"), fake.count("open session_1")), (1, 1));
    acp.stop();
}

#[test]
fn a_question_goes_to_the_person_and_their_answer_to_the_helper() {
    for (answer, heard) in [
        (Some("allow_once".to_owned()), "chose allow_once"),
        (None, "cancelled"),
    ] {
        let fake = Fake::new(Offers {
            ask: true,
            ..Offers::default()
        });
        let (acp, person) = drive(&fake);
        *person.answer.lock().unwrap() = Some(answer);
        acp.start(&kimi(), &folder(), "list files", &[]).unwrap();
        until("the answer", || fake.count(heard) == 1);
        let asked = person.asked.lock().unwrap().clone();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].input, json!({ "command": "ls" }));
        assert_eq!(asked[0].options[0].kind, ChoiceKind::AllowOnce);
        acp.stop();
    }
}

#[test]
fn an_agents_refusal_keeps_its_kind_and_words() {
    let fake = Fake::new(Offers {
        in_use: true,
        ..Offers::default()
    });
    let (acp, _) = drive(&fake);
    let refused = acp.send(&kimi(), "session_old", &folder(), "hi", &[]);
    let Err(AcpError::InUse(words)) = refused else {
        panic!("{refused:?}");
    };
    assert!(words.contains("another Kimi Code CLI instance"), "{words}");
    assert!(!acp.running("kimi", "session_old"));
    acp.stop();
}

/// A turn stopped while it waits on a question takes the question with it,
/// though the agent never says that it withdrew it.
#[test]
fn a_stopped_turn_withdraws_the_question_it_waited_on() {
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let (acp, person) = drive(&fake);
    acp.start(&kimi(), &folder(), "one", &[]).unwrap();
    until("the question", || person.asked.lock().unwrap().len() == 1);
    assert!(acp.cancel("kimi", "session_1"));
    until("the withdrawal", || *person.withdrawn.lock().unwrap() == 1);
    acp.stop();
}

#[test]
fn a_helper_that_dies_leaves_its_orders_uncertain_and_starts_once_more() {
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let (acp, person) = drive(&fake);
    acp.start(&kimi(), &folder(), "one", &[]).unwrap();
    until("the question", || person.asked.lock().unwrap().len() == 1);
    fake.die_at_the_next_order();
    let unknown = acp.send(&kimi(), "session_old", &folder(), "hi", &[]);
    assert!(uncertain(&unknown), "{unknown:?}");
    // Its turn is over with it, and nobody waits for an answer any more.
    assert!(!acp.running("kimi", "session_1"));
    until("the withdrawal", || *person.withdrawn.lock().unwrap() == 1);
    assert_eq!(acp.off(), None);

    assert_eq!(
        acp.start(&kimi(), &folder(), "two", &[]),
        Ok("session_1".into())
    );
    assert_eq!(fake.count("launch"), 2);
    fake.die_at_the_next_order();
    let unknown = acp.start(&kimi(), &folder(), "three", &[]);
    assert!(uncertain(&unknown), "{unknown:?}");
    // Twice is enough: it says so, and no third one starts.
    let notice = acp.off().unwrap();
    assert!(notice.contains("twice"), "{notice}");
    let off = acp.start(&kimi(), &folder(), "four", &[]);
    assert_eq!(off, Err(AcpError::Unsupported(notice)));
    assert_eq!(fake.count("launch"), 2);
    acp.stop();
}

#[test]
fn without_its_helper_the_route_is_off_and_says_why() {
    let fake = Fake::new(Offers {
        missing: true,
        ..Offers::default()
    });
    let (acp, _) = drive(&fake);
    let notice = acp.off().unwrap();
    let off = acp.start(&kimi(), &folder(), "hello", &[]);
    assert_eq!(off, Err(AcpError::Unsupported(notice)));
    assert_eq!(fake.count("launch"), 0);
    acp.stop();
}

#[test]
fn a_helper_of_another_version_is_refused_and_not_started_again() {
    let fake = Fake::new(Offers {
        protocol: Some(wire::PROTOCOL + 1),
        ..Offers::default()
    });
    let (acp, _) = drive(&fake);
    let refused = acp.start(&kimi(), &folder(), "hello", &[]);
    let notice = acp.off().unwrap();
    assert!(notice.contains("another version"), "{notice}");
    assert_eq!(refused, Err(AcpError::Unsupported(notice.clone())));
    let again = acp.start(&kimi(), &folder(), "hello", &[]);
    assert_eq!(again, Err(AcpError::Unsupported(notice)));
    assert_eq!(fake.count("launch"), 1);
    until("the helper's end", || fake.count("gone") == 1);
}

#[test]
fn stopping_ends_the_helper_and_no_order_starts_another() {
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let (acp, _) = drive(&fake);
    acp.start(&kimi(), &folder(), "hello", &[]).unwrap();
    assert!(acp.running("kimi", "session_1"));
    acp.stop();
    assert_eq!(fake.count("stop"), 1);
    assert!(!acp.running("kimi", "session_1"));
    assert_eq!(acp.start(&kimi(), &folder(), "hello", &[]), Err(gone()));
    assert_eq!(fake.count("launch"), 1);
    // One never started has nothing to stop.
    drive(&fake).0.stop();
}

#[test]
fn a_helper_that_ends_before_its_hello_read_no_order() {
    let fake = Fake::new(Offers {
        silent: true,
        ..Offers::default()
    });
    let (acp, _) = drive(&fake);
    let failed = acp.start(&kimi(), &folder(), "hello", &[]);
    assert_eq!(failed, Err(gone()));
    acp.stop();
}

/// An `Acp` that gives an order up after 100 ms.
fn hurried(fake: &Arc<Fake>) -> Arc<Acp> {
    let deadline = Duration::from_millis(100);
    Acp::with_deadline(
        Arc::new(Person::default()),
        fake.launcher(),
        GRACE,
        deadline,
    )
}

#[test]
fn an_order_that_takes_too_long_is_given_up_and_the_helper_says_if_its_words_left() {
    let fake = Fake::new(Offers::default());
    let acp = hurried(&fake);
    fake.stall("session_old", Stall::Opening);
    let began = Instant::now();
    let failed = acp.send(&kimi(), "session_old", &folder(), "hi", &[]);
    assert_eq!(failed, Err(AcpError::Failed("not opened in time".into())));
    fake.stall("session_old", Stall::Prompting);
    let unknown = acp.send(&kimi(), "session_old", &folder(), "hi", &[]);
    assert!(uncertain(&unknown), "{unknown:?}");
    assert!(began.elapsed() < Duration::from_secs(5));
    // The helper is well: the next order goes through it.
    fake.go_on("session_old");
    assert_eq!(
        acp.send(&kimi(), "session_old", &folder(), "hi", &[]),
        Ok(())
    );
    assert_eq!((fake.count("launch"), fake.count("give up")), (1, 2));
    acp.stop();
}

#[test]
fn a_helper_that_hangs_is_ended_and_another_starts() {
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let acp = hurried(&fake);
    acp.start(&kimi(), &folder(), "hello", &[]).unwrap();
    assert!(acp.running("kimi", "session_1"));
    fake.stall("session_old", Stall::Hanging);
    let unknown = acp.send(&kimi(), "session_old", &folder(), "hi", &[]);
    assert!(uncertain(&unknown), "{unknown:?}");
    until("the helper's end", || fake.count("gone") == 1);
    assert!(!acp.running("kimi", "session_1"));
    fake.go_on("session_old");
    assert_eq!(
        acp.send(&kimi(), "session_old", &folder(), "hi", &[]),
        Ok(())
    );
    assert_eq!(fake.count("launch"), 2);
    acp.stop();
}

/// A helper that reads nothing at all, so its input soon takes no more.
struct Deaf;

impl Launch for Deaf {
    fn missing(&self) -> Option<String> {
        None
    }

    fn launch(&self) -> Result<Helper, String> {
        let (input, orders) = std::io::pipe().unwrap();
        let (output, mut events) = std::io::pipe().unwrap();
        let hello = format!(r#"{{"type":"hello","protocol":{}}}"#, wire::PROTOCOL);
        std::io::Write::write_all(&mut events, format!("{hello}\n").as_bytes()).unwrap();
        // Both ends stay open, as a hung process's do.
        std::mem::forget((input, events));
        Ok(Helper {
            orders: Box::new(orders),
            events: Box::new(output),
            process: None,
        })
    }
}

#[test]
fn a_helper_that_reads_nothing_holds_no_order_past_its_deadline() {
    let person = Arc::new(Person::default());
    let deadline = Duration::from_millis(100);
    let acp = Acp::with_deadline(person, Arc::new(Deaf), GRACE, deadline);
    let (done, answered) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // More than a pipe holds.
        let text = "x".repeat(1024 * 1024);
        let _ = done.send(acp.send(&kimi(), "session_old", &folder(), text.as_str(), &[]));
    });
    let answer = answered.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(uncertain(&answer), "{answer:?}");
}

#[test]
fn the_app_and_the_helper_keep_the_same_protocol() {
    let helpers = include_str!("../../../../apps/acp/src/wire.rs");
    assert!(
        include_str!("wire.rs") == helpers,
        "Copy src/apps/acp/src/wire.rs over src/crates/platform/src/acp/wire.rs"
    );
}

/// The lines themselves, so a change to them is seen, and `PROTOCOL` raised.
#[test]
fn each_line_is_written_as_the_other_side_reads_it() {
    let order = Order::Answer {
        ask: 3,
        option: None,
    };
    let question = PermissionAsk {
        interaction: None,
        client: "kimi".into(),
        session: "session_1".into(),
        title: "Run ls".into(),
        kind: None,
        input: json!({ "command": "ls" }),
        options: vec![PermissionChoice {
            id: "a".into(),
            name: "Allow".into(),
            kind: ChoiceKind::Other("allow_folder".into()),
        }],
        call: Some("call_1".into()),
    };
    let in_use = Outcome::Error(AcpError::InUse("open".into()));
    let hello = Order::Hello {
        protocol: 1,
        grace_ms: 120_000,
    };
    let start = Order::Start {
        id: 1,
        command: kimi(),
        folder: "project".into(),
        prompt: "hi".into(),
        options: Vec::new(),
    };
    for (order, line) in [
        (hello, json!({"type":"hello","protocol":1,"graceMs":120000})),
        (
            start,
            json!({"type":"start","id":1,"command":{"client":"kimi","executable":"kimi","arguments":["acp"],"environment":{},"stale":{"codes":["stale"],"words":["changed"]},"inUse":{"codes":[],"words":[]}},"folder":"project","text":"hi"}),
        ),
        (order, json!({"type":"answer","ask":3,"option":null})),
        (Order::GiveUp { id: 1 }, json!({"type":"giveUp","id":1})),
        (Order::Stop, json!({"type":"stop"})),
    ] {
        assert_eq!(serde_json::to_value(&order).unwrap(), line);
        assert_eq!(serde_json::from_value::<Order>(line).unwrap(), order);
    }
    let reply = |outcome| Event::Reply { id: 1, outcome };
    for (event, line) in [
        (
            reply(Outcome::Ok(Some("session_1".into()))),
            json!({"type":"reply","id":1,"ok":"session_1"}),
        ),
        (
            reply(Outcome::Ok(None)),
            json!({"type":"reply","id":1,"ok":null}),
        ),
        (
            reply(in_use),
            json!({"type":"reply","id":1,"error":{"kind":"inUse","words":"open"}}),
        ),
        (
            reply(Outcome::Error(AcpError::Uncertain("gone".into()))),
            json!({"type":"reply","id":1,"error":{"kind":"uncertain","words":"gone"}}),
        ),
        (
            Event::Ask { ask: 3, question },
            json!({"type":"ask","ask":3,"client":"kimi","session":"session_1","title":"Run ls","kind":null,"input":{"command":"ls"},"options":[{"id":"a","name":"Allow","kind":"allow_folder"}],"call":"call_1"}),
        ),
        (
            Event::Withdrawn { ask: 3 },
            json!({"type":"withdrawn","ask":3}),
        ),
        (
            Event::Running {
                client: "kimi".into(),
                session: "session_1".into(),
                running: true,
                turn_id: None,
            },
            json!({"type":"running","client":"kimi","session":"session_1","running":true}),
        ),
    ] {
        assert_eq!(serde_json::to_value(&event).unwrap(), line);
        assert_eq!(serde_json::from_value::<Event>(line).unwrap(), event);
    }
}
