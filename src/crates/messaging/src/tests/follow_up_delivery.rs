use super::*;

const SENT: i64 = 1_792_600_000_000;
const DUE: i64 = SENT + 65_000;
const NEXT_LOOK: i64 = DUE + 5_000;

fn ended_without_reply() -> (World, String) {
    let mut world = World::on();
    world.check_in(QUIET);
    let original = world.send(("claude", CLAUDE), QUIET, "Review this");
    let id = original["id"].as_str().unwrap().to_owned();
    world
        .transcripts
        .prompt(QUIET, "q1", &world.claude_words(QUIET, &id));
    world.live(
        QUIET,
        json!({"turnId":"q1","turnStartedAt":at(SENT + 1_000),"endedAt":at(SENT + 4_000)}),
    );
    (world, id)
}

fn plan(world: &mut World, now: i64) -> Vec<Pending> {
    let query = world.transcripts.query();
    world.messaging.plan_maintenance(
        &Host {
            snapshot: &world.snapshot,
            query: &query,
            conversations: None,
        },
        now,
    )
}

fn refuse(world: &mut World, attempt: Pending) {
    let result = world
        .messaging
        .finish(attempt, Delivered::Sent(Err("the client refused".into())))
        .unwrap();
    assert_eq!(result["delivered"], false);
}

#[test]
fn a_refused_follow_up_can_be_retried_once_within_its_window() {
    let (mut world, id) = ended_without_reply();
    let attempt = plan(&mut world, DUE).pop().unwrap();
    assert!(world.messaging.journal.find(&id).unwrap().followed);
    assert!(plan(&mut world, NEXT_LOOK).is_empty(), "still in flight");
    refuse(&mut world, attempt);
    assert!(!world.messaging.journal.find(&id).unwrap().followed);

    // The retry budget must survive restarting after the first refusal.
    world.messaging.journal =
        Journal::load(world.fixture.root.join("data/messaging/messages.json"));
    let retry = plan(&mut world, NEXT_LOOK).pop().unwrap();
    refuse(&mut world, retry);
    assert!(world.messaging.journal.find(&id).unwrap().followed);
    for look in 1..=6 {
        assert!(plan(&mut world, NEXT_LOOK + look * 5_000).is_empty());
    }
    let attempts = follow_up_of(&mut world, &id);
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].state, "refused");
    assert_eq!(attempts[1].state, "refused");
    assert_ne!(attempts[0].request_id, attempts[1].request_id);
}

#[test]
fn an_uncertain_follow_up_keeps_its_mark_and_is_not_sent_again() {
    let (mut world, id) = ended_without_reply();
    let attempt = plan(&mut world, DUE).pop().unwrap();
    let Delivered::Sent(Ok(mut receipt)) = attempt.deliver(DUE) else {
        panic!("expected a channel receipt");
    };
    receipt.state = DeliveryState::Uncertain;
    let result = world
        .messaging
        .finish(attempt, Delivered::Sent(Ok(receipt)))
        .unwrap();
    assert!(result["delivered"].is_null());

    world.maintain(NEXT_LOOK);
    assert!(world.messaging.journal.find(&id).unwrap().followed);
    let attempts = follow_up_of(&mut world, &id);
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].state, "uncertain");
}

#[test]
fn a_follow_up_that_expires_in_the_channel_can_retry_within_its_window() {
    let (mut world, id) = ended_without_reply();
    world.maintain(DUE);
    let first = follow_up_of(&mut world, &id).pop().unwrap();
    world.claude_receipt(QUIET, &json!({"id":first.id}), "expiredAt");

    assert!(world.messaging.waiting(NEXT_LOOK), "watching the channel");
    world.maintain(NEXT_LOOK);
    let attempts = follow_up_of(&mut world, &id);
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].state, "expired");
    assert_eq!(attempts[1].state, "queued");

    world.claude_receipt(QUIET, &json!({"id":attempts[1].id}), "expiredAt");
    for look in 1..=6 {
        world.maintain(NEXT_LOOK + look * 5_000);
    }
    let attempts = follow_up_of(&mut world, &id);
    assert_eq!(attempts.len(), 2);
    assert!(attempts.iter().all(|attempt| attempt.state == "expired"));
    assert!(world.messaging.journal.find(&id).unwrap().followed);
}

#[test]
fn a_persistently_refusing_session_gets_at_most_two_checks_and_two_follow_ups() {
    let mut world = World::on();
    let original = world.send(("claude", CLAUDE), CODEX, "Review this");
    let id = original["id"].as_str().unwrap();
    let words = world.codex.0.lock().unwrap().last().unwrap().text.clone();
    world.state(CODEX, "running");
    world.live(
        CODEX,
        json!({"turnId":"c1","turnStartedAt":at(SENT + 1_000),"endedAt":null,"prompt":words}),
    );
    let locks = world.fixture.home().join(".codex/thread-writer-locks");
    std::fs::create_dir_all(&locks).unwrap();
    let writer = std::fs::File::create(locks.join(format!("{CODEX}.lock"))).unwrap();
    writer.lock().unwrap();

    let due = SENT + RUNNING_CHECK_MS;
    for look in 0..6 {
        for attempt in plan(&mut world, due + look * 5_000) {
            assert!(attempt.steer);
            assert!(world.messaging.journal.find(id).unwrap().checked);
            refuse(&mut world, attempt);
        }
    }
    let checks = follow_up_of(&mut world, id);
    assert_eq!(checks.len(), 2);
    assert!(checks.iter().all(|attempt| attempt.state == "refused"));
    let original = world.messaging.journal.find(id).unwrap();
    assert!(original.checked);
    assert!(!original.followed);

    // Ending that same turn opens a separate budget for the queued follow-up.
    let ended = due + 30_000;
    world.state(CODEX, "idle");
    world.transcripts.prompt(CODEX, "c1", &words);
    world.live(
        CODEX,
        json!({"turnId":"c1","turnStartedAt":at(SENT + 1_000),"endedAt":at(ended)}),
    );
    for look in 0..6 {
        for attempt in plan(&mut world, ended + ANSWER_WAIT_MS + 1_000 + look * 5_000) {
            assert!(!attempt.steer);
            refuse(&mut world, attempt);
        }
    }
    let all = follow_up_of(&mut world, id);
    assert_eq!(all.len() - checks.len(), 2);
    assert!(all.iter().all(|attempt| attempt.state == "refused"));
    assert!(world.messaging.journal.find(id).unwrap().followed);
}
