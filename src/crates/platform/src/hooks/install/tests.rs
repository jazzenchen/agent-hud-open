use super::*;
use std::{fs, path::Path};

fn context(home: &Path, env: &[(&str, &str)]) -> InstallContext {
    InstallContext {
        home: home.into(),
        environment: env
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        executable: PathBuf::new(),
        canonical_executable: None,
    }
}

#[test]
fn delegated_copies_may_run_from_build_or_translocation_folders_on_mac_and_windows() {
    let temp = tempfile::tempdir().unwrap();
    let mut context = context(&temp.path().join("home"), &[]);
    for folder in ["target/debug", "AppTranslocation/Random"] {
        let directory = temp.path().join(folder);
        fs::create_dir_all(&directory).unwrap(); // plain directory
        let owner = directory.join("Agent HUD.exe");
        fs::write(&owner, "fixture only").unwrap();
        context.executable = owner.clone();
        context.canonical_executable = Some(owner);
        assert_eq!(
            canonical(&context).is_ok(),
            crate::os::INTEGRATIONS_FOLLOW_EXECUTABLE
        );
    }
}

#[test]
fn codex_uses_the_running_copy_in_a_custom_folder() {
    let temp = tempfile::tempdir().unwrap();
    let mut context = context(&temp.path().join("home"), &[]);
    let folder = temp.path().join("AppData/AgentHUD/prog");
    fs::create_dir_all(&folder).unwrap(); // plain directory
    context.executable = folder.join("Agent HUD.exe");
    fs::write(&context.executable, "fixture only").unwrap();
    let plan = |context: &InstallContext| {
        install_plans(context, "codex", "--permission-hook", true).remove(0)
    };
    assert!(plan(&context).is_err());
    assert!(!context.home.exists());
    context.canonical_executable = Some(context.executable.clone());
    let install = plan(&context).unwrap();
    assert_eq!(
        install.configuration,
        context.home.join(".codex/hooks.json")
    );
    assert!(apply_plan(&install).unwrap());
    let json: Value = serde_json::from_slice(&fs::read(&install.configuration).unwrap()).unwrap();
    let handler = &json["hooks"]["PermissionRequest"][0]["hooks"][0];
    assert!(handler["command"]
        .as_str()
        .unwrap()
        .contains(context.executable.to_str().unwrap()));
    assert!(!plan(&context).unwrap().changed);
}

#[test]
fn hooks_require_an_existing_absolute_file_delegated_to_this_process() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let owner = temp.path().join("Agent HUD.exe");
    let other = temp.path().join("Other.exe");
    fs::write(&owner, "fixture only").unwrap();
    fs::write(&other, "another fixture").unwrap();
    let invalid = |path: &Path, delegated: Option<&Path>| {
        let mut context = context(&home, &[]);
        context.executable = path.into();
        context.canonical_executable = delegated.map(Path::to_owned);
        assert!(canonical(&context).is_err(), "{path:?}");
    };
    invalid(&owner, None);
    invalid(&owner, Some(&other));
    invalid(temp.path(), Some(temp.path()));
    let relative = Path::new("Cargo.toml");
    invalid(relative, Some(relative));
    fs::remove_file(&owner).unwrap();
    invalid(&owner, Some(&owner));
    assert!(!home.exists());
}

#[test]
fn droid_hooks_copy_the_settings_hooks_they_would_shadow() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let factory = home.join(".factory");
    fs::create_dir_all(&factory).unwrap(); // plain directory
    fs::write(
        factory.join("settings.json"),
        r#"{
  // Droid's own settings, with a comment
  "model": "auto",
  "hooks": {"PreToolUse": [{"matcher": "Execute", "hooks": [{"type": "command", "command": "/opt/audit.sh"}]}]}
}"#,
    )
    .unwrap();
    let context = context(&home, &[]);
    let current = json!({});
    let seeded = with_shadowed(&context, "droid", "--permission-hook", &current).unwrap();
    assert_eq!(
        seeded["PreToolUse"][0]["hooks"][0]["command"],
        "/opt/audit.sh"
    );
    assert_eq!(
        with_shadowed(&context, "droid", "--completion-hook", &current).unwrap(),
        json!({})
    );
    assert_eq!(
        with_shadowed(&context, "claude", "--permission-hook", &current).unwrap(),
        current
    );
    assert_eq!(
        configurations(&context, "droid", ".factory/hooks.json"),
        [factory.join("hooks.json")]
    );
}

#[test]
fn settings_follow_each_clients_folder_variable() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let custom = temp.path().join("custom settings");
    let value = custom.to_str().unwrap();
    let workbuddy = home.join(".workbuddy");
    let path = |source: &str, env: &[(&str, &str)]| {
        let relative = agent_hud_agents::configuration(source, "--permission-hook")
            .or_else(|_| agent_hud_agents::configuration(source, "--completion-hook"))
            .unwrap()
            .relative_path;
        configurations(&context(&home, env), source, &relative).remove(0)
    };
    assert_eq!(path("claude", &[]), home.join(".claude/settings.json"));
    assert_eq!(
        path("claude", &[("CLAUDE_CONFIG_DIR", value)]),
        custom.join("settings.json")
    );
    assert_eq!(
        path("codex", &[("CODEX_HOME", &format!(" {value} "))]),
        custom.join("hooks.json")
    );
    assert_eq!(
        path("antigravity", &[("GEMINI_CLI_HOME", value)]),
        custom.join("config/hooks.json")
    );
    assert_eq!(
        path(
            "codebuddy",
            &[("CODEBUDDY_CONFIG_DIR", &workbuddy.to_string_lossy())]
        ),
        home.join(".codebuddy/settings.json"),
        "WorkBuddy's folder is not CodeBuddy's"
    );
    assert_eq!(path("workbuddy", &[]), workbuddy.join("settings.json"));
    assert_eq!(
        path("qoder-work", &[("QWEN_HOME", value)]),
        home.join(".qoderwork/settings.json")
    );
}
