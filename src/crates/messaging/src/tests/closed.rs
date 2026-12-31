//! A client Agent HUD has closed (`delivery::Access`), as Antigravity is
//! until the person turns on a route to it: no words go into its sessions,
//! whoever sends them, and no session of it starts. Its own messages still
//! go, and a reply to one is kept for it to pick up (`tests/pick_up.rs`).
use super::*;
use agent_hud_platform::delivery::{route, Route};

const REASON: &str = "Antigravity is off until the user turns on a route to it in Agent HUD (Settings → Agents → Antigravity), which explains its risks first.";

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
    assert_eq!(row["delivery"]["status"], "unavailable");
    assert_eq!(row["delivery"]["message"], REASON);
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
    assert_eq!(
        started,
        json!({"id":started["id"],"state":"refused","code":"closed","delivered": false, "reason": REASON})
    );
    let models = world.raw(claude, "list_models", json!({"client":"antigravity"}));
    assert_eq!(models["clients"][0]["reason"], REASON);
    assert_eq!(models["clients"][0]["perMessage"], false);
    assert_eq!(
        world
            .messaging
            .journal
            .messages()
            .map(|m| m.state.as_str())
            .collect::<Vec<_>>(),
        ["held", "refused"]
    );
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
    /// With no route on.
    fn off_every_route() -> Self {
        let preferences = Preferences {
            enabled: true,
            ..every_message_asks()
        };
        let mut world = Self::build(preferences, false, &[], Access::with_route(None));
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

/// A desktop session cannot use a managed CLI's route.
#[test]
fn the_agy_route_explains_why_a_desktop_session_cannot_take_messages() {
    let mut world = World::on_route("agy");
    let row = world.antigravity_row();
    assert_eq!(row["delivery"]["status"], "unavailable");
    assert_eq!(row["delivery"]["reason"], "languageServerOff");
    let absent = row["delivery"]["message"].as_str().unwrap();
    assert!(absent.contains("Language Server"));
    let claude = Some(("claude", CLAUDE));
    let sent = world.raw(
        claude,
        "send_message",
        json!({"to":ANTIGRAVITY,"text":"Plan it"}),
    );
    waits(&sent, absent);
    assert_eq!(sent["code"], "languageServerOff");
    let answer = world.user_send(
        json!({"kind":"session","client":"antigravity","sessionId":ANTIGRAVITY}),
        "Plan it",
    );
    assert_eq!(
        (&answer["state"], &answer["reason"]),
        (&json!("refused"), &json!(absent))
    );
    // A model is named for no message there, and none is looked up, which
    // would start `agy`.
    let named = json!({"to":ANTIGRAVITY,"text":"Plan it","model":"gemini-4-neon-high"});
    let sent = world.raw(claude, "send_message", named);
    assert_eq!(sent["delivered"], false);
    // A session this server did not start, one of the apps', takes no
    // reply on this route: one it asks for is kept for it to pick up
    // (agent-hud-open#245).
    assert!(!world.messaging.takes_replies("antigravity", ANTIGRAVITY));
    let asked = json!({"to":CODEX,"text":"Review this"});
    let sent = world.raw(Some(("antigravity", ANTIGRAVITY)), "send_message", asked);
    assert_eq!(sent["replies"], "pickUp", "{sent}");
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
    let mut world = World::off_every_route();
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
    assert_eq!(actions, json!(["queue", "newSession", "open", "cancel"]));
}

#[test]
fn an_explicit_wait_for_the_language_server_plans_one_try_when_it_opens() {
    let mut world = World::on_route("agy");
    let sent = world.send(("claude", CLAUDE), ANTIGRAVITY, "Plan it");
    let id = sent["id"].as_str().unwrap();
    let held = world.messaging.held.get(id).unwrap();
    let (sent_at, tries) = (held.sent_at_ms, held.tries);
    world.act(id, "queue", sent_at + 1_000).unwrap();
    let waiting = world.shown();
    assert_eq!(waiting[0]["code"], "waiting");
    assert_eq!(waiting[0]["waitingFor"], "languageServerOff");
    world.maintain(sent_at + 5_000);
    assert_eq!(world.messaging.held.get(id).unwrap().tries, tries);

    let route = route::find("antigravity", "languageServer");
    (world.clients, world.messaging) = World::run(
        &world.fixture,
        (false, &[], Access::with_route(route), None),
        &world.codex,
        (&world.followed, &world.flights),
    );
    // A plan is enough. This test never contacts a real language server.
    assert_eq!(world.antigravity_row()["delivery"]["status"], "unknown");
    assert!(world.shown()[0]["waitingFor"].is_null());
    let query = world.transcripts.query();
    let host = Host {
        snapshot: &world.snapshot,
        query: &query,
        conversations: None,
    };
    let now = sent_at + 26 * 3_600_000;
    let planned = world.messaging.plan_maintenance(&host, now);
    assert_eq!(planned.len(), 1);
    let held = world.messaging.held.get(id).unwrap();
    assert_eq!(held.message.to.session_id, ANTIGRAVITY);
    assert_eq!(held.tries, tries + 1);
    assert!(world
        .messaging
        .plan_maintenance(&host, now + 1_000)
        .is_empty());
}

/// The language server's own gate refuses every call in a test, so nothing
/// here reaches one.
#[test]
fn the_language_servers_route_takes_messages_and_replies() {
    let mut world = World::on_route("languageServer");
    let row = world.antigravity_row();
    assert_eq!(
        (&row["delivery"]["status"], &row["delivery"]["message"]),
        (
            &json!("unknown"),
            &json!(words::antigravity_waits(Language::En))
        )
    );
    assert!(world.messaging.takes_replies("antigravity", ANTIGRAVITY));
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
        assert_eq!(world.messaging.waiting(), followed, "{sender}");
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

/// No agent starts a Kimi Code session while its KAP route is off, and the
/// reason says where the person turns it on, not that Kimi forbids it. Its stop hook still takes messages, even "as me", and their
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
        json!({"id":started["id"],"state":"refused","code":"closed","delivered": false, "reason": "Agent HUD starts Kimi Code sessions only once the user turns on Kimi Code's KAP server in Agent HUD (Settings → Agents → Kimi Code), which explains its risks first."})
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
    assert_queued(&sent);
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

#[test]
fn search_the_index_and_explain_why_the_desktop_is_unavailable() {
    let mut world = World::on_route("agy");
    world.snapshot["settings"]["hudTools"] = true.into();
    world.snapshot["language"] = json!("zh-Hans");
    let query = |method: &str, args: Value| {
        assert_eq!(method, "sessions");
        assert_eq!(
            args,
            json!({"source":"antigravity","scope":"all","search":"清理硬盘","limit":1,"agentPrioritized":true})
        );
        Ok(
            json!({"items":[{"id":ANTIGRAVITY,"source":"antigravity","clientId":"antigravity","title":"清理硬盘方法指南","state":"idle"}],"nextOffset":1}),
        )
    };
    let host = Host {
        snapshot: &world.snapshot,
        query: &query,
        conversations: None,
    };
    let mut request = json!({"name":"list_sessions","arguments":{"client":"antigravity","scope":"all","search":"清理硬盘","limit":1}});
    let result = world.messaging.call(&request, &host, 0).unwrap();
    let row = &result["sessions"][0];
    assert_eq!(row["app"], "desktop");
    assert_eq!(row["state"], "idle");
    assert_eq!(row["delivery"]["status"], "unavailable");
    assert_eq!(row["delivery"]["reason"], "languageServerOff");
    assert!(row["delivery"]["message"]
        .as_str()
        .unwrap()
        .contains("语言服务"));
    request["arguments"]["deliverable"] = true.into();
    let result = world.messaging.call(&request, &host, 0).unwrap();
    assert_eq!(result["sessions"], json!([]));
    assert_eq!(result["nextOffset"], 1);
    world.snapshot["settings"]["hudTools"] = false.into();
    let host = Host {
        snapshot: &world.snapshot,
        query: &|_, _| panic!("no index read"),
        conversations: None,
    };
    assert!(world
        .messaging
        .call(&request, &host, 0)
        .unwrap_err()
        .contains("HUD tools"));
}

#[test]
fn agent_projects_precede_newer_sessions_before_paging_unless_disabled() {
    let mut world = World::on();
    world.snapshot["sessions"] = json!([
        {"id":CODEX,"source":"codex","updatedAt":"2026-02-02","agentProject":false},
        {"id":CLAUDE,"source":"claude","updatedAt":"2026-01-01","agentProject":true}
    ]);
    for (args, id) in [
        (json!({"limit":1}), CLAUDE),
        (json!({"limit":1,"offset":1}), CODEX),
        (json!({"limit":1,"agentPrioritized":false}), CODEX),
    ] {
        let page = world.raw(None, "list_sessions", args);
        assert_eq!(page["sessions"][0]["id"], id);
    }
}

#[test]
fn search_live_targets_filters_before_paging_and_excludes_the_caller() {
    let mut world = World::on();
    let caller = Some(("codex", CODEX));
    let found = world.raw(
        caller,
        "list_sessions",
        json!({"deliverable":true,"client":"claude","search":"LOGIN","limit":1}),
    );
    assert_eq!(found["sessions"][0]["id"], CLAUDE);
    assert_eq!(found["sessions"][0]["delivery"]["status"], "available");
    assert!(found["nextOffset"].is_null());
    let own = world.raw(
        caller,
        "list_sessions",
        json!({"client":"codex","deliverable":true}),
    );
    assert_eq!(own["sessions"], json!([]));
    let unknown = World::on_route("languageServer").raw(
        caller,
        "list_sessions",
        json!({"client":"antigravity","deliverable":true}),
    );
    assert_eq!(unknown["sessions"], json!([]));
}

#[test]
fn codex_session_app_does_not_default_to_the_cli_engine() {
    let mut world = World::on();
    for (surface, app) in [
        ("desktop:codex", json!("desktop")),
        ("cli:iterm", json!("cli")),
        ("ide:vscode", json!("other")),
        ("others:codex", Value::Null),
    ] {
        world.snapshot["sessions"] = json!([
            {"id":CODEX,"source":"codex","clientId":"codex","surface":surface}
        ]);
        let page = world.raw(None, "list_sessions", json!({"client":"codex"}));
        assert_eq!(page["sessions"][0]["id"], CODEX);
        assert_eq!(page["sessions"][0]["app"], app);
    }
}
