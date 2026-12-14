//! Kimi's driver where no Kimi runs: the server it starts, played by a
//! script that names a stand-in's address and then waits to be ended. The
//! last test starts the real one, in a home of its own, and runs only when
//! asked to.
use super::*;
use crate::{
    delivery::{driver::SessionDriver as _, fixtures::StartFixture},
    kap::stand_in::{self, StandIn},
};
use agent_hud_agents::{access::Access, kimi::kap::KAP};
use serde_json::json;
use std::{fs, os::unix::fs::PermissionsExt};

const ON: Access = Access::with_route(Some(&KAP));

/// A `kimi` in the fixture's folder that runs `script`.
fn kimi(fixture: &StartFixture, script: &str) {
    let program = fixture.root.join("kimi");
    fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The driver over a home where no Kimi runs, with that `kimi`.
fn driver(fixture: &StartFixture) -> SessionDriver {
    let home = fixture.root.join("kimi-home");
    let finds = |config: &StartConfig, _: &str| Some(config.home.with_file_name("kimi"));
    SessionDriver::new(KapDriver::at(&home, ON), fixture.config(), finds)
}

#[test]
fn a_server_is_started_for_it_and_ended_where_none_runs() {
    let fixture = StartFixture::new();
    // Registered elsewhere: only what the script prints leads to it.
    let server = StandIn::start(
        &fixture.root.join("elsewhere"),
        "kimi-code-cli",
        stand_in::desktop,
    );
    let ready = json!({"origin":server.origin(),"token":stand_in::TOKEN});
    let pid = fixture.root.join("pid");
    kimi(
        &fixture,
        &format!(
            "echo $$ \"$@\" $KIMI_CODE_NO_AUTO_UPDATE > '{}'\necho starting\necho '{ready}'\nexec sleep 60",
            pid.display()
        ),
    );
    let driver = driver(&fixture);
    assert_eq!(driver.along(), Along::Yes);
    assert_eq!(driver.way_in(), Some(WayIn::KimiWeb));
    assert!(driver.asks_for_a_person(), "no agent's message starts one");
    let one = [SessionRef::new("kimi:session_1:main")];
    assert_eq!(driver.archive(&one), [Came::Done]);
    let started = fs::read_to_string(&pid).unwrap();
    let (pid, how) = started.trim().split_once(' ').unwrap();
    assert_eq!(how, "web --port 0 --json 1");
    assert!(
        !crate::os::process_runs(pid.parse().unwrap(), None),
        "ended"
    );
    assert_eq!(driver.restore(&one), [Came::Done]);
    let paths = server.requests().into_iter().map(|request| request.path);
    assert_eq!(
        paths.collect::<Vec<_>>(),
        ["session_1:archive", "session_1:restore"].map(|one| format!("/api/v1/sessions/{one}"))
    );
}

#[test]
fn one_that_does_not_start_says_why_and_is_not_tried_for_good() {
    let fixture = StartFixture::new();
    let driver = driver(&fixture);
    let one = [SessionRef::new("kimi:session_1:main")];
    let versioned = |version: &str| {
        format!(
            "[ \"$1\" = --version ] && echo {version} && exit\necho \"unknown option\" >&2\nexit 1"
        )
    };
    kimi(&fixture, &versioned("2.6.2"));
    let needs = Came::cannot(Cannot::NeedsUpdate);
    assert_eq!(driver.archive(&one), [needs]);
    let other = StartFixture::new();
    kimi(&other, &versioned("2.8.1"));
    let driver = self::driver(&other);
    assert_eq!(driver.archive(&one), [Came::REFUSED]);
}

/// The Kimi Code on this computer, in a home of the test's own. No model is
/// asked, and no account is needed.
#[test]
#[ignore = "starts the Kimi Code on this computer"]
fn the_real_one_archives_and_restores() {
    let fixture = StartFixture::new();
    let home = fixture.root.join("kimi-home");
    let mut config = fixture.config();
    for (name, value) in [("KIMI_CODE_HOME", &home), ("HOME", &config.home.clone())] {
        config
            .environment
            .insert(name.into(), value.to_string_lossy().into_owned());
    }
    let driver = SessionDriver::new(KapDriver::at(&home, ON), config, |_, name| {
        let env = std::env::vars().collect();
        crate::os::find_engine(&crate::os::home_dir().ok()?, &env, name)
    });
    let work = fixture.root.canonicalize().unwrap();
    let (server, errand) = driver.start().ok().unwrap();
    let id = server.create(&work).unwrap();
    drop((server, errand));
    let archived = || {
        let projects = fs::read_dir(home.join("sessions")).unwrap().flatten();
        let mut states = projects.map(|project| project.path().join(&id).join("state.json"));
        let state = states.find_map(|state| fs::read(state).ok()).unwrap();
        serde_json::from_slice::<serde_json::Value>(&state).unwrap()["archived"] == true
    };
    let both = [
        SessionRef::new(kap::hud_session(&id)),
        SessionRef::new("kimi:session_none:main"),
    ];
    let began = std::time::Instant::now();
    assert_eq!(driver.archive(&both), [Came::Done, Came::REFUSED]);
    println!("archived in {:?}", began.elapsed());
    assert!(archived());
    assert_eq!(driver.archive(&both[..1]), [Came::Done], "it is already");
    assert_eq!(driver.restore(&both[..1]), [Came::Done]);
    assert!(!archived());
    assert!(!home.join("server").exists() && !home.join("updates").exists());
}
