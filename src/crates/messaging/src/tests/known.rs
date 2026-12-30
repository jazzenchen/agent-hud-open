//! Sessions the app's index knows but the recent list leaves out (Open #232):
//! an idle "contact window" kept for days. `list_sessions` stays the recent
//! list; a send that names one by its exact id still reaches it, through
//! the same checks as any other session.
use super::*;

/// An Antigravity conversation last used days ago, as the index lists it.
const OLD_CASCADE: &str = "antigravity:bbbbbbbb-0000-4000-8000-0000000000a1";
/// A Claude Code session last used days ago, whose process is gone.
const OLD_CLAUDE: &str = "bbbbbbbb-0000-4000-8000-0000000000c1";

impl World {
    /// A session only the index has: `list_sessions` lists it, the snapshot
    /// does not.
    fn indexed(&self, row: Value) {
        let id = row["id"].as_str().unwrap().to_owned();
        self.transcripts.sessions.lock().unwrap().insert(id, row);
    }
    fn old_cascade(&self) {
        self.indexed(json!({
            "id": OLD_CASCADE,
            "source": "antigravity",
            "title": "Contact window",
            "parentId": null,
            "state": "idle",
            "updatedAt": "2026-10-18T09:00:00Z",
        }));
    }
}

fn listed(world: &mut World, id: &str) -> bool {
    let listed = world.raw(Some(("claude", CLAUDE)), "list_sessions", json!({}));
    listed["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["id"] == id)
}

#[test]
fn a_send_reaches_an_older_session_the_index_knows() {
    let mut world = World::on_with_antigravity();
    world.check_in(CLAUDE);
    world.old_cascade();
    // `list_sessions` stays the recent list.
    assert!(!listed(&mut world, OLD_CASCADE));
    let sent = world.raw(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to": OLD_CASCADE, "text": "Build finished"}),
    );
    assert_queued(&sent);
    let message = world.newest().unwrap();
    assert_eq!(message.to.client, "antigravity");
    assert_eq!(message.to.session_id, OLD_CASCADE);
    assert_eq!(message.to.title.as_deref(), Some("Contact window"));
}

#[test]
fn the_person_reaches_an_older_session_the_index_knows() {
    let mut world = World::on_with_antigravity();
    world.old_cascade();
    let sent = world.user_send(
        json!({"kind":"session","client":"antigravity","sessionId":OLD_CASCADE}),
        "Build finished",
    );
    assert_ne!(sent["state"], "refused", "{sent}");
}

/// A route Agent HUD keeps closed stays closed for an older session too.
#[test]
fn an_older_session_of_a_closed_client_is_refused_with_why() {
    let mut world = World::on();
    world.check_in(CLAUDE);
    world.old_cascade();
    let sent = world.raw(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to": OLD_CASCADE, "text": "Build finished"}),
    );
    assert_eq!(sent["delivered"], false, "{sent}");
    assert!(
        sent["reason"]
            .as_str()
            .unwrap()
            .contains("turns on a route"),
        "{sent}"
    );
    assert_eq!(world.newest().unwrap().state, "refused");
    assert!(world.messaging.held.rows().is_empty());
}

/// One that cannot take a message now is refused with the reason, not held
/// for the person: an old session rarely comes back.
#[test]
fn an_older_session_that_cannot_take_it_now_is_refused_not_held() {
    let mut world = World::on();
    world.check_in(CLAUDE);
    world.indexed(json!({
        "id": OLD_CLAUDE,
        "source": "claude",
        "title": "Last week's review",
        "parentId": null,
        "state": "idle",
    }));
    let sent = world.raw(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to": OLD_CLAUDE, "text": "Build finished"}),
    );
    assert_eq!(sent["delivered"], false, "{sent}");
    assert_eq!(sent["reason"], words::claude_not_loaded(Language::En));
    assert_eq!(world.newest().unwrap().state, "refused");
    assert!(world.messaging.held.rows().is_empty());
}

/// The index's sub-agents and archived sessions stay out of reach.
#[test]
fn an_indexed_sub_agent_or_archived_session_is_still_unknown() {
    let mut world = World::on_with_antigravity();
    world.check_in(CLAUDE);
    let child = "antigravity:bbbbbbbb-0000-4000-8000-0000000000a2";
    let archived = "antigravity:bbbbbbbb-0000-4000-8000-0000000000a3";
    world.indexed(json!({"id":child,"source":"antigravity","parentId":OLD_CASCADE,"state":"idle"}));
    world.indexed(
        json!({"id":archived,"source":"antigravity","parentId":null,"archived":true,"state":"idle"}),
    );
    for id in [child, archived] {
        let sent = world.raw(
            Some(("claude", CLAUDE)),
            "send_message",
            json!({"to": id, "text": "Build finished"}),
        );
        assert_eq!(sent["delivered"], false, "{id}: {sent}");
        assert_eq!(sent["reason"], words::unknown(Language::En), "{id}");
    }
    assert!(world
        .messaging
        .journal
        .messages()
        .all(|m| m.state == "refused"));
}

/// A message to an archived session has it restored first: no agent does that
/// for one, and Harness drops the message. Nothing is sent before.
#[test]
fn a_message_to_an_archived_session_has_it_restored_first() {
    const OLD: &str = "01a10000-0000-7000-8000-0000000000a4";
    let mut world = World::on();
    let archived = |restores: bool| json!({"id":OLD,"source":"codex","title":"Old","parentId":null,"archived":true,"restores":restores,"state":"idle"});
    let message = json!({"name":"send_message","arguments":{"to":OLD,"text":"One more thing"},
        "caller":{"client":"claude","sessionId":CLAUDE,"turnId":null}});
    let begin = |world: &mut World| {
        let query = world.transcripts.query();
        let host = Host {
            snapshot: &world.snapshot,
            query: &query,
            conversations: None,
        };
        world.messaging.begin(&message, &host, 1_792_600_000_000)
    };
    world.indexed(archived(false));
    let Step::Answer(Ok(answer)) = begin(&mut world) else {
        panic!("only its own app restores it");
    };
    assert_eq!(answer["reason"], words::unknown(Language::En));

    world.indexed(archived(true));
    let Step::Restore(session) = begin(&mut world) else {
        panic!("it is restored first");
    };
    assert_eq!(
        (session.provider, session.session_id.as_str()),
        (Provider::Codex, OLD)
    );
    assert!(world
        .messaging
        .journal
        .messages()
        .all(|m| m.state == "refused"));
    // It stayed archived: the sender hears so, and nothing was sent.
    let answer = world.raw(
        Some(("claude", CLAUDE)),
        "send_message",
        message["arguments"].clone(),
    );
    assert_eq!(answer["delivered"], false);
    assert_eq!(answer["reason"], words::still_archived(Language::En));
    assert!(world
        .messaging
        .journal
        .messages()
        .all(|m| m.state == "refused"));

    world.indexed(json!({"id":OLD,"source":"codex","title":"Old","parentId":null,"state":"idle"}));
    match begin(&mut world) {
        Step::Deliver(_) => {}
        Step::Answer(answer) => panic!("{answer:?}"),
        _ => panic!("it waits for nothing"),
    }
}
