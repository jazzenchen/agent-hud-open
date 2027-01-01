//! Antigravity's command line over ACP, on its own route: a start goes to
//! `agy acp` before the headless run, a later message goes into the session
//! it started, and its requests are the person's to answer, once each.
use super::super::{AcpDriver, Cards};
use crate::acp::fake::{Fake, Offers};
use crate::acp::{ChoiceKind, PermissionAsk, PermissionChoice, Permissions, Withdrawn};
use crate::delivery::fixtures::StartFixture;
use crate::delivery::*;
use agent_hud_agents::antigravity::routes::{AGY, LANGUAGE_SERVER};
use agent_hud_core::requests::{AutoApprove, Requests};
use serde_json::{json, Value};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

/// A conversation of the server's own, as it names them.
const CONVERSATION: &str = "2269bea1-0dfc-466b-a06b-8556241e0860";

fn driver(fixture: &StartFixture, fake: &Arc<Fake>) -> AcpDriver {
    driver_asking(fixture, fake, Requests::default())
}

/// The same, with its requests to the person in `requests`.
fn driver_asking(fixture: &StartFixture, fake: &Arc<Fake>, requests: Requests) -> AcpDriver {
    let program = fixture.root.join("bin/agy");
    AcpDriver::with_helper(requests, fake.launcher(), fixture.config(), program)
}

fn starts(fixture: &StartFixture, acp: Option<AcpDriver>, access: Access) -> SessionStarts {
    let mut config = fixture.config();
    config.antigravity_executable = Some(fixture.root.join("bin/agy"));
    let mut starts = SessionStarts::with_runner(config, fixture.receipts(), fixture.fake.clone())
        .unwrap()
        .with_acp(acp)
        .with_access(access);
    starts.set_application_folders(vec![fixture.root.join("Applications")]);
    starts.set_commands(Default::default());
    let project = fixture.home().join("project");
    starts.update_offers(&[
        json!({"id":"antigravity:old","source":"antigravity","cwd":project,"updatedAt":"2026-12-01T10:00:00Z","parentId":null}),
    ]);
    starts
}

fn clients(fixture: &StartFixture, fake: &Arc<Fake>, access: Access) -> LocalClients {
    let target = SessionTarget {
        provider: Provider::Antigravity,
        session_id: format!("antigravity:{CONVERSATION}"),
        thread_id: None,
        parent_id: None,
    };
    let paths = LocalClientPaths {
        claude_channel: fixture.root.join("claude-channel"),
        codex_data: fixture.home().join(".codex"),
        receipts: fixture.receipts(),
    };
    LocalClients::new(paths, vec![target])
        .unwrap()
        .with_acp(Some(driver(fixture, fake)))
        .with_access(access)
}

/// The same, with the conversation one Agent HUD started in the project.
fn started(fixture: &StartFixture, fake: &Arc<Fake>, access: Access) -> LocalClients {
    let clients = clients(fixture, fake, access);
    let project = fixture.home().join("project");
    let acp = clients.acp().unwrap();
    let noted = acp.started(Provider::Antigravity, CONVERSATION, &project);
    noted.unwrap();
    clients
}

fn message(id: &str, operation: Operation) -> SendRequest {
    SendRequest {
        provider: Provider::Antigravity,
        session_id: format!("antigravity:{CONVERSATION}"),
        request_id: id.into(),
        text: "And the other test".into(),
        form: PromptForm::Labelled,
        operation,
        expected_turn_id: None,
        model: None,
        images: Vec::new(),
        permission: None,
        reasoning_effort: None,
    }
}

fn waited(fake: &Fake, line: &str) {
    let began = Instant::now();
    while fake.count(line) == 0 {
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "{:?}",
            fake.log()
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// The server is the command line with a data folder of its own, and one
/// older than was measured is told nothing.
#[test]
fn its_server_is_run_with_a_data_folder_of_its_own() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let driver = driver(&fixture, &fake);
    let command = driver.command(Provider::Antigravity).unwrap();
    assert_eq!(&*command.client, "antigravity");
    assert_eq!(
        command.arguments,
        ["acp", "--app-data-dir", "antigravity-agent-hud"]
    );
    assert_eq!(
        command.environment.get("AGY_CLI_DISABLE_AUTO_UPDATE"),
        Some(&"true".to_owned())
    );
    assert_eq!(command.oldest.as_deref(), Some("1.5.22"));
    // It stays up half an hour after its last order; Kimi's, as before.
    assert_eq!(command.grace_ms, Some(30 * 60 * 1_000));
    let lock = fixture
        .home()
        .join(".gemini/antigravity-agent-hud/agent-hud.lock");
    assert_eq!(command.lock, Some(lock));
    let kimi = AcpDriver::with_helper(
        Requests::default(),
        fake.launcher(),
        fixture.config(),
        fixture.root.join("bin/kimi"),
    );
    assert_eq!(kimi.command(Provider::Kimi).unwrap().grace_ms, None);
    // It has no error of its own for a session another process changed or
    // holds.
    assert!(command.stale.codes.is_empty() && command.stale.words.is_empty());
    assert!(command.in_use.codes.is_empty() && command.in_use.words.is_empty());
    assert!(driver.ready(Provider::Antigravity));
}

/// On the command line's route a start goes to the server, with the model
/// named as `agy models` lists it; it never runs `agy` headless then.
#[test]
fn a_start_on_its_route_goes_to_its_server_first() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let acp = driver(&fixture, &fake);
    let on = Access::with_route(Some(&AGY));
    let kept = fixture.receipts().join("acp-sessions");
    let acp = acp.keeping(kept.clone());
    let starts = starts(&fixture, Some(acp.clone()), on);
    let request = StartRequest {
        provider: Provider::Antigravity,
        ..fixture.request()
    };
    let receipt = starts.start(request).unwrap();
    assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
    assert_eq!(receipt.session_id.as_deref(), Some("antigravity:session_1"));
    // Where it started is kept for the messages that follow.
    let file = std::fs::read(kept.join("antigravity-session_1.json")).unwrap();
    let noted: Value = serde_json::from_slice(&file).unwrap();
    let project = fixture.home().join("project");
    assert_eq!(noted["folder"].as_str(), project.to_str());
    waited(&fake, "prompt session_1 Look at the failing test");
    assert!(fixture.fake.launches().is_empty());
    acp.stop();
}

#[test]
fn managed_start_requires_an_acp_writer_even_when_it_turns_out_to_be_too_old() {
    for old in [false, true] {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        if old {
            fake.refuse("session_1", crate::acp::AcpError::Old("1.5.20".into()));
        }
        let acp = driver(&fixture, &fake);
        let mut starts = starts(&fixture, Some(acp.clone()), Access::with_route(Some(&AGY)));
        let offers = starts.update_offers(&[]);
        let provider = Provider::Antigravity;
        let offer = offers.iter().find(|offer| offer.provider == provider);
        let choices = starts.choices(offer, provider, false).unwrap();
        assert_eq!(serde_json::to_value(choices).unwrap()["managedStart"], true);
        let request = StartRequest {
            provider,
            app: Some(StartApp::Cli),
            folder: String::new(),
            ..fixture.request()
        };
        let receipt = starts.start_managed(request, &offers, By::Remote).unwrap();
        assert_eq!(receipt.state, if old { "rejected" } else { "started" });
        assert!(fixture.fake.launches().is_empty());
        if !old {
            waited(&fake, "prompt session_1 Look at the failing test");
        }
        acp.stop();
    }
}

/// With no route on nothing starts, and on the language server's route the
/// command line's server is never started.
#[test]
fn nothing_goes_to_its_server_off_its_route() {
    for access in [
        Access::with_route(None),
        Access::with_route(Some(&LANGUAGE_SERVER)),
    ] {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let acp = driver(&fixture, &fake);
        let starts = starts(&fixture, Some(acp.clone()), access);
        let request = StartRequest {
            provider: Provider::Antigravity,
            ..fixture.request()
        };
        let _ = starts.start(request);
        let clients = clients(&fixture, &fake, access);
        assert!(!clients.sends_to_started(Provider::Antigravity));
        assert!(fake.log().is_empty(), "{:?}", fake.log());
    }
}

/// Without a server to drive, the route still starts the headless run.
#[test]
fn a_start_runs_headless_where_no_server_is_driven() {
    let fixture = StartFixture::new();
    let init = json!({"event":"init","conversation_id":CONVERSATION,"init":{"cwd":"/p"}});
    *fixture.fake.prints.lock().unwrap() = format!("{init}\n");
    let starts = starts(&fixture, None, Access::with_route(Some(&AGY)));
    let request = StartRequest {
        provider: Provider::Antigravity,
        ..fixture.request()
    };
    let receipt = starts.start(request).unwrap();
    assert_eq!(
        receipt.session_id,
        Some(format!("antigravity:{CONVERSATION}"))
    );
    assert_eq!(fixture.fake.launches().len(), 1);
}

/// A message on the route goes to the server, into a session Agent HUD
/// started with it, opened where it was started.
#[test]
fn a_message_goes_into_a_session_agent_hud_started() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let clients = started(&fixture, &fake, Access::with_route(Some(&AGY)));
    assert!(clients.sends_to_started(Provider::Antigravity));
    let sent = clients.send(message("m-1", Operation::Automatic)).unwrap();
    assert_eq!((sent.state, sent.reason), (DeliveryState::Started, None));
    assert_eq!(fake.count(&format!("open {CONVERSATION}")), 1);
    waited(&fake, &format!("prompt {CONVERSATION} And the other test"));
    // The server takes words alone.
    let stopped = clients.send(message("m-2", Operation::Interrupt)).unwrap();
    assert_eq!(stopped.state, DeliveryState::Failed, "{:?}", stopped.reason);
    let mut named = message("m-3", Operation::Automatic);
    named.model = Some("gemini-4-neon-high".into());
    let named = clients.send(named).unwrap();
    assert_eq!(named.state, DeliveryState::Failed, "{:?}", named.reason);
    clients.stop();
}

#[test]
fn a_manager_folder_changes_the_acp_load_without_claiming_a_session() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let clients = clients(&fixture, &fake, Access::with_route(Some(&AGY)));
    let folder = fixture.home().join(".agenthud/workspaces/manager");
    private_dir(&folder).unwrap();
    clients.set_manager_folders(vec![(
        Provider::Antigravity,
        CONVERSATION.into(),
        folder.clone(),
    )]);
    let send = |id| {
        clients.send_managed(
            message(id, Operation::Automatic),
            Asked::default(),
            SystemTime::now(),
        )
    };
    assert!(matches!(send("unowned"), Err(Failure::Unavailable(_))));
    assert!(fake.log().is_empty());
    let acp = clients.acp().unwrap();
    acp.started(
        Provider::Antigravity,
        CONVERSATION,
        &fixture.home().join("project"),
    )
    .unwrap();
    let receipt = send("owned").unwrap();
    assert_eq!(receipt.state, DeliveryState::Started);
    assert_eq!(receipt.session_id, format!("antigravity:{CONVERSATION}"));
    assert_eq!(fake.count(&format!("open {CONVERSATION}")), 1);
    let turn: Value = serde_json::from_slice(&std::fs::read(turn_note(&fixture)).unwrap()).unwrap();
    assert_eq!(turn["folder"], json!(folder));
    clients.stop();
}

/// A page offers its box only where a message can go in: on agy alone, in
/// the sessions Agent HUD started; with the language server on, in the
/// apps' conversations too. One of the apps' says the switch that opens it.
#[test]
fn only_sessions_a_message_can_reach_are_offered_one() {
    use crate::delivery::undelivered::LANGUAGE_SERVER_OFF;
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let session = format!("antigravity:{CONVERSATION}");
    let agy = || Access::with_route(Some(&AGY));
    let others = clients(&fixture, &fake, agy());
    assert_eq!(
        others.antigravity_refusal(&session),
        Some(LANGUAGE_SERVER_OFF)
    );
    let service = clients(&fixture, &fake, Access::with_route(Some(&LANGUAGE_SERVER)));
    assert_eq!(service.antigravity_refusal(&session), None);
    let own = started(&fixture, &fake, agy());
    assert_eq!(own.antigravity_refusal(&session), None);
    assert!(fake.log().is_empty(), "{:?}", fake.log());
}

/// A session Agent HUD did not start takes nothing, and the server is not
/// asked about it: one of the apps' says the language server's switch is
/// off. One the server turns down was not sent.
#[test]
fn a_message_for_a_session_agent_hud_did_not_start_goes_nowhere() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let others = clients(&fixture, &fake, Access::with_route(Some(&AGY)));
    let sent = others.send(message("m-1", Operation::Automatic)).unwrap();
    assert_eq!(sent.state, DeliveryState::Failed);
    // Its own code, not "closed": the client may well have it open.
    let code = crate::delivery::undelivered::code(&sent);
    assert_eq!(
        code,
        Some(crate::delivery::undelivered::LANGUAGE_SERVER_OFF)
    );
    assert!(sent.reason.unwrap().contains("language server"));
    assert!(fake.log().is_empty(), "{:?}", fake.log());
    let words = "Session not found".to_owned();
    fake.refuse(CONVERSATION, crate::acp::AcpError::Failed(words));
    let clients = started(&fixture, &fake, Access::with_route(Some(&AGY)));
    let sent = clients.send(message("m-2", Operation::Automatic)).unwrap();
    assert_eq!(sent.state, DeliveryState::Failed);
    assert!(sent.reason.unwrap().contains("Session not found"));
    clients.stop();
}

/// A server with no sign-in for its own folder says how to give it one.
#[test]
fn a_server_that_asks_for_a_sign_in_says_how_to_sign_in() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let words = "Authentication required".to_owned();
    fake.refuse(CONVERSATION, crate::acp::AcpError::SignedOut(words));
    let clients = started(&fixture, &fake, Access::with_route(Some(&AGY)));
    let sent = clients.send(message("m-1", Operation::Automatic)).unwrap();
    let reason = sent.reason.unwrap();
    let run = "`agy acp --app-data-dir antigravity-agent-hud --login`";
    assert!(reason.contains(run), "{reason}");
    clients.stop();
}

/// A turn the server ended as any other, after the words it tells a failed
/// one by, fails the message it was for; one that went well, or that
/// ended before the message was sent, does not.
#[test]
fn a_turn_that_failed_fails_its_message_with_the_servers_reason() {
    use crate::acp::TurnEnd;
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let clients = started(&fixture, &fake, Access::with_route(Some(&AGY)));
    let starts = fixture.starts();
    let tracker = Lifecycle::install(&clients, &fixture.receipts());
    let ends = |words: &str| TurnEnd {
        stop: Some("end_turn".into()),
        error: None,
        words: Some(words.into()),
    };
    let read = |id: &str| {
        let session = format!("antigravity:{CONVERSATION}");
        let receipt = clients.receipt(Provider::Antigravity, &session, id);
        receipt.unwrap().unwrap()
    };
    fake.end(CONVERSATION, ends("AGAIN"));
    let sent = clients.send(message("m-1", Operation::Automatic)).unwrap();
    assert_eq!(sent.state, DeliveryState::Started);
    waited(&fake, &format!("prompt {CONVERSATION} And the other test"));
    thread::sleep(Duration::from_millis(100));
    assert_eq!(read("m-1").state, DeliveryState::Started);
    tracker.maintain(&clients, &starts, |_, _| None);
    let progress = clients
        .send_progress(
            Provider::Antigravity,
            &format!("antigravity:{CONVERSATION}"),
            "m-1",
        )
        .unwrap();
    assert_eq!(progress["state"], "completed");
    // The next turn fails, which says nothing of the one before.
    thread::sleep(Duration::from_millis(20));
    fake.end(
        CONVERSATION,
        ends("\n⚠ agent executor error: Error 403, Message: no quota left\n"),
    );
    let sent = clients.send(message("m-2", Operation::Automatic)).unwrap();
    assert_eq!(sent.state, DeliveryState::Started);
    let began = Instant::now();
    while read("m-2").state == DeliveryState::Started {
        assert!(began.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
    let failed = read("m-2");
    assert_eq!(failed.state, DeliveryState::Failed);
    assert_eq!(
        failed.reason.as_deref(),
        Some("Antigravity CLI: Error 403, Message: no quota left")
    );
    assert_eq!(read("m-1").state, DeliveryState::Started);
    clients.stop();
}

/// A Claude Code reply via send_message uses Enqueue, even on an idle
/// recipient. Both replies must stay on the original ACP conversation.
#[test]
fn claude_replies_enqueue_on_the_same_antigravity_session() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let clients = started(&fixture, &fake, Access::OPEN);
    let reply = |id| {
        clients
            .send_linked(
                message(id, Operation::Enqueue),
                Asked {
                    by: By::Agent,
                    agent: Some("antigravity"),
                },
                SystemTime::now(),
                Some(id),
            )
            .unwrap()
    };
    let first = reply("claude-1");
    assert_eq!(first.state, DeliveryState::Started, "{first:?}");
    assert_eq!(first.channel, Some(agent_hud_agents::brand::Means::Acp));
    let second = reply("claude-2");
    assert_eq!(second.state, DeliveryState::Queued, "{second:?}");
    assert_eq!(first.session_id, second.session_id);
    assert_eq!(fake.count(&format!("open {CONVERSATION}")), 1);
    clients.stop();
}

/// A message that comes while a turn Agent HUD sent runs in the session
/// waits for its end, and goes in then; its record says what became of it.
#[test]
fn a_message_in_a_running_turn_waits_for_its_end() {
    let fixture = StartFixture::new();
    // Every turn asks the person, and runs until they answer.
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let requests = Requests::default();
    let on = Access::with_route(Some(&AGY));
    let acp = driver_asking(&fixture, &fake, requests.clone());
    let clients = clients(&fixture, &fake, on).with_acp(Some(acp));
    let project = fixture.home().join("project");
    let acp = clients.acp().unwrap();
    let noted = acp.started(Provider::Antigravity, CONVERSATION, &project);
    noted.unwrap();
    let session = format!("antigravity:{CONVERSATION}");
    let read = |id: &str| {
        let receipt = clients.receipt(Provider::Antigravity, &session, id);
        receipt.unwrap().unwrap().state
    };
    let first = clients.send(message("m-1", Operation::Automatic)).unwrap();
    assert_eq!(first.state, DeliveryState::Started);
    let mut second = message("m-2", Operation::Automatic);
    second.text = "And then this".into();
    let second = clients.send(second).unwrap();
    assert_eq!((second.state, second.reason), (DeliveryState::Queued, None));
    assert_eq!(read("m-2"), DeliveryState::Queued);
    let prompts = |fake: &Fake| {
        fake.log()
            .iter()
            .filter(|l| l.starts_with("prompt "))
            .count()
    };
    assert_eq!(prompts(&fake), 1, "{:?}", fake.log());
    // The person answers the first turn's request, which ends it.
    let began = Instant::now();
    let card = loop {
        if let Some(card) = requests.views(0).into_iter().next() {
            break card;
        }
        assert!(began.elapsed() < Duration::from_secs(10), "no card");
        thread::sleep(Duration::from_millis(5));
    };
    let id = card["id"].as_str().unwrap();
    requests.answer(id, &json!({ "kind": "allow" }), 0).unwrap();
    waited(&fake, &format!("prompt {CONVERSATION} And then this"));
    let began = Instant::now();
    while read("m-2") != DeliveryState::Started {
        assert!(began.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
    clients.stop();
}

/// A message steered into a session Agent HUD started goes to the server as
/// a second prompt while a turn Agent HUD sent runs there, and nowhere when
/// none does.
#[test]
fn a_steer_goes_into_the_running_turn_as_a_second_prompt() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let clients = started(&fixture, &fake, Access::with_route(Some(&AGY)));
    let idle = clients.send(message("m-0", Operation::Steer)).unwrap();
    assert_eq!(idle.state, DeliveryState::Failed);
    assert!(idle.reason.as_deref().unwrap().contains(NO_TURN_TO_STEER));
    let first = clients.send(message("m-1", Operation::Automatic)).unwrap();
    assert_eq!(first.state, DeliveryState::Started);
    let steered = clients.send(message("m-2", Operation::Steer)).unwrap();
    assert_eq!(
        (steered.state, steered.reason),
        (DeliveryState::Steered, None)
    );
    let steers = |log: Vec<String>| log.iter().filter(|l| l.starts_with("steer ")).count();
    assert_eq!(steers(fake.log()), 1, "{:?}", fake.log());
    clients.stop();
}

/// Stopping a turn asks the server to cancel it, and what waited for its
/// end goes in once it has ended, as after a turn that finished; with no
/// turn of Agent HUD's there is nothing to stop.
#[test]
fn a_turn_is_stopped_and_what_waited_for_it_goes_after_it() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let clients = started(&fixture, &fake, Access::with_route(Some(&AGY)));
    let session = format!("antigravity:{CONVERSATION}");
    let nothing = clients.send(message("m-0", Operation::Interrupt)).unwrap();
    assert_eq!(nothing.state, DeliveryState::Failed);
    assert_eq!(fake.count(&format!("cancel {CONVERSATION}")), 0);
    let first = clients.send(message("m-1", Operation::Automatic)).unwrap();
    assert_eq!(first.state, DeliveryState::Started);
    let waiting = clients.send(message("m-2", Operation::Automatic)).unwrap();
    assert_eq!(waiting.state, DeliveryState::Queued);
    let stopped = clients.send(message("m-3", Operation::Interrupt)).unwrap();
    assert_eq!(
        (stopped.state, stopped.reason),
        (DeliveryState::Interrupted, None)
    );
    waited(&fake, &format!("cancel {CONVERSATION}"));
    let began = Instant::now();
    let prompts = || {
        let log = fake.log();
        log.iter().filter(|l| l.starts_with("prompt ")).count()
    };
    while prompts() < 2 {
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "{:?}",
            fake.log()
        );
        thread::sleep(Duration::from_millis(5));
    }
    // Its record says so a moment after its prompt was taken.
    let state = || {
        let next = clients.receipt(Provider::Antigravity, &session, "m-2");
        next.unwrap().unwrap().state
    };
    while state() != DeliveryState::Started {
        assert!(began.elapsed() < Duration::from_secs(10), "{:?}", state());
        thread::sleep(Duration::from_millis(5));
    }
    clients.stop();
}

/// A server older than is driven was told nothing: the start goes on as a
/// headless run, the server is not started again while its command line is
/// that file, and a message says why it cannot go.
#[test]
fn a_server_too_old_leaves_the_start_to_the_headless_run_and_is_not_tried_again() {
    let fixture = StartFixture::new();
    let init = json!({"event":"init","conversation_id":CONVERSATION,"init":{"cwd":"/p"}});
    *fixture.fake.prints.lock().unwrap() = format!("{init}\n");
    let fake = Fake::new(Offers::default());
    fake.refuse("session_1", crate::acp::AcpError::Old("1.5.20".into()));
    let acp = driver(&fixture, &fake);
    let on = Access::with_route(Some(&AGY));
    let starts = starts(&fixture, Some(acp.clone()), on);
    let request = |id: &str| StartRequest {
        provider: Provider::Antigravity,
        request_id: id.into(),
        ..fixture.request()
    };
    let receipt = starts
        .start(request("00000000-0000-4000-8000-0000000000a1"))
        .unwrap();
    assert_eq!(
        receipt.session_id,
        Some(format!("antigravity:{CONVERSATION}")),
        "{:?}",
        receipt.reason
    );
    assert_eq!(fixture.fake.launches().len(), 1);
    assert_eq!(fake.count("new session_1"), 1);
    assert!(acp.is_old(Provider::Antigravity) && !acp.ready(Provider::Antigravity));
    // The next start does not ask the server at all.
    let again = starts
        .start(request("00000000-0000-4000-8000-0000000000a2"))
        .unwrap();
    assert_eq!(
        again.session_id,
        Some(format!("antigravity:{CONVERSATION}"))
    );
    assert_eq!(fake.count("new session_1") + fake.count("new session_2"), 1);
    let why = acp.why_not(Provider::Antigravity).unwrap();
    assert!(
        why.starts_with("Antigravity CLI 1.5.20 is older than 1.5.22"),
        "{why}"
    );
    // The session started headless says that it is, and why.
    let said = again.reason.unwrap();
    assert!(
        said.starts_with("Started without Antigravity's ACP server"),
        "{said}"
    );
    assert!(said.contains("1.5.20 is older than 1.5.22"), "{said}");
    let clients = clients(&fixture, &fake, on).with_acp(Some(acp));
    let sent = clients.send(message("m-1", Operation::Automatic)).unwrap();
    assert_eq!(sent.state, DeliveryState::Failed);
    assert!(sent.reason.unwrap().contains("is older than 1.5.22"));
}

/// A command line the person named is run as it is, whatever it looks
/// like: what tells the IDE's launcher from the command line is asked only
/// of those Agent HUD finds by name.
#[test]
fn a_command_line_the_person_named_is_run_as_it_is() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let named = fixture.root.join("bin/my-agy");
    crate::os::private_directory(named.parent().unwrap()).unwrap();
    // As the IDE's launcher looks: a script, which is none of the CLI's.
    std::fs::write(&named, "#!/bin/sh\nexec electron\n").unwrap();
    let mut config = fixture.config();
    config.antigravity_executable = Some(named.clone());
    let driver = AcpDriver::with(Requests::default(), fake.launcher(), config, None);
    let command = driver.command(Provider::Antigravity);
    assert_eq!(command.map(|command| command.executable), Some(named));
}

/// A note of a session that cannot be read is not the same as none, and a
/// session the note of which cannot be written says so when it starts.
#[test]
fn a_note_that_cannot_be_read_or_written_says_so() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let clients = started(&fixture, &fake, Access::with_route(Some(&AGY)));
    let kept = fixture.receipts().join("acp-sessions");
    let note = kept.join(format!("antigravity-{CONVERSATION}.json"));
    std::fs::write(&note, "not json").unwrap();
    let sent = clients.send(message("m-1", Operation::Automatic)).unwrap();
    assert_eq!(sent.state, DeliveryState::Failed);
    assert!(sent.reason.unwrap().contains("cannot be read"));
    assert!(fake.log().is_empty(), "{:?}", fake.log());
    // Where the notes are kept is a file: nothing can be written there.
    let fixture = StartFixture::new();
    let blocked = fixture.root.join("blocked");
    std::fs::write(&blocked, "").unwrap();
    let acp = driver(&fixture, &fake).keeping(blocked.join("acp-sessions"));
    let on = Access::with_route(Some(&AGY));
    let starts = starts(&fixture, Some(acp.clone()), on);
    let request = StartRequest {
        provider: Provider::Antigravity,
        ..fixture.request()
    };
    let receipt = starts.start(request).unwrap();
    assert_eq!(receipt.state, "started");
    assert!(receipt.reason.unwrap().contains("could not note where"));
    acp.stop();
}

/// The note of a turn that runs, by the fixture's notes.
fn turn_note(fixture: &StartFixture) -> std::path::PathBuf {
    let kept = fixture.receipts().join("acp-sessions");
    kept.join(format!("turn-antigravity-{CONVERSATION}.json"))
}

/// A turn is noted on disk while it runs. One a run left behind is stopped
/// before anything of the next run goes to the server, and its message
/// says so; while it cannot be stopped nothing goes, and its note stays.
#[test]
fn a_turn_an_earlier_run_left_is_stopped_before_anything_else_goes() {
    let fixture = StartFixture::new();
    let on = Access::with_route(Some(&AGY));
    // The earlier run: a turn that asks the person, and so runs on.
    let earlier = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let before = started(&fixture, &earlier, on);
    let first = before.send(message("m-1", Operation::Automatic)).unwrap();
    assert_eq!(first.state, DeliveryState::Started);
    assert!(turn_note(&fixture).exists());
    // The next run, whose server cannot be reached at first.
    let fake = Fake::new(Offers::default());
    let words = "the server did not start".to_owned();
    fake.refuse(CONVERSATION, crate::acp::AcpError::Failed(words));
    let clients = clients(&fixture, &fake, on);
    let unsent = clients.send(message("m-2", Operation::Automatic)).unwrap();
    assert_eq!(unsent.state, DeliveryState::Failed);
    let reason = unsent.reason.unwrap();
    assert!(
        reason.contains("could not stop a turn its last run left"),
        "{reason}"
    );
    assert!(reason.contains("the server did not start"), "{reason}");
    assert_eq!(
        fake.log(),
        [
            "launch",
            "hello 120000",
            format!("halt {CONVERSATION}").as_str()
        ]
    );
    assert!(turn_note(&fixture).exists());
    // Once it can, the turn is stopped first and the message then goes.
    fake.go_on(CONVERSATION);
    fake.refusals_end(CONVERSATION);
    let sent = clients.send(message("m-3", Operation::Automatic)).unwrap();
    assert_eq!(sent.state, DeliveryState::Started, "{:?}", sent.reason);
    let log = fake.log();
    let at = |line: &str| log.iter().position(|seen| seen == line).unwrap();
    assert!(at(&format!("halt {CONVERSATION}")) < at(&format!("open {CONVERSATION}")));
    let session = format!("antigravity:{CONVERSATION}");
    let left = clients.receipt(Provider::Antigravity, &session, "m-1");
    let left = left.unwrap().unwrap();
    assert_eq!(left.state, DeliveryState::Interrupted);
    assert!(left.reason.unwrap().contains("Send the message again"));
    // Its own turn is over by now, and noted no longer.
    let began = Instant::now();
    while turn_note(&fixture).exists() {
        assert!(began.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(fake.count(&format!("halt {CONVERSATION}")), 2);
    clients.stop();
    before.stop();
}

/// When the app quits, a turn that still runs is cancelled, and its message
/// says that it was stopped.
#[test]
fn quitting_stops_a_running_turn_and_says_so() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let clients = started(&fixture, &fake, Access::with_route(Some(&AGY)));
    let first = clients.send(message("m-1", Operation::Automatic)).unwrap();
    assert_eq!(first.state, DeliveryState::Started);
    clients.stop();
    assert_eq!(
        fake.count(&format!("cancel {CONVERSATION}")),
        1,
        "{:?}",
        fake.log()
    );
    let session = format!("antigravity:{CONVERSATION}");
    let stopped = clients.receipt(Provider::Antigravity, &session, "m-1");
    let stopped = stopped.unwrap().unwrap();
    assert_eq!(stopped.state, DeliveryState::Interrupted);
    assert!(stopped.reason.unwrap().contains("the turn was stopped"));
}

/// A copy of Agent HUD with no ACP helper says so wherever it is asked,
/// and a session it starts headless instead says that, and why.
#[test]
fn a_missing_helper_is_said_by_the_start_and_to_settings() {
    let fixture = StartFixture::new();
    let init = json!({"event":"init","conversation_id":CONVERSATION,"init":{"cwd":"/p"}});
    *fixture.fake.prints.lock().unwrap() = format!("{init}\n");
    let fake = Fake::new(Offers {
        missing: true,
        ..Offers::default()
    });
    let on = Access::with_route(Some(&AGY));
    let acp = driver(&fixture, &fake);
    let status = acp.status(Provider::Antigravity).unwrap();
    assert!(!status.ready && status.server.is_none() && status.about.is_none());
    assert_eq!(
        status.helper.as_deref(),
        Some("The test's helper is missing")
    );
    let written = serde_json::to_value(&status).unwrap();
    assert_eq!(written["ready"], false);
    assert_eq!(written["helper"], "The test's helper is missing");
    let starts = starts(&fixture, Some(acp.clone()), on);
    let request = StartRequest {
        provider: Provider::Antigravity,
        ..fixture.request()
    };
    let receipt = starts.start(request).unwrap();
    assert_eq!(receipt.state, "started");
    assert_eq!(
        receipt.session_id,
        Some(format!("antigravity:{CONVERSATION}"))
    );
    let said = receipt.reason.unwrap();
    assert!(
        said.starts_with("Started without Antigravity's ACP server"),
        "{said}"
    );
    assert!(said.ends_with("The test's helper is missing"), "{said}");
    // With the helper there and the server driven, nothing stands in the way.
    let fake = Fake::new(Offers::default());
    let clients = clients(&fixture, &fake, on);
    let status = clients.acp_status(Provider::Antigravity).unwrap();
    assert!(status.ready && status.helper.is_none() && status.server.is_none());
    assert!(clients.acp_status(Provider::Cursor).is_none());
}

fn ask(call: &str) -> PermissionAsk {
    let choice = |kind: ChoiceKind| PermissionChoice {
        id: serde_json::to_value(&kind)
            .unwrap()
            .as_str()
            .unwrap()
            .into(),
        name: "…".into(),
        kind,
    };
    PermissionAsk {
        interaction: None,
        client: "antigravity".into(),
        session: CONVERSATION.into(),
        title: "echo ran".into(),
        kind: Some("execute".into()),
        input: json!({ "CommandLine": "echo ran" }),
        options: [
            ChoiceKind::AllowOnce,
            ChoiceKind::AllowAlways,
            ChoiceKind::RejectOnce,
        ]
        .map(choice)
        .into(),
        call: Some(call.into()),
    }
}

/// Answers the card `ask` gets with `decision`, which is the last of those
/// tried and the first it takes: the option that goes to the server, and
/// the card.
fn answered(requests: &Requests, ask: PermissionAsk, tried: &[&str]) -> (Option<String>, Value) {
    let cards = Cards::new(requests.clone());
    let asking = thread::spawn(move || cards.ask(ask, Withdrawn::new(|| false)));
    let began = Instant::now();
    let card = loop {
        if let Some(card) = requests.views(0).into_iter().next() {
            break card;
        }
        assert!(began.elapsed() < Duration::from_secs(10), "no card");
        thread::sleep(Duration::from_millis(5));
    };
    let id = card["id"].as_str().unwrap();
    let (decision, refused) = tried.split_last().unwrap();
    for refused in refused {
        let answer = requests.answer(id, &json!({ "kind": refused }), 0);
        assert!(answer.is_err(), "{refused}");
    }
    requests
        .answer(id, &json!({ "kind": decision }), 0)
        .unwrap();
    (asking.join().unwrap(), card)
}

/// Its "always" is never given, though the server offer one: the card does
/// not take it.
#[test]
fn its_requests_are_allowed_once_at_most() {
    for (decision, option) in [
        (&["always", "allow"][..], "allow_once"),
        (&["always", "deny"][..], "reject_once"),
    ] {
        let requests = Requests::default();
        let (chosen, card) = answered(&requests, ask("35c266d8"), decision);
        assert_eq!(chosen.as_deref(), Some(option), "{decision:?}");
        assert_eq!(card["allowsAlways"], false);
        assert_eq!(card["kind"], "permission");
        assert_eq!(card["sessionId"], format!("antigravity:{CONVERSATION}"));
    }
}

/// Approving automatically answers its permission requests, as any
/// client's, and never a question of its to the person.
#[test]
fn a_question_of_its_is_never_approved_automatically() {
    let requests = Requests::default();
    requests.set_auto_approve(AutoApprove::from_settings(&json!({"autoApprove": true})));
    let cards = Cards::new(requests.clone());
    let allowed = cards.ask(ask("35c266d8"), Withdrawn::new(|| false));
    assert_eq!(allowed.as_deref(), Some("allow_once"));
    assert!(requests.views(0).is_empty());
    // Nor allowed by the person: the card can only be left, which turns
    // the request down.
    let tried = ["allow", "always", "deny", "leave"];
    let (chosen, card) = answered(&requests, ask("interaction_7"), &tried);
    assert_eq!(card["kind"], "question");
    assert_eq!(chosen.as_deref(), Some("reject_once"));
}

#[test]
fn a_missing_note_can_only_be_recovered_from_a_managed_root_conversation() {
    use agent_hud_agents::antigravity::acp::OWN_FOLDER;
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let clients = clients(&fixture, &fake, Access::with_route(Some(&AGY)));
    let session = format!("antigravity:{CONVERSATION}");
    let path = fixture.home().to_string_lossy().replace('\\', "/");
    let cwd = format!("file:///{}", path.trim_start_matches('/'));
    let mut blob = vec![58, u8::try_from(cwd.len()).unwrap()];
    blob.extend_from_slice(cwd.as_bytes());
    let store = |name: &str, bytes: &[u8]| {
        let dir = fixture
            .home()
            .join(".gemini")
            .join(name)
            .join("conversations");
        crate::os::private_directory(&dir).unwrap();
        let db = rusqlite::Connection::open(dir.join(format!("{CONVERSATION}.db"))).unwrap();
        db.execute_batch("CREATE TABLE IF NOT EXISTS trajectory_metadata_blob(data BLOB); DELETE FROM trajectory_metadata_blob;").unwrap();
        db.execute("INSERT INTO trajectory_metadata_blob VALUES (?)", [bytes])
            .unwrap();
    };
    let own = || {
        clients
            .acp()
            .unwrap()
            .is_own(Provider::Antigravity, &session)
    };
    store("antigravity", &blob);
    assert!(!own());
    let mut child = blob.clone();
    child.extend_from_slice(&[42, 1, b'p']);
    store(OWN_FOLDER, &child);
    assert!(!own());
    store(OWN_FOLDER, &blob);
    assert!(own());
    let sent = clients
        .send(message("recovered", Operation::Automatic))
        .unwrap();
    assert_eq!(sent.state, DeliveryState::Started);
    assert!(fixture
        .receipts()
        .join(format!("acp-sessions/antigravity-{CONVERSATION}.json"))
        .is_file());
    clients.stop();
}

fn terminal_presence(store: &std::path::Path) -> std::path::PathBuf {
    store.join("presence").join(format!("{CONVERSATION}.lock"))
}

fn terminal(fixture: &StartFixture) -> std::path::PathBuf {
    let store = fixture.home().join(".gemini").join("antigravity-cli");
    let log = store
        .join("brain")
        .join(CONVERSATION)
        .join(".system_generated/logs");
    for dir in [
        store.join("conversations"),
        store.join("presence"),
        log.clone(),
    ] {
        crate::os::private_directory(&dir).unwrap();
    }
    std::fs::write(terminal_presence(&store), "").unwrap();
    std::fs::write(
        log.join("transcript_full.jsonl"),
        json!({"step_index": 8, "type":"PLANNER_RESPONSE","status":"DONE","content":"done"})
            .to_string(),
    )
    .unwrap();
    let path = fixture
        .home()
        .join("project")
        .to_string_lossy()
        .replace('\\', "/");
    let cwd = format!("file:///{}", path.trim_start_matches('/'));
    let mut blob = vec![58, u8::try_from(cwd.len()).unwrap()];
    blob.extend_from_slice(cwd.as_bytes());
    let db =
        rusqlite::Connection::open(store.join(format!("conversations/{CONVERSATION}.db"))).unwrap();
    db.execute_batch(
        "CREATE TABLE trajectory_metadata_blob(data BLOB);
        CREATE TABLE trajectory_meta(cascade_id TEXT); CREATE TABLE steps(idx INTEGER PRIMARY KEY);
        INSERT INTO steps VALUES (8);",
    )
    .unwrap();
    db.execute("INSERT INTO trajectory_metadata_blob VALUES (?)", [blob])
        .unwrap();
    db.execute("INSERT INTO trajectory_meta VALUES (?)", [CONVERSATION])
        .unwrap();
    store
}

#[test]
fn only_a_person_can_resume_a_closed_terminal_conversation_and_never_claims_it_as_a_start() {
    let fixture = StartFixture::new();
    let store = terminal(&fixture);
    let fake = Fake::new(Offers::default());
    let clients = clients(&fixture, &fake, Access::with_route(Some(&AGY)));
    let session = format!("antigravity:{CONVERSATION}");
    let provider = Provider::Antigravity;
    let send = |id, by| {
        clients
            .send_as(
                message(id, Operation::Automatic),
                Asked { by, agent: None },
                SystemTime::now(),
            )
            .unwrap()
    };
    let lock = terminal_presence(&store);
    let holder = std::fs::File::open(&lock).unwrap();
    holder.try_lock().unwrap();
    assert_eq!(
        clients.antigravity_refusal(&session),
        Some("notStartedHere")
    );
    assert_eq!(send("held", By::Remote).state, DeliveryState::Failed);
    drop(holder);
    assert_eq!(send("agent", By::Agent).state, DeliveryState::Failed);
    let settings = clients.data().join("settings.json");
    atomic_json(
        &settings,
        &json!({"settings":{"takeOverOff":["antigravity"]}}),
    )
    .unwrap();
    assert_eq!(send("off", By::Here).state, DeliveryState::Failed);
    assert!(!clients.would_take_over(provider, &session));
    assert!(fake.log().is_empty(), "{:?}", fake.log());
    atomic_json(
        &settings,
        &json!({"settings":{"takeOver":false,"takeOverOn":["antigravity"]}}),
    )
    .unwrap();
    assert_eq!(clients.antigravity_refusal(&session), None);
    assert!(clients.would_take_over(provider, &session));
    assert!(clients.antigravity_out_of_reach(&session, By::Agent));
    assert!(fake.log().is_empty());
    for by in [By::Remote, By::Here] {
        let sent = send("same", by);
        assert_eq!(sent.state, DeliveryState::Started, "{:?}", sent.reason);
    }
    assert_eq!(fake.count(&format!("open {CONVERSATION}")), 1);
    assert_eq!(
        fake.count(&format!(
            "fresh [\"acp\", \"--app-data-dir\", \"antigravity-cli\"] 1.6.5 {} {}",
            lock.display(),
            fixture.home().join("project").display()
        )),
        1,
        "{:?}",
        fake.log()
    );
    assert!(!clients.acp().unwrap().is_own(provider, &session));
    assert!(!turn_note(&fixture).exists());
    clients.stop();
}

#[test]
fn a_free_lock_alone_does_not_authorize_resume_or_a_fallback_to_another_store() {
    let fixture = StartFixture::new();
    let store = terminal(&fixture);
    let fake = Fake::new(Offers::default());
    let clients = clients(&fixture, &fake, Access::with_route(Some(&AGY)));
    let provider = Provider::Antigravity;
    let session = format!("antigravity:{CONVERSATION}");
    let daemon = store.join("daemon");
    crate::os::private_directory(&daemon).unwrap();
    let server = std::fs::File::create(daemon.join("cli-server.lock")).unwrap();
    server.try_lock().unwrap();
    assert!(!clients.would_take_over(provider, &session));
    drop(server);
    assert!(clients.would_take_over(provider, &session));
    let log = store
        .join("brain")
        .join(CONVERSATION)
        .join(".system_generated/logs/transcript_full.jsonl");
    for row in [
        json!({"step_index":7,"type":"PLANNER_RESPONSE","status":"DONE"}),
        json!({"step_index":8,"type":"USER_INPUT","status":"DONE"}),
        json!({"step_index":8,"type":"PLANNER_RESPONSE","status":"DONE","tool_calls":[{"name":"shell"}]}),
        json!({"step_index":8,"type":"PLANNER_RESPONSE","status":"RUNNING"}),
    ] {
        std::fs::write(&log, row.to_string()).unwrap();
        assert!(!clients.would_take_over(provider, &session));
    }
    assert!(fake.log().is_empty());
}

#[test]
fn a_second_terminal_send_waits_and_rechecks_the_owner_before_delivery() {
    let fixture = StartFixture::new();
    let store = terminal(&fixture);
    let fake = Fake::new(Offers {
        ask: true,
        ..Offers::default()
    });
    let clients = clients(&fixture, &fake, Access::with_route(Some(&AGY)));
    let session = format!("antigravity:{CONVERSATION}");
    let send = |id, operation| {
        clients
            .send_as(
                message(id, operation),
                Asked {
                    by: By::Here,
                    agent: None,
                },
                SystemTime::now(),
            )
            .unwrap()
    };
    assert_eq!(
        send("first", Operation::Automatic).state,
        DeliveryState::Started
    );
    assert_eq!(
        send("second", Operation::Automatic).state,
        DeliveryState::Waiting
    );
    clients.send_waiting(SystemTime::now());
    assert_eq!(
        send("second", Operation::Automatic).state,
        DeliveryState::Waiting
    );
    assert_eq!(
        send("stop", Operation::Interrupt).state,
        DeliveryState::Interrupted
    );
    let began = Instant::now();
    while clients
        .acp()
        .unwrap()
        .running(Provider::Antigravity, &session)
    {
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "{:?}",
            fake.log()
        );
        thread::sleep(Duration::from_millis(5));
    }
    let lock = std::fs::File::open(terminal_presence(&store)).unwrap();
    lock.try_lock().unwrap();
    clients.send_waiting(SystemTime::now());
    assert_eq!(
        send("second", Operation::Automatic).state,
        DeliveryState::Failed
    );
    assert_eq!(fake.count(&format!("open {CONVERSATION}")), 1);
    clients.stop();
}
