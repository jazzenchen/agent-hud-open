//! Steering into a Claude Code session's turn in progress, through Agent
//! HUD's plugin in it. Claude Code takes the words in after the tool calls
//! under way, so the plugin first says that it has them, and only later
//! which turn they went into.
use super::steer::answers_in;
use super::*;

/// The turn `QUIET` runs in these tests, by its prompt's id, as Claude
/// Code's log and hooks name it.
const TURN: &str = "85863a67-2a9e-48d9-9ee7-c1d9126f703e";
/// When `World::call` sends.
const SENT: i64 = 1_792_600_000_000;
const SECOND: i64 = 1_000;

impl World {
    /// `QUIET` runs a turn that began before the test's clock, under a
    /// plugin that takes a steer where `steers`, as the snapshot shows.
    fn claude_runs(&mut self, steers: bool) {
        let check_in = match steers {
            true => json!({"at":1,"channelVersion":2,"steers":true}),
            false => json!({"at":1,"channelVersion":3}),
        };
        let folder = self.channel.join("sessions");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("{QUIET}.json")), check_in.to_string()).unwrap();
        self.state(QUIET, "running");
        self.live(
            QUIET,
            json!({"turnId":TURN,"turnStartedAt":"2026-10-01T00:00:00Z","endedAt":null}),
        );
    }
    /// What the plugin answers the next steer left for `QUIET`.
    fn claude_answers(&self, answer: Value) -> std::thread::JoinHandle<Value> {
        answers_in(self.channel.join(format!("prompts/{QUIET}")), answer)
    }
    /// The plugin writes back for the message `id` in `QUIET`.
    fn claude_says(&self, id: &Value, what: Value) {
        let id = id.as_str().unwrap();
        let file = self.channel.join(format!("prompts/{QUIET}/{id}.json"));
        std::fs::write(file, what.to_string()).unwrap();
    }
    fn journaled(&self, id: &Value) -> Message {
        self.messaging
            .journal
            .find(id.as_str().unwrap())
            .unwrap()
            .clone()
    }
    /// A steer from Codex that Claude Code has and did not take in yet.
    fn steer_handed_over(&mut self) -> (Value, Value) {
        let plugin = self.claude_answers(json!({"queuedAt":2,"steering":TURN}));
        let sent = self.call(
            Some(("codex", CODEX)),
            "send_message",
            json!({"to":QUIET,"text":"Stop: the API is v2 now, not v1.","delivery":"steer"}),
        );
        (sent, plugin.join().unwrap())
    }
}

#[test]
fn list_sessions_says_which_claude_sessions_can_be_steered() {
    let mut world = World::on();
    world.check_in(QUIET);
    assert_eq!(listed(&mut world, QUIET)["steerable"], false, "idle");
    world.claude_runs(false);
    let older = listed(&mut world, QUIET);
    assert_eq!(older["reachable"], true, "{older}");
    assert_eq!(older["steerable"], false, "an older plugin: {older}");
    world.claude_runs(true);
    assert_eq!(listed(&mut world, QUIET)["steerable"], true);
    world.state(QUIET, "waiting");
    assert_eq!(listed(&mut world, QUIET)["steerable"], false, "it waits");
    world.state(QUIET, "running");
    world.snapshot["settings"]["claudeMessages"] = json!(false);
    assert_eq!(
        listed(&mut world, QUIET)["steerable"],
        false,
        "switched off"
    );
}

/// Handed over, it is delivered as far as its sender goes; the turn it went
/// into is known once Claude Code took it in, and its answer is read there.
#[test]
fn a_steer_goes_into_the_claude_turn_in_progress_and_its_answer_is_read_from_it() {
    let mut world = World::on();
    world.claude_runs(true);
    world
        .transcripts
        .prompt(QUIET, TURN, "Build the client against API v1");
    let (sent, left) = world.steer_handed_over();
    assert_eq!(sent["delivered"], true, "{sent}");
    assert_eq!(left["mode"], "steer");
    assert_eq!(left["asUser"], false, "an agent's words keep their label");
    let words = left["text"].as_str().unwrap().to_owned();
    let label = words.lines().next().unwrap();
    assert!(label.starts_with("[Agent HUD · from Codex"), "{label}");
    assert!(label.ends_with("· into your current turn]"), "{label}");
    assert_eq!(
        world.journaled(&sent["id"]).steered_into,
        None,
        "not in it yet"
    );
    // The tool call under way ended.
    world.claude_says(
        &sent["id"],
        json!({"takenAt":1,"startedAt":3,"steeredInto":TURN}),
    );
    world.transcripts.steered(QUIET, TURN, &words);
    world.transcripts.reply(QUIET, TURN, "Switched to v2");
    world.maintain(SENT + 5 * SECOND);
    assert_eq!(world.read(&sent["id"])["state"], "started");
    assert_eq!(
        world.journaled(&sent["id"]).steered_into.as_deref(),
        Some(TURN),
        "the turn it went into is known now"
    );
    world.live(
        QUIET,
        json!({"turnId":TURN,"turnStartedAt":"2026-10-01T00:00:00Z","endedAt":"2026-10-22T01:03:00Z"}),
    );
    let done = world.read(&sent["id"]);
    assert_eq!(done["state"], "done", "{done}");
    assert_eq!(done["answer"], "Switched to v2");
}

/// The person stopped the turn before its next step: Claude Code dropped the
/// words, so they wait for the person, and are lost to nobody.
#[test]
fn a_steer_claude_code_dropped_waits_for_the_person() {
    let mut world = World::on();
    world.claude_runs(true);
    let (sent, _) = world.steer_handed_over();
    world.maintain(SENT + 5 * SECOND);
    world.claude_says(
        &sent["id"],
        json!({"takenAt":1,"refused":"the prompt was removed from the queue before it ran"}),
    );
    world.state(QUIET, "idle");
    world.maintain(SENT + 10 * SECOND);
    world.maintain(SENT + 15 * SECOND);
    let kept = world.journaled(&sent["id"]);
    assert_eq!(kept.state, "held", "{kept:?}");
    let left = std::fs::read_dir(world.channel.join(format!("prompts/{QUIET}")))
        .unwrap()
        .count();
    assert_eq!(left, 1, "and nothing was sent again by itself");
}

#[test]
fn a_steer_to_a_claude_session_on_an_older_plugin_is_refused() {
    let mut world = World::on();
    world.claude_runs(false);
    let sent = world.call(
        Some(("codex", CODEX)),
        "send_message",
        json!({"to":QUIET,"text":"Stop.","delivery":"steer"}),
    );
    assert_eq!(sent["state"], "refused", "{sent}");
    let why = sent["reason"].as_str().unwrap();
    assert!(why.contains("/reload-plugins"), "{why}");
    let prompts = world.channel.join(format!("prompts/{QUIET}"));
    assert!(!prompts.exists(), "nothing was left");
}

/// A Claude Code session still in the turn that sent a message takes the
/// reply into that turn; one whose plugin takes no steer has it queued, as
/// every Claude Code session did before.
#[test]
fn a_reply_goes_into_the_claude_turn_that_waits_for_it_or_is_queued() {
    for steers in [true, false] {
        let mut world = World::on();
        world.claude_runs(steers);
        let asked = world.send(("claude", QUIET), CODEX, "Review the parser");
        assert_eq!(asked["state"], "queued", "{asked}");
        let plugin =
            steers.then(|| world.claude_answers(json!({"startedAt":2,"steeredInto":TURN})));
        let reply = world.call(
            Some(("codex", CODEX)),
            "send_message",
            json!({"text":"Looks fine","reply_to":asked["id"]}),
        );
        let expected = if steers { "steered" } else { "queued" };
        assert_eq!(reply["state"], expected, "{reply}");
        let replied = world.journaled(&asked["id"]).replied_by;
        assert_eq!(replied.as_deref(), reply["id"].as_str());
        let Some(plugin) = plugin else {
            let id = reply["id"].as_str().unwrap();
            let file = world.channel.join(format!("prompts/{QUIET}/{id}.json"));
            let left: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
            assert!(left["mode"].is_null(), "{left}");
            continue;
        };
        let left = plugin.join().unwrap();
        assert!(left["text"].as_str().unwrap().contains("Looks fine"));
    }
}
