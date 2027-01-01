use super::*;

/// The servers found with no saved token files.
fn parse_servers(processes: Vec<crate::os::ProcessInfo>) -> Vec<Server> {
    super::parse_servers(processes, &HashMap::new())
}

fn process(pid: u32, executable: &str, command: &str) -> crate::os::ProcessInfo {
    crate::os::ProcessInfo {
        pid,
        executable: executable.into(),
        command: command.into(),
        parent_executable: None,
    }
}

#[test]
fn shared_data_folder_does_not_make_the_ide_a_second_desktop_service() {
    let data = "agy --app_data_dir antigravity --csrf_token fixture";
    let mut ide = process(1, r"C:\Users\test\.gemini\bin\agy.exe", data);
    ide.parent_executable =
        Some(r"C:\Users\test\AppData\Local\Programs\Antigravity IDE\Antigravity IDE.exe".into());
    let mut desktop = process(
        2,
        r"C:\Users\test\AppData\Local\Programs\antigravity\resources\bin\language_server.exe",
        data,
    );
    desktop.parent_executable =
        Some(r"C:\Users\test\AppData\Local\Programs\antigravity\Antigravity.exe".into());
    let mut cli = process(
        3,
        r"C:\Users\test\AppData\Local\agy\bin\agy.exe",
        "agy --csrf_token fixture",
    );
    cli.parent_executable = Some(r"C:\Program Files\PowerShell\7\pwsh.exe".into());

    let found = parse_servers(vec![ide, desktop, cli]);
    assert_eq!(
        found
            .iter()
            .map(|server| (server.pid, server.client))
            .collect::<Vec<_>>(),
        [
            (2, "antigravity"),
            (1, "antigravity-ide"),
            (3, "antigravity-cli")
        ]
    );
}

/// The IDE's bundle starts `agy` from its plugin helper, with the desktop
/// app's data folder: only the bundle around the helper tells the two apart.
#[test]
fn the_ide_bundle_owns_the_service_its_helper_starts() {
    let mut ide = process(
        1,
        "/Users/test/.gemini/bin/agy",
        "agy --hub --hub-port=1 --app_data_dir=antigravity --csrf_token fixture",
    );
    ide.parent_executable = Some(
        "/Applications/Antigravity IDE.app/Contents/Frameworks/Antigravity IDE Helper (Plugin).app/Contents/MacOS/Antigravity IDE Helper (Plugin)"
            .into(),
    );
    let mut desktop = process(
        2,
        "/Applications/Antigravity.app/Contents/Resources/bin/language_server",
        "language_server --app_data_dir antigravity --csrf_token fixture",
    );
    desktop.parent_executable =
        Some("/Applications/Antigravity.app/Contents/MacOS/Antigravity".into());
    // Started from a terminal: its data folder still names it.
    let mut terminal = process(
        3,
        "/Users/test/.local/bin/agy",
        "agy --app_data_dir antigravity-cli --csrf_token fixture",
    );
    terminal.parent_executable = Some("/bin/zsh".into());

    let mut found = parse_servers(vec![ide, desktop, terminal])
        .iter()
        .map(|server| (server.pid, server.client))
        .collect::<Vec<_>>();
    found.sort_unstable();
    assert_eq!(
        found,
        [
            (1, "antigravity-ide"),
            (2, "antigravity"),
            (3, "antigravity-cli")
        ]
    );
}

#[test]
fn discovers_all_authenticated_native_and_cli_servers() {
    let found = parse_servers(vec![
        process(
            1,
            "/Applications/Antigravity.app/language_server",
            "server --csrf_token fixture-1",
        ),
        process(
            2,
            "/u/.gemini/antigravity-cli/language_server",
            "server --csrf_token fixture-2",
        ),
        process(3, "/bin/agy", "agy"),
        process(
            4,
            "/unrelated/language_server",
            "server --csrf_token fixture-4",
        ),
        process(
            5,
            "/Applications/Antigravity IDE.app/language-server",
            "server --csrf_token fixture-5",
        ),
    ]);
    assert_eq!(
        found.iter().map(|server| server.pid).collect::<Vec<_>>(),
        [1, 2, 5]
    );
}

#[test]
fn discovers_windows_language_server_and_cli_with_native_paths() {
    let found = parse_servers(vec![
        process(
            1,
            r"C:\Program Files\Antigravity\language_server.exe",
            "server --app_data_dir antigravity --csrf_token fixture",
        ),
        process(2, r"C:\Tools\agy.exe", "agy.exe --csrf_token fixture"),
        process(
            3,
            r"C:\Other\language_server.exe",
            "server --app_data_dir unrelated --csrf_token fixture",
        ),
        process(
            4,
            r"C:\Program Files\Antigravity IDE\resources\bin\language_server_windows_x64.exe",
            "server --csrf_token fixture-ide",
        ),
    ]);
    assert_eq!(
        found
            .iter()
            .map(|server| (server.pid, server.client))
            .collect::<Vec<_>>(),
        [
            (1, "antigravity"),
            (4, "antigravity-ide"),
            (2, "antigravity-cli")
        ]
    );
}

#[test]
fn tokenless_cli_fallback_uses_the_executable_not_command_arguments() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("installed/agy");
    let executable = executable.to_str().unwrap();
    let found = cli_from(vec![
        process(1, "/bin/sh", "sh /bin/agy"),
        process(2, executable, "agy"),
    ]);
    assert_eq!(found.as_deref(), Some(executable));
    assert!(cli_from(vec![process(1, "agy", "agy")]).is_none());
}

#[test]
fn each_server_names_the_client_it_serves() {
    let found = parse_servers(vec![
        process(
            1,
            "/Applications/Antigravity.app/Contents/Resources/bin/language_server",
            "server --csrf_token fixture-1",
        ),
        process(
            2,
            "/Applications/Antigravity IDE.app/Contents/Resources/bin/language_server",
            "server --csrf_token fixture-2",
        ),
        process(
            3,
            "/u/.gemini/antigravity-cli/language_server",
            "server --csrf_token fixture-3",
        ),
        process(
            4,
            "/opt/language_server",
            "server --app_data_dir antigravity-ide --csrf_token fixture-4",
        ),
    ]);
    let clients: Vec<_> = found
        .iter()
        .map(|server| (server.pid, server.client))
        .collect();
    assert_eq!(
        clients,
        [
            (1, "antigravity"),
            (2, "antigravity-ide"),
            (3, "antigravity-cli"),
            (4, "antigravity-ide"),
        ]
    );
}

#[test]
fn a_server_with_no_token_on_its_command_line_takes_the_one_it_saved() {
    let root = tempfile::tempdir().unwrap();
    let daemon = root.path().join(".gemini/antigravity/daemon");
    std::fs::create_dir_all(&daemon).unwrap();
    std::fs::write(
        daemon.join("hub_57399.json"),
        r#"{"pid":1,"httpsPort":57398,"httpPort":57399,"lsVersion":"2.34.0","csrfToken":"saved-1"}"#,
    )
    .unwrap();
    // Not a server here, a broken file and one too large: all passed over.
    std::fs::write(
        daemon.join("hub_1.json"),
        r#"{"pid":9,"csrfToken":"saved-9"}"#,
    )
    .unwrap();
    std::fs::write(daemon.join("hub_2.json"), "{").unwrap();
    std::fs::write(
        daemon.join("hub_3.json"),
        format!(r#"{{"pid":3,"csrfToken":"{}"}}"#, "x".repeat(5000)),
    )
    .unwrap();
    let saved = saved_tokens(root.path(), &HashMap::new());
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[&1].http, Some(57399));
    let server = "/Applications/Antigravity.app/Contents/Resources/bin/language_server";
    let found = super::parse_servers(
        vec![
            process(1, server, "server --app_data_dir antigravity"),
            process(
                2,
                server,
                "server --app_data_dir antigravity --csrf_token typed-2",
            ),
            process(3, server, "server --app_data_dir antigravity"),
        ],
        &saved,
    );
    assert_eq!(
        found
            .iter()
            .map(|server| (server.pid, server.token.as_str()))
            .collect::<Vec<_>>(),
        [(1, "saved-1"), (2, "typed-2")]
    );

    // GEMINI_CLI_HOME overrides ~/.gemini through Location resolution.
    let custom = root.path().join("custom-gemini");
    let custom_daemon = custom.join("antigravity-ide/daemon");
    std::fs::create_dir_all(&custom_daemon).unwrap();
    std::fs::write(
        custom_daemon.join("hub_10.json"),
        r#"{"pid":10,"csrfToken":"custom-10"}"#,
    )
    .unwrap();
    let env = HashMap::from([(
        "GEMINI_CLI_HOME".into(),
        custom.to_string_lossy().into_owned(),
    )]);
    let custom_saved = saved_tokens(root.path(), &env);
    assert_eq!(custom_saved[&10].token, "custom-10");
    assert!(!custom_saved.contains_key(&1));
}

#[test]
fn homebrews_cask_cli_is_found_running_under_its_own_name() {
    // Homebrew's `agy` wrapper execs this program, so it runs under this name.
    // Under a folder that is absolute on every system.
    let cask = std::env::temp_dir()
        .join("homebrew/Caskroom/antigravity-cli/1.5.21,6662629461196800/antigravity");
    let cask = cask.to_str().unwrap();
    let found = parse_servers(vec![
        process(1, cask, "antigravity --csrf_token fixture-1"),
        process(
            2,
            "/Applications/Antigravity.app/Contents/MacOS/Antigravity",
            "Antigravity --csrf_token fixture-2",
        ),
    ]);
    assert_eq!(
        found
            .iter()
            .map(|server| (server.pid, server.client, server.priority))
            .collect::<Vec<_>>(),
        [(1, "antigravity-cli", 1)]
    );
    assert_eq!(
        cli_from(vec![process(1, cask, "antigravity")]).as_deref(),
        Some(cask)
    );
}
