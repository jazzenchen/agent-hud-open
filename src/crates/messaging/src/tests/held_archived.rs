//! A message that waits for the person while its session is archived: the
//! session takes nothing, so the row says why and offers only Cancel, never
//! a send or a takeover that would bring the session back.
use super::*;
use crate::held::{HeldStep, Stage};

/// When `World::send` sends.
const SENT: i64 = 1_792_600_000_000;
const HOUR: i64 = 3_600_000;

impl World {
    /// The hour of the Claude message `id` ran out with nothing taking it,
    /// as Claude Code's plugin says of it.
    fn claude_expires(&self, id: &str) {
        let file = self.channel.join(format!("prompts/{CLAUDE}/{id}.json"));
        let mut left: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        left["expiresAt"] = json!(1);
        left["expiredAt"] = json!(2);
        std::fs::write(file, left.to_string()).unwrap();
    }
    /// The Claude session was archived: the lists leave it out, the app's
    /// index still has it.
    fn claude_archived(&mut self) {
        let sessions = self.snapshot["sessions"].as_array_mut().unwrap();
        sessions.retain(|session| session["id"] != CLAUDE);
        let head = json!({"id": CLAUDE, "source": "claude", "title": "Old", "parentId": null, "archived": true, "restores": true, "state": "idle"});
        self.transcripts
            .sessions
            .lock()
            .unwrap()
            .insert(CLAUDE.into(), head);
    }
}

#[test]
fn a_message_to_a_session_archived_since_allows_a_new_session_but_no_send_to_the_archive() {
    let mut world = World::on();
    let sent = world.send(("codex", CODEX), CLAUDE, "Run the tests");
    let id = sent["id"].as_str().unwrap().to_owned();
    world.claude_expires(&id);
    world.maintain(SENT + 2 * HOUR);
    assert_eq!(world.messaging.held.get(&id).unwrap().stage, Stage::Parked);
    let shown = &world.shown()[0];
    assert_eq!(shown["code"], "notTaken");
    assert!(shown["actions"]
        .as_array()
        .unwrap()
        .contains(&json!("queue")));

    world.claude_archived();
    let shown = &world.shown()[0];
    assert_eq!(shown["code"], "archived");
    assert_eq!(shown["actions"], json!(["newSession", "open", "cancel"]));
    assert!(shown["takeover"].is_null());
    // A row shown before it was archived offers neither any more.
    assert!(world.click(&id, "takeOver", SENT + 3 * HOUR).is_err());
    assert!(world.click(&id, "queue", SENT + 3 * HOUR).is_err());
    assert!(matches!(
        world.click(&id, "cancel", SENT + 3 * HOUR),
        Ok(HeldStep::Done)
    ));
    assert!(world.shown().is_empty());
}

/// A session the lists leave out that is not archived (used days ago) is
/// still offered the takeover that would let the message go in.
#[test]
fn a_session_only_older_than_the_lists_keeps_its_takeover() {
    let mut world = World::on();
    let sent = world.send(("codex", CODEX), CLAUDE, "Run the tests");
    let id = sent["id"].as_str().unwrap().to_owned();
    world.claude_expires(&id);
    std::fs::remove_file(world.channel.join(format!("sessions/{CLAUDE}.json"))).unwrap();
    world.maintain(SENT + 2 * HOUR);
    let sessions = world.snapshot["sessions"].as_array_mut().unwrap();
    sessions.retain(|session| session["id"] != CLAUDE);
    let head = json!({"id": CLAUDE, "source": "claude", "title": "Old", "parentId": null, "state": "idle"});
    world
        .transcripts
        .sessions
        .lock()
        .unwrap()
        .insert(CLAUDE.into(), head);
    let shown = &world.shown()[0];
    assert_eq!(shown["code"], "notTaken");
    assert_eq!(
        shown["actions"],
        json!(["takeOver", "queue", "newSession", "open", "cancel"])
    );
}
