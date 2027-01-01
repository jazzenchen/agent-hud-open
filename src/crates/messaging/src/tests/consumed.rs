//! A caller reading an explicit pushed reply need not run another turn.
use super::*;
const OWNER: (&str, &str) = ("codex", CODEX);
const OTHER_CODEX: (&str, &str) = ("codex", "01a15f67-4833-71d2-a814-f2e9a74312c2");

fn order(world: &mut World, owner: (&str, &str)) -> (Value, Value) {
    let sent = world.send(owner, CLAUDE, "Review");
    assert_queued(&sent);
    let reply = world.raw(
        Some(("claude", CLAUDE)),
        "reply_message",
        json!({"reply_to":sent["id"],"text":"Reviewed"}),
    );
    assert_queued(&reply);
    (sent["id"].clone(), reply["id"].clone())
}

#[test]
fn only_the_owner_reading_a_body_takes_its_push_once() {
    let mut world = World::on();
    let (id, reply) = order(&mut world, OWNER);
    let (another, _) = order(&mut world, OWNER);
    let list = world.raw(Some(OWNER), "list_messages", json!({}));
    assert!(!list.to_string().contains("Reviewed"));
    for foreign in [Some(OTHER_CODEX), Some(("claude", CODEX)), None] {
        let missing = world.raw(foreign, "get_message", json!({"id": id}));
        assert_eq!(missing["state"], "refused");
    }
    let sender = world.raw(Some(("claude", CLAUDE)), "get_message", json!({"id":reply}));
    assert!(sender["text"].is_null());
    assert_eq!(world.codex.1.load(AtomicOrdering::Relaxed), 0);
    assert_eq!(world.codex.0.lock().unwrap().len(), 2);
    let row = world.raw(Some(OWNER), "get_message", json!({"id":id,"wait":10}));
    assert_eq!(row["reply"]["id"], reply);
    assert_eq!(row["reply"]["text"], "Reviewed");
    assert_eq!(row["reply"]["delivery"], "taken", "{row}");
    assert_eq!(row["reply"]["state"], "replied");
    assert_eq!(row["replyMode"], "push");
    assert!(replies_settled(&row));
    let read = world.raw(Some(OWNER), "get_message", json!({"id":reply}));
    assert_eq!(read["replyTo"], id);
    assert_eq!(read["state"], "taken");
    assert_eq!(read["text"], "Reviewed");
    let again = world.raw(Some(OWNER), "get_message", json!({"id":id,"again":true}));
    assert_eq!(again["reply"], row["reply"]);
    assert_eq!(world.codex.1.load(AtomicOrdering::Relaxed), 1);
    let queue = world.codex.0.lock().unwrap();
    assert_eq!(queue.len(), 1);
    assert!(queue[0].text.contains(another.as_str().unwrap()));
}

#[test]
fn two_senders_sharing_a_recipient_consume_only_their_own_reply() {
    let mut world = World::on();
    let mut peer = world.snapshot["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == CODEX)
        .unwrap()
        .clone();
    peer["id"] = OTHER_CODEX.1.into();
    world.snapshot["sessions"]
        .as_array_mut()
        .unwrap()
        .push(peer);
    let (a, ar) = order(&mut world, OWNER);
    let (b, br) = order(&mut world, OTHER_CODEX);
    let denied = world.raw(Some(OTHER_CODEX), "get_message", json!({"id":ar}));
    assert_eq!(denied["state"], "refused");
    let read = world.raw(Some(OTHER_CODEX), "get_message", json!({"id":br}));
    assert_eq!(read["replyTo"], b);
    assert_eq!(read["state"], "taken", "{read}");
    assert_eq!(read["delivered"], true);
    assert_eq!(world.codex.0.lock().unwrap()[0].request_id, ar);
    let read = world.raw(Some(OWNER), "get_message", json!({"id":a}));
    assert_eq!(read["reply"]["id"], ar);
    assert_eq!(read["reply"]["delivery"], "taken");
    assert!(world.codex.0.lock().unwrap().is_empty());
}

#[test]
fn changed_or_already_running_input_is_never_reported_taken() {
    for edited in [true, false] {
        let mut world = World::on();
        let (id, _) = order(&mut world, OWNER);
        if edited {
            world.codex.0.lock().unwrap()[0].text.push_str(" edited");
        } else {
            world.codex.0.lock().unwrap().clear();
        }
        for _ in 0..2 {
            let row = world.raw(Some(OWNER), "get_message", json!({"id":id}));
            assert_eq!(row["reply"]["text"], "Reviewed");
            assert_eq!(row["reply"]["delivery"], "queued");
        }
        assert_eq!(world.codex.1.load(AtomicOrdering::Relaxed), 1);
        assert_eq!(world.codex.0.lock().unwrap().len(), usize::from(edited));
    }
}

#[test]
fn a_sender_reading_under_another_spelling_of_its_id_still_takes_its_push() {
    let mut world = World::on();
    let (id, reply) = order(&mut world, OWNER);
    // The same Codex session as its own client may name it: the row and its
    // body are readable under any spelling (`direction`), so its push must be
    // claimable under any of them too. Claiming one spelling only left the
    // body read while the copy in the thread ran a second turn.
    let spelled = ("codex", "01a15f67-4833-71d2-a814-f2e9a74312c1:main");
    let row = world.raw(Some(spelled), "get_message", json!({"id":id,"wait":10}));
    assert_eq!(row["reply"]["id"], reply);
    assert_eq!(row["reply"]["text"], "Reviewed");
    assert_eq!(row["reply"]["delivery"], "taken", "{row}");
    assert!(replies_settled(&row));
    assert!(world.codex.0.lock().unwrap().is_empty());
    assert_eq!(world.codex.1.load(AtomicOrdering::Relaxed), 1);
    let again = world.raw(Some(spelled), "get_message", json!({"id":id,"again":true}));
    assert_eq!(again["reply"]["delivery"], "taken");
    let other = world.raw(Some(OTHER_CODEX), "get_message", json!({"id":id}));
    assert_eq!(other["state"], "refused");
}

#[test]
fn expired_body_and_ordinary_messages_never_withdraw() {
    let mut world = World::on();
    let (id, _) = order(&mut world, OWNER);
    world.messaging.drop_old_replies(4_000_000_000_000);
    let expired = world.raw(Some(OWNER), "get_message", json!({"id":id}));
    assert!(expired["reply"]["text"].is_null());
    let regular = world.send(("claude", CLAUDE), CODEX, "Reviewed");
    let row = world.raw(Some(OWNER), "get_message", json!({"id":regular["id"]}));
    assert_eq!(row["state"], "queued");
    assert_eq!(world.codex.1.load(AtomicOrdering::Relaxed), 0);
    assert_eq!(world.codex.0.lock().unwrap().len(), 2);
}
