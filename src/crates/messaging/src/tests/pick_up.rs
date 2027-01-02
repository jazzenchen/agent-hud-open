//! Replies kept for a sender whose client takes no messages from Agent HUD,
//! read with `get_message` (Open #221).
use super::*;
use std::time::Duration;

const ANTIGRAVITY_SENDS: (&str, &str) = ("antigravity", ANTIGRAVITY);
const BRIDGE: (&str, &str) = ("custom-pi-example", "custom-pi-example:bridge");

#[test]
fn bridge_picks_up_its_own_reply_without_a_return_turn() {
    let mut world = World::on();
    let sent = world.raw(
        Some(BRIDGE),
        "send_message",
        json!({"to":CODEX,"text":"Review this","require_reply":true}),
    );
    assert_queued(&sent);
    let id = &sent["id"];
    let reply = world.raw(
        Some(("codex", CODEX)),
        "reply_message",
        json!({"reply_to":id,"text":"Looks right"}),
    );
    assert_eq!(reply["state"], "kept", "{reply}");
    assert_eq!(sent["replies"], "pickUp");
    let other = world.raw(
        Some(("custom-other", "custom-other:bridge")),
        "get_message",
        json!({"id":id}),
    );
    assert!(!other.to_string().contains("Looks right"));
    let read = world.raw(Some(BRIDGE), "get_message", json!({"id":id}));
    assert_eq!(read["reply"]["replies"][0]["text"], "Looks right");
    let again = world.raw(Some(BRIDGE), "get_message", json!({"id":id}));
    assert_eq!(again["reply"]["state"], "read");
    assert_eq!(world.codex.0.lock().unwrap().len(), 1);
    assert!(world.messaging.held.rows().is_empty());
}

#[test]
fn bridge_matches_out_of_order_replies_by_receipt() {
    let mut world = World::on();
    let send = |world: &mut World, text: &str| {
        world.raw(
            Some(BRIDGE),
            "send_message",
            json!({"to":CODEX,"text":text,"require_reply":true}),
        )
    };
    let first = send(&mut world, "First");
    let second = send(&mut world, "Second");
    assert_queued(&first);
    assert_queued(&second);
    assert_ne!(first["id"], second["id"]);
    for (sent, text) in [(&second, "Second answer"), (&first, "First answer")] {
        let reply = world.raw(
            Some(("codex", CODEX)),
            "reply_message",
            json!({"reply_to":sent["id"],"text":text}),
        );
        assert_eq!(reply["state"], "kept", "{reply}");
    }
    for (sent, text) in [(&first, "First answer"), (&second, "Second answer")] {
        let read = world.raw(Some(BRIDGE), "get_message", json!({"id":sent["id"]}));
        let replies = read["reply"]["replies"].as_array().unwrap();
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0]["text"], text);
    }
}

#[test]
fn bridge_start_uses_pickup_only_when_asking_for_a_reply() {
    let mut world = World::on();
    let start = world.raw(
        Some(BRIDGE),
        "start_session",
        json!({"client":"claude","text":"Begin","require_reply":true}),
    );
    assert_eq!(start["replies"], "pickUp", "{start}");
    world.snapshot["settings"]["agentMessagesReplies"] = json!("never");
    let sent = world.raw(
        Some(BRIDGE),
        "send_message",
        json!({"to":CODEX,"text":"FYI","require_reply":true}),
    );
    assert_queued(&sent);
    assert!(sent["replies"].is_null(), "{sent}");
    assert!(world
        .messaging
        .takes_replies(BRIDGE.0, "custom-pi-example:task"));
    assert!(world.messaging.takes_replies("codex", "codex:bridge"));
}

/// "Ask for replies" is Always in this world: Antigravity, closed, asks all
/// the same, and Codex's reply waits for it here instead of going in.
#[test]
fn a_reply_to_a_closed_client_is_kept_for_it_to_pick_up() {
    let mut world = World::on();
    world.antigravity();
    let sent = world.raw(
        Some(ANTIGRAVITY_SENDS),
        "send_message",
        json!({"to":CODEX,"text":"Review this"}),
    );
    assert_queued(&sent);
    assert_eq!(sent["replies"], "pickUp", "{sent}");
    assert!(sent["note"].as_str().unwrap().contains("get_message"));
    let id = sent["id"].as_str().unwrap().to_owned();
    let text = world.codex.0.lock().unwrap()[0].text.clone();
    assert!(text.contains("reply_to"), "{text}");

    let waiting = world.raw(Some(ANTIGRAVITY_SENDS), "get_message", json!({"id":id}));
    assert_eq!(waiting["reply"]["state"], "waiting", "{waiting}");
    assert!(!replies_settled(&waiting));

    let reply = world.raw(
        Some(("codex", CODEX)),
        "reply_message",
        json!({"reply_to":id,"text":"Looks right"}),
    );
    assert_eq!(reply["state"], "kept");
    assert_eq!(reply["delivered"], false, "{reply}");
    assert!(reply["waitsForUser"].is_null(), "{reply}");
    assert!(world.messaging.held.rows().is_empty());

    let list = world.raw(Some(ANTIGRAVITY_SENDS), "list_messages", json!({}));
    assert_eq!(list["count"], 2);
    assert!(!list.to_string().contains("Looks right"));
    let replied = world.raw(Some(ANTIGRAVITY_SENDS), "get_message", json!({"id":id}));
    let row = &replied["reply"];
    assert_eq!(row["state"], "replied", "{replied}");
    assert_eq!(row["replies"][0]["text"], "Looks right");
    assert_eq!(row["replies"][0]["from"]["client"], "codex");
    assert!(replies_settled(&replied));
    let reply_id = row["replies"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        world.messaging.journal.find(&reply_id).unwrap().state,
        "taken"
    );
    assert_eq!(
        world
            .messaging
            .journal
            .find(&id)
            .unwrap()
            .replied_by
            .as_deref(),
        Some(reply_id.as_str())
    );
    // Read again, it is not given twice, and a wait would not end on it.
    let read = world.raw(Some(ANTIGRAVITY_SENDS), "get_message", json!({"id":id}));
    let row = &read["reply"];
    assert_eq!(row["state"], "read", "{read}");
    assert_eq!(row["readBefore"], 1);
    assert!(row["replies"].is_null(), "{read}");
    assert!(!replies_settled(&read));
    // Asked for again, it is.
    let again = world.raw(
        Some(ANTIGRAVITY_SENDS),
        "get_message",
        json!({"id":id,"again":true}),
    );
    assert_eq!(again["reply"]["replies"][0]["text"], "Looks right");
    // A second reply is new, and given alone.
    let second = world.raw(
        Some(("codex", CODEX)),
        "reply_message",
        json!({"reply_to":id,"text":"One more thing"}),
    );
    assert_eq!(second["state"], "kept");
    let more = world.raw(Some(ANTIGRAVITY_SENDS), "get_message", json!({"id":id}));
    let row = &more["reply"];
    assert_eq!(row["state"], "replied", "{more}");
    assert_eq!(row["replies"].as_array().unwrap().len(), 1);
    assert_eq!(row["replies"][0]["text"], "One more thing");
    assert_eq!(row["readBefore"], 1);

    // Only its sender reads it.
    let other = world.raw(Some(("claude", CLAUDE)), "get_message", json!({"id":id}));
    assert_eq!(other["code"], "unknownMessage", "{other}");
    let nobody = world.raw(None, "get_message", json!({"id":id}));
    assert_eq!(nobody["state"], "refused", "{nobody}");

    // An hour after it came it is gone, and the sender is told so.
    world
        .messaging
        .drop_old_replies(4_000_000_000_000 + crate::pick_up::KEPT_MS);
    let expired = world.raw(Some(ANTIGRAVITY_SENDS), "get_message", json!({"id":id}));
    assert_eq!(expired["reply"]["state"], "expired", "{expired}");
}

/// A reply nobody read is marked expired when it goes.
#[test]
fn a_reply_never_read_is_marked_expired() {
    let mut world = World::on();
    world.antigravity();
    let sent = world.raw(
        Some(ANTIGRAVITY_SENDS),
        "send_message",
        json!({"to":CODEX,"text":"Review this"}),
    );
    let reply = world.raw(
        Some(("codex", CODEX)),
        "reply_message",
        json!({"reply_to":sent["id"],"text":"Looks right"}),
    );
    assert_eq!(reply["state"], "kept");
    assert_eq!(reply["delivered"], false, "{reply}");
    let kept = world
        .messaging
        .journal
        .messages()
        .find(|message| message.state == "kept")
        .unwrap()
        .id
        .clone();
    world.messaging.drop_old_replies(4_000_000_000_000);
    assert_eq!(
        world.messaging.journal.find(&kept).unwrap().state,
        "expired"
    );
}

/// A client that takes messages gets its replies as turns, as before: none
/// is kept, and `get_message` says so.
#[test]
fn an_open_clients_reply_is_delivered_not_kept() {
    let mut world = World::on();
    let sent = world.raw(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":CODEX,"text":"Review this"}),
    );
    assert_queued(&sent);
    assert!(sent["replies"].is_null(), "{sent}");
    let listed = world.raw(
        Some(("claude", CLAUDE)),
        "get_message",
        json!({"id":sent["id"]}),
    );
    assert_eq!(listed["replyMode"], "push", "{listed}");
}

#[test]
fn a_wait_is_twenty_seconds_at_most() {
    let asked = |name: &str, arguments: Value| json!({"name":name,"arguments":arguments});
    assert_eq!(
        replies_wait(&asked("get_message", json!({"wait":90}))),
        Some(Duration::from_secs(MOST_WAIT_S))
    );
    assert_eq!(
        replies_wait(&asked("get_message", json!({"wait":5}))),
        Some(Duration::from_secs(5))
    );
    assert_eq!(replies_wait(&asked("get_message", json!({}))), None);
    assert_eq!(
        replies_wait(&asked("list_sessions", json!({"wait":5}))),
        None
    );
}

/// A session Antigravity starts answers it the same way.
#[test]
fn a_start_from_a_closed_client_says_its_reply_is_kept() {
    let mut world = World::on();
    world.antigravity();
    let started = world.raw(
        Some(ANTIGRAVITY_SENDS),
        "start_session",
        json!({"client":"claude","text":"Begin"}),
    );
    let kept = world.messaging.journal.messages().last().unwrap().clone();
    assert!(kept.pick_up, "{started}");
    assert_eq!(started["replies"], "pickUp", "{started}");
    assert_eq!(started["id"], kept.id.as_str());
}

/// What a sender that picks its replies up is told follows the app's
/// language, as every other answer to an agent does.
#[test]
fn what_get_message_says_follows_the_app_language() {
    let mut world = World::on();
    world.antigravity();
    world.snapshot["language"] = json!("zh");
    let sent = world.raw(
        Some(ANTIGRAVITY_SENDS),
        "send_message",
        json!({"to":CODEX,"text":"Review this"}),
    );
    let in_language = |words: &str| {
        words != words::no_reply_yet(Language::En)
            && words
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    };
    let note = sent["note"].as_str().unwrap();
    assert!(in_language(note), "{note}");
    assert_eq!(note, words::pick_up(Language::from_tag("zh").unwrap()));
    let id = sent["id"].as_str().unwrap();
    let waiting = world.raw(Some(ANTIGRAVITY_SENDS), "get_message", json!({"id":id}));
    let note = waiting["reply"]["note"].as_str().unwrap();
    assert!(in_language(note), "{note}");
    let unknown = world.raw(Some(ANTIGRAVITY_SENDS), "get_message", json!({"id":"m-0"}));
    let reason = unknown["reason"].as_str().unwrap();
    assert!(in_language(reason), "{reason}");
}

#[test]
fn gemini_connector_replies_belong_to_one_send_not_the_focused_chat() {
    let mut world = World::on();
    let a = Some(("gemini", "gemini:mcp:source-a"));
    let b = Some(("gemini", "gemini:mcp:source-b"));
    let sent = world.raw(a, "send_message", json!({"to":CODEX,"text":"Ping"}));
    let prompt = world.codex.0.lock().unwrap()[0].text.clone();
    assert!(prompt.contains("Gemini Desktop") && !prompt.contains("gemini:mcp:"));
    assert_eq!(sent["replies"], "pickUp", "{sent}");
    let reply = world.raw(
        Some(("codex", CODEX)),
        "reply_message",
        json!({"reply_to":sent["id"],"text":"Pong"}),
    );
    assert_eq!(reply["state"], "kept");
    assert_eq!(reply["delivered"], false, "{reply}");
    assert_eq!(
        world.raw(b, "get_message", json!({"id":sent["id"]}))["code"],
        "unknownMessage"
    );
    let answers = world.raw(a, "get_message", json!({"id":sent["id"]}));
    assert_eq!(answers["reply"]["replies"][0]["text"], "Pong");
    assert!(world
        .messaging
        .takes_replies("gemini", "gemini:c_0123456789abcdef"));
}
