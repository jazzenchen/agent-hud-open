//! `send_message`'s `replaces` (Open #145): a sender's stale messages to one
//! session are taken back before its correction goes in, where they have
//! not gone in yet, and it is told what became of each.
use super::*;

/// The Harness plugin put the words `id` into Harness's own queue, behind a
/// turn in progress, and answers a withdrawal as `answer` says.
fn queued_in_harness(world: &World, id: &str, answer: &'static str) -> std::thread::JoinHandle<()> {
    let file = world.harness_prompt(id);
    let body = json!({"takenAt": 1, "queuedAt": 1, "itemId": format!("item-{id}")});
    std::fs::write(&file, body.to_string()).unwrap();
    std::thread::spawn(move || {
        let cancel = file.with_extension("cancel");
        for _ in 0..400 {
            if cancel.exists() {
                let mut body = json!({"takenAt": 1, "queuedAt": 1});
                body[answer] = json!(2);
                std::fs::write(&file, body.to_string()).unwrap();
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    })
}

fn replacing(world: &mut World, to: &str, text: &str, ids: &[&str]) -> Value {
    world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to": to, "text": text, "replaces": ids}),
    )
}

#[test]
fn a_correction_takes_its_stale_message_out_of_harness_queue() {
    let mut world = World::on();
    world.harness();
    let stale = world.send(("claude", CLAUDE), HARNESS, "Use the old parser");
    let stale = stale["id"].as_str().unwrap().to_owned();
    let plugin = queued_in_harness(&world, &stale, "cancelledAt");
    let fixed = replacing(&mut world, HARNESS, "Use the new parser", &[&stale]);
    plugin.join().unwrap();
    assert_eq!(fixed["delivered"], true, "{fixed}");
    assert_eq!(
        fixed["replaced"],
        json!([{"id": stale, "outcome": "withdrawn"}])
    );
    let kept = world.messaging.journal.find(&stale).unwrap();
    assert_eq!(kept.state, "cancelled");
    let why = kept.reason.as_deref().unwrap();
    assert!(why.contains(fixed["id"].as_str().unwrap()), "{why}");
    assert!(world.harness_prompt(fixed["id"].as_str().unwrap()).exists());
}

#[test]
fn one_a_turn_took_first_is_said_to_have_gone_in() {
    let mut world = World::on();
    world.harness();
    let stale = world.send(("claude", CLAUDE), HARNESS, "Use the old parser");
    let stale = stale["id"].as_str().unwrap().to_owned();
    let plugin = queued_in_harness(&world, &stale, "startedAt");
    let fixed = replacing(&mut world, HARNESS, "Use the new parser", &[&stale]);
    plugin.join().unwrap();
    assert_eq!(
        fixed["replaced"],
        json!([{"id": stale, "outcome": "delivered"}])
    );
    assert_ne!(
        world.messaging.journal.find(&stale).unwrap().state,
        "cancelled"
    );
}

#[test]
fn only_the_senders_own_messages_to_that_session_are_replaced() {
    let mut world = World::on();
    world.harness();
    let theirs = world.send(("codex", CODEX), HARNESS, "Codex's own");
    let theirs = theirs["id"].as_str().unwrap().to_owned();
    for ids in [vec![theirs.as_str()], vec!["no-such-message"]] {
        let refused = replacing(&mut world, HARNESS, "Mine", &ids);
        assert_eq!(refused["delivered"], false, "{refused}");
        let reason = refused["reason"].as_str().unwrap();
        assert!(reason.contains("not a message you sent"), "{reason}");
    }
    let refused = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to": HARNESS, "text": "Mine", "replaces": "one"}),
    );
    assert_eq!(refused["delivered"], false, "{refused}");
}

#[test]
fn a_correction_that_waits_for_the_person_takes_the_place_of_the_stale_one_there() {
    let mut world = World::on();
    let stale = world.send(("claude", CLAUDE), QUIET, "Take task one");
    let stale = stale["id"].as_str().unwrap().to_owned();
    assert_eq!(world.messaging.held.rows().len(), 1);
    let fixed = replacing(&mut world, QUIET, "Take task two", &[&stale]);
    assert_eq!(fixed["waitsForUser"], true, "{fixed}");
    assert_eq!(
        fixed["replaced"],
        json!([{"id": stale, "outcome": "withdrawn"}])
    );
    let rows = world.messaging.held.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].message.id, fixed["id"].as_str().unwrap());
}
