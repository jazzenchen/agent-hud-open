use super::*;

#[test]
fn a_symlink_cannot_redirect_the_profile_root() {
    rejects_redirect(|link, target| std::os::unix::fs::symlink(target, link));
}

#[test]
fn official_cli_exit_selects_the_result_with_an_isolated_home_and_no_token_files() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let service = service(dir.path());
    let script = dir.path().join("test CLI");
    fs::write(&script, "#!/bin/sh\ncase \"$1\" in\nauth) test \"$2\" = login && test \"$CLAUDE_CONFIG_DIR\" = \"$PWD\";;\nlogin) test \"$CODEX_HOME\" = \"$PWD\";;\n*) exit 1;;\nesac\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    for provider in [Provider::Claude, Provider::Codex] {
        let home = create_home(&service.context.data_dir, provider)
            .unwrap()
            .canonicalize()
            .unwrap();
        let child = profile_login::spawn(&service.context, provider, &script, &home).unwrap();
        let run = Arc::new(Mutex::new(Run {
            provider,
            home: home.clone(),
            state: "signing_in",
            error: None,
            auth_url: None,
            child: Some(child),
        }));
        *service.profile_sign_in.lock().unwrap() = Some(Arc::clone(&run));
        let other = if provider == Provider::Claude {
            "codex"
        } else {
            "claude"
        };
        assert_eq!(service.profile_sign_in_cancel(other)["state"], "idle");
        watch_login(run.clone());
        let status = service
            .profile_sign_in_status(&json!({"provider": provider.cli()}))
            .unwrap();
        assert_eq!(status["state"], "completed");
        assert_eq!(status["home"], json!(home));
        assert!(fs::read_dir(&home).unwrap().next().is_none());
        assert_eq!(service.profile_sign_in_cancel(other)["state"], "idle");
        assert_eq!(
            service.completed_profile(),
            Some((provider.cli(), home.clone()))
        );
        assert_eq!(
            service.profile_sign_in_cancel(provider.cli())["state"],
            "cancelled"
        );
        assert!(service.completed_profile().is_none());
        service.finish_profile_sign_in();
        assert!(home.exists());
    }
}

#[test]
fn default_launch_uses_the_huds_home_and_restores_the_terminals_home() {
    use crate::accounts::launch_cmd::format_command;
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let fixture = temp.path().join("CLI probe");
    fs::write(
        &fixture,
        "#!/bin/sh\nprintf '%s' \"${CLAUDE_CONFIG_DIR-unset}\"\n",
    )
    .unwrap();
    fs::set_permissions(&fixture, fs::Permissions::from_mode(0o700)).unwrap();
    for (home, expected) in [(None, "unset"), (Some("HUD profile"), "HUD profile")] {
        let launch =
            format_command(false, Provider::Claude, home, fixture.to_str().unwrap()).unwrap();
        let command = format!("{launch}; printf ' %s' \"$CLAUDE_CONFIG_DIR\"");
        let output = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(command)
            .env("CLAUDE_CONFIG_DIR", "Terminal profile")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            format!("{expected} Terminal profile")
        );
    }
}
