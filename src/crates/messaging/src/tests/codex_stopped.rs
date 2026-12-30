//! A Codex session whose last turn was stopped holds its queue: whoever
//! sends into it, asks about it or tries to steer it is told (Open #272).
use super::*;

const SENT: i64 = 1_792_600_000_000;

/// Codex's latest turn, which began `began` and ended as `outcome`.
fn turn(began: i64, outcome: &str) -> Value {
    json!({"turnId":"t1","turnStartedAt":at(began),"outcome":outcome,"endedAt":at(began + 1_000)})
}
fn outbox(world: &mut World) -> Value {
    let sent = world.call(
        Some(("claude", CLAUDE)),
        "list_messages",
        json!({"direction":"sent"}),
    );
    sent["messages"][0].clone()
}

#[test]
fn a_message_into_a_stopped_session_says_its_queue_may_be_held() {
    let mut world = World::on();
    world.live(CODEX, turn(SENT - 60_000, "completed"));
    let answer = world.send(("claude", CLAUDE), CODEX, "Review the parser");
    assert!(answer["reason"].is_null(), "{answer}");

    world.live(CODEX, turn(SENT - 60_000, "interrupted"));
    let answer = world.send(("claude", CLAUDE), CODEX, "Review the parser again");
    assert_eq!(answer["state"], "queued", "{answer}");
    assert_queued(&answer);
    let reason = answer["reason"].as_str().unwrap();
    assert!(reason.contains("last turn was stopped"), "{reason}");
    assert!(reason.contains("do not send it again"), "{reason}");

    // Someone went on there: its next turn runs.
    world.state(CODEX, "running");
    let row = outbox(&mut world);
    assert!(row["reason"].is_null(), "{row}");
    let answer = world.send(("claude", CLAUDE), CODEX, "And the lexer");
    assert!(answer["reason"].is_null(), "{answer}");
}

#[test]
fn a_turn_stopped_after_the_send_is_told_in_the_outbox() {
    let mut world = World::on();
    world.state(CODEX, "running");
    let answer = world.send(("claude", CLAUDE), CODEX, "Review the parser");
    assert!(answer["reason"].is_null(), "{answer}");
    let sent_at = outbox(&mut world)["sentAtMs"].as_i64().unwrap();

    world.state(CODEX, "idle");
    world.live(CODEX, turn(sent_at - 60_000, "interrupted"));
    let row = outbox(&mut world);
    assert_eq!(row["state"], "queued", "{row}");
    let reason = row["reason"].as_str().unwrap();
    assert!(reason.contains("last turn was stopped"), "{reason}");

    // A turn that began after the send: the queue went on.
    world.live(CODEX, turn(sent_at + 60_000, "interrupted"));
    let row = outbox(&mut world);
    assert!(row["reason"].is_null(), "{row}");
}

#[test]
fn a_steer_and_the_list_say_that_a_stopped_session_may_hold_its_queue() {
    let mut world = World::on();
    let locks = world.fixture.home().join(".codex/thread-writer-locks");
    std::fs::create_dir_all(&locks).unwrap();
    let lock = std::fs::File::create(locks.join(format!("{CODEX}.lock"))).unwrap();
    lock.lock().unwrap();
    world.live(CODEX, turn(SENT - 60_000, "interrupted"));
    let row = listed(&mut world, CODEX);
    assert_eq!(row["delivery"]["status"], "available", "{row}");
    let reason = row["delivery"]["message"].as_str().unwrap();
    assert!(reason.contains("last turn was stopped"), "{reason}");

    let answer = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":CODEX,"text":"Stop: v2, not v1.","delivery":"steer"}),
    );
    assert_eq!(answer["state"], "refused", "{answer}");
    let reason = answer["reason"].as_str().unwrap();
    assert!(reason.contains("has no turn in progress"), "{reason}");
    assert!(world.codex.0.lock().unwrap().is_empty(), "nothing was sent");
    lock.unlock().unwrap();
}

#[test]
fn a_sender_that_picks_up_its_replies_is_told_why_none_comes() {
    let mut world = World::on();
    world.antigravity();
    let sender = Some(("antigravity", ANTIGRAVITY));
    let sent = world.call(
        sender,
        "send_message",
        json!({"to":CODEX,"text":"Review this"}),
    );
    let ask = json!({"id":sent["id"]});
    let waiting = world.raw(sender, "get_message", ask.clone());
    assert!(waiting["reply"]["reason"].is_null(), "{waiting}");

    let sent_at = world.newest().unwrap().sent_at_ms;
    world.live(CODEX, turn(sent_at - 60_000, "interrupted"));
    let waiting = world.raw(sender, "get_message", ask);
    assert_eq!(waiting["reply"]["state"], "waiting", "{waiting}");
    let reason = waiting["reply"]["reason"].as_str().unwrap();
    assert!(reason.contains("last turn was stopped"), "{reason}");
}

const LAN: (&str, &str) = ("lan", "lan:mac:codex:origin");

fn lan_turn() -> (World, String) {
    let mut world = World::on();
    let sent = world.raw(
        Some(LAN),
        "send_message",
        json!({"to":CODEX, "text":"Review", "require_reply":true}),
    );
    let id = sent["id"].as_str().unwrap().to_owned();
    let prompt = world.codex.0.lock().unwrap().last().unwrap().text.clone();
    world.transcripts.prompt(CODEX, "t1", &prompt);
    world.transcripts.reply(CODEX, "t1", "Working on it");
    (world, id)
}

#[test]
fn interrupted_codex_turn_stays_stopped_even_after_another_turn_runs() {
    let (mut world, id) = lan_turn();
    world.live(CODEX, turn(SENT + 1_000, "interrupted"));
    world.maintain(SENT + 5_000);
    let mut later = turn(SENT + 10_000, "completed");
    later["turnId"] = json!("t2");
    world.live(CODEX, later);
    world.maintain(SENT + 80_000);
    assert!(follow_up_of(&mut world, &id).is_empty());
    assert_eq!(world.codex.0.lock().unwrap().len(), 1);
    let status = world.raw(Some(LAN), "get_message", json!({"id":id}));
    assert_eq!(status["reply"]["state"], "endedWithoutReply");
    assert_eq!(status["execution"]["turnId"], "t1");
}

#[test]
fn interrupting_another_codex_turn_does_not_cancel_a_follow_up() {
    let (mut world, id) = lan_turn();
    world.live(CODEX, turn(SENT + 1_000, "completed"));
    world.maintain(SENT + 5_000);
    let mut later = turn(SENT + 10_000, "interrupted");
    later["turnId"] = json!("t2");
    world.live(CODEX, later);
    world.maintain(SENT + 80_000);
    assert_eq!(follow_up_of(&mut world, &id).len(), 1);
}

#[test]
fn an_interrupted_start_receipt_prevents_only_its_own_codex_follow_up() {
    for receipt_id in ["t1", "t2"] {
        let (mut world, id) = lan_turn();
        // A start has a UUID request and its own durable execution receipt.
        let request = uuid::Uuid::new_v4().to_string();
        let message = world
            .messaging
            .journal
            .messages_mut()
            .find(|m| m.id == id)
            .unwrap();
        message.kind = Kind::Start;
        message.state = "started".into();
        message.request_id = request.clone();
        world.live(CODEX, turn(SENT + 1_000, "unknown"));
        world.maintain(SENT + 5_000);
        let file = world
            .fixture
            .receipts()
            .join(format!("start-Codex-{request}.json"));
        std::fs::write(
            file,
            json!({"trace":{"turn":receipt_id,"outcome":"interrupted","endedAtMs":SENT+2_000}})
                .to_string(),
        )
        .unwrap();
        world.maintain(SENT + 80_000);
        assert_eq!(
            follow_up_of(&mut world, &id).len(),
            usize::from(receipt_id != "t1")
        );
        if receipt_id == "t1" {
            let status = world.raw(Some(LAN), "get_message", json!({"id":id}));
            assert_eq!(status["execution"]["state"], "interrupted");
            assert_eq!(status["reply"]["state"], "endedWithoutReply");
        }
    }
}
