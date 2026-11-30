use super::*;
use crate::mausbot::fixtures::serve;

#[test]
fn installation_registers_one_shared_tool_without_selecting_bots() {
    let fixture = agent_hud_platform::delivery::fixtures::StartFixture::new();
    let data = &fixture.root;
    let exe = data.join("Agent HUD.exe");
    let record = Registration::prepare(data).unwrap();
    let paired: Pairing = serde_json::from_value(json!({
        "url":"", "sessionToken":"omb_sess_fixture", "relayKey":Uuid::new_v4(),
        "botId":"", "tasks":{}
    }))
    .unwrap();
    let env = json!({
        "AGENTHUD_DATA_DIR":data, "AGENTHUD_MAUSBOT_RELAY_KEY":paired.relay_key,
        "AGENTHUD_MAUSBOT_SERVER":SHARED_SERVER
    });
    let hash = format!("{:x}", Sha256::digest(env.to_string().as_bytes()));
    let args = json!([
        "--mcp",
        "--client=mausbot",
        record.marker(),
        format!("--mausbot-config={hash}")
    ]);
    let registered = |enabled| {
        json!({"servers":[{
            "name":SHARED_SERVER, "command":exe,"args":args,"enabled":enabled
        }]})
    };
    let (url, server) = serve(vec![
        ("GET /api/mcp/servers", 200, json!({"servers":[]})),
        ("POST /api/mcp/servers", 201, Value::Null),
        ("GET /api/mcp/servers", 200, registered(false)),
        ("PATCH /api/mcp/servers/hud-mausbot", 200, Value::Null),
        ("GET /api/mcp/servers", 200, registered(true)),
    ]);
    let admin = Admin::new(
        LocalApi::new(&url).unwrap(),
        "omb_sess_fixture_admin".into(),
    );
    record.install(&admin, &paired, &exe, data).unwrap();
    let bodies = server.join().unwrap();
    assert!(bodies.contains(&json!({"name":SHARED_SERVER,"command":exe,"args":args,"env":env})));
}
