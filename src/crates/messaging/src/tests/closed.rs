//! A client Agent HUD has closed (`delivery::Access`), as Antigravity is: no
//! words go into its sessions, whoever sends them, and no session of it
//! starts. Its own messages still go, and ask for no reply.
use super::*;

const REASON: &str =
    "Agent HUD has paused messages to Antigravity and its new sessions because of Antigravity's terms.";

#[test]
fn a_closed_client_says_why_and_takes_nothing_from_agents() {
    let mut world = World::on();
    world.antigravity();
    let claude = Some(("claude", CLAUDE));
    let listed = world.raw(claude, "list_sessions", json!({}));
    let row = listed["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == ANTIGRAVITY)
        .unwrap();
    assert_eq!(row["reachable"], false);
    assert_eq!(row["reason"], REASON);
    assert!(listed["startFolders"]["antigravity"].is_null());

    let sent = world.raw(
        claude,
        "send_message",
        json!({"to":ANTIGRAVITY,"text":"Plan it"}),
    );
    assert_eq!(sent, json!({"delivered": false, "reason": REASON}));
    let started = world.raw(
        claude,
        "start_session",
        json!({"client":"antigravity","text":"Plan it"}),
    );
    assert_eq!(started, json!({"delivered": false, "reason": REASON}));
    let models = world.raw(claude, "list_models", json!({"client":"antigravity"}));
    assert_eq!(models["clients"][0]["reason"], REASON);
    assert_eq!(models["clients"][0]["perMessage"], false);
    assert_eq!(world.messaging.journal.messages().count(), 0);
}

#[test]
fn a_closed_client_takes_nothing_from_the_person_either() {
    let mut world = World::on();
    world.antigravity();
    let offered = world.user_sessions();
    for row in ["sessions", "starts"]
        .iter()
        .flat_map(|list| offered[list].as_array().unwrap())
    {
        assert_ne!(row["client"], "antigravity", "{row}");
    }
    for target in [
        json!({"kind":"session","client":"antigravity","sessionId":ANTIGRAVITY}),
        json!({"kind":"new","client":"antigravity","folder":""}),
    ] {
        let answer = world.user_send(target, "Plan it");
        assert_eq!(answer["state"], "refused", "{answer}");
        assert_eq!(answer["reason"], REASON);
    }
}

/// "Ask for replies" is Always in this world: a message from a client that
/// takes none still asks for nothing, since no reply could come back.
#[test]
fn a_closed_clients_own_message_goes_and_asks_for_no_reply() {
    let mut world = World::on();
    world.antigravity();
    let antigravity = ("antigravity", ANTIGRAVITY);
    let sent = world.send(antigravity, CODEX, "Review this");
    assert_eq!(sent["delivered"], true, "{sent}");
    let text = world.codex.0.lock().unwrap()[0].text.clone();
    assert!(text.contains("Antigravity"), "{text}");
    assert!(!text.contains("reply_to"), "{text}");

    // One that needs an answer is not sent at all, and says what to do.
    let refused = world.raw(
        Some(antigravity),
        "send_message",
        json!({"to":CODEX,"text":"Which one?","require_reply":true}),
    );
    assert_eq!(refused["delivered"], false, "{refused}");
    let reason = refused["reason"].as_str().unwrap();
    assert!(reason.contains("without require_reply"), "{reason}");
    assert_eq!(world.codex.0.lock().unwrap().len(), 1);

    // An answer sent all the same is refused, with the reason.
    let reply = world.raw(
        Some(("codex", CODEX)),
        "send_message",
        json!({"reply_to":sent["id"],"text":"Looks right"}),
    );
    assert_eq!(reply, json!({"delivered": false, "reason": REASON}));
}

/// A message that asked before its sender's client was closed is let go: its
/// recipient is not asked again for a reply that cannot come back, and
/// nothing waits on it. The same message from an open client is followed up.
#[test]
fn a_message_from_a_now_closed_client_is_not_followed_up() {
    for (sender, followed) in [("claude", true), ("antigravity", false)] {
        let mut world = World::on();
        world.check_in(QUIET);
        let sent = 1_792_600_000_000i64;
        let first = world.send(("claude", CLAUDE), QUIET, "Fix the retry loop");
        let id = first["id"].as_str().unwrap().to_owned();
        let kept = world.messaging.journal.messages_mut();
        for message in kept.filter(|message| message.id == id) {
            assert!(message.asked);
            message.from.client = sender.into();
        }
        let words = world.claude_words(QUIET, &id);
        world.transcripts.prompt(QUIET, "q1", &words);
        world.transcripts.reply(QUIET, "q1", "Fixed it.");
        world.live(
            QUIET,
            json!({"turnId":"q1","turnStartedAt":at(sent + 1_000),"endedAt":at(sent + 4_000)}),
        );
        world.maintain(sent + 5_000);
        world.maintain(sent + 65_000);
        assert_eq!(
            !follow_up_of(&mut world, &id).is_empty(),
            followed,
            "{sender}"
        );
        assert!(!world.messaging.waiting(), "{sender}");
    }
}
