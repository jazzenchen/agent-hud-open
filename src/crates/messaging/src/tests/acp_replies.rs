//! Follow a reply all the way from the MCP journal back to a managed CLI.
use super::*;
use agent_hud_platform::acp::fake::{Fake, Offers};

const RAW: &str = "2269bea1-0dfc-466b-a06b-8556241e0860";
const CLI: &str = "grok:2269bea1-0dfc-466b-a06b-8556241e0860";

fn session(world: &mut World, source: &str, id: &str) {
    let project = world.fixture.home().join("project");
    world.snapshot["sessions"].as_array_mut().unwrap().push(json!(
        {"id":id,"source":source,"title":"Review plan","cwd":project,"state":"idle","parentId":null,
        "updatedAt":"2026-10-22T00:58:00Z","liveFacts":{}}
    ));
}

#[test]
fn claude_replies_to_the_original_acp_conversation_then_queues_another_message() {
    for (provider, id) in [(Provider::Antigravity, ANTIGRAVITY), (Provider::Grok, CLI)] {
        let fake = Fake::new(Offers {
            ask: true,
            ..Offers::default()
        });
        let preferences = Preferences {
            enabled: true,
            ..every_message_asks()
        };
        let mut world = World::build_with(preferences, false, &[], Access::OPEN, Some(&fake));
        let raw = if provider == Provider::Grok {
            RAW
        } else {
            ANTIGRAVITY
        };
        let source = provider.as_str();
        world.fixture.managed_acp(&world.clients, provider, raw);
        session(&mut world, source, id);
        world.check_in(CLAUDE);
        let row = listed(&mut world, id);
        assert_eq!(row["delivery"]["status"], "available", "{row}");
        let ask = world.send((source, id), CLAUDE, "Please review.");
        assert_eq!(ask["state"], "queued", "{ask}");
        let answer = world.call(
            Some(("claude", CLAUDE)),
            "reply_message",
            json!({"text":"Looks good.", "reply_to":ask["id"]}),
        );
        assert_eq!(answer["state"], "started", "{answer} {:?}", fake.log());
        let more = world.send(("claude", CLAUDE), id, "One more thing.");
        assert_eq!(more["state"], "queued", "{more}");
        assert_eq!(fake.count(&format!("open {raw}")), 1);
        assert!(!fake.log().iter().any(|s| s.starts_with("new ")));
        world.clients.stop();
    }
}

#[test]
fn mcp_offers_the_grok_cli_catalog_and_starts_in_the_callers_workspace() {
    let fake = Fake::new(Offers::default());
    let preferences = Preferences {
        enabled: true,
        ..every_message_asks()
    };
    let mut world = World::build_with(preferences, false, &[], Access::BUILT_IN, Some(&fake));
    session(&mut world, "grok-cli", CLI);
    let dir = world.fixture.home().join(".grok");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("models_cache.json"), json!({"models":{
        "test":{"info":{"name":"Grok Test","reasoning_efforts":[{"label":"High","value":"high"}]}}
    }}).to_string()).unwrap();
    let claude = Some(("claude", CLAUDE));
    let list = world.call(claude, "list_sessions", json!({}));
    let start = &list["startFolders"]["grok-cli"];
    assert_eq!(start["folders"], json!(["~/project"]), "{start}");
    let catalog = world.call(claude, "list_models", json!({"client":"grok-cli"}));
    let choice = &catalog["clients"][0];
    for field in ["atStart", "reasoningEffortAtStart", "perMessage"] {
        assert_eq!(choice[field], true, "{field}: {catalog}");
    }
    assert_eq!(choice["models"][0]["id"], "test", "{catalog}");
    let result=world.call(claude,"start_session",json!({
        "client":"grok-cli","text":"Review changes","model":"test","reasoningEffort":"high","permission":"plan"
    }));
    assert_eq!(result["delivered"], true, "{result}");
    assert!(result["sessionId"]
        .as_str()
        .is_some_and(|id| id.starts_with("grok:")));
    for option in ["model test", "reasoning_effort high", "mode plan"] {
        assert_eq!(fake.count(&format!("set {option}")), 1, "{:?}", fake.log());
    }
    world.clients.stop();
}

#[test]
fn grok_build_is_discoverable_by_name_and_keeps_the_same_cursor_reply_address() {
    let mut world = World::new(Preferences {
        enabled: true,
        ..every_message_asks()
    });
    let id = format!("cursor:{RAW}");
    session(&mut world, "cursor", "cursor:another");
    session(&mut world, "cursor", &id);
    let row = world.snapshot["sessions"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap();
    row["clientId"] = json!("grok-build");
    row["client"] = json!("Grok Build");
    row["hooks"] = json!({"at":chrono::Utc::now().to_rfc3339(),"state":"idle"});
    let caller = Some(("claude", CLAUDE));
    let both = world.call(caller, "list_sessions", json!({"client":"cursor"}));
    assert_eq!(both["sessions"].as_array().unwrap().len(), 2);
    for query in [
        json!({"client":"grok-build"}),
        json!({"search":"Grok Build"}),
    ] {
        let answer = world.call(caller, "list_sessions", query);
        let rows = answer["sessions"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{answer}");
        assert_eq!(rows[0]["id"], id);
        assert_eq!(rows[0]["client"], "cursor");
        assert_eq!(rows[0]["clientId"], "grok-build");
        assert_eq!(rows[0]["clientName"], "Grok Build");
        let reason = rows[0]["delivery"]["message"].as_str().unwrap();
        assert!(reason.contains("Grok Build"), "{reason}");
        assert!(!reason.contains("Cursor"), "{reason}");
    }
}
