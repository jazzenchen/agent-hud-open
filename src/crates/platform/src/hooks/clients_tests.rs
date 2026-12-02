use super::{flags, steers_here, Clients, STEER};
use agent_hud_agents::Os;

#[test]
fn the_steer_hooks_follow_their_own_setting_and_not_the_approvals() {
    let wanted = |opted_in, steer| -> bool {
        flags("codex", opted_in, steer)
            .into_iter()
            .any(|(flag, wanted)| flag == STEER && wanted)
    };
    assert!(!wanted(true, false));
    assert_eq!(wanted(false, true), steers_here("codex"));
    let mut clients = Clients::default();
    clients.set_opted_in(vec!["codex".into()]).unwrap();
    assert!(!clients.steer());
    clients.set_steer(true).unwrap();
    clients.set_opted_in(Vec::new()).unwrap();
    assert!(clients.steer());
}

#[test]
fn hooks_go_in_only_where_the_client_can_launch_them() {
    // Antigravity's hooks run as a POSIX command, which Windows lacks.
    assert!(!super::launches("antigravity", Os::Windows));
    assert!(super::launches("antigravity", Os::MacOs));
    for client in ["claude", "codex"] {
        assert!(super::launches(client, Os::Windows), "{client}");
        assert!(super::launches(client, Os::MacOs), "{client}");
    }
    assert!(!super::launches("not-a-client", Os::MacOs));
}

/// Open #115: list_sessions and Settings say "not on this system yet" for
/// exactly these; on macOS every client that takes messages by hook has them.
#[test]
fn which_message_hook_clients_have_their_hooks_on_each_system() {
    let clients = [
        "cursor",
        "trae",
        "trae-cn",
        "workbuddy",
        "codebuddy",
        "zcode",
        "qoder",
        "qoder-cn",
        "qoder-work",
        "kimi",
    ];
    let on = |os| -> Vec<&str> {
        clients
            .into_iter()
            .filter(|c| super::launches(c, os))
            .collect()
    };
    assert_eq!(on(Os::MacOs), clients);
    // None is checked on Windows yet; each joins once it is (Open #89).
    assert!(on(Os::Windows).is_empty());
}

/// Codex stops running hooks that changed until the user reviews them:
/// at launch its older hooks stay as they are and only its button
/// (`update`) brings them up to this copy; other clients' go in at once.
#[test]
fn codex_keeps_its_older_hooks_until_the_user_updates_them() {
    use super::{Clients, InstallContext};
    use std::{collections::HashMap, fs};
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir_all(home.join(".codex")).unwrap(); // plain directory
    fs::write(home.join(".codex/config.toml"), "").unwrap();
    let clients_with = |name: &str| {
        // A regular file passes the fixed-owner check; it is never launched.
        let executable = temp.path().join(name);
        fs::write(&executable, "fixture only").unwrap();
        let mut clients = Clients::default();
        clients
            .delegate(InstallContext {
                home: home.clone(),
                environment: HashMap::new(),
                canonical_executable: Some(executable.clone()),
                executable,
            })
            .unwrap();
        clients
    };
    let file = home.join(".codex/hooks.json");
    let state = |clients: &Clients| {
        let status = clients.status(true, true);
        let rows = status["clients"].as_array().unwrap().clone();
        let row = rows.into_iter().find(|row| row["source"] == "codex");
        row.unwrap()["state"].clone()
    };

    let mut first = clients_with("first owner");
    first.install(true).unwrap();
    let written = fs::read(&file).unwrap();
    assert_eq!(state(&first), "there");

    let mut later = clients_with("later owner");
    assert_eq!(state(&later), "older");
    later.install(true).unwrap();
    assert_eq!(fs::read(&file).unwrap(), written, "left as they were");
    assert_eq!(state(&later), "older");
    later.update("codex").unwrap();
    assert_ne!(fs::read(&file).unwrap(), written);
    assert_eq!(state(&later), "there");

    // Missing, they go in at launch.
    fs::remove_file(&file).unwrap();
    let mut again = clients_with("later owner");
    assert_eq!(state(&again), "missing");
    again.install(true).unwrap();
    assert_eq!(state(&again), "there");
}

#[test]
fn copilots_approval_hook_goes_in_only_while_the_user_has_it_on() {
    use super::{Clients, InstallContext};
    use std::{collections::HashMap, fs};
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    // Copilot is found by its own settings.
    fs::create_dir_all(home.join(".copilot")).unwrap(); // plain directory
    fs::write(home.join(".copilot/config.json"), "{}").unwrap();
    // A regular file passes the fixed-owner check; it is never launched.
    let executable = temp.path().join("fixed hook owner");
    fs::write(&executable, "fixture only").unwrap();
    let mut clients = Clients::default();
    clients
        .delegate(InstallContext {
            home: home.clone(),
            environment: HashMap::new(),
            canonical_executable: Some(executable.clone()),
            executable,
        })
        .unwrap();
    let file = home.join(".copilot/hooks/agent-hud.json");
    let events = || -> Vec<String> {
        let Ok(bytes) = fs::read(&file) else {
            return Vec::new();
        };
        let settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let mut events: Vec<String> = settings["hooks"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, handlers)| handlers.as_array().is_some_and(|h| !h.is_empty()))
            .map(|(event, _)| event.clone())
            .collect();
        events.sort();
        events
    };
    let copilot = || vec!["copilot".to_owned()];

    clients.install(true).unwrap();
    assert_eq!(events(), ["agentStop"]);
    // Turned on while hooks are in, it goes in at once; off, it comes out
    // and the completion hook stays.
    clients.set_opted_in(copilot()).unwrap();
    assert_eq!(events(), ["agentStop", "permissionRequest"]);
    let status = clients.status(true, true);
    let rows = status["clients"].as_array().unwrap();
    let row = rows.iter().find(|row| row["source"] == "copilot").unwrap();
    assert_eq!(row["installed"], true, "its row counts the approval hook");
    clients.set_opted_in(Vec::new()).unwrap();
    assert_eq!(events(), ["agentStop"]);

    // Turning client hooks off takes it out with the others; turned on
    // while they are off, it waits for them.
    clients.set_opted_in(copilot()).unwrap();
    clients.install(false).unwrap();
    assert!(events().is_empty());
    clients.set_opted_in(Vec::new()).unwrap();
    clients.set_opted_in(copilot()).unwrap();
    assert!(events().is_empty());
    clients.install(true).unwrap();
    assert_eq!(events(), ["agentStop", "permissionRequest"]);
    // Only a client whose hook waits for the user changes anything.
    let claude = || fs::read(home.join(".claude/settings.json")).ok();
    let before = claude();
    clients.set_opted_in(vec!["claude".to_owned()]).unwrap();
    assert_eq!(events(), ["agentStop"]);
    assert_eq!(claude(), before);
}

#[test]
fn an_approval_hook_that_cannot_go_in_leaves_the_switch_as_it_was() {
    use super::{Clients, InstallContext};
    use std::{collections::HashMap, fs};
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir_all(home.join(".copilot/hooks")).unwrap(); // plain directory
    fs::write(home.join(".copilot/config.json"), "{}").unwrap();
    let executable = temp.path().join("fixed hook owner");
    fs::write(&executable, "fixture only").unwrap();
    let mut clients = Clients::default();
    clients
        .delegate(InstallContext {
            home: home.clone(),
            environment: HashMap::new(),
            canonical_executable: Some(executable.clone()),
            executable,
        })
        .unwrap();
    clients.install(true).unwrap();
    let file = home.join(".copilot/hooks/agent-hud.json");
    // The user broke the file by hand after the hooks went in.
    fs::write(&file, "{ not json").unwrap();
    let error = clients
        .set_opted_in(vec!["copilot".to_owned()])
        .unwrap_err();
    assert!(error.starts_with("copilot: "), "{error}");
    assert!(clients.opted_in().is_empty());
    assert_eq!(fs::read_to_string(&file).unwrap(), "{ not json");
}

#[test]
fn a_client_with_no_hooks_is_never_marked_unsupported() {
    use super::{Clients, InstallContext};
    use std::{collections::HashMap, fs};
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir_all(home.join(".dsh")).unwrap(); // plain directory
    fs::write(home.join(".dsh/settings.yaml"), "{}").unwrap();
    let executable = temp.path().join("fixed hook owner");
    fs::write(&executable, "fixture only").unwrap();
    let context = InstallContext {
        home,
        environment: HashMap::new(),
        canonical_executable: Some(executable.clone()),
        executable,
    };
    let discovered = super::found(&context);
    assert!(
        discovered.iter().any(|id| id == "deepseek"),
        "fixture must discover DeepSeek Harness before checking rows: {discovered:?}"
    );
    let mut clients = Clients::default();
    clients.delegate(context).unwrap();
    let status = clients.status(true, true);
    let rows = status["clients"].as_array().unwrap();
    assert!(
        !rows.iter().any(|row| row["source"] == "deepseek"),
        "hookless DeepSeek Harness should not appear as unsupported: {rows:?}"
    );
}
