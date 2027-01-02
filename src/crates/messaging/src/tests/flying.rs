//! A sending call hands its words over with the messages' lock let go
//! (Open #192): other calls answer meanwhile, and what one lock gave stays.
use super::*;

const NOW: i64 = 1_792_600_000_000;

impl World {
    /// The first step of a call named `call` from the Codex session.
    fn begin(&mut self, call: &str, name: &str, arguments: Value) -> Step {
        let query = self.transcripts.query();
        let host = Host {
            snapshot: &self.snapshot,
            query: &query,
            conversations: None,
        };
        match self.messaging.begin(
            &json!({
                "name": name,
                "arguments": arguments,
                "call": call,
                "caller": {"client":"codex","sessionId":CODEX,"turnId":null},
            }),
            &host,
            NOW,
        ) {
            Step::Read(read) => Step::Answer(read.run(&host)),
            step => step,
        }
    }
    fn deliver(&mut self, step: Step) -> Value {
        let Step::Deliver(pending) = step else {
            panic!("expected a delivery");
        };
        let delivered = pending.deliver(NOW);
        self.messaging.finish(*pending, delivered).unwrap()
    }
}

fn waits(step: &Step) -> bool {
    matches!(step, Step::Wait)
}

#[test]
fn other_calls_answer_while_a_message_is_handed_over() {
    let mut world = World::on();
    world.check_in(QUIET);
    let first = world.begin("c1", "send_message", json!({"to":QUIET,"text":"One"}));
    assert!(matches!(first, Step::Deliver(_)));
    // Listing and sending elsewhere do not wait for it.
    let listed = world.begin("", "list_sessions", json!({}));
    assert!(matches!(listed, Step::Answer(Ok(_))));
    let elsewhere = world.begin(
        "c3",
        "send_message",
        json!({"to":CLAUDE,"text":"Elsewhere"}),
    );
    assert_queued(&world.deliver(elsewhere));
    // The same call, its result, and the next message into that session wait.
    assert!(waits(&world.begin(
        "c1",
        "send_message",
        json!({"to":QUIET,"text":"One"})
    )));
    assert!(waits(&world.begin("c1", "call_result", Value::Null)));
    assert!(waits(&world.begin(
        "c2",
        "send_message",
        json!({"to":QUIET,"text":"Two"})
    )));
    assert_queued(&world.deliver(first));
}

#[test]
fn a_call_that_comes_again_after_its_delivery_sends_once_and_in_order() {
    let mut world = World::on();
    world.check_in(QUIET);
    let first = world.begin("c1", "send_message", json!({"to":QUIET,"text":"One"}));
    world.deliver(first);
    // Asked again, it answers from the journal and sends nothing more.
    let again = world.begin("c1", "send_message", json!({"to":QUIET,"text":"One"}));
    let Step::Answer(Ok(answer)) = again else {
        panic!("expected the first answer");
    };
    assert_queued(&answer);
    let Step::Answer(Ok(found)) = world.begin("c1", "call_result", Value::Null) else {
        panic!("expected the call's result");
    };
    assert_eq!(found["found"], true);
    let second = world.begin("c2", "send_message", json!({"to":QUIET,"text":"Two"}));
    world.deliver(second);
    let calls = world
        .messaging
        .journal
        .messages()
        .filter_map(|m| m.call.clone())
        .collect::<Vec<_>>();
    assert_eq!(calls, ["c1", "c2"]);
}

#[test]
fn a_start_runs_outside_the_lock_and_names_its_session() {
    let mut world = World::on();
    let start = world.begin(
        "s1",
        "start_session",
        json!({"client":"claude","text":"Begin"}),
    );
    assert!(matches!(start, Step::Deliver(_)));
    assert!(waits(&world.begin("s1", "call_result", Value::Null)));
    let listed = world.begin("", "list_sessions", json!({}));
    assert!(matches!(listed, Step::Answer(Ok(_))));
    let answer = world.deliver(start);
    let kept = world.messaging.journal.messages().last().unwrap().clone();
    assert_eq!(kept.call.as_deref(), Some("s1"));
    assert_eq!(answer["delivered"], json!(kept.state != "refused"));
}

/// A slow read has no borrow of the journal. Exercise the same begin / deliver /
/// finish boundary as the host, including a duplicate and a same-target send.
fn during_read(world: &mut World) {
    let recent = world.call(None, "list_sessions", json!({"client":"codex"}));
    assert_eq!(recent["sessions"][0]["id"], CODEX);
    let send = json!({"to":QUIET,"text":"One"});
    let first = world.begin("c1", "send_message", send.clone());
    assert!(waits(&world.begin("c1", "send_message", send.clone())));
    assert!(waits(&world.begin(
        "c2",
        "send_message",
        json!({"to":QUIET,"text":"Two"})
    )));
    let receipt = world.deliver(first);
    assert_queued(&receipt);
    let Step::Answer(Ok(again)) = world.begin("c1", "send_message", send) else {
        panic!("expected the same receipt");
    };
    assert_eq!(again["id"], receipt["id"]);
    let Step::Answer(Ok(found)) = world.begin("c1", "call_result", Value::Null) else {
        panic!("missing receipt");
    };
    assert_eq!(found["found"], true);
    let id = receipt["id"].as_str().unwrap();
    let status = world.raw(Some(("codex", CODEX)), "get_message", json!({"id":id}));
    assert_eq!(status["id"], id, "{status}");
    let reply = world.call(
        Some(("claude", QUIET)),
        "reply_message",
        json!({"reply_to":id,"text":"Done"}),
    );
    assert_queued(&reply);
    assert_eq!(world.replied_by(id).as_deref(), reply["id"].as_str());
    assert_eq!(world.codex.0.lock().unwrap().len(), 1);
    assert_eq!(world.messaging.journal.messages().count(), 2);
}

fn plan_read(world: &mut World, name: &str, args: Value) -> Box<Read> {
    let host = Host {
        snapshot: &world.snapshot,
        query: &|_, _| panic!("query under the message lock"),
        conversations: None,
    };
    let Step::Read(read) =
        world
            .messaging
            .begin(&json!({"name":name,"arguments":args}), &host, NOW)
    else {
        panic!("expected a detached read");
    };
    read
}

#[test]
fn slow_index_allows_discovery_delivery_and_reply() {
    let mut world = World::on();
    world.check_in(QUIET);
    world.snapshot["settings"]["hudTools"] = json!(true);
    let read = plan_read(
        &mut world,
        "list_sessions",
        json!({"scope":"all","client":"codex"}),
    );
    let snapshot = world.snapshot.clone();
    let (entered, waiting) = std::sync::mpsc::channel();
    let (release, permit) = std::sync::mpsc::channel();
    let task = std::thread::spawn(move || {
        let query = |method: &str, args: Value| {
            assert_eq!(method, "sessions");
            assert_eq!(args["source"], "codex");
            entered.send(()).unwrap();
            permit.recv_timeout(Duration::from_secs(15)).unwrap();
            Ok(json!({"items":[snapshot["sessions"][1]],"nextOffset":17}))
        };
        read.run(&Host {
            snapshot: &snapshot,
            query: &query,
            conversations: None,
        })
    });
    waiting.recv_timeout(Duration::from_secs(10)).unwrap();
    during_read(&mut world);
    // Change a preference while the older query is still reading the index.
    world.snapshot["settings"]["agentMessagesAsUser"] = json!(true);
    let current = world.raw(None, "list_sessions", json!({}));
    assert_eq!(current["sendsAs"], "user");
    release.send(()).unwrap();
    let result = task.join().unwrap().unwrap();
    assert_eq!(result["sendsAs"], "labelled");
    assert!(world.messaging.preferences.as_user);
    assert_eq!(result["nextOffset"], 17);
    assert_eq!(result["sessions"][0]["id"], CODEX);
}

#[cfg(unix)]
#[test]
fn slow_models_allow_discovery_delivery_and_reply() {
    use std::os::unix::fs::PermissionsExt;
    let mut world = World::on();
    world.check_in(QUIET);
    let path = world.fixture.config().codex_executable.unwrap();
    let entered = world.fixture.root.join("reading-models");
    let release = world.fixture.root.join("continue-models");
    std::fs::write(&path,format!(r#"#!/usr/bin/env python3
import json,sys,time,os
for line in sys.stdin:
    req=json.loads(line)
    if 'id' not in req: continue
    if req['method']=='model/list':
        open({entered:?}, 'w').close()
        deadline=time.monotonic()+15
        while not os.path.exists({release:?}):
            if time.monotonic() > deadline: sys.exit(1)
            time.sleep(.01)
    print(json.dumps(dict(id=req['id'],result=dict(data=[dict(id='probe',model='probe')]))),flush=True)
"#)).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let read = plan_read(&mut world, "list_models", json!({"client":"codex"}));
    let snapshot = world.snapshot.clone();
    let task = std::thread::spawn(move || {
        read.run(&Host {
            snapshot: &snapshot,
            query: &|_, _| panic!("unexpected index query"),
            conversations: None,
        })
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !entered.exists() {
        assert!(
            !task.is_finished() && std::time::Instant::now() < deadline,
            "model lookup never reached the fixture"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    during_read(&mut world);
    assert!(!task.is_finished());
    std::fs::write(release, "").unwrap();
    let result = task.join().unwrap().unwrap();
    assert_eq!(result["clients"][0]["client"], "codex");
    assert!(
        result["clients"][0]["models"].to_string().contains("probe"),
        "{result}"
    );
}
