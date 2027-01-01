//! Messages that wait for the person (`held`): which do, what the person is
//! offered, and above all that none ever goes in twice, whatever is clicked
//! and wherever the app stops.
use super::steer::{plugin_answers, running_harness};
use super::*;
use crate::held::{HeldStep, Stage, HELD};
use agent_hud_platform::claude_plugin::ClaudeChannel;
use std::time::SystemTime;

const CURSOR: &str = "cursor:session-1";
const CURSOR_KEY: &str = "cursor--session-1";
/// When `World::send` sends.
const SENT: i64 = 1_792_600_000_000;
const SECOND: i64 = 1_000;

impl World {
    /// With passes limited to one, so the second one waits.
    fn at_the_limit() -> Self {
        Self::new(Preferences {
            enabled: true,
            limit: Some(1),
            ..every_message_asks()
        })
    }
    /// Codex's reply to Claude, past the limit: its id.
    fn past_the_limit(&mut self, text: &str) -> String {
        self.send(("claude", CLAUDE), CODEX, "Review this");
        let words = self.codex.0.lock().unwrap()[0].text.clone();
        self.transcripts.prompt(CODEX, "x1", &words);
        let answer = self.send(("codex", CODEX), CLAUDE, text);
        waits(&answer, "1 times in a row");
        answer["id"].as_str().unwrap().to_owned()
    }
    /// An idle Cursor session whose hooks reported lately.
    fn cursor(&mut self) {
        let project = self.fixture.home().join("project");
        let now = chrono::Utc::now().to_rfc3339();
        self.snapshot["sessions"].as_array_mut().unwrap().push(json!(
            {"id":CURSOR,"source":"cursor","title":"The page","cwd":project,"state":"idle","parentId":null,"updatedAt":"2026-10-22T00:58:00Z","liveFacts":{},"hooks":{"at":now,"state":"idle"}}
        ));
    }
    fn hooks(&self) -> ClaudeChannel {
        ClaudeChannel::new(self.fixture.root.join("client-receipts/hook-channel"))
    }
    /// What Cursor's stop hook takes when a turn ends now.
    fn cursor_takes(&self) -> Option<(String, String)> {
        self.hooks()
            .take_next(CURSOR_KEY, SystemTime::now())
            .unwrap()
    }
    fn cursor_file(&self, id: &str) -> PathBuf {
        let folder = self.fixture.root.join("client-receipts/hook-channel");
        folder.join(format!("prompts/{CURSOR_KEY}/{id}.json"))
    }
    /// The message `id` waited out its hour.
    fn cursor_expires(&self, id: &str) {
        Self::expire_prompt(self.cursor_file(id));
    }
    fn expire_prompt(file: PathBuf) {
        let mut left: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        left["expiresAt"] = json!(1);
        std::fs::write(file, left.to_string()).unwrap();
    }
    /// What the person is shown.
    pub(super) fn shown(&mut self) -> Vec<Value> {
        let query = self.transcripts.query();
        let host = Host {
            snapshot: &self.snapshot,
            query: &query,
            conversations: None,
        };
        let view = self.messaging.held_view(&host);
        view["messages"].as_array().unwrap().clone()
    }
    /// A click, up to what it leaves to hand over.
    pub(super) fn click(&mut self, id: &str, action: &str, now: i64) -> Result<HeldStep> {
        let query = self.transcripts.query();
        let host = Host {
            snapshot: &self.snapshot,
            query: &query,
            conversations: None,
        };
        self.messaging.held_act(id, action, &host, now)
    }
    /// A click from start to end.
    pub(super) fn act(&mut self, id: &str, action: &str, now: i64) -> Result<()> {
        if let HeldStep::Deliver(pending) = self.click(id, action, now)? {
            let delivered = pending.deliver(now);
            self.messaging.finish(*pending, delivered).unwrap();
        }
        Ok(())
    }
    fn stage(&self, id: &str) -> Option<Stage> {
        self.messaging.held.get(id).map(|row| row.stage)
    }
    fn record(&self, id: &str) -> Message {
        self.messaging.journal.find(id).unwrap().clone()
    }
    /// Agent HUD stops and starts again.
    fn restarts(&mut self) {
        (self.clients, self.messaging) = World::run(
            &self.fixture,
            (false, &[], Access::BUILT_IN, None),
            &self.codex,
            (&self.followed, &self.flights),
        );
    }
    /// The words kept for the person, on disk.
    fn files(&self) -> usize {
        let folder = self.fixture.root.join("data/messaging/held");
        std::fs::read_dir(folder).map_or(0, |files| files.count())
    }
    /// The last flight asked of the HUD.
    fn last_flight(&self) -> Flight {
        self.flights.lock().unwrap().last().unwrap().clone()
    }
    /// What Claude was left as Agent HUD's notices.
    fn notices(&self, to: &str) -> Vec<Message> {
        let journal = self.messaging.journal.messages();
        let ours = journal.filter(|m| m.from.session_id.is_empty() && m.to.session_id == to);
        ours.cloned().collect()
    }
}

#[test]
fn a_message_past_the_limit_waits_and_the_person_sends_it_once() {
    let mut world = World::at_the_limit();
    let id = world.past_the_limit("Two nits");
    let shown = world.shown();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["id"], json!(id));
    assert_eq!(shown[0]["text"], "Two nits");
    assert_eq!(shown[0]["sentAtMs"], json!(SENT));
    assert_eq!(shown[0]["from"]["client"], "codex");
    // The bubble names the sending session, not only its client.
    assert!(
        shown[0]["from"]["title"]
            .as_str()
            .is_some_and(|title| !title.is_empty()),
        "{}",
        shown[0]
    );
    assert_eq!(shown[0]["to"]["sessionId"], CLAUDE);
    // The screen gets a code to word, never its sender's reason.
    assert_eq!(shown[0]["code"], "passLimit");
    assert!(shown[0].get("reason").is_none(), "{}", shown[0]);
    assert_eq!(
        shown[0]["actions"],
        json!(["queue", "newSession", "open", "cancel"])
    );
    assert_eq!(world.last_flight().held.as_deref(), Some(&*id));

    let now = SENT + 60 * SECOND;
    world.act(&id, "queue", now).unwrap();
    let words = world.claude_words(CLAUDE, &id);
    assert!(words.contains("Two nits") && words.contains(&id), "{words}");
    assert!(world.shown().is_empty(), "its session takes it once idle");
    let flown = world.last_flight();
    assert_eq!((&*flown.from, &*flown.to), (HELD, "claude"));
    // The click is the person's word: the passes count from this one.
    let kept = world.record(&id);
    assert_eq!((&*kept.state, kept.count), ("queued", 1));
    assert_eq!((&kept.chain, kept.sent_at_ms), (&id, now));
    // A second click, on this screen or another, sends nothing.
    for action in ["queue", "cancel", "dismiss"] {
        assert!(world.act(&id, action, now).is_err(), "{action}");
    }
    let folder = world.channel.join(format!("prompts/{CLAUDE}"));
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 1);
    // Its words go with it once its turn began.
    world.plugin_began(CLAUDE, &id);
    world.maintain(now + 5 * SECOND);
    assert_eq!(world.files(), 0);
}

#[test]
fn a_send_cut_short_before_it_was_made_is_offered_again() {
    let mut world = World::at_the_limit();
    let id = world.past_the_limit("Two nits");
    // Agent HUD stops right after it saved what it was about to do.
    let step = world.click(&id, "queue", SENT).unwrap();
    assert!(matches!(step, HeldStep::Deliver(_)));
    drop(step);
    world.restarts();
    assert_eq!(world.stage(&id), Some(Stage::Sending));
    assert!(world.act(&id, "queue", SENT).is_err(), "not before a look");
    world.maintain(SENT + 5 * SECOND);
    assert_eq!(world.stage(&id), Some(Stage::Parked));
    assert_eq!(world.shown()[0]["code"], "macProblem");
    world.act(&id, "queue", SENT + 6 * SECOND).unwrap();
    let folder = world.channel.join(format!("prompts/{CLAUDE}"));
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 1);
}

#[test]
fn a_send_cut_short_after_it_was_made_is_never_made_again() {
    let mut world = World::at_the_limit();
    let id = world.past_the_limit("Two nits");
    let HeldStep::Deliver(pending) = world.click(&id, "queue", SENT).unwrap() else {
        panic!("nothing to hand over");
    };
    // It went in, and Agent HUD stopped before it wrote that down.
    pending.deliver(SENT);
    world.restarts();
    world.maintain(SENT + 5 * SECOND);
    assert_eq!(world.stage(&id), Some(Stage::Queued));
    assert!(world.act(&id, "queue", SENT + 6 * SECOND).is_err());
    let folder = world.channel.join(format!("prompts/{CLAUDE}"));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    world.plugin_began(CLAUDE, &id);
    world.maintain(SENT + 10 * SECOND);
    assert!(world.shown().is_empty());
    assert_eq!(world.files(), 0);
}

/// Codex keeps its own queue, so nothing follows the message there.
#[test]
fn a_codex_send_cut_short_after_it_was_made_is_never_made_again() {
    let mut world = World::at_the_limit();
    world.check_in(QUIET);
    world.send(("codex", CODEX), QUIET, "Review this");
    let file = std::fs::read_dir(world.channel.join(format!("prompts/{QUIET}")))
        .unwrap()
        .next();
    let left: Value =
        serde_json::from_slice(&std::fs::read(file.unwrap().unwrap().path()).unwrap()).unwrap();
    let words = left["text"].as_str().unwrap();
    world.transcripts.prompt(QUIET, "q1", words);
    let answer = world.send(("claude", QUIET), CODEX, "Two nits");
    let id = answer["id"].as_str().unwrap().to_owned();
    assert_eq!(world.shown()[0]["actions"][0], "queue", "never a steer");
    let HeldStep::Deliver(pending) = world.click(&id, "queue", SENT).unwrap() else {
        panic!("nothing to hand over");
    };
    pending.deliver(SENT);
    world.restarts();
    world.maintain(SENT + 5 * SECOND);
    assert_eq!(world.stage(&id), None);
    assert!(world.act(&id, "queue", SENT + 6 * SECOND).is_err());
    assert_eq!(world.codex.0.lock().unwrap().len(), 1);
}

#[test]
fn a_message_to_an_idle_cursor_waits_at_once_and_leaves_when_its_hook_takes_it() {
    let mut world = World::on();
    world.cursor();
    let sent = world.send(("codex", CODEX), CURSOR, "accountId, not userId");
    if sent["delivered"] == false {
        return; // Cursor's hooks have no launch on this system.
    }
    assert_eq!(sent["state"], "queued", "{sent}");
    assert_eq!(sent["waitsForUser"], true);
    let reason = sent["reason"].as_str().unwrap();
    assert!(reason.contains("do not send it again"), "{reason}");
    let id = sent["id"].as_str().unwrap().to_owned();
    let flown = world.last_flight();
    assert_eq!(flown.held.as_deref(), Some(&*id));
    assert!(!flown.falls);
    let shown = world.shown();
    assert_eq!(shown[0]["stage"], "queued");
    // Queued already: it can only be withdrawn.
    assert_eq!(shown[0]["actions"], json!(["open", "cancel"]));
    assert!(world.act(&id, "queue", SENT).is_err());

    assert_eq!(world.cursor_takes().unwrap().0, id);
    world.maintain(SENT + 5 * SECOND);
    assert!(world.shown().is_empty());
    assert_eq!(world.files(), 0);
    assert!(world.act(&id, "cancel", SENT + 6 * SECOND).is_err());
}

#[test]
fn an_expired_message_stays_and_is_sent_only_when_the_person_says() {
    let mut world = World::on();
    world.cursor();
    let sent = world.send(("codex", CODEX), CURSOR, "accountId, not userId");
    if sent["delivered"] == false {
        return;
    }
    let id = sent["id"].as_str().unwrap().to_owned();
    world.cursor_expires(&id);
    let later = SENT + 3 * 86_400_000;
    world.maintain(later);
    assert_eq!(world.stage(&id), Some(Stage::Parked));
    let kept = world.messaging.held.get(&id).unwrap();
    assert_eq!(kept.message.code.as_deref(), Some("notTaken"));
    assert_eq!(world.cursor_takes(), None, "no longer by itself");
    // Days later, and after the journal forgot it, it is still there.
    world.maintain(SENT + 30 * 86_400_000);
    world.restarts();
    let shown = world.shown();
    assert_eq!(shown[0]["text"], "accountId, not userId");
    assert_eq!(shown[0]["sentAtMs"], json!(SENT), "its age is the sender's");
    assert_eq!(shown[0]["actions"], json!(["queue", "open", "cancel"]));

    world.act(&id, "queue", later).unwrap();
    // Cursor is still idle, so the person still sees it, as old as it is:
    // queued again, its words are no newer.
    let again = world.shown();
    assert_eq!(again[0]["actions"], json!(["open", "cancel"]));
    assert_eq!(again[0]["sentAtMs"], json!(SENT));
    let (taken, words) = world.cursor_takes().unwrap();
    assert_eq!(taken, format!("{id}-2"), "a request id of its own");
    assert!(words.contains("accountId"));
    assert_eq!(world.cursor_takes(), None, "once");
    world.maintain(later + 5 * SECOND);
    assert!(world.shown().is_empty());
}

/// A hook took it while the app was closed, and its file has gone: its
/// receipt says expired, and sending it again would put it in twice.
#[test]
fn a_message_that_may_have_been_taken_is_never_sent_again() {
    let mut world = World::on();
    world.cursor();
    let sent = world.send(("codex", CODEX), CURSOR, "accountId, not userId");
    if sent["delivered"] == false {
        return;
    }
    let id = sent["id"].as_str().unwrap().to_owned();
    assert!(world.cursor_takes().is_some());
    std::fs::remove_file(world.cursor_file(&id)).unwrap();
    let receipts = world.fixture.root.join("client-receipts");
    for file in std::fs::read_dir(receipts).unwrap().flatten() {
        let Ok(bytes) = std::fs::read(file.path()) else {
            continue;
        };
        if let Ok(mut attempt) = serde_json::from_slice::<Value>(&bytes) {
            if attempt["receipt"]["requestId"] == json!(id) {
                attempt["receipt"]["atMs"] = json!(1);
                std::fs::write(file.path(), attempt.to_string()).unwrap();
            }
        }
    }
    world.restarts();
    world.maintain(SENT + 2 * 3_600_000);
    let shown = world.shown();
    assert_eq!(shown[0]["stage"], "unsure");
    assert_eq!(shown[0]["actions"], json!(["open", "cancel"]));
    for action in ["queue", "steer", "newSession"] {
        assert!(world.act(&id, action, SENT).is_err(), "{action}");
    }
    assert_eq!(world.cursor_takes(), None);
    world.act(&id, "cancel", SENT).unwrap();
    assert_eq!(world.files(), 0);
}

/// Its turn is in the conversation: it went in, whatever became of its file.
#[test]
fn a_message_whose_turn_was_found_is_let_go() {
    let mut world = World::on();
    world.cursor();
    let sent = world.send(("codex", CODEX), CURSOR, "accountId, not userId");
    if sent["delivered"] == false {
        return;
    }
    let id = sent["id"].as_str().unwrap().to_owned();
    for message in world.messaging.journal.messages_mut() {
        message.turn = Some(journal::Turn {
            id: Some("t1".into()),
            cursor: 0,
        });
    }
    std::fs::remove_file(world.cursor_file(&id)).unwrap();
    world.maintain(SENT + 5 * SECOND);
    assert_eq!(world.stage(&id), None);
}

#[test]
fn cancelling_does_not_remove_the_recipients_copy() {
    let mut world = World::on();
    world.cursor();
    let sent = world.send(("codex", CODEX), CURSOR, "accountId, not userId");
    if sent["delivered"] == false {
        return;
    }
    let id = sent["id"].as_str().unwrap().to_owned();
    world.act(&id, "cancel", SENT).unwrap();
    assert!(world.cursor_takes().is_some());
    assert_eq!(world.record(&id).state, "uncertain");
    assert!(world.shown().is_empty());
    assert_eq!(world.files(), 0);
}

/// Its sender and the person hear the same: it may have gone in.
#[test]
fn a_send_that_timed_out_may_have_gone_in_and_is_never_sent_again() {
    let mut world = World::on();
    let sent = world.send(("claude", CLAUDE), CODEX, "To a slow app");
    assert_eq!(sent["delivered"], Value::Null, "{sent}");
    assert_eq!(sent["waitsForUser"], true);
    let reason = sent["reason"].as_str().unwrap().to_owned();
    assert!(reason.contains("may have gone in"), "{reason}");
    assert!(!reason.contains("Nothing was sent"), "{reason}");
    let id = sent["id"].as_str().unwrap().to_owned();
    assert_eq!(world.record(&id).state, "uncertain");
    let shown = world.shown();
    assert_eq!(shown[0]["code"], "mayHaveRun");
    assert_eq!(shown[0]["actions"], json!(["open", "cancel"]));
    assert!(world.act(&id, "queue", SENT).is_err());
    assert_eq!(world.codex.0.lock().unwrap().len(), 1);
}

/// The same, for the person's own send of one that waited.
#[test]
fn a_click_that_timed_out_may_have_gone_in_and_is_never_made_again() {
    let mut world = World::at_the_limit();
    world.check_in(QUIET);
    let first = world.send(("codex", CODEX), QUIET, "Review this");
    let words = world.claude_words(QUIET, first["id"].as_str().unwrap());
    world.transcripts.prompt(QUIET, "q1", &words);
    let sent = world.send(("claude", QUIET), CODEX, "To a slow app");
    waits(&sent, "1 times in a row");
    let id = sent["id"].as_str().unwrap().to_owned();
    world.act(&id, "queue", SENT).unwrap();
    assert_eq!(world.stage(&id), Some(Stage::Unsure));
    assert_eq!(world.shown()[0]["actions"], json!(["open", "cancel"]));
    assert!(world.act(&id, "queue", SENT).is_err());
    assert_eq!(world.codex.0.lock().unwrap().len(), 1);
}

#[test]
fn a_cancel_that_comes_too_late_says_so() {
    let mut world = World::on();
    world.cursor();
    let sent = world.send(("codex", CODEX), CURSOR, "accountId, not userId");
    if sent["delivered"] == false {
        return;
    }
    let id = sent["id"].as_str().unwrap().to_owned();
    assert!(world.cursor_takes().is_some());
    world.act(&id, "cancel", SENT).unwrap();
    let shown = world.shown();
    assert!(shown.is_empty());
    assert_ne!(world.record(&id).state, "cancelled");
}

#[test]
fn cancelling_a_stuck_message_leaves_the_channel_alone() {
    let mut world = World::on();
    let sent = world.send(("codex", CODEX), CLAUDE, "Run the tests");
    let id = sent["id"].as_str().unwrap().to_owned();
    assert_eq!(sent["waitsForUser"], Value::Null, "{sent}");
    world.maintain(SENT + 5 * SECOND);
    assert!(world.shown().is_empty(), "its session takes it once idle");
    let flights = world.flights.lock().unwrap().len();

    std::fs::remove_file(world.channel.join(format!("sessions/{CLAUDE}.json"))).unwrap();
    world.maintain(SENT + 10 * SECOND);
    world.maintain(SENT + 35 * SECOND);
    assert!(world.shown().is_empty(), "a check-in may only be late");
    world.maintain(SENT + 40 * SECOND);
    assert_eq!(world.shown()[0]["id"], json!(id));
    assert_eq!(world.flights.lock().unwrap().len(), flights + 1);
    let flown = world.last_flight();
    assert_eq!((&*flown.from, &*flown.to), ("claude", HELD));
    assert_eq!(flown.held.as_deref(), Some(&*id));
    // It stays once shown, rather than come and go.
    world.check_in(CLAUDE);
    world.maintain(SENT + 45 * SECOND);
    assert_eq!(world.shown().len(), 1);

    world.act(&id, "cancel", SENT + 50 * SECOND).unwrap();
    assert!(world.shown().is_empty());
    world.maintain(SENT + 60 * SECOND);
    assert!(!world
        .channel
        .join(format!("prompts/{CLAUDE}/{id}.cancel"))
        .exists());
    assert!(world.claude_words(CLAUDE, &id).contains("Run the tests"));
    assert_eq!(world.files(), 0);
}

/// The bubble takes over a message a hook failed to read, not what the
/// failure says of it.
#[test]
fn a_message_shown_as_stuck_keeps_its_code() {
    let mut world = World::on();
    let sent = world.send(("codex", CODEX), CLAUDE, "Run the tests");
    let id = sent["id"].as_str().unwrap().to_owned();
    for message in world.messaging.journal.messages_mut() {
        message.code = Some(reason::HOOK_FAILED.into());
    }
    std::fs::remove_file(world.channel.join(format!("sessions/{CLAUDE}.json"))).unwrap();
    world.maintain(SENT + 5 * SECOND);
    world.maintain(SENT + 40 * SECOND);
    assert_eq!(world.shown().len(), 1);
    let record = world.record(&id);
    assert_eq!(record.state, "queued");
    assert_eq!(record.code.as_deref(), Some(reason::HOOK_FAILED));
}

#[test]
fn cancelling_a_stuck_message_does_not_requeue_it_on_restart() {
    let mut world = World::at_the_limit();
    let id = world.past_the_limit("Stay stopped");
    world.act(&id, "cancel", SENT).unwrap();
    world.restarts();
    world.maintain(SENT + 60 * SECOND);
    assert!(world.shown().is_empty());
    assert_eq!(world.record(&id).state, "cancelled");
}

/// The app opens again and no call has named the sessions yet.
#[test]
fn after_the_app_opens_a_message_its_session_will_take_is_not_shown() {
    let mut world = World::on();
    world.send(("codex", CODEX), CLAUDE, "Run the tests");
    world.restarts();
    for seconds in [5, 40, 80] {
        world.maintain(SENT + seconds * SECOND);
    }
    assert!(world.shown().is_empty());
}

#[test]
fn the_same_words_sent_again_are_not_kept_twice() {
    let mut world = World::on();
    let first = world.send(("codex", CODEX), QUIET, "Are you there?");
    waits(&first, "/reload-plugins");
    let flights = world.flights.lock().unwrap().len();
    // Even once its session could take it: the person may send the first.
    world.check_in(QUIET);
    let again = world.raw(
        Some(("codex", CODEX)),
        "send_message",
        json!({"to":QUIET,"text":" Are you there? "}),
    );
    waits(&again, "/reload-plugins");
    assert_eq!(world.shown().len(), 1);
    assert_eq!(world.messaging.journal.messages().count(), 1);
    assert_eq!(world.flights.lock().unwrap().len(), flights);
    assert!(!world.channel.join(format!("prompts/{QUIET}")).exists());
    // Other words are another message.
    let other = world.send(("codex", CODEX), QUIET, "Run the tests");
    assert_queued(&other);
}

/// What a message says only its sender can put right.
#[test]
fn a_message_its_client_would_never_take_goes_back_to_its_sender() {
    let mut world = World::new(Preferences {
        enabled: true,
        as_user: true,
        ..every_message_asks()
    });
    let sent = world.send(("codex", CODEX), CLAUDE, "/clear");
    assert_eq!(sent["delivered"], false, "{sent}");
    assert_eq!(sent["waitsForUser"], Value::Null, "{sent}");
    assert!(world.shown().is_empty());
    let flown = world.last_flight();
    assert!(flown.falls && flown.held.is_none());
}

/// A reply that waits for the person is a reply: the session that wrote it
/// is not asked for it again.
#[test]
fn a_held_reply_settles_the_message_it_answers() {
    let mut world = World::on();
    let asked = world.send(("claude", QUIET), CODEX, "Which version?");
    let asked = asked["id"].as_str().unwrap().to_owned();
    let words = world.codex.0.lock().unwrap()[0].text.clone();
    world.transcripts.prompt(CODEX, "x1", &words);
    let reply = world.call(
        Some(("codex", CODEX)),
        "reply_message",
        json!({"reply_to":asked,"text":"v2"}),
    );
    waits(&reply, "/reload-plugins");
    let id = reply["id"].as_str().unwrap();
    assert_eq!(world.replied_by(&asked).as_deref(), Some(id));
    world.transcripts.reply(CODEX, "x1", "Told them.");
    world.live(
        CODEX,
        json!({"turnId":"x1","turnStartedAt":at(SENT + SECOND),"endedAt":at(SENT + 4 * SECOND)}),
    );
    for seconds in [5, 65, 70] {
        world.maintain(SENT + seconds * SECOND);
    }
    assert!(follow_up_of(&mut world, &asked).is_empty());
}

#[test]
fn only_harness_is_offered_a_steer_and_it_goes_in_labelled_once() {
    let mut world = World::new(Preferences {
        enabled: true,
        as_user: true,
        ..every_message_asks()
    });
    running_harness(&mut world, "7");
    world.snapshot["settings"]["deepseekMessages"] = json!(false);
    let sent = world.send(("codex", CODEX), HARNESS, "Stop: it is v2");
    waits(&sent, DEEPSEEK_MESSAGES_OFF);
    let id = sent["id"].as_str().unwrap().to_owned();
    assert_eq!(world.shown()[0]["actions"], json!(["open", "cancel"]));
    world.snapshot["settings"]["deepseekMessages"] = json!(true);
    assert_eq!(
        world.shown()[0]["actions"],
        json!(["steer", "queue", "newSession", "open", "cancel"])
    );
    let plugin = plugin_answers(&world, json!({"startedAt":2,"steeredInto":"7"}));
    world.act(&id, "steer", SENT).unwrap();
    let left = plugin.join().unwrap();
    // Another agent's words never read as the user's in a turn.
    let words = left["text"].as_str().unwrap();
    assert!(words.starts_with("[Agent HUD"), "{words}");
    assert!(words.contains("into your current turn"), "{words}");
    assert!(world.shown().is_empty());
    assert!(world.act(&id, "steer", SENT).is_err());
    assert!(world.act(&id, "queue", SENT).is_err());
    let left = std::fs::read_dir(world.harness_channel.join(format!("prompts/{HARNESS_OWN}")));
    assert_eq!(left.unwrap().count(), 1);
}

/// The turn ended before the person's steer reached it: nothing went in, so
/// it waits again, and then goes in as it was written.
#[test]
fn a_steer_that_found_no_turn_waits_again() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    world.snapshot["settings"]["deepseekMessages"] = json!(false);
    let sent = world.send(("codex", CODEX), HARNESS, "Stop: it is v2");
    let id = sent["id"].as_str().unwrap().to_owned();
    world.snapshot["settings"]["deepseekMessages"] = json!(true);
    let plugin = plugin_answers(&world, json!({"refused":delivery::NO_TURN_TO_STEER}));
    world.act(&id, "steer", SENT).unwrap();
    plugin.join().unwrap();
    assert_eq!(world.stage(&id), Some(Stage::Parked));
    assert_eq!(world.shown()[0]["code"], "noTurn");
    world.act(&id, "queue", SENT).unwrap();
    let queued = world.harness_prompt(&format!("{id}-2"));
    let left: Value = serde_json::from_slice(&std::fs::read(queued).unwrap()).unwrap();
    assert!(left["mode"].is_null(), "{left}");
    let words = left["text"].as_str().unwrap();
    assert!(!words.contains("into your current turn"), "{words}");
}

/// A click passes no rule: what is closed to agents stays closed.
#[test]
fn a_closed_client_offers_only_cancel() {
    let mut world = World::on();
    world.antigravity();
    let sent = world.send(("claude", CLAUDE), ANTIGRAVITY, "Plan it");
    let id = sent["id"].as_str().unwrap().to_owned();
    assert_eq!(world.shown()[0]["actions"], json!(["open", "cancel"]));
    for action in ["queue", "steer", "dismiss"] {
        assert!(world.act(&id, action, SENT).is_err(), "{action}");
    }
    let receipt = world
        .clients
        .receipt(Provider::Antigravity, ANTIGRAVITY, &id);
    assert!(receipt.unwrap().is_none(), "no client was asked");
}

/// Ten clicks make one turn, and what the sender does in it counts on.
#[test]
fn a_sender_is_told_once_what_the_person_decided() {
    let mut world = World::new(Preferences {
        enabled: true,
        limit: Some(5),
        ..every_message_asks()
    });
    let ids = ["One", "Two"].map(|text| {
        let sent = world.send(("claude", CLAUDE), QUIET, text);
        sent["id"].as_str().unwrap().to_owned()
    });
    world.act(&ids[0], "cancel", SENT).unwrap();
    world.act(&ids[1], "cancel", SENT + 8 * SECOND).unwrap();
    world.maintain(SENT + 12 * SECOND);
    assert!(world.notices(CLAUDE).is_empty(), "the person is still busy");
    world.restarts();
    world.maintain(SENT + 18 * SECOND);
    world.maintain(SENT + 30 * SECOND);
    let notices = world.notices(CLAUDE);
    assert_eq!(notices.len(), 1, "{notices:?}");
    let words = world.claude_words(CLAUDE, &notices[0].id);
    for id in &ids {
        assert!(words.contains(&format!("{id} to Claude Code: cancelled")));
    }
    assert!(!words.contains("reply_to"), "{words}");
    // It is in no one's list, and never waits for the person itself.
    let list = world.call(
        Some(("claude", CLAUDE)),
        "list_messages",
        json!({"direction":"sent"}),
    );
    assert_eq!(list["count"], 2, "{list}");
    assert_eq!(list["messages"][0]["state"], "cancelled");
    // A cancelled one says why.
    assert_eq!(
        list["messages"][0]["reason"],
        "The user cancelled it in Agent HUD, so it was not delivered.",
        "{list}"
    );
    assert!(world.messaging.held.rows().is_empty());
    // Nothing else waits, but the look goes on until it reads that the
    // notice was taken: it does not stay queued in the record.
    let notice = &notices[0].id;
    assert_eq!(
        world.messaging.journal.find(notice).unwrap().state,
        "queued"
    );
    assert!(
        world.messaging.waiting(),
        "the notice's delivery is still to read"
    );
    // The turn it began is no word of the person's: the next pass is 2.
    world.plugin_began(CLAUDE, notice);
    world.maintain(SENT + 35 * SECOND);
    assert_eq!(
        world.messaging.journal.find(notice).unwrap().state,
        "started"
    );
    assert!(!world.messaging.waiting(), "nothing is left to read");
    world.transcripts.prompt(CLAUDE, "c1", &words);
    let next = world.send(("claude", CLAUDE), CODEX, "Then you do it");
    assert_eq!(next["pass"], 2, "{next}");
}

/// What its own call is told stays what it was told, and lists say who has
/// the message.
#[test]
fn a_held_message_is_found_by_its_call_and_listed() {
    let mut world = World::on();
    let query = world.transcripts.query();
    let host = Host {
        snapshot: &world.snapshot,
        query: &query,
        conversations: None,
    };
    let call = json!({"name":"send_message","call":"call-1","caller":{"client":"codex","sessionId":CODEX},"arguments":{"to":QUIET,"text":"Hi"}});
    let first = world.messaging.call(&call, &host, SENT).unwrap();
    waits(&first, "/reload-plugins");
    let found = json!({"name":"call_result","call":"call-1"});
    let found = world.messaging.call(&found, &host, SENT).unwrap();
    assert_eq!(found["result"], first);
    assert_eq!(world.messaging.call(&call, &host, SENT).unwrap(), first);
    drop(query);
    let list = world.call(
        Some(("codex", CODEX)),
        "list_messages",
        json!({"direction":"sent"}),
    );
    assert_eq!(list["messages"][0]["state"], "held");
    assert_eq!(list["messages"][0]["waitsForUser"], true);
}

/// Past the most that are kept, a message is refused as it always was.
#[test]
fn past_the_most_kept_a_message_is_refused() {
    let mut world = World::on();
    for number in 0..100 {
        let sent = world.send(("codex", CODEX), QUIET, &format!("Message {number}"));
        waits(&sent, "/reload-plugins");
    }
    let sent = world.send(("codex", CODEX), QUIET, "One more");
    assert_eq!(sent["delivered"], false);
    assert_eq!(sent["waitsForUser"], Value::Null, "{sent}");
    assert!(!sent["reason"].as_str().unwrap().contains("waits in"));
    assert!(world.last_flight().falls);
    // One its client cannot take says why as well.
    let steer = json!({"to":CODEX,"text":"Stop","delivery":"steer"});
    let sent = world.call(Some(("claude", CLAUDE)), "send_message", steer);
    assert_eq!(sent["state"], "refused", "{sent}");
    let reason = sent["reason"].as_str().unwrap();
    assert!(
        reason.contains("can only be steered or stopped"),
        "{reason}"
    );
    assert_eq!(world.files(), 100);
}

/// One file that cannot be read does not take the others with it.
#[test]
fn an_unreadable_file_leaves_the_other_messages() {
    let mut world = World::on();
    waits(&world.send(("codex", CODEX), QUIET, "Hi"), "/reload");
    let folder = world.fixture.root.join("data/messaging/held");
    std::fs::write(folder.join("m-broken.json"), "{").unwrap();
    world.restarts();
    assert_eq!(world.shown().len(), 1);
}

impl World {
    /// Agent HUD again, with Antigravity open to agents.
    fn restarts_with_antigravity(&mut self) {
        (self.clients, self.messaging) = World::run(
            &self.fixture,
            (false, &[], Access::OPEN, None),
            &self.codex,
            (&self.followed, &self.flights),
        );
    }
    /// What the person may do with the first message shown.
    fn first_actions(&mut self) -> Vec<String> {
        let shown = self.shown();
        let actions = shown[0]["actions"].as_array().unwrap();
        actions
            .iter()
            .map(|a| a.as_str().unwrap().to_owned())
            .collect()
    }
}

/// Antigravity refused: kept for the person, offered again by today's rules.
fn refused_by_antigravity(world: &mut World) -> String {
    world.antigravity();
    let sent = world.send(("claude", CLAUDE), ANTIGRAVITY, "Plan it (lost connection)");
    let id = sent["id"].as_str().unwrap().to_owned();
    assert!(world.first_actions().contains(&"queue".to_owned()));
    id
}

/// Before Open de6cf644 Agent HUD also called a timeout or a lost connection
/// to Antigravity a refusal, though the message may have gone in: a row an
/// older Agent HUD kept on one is never sent again, before a look or after.
#[test]
fn an_antigravity_refusal_an_older_agent_hud_kept_is_never_sent_again() {
    let mut world = World::on_with_antigravity();
    let id = refused_by_antigravity(&mut world);
    let file = world
        .fixture
        .root
        .join(format!("data/messaging/held/{id}.json"));
    let mut row: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(row["rules"], 1);
    row.as_object_mut().unwrap().remove("rules");
    std::fs::write(&file, row.to_string()).unwrap();
    world.restarts_with_antigravity();
    let actions = world.first_actions();
    assert!(
        !actions.iter().any(|a| a == "queue" || a == "steer"),
        "{actions:?}"
    );
    for action in ["queue", "steer"] {
        assert!(world.act(&id, action, SENT).is_err(), "{action}");
    }
    world.maintain(SENT + 5 * SECOND);
    assert_eq!(
        world.first_actions().last().map(String::as_str),
        Some("cancel")
    );
    let message = world.messaging.journal.find(&id).unwrap();
    assert_eq!(message.state, "uncertain");
    assert_eq!(message.code.as_deref(), Some("mayHaveRun"));
    let again = world
        .clients
        .receipt(Provider::Antigravity, ANTIGRAVITY, &format!("{id}-2"));
    assert!(again.unwrap().is_none(), "never sent again");
}

/// One kept by today's rules is offered as before, after a restart too.
#[test]
fn an_antigravity_refusal_kept_by_todays_rules_is_offered_after_a_restart() {
    let mut world = World::on_with_antigravity();
    let id = refused_by_antigravity(&mut world);
    world.restarts_with_antigravity();
    world.maintain(SENT + 5 * SECOND);
    assert!(world.first_actions().contains(&"queue".to_owned()));
    assert_eq!(world.messaging.journal.find(&id).unwrap().state, "held");
}

#[test]
fn an_idle_antigravity_steer_from_an_older_build_offers_queue_without_takeover() {
    let mut world = World::on_with_antigravity();
    let id = refused_by_antigravity(&mut world);
    let path = world
        .fixture
        .root
        .join(format!("data/messaging/held/{id}.json"));
    let mut row: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    row["reason"] = json!("No turn Agent HUD sent runs in this Antigravity CLI session.");
    std::fs::write(&path, row.to_string()).unwrap();
    world.restarts_with_antigravity();
    let shown = world.shown();
    assert_eq!(shown[0]["code"], "noTurn");
    assert!(shown[0]["takeover"].is_null());
    assert!(world.first_actions().iter().any(|a| a == "queue"));
    assert_eq!(world.stage(&id), Some(Stage::Parked));
}

/// A message held because its Claude Code session could not be reached goes
/// in by itself once that session's plugin checks in again, once, and its
/// passes still count from its sender's (Open #239).
#[test]
fn a_message_to_a_session_that_comes_back_goes_in_by_itself() {
    let mut world = World::new(Preferences {
        enabled: true,
        limit: Some(5),
        ..every_message_asks()
    });
    let sent = world.send(("claude", CLAUDE), QUIET, "Take the next task");
    waits(&sent, "not loaded");
    let id = sent["id"].as_str().unwrap().to_owned();
    assert_eq!(world.shown()[0]["code"], "unreachable");
    world.maintain(SENT + 5 * SECOND);
    assert_eq!(world.stage(&id), Some(Stage::Parked), "still away");
    assert!(
        world.messaging.rejoining(SENT + 5 * SECOND),
        "the look goes on for it"
    );

    world.check_in(QUIET);
    world.maintain(SENT + 10 * SECOND);
    let words = world.claude_words(QUIET, &id);
    assert!(words.contains("Take the next task"), "{words}");
    assert!(world.shown().is_empty(), "its session takes it once idle");
    let kept = world.record(&id);
    assert_eq!((&*kept.state, kept.count), ("queued", 1));
    // A second look sends nothing more.
    world.maintain(SENT + 15 * SECOND);
    let folder = world.channel.join(format!("prompts/{QUIET}"));
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 1);
}

#[test]
fn rejoin_uses_the_index_when_a_target_leaves_recent_before_check_in() {
    let mut world = World::on();
    let sent = world.send(("claude", CLAUDE), QUIET, "Resume once");
    let id = sent["id"].as_str().unwrap().to_owned();
    let sessions = world.snapshot["sessions"].as_array_mut().unwrap();
    let at = sessions.iter().position(|row| row["id"] == QUIET).unwrap();
    let row = sessions.remove(at);
    world
        .transcripts
        .sessions
        .lock()
        .unwrap()
        .insert(QUIET.into(), row);
    world.check_in(QUIET);
    world.maintain(SENT + SECOND);
    world.maintain(SENT + 2 * SECOND);
    assert!(world.claude_words(QUIET, &id).contains("Resume once"));
    let folder = world.channel.join(format!("prompts/{QUIET}"));
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 1);
}

#[test]
fn a_message_a_day_old_waits_for_the_person_when_its_session_comes_back() {
    let mut world = World::on();
    let sent = world.send(("claude", CLAUDE), QUIET, "Take the next task");
    let id = sent["id"].as_str().unwrap().to_owned();
    world.check_in(QUIET);
    world.maintain(SENT + 24 * 60 * 60 * SECOND);
    assert_eq!(world.stage(&id), Some(Stage::Parked));
    assert!(!world
        .channel
        .join(format!("prompts/{QUIET}/{id}.json"))
        .exists());
    assert_eq!(
        world.shown()[0]["actions"],
        json!(["queue", "newSession", "open", "cancel"])
    );
}

#[test]
fn a_message_past_the_limit_waits_for_the_person_when_its_session_comes_back() {
    let mut world = World::at_the_limit();
    world.send(("claude", CLAUDE), CODEX, "Review this");
    let words = world.codex.0.lock().unwrap()[0].text.clone();
    world.transcripts.prompt(CODEX, "x1", &words);
    let sent = world.send(("codex", CODEX), QUIET, "Two nits");
    let id = sent["id"].as_str().unwrap().to_owned();
    world.check_in(QUIET);
    world.maintain(SENT + 10 * SECOND);
    assert_eq!(world.stage(&id), Some(Stage::Parked));
    assert!(!world
        .channel
        .join(format!("prompts/{QUIET}/{id}.json"))
        .exists());
}

/// A message to a Claude session nothing runs any more offers to take the
/// session over; once a terminal has it, the row says so and offers none.
#[test]
fn a_message_to_a_session_nothing_runs_offers_a_takeover_until_a_terminal_has_it() {
    let mut world = World::on();
    let sent = world.send(("codex", CODEX), CLAUDE, "Run the tests");
    let id = sent["id"].as_str().unwrap().to_owned();
    world.maintain(SENT + 5 * SECOND);
    std::fs::remove_file(world.channel.join(format!("sessions/{CLAUDE}.json"))).unwrap();
    world.maintain(SENT + 10 * SECOND);
    world.maintain(SENT + 40 * SECOND);
    let shown = &world.shown()[0];
    assert_eq!(shown["id"], json!(id));
    assert_eq!(
        shown["takeover"],
        json!({"state": "free", "takes": true, "runsThere": true})
    );
    assert_eq!(shown["actions"][0], json!("takeOver"));
    // The host takes it, through its one entry to that.
    let HeldStep::Take(session) = world.click(&id, "takeOver", SENT + 41 * SECOND).unwrap() else {
        panic!("the session is to be taken over");
    };
    assert_eq!(session.session_id, CLAUDE);

    // Claude Code runs it in a terminal again: this process stands in.
    let registry = world.fixture.home().join(".claude/sessions/1.json");
    agent_hud_platform::delivery::atomic_json(
        &registry,
        &json!({"pid": std::process::id(), "sessionId": CLAUDE, "kind": "interactive", "entrypoint": "cli"}),
    )
    .unwrap();
    let shown = &world.shown()[0];
    assert_eq!(shown["takeover"]["holder"], json!("claudeTerminal"));
    assert!(!shown["actions"]
        .as_array()
        .unwrap()
        .contains(&json!("takeOver")));
}

#[test]
fn parked_steer_can_be_queued_after_the_session_leaves_recent() {
    let mut world = World::on_with_antigravity();
    let id = refused_by_antigravity(&mut world);
    let sessions = world.snapshot["sessions"].as_array_mut().unwrap();
    let at = sessions
        .iter()
        .position(|row| row["id"] == ANTIGRAVITY)
        .unwrap();
    let row = sessions.remove(at);
    world
        .transcripts
        .sessions
        .lock()
        .unwrap()
        .insert(ANTIGRAVITY.into(), row);
    let shown = world.shown();
    assert!(shown[0]["takeover"].is_null());
    assert!(world.first_actions().contains(&"queue".to_owned()));
    world.act(&id, "queue", SENT + SECOND).unwrap();
    assert_eq!(world.messaging.held.get(&id).unwrap().tries, 2);
}

#[test]
fn new_session_redirect_keeps_one_message_and_starts_only_once() {
    let mut world = World::at_the_limit();
    let id = world.past_the_limit("Original request");
    world.act(&id, "newSession", SENT + SECOND).unwrap();
    assert!(world.shown().is_empty());
    assert_eq!(world.record(&id).to.session_id, STARTED);
    assert_eq!(world.record(&id).count, 1);
    assert!(world.click(&id, "newSession", SENT + 2 * SECOND).is_err());
    let calls = world.fixture.fake.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].iter().any(|a| a.contains("Original request")));
}

#[test]
fn interrupted_start_never_replays_and_cancel_does_not_claim_non_delivery() {
    let mut world = World::at_the_limit();
    let id = world.past_the_limit("Original request");
    let HeldStep::Deliver(_) = world.click(&id, "newSession", SENT).unwrap() else {
        panic!()
    };
    assert!(world.click(&id, "queue", SENT).is_err());
    world.restarts();
    assert_eq!(world.shown()[0]["actions"], json!(["open", "cancel"]));
    world.act(&id, "cancel", SENT + SECOND).unwrap();
    assert_eq!(world.record(&id).state, "uncertain");
}

#[test]
fn explicit_wait_for_an_old_session_survives_restart_and_sends_once() {
    let mut world = World::on();
    let sent = world.send(("claude", CLAUDE), QUIET, "Waiting for the original");
    let id = sent["id"].as_str().unwrap().to_owned();
    let now = SENT + 26 * 3600 * SECOND;
    world.act(&id, "queue", now).unwrap();
    assert_eq!(world.shown()[0]["code"], "waiting");
    world.restarts();
    assert!(world.messaging.rejoining(now));
    world.check_in(QUIET);
    assert!(world.click(&id, "queue", now).is_err());
    world.maintain(now + SECOND);
    world.maintain(now + 2 * SECOND);
    assert!(world
        .claude_words(QUIET, &id)
        .contains("Waiting for the original"));
    assert_eq!(
        std::fs::read_dir(world.channel.join(format!("prompts/{QUIET}")))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn cancelling_an_explicit_wait_stops_rejoin() {
    let mut world = World::on();
    let sent = world.send(("claude", CLAUDE), QUIET, "Do not deliver");
    let id = sent["id"].as_str().unwrap();
    world.act(id, "queue", SENT).unwrap();
    world.act(id, "cancel", SENT + SECOND).unwrap();
    world.check_in(QUIET);
    world.maintain(SENT + 2 * SECOND);
    assert_eq!(world.record(id).state, "cancelled");
    assert!(!world.messaging.rejoining(SENT + 2 * SECOND));
}

#[test]
fn redirect_from_an_unoffered_sender_folder_uses_the_clients_task_directory() {
    let mut world = World::at_the_limit();
    let id = world.past_the_limit("Original request");
    let other = world.fixture.home().join("sender-only");
    std::fs::create_dir_all(&other).unwrap();
    let sender = world.snapshot["sessions"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|s| s["id"] == CODEX)
        .unwrap();
    sender["cwd"] = json!(other);
    world.act(&id, "newSession", SENT + SECOND).unwrap();
    assert_eq!(world.record(&id).to.session_id, STARTED);
    assert_eq!(world.fixture.fake.calls.lock().unwrap().len(), 1);
}

// #334: the worker remains busy while the coordinator ends its turn.
#[test]
fn opencode_expiry_notifies_the_sender_once_without_resending() {
    let mut world = World::on();
    let worker = "opencode:ses_worker";
    let coordinator = "opencode:ses_coordinator";
    for session in [worker, coordinator] {
        world.snapshot["sessions"].as_array_mut().unwrap().push(json!(
            {"id":session,"source":"opencode","title":session,"cwd":"/p","state":"running","parentId":null,"updatedAt":"2026-10-22T01:00:00Z","liveFacts":{}}
        ));
    }
    let sent = world.send(("opencode", "ses_coordinator"), worker, "Status?");
    world.state(coordinator, "idle");
    assert_eq!(sent["state"], "queued", "{sent}");
    let id = sent["id"].as_str().unwrap();
    let file = world.fixture.root.join(format!(
        "client-receipts/hook-channel/prompts/opencode--ses_worker/{id}.json"
    ));
    World::expire_prompt(file);
    let later = SENT + 3_600_000;
    world.maintain(later);
    assert_eq!(world.stage(id), Some(Stage::Parked));
    world.restarts();
    world.maintain(later + 10 * SECOND);
    world.maintain(later + 30 * SECOND);
    let notices = world.notices(coordinator);
    assert_eq!(notices.len(), 1);
    let (notice_id, words) = world
        .hooks()
        .take_next("opencode--ses_coordinator", SystemTime::now())
        .unwrap()
        .unwrap();
    assert_eq!(notice_id, notices[0].id);
    assert!(
        words.contains(&format!("{id} to OpenCode: not delivered")),
        "{words}"
    );
    assert_eq!(world.stage(id), Some(Stage::Parked));
    assert!(!notices[0].asked);
}

#[test]
fn a_running_turn_with_no_reply_reminds_the_sender_once_across_restarts() {
    let mut world = World::on();
    world.check_in(QUIET);
    let sent = world.send(("claude", CLAUDE), QUIET, "Check this");
    let id = sent["id"].as_str().unwrap();
    world.plugin_began(QUIET, id);
    world.state(QUIET, "running");
    let due = SENT + 3_600_000;
    world.maintain(due - 1);
    assert!(world.notices(CLAUDE).is_empty());
    world.maintain(due);
    world.restarts();
    world.maintain(due + 10 * SECOND);
    world.restarts();
    world.maintain(due + 30 * SECOND);
    world.maintain(due + 45 * SECOND);
    let notices = world.notices(CLAUDE);
    assert_eq!(notices.len(), 1);
    let words = world.claude_words(CLAUDE, &notices[0].id);
    assert!(
        words.contains(&format!("{id} to Claude Code: no reply received")),
        "{words}"
    );
    assert!(!notices[0].asked);
    assert!(world
        .messaging
        .journal
        .find(id)
        .unwrap()
        .replied_by
        .is_none());
}

#[test]
fn a_reply_during_notice_batching_cancels_the_reminder() {
    let (mut world, id, sent) = ended_without_reply();
    world.maintain(sent + 5_000);
    world.maintain(sent + 65_000);
    let due = sent + 3_600_000;
    world.maintain(due);
    world.messaging.journal.settle(&id, "late");
    world.maintain(due + 10 * SECOND);
    assert!(world.notices(CLAUDE).is_empty());
    assert!(!world.messaging.waiting());
}

// Test the real host authorization/dispatch gate using the real messaging
// service and its local queue, independently of the desktop UI.
#[path = "../../../host/src/tools/coordinator_grant.rs"]
mod coordinator_grant;

fn coordinator_operation(world: &mut World, operation: &Value) -> Value {
    let query = world.transcripts.query();
    let host = Host {
        snapshot: &world.snapshot,
        query: &query,
        conversations: None,
    };
    world.messaging.call(operation, &host, SENT).unwrap()
}

#[test]
fn coordinator_active_revoked_expired_and_replaced_queue() {
    use coordinator_grant::{CoordinatorGrants, Grant};
    use std::time::Instant;
    for scenario in ["active", "revoked", "expired", "replaced"] {
        let mut world = World::on();
        let worker = CLAUDE;
        let now = Instant::now();
        let grant = Grant::issue(
            "Test coordinator",
            vec![("claude".into(), worker.into())],
            now,
        )
        .unwrap();
        let token = grant.token().to_owned();
        let caller = grant.session_id().to_owned();
        let grants = CoordinatorGrants(Mutex::new(Some(grant)));
        let send = json!({"token":token,"name":"send_message","arguments":{
            "to":worker,"text":"Review queued work","request_id":"4f317254-c633-47f9-a79b-9bbe5738d65a"
        }});
        let snapshot = world.snapshot.clone();
        let result = grants
            .dispatch(
                &send,
                &snapshot,
                || now,
                |operation| Ok(coordinator_operation(&mut world, operation)),
            )
            .unwrap();
        assert_eq!(result["delivered"], true, "{scenario}: {result}");
        let id = result["id"].as_str().unwrap();
        let lookup = json!({"token":token,"name":"get_replies","arguments":{"id":id}});
        let later = if scenario == "expired" {
            now + Duration::from_secs(1801)
        } else {
            now
        };
        if scenario == "revoked" {
            *grants.0.lock().unwrap() = None;
        } else if scenario == "expired" {
            assert_eq!(grants.expire(later).as_deref(), Some(caller.as_str()));
        } else if scenario == "replaced" {
            *grants.0.lock().unwrap() = Some(
                Grant::issue(
                    "Test coordinator",
                    vec![("claude".into(), worker.into())],
                    later,
                )
                .unwrap(),
            );
        }
        let queue = ClaudeChannel::new(world.channel.clone());
        if scenario == "active" {
            let (taken, words) = queue.take_next(worker, SystemTime::now()).unwrap().unwrap();
            assert_eq!(taken, id);
            assert!(words.contains("Review queued work"));
            let reply = world.raw(
                Some(("claude", worker)),
                "send_message",
                json!({"reply_to":id,"text":"Review complete"}),
            );
            assert_eq!(reply["delivered"], true, "{reply}");
            let picked = grants
                .dispatch(
                    &lookup,
                    &snapshot,
                    || now,
                    |operation| Ok(coordinator_operation(&mut world, operation)),
                )
                .unwrap();
            assert_eq!(
                picked["messages"][0]["replies"][0]["text"],
                "Review complete"
            );
        } else {
            assert!(grants
                .dispatch(
                    &lookup,
                    &snapshot,
                    || later,
                    |_| panic!("unauthorized reply dispatch")
                )
                .is_err());
            assert!(grants
                .dispatch(
                    &send,
                    &snapshot,
                    || later,
                    |_| panic!("unauthorized send dispatch")
                )
                .is_err());
            let plan = world
                .messaging
                .plan_coordinator_withdrawal(&caller, &snapshot);
            plan.withdraw(&world.clients);
            let result = world
                .messaging
                .finish_coordinator_withdrawal(&plan, &snapshot);
            assert_eq!(result["withdrawn"], 1, "{scenario}: {result}");
            assert_eq!(result["mayStillRun"], 0);
            assert!(
                queue
                    .take_next(worker, SystemTime::now())
                    .unwrap()
                    .is_none(),
                "{scenario}"
            );
            assert_eq!(world.record(id).state, "cancelled");
        }
        let replacement = Grant::issue(
            "Test coordinator",
            vec![("claude".into(), worker.into())],
            later,
        )
        .unwrap();
        assert_ne!(replacement.session_id(), caller);
        let replacement_req =
            json!({"token":replacement.token(),"name":"get_replies","arguments":{"id":id}});
        *grants.0.lock().unwrap() = Some(replacement);
        let operation = grants
            .dispatch(
                &replacement_req,
                &snapshot,
                || later,
                |operation| Ok(coordinator_operation(&mut world, operation)),
            )
            .unwrap();
        assert_eq!(operation["messages"], json!([]));
    }
}

#[test]
fn coordinator_does_not_release_grant_gate_during_dispatch_or_leak_expired_read() {
    use coordinator_grant::{CoordinatorGrants, Grant};
    use std::cell::Cell;
    use std::time::Instant;
    let now = Instant::now();
    let grant = Grant::issue(
        "Test coordinator",
        vec![("claude".into(), CLAUDE.into())],
        now,
    )
    .unwrap();
    let token = grant.token().to_owned();
    let grants = CoordinatorGrants(Mutex::new(Some(grant)));
    let snapshot = World::on().snapshot;
    let clock = Cell::new(now);
    let request = json!({"token":token,"name":"get_replies","arguments":{"id":"m-reply"}});
    let result = grants.dispatch(
        &request,
        &snapshot,
        || clock.get(),
        |_| {
            assert!(matches!(
                grants.0.try_lock(),
                Err(std::sync::TryLockError::WouldBlock)
            ));
            clock.set(now + Duration::from_secs(1801));
            Ok(json!({"messages":["private reply"]}))
        },
    );
    assert!(result.is_err());
    assert!(grants.expire(clock.get()).is_some());
    assert!(grants
        .dispatch(
            &request,
            &snapshot,
            || clock.get(),
            |_| panic!("expired dispatch")
        )
        .is_err());
}

#[test]
fn coordinator_revocation_does_not_claim_client_owned_queue_was_cancelled() {
    use coordinator_grant::{CoordinatorGrants, Grant};
    use std::time::Instant;
    let mut world = World::on();
    let now = Instant::now();
    let grant = Grant::issue(
        "Test coordinator",
        vec![("codex".into(), CODEX.into())],
        now,
    )
    .unwrap();
    let token = grant.token().to_owned();
    let caller = grant.session_id().to_owned();
    let grants = CoordinatorGrants(Mutex::new(Some(grant)));
    let snapshot = world.snapshot.clone();
    let send = json!({"token":token,"name":"send_message","arguments":{
        "to":CODEX,"text":"Review queued work","request_id":"4f317254-c633-47f9-a79b-9bbe5738d65a"
    }});
    let delivered = grants
        .dispatch(
            &send,
            &snapshot,
            || now,
            |operation| Ok(coordinator_operation(&mut world, operation)),
        )
        .unwrap();
    let id = delivered["id"].as_str().unwrap();
    assert_eq!(delivered["delivered"], true, "{delivered}");
    assert_eq!(world.record(id).state, "queued");
    let ordinary = world.send(("codex", CODEX), CLAUDE, "Unrelated request");
    let ordinary_id = ordinary["id"].as_str().unwrap();
    let ordinary_state = world.record(ordinary_id).state;
    *grants.0.lock().unwrap() = None;
    let plan = world
        .messaging
        .plan_coordinator_withdrawal(&caller, &snapshot);
    plan.withdraw(&world.clients);
    let result = world
        .messaging
        .finish_coordinator_withdrawal(&plan, &snapshot);
    assert_eq!(result, json!({"withdrawn":0,"mayStillRun":1}));
    assert_ne!(world.record(id).state, "cancelled");
    assert_eq!(world.record(ordinary_id).state, ordinary_state);
    assert_eq!(world.codex.0.lock().unwrap().len(), 1);
    let lookup = json!({"token":token,"name":"get_replies","arguments":{"id":id}});
    assert!(grants
        .dispatch(
            &lookup,
            &snapshot,
            || now,
            |_| panic!("revoked reply dispatch")
        )
        .is_err());
}
