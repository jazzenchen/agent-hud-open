use super::*;
use crate::accounts::launch_cmd::format_command;

#[test]
fn a_junction_cannot_redirect_the_profile_root() {
    rejects_redirect(crate::os::link_folder);
}

#[test]
fn powershell_launch_observes_the_profile_and_restores_the_parent_environment() {
    use std::{fs, process::Command};
    let temp = tempfile::tempdir().unwrap();
    let fixture = temp.path().join("CLI's probe.ps1");
    fs::write(
        &fixture,
        "if ($env:CODEX_HOME -ne $env:EXPECTED_PROFILE) { throw 'wrong profile' }",
    )
    .unwrap();
    let home = temp.path().join("user's profile ’");
    let default = format_command(true, Provider::Codex, None, fixture.to_str().unwrap()).unwrap();
    let launch = format_command(
        true,
        Provider::Codex,
        home.to_str(),
        fixture.to_str().unwrap(),
    )
    .unwrap();
    let test = format!("$ErrorActionPreference='Stop'; {launch}; if ($env:CODEX_HOME -ne 'previous') {{ throw 'profile leaked' }}; $env:EXPECTED_PROFILE=$null; {default}; if ($env:CODEX_HOME -ne 'previous') {{ throw 'default leaked' }}");
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &test,
        ])
        .env("EXPECTED_PROFILE", &home)
        .env("CODEX_HOME", "previous")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
