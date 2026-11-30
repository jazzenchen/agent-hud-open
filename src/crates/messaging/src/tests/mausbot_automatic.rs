use super::*;
use crate::mausbot::same_folder;

#[test]
fn two_mausbot_origins_start_independent_workers_and_keep_their_routes() {
    let mut world = World::on();
    world.fixture.install("ChatGPT.app", false, true);
    let codex_executable = world.fixture.config().codex_executable.unwrap();
    delivery::private_dir(codex_executable.parent().unwrap()).unwrap();
    std::fs::write(codex_executable, b"fixture; never run").unwrap();
    world.harness_session(HARNESS_TWO, HARNESS_TWO_OWN, "Second worker");
    let harness_host = harness_host(&world.harness_channel, HARNESS_TWO_OWN);
    let first_folder = world.fixture.home().join("project");
    let second_folder = world.fixture.home().join("second");
    std::fs::create_dir(&second_folder).unwrap();
    world.snapshot["sessions"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|row| row["id"] == HARNESS_TWO)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .extend([
            ("cwd".into(), json!(second_folder)),
            ("updatedAt".into(), json!("2099-01-01T00:00:00Z")),
        ]);
    let start = |origin: &str, reply: &str, client: &str, folder: &Path, operation: &str| {
        json!({
            "name":"start_session", "caller":{"client":"mausbot","sessionId":origin},
            "arguments":{"client":client,"text":"Read in your workspace",
                "_mausbotRoute":{"reply":reply,"folder":folder,"operation":operation,"payload":"same"}}
        })
    };
    let first = start(
        "boss/source-a",
        "helper/reply-a",
        "codex",
        &first_folder,
        "first",
    );
    let mut second = start(
        "helper/source-b",
        "helper/source-b",
        "deepseek",
        &second_folder,
        "second",
    );
    // A workspace-free MausBot conversation uses the recipient's latest offer.
    second["arguments"]["_mausbotRoute"]["folder"] = Value::Null;
    let query = world.transcripts.query();
    let host = Host {
        snapshot: &world.snapshot,
        query: &query,
        conversations: None,
    };
    let codex = match world.messaging.begin(&first, &host, 10) {
        Step::Deliver(pending) => pending,
        Step::Answer(answer) => panic!("Expected Codex start, got {answer:?}"),
        Step::Wait => panic!("Unexpected wait before Codex start"),
    };
    let harness = match world.messaging.begin(&second, &host, 10) {
        Step::Deliver(pending) => pending,
        Step::Answer(answer) => panic!("Expected independent DeepSeek start, got {answer:?}"),
        Step::Wait => panic!("DeepSeek should not wait for the Codex start"),
    };
    assert!(matches!(
        world.messaging.begin(&first, &host, 10),
        Step::Wait
    ));
    let started = |pending: Box<Pending>, expected: &Path, session: &str, world: &mut Messaging| {
        let deliver::Work::Start { request, .. } = &pending.work else {
            panic!("Expected native start");
        };
        assert!(same_folder(Path::new(&request.folder), expected));
        let receipt = StartReceipt {
            provider: request.provider,
            request_id: request.request_id.clone(),
            session_id: Some(session.into()),
            thread_id: None,
            state: "started".into(),
            reason: None,
            job_id: None,
            handoff_pending: false,
        };
        world
            .finish(*pending, Delivered::Started(Ok(receipt)))
            .unwrap()
    };
    let a = started(codex, &first_folder, CODEX, &mut world.messaging);
    let accepted = harness.deliver(10);
    let b = world.messaging.finish(*harness, accepted).unwrap();
    assert_eq!(b["sessionId"], HARNESS_TWO);
    assert_eq!(harness_host.join().unwrap()["cwd"], json!(second_folder));
    assert_eq!(
        a["mausbot"],
        json!({"origin":"boss/source-a","reply":"helper/reply-a"})
    );
    assert_eq!(
        b["mausbot"],
        json!({"origin":"helper/source-b","reply":"helper/source-b"})
    );
    let Step::Answer(Ok(retry)) = world.messaging.begin(&first, &host, 11) else {
        panic!("Expected retry receipt");
    };
    assert_eq!(retry["messageId"], a["messageId"]);
    let mut changed = first.clone();
    changed["arguments"]["_mausbotRoute"]["payload"] = json!("changed");
    let Step::Answer(Ok(conflict)) = world.messaging.begin(&changed, &host, 11) else {
        panic!("Expected request conflict");
    };
    assert_eq!(conflict["delivered"], false);

    for (sender, worker, expected) in [
        (("codex", CODEX), &a, "helper/reply-a"),
        (("deepseek", HARNESS_TWO), &b, "helper/source-b"),
    ] {
        let response = json!({"name":"send_message","caller":{"client":sender.0,"sessionId":sender.1},
            "arguments":{"reply_to":worker["messageId"],"text":"Result"}});
        let Step::Deliver(reply) = world.messaging.begin(&response, &host, 12) else {
            panic!("Expected recorded reply route");
        };
        let deliver::Work::MausBot(route) = &reply.work else {
            panic!("Expected MausBot callback");
        };
        assert_eq!(route.session, expected);
        world
            .messaging
            .finish(*reply, Delivered::MausBot(("queued", None)))
            .unwrap();
    }

    let follow = |thread: &str| {
        json!({"name":"send_message","caller":{"client":"mausbot","sessionId":thread},
        "arguments":{"to":HARNESS_TWO,"text":"Continue", "_mausbotRoute":{"reply":thread,"operation":"next","payload":"next"}}})
    };
    let Step::Answer(Ok(rejected)) = world.messaging.begin(&follow("boss/source-a"), &host, 13)
    else {
        panic!("Cross-task send must be blocked");
    };
    assert_eq!(rejected["delivered"], false);
    assert!(matches!(
        world.messaging.begin(&follow("helper/source-b"), &host, 13),
        Step::Deliver(_)
    ));
}

#[test]
fn a_worker_can_post_to_an_exact_mausbot_thread_without_an_assignment() {
    let mut world = World::on();
    let (url, server) = crate::mausbot::fixtures::serve(vec![
        (
            "GET /api/auth/session",
            200,
            json!({"kind":"session","scopes":["client"]}),
        ),
        (
            "GET /api/bots/idc?messages=0",
            200,
            json!({"bot":{"id":"idc","threadId":"main","tasks":[{"threadId":"project"}]}}),
        ),
        (
            "POST /api/bots/idc/messages",
            200,
            json!({"threadId":"project","queued":true}),
        ),
    ]);
    let pairing = &world.messaging.mausbot_pairing;
    std::fs::create_dir_all(pairing.parent().unwrap()).unwrap();
    std::fs::write(
        pairing,
        json!({
            "url":url, "sessionToken":"omb_sess_fixture", "relayKey":uuid::Uuid::new_v4(),
            "sharedTools":true
        })
        .to_string(),
    )
    .unwrap();
    let query = world.transcripts.query();
    let host = Host {
        snapshot: &world.snapshot,
        query: &query,
        conversations: None,
    };
    let send = json!({"name":"send_message","caller":{"client":"deepseek","sessionId":HARNESS_TWO},
        "arguments":{"to":"mausbot:idc/project","text":"Independent result"}});
    let receipt = world.messaging.call(&send, &host, 20).unwrap();
    assert_eq!(receipt["delivered"], true);
    let [_, _, post] = server.join().unwrap().try_into().unwrap();
    let post: Value = post;
    assert_eq!(post["threadId"], "project");
    assert_eq!(post["answer"], "never");
    assert!(post["text"]
        .as_str()
        .unwrap()
        .ends_with("\n\nIndependent result"));
    let retry = world.messaging.call(&send, &host, 21).unwrap();
    assert_eq!(retry["messageId"], receipt["messageId"]);
}
