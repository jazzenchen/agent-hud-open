//! Steering into a DeepSeek Harness session's turn in progress, and the
//! rules every steer keeps: always labelled, never a reply an agent steers
//! (Agent HUD puts one into the turn that waits for it), never into a
//! session waiting on an answer, and counted as a pass.
use super::*;

/// The Harness session runs Agent HUD's plugin at channel version 3, which
/// takes a steer, with a turn in progress (`turn`), as the snapshot shows.
pub(super) fn running_harness(world: &mut World, turn: &str) {
    world.harness();
    std::fs::write(
        world
            .harness_channel
            .join(format!("sessions/{HARNESS_OWN}.json")),
        br#"{"at":1,"channelVersion":3}"#,
    )
    .unwrap();
    world.state(HARNESS, "running");
    world.live(
        HARNESS,
        json!({"turnId":turn,"turnStartedAt":"2026-10-22T01:00:00Z","endedAt":null}),
    );
}

/// Agent HUD's plugin in the Harness host: it answers the next steer left
/// for the session with `answer` (what the plugin writes back), and returns
/// the file it took.
pub(super) fn plugin_answers(world: &World, answer: Value) -> std::thread::JoinHandle<Value> {
    let folder = world.harness_channel.join(format!("prompts/{HARNESS_OWN}"));
    std::thread::spawn(move || {
        for _ in 0..400 {
            let taken = std::fs::read_dir(&folder).ok().and_then(|files| {
                files.flatten().map(|file| file.path()).find_map(|path| {
                    let left: Value = std::fs::read(&path)
                        .ok()
                        .filter(|_| path.extension().is_some_and(|e| e == "json"))
                        .and_then(|bytes| serde_json::from_slice(&bytes).ok())?;
                    (left["mode"] == "steer" && left.get("takenAt").is_none())
                        .then_some((path, left))
                })
            });
            if let Some((path, left)) = taken {
                let mut wrote = json!({"takenAt":1});
                wrote
                    .as_object_mut()
                    .unwrap()
                    .extend(answer.as_object().unwrap().clone());
                let temp = path.with_extension("tmp");
                std::fs::write(&temp, wrote.to_string()).unwrap();
                std::fs::rename(temp, &path).unwrap();
                return left;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no steer was left");
    })
}

#[test]
fn a_harness_session_on_an_older_plugin_is_not_listed_as_taking_a_steer() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    std::fs::write(
        world
            .harness_channel
            .join(format!("sessions/{HARNESS_OWN}.json")),
        br#"{"at":1,"channelVersion":2}"#,
    )
    .unwrap();
    let row = listed(&mut world, HARNESS);
    assert_eq!(row["reachable"], true, "{row}");
    assert_eq!(row["steerable"], false, "{row}");
}

#[test]
fn a_steer_goes_into_the_harness_turn_in_progress_and_its_answer_is_read_from_it() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    world
        .transcripts
        .prompt(HARNESS, "7", "Build the client against API v1");
    world.transcripts.reply(HARNESS, "7", "Starting on v1");
    assert_eq!(listed(&mut world, HARNESS)["steerable"], true);
    let plugin = plugin_answers(&world, json!({"startedAt":2,"steeredInto":"7"}));
    let sent = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":HARNESS,"text":"Stop: the API is v2 now, not v1.","delivery":"steer"}),
    );
    let left = plugin.join().unwrap();
    assert_eq!(sent["state"], "steered", "{sent}");
    assert_eq!(sent["pass"], 1);
    let id = sent["id"].as_str().unwrap().to_owned();
    assert_eq!(left["id"], id);
    let delivered = left["text"].as_str().unwrap().to_owned();
    assert_eq!(
        delivered.lines().next().unwrap(),
        format!("[Agent HUD · from Claude Code · {id} · sender {CLAUDE} · into your current turn]")
    );
    assert!(left.get("model").is_none());
    assert_eq!(
        world
            .messaging
            .journal
            .find(&id)
            .unwrap()
            .steered_into
            .as_deref(),
        Some("7")
    );
    // Harness reads it before the turn's next step, and answers in that turn.
    world.transcripts.steered(HARNESS, "7", &delivered);
    world.transcripts.reply(HARNESS, "7", "Switched to v2");
    assert_eq!(world.read(&sent["id"])["state"], "started");
    world.live(
        HARNESS,
        json!({"turnId":"7","turnStartedAt":"2026-10-22T01:00:00Z","endedAt":"2026-10-22T01:03:00Z"}),
    );
    let done = world.read(&sent["id"]);
    assert_eq!(done["state"], "done", "{done}");
    assert_eq!(done["answer"], "Switched to v2");
}

#[test]
fn a_steer_the_harness_plugin_finds_no_turn_for_is_refused_and_never_queued() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    let plugin = plugin_answers(&world, json!({"refused":delivery::NO_TURN_TO_STEER}));
    let sent = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":HARNESS,"text":"Stop.","delivery":"steer"}),
    );
    plugin.join().unwrap();
    waits(&sent, "none was running");
    let left = std::fs::read_dir(world.harness_channel.join(format!("prompts/{HARNESS_OWN}")))
        .unwrap()
        .count();
    assert_eq!(left, 1, "one steer, and no queued message instead");
}

#[test]
fn a_harness_steer_whose_turn_changed_is_uncertain_not_steered() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    let plugin = plugin_answers(&world, json!({"startedAt":2}));
    let sent = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":HARNESS,"text":"Stop.","delivery":"steer"}),
    );
    plugin.join().unwrap();
    assert_eq!(sent["state"], "uncertain", "{sent}");
}

#[test]
fn a_steer_is_refused_before_anything_is_left_as_a_reply_or_while_its_session_waits() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    let prompts = world.harness_channel.join(format!("prompts/{HARNESS_OWN}"));
    world.state(HARNESS, "waiting");
    assert_eq!(listed(&mut world, HARNESS)["steerable"], false);
    let sent = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":HARNESS,"text":"Stop.","delivery":"steer"}),
    );
    assert_eq!(sent["state"], "refused");
    assert!(sent["reason"]
        .as_str()
        .unwrap()
        .contains("approval or a question"));
    world.state(HARNESS, "running");
    // A message the Harness session sent; the answer to it is queued.
    let asked = world.send(("deepseek", HARNESS_OWN), CLAUDE, "Review the parser");
    assert_eq!(asked["state"], "queued", "{asked}");
    let reply = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"text":"Looks fine","reply_to":asked["id"],"delivery":"steer"}),
    );
    assert_eq!(reply["state"], "refused", "{reply}");
    assert!(reply["reason"]
        .as_str()
        .unwrap()
        .contains("takes no delivery steer"));
    assert!(!prompts.exists(), "nothing was left for the session");
}

#[test]
fn a_steer_to_a_harness_whose_plugin_is_older_is_refused() {
    let mut world = World::on();
    world.harness();
    world.state(HARNESS, "running");
    let sent = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":HARNESS,"text":"Stop.","delivery":"steer"}),
    );
    assert_eq!(sent["state"], "refused", "{sent}");
    assert!(sent["reason"]
        .as_str()
        .unwrap()
        .contains("older Agent HUD plugin"));
}

#[test]
fn a_steer_carries_agent_huds_label_even_sent_as_the_user() {
    let mut world = World::new(Preferences {
        enabled: true,
        as_user: true,
        limit: Some(10),
        ..Default::default()
    });
    let sent = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":CODEX,"text":"Stop: the API is v2 now.","delivery":"steer"}),
    );
    assert_eq!(sent["state"], "steered", "{sent}");
    let text = world.codex.0.lock().unwrap()[0].text.clone();
    assert!(
        text.lines()
            .next()
            .unwrap()
            .starts_with("[Agent HUD · from Claude Code"),
        "{text}"
    );
    // A queued message still goes as the user's own words.
    world.send(("claude", CLAUDE), CODEX, "Then review it.");
    assert_eq!(world.codex.0.lock().unwrap()[1].text, "Then review it.");
}

/// A steer begins no turn, so the prompt of the turn it went into names the
/// user; a message sent from that turn still counts on from the steer.
#[test]
fn a_message_sent_from_the_turn_a_steer_went_into_counts_on_from_it() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    world.check_in(QUIET);
    world.transcripts.prompt(HARNESS, "7", "Port the parser");
    let plugin = plugin_answers(&world, json!({"startedAt":2,"steeredInto":"7"}));
    let steer = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":HARNESS,"text":"Ask Claude to review it first.","delivery":"steer"}),
    );
    let left = plugin.join().unwrap();
    assert_eq!(steer["pass"], 1);
    world
        .transcripts
        .steered(HARNESS, "7", left["text"].as_str().unwrap());
    let next = world.send(("deepseek", HARNESS_OWN), QUIET, "Review the parser");
    assert_eq!(next["state"], "queued", "{next}");
    assert_eq!(next["pass"], 2, "{next}");
    // Once the user starts the next turn, counting starts over.
    world.transcripts.prompt(HARNESS, "8", "Now port the lexer");
    world.live(
        HARNESS,
        json!({"turnId":"8","turnStartedAt":"2026-10-22T02:00:00Z","endedAt":null}),
    );
    let later = world.send(("deepseek", HARNESS_OWN), QUIET, "Review the lexer");
    assert_eq!(later["pass"], 1, "{later}");
}

#[test]
fn list_sessions_says_which_harness_sessions_can_be_steered() {
    let mut world = World::on();
    world.harness();
    let row = listed(&mut world, HARNESS);
    assert_eq!(row["steerable"], false, "idle");
    assert!(row["steerReason"]
        .as_str()
        .unwrap()
        .contains("No turn is in progress"));
    world.state(HARNESS, "running");
    // A plugin that checked in without a channel version predates steering.
    assert_eq!(
        listed(&mut world, HARNESS)["steerable"],
        false,
        "old plugin"
    );
    std::fs::write(
        world
            .harness_channel
            .join(format!("sessions/{HARNESS_OWN}.json")),
        br#"{"at":1,"channelVersion":3}"#,
    )
    .unwrap();
    assert_eq!(listed(&mut world, HARNESS)["steerable"], true);
    world.snapshot["settings"]["deepseekMessages"] = json!(false);
    assert_eq!(
        listed(&mut world, HARNESS)["steerable"],
        false,
        "messages off"
    );
}

/// "Steer into a running turn" only when asked: send_message and its
/// delivery field say word for word what they said before the choice, so
/// nothing changes for anyone who leaves it. Agents decide: they say to steer
/// only for a short correction of the work in progress, and to queue
/// everything else. Always: there is nothing to choose.
#[test]
fn the_steer_descriptions_change_only_while_agents_may_decide() {
    let send_message = |steering| {
        let tools = Messaging::tools(
            &Preferences {
                enabled: true,
                steering,
                ..Default::default()
            },
            Some("codex"),
        );
        tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == "send_message")
            .unwrap()
            .clone()
    };
    let delivery = |tool: &Value| {
        tool["inputSchema"]["properties"]["delivery"]["description"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(Preferences::read(&json!({})).steering, Steering::WhenAsked);
    assert_eq!(
        Preferences::read(&json!({"agentMessagesSteerOnOwn":true})).steering,
        Steering::OnOwn
    );
    assert_eq!(
        Preferences::read(&json!({"agentMessagesSteerOnOwn":true,"agentMessagesSteer":"always"}))
            .steering,
        Steering::Always
    );
    let off = send_message(Steering::WhenAsked);
    let description = off["description"].as_str().unwrap();
    assert!(description.contains("Use delivery steer only when the user has explicitly asked you to put these words into that session's current turn. Never choose it on your own, even when a turn looks wrong: tell the user and let them decide. Keep a steer short and about what the user asked. Handoffs, new tasks, review requests and replies are queued; Agent HUD itself puts a reply into a waiting turn (see reply_to)."), "{description}");
    assert!(
        description.contains("A steer always carries Agent HUD's label. Returns at once"),
        "{description}"
    );
    assert_eq!(
        delivery(&off),
        "Default queue: a new turn once the recipient is idle. steer: into the recipient's turn in progress; Codex and DeepSeek Harness only, and only when the user explicitly asked for it."
    );
    let always = send_message(Steering::Always);
    let description = always["description"].as_str().unwrap();
    assert!(!description.contains("explicitly asked"), "{description}");
    assert!(
        description.contains("You need not choose delivery steer"),
        "{description}"
    );
    assert!(delivery(&always).ends_with("so leave it out."));
    let on = send_message(Steering::OnOwn);
    let description = on["description"].as_str().unwrap();
    assert!(!description.contains("explicitly asked"), "{description}");
    assert!(description.contains("Use delivery steer when your words correct or change the work that session's turn is doing now"), "{description}");
    assert!(
        description.contains("keep it to a few sentences and to that correction"),
        "{description}"
    );
    assert!(
        description.contains("anything that can wait for the turn to end are queued"),
        "{description}"
    );
    assert_eq!(
        delivery(&on),
        "Default queue: a new turn once the recipient is idle. steer: into the recipient's turn in progress, only for a short correction of the work it is doing now; Codex and DeepSeek Harness only."
    );
    // Only those words change.
    assert_eq!(
        on["inputSchema"]["required"],
        off["inputSchema"]["required"]
    );
    assert_eq!(on["name"], off["name"]);
}

/// With "Let agents decide when to steer", a steer ends with its own line,
/// which asks for no reply, even where the sender asked for one: a reply
/// would stop the turn it went into. Off, a steer ends as before.
#[test]
fn a_steer_an_agent_may_choose_asks_for_no_reply_of_its_own() {
    let steer_line = "This goes into your current turn: take it into the work at hand, with no reply of its own. What it changes belongs in this turn's result. Only if it asks you something, answer with agent-hud's MCP tool mcp__agent_hud__send_message, reply_to: ";
    for (steer_on_own, require_reply) in
        [(false, false), (false, true), (true, false), (true, true)]
    {
        let mut world = World::new(Preferences {
            enabled: true,
            steering: if steer_on_own {
                Steering::OnOwn
            } else {
                Steering::WhenAsked
            },
            replies: if require_reply {
                Replies::WhenNeeded
            } else {
                Replies::Always
            },
            limit: Some(10),
            ..Default::default()
        });
        let sent = world.call(
            Some(("claude", CLAUDE)),
            "send_message",
            json!({"to":CODEX,"text":"Stop: the API is v2 now.\n\nNot v1.","delivery":"steer","require_reply":true}),
        );
        assert_eq!(sent["state"], "steered", "{sent}");
        let id = sent["id"].as_str().unwrap();
        let text = world.codex.0.lock().unwrap()[0].text.clone();
        assert!(
            text.contains("· into your current turn]\n\nStop: the API is v2 now.\n\nNot v1."),
            "{text}"
        );
        let last = text.lines().last().unwrap();
        if steer_on_own {
            assert_eq!(last, format!("{steer_line}{id}."), "{text}");
            assert!(!text.contains("Reply with"), "{text}");
        } else {
            assert!(!text.contains("with no reply of its own"), "{text}");
        }
    }
}

/// A Harness session that sent a message and keeps its turn running for the
/// answer: the reply goes into that turn, not into its queue, where it would
/// wait for the turn to end while the turn waits for it.
#[test]
fn a_reply_goes_into_the_turn_of_its_sender_that_waits_for_it() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    sent_from_turn(&mut world);
    let asked = world.send(("deepseek", HARNESS_OWN), CLAUDE, "Review the parser");
    assert_eq!(asked["state"], "queued", "{asked}");
    let plugin = plugin_answers(&world, json!({"startedAt":2,"steeredInto":"7"}));
    let reply = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"text":"Looks fine","reply_to":asked["id"]}),
    );
    let left = plugin.join().unwrap();
    assert_eq!(reply["state"], "steered", "{reply}");
    let first = left["text"]
        .as_str()
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .to_owned();
    assert!(first.ends_with("· into your current turn]"), "{first}");
    let parent = world
        .messaging
        .journal
        .find(asked["id"].as_str().unwrap())
        .unwrap();
    assert_eq!(parent.replied_by.as_deref(), reply["id"].as_str());
}

/// The waiting turn ended just before the reply reached it: the reply is
/// queued, as any reply, and not lost.
#[test]
fn a_reply_whose_waiting_turn_just_ended_is_queued_instead() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    sent_from_turn(&mut world);
    let asked = world.send(("deepseek", HARNESS_OWN), CLAUDE, "Review the parser");
    let plugin = plugin_answers(&world, json!({"refused":delivery::NO_TURN_TO_STEER}));
    let reply = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"text":"Looks fine","reply_to":asked["id"]}),
    );
    plugin.join().unwrap();
    assert_eq!(reply["state"], "queued", "{reply}");
    let left: Vec<Value> =
        std::fs::read_dir(world.harness_channel.join(format!("prompts/{HARNESS_OWN}")))
            .unwrap()
            .flatten()
            .filter_map(|file| serde_json::from_slice(&std::fs::read(file.path()).ok()?).ok())
            .collect();
    // The refused steer's file now holds the plugin's answer; the queued
    // reply is the one that carries the words.
    let queued = left
        .iter()
        .filter_map(|prompt| prompt["text"].as_str())
        .find(|text| text.contains("Looks fine") && !text.contains("into your current turn"));
    assert!(queued.is_some(), "the reply was queued: {left:?}");
}

/// The plugin took the reply for the waiting turn, and then its answer could
/// not be read: the reply may be in that turn, so no queued copy follows it.
/// A reply goes exactly once.
#[test]
fn a_reply_whose_steer_answer_is_lost_is_not_sent_again() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    sent_from_turn(&mut world);
    let asked = world.send(("deepseek", HARNESS_OWN), CLAUDE, "Review the parser");
    let folder = world.harness_channel.join(format!("prompts/{HARNESS_OWN}"));
    let plugin = {
        let folder = folder.clone();
        std::thread::spawn(move || {
            for _ in 0..400 {
                let steer = std::fs::read_dir(&folder).ok().and_then(|files| {
                    // The app writes a temporary file and renames it to
                    // <id>.json; the plugin reads only .json files.
                    files.flatten().map(|file| file.path()).find(|path| {
                        path.extension()
                            .is_some_and(|extension| extension == "json")
                            && std::fs::read(path)
                                .ok()
                                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                                .is_some_and(|left| left["mode"] == "steer")
                    })
                });
                if let Some(path) = steer {
                    // Taken, then an answer nobody can read.
                    std::fs::write(&path, b"{\"takenAt\":1,").unwrap();
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        })
    };
    let reply = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"text":"Looks fine","reply_to":asked["id"]}),
    );
    plugin.join().unwrap();
    assert_ne!(reply["state"], "queued", "{reply}");
    let copies = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .filter_map(|file| std::fs::read(file.path()).ok())
        .filter(|bytes| String::from_utf8_lossy(bytes).contains("Looks fine"))
        .count();
    assert_eq!(
        copies, 0,
        "only the steer had the words, and the plugin took it"
    );
}

/// A sender now in a turn that began after its message went out is not
/// waiting for the reply in that turn: the reply is queued.
#[test]
fn a_reply_to_a_sender_in_a_later_turn_is_queued() {
    let mut world = World::on();
    running_harness(&mut world, "7");
    sent_from_turn(&mut world);
    let asked = world.send(("deepseek", HARNESS_OWN), CLAUDE, "Review the parser");
    world.live(
        HARNESS,
        json!({"turnId":"8","turnStartedAt":"2999-01-01T00:00:00Z","endedAt":null}),
    );
    let reply = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"text":"Looks fine","reply_to":asked["id"]}),
    );
    assert_eq!(reply["state"], "queued", "{reply}");
}

/// The Harness turn in progress began before the test's clock, so a message
/// sent now is sent from it.
fn sent_from_turn(world: &mut World) {
    world.live(
        HARNESS,
        json!({"turnId":"7","turnStartedAt":"2026-10-01T00:00:00Z","endedAt":null}),
    );
}

/// A Codex session in a turn its desktop app holds the thread for: it takes
/// a steer now.
fn running_codex(world: &mut World) -> std::fs::File {
    world.state(CODEX, "running");
    let locks = world.fixture.home().join(".codex/thread-writer-locks");
    std::fs::create_dir_all(&locks).unwrap();
    let lock = std::fs::File::create(locks.join(format!("{CODEX}.lock"))).unwrap();
    lock.lock().unwrap();
    lock
}

/// "Steer into a running turn: always": a message the agent left queued
/// goes into a Codex turn that takes a steer, labelled as every steer, with
/// the same words kept to queue should the turn end first. Only when asked,
/// the same message is queued. A session whose turn takes no steer queues it
/// either way.
#[test]
fn always_steers_every_message_into_a_turn_that_takes_one() {
    for steering in [Steering::WhenAsked, Steering::Always] {
        let mut world = World::new(Preferences {
            enabled: true,
            steering,
            limit: Some(10),
            ..Default::default()
        });
        let _lock = running_codex(&mut world);
        let sent = world.call(
            Some(("claude", CLAUDE)),
            "send_message",
            json!({"to":CODEX,"text":"The API is v2 now."}),
        );
        let request = world.codex.0.lock().unwrap()[0].clone();
        if steering == Steering::Always {
            assert_eq!(sent["state"], "steered", "{sent}");
            assert_eq!(request.operation, Operation::Steer);
            assert!(
                request.text.contains("· into your current turn]"),
                "{}",
                request.text
            );
            assert!(!request.text.contains("with no reply of its own"));
        } else {
            assert_eq!(sent["state"], "queued", "{sent}");
            assert_eq!(request.operation, Operation::Enqueue);
        }
    }
    let mut world = World::new(Preferences {
        enabled: true,
        steering: Steering::Always,
        limit: Some(10),
        ..Default::default()
    });
    let sent = world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":CODEX,"text":"Idle, so it waits."}),
    );
    assert_eq!(sent["state"], "queued", "{sent}");
    assert_eq!(
        world.codex.0.lock().unwrap()[0].operation,
        Operation::Enqueue
    );
}

/// The current Codex desktop app, which takes no steer (#178), with "Steer
/// Codex through its hooks" on and a turn (`turn`) its hooks ran in.
fn hooked_codex(turn: Option<&str>) -> (World, agent_hud_platform::steers::Steers, std::fs::File) {
    let mut world = World::on();
    world.state(CODEX, "running");
    world.snapshot["settings"]["codexHookSteer"] = json!(true);
    world.snapshot["settings"]["clientHooks"] = json!(true);
    world.codex.2.store(true, AtomicOrdering::SeqCst);
    let locks = world.fixture.home().join(".codex/thread-writer-locks");
    std::fs::create_dir_all(&locks).unwrap();
    // Codex gives its sessions Agent HUD's tools.
    std::fs::write(
        world.fixture.home().join(".codex/config.toml"),
        "[mcp_servers.agent-hud]\ncommand = \"agent-hud\"\n",
    )
    .unwrap();
    let lock = std::fs::File::create(locks.join(format!("{CODEX}.lock"))).unwrap();
    lock.lock().unwrap();
    let steers =
        agent_hud_platform::steers::Steers::new(&world.fixture.root.join("client-receipts"));
    steers.turn_on(0);
    if let Some(turn) = turn {
        steers.begin_here(CODEX, turn);
    }
    (world, steers, lock)
}
fn steer_codex(world: &mut World, text: &str) -> Value {
    world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"to":CODEX,"text":text,"delivery":"steer"}),
    )
}
fn read_in(world: &mut World, turn: &str) -> Value {
    let params = json!({"name":"read_message","arguments":{},
        "caller":{"client":"codex","sessionId":CODEX,"turnId":turn}});
    world.raw_params(&params)
}

#[test]
fn a_codex_turn_whose_hooks_run_reads_a_steer_itself_once() {
    let (mut world, _, _lock) = hooked_codex(Some("t1"));
    assert_eq!(listed(&mut world, CODEX)["steerable"], true);
    let sent = steer_codex(&mut world, "The API is v2 now.");
    assert_eq!(sent["state"], "queued", "{sent}");
    assert!(sent["reason"].as_str().unwrap().contains("next step"));
    let read = read_in(&mut world, "t1");
    let messages = read["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1, "{read}");
    let text = messages[0]["text"].as_str().unwrap();
    assert!(text.contains("The API is v2 now."));
    assert!(text.starts_with("[Agent HUD · from Claude Code"), "{text}");
    assert!(text
        .lines()
        .next()
        .unwrap()
        .ends_with("· into your current turn]"));
    assert!(read["note"].as_str().unwrap().contains("not from the user"));
    let message = world.messaging.journal.messages().last().unwrap().clone();
    assert_eq!(message.state, "steered");
    assert_eq!(message.steered_into.as_deref(), Some("t1"));
    // The journal took it from the receipt, which says the same.
    let receipt = world
        .clients
        .receipt(Provider::Codex, CODEX, &message.request_id)
        .unwrap()
        .unwrap();
    assert_eq!(receipt.state, DeliveryState::Steered);
    assert!(read_in(&mut world, "t1")["messages"]
        .as_array()
        .unwrap()
        .is_empty());
    // It went in once, and nowhere else.
    assert_eq!(world.codex.0.lock().unwrap().len(), 1);
}

#[test]
fn a_codex_steer_is_refused_with_the_reason_while_its_hooks_are_off_or_silent() {
    let (mut world, _, _lock) = hooked_codex(None);
    let row = listed(&mut world, CODEX);
    assert_eq!(row["steerable"], false);
    assert!(row["steerReason"]
        .as_str()
        .unwrap()
        .contains("Settings → Hooks"));
    let refused = steer_codex(&mut world, "Stop.");
    // Nothing was sent: it waits for the user, with the reason.
    assert_eq!(refused["delivered"], false, "{refused}");
    assert!(refused["reason"]
        .as_str()
        .unwrap()
        .contains("delivery queue"));
    // Off: as if the hooks were not there, even if they still run.
    let (mut world, _, _lock) = hooked_codex(Some("t1"));
    world.snapshot["settings"]["codexHookSteer"] = json!(false);
    assert_eq!(listed(&mut world, CODEX)["steerable"], false);
    assert_eq!(steer_codex(&mut world, "Stop.")["delivered"], false);
    assert!(read_in(&mut world, "t1")["messages"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn a_codex_session_opened_before_it_was_on_is_not_told_what_it_cannot_read() {
    let (mut world, steers, _lock) = hooked_codex(Some("t1"));
    steers.turn_on(i64::MAX);
    let row = listed(&mut world, CODEX);
    assert_eq!(row["steerable"], false);
    assert!(row["steerReason"]
        .as_str()
        .unwrap()
        .contains("read_message"));
    let refused = steer_codex(&mut world, "Stop.");
    // Nothing was sent: it waits for the user, with the reason.
    assert_eq!(refused["delivered"], false, "{refused}");
    assert!(refused["reason"].as_str().unwrap().contains("opened again"));
}

#[test]
fn the_desktop_socket_comes_first_wherever_it_answers() {
    let (mut world, _, _lock) = hooked_codex(Some("t1"));
    world.codex.2.store(false, AtomicOrdering::SeqCst);
    let sent = steer_codex(&mut world, "Stop.");
    assert_eq!(sent["state"], "steered", "{sent}");
    assert!(read_in(&mut world, "t1")["messages"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn a_steer_its_codex_turn_never_read_expires_and_reaches_no_later_turn() {
    let (mut world, steers, _lock) = hooked_codex(Some("t1"));
    steer_codex(&mut world, "Stop.");
    let soon = world
        .messaging
        .journal
        .messages()
        .last()
        .unwrap()
        .sent_at_ms
        + 1_000;
    assert!(read_in(&mut world, "t0")["messages"]
        .as_array()
        .unwrap()
        .is_empty());
    world.maintain(soon);
    assert_eq!(
        world.messaging.journal.messages().last().unwrap().state,
        "queued"
    );
    steers.begin_here(CODEX, "t2");
    assert!(read_in(&mut world, "t2")["messages"]
        .as_array()
        .unwrap()
        .is_empty());
    world.maintain(soon);
    let message = world.messaging.journal.messages().last().unwrap().clone();
    assert_eq!(message.state, "expired");
    assert!(message.reason.unwrap().contains("not queued"));
    let sent = world.call(Some(("claude", CLAUDE)), "list_sent_messages", json!({}));
    assert_eq!(sent["messages"][0]["state"], "expired", "{sent}");
}

#[test]
fn read_message_is_listed_only_with_codex_hooks_on_and_reads_only_the_callers_own() {
    let names = |codex_hook_steer, client| {
        Messaging::tools(
            &Preferences {
                enabled: true,
                codex_hook_steer,
                ..Default::default()
            },
            client,
        )
        .to_string()
    };
    assert!(!names(false, Some("codex")).contains("read_message"));
    assert!(names(true, Some("codex")).contains("read_message"));
    // It marks what it reads, so the relay names each call and asks again
    // by that name when an answer is lost.
    let tools = Messaging::tools(
        &Preferences {
            enabled: true,
            codex_hook_steer: true,
            ..every_message_asks()
        },
        Some("codex"),
    );
    let read = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "read_message")
        .unwrap();
    assert_eq!(read["readOnly"], false);
    // Only a Codex session's hooks tell it that a message waits.
    for client in [
        Some("claudeCode"),
        Some("deepseek"),
        Some("antigravity"),
        None,
    ] {
        assert!(!names(true, client).contains("read_message"), "{client:?}");
    }
    assert!(
        !Preferences::read(&json!({})).codex_hook_steer,
        "off at first"
    );
    let (mut world, _, _lock) = hooked_codex(Some("t1"));
    steer_codex(&mut world, "Stop.");
    for caller in [
        ("claude", CLAUDE),
        ("codex", "00000000-0000-4000-8000-000000000009"),
    ] {
        let read = world.call(Some(caller), "read_message", json!({}));
        assert!(
            read["messages"].as_array().is_none_or(Vec::is_empty),
            "{read}"
        );
    }
    assert_eq!(
        read_in(&mut world, "t1")["messages"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

/// A steer with words to queue is left for the hooks with them, and one
/// without is left as before: the hooks come first either way.
#[test]
fn a_steer_with_words_to_queue_is_left_for_the_hooks_with_them() {
    let (mut world, steers, _lock) = hooked_codex(Some("t1"));
    // A call first: it tells the clients the sessions and the setting.
    assert_eq!(listed(&mut world, CODEX)["steerable"], true);
    let request = |id: &str| SendRequest {
        provider: Provider::Codex,
        session_id: CODEX.into(),
        request_id: id.into(),
        text: "The answer.".into(),
        form: PromptForm::Labelled,
        operation: Operation::Steer,
        expected_turn_id: None,
        model: None,
        reasoning_effort: None,
        permission: None,
        images: Vec::new(),
    };
    let queueing = world
        .clients
        .send_or_queue(
            request("m-queue"),
            "The answer, queued.",
            Default::default(),
        )
        .unwrap();
    assert_eq!(queueing.state, DeliveryState::Waiting, "{queueing:?}");
    let left = world.clients.send(request("m-left")).unwrap();
    assert_eq!(left.state, DeliveryState::Waiting, "{left:?}");
    assert_eq!(steers.read(CODEX, Some("t1"), None).len(), 2);
}

/// The requests the Codex app was sent, in order: operation, id and words.
fn codex_sent(world: &World) -> Vec<(Operation, String, String)> {
    let sent = world.codex.0.lock().unwrap();
    sent.iter()
        .map(|r| (r.operation, r.request_id.clone(), r.text.clone()))
        .collect()
}

/// What was queued in the Codex app, as `codex_sent` says.
fn codex_queued(world: &World) -> Vec<(Operation, String, String)> {
    codex_sent(world)
        .into_iter()
        .filter(|(operation, ..)| *operation == Operation::Enqueue)
        .collect()
}

/// "Steer into a running turn: always" where only Codex's hooks take a
/// steer: a message the agent left queued, and one it chose to steer, goes
/// to the hooks first; one its turn ends without reading is queued, once,
/// with the words of a queued message, as the setting promises.
#[test]
fn always_queues_what_the_hooks_left_unread_once() {
    for delivery in [None, Some("steer")] {
        let (mut world, steers, _lock) = hooked_codex(Some("t1"));
        world.snapshot["settings"]["agentMessagesSteer"] = json!("always");
        assert_eq!(listed(&mut world, CODEX)["steerable"], true);
        let mut arguments = json!({"to":CODEX,"text":"The API is v2 now."});
        if let Some(delivery) = delivery {
            arguments["delivery"] = json!(delivery);
        }
        let sent = world.call(Some(("claude", CLAUDE)), "send_message", arguments);
        assert_eq!(sent["state"], "queued", "{sent}");
        let message = world.messaging.journal.messages().last().unwrap().clone();
        assert!(message.steer_waits, "{delivery:?}");
        assert!(codex_queued(&world).is_empty());
        // The turn ends unread: a later one began.
        steers.begin_here(CODEX, "t2");
        let soon = message.sent_at_ms + 1_000;
        world.maintain(soon);
        world.maintain(soon);
        let now = world.messaging.journal.messages().last().unwrap().clone();
        assert_eq!(now.state, "queued", "{delivery:?}");
        assert!(!now.steer_waits);
        assert!(now.reason.unwrap().contains("was queued"));
        let queued = codex_queued(&world);
        assert_eq!(queued.len(), 1, "queued once: {queued:?}");
        let (_, id, text) = &queued[0];
        assert_eq!(id, &format!("{}-queued", message.request_id));
        assert!(text.contains("The API is v2 now."));
        assert!(!text.contains("into your current turn"), "{text}");
        // A transcript shows the queued words, which is what it looks for.
        assert_eq!(now.fingerprint, transcript::fingerprint(text));
        // Never read by a later turn.
        assert!(read_in(&mut world, "t2")["messages"]
            .as_array()
            .unwrap()
            .is_empty());
    }
}

/// Under "always", a steer the turn read in time went in once and is never
/// queued after.
#[test]
fn always_queues_nothing_the_turn_read() {
    let (mut world, steers, _lock) = hooked_codex(Some("t1"));
    world.snapshot["settings"]["agentMessagesSteer"] = json!("always");
    steer_codex(&mut world, "The API is v2 now.");
    let read = read_in(&mut world, "t1");
    assert_eq!(read["messages"].as_array().unwrap().len(), 1, "{read}");
    steers.begin_here(CODEX, "t2");
    let soon = world
        .messaging
        .journal
        .messages()
        .last()
        .unwrap()
        .sent_at_ms
        + 1_000;
    world.maintain(soon);
    let message = world.messaging.journal.messages().last().unwrap().clone();
    assert_eq!(message.state, "steered");
    assert!(codex_queued(&world).is_empty());
}

/// While other agents may not message Codex, the steer hooks stand down and
/// write nothing; turned back on, it counts as turning steering on, so a
/// session opened meanwhile is not told of what it cannot read.
#[test]
fn the_hooks_stand_down_while_codex_takes_no_messages() {
    let (mut world, steers, lock) = hooked_codex(Some("t1"));
    // Codex opened the session a minute ago.
    lock.set_modified(std::time::SystemTime::now() - Duration::from_secs(60))
        .unwrap();
    assert_eq!(listed(&mut world, CODEX)["steerable"], true);
    let later = Some(std::time::SystemTime::now() + Duration::from_secs(3_600));
    let messages = |world: &mut World, on: bool| {
        world.snapshot["settings"]["agentMessagesEarlier"] = json!(if on { "on" } else { "off" });
        let settings = world.snapshot["settings"].clone();
        Messaging::hook_steer_as(&world.clients, &settings);
    };
    messages(&mut world, false);
    assert!(!steers.reads(later), "the hooks return at once");
    assert_eq!(steers.in_progress(CODEX), None, "nothing waits for a turn");
    messages(&mut world, true);
    assert!(steers.reads(later));
    // On again: the session, opened before, has no read_message.
    let row = listed(&mut world, CODEX);
    assert_eq!(row["steerable"], false, "{row}");
    assert!(row["steerReason"]
        .as_str()
        .unwrap()
        .contains("read_message"));
}

/// With client hooks turned off, a hook still waiting beside a turn is told
/// of nothing new: nothing is left for it.
#[test]
fn nothing_is_left_for_the_hooks_once_client_hooks_are_off() {
    let (mut world, steers, _lock) = hooked_codex(Some("t1"));
    world.snapshot["settings"]["clientHooks"] = json!(false);
    assert_eq!(listed(&mut world, CODEX)["steerable"], false);
    let sent = steer_codex(&mut world, "The API is v2 now.");
    assert_eq!(sent["delivered"], false, "{sent}");
    assert!(steers.read(CODEX, Some("t1"), None).is_empty());
}

/// A steer that waits for a Codex turn's hooks keeps the look going until
/// its receipt says how it went, even once nothing waits for its answer.
#[test]
fn a_steer_waiting_for_the_hooks_keeps_the_look_going() {
    let (mut world, _, _lock) = hooked_codex(Some("t1"));
    steer_codex(&mut world, "The API is v2 now.");
    for message in world.messaging.journal.messages_mut() {
        message.answered = true;
    }
    assert!(world.messaging.waiting());
}

/// A Codex whose config gives its sessions no read_message is told nothing.
#[test]
fn a_codex_without_read_message_takes_no_steer_through_its_hooks() {
    let (mut world, _, _lock) = hooked_codex(Some("t1"));
    std::fs::write(
        world.fixture.home().join(".codex/config.toml"),
        "[mcp_servers.agent-hud]\ncommand = \"a\"\nenabled_tools = [\"send_message\"]\n",
    )
    .unwrap();
    let row = listed(&mut world, CODEX);
    assert_eq!(row["steerable"], false);
    assert!(
        row["steerReason"]
            .as_str()
            .unwrap()
            .contains("read_message"),
        "{row}"
    );
    assert_eq!(steer_codex(&mut world, "words")["delivered"], false);
}

/// A read_message named by the relay (`call`) whose answer was lost: asked
/// again by that name, by the same call or by call_result, it gets the same
/// messages and claims nothing more; a read by another name gets the rest.
#[test]
fn a_read_whose_answer_was_lost_gives_the_same_messages_again() {
    let (mut world, _, _lock) = hooked_codex(Some("t1"));
    let read_named = |world: &mut World, call: &str| {
        let params = json!({"name":"read_message","arguments":{},"call":call,
            "caller":{"client":"codex","sessionId":CODEX,"turnId":"t1"}});
        world.raw_params(&params)
    };
    let texts = |answer: &Value| -> Vec<String> {
        answer["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|message| message["text"].as_str().unwrap().to_owned())
            .collect()
    };
    steer_codex(&mut world, "First.");
    let first = read_named(&mut world, "r-1");
    assert_eq!(first["messages"].as_array().unwrap().len(), 1, "{first}");
    steer_codex(&mut world, "Second.");
    // The same call again: the same message, and the second stays unread.
    assert_eq!(texts(&read_named(&mut world, "r-1")), texts(&first));
    let params = json!({"name":"call_result","call":"r-1",
        "caller":{"client":"codex","sessionId":CODEX,"turnId":"t1"}});
    let again = world.raw_params(&params);
    assert_eq!(again["found"], true, "{again}");
    assert_eq!(texts(&again["result"]), texts(&first));
    // Another call reads what is left.
    let second = read_named(&mut world, "r-2");
    assert_eq!(second["messages"].as_array().unwrap().len(), 1, "{second}");
    assert!(texts(&second)[0].contains("Second."));
    let params = json!({"name":"call_result","call":"r-unknown",
        "caller":{"client":"codex","sessionId":CODEX,"turnId":"t1"}});
    assert_eq!(world.raw_params(&params)["found"], false);
    // A read the relay gave up on, that comes after: it claims nothing.
    steer_codex(&mut world, "Third.");
    let late = json!({"name":"read_message","arguments":{},"call":"r-unknown",
        "caller":{"client":"codex","sessionId":CODEX,"turnId":"t1"}});
    let refused = {
        let World {
            messaging,
            transcripts,
            snapshot,
            ..
        } = &mut world;
        let query = transcripts.query();
        let host = Host {
            snapshot,
            query: &query,
            conversations: None,
        };
        messaging.call(&late, &host, 1_792_600_000_000).is_err()
    };
    assert!(refused);
    assert!(texts(&read_named(&mut world, "r-3"))[0].contains("Third."));
}
