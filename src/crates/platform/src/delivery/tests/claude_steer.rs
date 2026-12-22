//! A steer into a Claude Code session's turn in progress, through Agent
//! HUD's plugin in the session.
use super::*;

/// The turn in progress, by its prompt's id, as Claude Code names it.
const TURN: &str = "85863a67-2a9e-48d9-9ee7-c1d9126f703e";

/// The session checks in from a plugin that takes a steer, in the Claude app
/// (words only, channel version 2), as Claude Code 2.1.346 does there.
fn steerable(fixture: &Fixture) {
    let folder = fixture.paths().claude_channel.join("sessions");
    private_dir(&folder).unwrap();
    atomic_json(
        &folder.join(format!("{SESSION}.json")),
        &json!({"at":millis(SystemTime::now()),"version":"2.1.346","channelVersion":2,"steers":true}),
    )
    .unwrap();
}

/// The plugin in the session: it answers the next steer left with `answer`,
/// and returns the file it took.
fn plugin(fixture: &Fixture, answer: Value) -> std::thread::JoinHandle<Value> {
    let file = fixture.prompt();
    std::thread::spawn(move || {
        for _ in 0..400 {
            let left = fs::read(&file).ok();
            if let Some(left) = left.and_then(|bytes| serde_json::from_slice(&bytes).ok()) {
                atomic_json(&file, &answer).unwrap();
                return left;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no steer was left");
    })
}

fn steer() -> SendRequest {
    SendRequest {
        operation: Operation::Steer,
        form: PromptForm::Own,
        ..request(Provider::Claude)
    }
}

fn read_back(service: &LocalClients) -> Receipt {
    service
        .receipt(Provider::Claude, SESSION, REQUEST)
        .unwrap()
        .unwrap()
}

/// Claude Code takes a steer in after the tool calls under way, which may
/// run for long: the send returns once Claude Code has the words, and the
/// receipt says later that they went in, and into which turn.
#[test]
fn a_steer_reads_taken_until_claude_code_takes_it_into_the_turn() {
    let fixture = Fixture::new();
    steerable(&fixture);
    let service = fixture.service(Provider::Claude);
    let handed = json!({"takenAt":1,"queuedAt":2,"steering":TURN});
    let answering = plugin(&fixture, handed.clone());
    let sent = service
        .send(SendRequest {
            expected_turn_id: Some(TURN.into()),
            ..steer()
        })
        .unwrap();
    let left = answering.join().unwrap();
    assert_eq!(left["turn"], TURN);
    assert_eq!(left["mode"], "steer");
    assert_eq!(left["asUser"], true, "the person's own words stay theirs");
    assert_eq!(left["text"], "fixture prompt only");
    assert_eq!(
        left["expiresAt"].as_u64().unwrap() - left["at"].as_u64().unwrap(),
        8_000,
        "a steer is taken only while it is current"
    );
    assert_eq!((sent.state, &sent.reason), (DeliveryState::Taken, &None));
    assert_eq!(sent.turn_id.as_deref(), Some(TURN), "the turn it is for");

    // However long the tool call runs, the file stays and nothing is final.
    let later = SystemTime::now() + Duration::from_secs(3 * 3_600);
    service.maintain(later).unwrap();
    assert_eq!(read_back(&service).state, DeliveryState::Taken);
    // It can be neither withdrawn nor sent again.
    let cancel = service.cancel(Provider::Claude, SESSION, REQUEST);
    assert!(matches!(cancel, Err(Failure::Unsupported(_))));
    let back = service.take_back(Provider::Claude, SESSION, REQUEST, later);
    assert_eq!(back.unwrap(), TakenBack::No);

    atomic_json(
        &fixture.prompt(),
        &json!({"takenAt":1,"startedAt":3,"steeredInto":TURN}),
    )
    .unwrap();
    let went = read_back(&service);
    assert_eq!(went.state, DeliveryState::Steered);
    assert_eq!(went.turn_id.as_deref(), Some(TURN));
}

/// The turn gave its last answer before it took the words: Claude Code
/// begins the next turn with them, so they went in, into no turn they name.
#[test]
fn a_steer_that_missed_the_turn_began_one_of_its_own() {
    let fixture = Fixture::new();
    steerable(&fixture);
    let service = fixture.service(Provider::Claude);
    let answering = plugin(&fixture, json!({"takenAt":1,"queuedAt":2,"steering":TURN}));
    service.send(steer()).unwrap();
    answering.join().unwrap();
    atomic_json(&fixture.prompt(), &json!({"takenAt":1,"startedAt":3})).unwrap();
    let went = read_back(&service);
    assert_eq!((went.state, went.turn_id), (DeliveryState::Started, None));
}

/// Claude Code drops the words when the person stops the turn first: the
/// receipt says so, and why, however late that is.
#[test]
fn a_steer_claude_code_dropped_reads_refused() {
    let fixture = Fixture::new();
    steerable(&fixture);
    let service = fixture.service(Provider::Claude);
    let answering = plugin(&fixture, json!({"takenAt":1,"queuedAt":2,"steering":TURN}));
    service.send(steer()).unwrap();
    answering.join().unwrap();
    let why = "the prompt was removed from the queue before it ran";
    atomic_json(&fixture.prompt(), &json!({"takenAt":1,"refused":why})).unwrap();
    let dropped = read_back(&service);
    assert_eq!(dropped.state, DeliveryState::Refused);
    assert_eq!(dropped.reason.as_deref(), Some(why));
    assert_eq!(undelivered::code(&dropped), Some(undelivered::REFUSED));
    assert_eq!(dropped.turn_id, None);
}

#[test]
fn a_steer_with_no_turn_in_progress_is_refused_and_never_queued() {
    let fixture = Fixture::new();
    steerable(&fixture);
    let service = fixture.service(Provider::Claude);
    let answering = plugin(&fixture, json!({"takenAt":1,"refused":NO_TURN_TO_STEER}));
    let sent = service.send(steer()).unwrap();
    answering.join().unwrap();
    assert_eq!(sent.state, DeliveryState::Failed);
    assert!(sent.reason.unwrap().contains(NO_TURN_TO_STEER));
    let folder = fixture.prompt().parent().unwrap().to_owned();
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
}

/// Only a session whose own plugin says so takes one; an older plugin, or
/// one in an older Claude Code, is left nothing.
#[test]
fn only_a_session_whose_plugin_takes_a_steer_is_offered_one() {
    let fixture = Fixture::new();
    let service = fixture.service(Provider::Claude);
    let steers = || service.turn_controls(Provider::Claude, SESSION);
    assert_eq!(steers(), TurnControls::default(), "it never checked in");
    fixture.checkin();
    assert_eq!(steers(), TurnControls::default());
    assert!(matches!(
        service.send(steer()),
        Err(Failure::Unsupported(why)) if why.contains("/reload-plugins")
    ));
    assert!(!fixture.prompt().exists());
    steerable(&fixture);
    let takes = TurnControls {
        steer: true,
        stop: false,
    };
    assert_eq!(steers(), takes);
    let sessions = fixture.paths().claude_channel.join("sessions");
    for entry in [
        json!({"steers":true,"stopTurn":null}),
        json!({"steers":true,"asleep":true}),
    ] {
        atomic_json(&sessions.join(format!("{SESSION}.json")), &entry).unwrap();
        assert_eq!(steers(), TurnControls::default());
    }
    atomic_json(
        &sessions.join(format!("{SESSION}.json")),
        &json!({"ended":1}),
    )
    .unwrap();
    assert_eq!(steers(), TurnControls::default());
}

/// A model, a thinking level and a slash command run before a turn: a
/// message that names one waits for this turn to end, and is no steer.
#[test]
fn a_message_that_changes_the_session_is_no_steer() {
    let fixture = Fixture::new();
    steerable(&fixture);
    let service = fixture.service(Provider::Claude);
    assert!(service.steers(&steer()));
    let with = |change: &dyn Fn(&mut SendRequest)| {
        let mut request = steer();
        change(&mut request);
        request
    };
    for request in [
        with(&|request| request.model = Some("opus".into())),
        with(&|request| request.reasoning_effort = Some("high".into())),
        with(&|request| request.text = "/compact".into()),
    ] {
        assert!(!service.steers(&request), "{request:?}");
        assert!(service.send(request).is_err());
    }
    assert!(!fixture.prompt().exists());
}

#[test]
fn claude_stop_requires_a_live_turn_and_returns_the_plugin_receipt() {
    let fixture = Fixture::new();
    steerable(&fixture);
    let service = fixture.service(Provider::Claude);
    let stop = SendRequest {
        operation: Operation::Interrupt,
        text: String::new(),
        ..steer()
    };
    assert!(!service.turn_controls(Provider::Claude, SESSION).stop);
    assert!(service.send(stop.clone()).is_err());
    assert!(!fixture.prompt().exists());
    let file = fixture
        .paths()
        .claude_channel
        .join("sessions")
        .join(format!("{SESSION}.json"));
    atomic_json(
        &file,
        &json!({"stopTurn":TURN,"steers":true,"at":millis(SystemTime::now())}),
    )
    .unwrap();
    assert_eq!(
        service.turn_controls(Provider::Claude, SESSION),
        TurnControls {
            steer: true,
            stop: true
        }
    );
    let answering = plugin(&fixture, json!({"takenAt":1,"stoppedAt":2,"stopped":TURN}));
    let receipt = service.send(stop.clone()).unwrap();
    let left = answering.join().unwrap();
    assert_eq!(left["mode"], "stop");
    assert_eq!(left["turn"], TURN);
    assert_eq!(receipt.state, DeliveryState::Interrupted);
    assert_eq!(receipt.turn_id.as_deref(), Some(TURN));
    atomic_json(&file, &json!({"ended":true})).unwrap();
    assert!(!service.turn_controls(Provider::Claude, SESSION).stop);
    assert_eq!(
        service.send(stop).unwrap().state,
        DeliveryState::Interrupted
    );
}

#[test]
fn sleeping_desktop_queues_words_but_never_a_turn_control() {
    let fixture = Fixture::new();
    fixture.checkin();
    let service = fixture.service(Provider::Claude);
    let file = fixture
        .paths()
        .claude_channel
        .join("sessions")
        .join(format!("{SESSION}.json"));
    atomic_json(
        &file,
        &json!({"at":millis(SystemTime::now()),"asleep":true,"steers":true,"channelVersion":2}),
    )
    .unwrap();
    assert!(service.send(steer()).is_err());
    assert!(!fixture.prompt().exists());
    let send = || service.send(request(Provider::Claude)).unwrap();
    assert_eq!(send().state, DeliveryState::Waiting);
    assert!(fixture.prompt().is_file());
    fixture.checkin();
    atomic_json(&fixture.prompt(), &json!({"takenAt":1,"startedAt":2})).unwrap();
    assert_eq!(send().state, DeliveryState::Started);
}
