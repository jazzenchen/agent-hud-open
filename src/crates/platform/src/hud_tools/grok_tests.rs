use super::*;
use std::collections::HashMap;

#[test]
fn grok_repoints_only_the_hud_entry_and_respects_both_disable_flags() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let places = Places::new(
        home,
        &HashMap::from([("GROK_HOME".into(), home.to_string_lossy().into_owned())]),
    );
    let client = Client::Grok;
    let config = home.join("config.toml");
    let app = home.join("Agent HUD");
    let ours = client.server_args();
    fs::write(
        &config,
        r#"# other servers
disabled_mcp_servers = ["agent-hud", "another"]
[mcp_servers.another]
command = "keep"
[mcp_servers.agent-hud]
command = "old"
args = ["--mcp"]
enabled = false
[mcp_servers.agent-hud.env]
KEEP = "yes"
[model.custom]
api_key = "private"
"#,
    )
    .unwrap();
    assert!(client.turned_off(&places, None));
    assert!(client.set_server(&places, Some(&app)).unwrap());
    assert!(client.turned_off(&places, None));
    assert!(!client.set_server(&places, Some(&app)).unwrap());
    assert_eq!(
        client.server_command(&places).unwrap(),
        Some((app.to_string_lossy().into_owned(), ours.to_vec()))
    );
    assert!(client.turn_on(&places, None, &app).unwrap());
    assert!(!client.turned_off(&places, None));
    let content = fs::read_to_string(&config).unwrap();
    assert!(content.contains("KEEP = \"yes\""));
    assert!(client.set_server(&places, None).unwrap());
    let content = fs::read_to_string(&config).unwrap();
    assert!(content.starts_with("# other servers"));
    assert!(content.contains("api_key = \"private\""));
    assert!(content.contains("command = \"keep\""));
    assert!(content.contains("\"another\""));
    assert!(!content.contains("agent-hud"));
    fs::write(&config, "mcp_servers = {other = {command = 'keep'}}\n").unwrap();
    assert!(client.set_server(&places, Some(&app)).unwrap());
    assert!(client.listed(&places));
    assert!(client.set_server(&places, None).unwrap());
    fs::write(&config, "mcp_servers = [").unwrap();
    assert!(client.set_server(&places, Some(&app)).is_err());
    assert_eq!(fs::read_to_string(config).unwrap(), "mcp_servers = [");
}
