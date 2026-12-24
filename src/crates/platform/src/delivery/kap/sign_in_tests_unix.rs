//! Kimi Code's sign-in renewed over a stand-in, and by a server started for
//! it, played by a script. The last test has the real one renew the sign-in
//! of the person who runs it, and runs only when asked to.
use super::*;
use crate::{
    delivery::fixtures::StartFixture,
    kap::stand_in::{self, Request, StandIn},
};
use agent_hud_agents::{access::Access, kimi::kap::KAP};
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

const ON: Access = Access::with_route(Some(&KAP));

/// A Kimi Code that reads its account's usage, or could not.
fn signed_in(request: &Request) -> (u16, Value) {
    match request.path.as_str() {
        "/api/v1/oauth/usage" => stand_in::ok(json!({"kind": "ok", "quota": {"usages": {}}})),
        _ => stand_in::desktop(request),
    }
}
fn signed_out(request: &Request) -> (u16, Value) {
    match request.path.as_str() {
        "/api/v1/oauth/usage" => {
            stand_in::ok(json!({"kind": "error", "message": "secret words", "status": 401}))
        }
        _ => stand_in::desktop(request),
    }
}

fn paths(server: &StandIn) -> Vec<String> {
    let requests = server.requests().into_iter();
    requests
        .map(|request| format!("{} {}", request.method, request.path))
        .collect()
}

/// A `kimi` in the fixture's folder that says it was started, then plays
/// `server`.
fn kimi(fixture: &StartFixture, server: &StandIn) -> (PathBuf, PathBuf) {
    let (program, pid) = (fixture.root.join("kimi"), fixture.root.join("pid"));
    let ready = json!({"origin": server.origin(), "token": stand_in::TOKEN});
    let script = format!(
        "#!/bin/sh\necho $$ \"$@\" $KIMI_CODE_NO_AUTO_UPDATE > '{}'\necho '{ready}'\nexec sleep 60\n",
        pid.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    (program, pid)
}

#[test]
fn the_server_the_person_runs_is_asked_and_none_is_started() {
    let fixture = StartFixture::new();
    let server = StandIn::start(
        &fixture.root.join("kimi-home"),
        "kimi-code-desktop",
        signed_in,
    );
    let (program, pid) = kimi(&fixture, &server);
    let driver = KapDriver::at(&server.kimi_home, ON);
    let config = fixture.config();
    assert_eq!(driver.renew_sign_in(None), Ok(()));
    assert_eq!(driver.renew_sign_in(Some((&config, &program))), Ok(()));
    assert_eq!(paths(&server), ["GET /api/v1/oauth/usage"; 2]);
    assert!(!pid.exists(), "started");
}

#[test]
fn where_none_runs_one_is_started_only_if_asked_for_and_ended() {
    let fixture = StartFixture::new();
    // Registered elsewhere: only what the script prints leads to it.
    let server = StandIn::start(&fixture.root.join("elsewhere"), "kimi-code-cli", signed_in);
    let (program, pid) = kimi(&fixture, &server);
    let driver = KapDriver::at(&fixture.root.join("kimi-home"), ON);
    assert_eq!(driver.renew_sign_in(None), Err(KapError::NotRunning));
    assert!(!pid.exists(), "started");
    let config = fixture.config();
    assert_eq!(driver.renew_sign_in(Some((&config, &program))), Ok(()));
    let started = fs::read_to_string(&pid).unwrap();
    let (pid, how) = started.trim().split_once(' ').unwrap();
    assert_eq!(how, "web --port 0 --json 1");
    assert!(
        !crate::os::process_runs(pid.parse().unwrap(), None),
        "ended"
    );
    assert_eq!(paths(&server), ["GET /api/v1/oauth/usage"]);
}

#[test]
fn a_route_turned_off_asks_and_starts_nothing() {
    let fixture = StartFixture::new();
    let server = StandIn::start(
        &fixture.root.join("kimi-home"),
        "kimi-code-desktop",
        signed_in,
    );
    let (program, pid) = kimi(&fixture, &server);
    let driver = KapDriver::at(&server.kimi_home, Access::with_route(None));
    let config = fixture.config();
    let off = driver.renew_sign_in(Some((&config, &program)));
    assert!(matches!(off, Err(KapError::Failed(_))));
    assert!(server.requests().is_empty());
    assert!(!pid.exists(), "started");
}

#[test]
fn an_account_kimi_could_not_read_fails_without_its_words() {
    let fixture = StartFixture::new();
    let server = StandIn::start(
        &fixture.root.join("kimi-home"),
        "kimi-code-desktop",
        signed_out,
    );
    let failed = KapDriver::at(&server.kimi_home, ON).renew_sign_in(None);
    assert!(matches!(&failed, Err(KapError::Failed(words)) if !words.contains("secret")));
}

/// The Kimi Code on this computer, with the sign-in it has. It renews that
/// only where it has expired. No model is asked.
#[test]
#[ignore = "starts the Kimi Code on this computer and uses its sign-in"]
fn the_real_one_renews_an_expired_sign_in() {
    let home = crate::os::home_dir().unwrap();
    let file = crate::kap::kimi_home(&home).join("credentials/kimi-code.json");
    let ends = || {
        let saved: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        saved["expires_at"].as_f64().unwrap()
    };
    let (before, now) = (ends(), chrono::Utc::now().timestamp() as f64);
    let config = StartConfig::find(&home);
    let program = config.program("kimi").unwrap();
    let renewed = KapDriver::with(super::super::Home::Person(home), ON)
        .renew_sign_in(Some((&config, &program)));
    assert_eq!(renewed, Ok(()));
    assert!(ends() > now, "current");
    if before < now {
        assert!(ends() > before, "renewed");
    }
}
