//! Kimi Code through its KAP server, against a stand-in in the fixture's own
//! Kimi folder (`kap::stand_in`): agents wake an idle session and start one
//! while the person has its route on and Kimi Code runs, and never over ACP,
//! whose fake stays beside it here and is never spoken to.
use super::*;
use agent_hud_platform::delivery::route;
use agent_hud_platform::kap::stand_in::{self, StandIn};

/// Kimi Code's route, on.
fn on() -> Access {
    Access::with_route(route::find("kimi", "kap"))
}

/// A world with one idle Kimi session, and a KAP server in its Kimi folder
/// when `running`: else only the folder Kimi keeps it in.
fn world(access: Access, running: bool) -> (World, Arc<Fake>, Option<StandIn>) {
    let (mut world, fake) = world_by(Offers::default(), access);
    let kimi = world.fixture.root.join("kimi-code");
    let server = if running {
        Some(StandIn::start(
            &kimi,
            "kimi-code-desktop",
            stand_in::desktop,
        ))
    } else {
        std::fs::create_dir_all(kimi.join("server").join("instances")).unwrap(); // plain directory
        None
    };
    (world.clients, world.messaging) = World::run(
        &world.fixture,
        (false, &[], access, Some(&fake)),
        &world.codex,
        (&world.followed, &world.flights),
    );
    (world, fake, server)
}

#[test]
fn a_message_to_an_idle_kimi_session_goes_in_over_kap() {
    if !agent_hud_platform::hooks::launches_here("kimi") {
        return;
    }
    let (mut world, fake, server) = world(on(), true);
    let server = server.unwrap();
    let (reachable, reason) = world.listed(KIMI);
    assert_eq!(reachable, true, "{reason}");
    assert!(reason.contains("Kimi Code app or kimi web"), "{reason}");
    let sent = world.send(("claude", CLAUDE), KIMI, "Look at the tests");
    assert_eq!(sent["delivered"], true, "{sent}");
    world.maintain(LOOK);
    let id = sent["id"].as_str().unwrap();
    assert_eq!(world.message(id).state, "started");
    let prompts = server.prompts();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].0, "session_1");
    assert!(prompts[0].1.contains("Look at the tests"));
    assert_eq!(world.stop_hook_takes(), None);
    assert!(fake.log().is_empty(), "{:?}", fake.log());
}

#[test]
fn with_no_kimi_code_open_a_message_waits_and_a_start_is_refused() {
    if !agent_hud_platform::hooks::launches_here("kimi") {
        return;
    }
    let (mut world, fake, _) = world(on(), false);
    let (reachable, reason) = world.listed(KIMI);
    assert_eq!(reachable, Value::Null);
    assert!(reason.contains("Open Kimi Code first"), "{reason}");
    let id = world.queue(KIMI, "Look at the tests");
    world.maintain(LOOK);
    assert_eq!(world.message(&id).state, "queued");
    let start = json!({"client": "kimi", "text": "Port the parser"});
    let refused = world.call(Some(("claude", CLAUDE)), "start_session", start);
    assert_eq!(refused["delivered"], false, "{refused}");
    let reason = refused["reason"].as_str().unwrap();
    assert!(reason.contains("Open Kimi Code first"), "{reason}");
    assert!(fake.log().is_empty(), "{:?}", fake.log());
    // Its stop hook still takes it when a turn ends.
    assert!(world.stop_hook_takes().is_some());
}

#[test]
fn with_the_route_off_nothing_reaches_kimi_code() {
    if !agent_hud_platform::hooks::launches_here("kimi") {
        return;
    }
    let (mut world, fake, server) = world(Access::BUILT_IN, true);
    let server = server.unwrap();
    let (reachable, reason) = world.listed(KIMI);
    assert_eq!(reachable, Value::Null);
    assert!(reason.contains("KAP route"), "{reason}");
    let id = world.queue(KIMI, "Look at the tests");
    world.maintain(LOOK);
    assert_eq!(world.message(&id).state, "queued");
    let start = json!({"client": "kimi", "text": "Port the parser"});
    let refused = world.call(Some(("claude", CLAUDE)), "start_session", start);
    assert_eq!(refused["delivered"], false, "{refused}");
    let words = words::closed(Language::En, delivery::Why::Off, Use::Starts, "kimi");
    assert_eq!(refused["reason"], words);
    assert!(words.contains("Kimi Code's KAP server"), "{words}");
    assert!(server.requests().is_empty(), "{:?}", server.requests());
    assert!(fake.log().is_empty(), "{:?}", fake.log());
}

#[test]
fn start_session_starts_a_kimi_session_over_kap() {
    let (mut world, fake, server) = world(on(), true);
    let server = server.unwrap();
    let list = world.call(Some(("claude", CLAUDE)), "list_sessions", json!({}));
    assert!(
        list["startFolders"]["kimi"].is_object(),
        "{}",
        list["startFolders"]
    );
    let start = json!({"client": "kimi", "text": "Port the parser"});
    let started = world.call(Some(("claude", CLAUDE)), "start_session", start);
    assert_eq!(started["delivered"], true, "{started}");
    assert_eq!(started["sessionId"], "kimi:session_new:main");
    let made = server.requests();
    assert!(made
        .iter()
        .any(|r| r.method == "POST" && r.path == "/api/v1/sessions"));
    let prompts = server.prompts();
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].1.contains("Port the parser"));
    // It names no model: Kimi starts in its own.
    let named = json!({"client": "kimi", "text": "Again", "model": "kimi-k2"});
    let refused = world.call(Some(("claude", CLAUDE)), "start_session", named);
    assert_eq!(refused["delivered"], false, "{refused}");
    assert_eq!(server.prompts().len(), 1);
    assert!(fake.log().is_empty(), "{:?}", fake.log());
}
