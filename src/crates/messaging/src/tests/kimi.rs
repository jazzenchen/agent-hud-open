//! Kimi Code CLI driven through Kimi's ACP server: a message to an idle
//! session proven to be its goes in at once, any other waits for the
//! session's stop hook, and start_session starts a session. This tests how
//! the code works, with nothing closed; `closed` tests who may use it.
use super::*;
use agent_hud_platform::acp::fake::{Fake, Offers, Stall};
use agent_hud_platform::claude_plugin::ClaudeChannel;
use agent_hud_platform::delivery::acp::standing::{Event, Hook, Runner};
use std::{sync::mpsc, time::Instant};

mod closed;
mod kap;

const KIMI: &str = "kimi:session_1:main";
const OTHER: &str = "kimi:session_2:main";
/// When the first look comes: `World::send` sends at 1_792_600_000_000.
const LOOK: i64 = 1_792_600_005_000;
const MINUTE: i64 = 60_000;
/// How long a test waits for what another thread does.
const WAIT: Duration = Duration::from_secs(10);

/// A world whose Kimi Code is `fake`, with one idle Kimi session whose
/// hooks reported lately and prove it the command line's; None where Kimi's hooks have no launch here.
fn kimi_world(offers: Offers) -> Option<(World, Arc<Fake>)> {
    agent_hud_platform::hooks::launches_here("kimi").then(|| world_with(offers))
}

/// The same, on any system, with waking and starting Kimi Code open: this
/// is the code behind what Agent HUD has closed to agents.
fn world_with(offers: Offers) -> (World, Arc<Fake>) {
    world_by(offers, Access::OPEN)
}

/// The same, with what `access` closes.
fn world_by(offers: Offers, access: Access) -> (World, Arc<Fake>) {
    let fake = Fake::new(offers);
    let preferences = Preferences {
        enabled: true,
        ..every_message_asks()
    };
    let mut world = World::build_with(preferences, false, &[], access, Some(&fake));
    let project = world.fixture.home().join("project");
    let now = chrono::Utc::now().to_rfc3339();
    world.snapshot["sessions"].as_array_mut().unwrap().push(json!(
        {"id":KIMI,"source":"kimi","title":"Kimi work","cwd":project,"state":"idle","parentId":null,"updatedAt":"2026-10-22T00:58:00Z","liveFacts":{},"hooks":{"at":now,"state":"idle"},"prompted":{"at":1}}
    ));
    for session in [KIMI, OTHER] {
        world.ran(session, Some(Runner::Cli));
    }
    (world, fake)
}

impl World {
    /// Notes a turn of `session`'s, run by `runner`, as its stop hook does.
    fn ran(&self, session: &str, runner: Option<Runner>) {
        let hook = Hook {
            id: None,
            runner,
            process: None,
        };
        let now = chrono::Utc::now().timestamp_millis();
        let data = self.fixture.root.join("client-receipts");
        let ended = Event::Ended(hook);
        agent_hud_platform::hooks::note_turn(&data, ("kimi", session), ended, now).unwrap();
    }
    /// What the session's stop hook takes when a turn of its ends now.
    fn stop_hook_takes(&self) -> Option<String> {
        let channel = self.fixture.root.join("client-receipts/hook-channel");
        let taken = ClaudeChannel::new(channel)
            .take_next("kimi--session_1", std::time::SystemTime::now())
            .unwrap();
        taken.map(|(_, text)| text)
    }
    /// What `list_sessions` says of `session`: whether it can be reached,
    /// and why.
    fn listed(&mut self, session: &str) -> (Value, String) {
        let list = self.call(Some(("claude", CLAUDE)), "list_sessions", json!({}));
        let rows = list["sessions"].as_array().unwrap();
        let row = rows.iter().find(|row| row["id"] == session).unwrap();
        let reason = row["delivery"]["message"].as_str().unwrap().to_owned();
        (
            match row["delivery"]["status"].as_str() {
                Some("available") => json!(true),
                Some("unavailable") => json!(false),
                Some("unknown") => Value::Null,
                _ => panic!("{row}"),
            },
            reason,
        )
    }
    /// What a look at `now` plans.
    fn plan(&mut self, now: i64) -> Vec<Pending> {
        let query = self.transcripts.query();
        let host = Host {
            snapshot: &self.snapshot,
            query: &query,
            conversations: None,
        };
        self.messaging.plan_maintenance(&host, now)
    }
    /// A look at `now` as the host runs it: what it planned is handed over,
    /// and each result comes back once it is there.
    fn look(&mut self, now: i64) -> mpsc::Receiver<(Pending, Delivered)> {
        let planned = self.plan(now);
        let (done, results) = mpsc::channel();
        hand_over(planned, now, Pending::deliver, move |pending, delivered| {
            let _ = done.send((pending, delivered));
        });
        results
    }
    /// Sends `text` to `session` and returns the message's id.
    fn queue(&mut self, session: &str, text: &str) -> String {
        let sent = self.send(("claude", CLAUDE), session, text);
        sent["id"].as_str().unwrap().to_owned()
    }
    fn message(&self, id: &str) -> &Message {
        self.messaging.journal.find(id).unwrap()
    }
}

fn wait_for(fake: &Fake, line: &str) {
    let began = Instant::now();
    while fake.count(line) == 0 {
        assert!(began.elapsed() < WAIT, "{line}: {:?}", fake.log());
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn prompted(fake: &Fake, words: &str) -> bool {
    fake.log()
        .iter()
        .any(|line| line.starts_with("prompt session_1 ") && line.contains(words))
}

#[test]
fn a_message_to_an_idle_kimi_session_goes_in_over_its_acp_server() {
    let Some((mut world, fake)) = kimi_world(Offers::default()) else {
        return;
    };
    let list = world.call(Some(("claude", CLAUDE)), "list_sessions", json!({}));
    let row = list["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == KIMI)
        .unwrap();
    assert_eq!(row["delivery"]["status"], "available", "{row}");
    assert!(row["delivery"]["message"]
        .as_str()
        .unwrap()
        .contains("over ACP"));
    let sent = world.send(("claude", CLAUDE), KIMI, "Look at the tests");
    assert_eq!(
        (sent["delivered"].clone(), sent["state"].clone()),
        (json!(false), json!("queued"))
    );
    world.maintain(1_792_600_005_000);
    let id = sent["id"].as_str().unwrap();
    assert_eq!(world.messaging.journal.find(id).unwrap().state, "started");
    assert_eq!(fake.count("open session_1"), 1, "{:?}", fake.log());
    let began = std::time::Instant::now();
    while !prompted(&fake, "Look at the tests") {
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "{:?}",
            fake.log()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    world.clients.stop();
}

#[test]
fn a_busy_kimi_session_keeps_the_message_for_its_stop_hook() {
    let Some((mut world, fake)) = kimi_world(Offers {
        in_use: true,
        ..Offers::default()
    }) else {
        return;
    };
    let sent = world.send(("claude", CLAUDE), KIMI, "Look at the tests");
    let id = sent["id"].as_str().unwrap().to_owned();
    world.maintain(1_792_600_005_000);
    let message = world.messaging.journal.find(&id).unwrap().clone();
    assert_eq!(message.state, "queued");
    let reason = message.reason.unwrap();
    assert!(
        reason.contains("Kimi Code CLI session was busy"),
        "{reason}"
    );
    assert!(!prompted(&fake, "Look at the tests"));
    world.clients.stop();
}

/// A turn leaves its session busy for a moment, and the next may begin at
/// any time: its message is tried again 10 and 30 seconds after the last
/// try, then 1, 2 and 4 minutes, then every 8, until it no longer waits. A
/// newer one is tried after it.
#[test]
fn a_busy_session_is_tried_again_ever_less_often_until_the_message_expires() {
    let Some((mut world, fake)) = kimi_world(Offers {
        in_use: true,
        ..Offers::default()
    }) else {
        return;
    };
    let id = world.queue(KIMI, "First");
    let newer = world.queue(KIMI, "Second");
    let mut at = LOOK;
    world.maintain(at);
    for (tries, seconds) in [10, 30, 60, 120, 240, 480, 480, 480]
        .into_iter()
        .enumerate()
    {
        world.maintain(at + seconds * 1_000 - 1);
        assert_eq!(fake.count("open session_1"), tries + 1, "{seconds}");
        at += seconds * 1_000;
        world.maintain(at);
        assert_eq!(fake.count("open session_1"), tries + 2, "{seconds}");
        assert_eq!(world.message(&id).state, "queued");
    }
    assert!(world.message(&newer).reason.is_none(), "never tried");
    for message in world.messaging.journal.messages_mut() {
        message.state = "expired".into();
    }
    world.maintain(at + 8 * MINUTE);
    assert_eq!(fake.count("open session_1"), 9);
    world.clients.stop();
}

/// Waiting to be tried again, or behind one that does, is between wakes
/// alone: the stop hook takes the oldest whenever a turn ends.
#[test]
fn no_wait_between_tries_keeps_a_message_from_its_stop_hook() {
    let Some((mut world, fake)) = kimi_world(Offers {
        in_use: true,
        ..Offers::default()
    }) else {
        return;
    };
    let first = world.queue(KIMI, "First");
    let second = world.queue(KIMI, "Second");
    world.maintain(LOOK);
    assert!(world.plan(LOOK + 5_000).is_empty(), "neither is due");
    assert!(world.stop_hook_takes().unwrap().contains("First"));
    // Once it has the first, nothing holds the second back.
    let planned = world.plan(LOOK + 6_000);
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0].message.id, second);
    assert_eq!(world.message(&first).state, "started");
    assert!(world.stop_hook_takes().unwrap().contains("Second"));
    // The wake planned for it finds it gone.
    for pending in planned {
        let delivered = pending.deliver(LOOK);
        world.messaging.finish(pending, delivered).unwrap();
    }
    assert_eq!(world.message(&second).state, "started");
    assert_eq!(fake.count("open session_1"), 1);
    world.clients.stop();
}

/// A session that is another client's, or nobody is known to have, waits
/// for its stop hook as any hook client's does, and the list says so.
#[test]
fn a_session_not_proven_the_command_lines_waits_for_its_stop_hook() {
    for runner in [Some(Runner::Other), None] {
        let Some((mut world, fake)) = kimi_world(Offers::default()) else {
            return;
        };
        assert_eq!(world.listed(KIMI).0, true);
        world.ran(KIMI, runner);
        let (reachable, reason) = world.listed(KIMI);
        assert_eq!(reachable, Value::Null);
        assert!(reason.contains("proven to be Kimi Code CLI's"), "{reason}");
        let id = world.queue(KIMI, "Look at the tests");
        for seconds in [0, 10, 60, 600] {
            assert!(world.plan(LOOK + seconds * 1_000).is_empty());
        }
        assert_eq!(world.message(&id).state, "queued");
        // Nothing takes it now, so the person has it as well.
        let reason = world.message(&id).reason.clone().unwrap();
        assert!(reason.contains("proven to be Kimi Code CLI's"), "{reason}");
        assert!(fake.log().is_empty(), "{:?}", fake.log());
        assert!(world.stop_hook_takes().unwrap().contains("Look at"));
        world.clients.stop();
    }
}

/// What the log says of the prompts is looked at with the hooks' proof.
#[test]
fn a_prompt_nothing_saw_or_the_desktop_app_marked_is_no_proof() {
    let later = chrono::Utc::now().timestamp_millis() + 3_600_000;
    for prompted in [
        json!({"at": later}),
        json!({"at": 1, "desktopAt": later}),
        json!({"at": 5, "desktopAt": 5}),
        json!({"at": null}),
        Value::Null,
    ] {
        let Some((mut world, _fake)) = kimi_world(Offers::default()) else {
            return;
        };
        world.queue(KIMI, "Look at the tests");
        assert_eq!(world.listed(KIMI).0, true);
        let sessions = world.snapshot["sessions"].as_array_mut().unwrap();
        sessions.last_mut().unwrap()["prompted"] = prompted.clone();
        assert_eq!(world.listed(KIMI).0, Value::Null, "{prompted}");
        assert!(world.plan(LOOK).is_empty(), "{prompted}");
        world.clients.stop();
    }
}

/// The list says a message goes in at once only where a wake would be
/// planned for it.
#[test]
fn the_list_offers_an_idle_session_only_where_a_wake_would_open_it() {
    for (key, value) in [
        ("cwd", Value::Null),
        ("cwd", json!("project")),
        ("state", json!("waitingForApproval")),
    ] {
        let Some((mut world, _fake)) = kimi_world(Offers::default()) else {
            return;
        };
        world.queue(KIMI, "Look at the tests");
        let sessions = world.snapshot["sessions"].as_array_mut().unwrap();
        sessions.last_mut().unwrap()[key] = value.clone();
        let (_, reason) = world.listed(KIMI);
        assert!(!reason.contains("over ACP"), "{key} {value}: {reason}");
        assert!(world.plan(LOOK).is_empty(), "{key} {value}");
        world.clients.stop();
    }
}

/// The person goes on in the desktop app once the wake is planned: it was
/// no try, so back in the command line the message still goes over ACP, and
/// what it waited for is still said.
#[test]
fn a_wake_that_finds_its_session_gone_elsewhere_is_no_try() {
    let Some((mut world, fake)) = kimi_world(Offers::default()) else {
        return;
    };
    let id = world.queue(KIMI, "Look at the tests");
    let journal = world.messaging.journal.messages_mut();
    journal.for_each(|message| message.reason = Some("Before".into()));
    let pending = world.plan(LOOK).pop().unwrap();
    world.ran(KIMI, Some(Runner::Other));
    let delivered = pending.deliver(LOOK);
    world.messaging.finish(pending, delivered).unwrap();
    let message = world.message(&id);
    assert_eq!(message.state, "queued");
    assert_eq!(message.reason.as_deref(), Some("Before"));
    assert!(fake.log().is_empty(), "{:?}", fake.log());
    assert!(world.plan(LOOK + 5_000).is_empty());
    world.ran(KIMI, Some(Runner::Cli));
    world.maintain(LOOK + 10_000);
    assert_eq!(world.message(&id).state, "started");
    world.clients.stop();
}

/// The person's own window takes Kimi Code like the other agents that take
/// words at a turn's end and while idle and start a session (owner,
/// 2026-12-06): its stop hook runs where hooks do, and its KAP server
/// wakes and starts everywhere. Agent HUD's rules close none of it to the
/// person.
#[test]
fn the_persons_window_takes_kimi_code_where_its_hooks_run() {
    for access in [Access::BUILT_IN, Access::OPEN] {
        assert!(access.closed("kimi", Use::Starts, By::Here).is_none());
    }
    // Where its stop hook runs: every way its brand names must run here.
    use agent_hud_agents::brand::{by_id, Can};
    let brand = by_id("kimi").unwrap();
    let here = [Can::TurnEnd, Can::Idle, Can::Start]
        .iter()
        .all(|can| brand.can_on(*can, agent_hud_platform::brand::OS));
    let takes = agent_hud_platform::brand::takes_the_persons_words("kimi");
    assert_eq!(takes, Some(here));
}

/// A look while a wake runs reads its message as taken; how often its
/// session was in use is not forgotten for that.
#[test]
fn a_look_during_a_try_does_not_start_the_spacing_over() {
    let Some((mut world, fake)) = kimi_world(Offers {
        in_use: true,
        ..Offers::default()
    }) else {
        return;
    };
    let id = world.queue(KIMI, "Look at the tests");
    world.maintain(LOOK);
    fake.stall("session_1", Stall::Paused);
    let again = LOOK + 10_000;
    let results = world.look(again);
    wait_for(&fake, "stall session_1");
    assert!(world.plan(again + 5_000).is_empty(), "under way already");
    assert_eq!(world.message(&id).state, "taken");
    fake.go_on("session_1");
    let (pending, delivered) = results.recv_timeout(WAIT).unwrap();
    world.messaging.finish(pending, delivered).unwrap();
    assert_eq!(world.message(&id).state, "queued");
    // The second refusal: 30 seconds, not 10.
    assert!(world.plan(again + 30_000 - 1).is_empty());
    assert_eq!(world.plan(again + 30_000).len(), 1);
    world.clients.stop();
}

#[test]
fn a_message_turned_down_for_another_reason_is_tried_once() {
    let Some((mut world, fake)) = kimi_world(Offers {
        silent: true,
        ..Offers::default()
    }) else {
        return;
    };
    let id = world.queue(KIMI, "Look at the tests");
    world.maintain(LOOK);
    let message = world.message(&id);
    assert_eq!(message.state, "queued");
    let reason = message.reason.as_deref().unwrap();
    assert!(reason.contains("helper stopped"), "{reason}");
    for minutes in [1, 8, 60] {
        assert!(world.plan(LOOK + minutes * MINUTE).is_empty());
    }
    assert_eq!(fake.count("launch"), 1);
    world.clients.stop();
}

/// The helper died with the message: it may have gone in, so the message
/// says so and is never sent again, by a wake or by the stop hook.
#[test]
fn a_message_that_may_have_gone_in_is_uncertain_and_is_not_sent_again() {
    let Some((mut world, fake)) = kimi_world(Offers::default()) else {
        return;
    };
    fake.die_at_the_next_order();
    let id = world.queue(KIMI, "Look at the tests");
    world.maintain(LOOK);
    for minutes in [0, 1, 8, 60] {
        world.maintain(LOOK + minutes * MINUTE);
        let message = world.message(&id);
        assert_eq!(message.state, "uncertain", "{minutes}");
        let reason = message.reason.as_deref().unwrap();
        assert_eq!(reason, plain("AcceptanceUncertain"));
    }
    assert_eq!(fake.count("launch"), 1);
    assert!(!prompted(&fake, "Look at the tests"));
    world.clients.stop();
}

/// Every wake runs on a thread of its own, and the rest of the look's
/// deliveries do not wait for one, whatever their order.
#[test]
fn a_wake_holds_up_neither_the_rest_of_its_look_nor_the_next_one() {
    let Some((mut world, fake)) = kimi_world(Offers::default()) else {
        return;
    };
    let sessions = world.snapshot["sessions"].as_array_mut().unwrap();
    let mut second = sessions.last().unwrap().clone();
    second["id"] = json!(OTHER);
    sessions.push(second);
    let stuck = world.queue(KIMI, "First");
    let newer = world.queue(KIMI, "Newer");
    let other = world.queue(OTHER, "Second");
    fake.stall("session_1", Stall::Opening);
    let mut planned = world.plan(LOOK);
    assert_eq!(planned.len(), 2);
    let ordinary = {
        let query = world.transcripts.query();
        let host = Host {
            snapshot: &world.snapshot,
            query: &query,
            conversations: None,
        };
        let call = json!({"name":"send_message","arguments":{"to":CODEX,"text":"Third"},"caller":{"client":"claude","sessionId":CLAUDE,"turnId":null}});
        match world.messaging.begin(&call, &host, LOOK) {
            Step::Deliver(pending) => *pending,
            _ => panic!("expected a delivery"),
        }
    };
    let third = ordinary.message.id.clone();
    planned.push(ordinary);
    let (done, results) = mpsc::channel();
    hand_over(
        planned,
        LOOK,
        Pending::deliver,
        move |pending, delivered| {
            let _ = done.send((pending, delivered));
        },
    );
    let mut finished = Vec::new();
    for _ in 0..2 {
        let (pending, delivered) = results.recv_timeout(WAIT).unwrap();
        finished.push(pending.message.id.clone());
        world.messaging.finish(pending, delivered).unwrap();
    }
    finished.sort();
    let mut expected = vec![other.clone(), third];
    expected.sort();
    assert_eq!(finished, expected);
    assert_eq!(world.message(&other).state, "started");
    // The first is still under way, so the next look sends nothing more
    // into its session: not it, nor the newer one.
    wait_for(&fake, "stall session_1");
    assert!(world.plan(LOOK + 5_000).is_empty());
    assert_eq!(world.message(&newer).state, "queued");
    world.clients.stop();
    let (pending, delivered) = results.recv_timeout(WAIT).unwrap();
    world.messaging.finish(pending, delivered).unwrap();
    assert_eq!(world.message(&stuck).state, "uncertain");
}

/// A wake that stopped unexpectedly leaves its message's one record as the
/// channel says, with the reason, and is not tried again.
#[test]
fn a_wake_that_stops_unexpectedly_adds_no_second_record() {
    let Some((mut world, _fake)) = kimi_world(Offers::default()) else {
        return;
    };
    let id = world.queue(KIMI, "Look at the tests");
    let pending = world.plan(LOOK).pop().unwrap();
    let stopped = Delivered::Sent(Err("It stopped".into()));
    world.messaging.finish(pending, stopped).unwrap();
    assert_eq!(world.messaging.journal.messages().count(), 1);
    let message = world.message(&id);
    assert_eq!(message.state, "queued");
    assert_eq!(message.reason.as_deref(), Some("It stopped"));
    assert!(world.plan(LOOK + 60 * MINUTE).is_empty());
    world.clients.stop();
}

/// The host looks only while something waits. A follow-up is answered from
/// the start, as no answer to it is waited for, but its session is still
/// to be opened for it.
#[test]
fn the_looks_go_on_until_a_queued_follow_up_went_in() {
    let Some((mut world, _fake)) = kimi_world(Offers::default()) else {
        return;
    };
    let id = world.queue(KIMI, "Look at the tests");
    for message in world.messaging.journal.messages_mut() {
        message.answered = true;
        message.asked = false; // A follow-up never asks on its own behalf.
    }
    assert!(world.messaging.waiting());
    world.maintain(LOOK);
    assert_eq!(world.message(&id).state, "started");
    assert!(!world.messaging.waiting());
    world.clients.stop();
}

#[test]
fn without_the_acp_helper_an_idle_kimi_session_waits_and_says_why() {
    let Some((mut world, fake)) = kimi_world(Offers {
        missing: true,
        ..Offers::default()
    }) else {
        return;
    };
    let list = world.call(Some(("claude", CLAUDE)), "list_sessions", json!({}));
    let rows = list["sessions"].as_array().unwrap();
    let row = rows.iter().find(|row| row["id"] == KIMI).unwrap();
    assert_eq!(row["delivery"]["status"], "unknown", "{row}");
    let reason = row["delivery"]["message"].as_str().unwrap();
    assert!(reason.contains("helper is missing"), "{reason}");
    assert!(reason.contains("stop hook"), "{reason}");
    let sent = world.send(("claude", CLAUDE), KIMI, "Look at the tests");
    world.maintain(1_792_600_005_000);
    let id = sent["id"].as_str().unwrap();
    assert_eq!(world.messaging.journal.find(id).unwrap().state, "queued");
    assert_eq!(fake.count("launch"), 0);
    // Nor is a new one started, which says the same.
    let start = json!({"client":"kimi","text":"Port the parser"});
    let refused = world.call(Some(("claude", CLAUDE)), "start_session", start);
    assert_eq!(refused["delivered"], false, "{refused}");
    let reason = refused["reason"].as_str().unwrap();
    assert!(reason.contains("helper is missing"), "{reason}");
    assert!(reason.contains("a Kimi Code CLI session"), "{reason}");
    assert_eq!(list["startFolders"]["kimi"], Value::Null);
    let not_found = words::cannot_start(Language::En, "kimi");
    assert!(not_found.contains("a Kimi Code CLI session"), "{not_found}");
    let other = words::cannot_start(Language::En, "codex");
    assert!(other.contains("a Codex session"), "{other}");
}

#[test]
fn start_session_starts_a_kimi_session_in_the_callers_project() {
    let (mut world, fake) = world_with(Offers::default());
    let list = world.call(Some(("claude", CLAUDE)), "list_sessions", json!({}));
    assert_eq!(
        list["startFolders"]["kimi"]["folders"],
        json!(["~/project"])
    );
    let answer = world.call(
        Some(("claude", CLAUDE)),
        "start_session",
        json!({"client":"kimi","text":"Port the parser"}),
    );
    assert_eq!(answer["delivered"], true, "{answer}");
    assert_eq!(answer["sessionId"], "kimi:session_1:main");
    let began = std::time::Instant::now();
    while !prompted(&fake, "Port the parser") {
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "{:?}",
            fake.log()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    world.clients.stop();
}
