use super::super::AcpDriver;
use crate::acp::fake::{Fake, Offers};
use crate::delivery::{fixtures::StartFixture, *};
use agent_hud_core::requests::Requests;
use serde_json::json;
use std::{
    fs,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

const ID: &str = "2269bea1-0dfc-466b-a06b-8556241e0860";
const GROK: Provider = Provider::Grok;

fn rig(f: &StartFixture, asks: bool) -> (LocalClients, Arc<Fake>, Requests) {
    let fake = Fake::new(Offers {
        ask: asks,
        ..Default::default()
    });
    let requests = Requests::default();
    let driver = AcpDriver::with_helper(
        requests.clone(),
        fake.launcher(),
        f.config(),
        f.root.join("bin/grok"),
    );
    let command = driver.command(GROK).unwrap();
    assert_eq!(command.arguments, ["agent", "stdio"]);
    assert!(command.v1);
    let clients = LocalClients::new(
        LocalClientPaths {
            claude_channel: f.root.join("claude-channel"),
            codex_data: f.home().join(".codex"),
            receipts: f.receipts(),
        },
        vec![SessionTarget {
            provider: GROK,
            session_id: format!("grok:{ID}"),
            thread_id: None,
            parent_id: None,
        }],
    )
    .unwrap()
    .with_acp(Some(driver));
    (clients, fake, requests)
}

fn message(id: &str) -> SendRequest {
    SendRequest {
        provider: GROK,
        session_id: format!("grok:{ID}"),
        request_id: id.into(),
        text: format!("check {id}"),
        operation: Operation::Enqueue,
        form: PromptForm::Labelled,
        expected_turn_id: None,
        model: None,
        reasoning_effort: None,
        permission: None,
        images: vec![],
    }
}

fn wait(mut ready: impl FnMut() -> bool) {
    let since = Instant::now();
    while !ready() {
        assert!(since.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn grok_starts_with_model_and_effort_from_the_local_catalog() {
    let f = StartFixture::new();
    let (clients, fake, _) = rig(&f, false);
    let root = f.home().join(".grok");
    crate::os::private_directory(&root).unwrap();
    fs::write(
        root.join("config.toml"),
        r#"
[models]
default="test"
hidden_models=["private"]
[model.other]
name="Local provider"
api_key="do not publish"
"#,
    )
    .unwrap();
    fs::write(root.join("models_cache.json"),json!({"models":{
        "test":{"info":{"name":"Test Grok","reasoning_efforts":[{"value":"high","label":"High"}],"reasoning_effort":"high"}},
        "private":{"info":{}}
    }}).to_string()).unwrap();
    let mut starts = SessionStarts::with_runner(f.config(), f.receipts(), f.fake.clone())
        .unwrap()
        .with_acp(clients.acp());
    starts.set_application_folders(vec![f.root.join("Applications")]);
    starts.set_commands(Default::default());
    let project = f.home().join("project");
    let offers=starts.update_offers(&[json!({"id":format!("grok:{ID}"),"source":"grok-cli","cwd":project,"updatedAt":"2026-12-01T10:00:00Z","parentId":null})]);
    assert!(offers.iter().any(|o| o.provider == GROK));
    let catalog = starts.models(GROK).unwrap();
    assert_eq!(catalog.default.as_deref(), Some("test"));
    assert_eq!(catalog.models.len(), 2);
    assert!(!serde_json::to_string(&catalog)
        .unwrap()
        .contains("do not publish"));
    let image = f.home().join("sample.png");
    fs::write(&image, b"\x89PNG\r\n\x1a\n").unwrap();
    let req = StartRequest {
        provider: GROK,
        images: vec![image],
        permission: Some("plan".into()),
        model: Some("test".into()),
        reasoning_effort: Some("high".into()),
        ..f.request()
    };
    let receipt = starts.start(req).unwrap();
    assert_eq!(
        receipt.session_id.as_deref(),
        Some("grok:session_1"),
        "{receipt:?}"
    );
    assert_eq!(fake.count("set model test"), 1);
    assert_eq!(fake.count("set mode plan"), 1);
    assert_eq!(fake.count("image image/png"), 1);
    assert_eq!(fake.count("set reasoning_effort high"), 1);
    assert!(clients.acp().unwrap().is_own(GROK, "grok:session_1"));
    clients.stop();
}

#[test]
fn grok_replies_wait_for_approval_keep_their_options_and_can_be_stopped() {
    let f = StartFixture::new();
    let (clients, fake, requests) = rig(&f, true);
    clients
        .acp()
        .unwrap()
        .started(GROK, ID, &f.home().join("project"))
        .unwrap();
    let first = message("one");
    let session = &first.session_id;
    assert!(clients.takes_words(GROK, session));
    let send = |request| {
        clients
            .send_linked(
                request,
                Asked {
                    by: By::Agent,
                    agent: Some("grok-cli"),
                },
                SystemTime::now(),
                None,
            )
            .unwrap()
    };
    let sent = send(first.clone());
    assert_eq!(sent.state, DeliveryState::Started, "{sent:?}");
    let previous = clients.acp_turn(GROK, session).unwrap();
    assert_eq!(
        clients.acp_turns(GROK),
        vec![(session.clone(), previous.clone())]
    );
    assert_eq!(
        clients
            .send(SendRequest {
                operation: Operation::Steer,
                expected_turn_id: Some(previous.clone()),
                ..message("direct")
            })
            .unwrap()
            .state,
        DeliveryState::Steered
    );
    assert_eq!(fake.count(&format!("steer {ID}")), 1);
    let with_image = SendRequest {
        images: vec![f.home().join("image.png")],
        ..message("picture")
    };
    assert!(!clients.steers_for(&with_image, By::Remote));
    let queued = send(message("withdraw"));
    assert!(clients.can_withdraw_acp(&queued));
    let mut elsewhere = queued.clone();
    elsewhere.session_id = "grok:other".into();
    assert!(!clients.can_withdraw_acp(&elsewhere));
    assert!(matches!(
        clients
            .take_back(GROK, session, "withdraw", SystemTime::now())
            .unwrap(),
        crate::delivery::TakenBack::Yes
    ));
    assert!(!clients.can_withdraw_acp(&queued));
    let mut next = message("two");
    next.model = Some("model-b".into());
    next.reasoning_effort = Some("low".into());
    let second = send(next.clone());
    assert_eq!(second.state, DeliveryState::Queued);
    assert!(clients.can_withdraw_acp(&second));
    assert_eq!(send(next).state, DeliveryState::Queued);
    assert_eq!(fake.count("set model model-b"), 0);
    wait(|| !requests.views(0).is_empty());
    let card = requests.views(0).pop().unwrap();
    assert_eq!(card["source"], "grok-cli");
    assert_eq!(card["sessionId"], *session);
    assert!(clients.can_answer_request(&card, By::Here));
    requests
        .answer(card["id"].as_str().unwrap(), &json!({"kind":"allow"}), 0)
        .unwrap();
    wait(|| fake.count(&format!("prompt {ID} check two")) == 1);
    assert_eq!(fake.count(&format!("prompt {ID} check withdraw")), 0);
    assert!(!clients.can_withdraw_acp(&second));
    assert!(!matches!(
        clients.take_back(GROK, session, "two", SystemTime::now()),
        Ok(crate::delivery::TakenBack::Yes)
    ));
    assert_eq!(fake.count("set model model-b"), 1);
    assert_eq!(fake.count("set reasoning_effort low"), 1);
    wait(|| {
        clients
            .receipt(GROK, session, "two")
            .unwrap()
            .unwrap()
            .state
            == DeliveryState::Started
    });
    let current = clients.acp_turn(GROK, session).unwrap();
    assert_ne!(previous, current);
    for (operation, key) in [
        (Operation::Steer, "late-words"),
        (Operation::Interrupt, "late-stop"),
    ] {
        let stale = SendRequest {
            operation,
            expected_turn_id: Some(previous.clone()),
            ..message(key)
        };
        let rejected = clients.send(stale).unwrap();
        assert_eq!(rejected.state, DeliveryState::Failed);
        assert!(rejected.reason.as_deref().unwrap().contains("staleTurn"));
    }
    assert_eq!(clients.acp_turn(GROK, session).as_ref(), Some(&current));
    assert_eq!(fake.count(&format!("steer {ID}")), 1);
    let interrupt = SendRequest {
        operation: Operation::Interrupt,
        expected_turn_id: Some(current),
        ..message("stop")
    };
    assert_eq!(
        clients.send(interrupt).unwrap().state,
        DeliveryState::Interrupted
    );
    clients.stop();
}

#[test]
fn grok_questions_and_plans_wait_even_with_automatic_approval() {
    use crate::acp::{Interaction, Withdrawn};
    let requests = Requests::default();
    requests.apply_settings(&json!({"autoApprove":true}));
    let mut ask = super::ask(vec![]);
    ask.client = "grok-cli".into();
    ask.session = ID.into();
    ask.interaction = Some(Interaction::Question);
    ask.input = json!([{"question":"Select one","options":[{"label":"A"},{"label":"B"}]}, {"question":"Why?","id":"q2","multiSelect":true,"options":[{"label":"Small"},{"label":"Fast"}]}]);
    let choice=super::asked(&requests, ask.clone(),Withdrawn::new(||false),|card|{
        assert_eq!(card["answersQuestion"],true);
        assert_eq!(card["questions"][1]["answerKey"],"q2");
        let id=card["id"].as_str().unwrap();
        assert!(requests.answer(id,&json!({"kind":"allow"}),0).is_err());
        let answer=json!({"kind":"answer","answers":{"Select one":{"selected":["B"]},"q2":{"selected":["Small","Fast"]}}});
        requests.answer(id,&answer,0).unwrap();
    }).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&choice).unwrap(),
        json!({"outcome":"accepted","answers":{"Select one":"B","Why?":"Small, Fast"},"partial_answers":{}})
    );
    ask.interaction = Some(Interaction::Plan);
    ask.input = json!(null);
    let empty = super::asked(&requests, ask.clone(), Withdrawn::new(|| false), |card| {
        assert_eq!(card["answersPlan"], true);
        assert!(card["plan"].as_str().is_some_and(|s| !s.trim().is_empty()));
        requests
            .answer(
                card["id"].as_str().unwrap(),
                &json!({"kind":"keep_planning"}),
                0,
            )
            .unwrap();
    });
    assert_eq!(empty.as_deref(), Some(r#"{"outcome":"cancelled"}"#));
    ask.input = json!("Do this");
    for (decision, expected) in [
        (
            json!({"kind":"approve_plan"}),
            json!({"outcome":"approved"}),
        ),
        (
            json!({"kind":"keep_planning","message":"More detail"}),
            json!({"outcome":"cancelled","feedback":"More detail"}),
        ),
        (json!({"kind":"leave"}), json!(null)),
    ] {
        let answer = super::asked(&requests, ask.clone(), Withdrawn::new(|| false), |card| {
            assert_eq!(card["answersPlan"], true);
            assert_eq!(card["plan"], "Do this");
            requests
                .answer(card["id"].as_str().unwrap(), &decision, 0)
                .unwrap();
        });
        assert_eq!(
            answer
                .map(|s| serde_json::from_str::<serde_json::Value>(&s).unwrap())
                .unwrap_or_default(),
            expected
        );
    }
}

#[test]
fn a_terminal_session_resumes_over_acp_even_if_open_or_between_updates() {
    let f = StartFixture::new();
    let (clients, fake, _) = rig(&f, false);
    let cli = f.home().join(".grok");
    let project = f.home().join("project");
    let encoded = project
        .to_string_lossy()
        .replace('/', "%2F")
        .replace('\\', "%5C")
        .replace(':', "%3A");
    let path = cli.join("sessions").join(encoded).join(ID);
    crate::os::private_directory(&path).unwrap();
    let summary = |id: &str| {
        fs::write(
            path.join("summary.json"),
            json!({"info":{"id":id,"cwd":project}}).to_string(),
        )
        .unwrap()
    };
    summary(ID);
    let write = |kind: &str| {
        fs::write(path.join("updates.jsonl"),
        json!({"method":"_x.ai/session/update","params":{"sessionId":ID,"update":{"sessionUpdate":kind}}}).to_string()+"\n").unwrap()
    };
    let request = message("history");
    let session = &request.session_id;
    let driver = clients.acp().unwrap();
    assert!(!clients.takes_words(GROK, session));
    write("user_message_chunk");
    assert!(clients.takes_words(GROK, session));
    write("turn_completed");
    assert!(clients.takes_words(GROK, session));
    summary("someone-else");
    assert!(!clients.takes_words(GROK, session));
    summary(ID);
    let active = cli.join("active_sessions.json");
    fs::write(
        &active,
        json!([{"session_id":ID,"pid":std::process::id()}]).to_string(),
    )
    .unwrap();
    let terminal = clients.session_hosts();
    assert_eq!(terminal.surface(GROK.as_str(), session), Some("cli:others"));
    assert_eq!(
        clients.grok_route(session),
        Some(agent_hud_agents::brand::Means::Acp)
    );
    write("user_message_chunk");
    let receipt = clients.send(request.clone()).unwrap();
    assert_eq!(receipt.state, DeliveryState::Started, "{receipt:?}");
    assert_eq!(fake.count(&format!("prompt {ID} check history")), 1);
    assert!(!driver.is_own(GROK, session));
    fs::write(&active, "corrupt").unwrap();
    assert!(clients.takes_words(GROK, session));
    fs::write(&active, "[]").unwrap();
    // Expire the display cache, without a new transcript event.
    *clients.hosts.lock().unwrap() = None;
    let released = clients.session_hosts();
    assert!(terminal != released);
    assert_eq!(released.surface(GROK.as_str(), session), None);
    assert!(clients.takes_words(GROK, session));
    clients.stop();
}

#[test]
fn grok_only_the_active_terminal_turn_queues_at_the_hook() {
    use agent_hud_agents::acp::standing::{Event, Hook, Runner};
    use agent_hud_agents::brand::Means;
    let f = StartFixture::new();
    let (clients, fake, _) = rig(&f, false);
    let cli = f.home().join(".grok");
    crate::os::private_directory(&cli).unwrap();
    let active = cli.join("active_sessions.json");
    let pid = std::process::id();
    let req = message("terminal");
    let session = &req.session_id;
    fs::write(&active, json!([{"session_id":ID,"pid":pid}]).to_string()).unwrap();
    let note = |event| {
        crate::hooks::note_turn(
            clients.data(),
            (GROK.as_str(), session),
            event,
            crate::hooks::now_ms(),
        )
        .unwrap()
    };
    let hook = Hook {
        id: None,
        runner: Some(Runner::Cli),
        process: crate::os::process_stamp(pid),
    };
    note(Event::Began(Hook {
        process: Some("stale".into()),
        ..hook.clone()
    }));
    assert!(!clients.takes_words(GROK, session));
    note(Event::Began(hook.clone()));
    if hook.process.is_none() || !crate::hooks::launches_on(GROK.as_str(), crate::os::OS) {
        assert!(!clients.takes_words(GROK, session));
        return;
    }
    assert!(clients.takes_words(GROK, session));
    assert!(!clients.to_server(GROK, session));
    let sent = clients.send(req.clone()).unwrap();
    assert_eq!(sent.state, DeliveryState::Waiting, "{sent:?}");
    assert_eq!(sent.channel, Some(Means::Hooks));
    assert_eq!(
        clients.send(req.clone()).unwrap().state,
        DeliveryState::Waiting
    );
    assert_eq!(fake.count(&format!("prompt {ID} check terminal")), 0);
    let mut steer = message("interrupt-terminal");
    steer.operation = Operation::Steer;
    steer.expected_turn_id = Some("no-turn".into());
    assert!(
        clients.send(steer).is_err()
            || clients
                .receipt(GROK, session, "interrupt-terminal")
                .unwrap()
                .unwrap()
                .state
                == DeliveryState::Failed
    );
    note(Event::Ended(hook));
    assert!(!clients.takes_words(GROK, session));
    assert_eq!(
        clients
            .receipt(GROK, session, &req.request_id)
            .unwrap()
            .unwrap()
            .state,
        DeliveryState::Waiting
    );
    assert_eq!(
        clients
            .cancel(GROK, session, &req.request_id)
            .unwrap()
            .state,
        DeliveryState::CancelRequested
    );
    let key = hook_session_key(GROK, session).unwrap();
    assert!(
        crate::claude_plugin::ClaudeChannel::new(clients.data().join("hook-channel"))
            .take_next(&key, std::time::SystemTime::now())
            .unwrap()
            .is_none()
    );
    assert_eq!(
        clients
            .receipt(GROK, session, &req.request_id)
            .unwrap()
            .unwrap()
            .state,
        DeliveryState::Cancelled
    );
    clients.stop();
}
