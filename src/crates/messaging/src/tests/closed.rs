//! A client Agent HUD has closed (`delivery::Access`), as Antigravity is
//! until the person turns on a route to it: no words go into its sessions,
//! whoever sends them, and no session of it starts. Its own messages still
//! go, and ask for no reply.
use super::*;
use agent_hud_platform::delivery::{route, Route};

const REASON: &str = "Antigravity is off until the user turns on a route to it in Agent HUD (Settings → Agents → Antigravity → Route), which explains its risks first.";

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
    waits(&sent, REASON);
    let started = world.raw(
        claude,
        "start_session",
        json!({"client":"antigravity","text":"Plan it"}),
    );
    assert_eq!(started, json!({"delivered": false, "reason": REASON}));
    let models = world.raw(claude, "list_models", json!({"client":"antigravity"}));
    assert_eq!(models["clients"][0]["reason"], REASON);
    assert_eq!(models["clients"][0]["perMessage"], false);
    assert_eq!(world.messaging.journal.messages().count(), 1);
    let row = &world.messaging.held.rows()[0];
    let receipt = world
        .clients
        .receipt(Provider::Antigravity, ANTIGRAVITY, &row.message.id);
    assert!(receipt.unwrap().is_none());
}

impl World {
    /// With the person's route, and the sessions it finds.
    fn on_route(id: &str) -> Self {
        let route: Option<&'static Route> = route::find("antigravity", id);
        assert!(route.is_some());
        let preferences = Preferences {
            enabled: true,
            ..every_message_asks()
        };
        let mut world = Self::build(preferences, false, &[], Access::with_route(route));
        world.antigravity();
        world
    }
    fn antigravity_row(&mut self) -> Value {
        let listed = self.raw(Some(("claude", CLAUDE)), "list_sessions", json!({}));
        let rows = listed["sessions"].as_array().unwrap();
        let row = rows.iter().find(|row| row["id"] == ANTIGRAVITY);
        row.unwrap().clone()
    }
}

/// On the `agy` route neither an agent nor the person can send, and no reply
/// can come back; each place says so. A model named beside a message is not
/// looked up, which would start `agy`. New sessions and models are open.
#[test]
fn the_agy_route_takes_no_messages_and_says_so() {
    let mut world = World::on_route("agy");
    let reason = "Agent HUD can't send messages to Antigravity's sessions through agy, the route the user chose in Settings → Agents.";
    let row = world.antigravity_row();
    assert_eq!(
        (&row["reachable"], &row["reason"]),
        (&json!(false), &json!(reason))
    );
    // Its sender can put a model right, so that one goes back to it.
    let claude = Some(("claude", CLAUDE));
    let named = json!({"to":ANTIGRAVITY,"text":"Plan it","model":"gemini-4-neon-high"});
    let sent = world.raw(claude, "send_message", named);
    assert_eq!(sent, json!({"delivered": false, "reason": reason}));
    assert_eq!(world.messaging.journal.messages().count(), 0);
    // The other waits for the person, and no client is asked.
    let plain = json!({"to":ANTIGRAVITY,"text":"Plan it"});
    waits(&world.raw(claude, "send_message", plain), reason);
    let id = world.messaging.held.rows()[0].message.id.clone();
    let receipt = world
        .clients
        .receipt(Provider::Antigravity, ANTIGRAVITY, &id);
    assert!(receipt.unwrap().is_none());
    let answer = world.user_send(
        json!({"kind":"session","client":"antigravity","sessionId":ANTIGRAVITY}),
        "Plan it",
    );
    assert_eq!(
        (&answer["state"], &answer["reason"]),
        (&json!("refused"), &json!(reason))
    );
    assert_eq!(world.messaging.journal.messages().count(), 1);
    assert!(!world.messaging.takes_replies("antigravity"));
    for by in [By::Here, By::Remote, By::Agent] {
        for what in [Use::Starts, Use::Models] {
            let closed = world
                .messaging
                .closed("antigravity", what, by, Language::En);
            assert_eq!(closed, None, "{by:?} {what:?}");
        }
    }
    // Only `agy`'s absence here stops these, for an agent and the person.
    let missing = words::cannot_start(Language::En, "antigravity");
    let started = world.raw(
        Some(("claude", CLAUDE)),
        "start_session",
        json!({"client":"antigravity","text":"Plan it"}),
    );
    assert_eq!(started["reason"], missing);
    let new = json!({"kind":"new","client":"antigravity","folder":""});
    assert_eq!(world.user_send(new, "Plan it")["reason"], missing);
    let models = world.raw(
        Some(("claude", CLAUDE)),
        "list_models",
        json!({"client":"antigravity"}),
    );
    assert_eq!(models["clients"][0]["atStart"], true);
    assert_eq!(models["clients"][0]["perMessage"], false);
}

/// What waits can be sent once the person turns on a route that takes
/// messages, and only be cancelled before.
#[test]
fn a_waiting_message_follows_the_route_the_person_turns_on() {
    let mut world = World::on_route("agy");
    world.send(("claude", CLAUDE), ANTIGRAVITY, "Plan it");
    assert_eq!(world.shown()[0]["actions"], json!(["open", "cancel"]));
    let route = route::find("antigravity", "languageServer");
    (world.clients, world.messaging) = World::run(
        &world.fixture,
        (false, &[], Access::with_route(route), None),
        &world.codex,
        (&world.followed, &world.flights),
    );
    let actions = world.shown()[0]["actions"].clone();
    assert_eq!(actions, json!(["queue", "open", "cancel"]));
}

/// The language server's own gate refuses every call in a test, so nothing
/// here reaches one.
#[test]
fn the_language_servers_route_takes_messages_and_replies() {
    let mut world = World::on_route("languageServer");
    let row = world.antigravity_row();
    assert_eq!(
        (&row["reachable"], &row["reason"]),
        (&Value::Null, &json!(words::antigravity_waits(Language::En)))
    );
    assert!(world.messaging.takes_replies("antigravity"));
    let models = world.raw(
        Some(("claude", CLAUDE)),
        "list_models",
        json!({"client":"antigravity"}),
    );
    assert_eq!(models["clients"][0]["perMessage"], true);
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

    // An answer sent all the same waits for the person, with the reason.
    let reply = world.raw(
        Some(("codex", CODEX)),
        "send_message",
        json!({"reply_to":sent["id"],"text":"Looks right"}),
    );
    waits(&reply, REASON);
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

impl World {
    /// Who the hook channel's one message into `session` says asked for it.
    fn asked_by(&self, provider: Provider, session: &str) -> By {
        let channel = self.fixture.root.join("client-receipts/hook-channel");
        let key = delivery::hook_session_key(provider, session).unwrap();
        let file = std::fs::read_dir(channel.join("prompts").join(&key))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|kind| kind == "json"))
            .unwrap();
        let prompt: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        serde_json::from_value(prompt["by"].clone()).unwrap()
    }
}

/// No agent starts a Kimi Code session, and the reason is not put as Kimi's
/// own rule. Its stop hook still takes messages, even "as me", and their
/// files say an agent asked.
#[test]
fn an_agent_starts_no_kimi_session_and_still_sends_to_one() {
    let mut world = World::new(Preferences {
        enabled: true,
        as_user: true,
        ..Default::default()
    });
    let claude = Some(("claude", CLAUDE));
    let started = world.raw(
        claude,
        "start_session",
        json!({"client":"kimi","text":"Plan it"}),
    );
    assert_eq!(
        started,
        json!({"delivered": false, "reason": "Kimi Code's terms limit automated use, and its docs don't say whether other agents may start sessions this way. Agent HUD has turned this off for now."})
    );
    let waking = world
        .messaging
        .closed("kimi", Use::Wake, By::Agent, Language::En)
        .unwrap();
    assert!(
        waking.ends_with("Messages still go in when a turn ends."),
        "{waking}"
    );
    for by in [By::Here, By::Remote] {
        for what in [Use::Wake, Use::Starts] {
            let closed = world.messaging.closed("kimi", what, by, Language::En);
            assert_eq!(closed, None, "{by:?} {what:?}");
        }
    }

    // Where its hooks have no launch yet (Windows), no message goes in.
    if !agent_hud_platform::hooks::launches_here("kimi") {
        return;
    }
    let session = "kimi:session_a:main";
    let project = world.fixture.home().join("project");
    world.snapshot["sessions"].as_array_mut().unwrap().push(json!(
        {"id":session,"source":"kimi","title":"Plan","cwd":project,"state":"running","parentId":null,"updatedAt":"2026-10-22T00:58:00Z","liveFacts":{},"hooks":{"at":chrono::Utc::now().to_rfc3339(),"state":"running"}}
    ));
    let sent = world.raw(
        claude,
        "send_message",
        json!({"to":session,"text":"Plan it"}),
    );
    assert_eq!(sent["delivered"], true, "{sent}");
    assert_eq!(world.asked_by(Provider::Kimi, session), By::Agent);
}

/// What the person sends from the window is theirs, in the file too.
#[test]
fn the_persons_message_says_the_person_asked() {
    let mut world = World::new(Preferences::default());
    let project = world.fixture.home().join("project");
    world.snapshot["sessions"].as_array_mut().unwrap().push(json!(
        {"id":"pi:open","source":"pi","title":"Plan","cwd":project,"state":"idle","parentId":null,"updatedAt":"2026-10-22T00:58:00Z","liveFacts":{}}
    ));
    let sent = world.user_send(
        json!({"kind":"session","client":"pi","sessionId":"pi:open"}),
        "Look at this",
    );
    assert_ne!(sent["state"], "refused", "{sent}");
    assert_eq!(world.asked_by(Provider::Pi, "pi:open"), By::Here);
}
