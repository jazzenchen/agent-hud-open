//! A DeepSeek Harness session whose host has Agent HUD's MCP tools turned
//! off, failed or never connected: messages still go in, and
//! `list_sessions`, `send_message` and `start_session` say it can't reply.
use super::*;

/// Harness turned Agent HUD's entry off in host 777: the profile's own
/// dsh-mcp-client does not match Harness's version.
const STALE: &str = r#"{"state":"off","profile":"desktop","harness":"0.3.0-rc.2","client":{"version":"0.2.2-rc.5","own":true,"peers":["0.2.2-rc.5"]}}"#;

/// Host 777 checks in with `tools` as its record of Agent HUD's tools.
fn host_says(world: &World, tools: &str) {
    let hosts = world.harness_channel.join("hosts");
    std::fs::create_dir_all(&hosts).unwrap();
    let record = format!(r#"{{"at":1,"desktop":false,"channelVersion":8,"hudTools":{tools}}}"#);
    std::fs::write(hosts.join("777.json"), record).unwrap();
}

/// The Harness session `own` checks in from host 777, seeing Agent HUD's
/// tools or not.
fn session_says(world: &World, own: &str, has: bool) {
    let sessions = world.harness_channel.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let record = format!(r#"{{"at":1,"host":777,"channelVersion":8,"hudTools":{has}}}"#);
    std::fs::write(sessions.join(format!("{own}.json")), record).unwrap();
}

fn row(list: &Value, id: &str) -> Value {
    let rows = list["sessions"].as_array().unwrap();
    rows.iter().find(|row| row["id"] == id).unwrap().clone()
}

#[test]
fn a_harness_session_without_agent_huds_tools_takes_messages_and_says_it_cannot_reply() {
    let mut world = World::on();
    world.harness();
    host_says(&world, STALE);
    session_says(&world, HARNESS_OWN, false);
    let list = world.call(Some(("claude", CLAUDE)), "list_sessions", json!({}));
    let harness = row(&list, HARNESS);
    assert_eq!(harness["delivery"]["status"], "available", "{harness}");
    let reason = harness["delivery"]["message"].as_str().unwrap();
    assert!(reason.contains("joins the session's queue"), "{reason}");
    assert!(reason.contains("no Agent HUD tools"), "{reason}");
    assert!(reason.contains("can't reply"), "{reason}");
    let sent = world.send(("claude", CLAUDE), HARNESS, "Port the parser");
    assert_queued(&sent);
    assert_eq!(sent["state"], "queued", "{sent}");
    let note = sent["note"].as_str().unwrap();
    assert!(note.contains("no Agent HUD tools"), "{note}");
    assert!(world.harness_prompt(sent["id"].as_str().unwrap()).is_file());
}

#[test]
fn nothing_is_said_while_the_tools_are_there_or_nothing_tells() {
    let mut world = World::on();
    world.harness();
    let says_nothing = |world: &mut World| {
        let list = world.call(Some(("claude", CLAUDE)), "list_sessions", json!({}));
        let reason = row(&list, HARNESS)["delivery"]["message"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(!reason.contains("Agent HUD tools"), "{reason}");
        let sent = world.send(("claude", CLAUDE), HARNESS, "Port the parser");
        assert_eq!(sent["state"], "queued", "{sent}");
        assert!(sent["note"].is_null(), "{sent}");
    };
    // An older plugin, which says nothing of the tools.
    says_nothing(&mut world);
    // The session sees them, whatever its host says.
    host_says(&world, STALE);
    session_says(&world, HARNESS_OWN, true);
    says_nothing(&mut world);
    // Loading, or a host whose record this app cannot read.
    session_says(&world, HARNESS_OWN, false);
    host_says(&world, r#"{"state":"loading"}"#);
    says_nothing(&mut world);
    host_says(&world, r#"{"state":"sleeping"}"#);
    says_nothing(&mut world);
}

#[test]
fn a_session_started_in_a_host_without_agent_huds_tools_says_it_cannot_reply() {
    let mut world = World::on();
    world.harness();
    let host = harness_host(&world.harness_channel, HARNESS_TWO_OWN);
    host_says(&world, r#"{"state":"no-tools"}"#);
    // The plugin checks a new session in as Harness creates it.
    session_says(&world, HARNESS_TWO_OWN, false);
    let start = world.call(
        Some(("claude", CLAUDE)),
        "start_session",
        json!({"client":"deepseek","text":"Port the parser"}),
    );
    assert_eq!(start["state"], "started", "{start}");
    assert_eq!(start["sessionId"], HARNESS_TWO);
    let note = start["note"].as_str().unwrap();
    assert!(note.contains("no Agent HUD tools"), "{note}");
    host.join().unwrap();
}
