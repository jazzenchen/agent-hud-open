//! What a product's store is told of the messages (`exchanges`).
use super::*;
use crate::exchanges::{reason, Exchange, Exchanges, Teller};

#[derive(Default)]
struct Store(Mutex<Vec<(Exchange, Option<String>)>>);
impl Exchanges for Store {
    fn changed(&self, exchange: &Exchange, words: Option<&str>) {
        let told = (exchange.clone(), words.map(str::to_owned));
        self.0.lock().unwrap().push(told);
    }
}
impl Store {
    fn take(&self) -> Vec<(Exchange, Option<String>)> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}
fn kept(world: &mut World) -> Arc<Store> {
    let store = Arc::new(Store::default());
    world.messaging.journal.keep(Teller::new(store.clone()));
    store
}

#[test]
fn a_message_is_told_with_its_words_once_and_again_as_it_is_answered() {
    let mut world = World::on();
    let store = kept(&mut world);
    world.send(("codex", CODEX), CLAUDE, "Look at the login");
    let told = store.take();
    assert_eq!(told.len(), 1, "{told:?}");
    let (sent, words) = &told[0];
    // The sender's own words, without Agent HUD's label.
    assert_eq!(words.as_deref(), Some("Look at the login"));
    assert_eq!((&*sent.from.client, &*sent.to.client), ("codex", "claude"));
    assert_eq!((&*sent.state, &sent.reason), ("queued", &None));

    world.call(
        Some(("claude", CLAUDE)),
        "send_message",
        json!({"reply_to": sent.id, "text": "Fixed"}),
    );
    let told = store.take();
    let reply = told.iter().find(|(_, words)| words.is_some()).unwrap();
    assert_eq!(reply.0.reply_to.as_deref(), Some(&*sent.id));
    let parent = told.iter().find(|(told, _)| told.id == sent.id).unwrap();
    assert_eq!(parent.0.replied_by.as_deref(), Some(&*reply.0.id));
    assert_eq!(parent.1, None, "the words come once");

    // Saved again with nothing changed, nothing is told.
    world.messaging.journal.save();
    assert!(store.take().is_empty());
    // A store opened later hears of both, without their words.
    let later = kept(&mut world).take();
    assert_eq!(later.len(), 2);
    assert!(later.iter().all(|(_, words)| words.is_none()));
    // The journal still keeps no words.
    let journal = world.fixture.root.join("data/messaging/messages.json");
    let journal = std::fs::read_to_string(journal).unwrap();
    assert!(!journal.contains("Look at the login"), "{journal}");
}

#[test]
fn one_refused_before_it_had_a_record_is_told_with_its_code() {
    let mut world = World::on();
    let store = kept(&mut world);
    let arguments = json!({"to":"nobody","text":"Are you there?"});
    let call = |world: &mut World| {
        let query = world.transcripts.query();
        let host = Host {
            snapshot: &world.snapshot,
            query: &query,
            conversations: None,
        };
        let params = json!({"name":"send_message","arguments":arguments,"call":"call-1",
            "caller":{"client":"codex","sessionId":CODEX,"turnId":null}});
        world.messaging.call(&params, &host, 1_792_600_000_000)
    };
    let answer = call(&mut world).unwrap();
    assert_eq!(answer["delivered"], false);
    assert!(answer["code"].is_null(), "the agent is told no code");
    call(&mut world).unwrap();
    let told = store.take();
    assert_eq!(told.len(), 2);
    assert_eq!(told[0].0.id, told[1].0.id, "the same call is one message");
    let (refused, words) = &told[0];
    assert_eq!(words.as_deref(), Some("Are you there?"));
    assert_eq!(refused.reason.as_deref(), Some(reason::UNKNOWN));
    assert_eq!(
        (&*refused.state, &*refused.to.session_id),
        ("refused", "nobody")
    );
    assert_eq!(refused.from.session_id, CODEX);

    // Claude takes none from other agents: still the sender's message, refused.
    world.snapshot["settings"]["agentSwitches"] = json!({"claude.agents": false});
    let answer = world.send(("codex", CODEX), CLAUDE, "Hello");
    assert_eq!(answer["delivered"], false);
    let told = store.take();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0.reason.as_deref(), Some("messagesOff"));
}

#[test]
fn a_hook_that_could_not_read_its_queue_is_told_on_the_message_that_waits() {
    let mut world = World::on();
    world.send(("codex", CODEX), CLAUDE, "Look at the login");
    let waiting = world.newest().unwrap();
    let cursor = |id: &str, session: &str| Message {
        id: id.into(),
        to: Party {
            client: "cursor".into(),
            session_id: session.into(),
            title: None,
        },
        state: "queued".into(),
        ..waiting.clone()
    };
    world
        .messaging
        .journal
        .add(cursor("m-first", "s1"), "First");
    world
        .messaging
        .journal
        .add(cursor("m-second", "s1"), "Second");
    world
        .messaging
        .journal
        .add(cursor("m-other", "s2"), "Other");
    let store = kept(&mut world);
    store.take();
    let key = delivery::hook_session_key(Provider::Cursor, "s1").unwrap();
    let failures = world.clients.take_hook_failures();
    assert!(failures.is_empty());
    let folder = world
        .fixture
        .root
        .join("client-receipts/hook-channel/failures");
    std::fs::create_dir_all(&folder).unwrap(); // plain directory
    std::fs::write(folder.join(format!("{key}.json")), "null").unwrap();
    assert!(world.messaging.note_hook_failures());
    world.messaging.journal.save();
    let told = store.take();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0.id, "m-first");
    assert_eq!(told[0].0.state, "queued");
    assert_eq!(told[0].0.reason.as_deref(), Some(reason::HOOK_FAILED));
    assert!(!world.messaging.note_hook_failures(), "it is read once");
}

/// One that waits for the person is told as one message throughout: held
/// with its code, never as a refusal of its own as well, then as they send it.
#[test]
fn a_held_message_is_told_once_as_held_and_again_as_it_goes_on() {
    let mut world = World::on();
    let store = kept(&mut world);
    let answer = world.send(("codex", CODEX), QUIET, "Are you there?");
    waits(&answer, "/reload-plugins");
    assert!(answer["code"].is_null(), "the agent is told no code");
    let told = store.take();
    assert_eq!(told.len(), 1, "{told:?}");
    let (held, words) = &told[0];
    assert_eq!(json!(held.id), answer["id"]);
    assert_eq!(words.as_deref(), Some("Are you there?"));
    assert_eq!(held.state, "held");
    assert_eq!(held.reason.as_deref(), Some(reason::UNREACHABLE));
    // The same words again are that message, and nothing more is told.
    world.send(("codex", CODEX), QUIET, "Are you there?");
    assert!(store.take().is_empty());

    world.check_in(QUIET);
    let id = held.id.clone();
    world.act(&id, "queue", 1_792_600_060_000).unwrap();
    let told = store.take();
    let states = told
        .iter()
        .map(|(told, words)| (&*told.state, &told.reason, words));
    assert_eq!(states.collect::<Vec<_>>(), [("queued", &None, &None)]);
    assert_eq!(told[0].0.id, id);

    let other = world.send(
        ("claude", CLAUDE),
        "aaaaaaaa-0000-4000-8000-0000000000a9",
        "Hi",
    );
    assert_eq!(other["state"], "refused", "{other}");
    assert_eq!(store.take().len(), 1, "a refusal is still told as one");
}

#[test]
fn what_the_person_decides_is_told_with_its_code() {
    let mut world = World::on();
    let store = kept(&mut world);
    let answer = world.send(("codex", CODEX), QUIET, "Are you there?");
    store.take();
    let id = answer["id"].as_str().unwrap().to_owned();
    world.act(&id, "cancel", 1_792_600_060_000).unwrap();
    let told = store.take();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!((&*told[0].0.id, &*told[0].0.state), (&*id, "cancelled"));
    assert_eq!(told[0].0.reason.as_deref(), Some("cancelled"));

    // One that may have gone in is uncertain, not held.
    let sent = world.send(("claude", CLAUDE), CODEX, "To a slow app");
    assert_eq!(sent["delivered"], Value::Null, "{sent}");
    let told = store.take();
    let (sent, _) = told
        .iter()
        .find(|(told, _)| json!(told.id) == sent["id"])
        .unwrap();
    assert_eq!(sent.state, "uncertain");
    assert_eq!(sent.reason.as_deref(), Some("mayHaveRun"));
}

/// Past the most that are kept, it is a refusal, told with its code.
#[test]
fn one_refused_for_want_of_room_is_told_as_refused() {
    let mut world = World::on();
    for number in 0..100 {
        world.send(("codex", CODEX), QUIET, &format!("Message {number}"));
    }
    let store = kept(&mut world);
    store.take();
    let sent = world.send(("codex", CODEX), QUIET, "One more");
    assert_eq!(sent["waitsForUser"], Value::Null, "{sent}");
    let told = store.take();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0.state, "refused");
    assert_eq!(told[0].0.reason.as_deref(), Some(reason::UNREACHABLE));
}
