//! A sending call the relay names (`call`): one whose answer never reached
//! the relay is asked about by that name, sends once however often it comes,
//! and sends nothing once the relay gave up on it (Open #118).
use super::*;

impl World {
    /// A relay's call with its own name for it.
    fn named(&mut self, call: &str, name: &str, arguments: Value) -> Result<Value> {
        let query = self.transcripts.query();
        let host = Host {
            snapshot: &self.snapshot,
            query: &query,
            conversations: None,
        };
        self.messaging.call(
            &json!({
                "name": name,
                "arguments": arguments,
                "call": call,
                "caller": {"client":"codex","sessionId":CODEX,"turnId":null},
            }),
            &host,
            1_792_600_000_000,
        )
    }
    fn result_of(&mut self, call: &str) -> Value {
        self.named(call, "call_result", Value::Null).unwrap()
    }
    fn sent(&mut self) -> usize {
        self.messaging.journal.messages_mut().count()
    }
}

#[test]
fn a_call_whose_answer_was_lost_is_found_by_its_name_and_sends_once() {
    let mut world = World::on();
    world.check_in(QUIET);
    let message = json!({"to":QUIET,"text":"Run the tests"});
    let sent = world
        .named("call-1", "send_message", message.clone())
        .unwrap();
    assert_queued(&sent);
    // The relay never read that answer: it asks by the call's name.
    let found = world.result_of("call-1");
    assert_eq!(found, json!({"found": true, "result": sent}));
    // The same call again answers as the first time and sends nothing more.
    let again = world
        .named("call-1", "send_message", message.clone())
        .unwrap();
    assert_eq!(again, sent);
    assert_eq!(world.sent(), 1);
    // Another call with the same words is a message of its own.
    let other = world.named("call-2", "send_message", message).unwrap();
    assert_queued(&other);
    assert_eq!(world.sent(), 2);
}

#[test]
fn a_call_the_relay_gave_up_on_before_it_began_sends_nothing() {
    let mut world = World::on();
    world.check_in(QUIET);
    // The relay stopped waiting while the call still waited its turn.
    assert_eq!(world.result_of("call-1"), json!({"found": false}));
    let late = world.named(
        "call-1",
        "send_message",
        json!({"to":QUIET,"text":"Run the tests"}),
    );
    assert!(late.unwrap_err().contains("nothing was sent"));
    assert_eq!(world.sent(), 0);
    assert_eq!(world.result_of("call-1"), json!({"found": false}));
}

#[test]
fn a_start_found_by_its_call_names_the_session_it_started() {
    let mut world = World::on();
    let started = world
        .named(
            "call-1",
            "start_session",
            json!({"client":"claude","text":"Run the whole suite"}),
        )
        .unwrap();
    assert_eq!(started["state"], "started");
    assert!(started["id"].is_string());
    assert_eq!(started["sessionId"], STARTED);
    let found = world.result_of("call-1");
    assert_eq!(found["result"], started);
}

#[test]
fn a_message_sent_by_an_unnamed_call_keeps_no_call_in_the_journal() {
    let mut world = World::on();
    world.check_in(QUIET);
    world.send(("codex", CODEX), QUIET, "Run the tests");
    let journal = world.fixture.root.join("data/messaging/messages.json");
    let journal = std::fs::read_to_string(journal).unwrap();
    assert!(!journal.contains("\"call\""), "{journal}");
}

#[test]
fn call_result_and_sent_messages_answer_without_looking_up_live_extras() {
    let mut world = World::on();
    // A Codex desktop thread open outside the 24-hour snapshot: listing
    // sessions looks up its head, which waits on the application's data.
    let old = "01a10000-0000-7000-8000-000000000001";
    let locks = world.fixture.home().join(".codex/thread-writer-locks");
    std::fs::create_dir_all(&locks).unwrap();
    let lock = std::fs::File::create(locks.join(format!("{old}.lock"))).unwrap();
    lock.lock().unwrap();
    world.transcripts.sessions.lock().unwrap().insert(
        old.into(),
        json!({"id": old, "source": "codex", "title": "Older desktop thread", "parentId": null}),
    );
    let calls = world.transcripts.calls.clone();
    let lookups = || calls.load(AtomicOrdering::SeqCst);
    let found = world.result_of("call-unknown");
    assert_eq!(found, json!({"found": false}));
    let sent = world
        .named("call-2", "list_messages", json!({"direction":"sent"}))
        .unwrap();
    assert_eq!(sent["count"], 0, "{sent}");
    assert_eq!(lookups(), 0, "the journal alone answers both");
    let _ = world.named("call-3", "list_sessions", json!({})).unwrap();
    assert_eq!(lookups(), 1, "listing sessions still looks the thread up");
}

#[test]
fn a_reply_sent_twice_by_one_call_is_tracked_once_by_both_parties() {
    let mut world = World::on();
    let sent = world.send(("claude", CLAUDE), CODEX, "Review");
    let args = json!({"reply_to":sent["id"],"text":"Ready"});
    let reply = world
        .named("reply-1", "reply_message", args.clone())
        .unwrap();
    assert_queued(&reply);
    assert_eq!(
        world.named("reply-1", "reply_message", args).unwrap(),
        reply
    );
    assert_eq!(world.result_of("reply-1")["result"], reply);
    assert_eq!(world.sent(), 2);
    let caller = Some(("claude", CLAUDE));
    let incoming = world.raw(caller, "list_messages", json!({"direction":"received"}));
    assert_eq!(incoming["count"], 1);
    assert_eq!(incoming["messages"][0]["replyTo"], sent["id"]);
    assert!(!incoming.to_string().contains("Ready"));
    let status = world.raw(caller, "get_message", json!({"id":sent["id"]}));
    assert_eq!(status["reply"]["id"], reply["id"]);
    assert_eq!(status["reply"]["text"], "Ready");
    assert_eq!(status["reply"]["delivery"], "queued");
    let received = world.raw(caller, "get_message", json!({"id":reply["id"]}));
    assert_eq!(received["text"], "Ready");
    world.messaging.drop_old_replies(4_000_000_000_000);
    let older = world.raw(caller, "get_message", json!({"id":sent["id"]}));
    assert!(older["reply"]["text"].is_null());
    assert_eq!(older["reply"]["id"], reply["id"]);
    let other = Some(("claude", QUIET));
    for id in [&sent["id"], &reply["id"]] {
        assert_eq!(
            world.raw(other, "get_message", json!({"id":id}))["code"],
            "unknownMessage"
        );
    }
    let first = world.raw(caller, "list_messages", json!({"limit":1}));
    let next = world.raw(
        caller,
        "list_messages",
        json!({"offset":first["nextOffset"]}),
    );
    assert_eq!(first["messages"][0]["id"], reply["id"]);
    assert_eq!(next["messages"][0]["id"], sent["id"]);
    assert_eq!(world.raw(other, "list_messages", json!({}))["count"], 0);
}

#[test]
fn a_finished_turn_and_an_explicit_reply_are_separate_facts() {
    let (mut world, id, sent) = ended_without_reply();
    world.maintain(sent + 5_000);
    let status = world.raw(Some(("claude", CLAUDE)), "get_message", json!({"id":id}));
    assert_eq!(status["reply"]["state"], "endedWithoutReply", "{status}");
    assert!(status["execution"]["endedAtMs"].is_number(), "{status}");
    assert!(status["repliedBy"].is_null());
}

#[test]
fn remote_reply_is_collected_only_by_its_origin() {
    let mut world = World::on();
    let caller = Some(("lan", "lan:mac:codex:origin"));
    let sent = world.raw(
        caller,
        "send_message",
        json!({"to":CODEX,"text":"Review","require_reply":true}),
    );
    assert!(sent["id"].is_string(), "{sent}");
    let reply = world.raw(
        Some(("codex", CODEX)),
        "reply_message",
        json!({"reply_to":sent["id"],"text":"build done"}),
    );
    assert_eq!(reply["state"], "kept", "{reply}");
    let flights = flown(&world);
    assert_eq!(flights.len(), 2);
    assert_eq!(flights[0]["from"], "lan:mac");
    assert_eq!(flights[1]["to"], "lan:mac");
    assert!(flights.iter().all(|f| f["fromLeft"] == true));
    let args = json!({"id":sent["id"]});
    assert!(!world
        .raw(
            Some(("lan", "lan:other:codex:origin")),
            "get_message",
            args.clone()
        )
        .to_string()
        .contains("build done"));
    let result = world.raw(caller, "get_message", args);
    assert!(result.to_string().contains("build done"), "{result}");
}

#[test]
fn remote_start_is_labelled_and_respects_target_folders() {
    let mut world = World::on();
    world.snapshot["settings"]["agentMessagesAsUser"] = json!(true);
    let caller = Some(("lan", "lan:mac:codex:origin"));
    let refused = world.raw(
        caller,
        "start_session",
        json!({"client":"claude","text":"build","folder":"/not-offered"}),
    );
    assert_eq!(refused["state"], "refused");
    assert!(world.fixture.fake.calls.lock().unwrap().is_empty());
    let started = world.raw(
        caller,
        "start_session",
        json!({"client":"claude","text":"build","folder":"~/project","require_reply":true}),
    );
    assert_eq!(started["state"], "started", "{started}");
    let call = world.fixture.fake.calls.lock().unwrap()[0].clone();
    assert!(call
        .iter()
        .any(|arg| arg.contains("Agent HUD LAN") && arg.contains("lan:mac:codex:origin")));
}
