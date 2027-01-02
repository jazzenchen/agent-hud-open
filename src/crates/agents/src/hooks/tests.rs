use super::*;

/// A rewake hook and an observer claim messages past what holds one back in
/// a turn Agent HUD's ACP helper runs (`platform::hooks::completion`), so a
/// client driven over ACP has neither, unless that is held back there too.
#[test]
fn no_client_driven_over_acp_claims_past_its_stop_hook() {
    for agent in crate::ALL.iter().filter(|agent| agent.acp.is_some()) {
        let rewake = agent.hooks.is_some_and(|hooks| hooks.rewake.is_some());
        assert!(!rewake && agent.observer.is_none(), "{}", agent.id);
    }
}

#[test]
fn flags_follow_each_clients_hooks() {
    let flags = |id: &str| hooks_by_id(id).unwrap().flags();
    assert_eq!(
        flags("claude"),
        [
            "--permission-hook",
            "--attention-hook",
            "--compaction-hook",
            "--session-origin-hook"
        ]
    );
    assert_eq!(
        flags("codex"),
        ["--permission-hook", "--session-origin-hook"]
    );
    assert_eq!(
        flags("antigravity"),
        ["--completion-hook", "--session-origin-hook"]
    );
    assert_eq!(
        flags("kimi"),
        ["--completion-hook", "--session-origin-hook"]
    );
    assert_eq!(
        flags("codebuddy"),
        ["--permission-hook", "--completion-hook"]
    );
    assert_eq!(
        flags("workbuddy"),
        ["--permission-hook", "--completion-hook", "--call-note-hook"]
    );
    assert_eq!(
        flags("zcode"),
        ["--permission-hook", "--completion-hook", "--call-note-hook"]
    );
    // Only Qoder CLI wakes an idle session for a hook (`Rewake`).
    for qoder in ["qoder", "qoder-cn"] {
        assert_eq!(
            flags(qoder),
            ["--permission-hook", "--completion-hook", "--rewake-hook"]
        );
    }
    assert_eq!(
        flags("qoder-work"),
        ["--permission-hook", "--completion-hook"]
    );
    // Copilot's approvals wait for the user to turn them on; it is the
    // only client whose hook does.
    let copilot = hooks_by_id("copilot").unwrap();
    assert_eq!(flags("copilot"), ["--completion-hook"]);
    assert_eq!(
        copilot.all_flags(),
        [("--permission-hook", true), ("--completion-hook", false)]
    );
    let opt_in: Vec<_> = ALL
        .iter()
        .filter(|agent| agent.hooks.is_some_and(Hooks::opt_in))
        .map(|agent| agent.id)
        .collect();
    assert_eq!(opt_in, ["copilot"]);
    // Goose's hooks wait for a check against a running Goose.
    let goose = hooks_by_id("goose").unwrap();
    for os in [crate::Os::MacOs, crate::Os::Windows, crate::Os::Linux] {
        assert!(goose.launch.on(os).value().is_none(), "{os:?}");
    }
    // DeepSeek Harness has no hooks at all on any OS.
    let deepseek = hooks_by_id("deepseek").unwrap();
    assert!(deepseek.all_flags().is_empty());
    assert!(deepseek.settings.is_none());
    for os in [crate::Os::MacOs, crate::Os::Windows, crate::Os::Linux] {
        assert!(deepseek.launch.on(os).value().is_none(), "{os:?}");
    }
    for agent in ALL {
        for (flag, _) in agent.hooks.map(Hooks::all_flags).unwrap_or_default() {
            assert!(crate::HOOK_FLAGS.contains(&flag), "{} {flag}", agent.id);
        }
    }
}

#[test]
fn a_hook_adds_only_the_variables_its_client_names() {
    let env = |name: &str| {
        ["HERMES_HOME", "CLAUDE_CONFIG_DIR", "SECRET"]
            .contains(&name)
            .then(|| format!("{name} value"))
    };
    let mut hermes = serde_json::json!({"session_id": "s"});
    add_environment("hermes", &mut hermes, &env);
    assert_eq!(
        hermes[ENVIRONMENT],
        serde_json::json!({"HERMES_HOME": "HERMES_HOME value"})
    );
    // A client that names none, or none that is set, is left as it was.
    let payload = serde_json::json!({"session_id": "s"});
    for (source, env) in [
        ("claude", &env as &dyn Fn(&str) -> Option<String>),
        ("hermes", &|_: &str| None),
    ] {
        let mut left = payload.clone();
        add_environment(source, &mut left, env);
        assert_eq!(left, payload, "{source}");
    }
}

#[test]
fn completion_replies_are_json() {
    for agent in ALL {
        if let Some(reply) = agent
            .hooks
            .and_then(|hooks| hooks.completion.as_ref())
            .and_then(|completion| completion.reply)
        {
            assert!(serde_json::from_str::<Value>(reply).is_ok(), "{}", agent.id);
        }
    }
    let antigravity = hooks_by_id("antigravity").unwrap().completion.as_ref();
    assert_eq!(antigravity.unwrap().reply, Some(r#"{"decision":"stop"}"#));
}

#[test]
fn claude_style_transcripts_settle_requests() {
    let settles = |name: &str| {
        hooks_of(name)
            .unwrap()
            .1
            .permission
            .as_ref()
            .is_some_and(|permission| permission.settles_in_transcript)
    };
    for name in [
        "claude",
        "qoder",
        "qoder-cn",
        "qoder-work",
        "qoderWork",
        "qoderCN",
    ] {
        assert!(settles(name), "{name}");
    }
    for name in ["codex", "codebuddy", "zcode", "qwen", "devin", "droid"] {
        assert!(!settles(name), "{name}");
    }
}

#[test]
fn codex_asking_for_folders_or_the_network_reads_as_its_reason_and_what_it_wants() {
    let request = |permissions: serde_json::Value| {
        let parsed = crate::parse_request(
            "codex",
            &serde_json::json!({
                "session_id": "019a0000-0000-7000-8000-000000000001",
                "turn_id": "turn-1",
                "hook_event_name": "PermissionRequest",
                "cwd": "/Users/a/project",
                "tool_name": "request_permissions",
                "tool_input": {"reason": "Write the build output to ~/dist", "permissions": permissions},
            }),
        )
        .unwrap()
        .unwrap();
        serde_json::to_value(parsed).unwrap()
    };
    let legacy = request(serde_json::json!({
        "network": {"enabled": true},
        "file_system": {"write": ["/Users/a/dist"], "read": ["/Users/a/data"]},
    }));
    assert_eq!(legacy["summary"], "Write the build output to ~/dist");
    assert_eq!(
        legacy["detail"],
        "network: on\nread: /Users/a/data\nwrite: /Users/a/dist"
    );
    let entries = request(serde_json::json!({
        "file_system": {"entries": [{"path": "/Users/a/dist", "access": "write"}]},
    }));
    assert_eq!(entries["detail"], "write: /Users/a/dist");
}

#[test]
fn codex_exit_limits_apply_to_new_and_existing_origin_handlers_only() {
    use serde_json::json;
    let install = |current: &Value| {
        configuration::patch_configuration(
            "codex",
            "--session-origin-hook",
            current,
            Some("hud --session-origin-hook codex"),
        )
        .unwrap()
    };
    let fresh = install(&json!({}));
    let mut old = fresh.clone();
    for event in ["SessionEnd", "Interrupt"] {
        let handler = &fresh["hooks"][event][0]["hooks"][0];
        assert_eq!(handler["timeout"], 3);
        assert_eq!(handler["async"], event == "Interrupt");
        let old_handler = &mut old["hooks"][event][0]["hooks"][0];
        old_handler["async"] = json!(true);
        old_handler["timeout"] = json!(5);
    }
    let foreign = json!({"type":"command","command":"other","async":true,"timeout":9});
    old["hooks"]["SessionEnd"][0]["hooks"]
        .as_array_mut()
        .unwrap()
        .push(foreign.clone());
    old["hooks"]["Stop"][0]["hooks"][0]["timeout"] = json!(4);
    let updated = install(&old);
    assert_eq!(updated["hooks"]["SessionEnd"][0]["hooks"][1], foreign);
    assert_eq!(updated["hooks"]["Stop"], old["hooks"]["Stop"]);
    for event in ["SessionEnd", "Interrupt"] {
        assert_eq!(
            updated["hooks"][event][0]["hooks"][0],
            fresh["hooks"][event][0]["hooks"][0]
        );
    }
    assert_eq!(install(&updated), updated);
}
