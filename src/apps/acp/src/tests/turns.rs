//! One order from start to end: when its session is open, when it counts as
//! taken, and what the agent's errors make of it.
use super::*;
use agent_client_protocol::{v1::schema as s, Error, ErrorCode};

const STALE: &str =
    "Session was updated by another client. Close and reopen the session, then retry.";
const IN_USE: &str = "This session is in use by another Kimi Code CLI instance. Stop the session in that instance or exit it, then try again.";

/// Kimi Code 2.8.1's own.
fn stale() -> Error {
    Error::new(-32600, STALE).data(json!({ "code": "session.stale" }))
}

/// The same error told only by its code, and only by its words.
fn stale_each_way() -> [Error; 3] {
    let code = Error::new(-32603, "No").data(json!({ "code": "session.stale" }));
    [stale(), code, Error::new(-32603, STALE)]
}

fn in_use_each_way() -> [Error; 3] {
    let internal = Error::internal_error;
    [
        internal().data(json!({ "details": IN_USE })),
        internal().data(json!({ "code": "session.occupied" })),
        internal().data(json!(IN_USE)),
    ]
}

/// An agent that opens and closes sessions, in v1 or v2.
fn agent(v2: bool) -> Arc<Fake> {
    Fake::new(Offers {
        v2,
        resume: true,
        close: true,
        ..Offers::default()
    })
}

/// What `fake` was asked about its sessions, in order.
fn asked(fake: &Fake) -> Vec<String> {
    let process = ["connect", "initialize", "gone"];
    let mut log = fake.log();
    log.retain(|line| !process.contains(&line.as_str()));
    log
}

/// Waits until `fake` closed sessions `times` times.
fn closed(fake: &Fake, times: usize) {
    let closes = |log: Vec<String>| log.iter().filter(|l| l.starts_with("close ")).count();
    until("the close", || closes(fake.log()) == times);
}

#[test]
fn every_order_opens_its_session_and_closes_it_at_its_turns_end_in_one_process() {
    for v2 in [false, true] {
        let fake = agent(v2);
        let app = drive(&fake, LONG);
        assert_eq!(app.start("one"), "session_1");
        until("the first turn's end", || !app.running("session_1"));
        for text in ["two", "three"] {
            assert_eq!(app.send("session_1", text), Ok(None));
            until("the turn's end", || !app.running("session_1"));
        }
        let expected = [
            "new session_1",
            "prompt session_1 one",
            "close session_1",
            "resume session_1",
            "prompt session_1 two",
            "close session_1",
            "resume session_1",
            "prompt session_1 three",
            "close session_1",
        ];
        assert_eq!(asked(&fake), expected);
        // A v1 agent's first process was spoken to in v2, and no other ended.
        let connects = if v2 { 1 } else { 2 };
        assert_eq!(fake.count("connect"), connects);
        app.stop().unwrap();
        assert_eq!(asked(&fake).len(), expected.len());
    }
}

#[test]
fn a_session_stays_open_while_its_turn_runs_and_the_app_knows_with_the_reply() {
    let fake = Fake::new(Offers {
        close: true,
        shows: Some(says),
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let release = fake.hold();
    let session = app.start("hello");
    let events = app.events();
    let replied = |event: &Event| matches!(event, Event::Reply { .. });
    let replied = events.iter().position(replied).unwrap();
    let running = Event::Running {
        client: "kimi".into(),
        session: session.clone(),
        running: true,
        turn_id: None,
    };
    assert!(events[..replied].contains(&running), "{events:?}");
    assert!(!saw(&fake, "close session_1"));
    release.send(()).unwrap();
    until("the turn's end", || !app.running(&session));
    app.stop().unwrap();
}

/// A turn is over only once its session is closed, so the next order opens
/// it after that. One the agent never closes does not stay taken.
#[test]
fn a_session_the_agent_does_not_close_takes_the_next_order() {
    let fake = Fake::new(Offers {
        resume: true,
        close: true,
        hangs: true,
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let session = app.start("one");
    closed(&fake, 1);
    assert!(app.running(&session));
    let busy = app.send(&session, "two");
    assert_eq!(busy, Err(AcpError::Failed("a turn is running".into())));
    until("the turn's end", || !app.running(&session));
    assert_eq!(app.send(&session, "two"), Ok(None));
    app.stop().unwrap();
}

#[test]
fn a_session_is_resumed_or_else_loaded_and_otherwise_cannot_be_opened() {
    for (resume, load, opened) in [
        (true, true, "resume session_old"),
        (false, true, "load session_old"),
    ] {
        let fake = Fake::new(Offers {
            resume,
            load,
            ..Offers::default()
        });
        let app = drive(&fake, LONG);
        assert_eq!(app.send("session_old", "hi"), Ok(None));
        assert_eq!(asked(&fake), [opened, "prompt session_old hi"]);
        app.stop().unwrap();
    }
    let app = drive(&Fake::new(Offers::default()), LONG);
    let refused = app.send("session_old", "hi");
    assert!(
        matches!(refused, Err(AcpError::Unsupported(_))),
        "{refused:?}"
    );
    app.stop().unwrap();
}

#[test]
fn a_stale_session_is_reopened_once_and_takes_the_words_once() {
    for v2 in [false, true] {
        for error in stale_each_way() {
            let fake = agent(v2);
            let app = drive(&fake, LONG);
            fake.refuse("prompt", [error]);
            assert_eq!(app.send("session_old", "hi"), Ok(None));
            closed(&fake, 2);
            let expected = [
                "resume session_old",
                "refused session_old",
                "close session_old",
                "resume session_old",
                "prompt session_old hi",
                "close session_old",
            ];
            assert_eq!(asked(&fake), expected);
            app.stop().unwrap();
        }
    }
}

#[test]
fn a_session_stale_twice_took_nothing_and_fails() {
    for v2 in [false, true] {
        for error in stale_each_way() {
            let fake = agent(v2);
            let app = drive(&fake, LONG);
            fake.refuse("prompt", [stale(), error]);
            let refused = app.send("session_old", "hi");
            assert!(matches!(refused, Err(AcpError::Failed(_))), "{refused:?}");
            assert!(!app.running("session_old"));
            closed(&fake, 2);
            assert_eq!(fake.count("refused session_old"), 2);
            assert!(!saw(&fake, "prompt session_old hi"));
            app.stop().unwrap();
        }
    }
}

#[test]
fn a_session_in_use_takes_nothing_when_opened_reopened_or_prompted() {
    for v2 in [false, true] {
        for error in in_use_each_way() {
            for (opens, prompts) in [
                (vec![Some(error.clone())], vec![]),
                (vec![], vec![error.clone()]),
                (vec![None, Some(error.clone())], vec![stale()]),
            ] {
                let fake = agent(v2);
                let app = drive(&fake, LONG);
                fake.refuse("open", opens);
                fake.refuse("prompt", prompts);
                let refused = app.send("session_old", "hi");
                let Err(AcpError::InUse(_)) = refused else {
                    panic!("{error:?}: {refused:?}");
                };
                assert!(!app.running("session_old"));
                assert!(!saw(&fake, "prompt session_old hi"));
                app.stop().unwrap();
            }
        }
    }
}

/// Kimi Code 2.8.1's own error for a prompt while its session's turn runs,
/// which has the code of a refusal. It is told by its data's code: the same
/// words without it are a refusal still.
#[test]
fn a_session_whose_turn_runs_is_in_use_and_not_a_failure() {
    let words = "Invalid request: another turn is already in progress";
    let busy = Error::new(-32600, words).data(json!({ "code": "turn.agent_busy" }));
    for v2 in [false, true] {
        for (error, busy) in [(busy.clone(), true), (Error::new(-32600, words), false)] {
            let fake = agent(v2);
            let app = drive(&fake, LONG);
            fake.refuse("prompt", [error]);
            let answer = app.send("session_old", "hi");
            let as_expected = match &answer {
                Err(AcpError::InUse(said)) => busy && said.contains(words),
                Err(AcpError::Failed(_)) => !busy,
                _ => false,
            };
            assert!(as_expected, "{busy}: {answer:?}");
            // Nothing went in, and it is not sent again here.
            assert_eq!(fake.count("refused session_old"), 1);
            assert!(!saw(&fake, "prompt session_old hi"));
            app.stop().unwrap();
        }
    }
}

/// Another agent tells its errors its own way, and Kimi's are then nothing
/// to it. One that has none of its own has no error taken for one: were
/// any, every error would have the words sent again.
#[test]
fn each_agent_tells_its_own_errors() {
    let another = || AgentCommand {
        client: "another".into(),
        stale: mark(&["turn.outdated"], &["reload the chat"]),
        in_use: mark(&[], &["chat is busy"]),
        ..kimi()
    };
    let none = || AgentCommand {
        client: "another".into(),
        stale: ErrorMark::default(),
        in_use: ErrorMark::default(),
        ..kimi()
    };
    let outdated = Error::new(-32603, "No").data(json!({ "code": "turn.outdated" }));
    let reload = Error::new(-32603, "Please reload the chat");
    let busy = Error::new(-32603, "This chat is busy");
    let bare = Error::new(-32603, "");
    let [in_use, ..] = in_use_each_way();
    let unmarked = Error::new(-32603, STALE).data(json!({ "code": "" }));
    for (command, error, expected) in [
        (another(), outdated.clone(), "again"),
        (another(), reload, "again"),
        (another(), busy.clone(), "in use"),
        (another(), in_use.clone(), "uncertain"),
        (another(), unmarked.clone(), "uncertain"),
        (none(), outdated, "uncertain"),
        (none(), busy, "uncertain"),
        (none(), in_use, "uncertain"),
        (none(), unmarked, "uncertain"),
        (none(), bare, "uncertain"),
    ] {
        let fake = agent(false);
        let app = drive(&fake, LONG);
        fake.refuse("prompt", [error.clone()]);
        let answer = app.order(|id| Order::Send {
            id,
            command,
            session: "session_old".into(),
            folder: std::env::temp_dir(),
            prompt: "hi".into(),
            options: Vec::new(),
        });
        let got = match &answer {
            Ok(None) => "again",
            Err(AcpError::InUse(_)) => "in use",
            Err(AcpError::Uncertain(_)) => "uncertain",
            _ => "another",
        };
        assert_eq!(got, expected, "{error:?}: {answer:?}");
        let taken = usize::from(expected == "again");
        assert_eq!(fake.count("prompt session_old hi"), taken);
        assert_eq!(fake.count("refused session_old"), 1);
        app.stop().unwrap();
    }
}

/// Kimi Code's words for the person are kept.
#[test]
fn a_session_in_use_says_so_in_the_agents_words() {
    let fake = agent(false);
    let app = drive(&fake, LONG);
    let [error, ..] = in_use_each_way();
    fake.refuse("open", [error]);
    let Err(AcpError::InUse(words)) = app.send("session_old", "hi") else {
        panic!("{:?}", app.events());
    };
    assert!(words.contains(IN_USE), "{words}");
    app.stop().unwrap();
}

/// Only these say that the agent turned the prompt down before it did
/// anything with it. After any other error it may have taken it, so the
/// words are never sent again.
#[test]
fn an_error_before_the_prompt_was_taken_is_a_refusal_only_when_it_says_so() {
    let port = json!({ "details": "listen EADDRINUSE: address already in use :::3000" });
    // The protocol's own error for a missing sign-in is told as that
    // (`an_agent_that_asks_for_a_sign_in_is_told_from_one_that_failed`).
    let refused = [-32600, -32601, -32602];
    let unclear = [-32603, -32700, -32800, -32002, -32050];
    let errors = (refused
        .map(|code| (Error::new(code, "No"), true))
        .into_iter())
    .chain(unclear.map(|code| (Error::new(code, "No"), false)))
    .chain([(Error::internal_error().data(port), false)]);
    for (error, refused) in errors {
        for v2 in [false, true] {
            let fake = agent(v2);
            let app = drive(&fake, LONG);
            fake.refuse("prompt", [error.clone()]);
            let answer = app.send("session_old", "hi");
            let (failed, uncertain) = (
                matches!(answer, Err(AcpError::Failed(_))),
                matches!(answer, Err(AcpError::Uncertain(_))),
            );
            assert_eq!((failed, uncertain), (refused, !refused), "{error:?}");
            closed(&fake, 1);
            until("the turn's end", || !app.running("session_old"));
            let expected = [
                "resume session_old",
                "refused session_old",
                "close session_old",
            ];
            assert_eq!(asked(&fake), expected, "{error:?}");
            app.stop().unwrap();
        }
    }
}

/// Nothing was sent yet, whatever the error.
#[test]
fn an_error_while_opening_a_session_fails() {
    for v2 in [false, true] {
        let fake = agent(v2);
        let app = drive(&fake, LONG);
        fake.refuse("open", [Error::internal_error()]);
        let failed = app.send("session_old", "hi");
        assert!(matches!(failed, Err(AcpError::Failed(_))), "{failed:?}");
        assert_eq!(asked(&fake), ["resume session_old"]);
        app.stop().unwrap();
    }
}

/// Even the error that says the session is stale, right after the turn
/// showed itself.
#[test]
fn an_error_after_the_prompt_was_taken_ends_the_turn_and_sends_nothing_again() {
    for (ask, shows) in [(false, Some(says as fn() -> _)), (true, None)] {
        let fake = Fake::new(Offers {
            resume: true,
            close: true,
            ask,
            shows,
            ..Offers::default()
        });
        let app = drive(&fake, LONG);
        fake.fail_turn(stale());
        assert_eq!(app.send("session_old", "hi"), Ok(None));
        until("the turn's end", || !app.running("session_old"));
        let mut asked = asked(&fake);
        asked.retain(|line| line != "chose allow_once");
        let expected = [
            "resume session_old",
            "prompt session_old hi",
            "close session_old",
        ];
        assert_eq!(asked, expected);
        app.stop().unwrap();
    }
}

#[test]
fn a_v1_turn_that_shows_itself_took_its_prompt() {
    fn chunk() -> s::ContentChunk {
        s::ContentChunk::new("Well".into())
    }
    let shows: [fn() -> SessionUpdate; 6] = [
        || SessionUpdate::UserMessageChunk(chunk()),
        || SessionUpdate::AgentMessageChunk(chunk()),
        || SessionUpdate::AgentThoughtChunk(chunk()),
        || SessionUpdate::ToolCall(s::ToolCall::new("call_1", "Run ls")),
        || {
            let fields = s::ToolCallUpdateFields::new();
            SessionUpdate::ToolCallUpdate(s::ToolCallUpdate::new("call_1", fields))
        },
        || SessionUpdate::Plan(s::Plan::new(vec![])),
    ];
    for shows in shows {
        let fake = Fake::new(Offers {
            shows: Some(shows),
            ..Offers::default()
        });
        let app = drive(&fake, LONG);
        let _running = fake.hold();
        let session = app.start("hello");
        assert!(app.running(&session), "{:?}", shows());
        app.stop().unwrap();
    }
}

#[test]
fn a_v1_turn_that_asks_for_permission_took_its_prompt() {
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let app = App::new(fake.connector(), LONG, Person::IsAway);
    let session = app.start("list files");
    assert!(app.running(&session));
    app.stop().unwrap();
}

/// The fake sends every update that is no part of a turn with each prompt,
/// and replays a history whenever it loads a session: were either taken for
/// the turn, these refusals would come too late.
#[test]
fn neither_a_replayed_history_nor_what_is_sent_at_any_time_shows_a_turn() {
    let fake = Fake::new(Offers {
        load: true,
        close: true,
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    fake.refuse("prompt", [stale(), stale()]);
    let refused = app.send("session_old", "hi");
    assert!(matches!(refused, Err(AcpError::Failed(_))), "{refused:?}");
    closed(&fake, 2);
    assert_eq!(fake.count("load session_old"), 2);
    assert_eq!(fake.count("refused session_old"), 2);
    app.stop().unwrap();

    // Nor does either make up for what a turn has not shown yet.
    let fake = Fake::new(Offers {
        load: true,
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let release = fake.hold();
    let sent = app.place(sending("session_old", "hi"));
    until("the prompt", || saw(&fake, "prompt session_old hi"));
    std::thread::sleep(Duration::from_millis(200));
    assert!(replies(&app.events(), sent).is_empty());
    release.send(()).unwrap();
    assert_eq!(app.reply(sent), Ok(None));
    app.stop().unwrap();
}

#[test]
fn a_v1_prompt_not_turned_down_for_a_while_counts_as_taken() {
    let fake = agent(false);
    let hello = Order::Hello {
        protocol: PROTOCOL,
        grace_ms: LONG.as_millis() as u64,
    };
    let quiet = Duration::from_millis(300);
    let app = App::greeting(&hello, fake.connector(), Person::IsAway, quiet);
    let release = fake.hold();
    // An error that comes later ends the turn and no more.
    fake.fail_turn(stale());
    let sending = sending("session_old", "hi");
    let began = Instant::now();
    assert_eq!(app.order(sending), Ok(None));
    assert!(began.elapsed() >= quiet, "{:?}", began.elapsed());
    assert!(app.running("session_old"));
    release.send(()).unwrap();
    until("the turn's end", || !app.running("session_old"));
    assert_eq!(fake.count("prompt session_old hi"), 1);
    assert!(!saw(&fake, "refused session_old"));
    app.stop().unwrap();
}

#[test]
fn a_start_whose_prompt_is_turned_down_says_so_and_its_session_is_closed() {
    for v2 in [false, true] {
        let [in_use, ..] = in_use_each_way();
        for error in [Error::invalid_params(), in_use, Error::internal_error()] {
            let fake = agent(v2);
            let app = drive(&fake, LONG);
            fake.refuse("prompt", [error.clone()]);
            let answer = app.try_start(kimi(), "hello");
            let as_expected = match &answer {
                Err(AcpError::Failed(_)) => error == Error::invalid_params(),
                Err(AcpError::Uncertain(_)) => error == Error::internal_error(),
                Err(AcpError::InUse(_)) => error.data.is_some(),
                _ => false,
            };
            assert!(as_expected, "{error:?}: {answer:?}");
            closed(&fake, 1);
            until("the turn's end", || !app.running("session_1"));
            let expected = ["new session_1", "refused session_1", "close session_1"];
            assert_eq!(asked(&fake), expected);
            app.stop().unwrap();
        }
    }
}

/// The agent turned the words down and hangs when it is to open the session
/// again: they are known not to have gone in, and never do.
#[test]
fn an_order_given_up_while_its_stale_session_reopens_fails() {
    let fake = Fake::new(Offers {
        resume: true,
        close: true,
        stalls: Some(Stall::Reopen),
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    fake.refuse("prompt", [stale()]);
    let stuck = app.place(sending("session_old", "hi"));
    until("the reopening", || fake.count("resume session_old") == 2);
    app.place(|_| Order::GiveUp { id: stuck });
    let failed = app.reply(stuck);
    assert!(matches!(failed, Err(AcpError::Failed(_))), "{failed:?}");
    until("the stuck process's end", || fake.count("gone") == 2);
    assert!(!app.running("session_old"));
    // The next order starts another process, which takes it.
    fake.go_on();
    assert_eq!(app.send("session_old", "again"), Ok(None));
    assert!(!saw(&fake, "prompt session_old hi"));
    app.stop().unwrap();
}

/// A new session's options are set before its first prompt, in order; one
/// the agent turns down stops the start before its words go.
#[test]
fn a_new_sessions_options_are_set_before_its_first_prompt() {
    use crate::wire::SessionOption;
    let option = |id: &str, value: &str| SessionOption {
        id: id.into(),
        value: value.into(),
    };
    let fake = agent(false);
    let app = drive(&fake, LONG);
    let options = vec![option("model", "k3"), option("mode", "plan")];
    let started = app.try_start_with(kimi(), "one", options).unwrap();
    assert_eq!(started.as_deref(), Some("session_1"));
    closed(&fake, 1);
    let log = asked(&fake);
    assert_eq!(
        log[..3],
        [
            "new session_1",
            "set session_1 model k3",
            "set session_1 mode plan"
        ]
    );
    assert!(log[3].starts_with("prompt session_1"), "{log:?}");

    let refused = app.try_start_with(kimi(), "two", vec![option("mode", "refused")]);
    assert!(matches!(refused, Err(AcpError::Failed(_))), "{refused:?}");
    assert!(!asked(&fake)
        .iter()
        .any(|line| line.starts_with("prompt session_2")));
}

/// A mode the person changed a session to goes on before the next words
/// into it; one the agent turns down keeps those words from going.
#[test]
fn a_changed_mode_is_set_before_the_next_prompt_into_a_session() {
    use crate::wire::SessionOption;
    let fake = agent(false);
    let app = drive(&fake, LONG);
    let send = |text: &str, mode: &str| {
        app.order(|id| Order::Send {
            id,
            command: kimi(),
            session: "session_old".into(),
            folder: std::env::temp_dir(),
            prompt: text.into(),
            options: vec![SessionOption {
                id: "mode".into(),
                value: mode.into(),
            }],
        })
    };
    assert_eq!(send("hi", "plan"), Ok(None));
    until("the turn's end", || !app.running("session_old"));
    let log = asked(&fake);
    let set = log
        .iter()
        .position(|line| *line == "set session_old mode plan");
    let prompt = log
        .iter()
        .position(|line| line.starts_with("prompt session_old"));
    assert!(set.is_some() && prompt.is_some() && set < prompt, "{log:?}");

    let refused = send("again", "refused");
    assert!(matches!(refused, Err(AcpError::Failed(_))), "{refused:?}");
    assert!(!asked(&fake).iter().any(|line| line.contains("again")));
    app.stop().unwrap();
}

/// A server older than its command asks for, or one that does not say, is
/// told nothing after `initialize`: no session is made or opened.
#[test]
fn a_server_older_than_its_command_asks_for_is_told_nothing_more() {
    let wants = |oldest: &str| AgentCommand {
        oldest: Some(oldest.into()),
        ..kimi()
    };
    for (version, oldest, driven) in [
        (Some("1.5.22"), "1.5.22", true),
        (Some("1.5.24"), "1.5.22", true),
        (Some("1.10.0"), "1.5.22", true),
        (Some("2.0"), "1.5.22", true),
        (Some("1.5.21"), "1.5.22", false),
        (Some("1.5"), "1.5.22", false),
        (Some("nightly"), "1.5.22", false),
        (None, "1.5.22", false),
    ] {
        let fake = Fake::new(Offers {
            version,
            resume: true,
            close: true,
            ..Offers::default()
        });
        let app = drive(&fake, LONG);
        let started = app.try_start(wants(oldest), "hi");
        let sent = app.order(|id| Order::Send {
            id,
            command: wants(oldest),
            session: "session_old".into(),
            folder: std::env::temp_dir(),
            prompt: "hi".into(),
            options: Vec::new(),
        });
        if driven {
            assert_eq!(started, Ok(Some("session_1".into())), "{version:?}");
            assert_eq!(sent, Ok(None), "{version:?}");
        } else {
            // It is told which version the server named, if any.
            let old = Err(AcpError::Old(version.unwrap_or_default().to_owned()));
            assert_eq!(started, old, "{version:?}");
            assert_eq!(sent, old, "{version:?}");
            assert_eq!(asked(&fake), [] as [&str; 0], "{version:?}");
        }
        app.stop().unwrap();
    }
    // One whose command asks for none is driven whatever it says.
    let app = drive(&agent(false), LONG);
    assert_eq!(app.send("session_old", "hi"), Ok(None));
    app.stop().unwrap();
}

/// What a failed turn shows of itself, as Antigravity's does.
fn fails() -> SessionUpdate {
    let words = "\n⚠ agent executor error: Error 403\n";
    SessionUpdate::AgentMessageChunk(s::ContentChunk::new(words.into()))
}

/// The app is told how each turn ended before it is told that the turn runs
/// no longer: why the agent stopped, its last words, and the error of one
/// that ended with one after its prompt was taken.
#[test]
fn the_app_is_told_how_a_turn_ended_and_what_the_agent_said_last() {
    let ended = |app: &App| {
        let events = app.events();
        let end = events.iter().position(|e| matches!(e, Event::Ended { .. }));
        let stops = |e: &Event| matches!(e, Event::Running { running: false, .. });
        let stopped = events.iter().position(stops);
        assert!(end.unwrap() < stopped.unwrap(), "{events:?}");
        match &events[end.unwrap()] {
            Event::Ended { session, end, .. } => (session.clone(), end.clone()),
            _ => unreachable!(),
        }
    };
    let fake = Fake::new(Offers {
        resume: true,
        shows: Some(fails),
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    assert_eq!(app.send("session_old", "hi"), Ok(None));
    until("the turn's end", || !app.running("session_old"));
    let (session, end) = ended(&app);
    assert_eq!(session, "session_old");
    assert_eq!(end.stop.as_deref(), Some("end_turn"));
    assert_eq!(end.error, None);
    assert_eq!(
        end.words.as_deref(),
        Some("\n⚠ agent executor error: Error 403\n")
    );
    app.stop().unwrap();
    // One that ends with an error, having said nothing.
    let fake = Fake::new(Offers {
        resume: true,
        ask: true,
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    fake.fail_turn(Error::new(-32603, "quota is used up"));
    assert_eq!(app.send("session_old", "hi"), Ok(None));
    until("the turn's end", || !app.running("session_old"));
    let (_, end) = ended(&app);
    assert_eq!((end.stop, end.words), (None, None));
    assert!(end.error.unwrap().contains("quota is used up"));
    app.stop().unwrap();
}

/// An order to stop a turn goes to the agent as the protocol's cancel, and
/// only for a session a turn of Agent HUD's runs in.
#[test]
fn a_running_turn_is_cancelled_and_no_other() {
    let fake = Fake::new(Offers {
        resume: true,
        ask: true,
        ..Offers::default()
    });
    let app = App::new(fake.connector(), LONG, Person::IsAway);
    let cancel = |session: &str| {
        let (client, session) = ("kimi".to_owned(), session.to_owned());
        app.place(|_| Order::Cancel { client, session });
    };
    cancel("session_old");
    assert_eq!(app.send("session_old", "hi"), Ok(None));
    until("the turn", || app.running("session_old"));
    cancel("session_other");
    cancel("session_old");
    until("the cancel", || fake.count("cancel session_old") == 1);
    assert_eq!(fake.count("cancel session_other"), 0);
    app.stop().unwrap();
}

/// An agent that asks for a sign-in took nothing, and is told from one that
/// failed: by the protocol's code for it, whatever it says, and by its
/// words under another code.
#[test]
fn an_agent_that_asks_for_a_sign_in_is_told_from_one_that_failed() {
    for (error, asked) in [
        (Error::new(-32000, "Sign in first"), true),
        (Error::new(-32603, "Authentication required"), true),
        (Error::new(-32603, "No such session"), false),
    ] {
        for what in ["open", "prompt"] {
            let fake = agent(false);
            let app = drive(&fake, LONG);
            fake.refuse(what, [error.clone()]);
            let refused = app.send("session_old", "hi");
            // A prompt turned down with another code may have been taken.
            let signed_out = matches!(refused, Err(AcpError::SignedOut(_)));
            let expected = asked && (what == "open" || error.code == ErrorCode::AUTH_REQUIRED);
            assert_eq!(signed_out, expected, "{what}: {refused:?}");
            app.stop().unwrap();
        }
    }
}

/// The app is told what a server said of itself, and a server its command
/// knows to speak v1 alone is started once, not once more for v2.
#[test]
fn the_app_is_told_what_a_server_offers_and_a_v1_server_is_started_once() {
    let fake = Fake::new(Offers {
        resume: true,
        close: true,
        version: Some("1.5.24"),
        ..Offers::default()
    });
    let app = drive(&fake, LONG);
    let known = AgentCommand { v1: true, ..kimi() };
    assert!(app.try_start(known, "hi").is_ok());
    assert_eq!(fake.count("connect"), 1, "{:?}", fake.log());
    let about = app.events().into_iter().find_map(|event| match event {
        Event::Agent { client, about } => Some((client, about)),
        _ => None,
    });
    let (client, about) = about.unwrap();
    assert_eq!(client, "kimi");
    assert_eq!(about.version.as_deref(), Some("1.5.24"));
    assert_eq!(about.offers, ["resume", "close"]);
    app.stop().unwrap();
}

/// A turn left by a run that is over is stopped by opening its session,
/// cancelling it and closing it, and no words go to it.
#[test]
fn a_left_turn_is_opened_cancelled_and_closed() {
    let fake = agent(false);
    let app = drive(&fake, LONG);
    let halt = |session: &str| {
        let session = session.to_owned();
        app.order(move |id| Order::Halt {
            id,
            command: kimi(),
            session,
            folder: std::env::temp_dir(),
        })
    };
    assert_eq!(halt("session_left"), Ok(None));
    let expected = [
        "resume session_left",
        "cancel session_left",
        "cancel session_left",
        "close session_left",
    ];
    assert_eq!(asked(&fake), expected);
    // One that cannot be opened says so, and is not cancelled.
    fake.refuse("open", [Error::new(-32002, "Session not found")]);
    assert!(matches!(halt("session_gone"), Err(AcpError::Failed(_))));
    assert_eq!(fake.count("cancel session_gone"), 0);
    app.stop().unwrap();
}
