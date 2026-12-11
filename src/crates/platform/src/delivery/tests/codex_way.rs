//! The one way a message goes to Codex: its queue, or `codex exec resume`
//! for a thread nothing holds on a computer without the desktop app; and
//! what Codex never takes.
use super::*;
use crate::delivery::fixtures::FakeClaude;

/// A steer and a stop are refused as for a turn another program runs (here
/// nothing holds the thread, so none is named), and a message naming a
/// model or settings with Codex's own sentence, before anything runs.
#[test]
fn codex_refuses_a_steer_a_stop_and_a_message_with_choices() {
    let fixture = Fixture::new();
    let service = fixture.service(Provider::Codex);
    for operation in [Operation::Steer, Operation::Interrupt] {
        let mut send = request(Provider::Codex);
        send.operation = operation;
        send.request_id = uuid::Uuid::new_v4().to_string();
        assert_eq!(
            service.send(send).err(),
            Some(Failure::Rejected("turnElsewhere".into())),
            "{operation:?}"
        );
    }
    let mut named = request(Provider::Codex);
    named.model = Some("gpt-6".into());
    assert_eq!(
        service.send(named).err(),
        Some(Failure::Unsupported(codex::NO_CHOICES.into()))
    );
    let mut level = request(Provider::Codex);
    level.permission = Some("full-access".into());
    assert_eq!(
        service.send(level).err(),
        Some(Failure::Unsupported(codex::NO_CHOICES.into()))
    );
}

/// The queue wherever the desktop app is here or some Codex holds the
/// thread; `codex exec` only where neither is.
#[test]
fn only_a_thread_nobody_holds_without_the_app_runs_in_codex_exec() {
    assert_eq!(codex::way(true, false), codex::Way::Queue);
    assert_eq!(codex::way(true, true), codex::Way::Queue);
    assert_eq!(codex::way(false, true), codex::Way::Queue);
    assert_eq!(codex::way(false, false), codex::Way::Exec);
}

/// No desktop app and a free writer lock: the message runs in a detached
/// `codex exec resume <thread> -`, its words on standard input, in Codex's
/// data folder, and the send returns once it started.
#[test]
fn a_thread_nobody_holds_without_the_app_runs_in_codex_exec() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let codex = temp.path().join("bin").join("codex");
    let route = QueueRoute {
        executable: Some(codex.clone()),
        environment: Default::default(),
        applications: vec![temp.path().join("Applications")],
    };
    let runner = FakeClaude::new(temp.path().join("claude"));
    let receipt = codex::deliver(
        &runner,
        &data,
        &target(Provider::Codex),
        &request(Provider::Codex),
        Duration::from_secs(5),
        Some(&route),
    )
    .unwrap();
    assert_eq!(receipt.state, DeliveryState::Started);
    let launches = runner.launches();
    let [(plan, input)] = launches.as_slice() else {
        panic!("{launches:?}");
    };
    assert_eq!(plan.executable, codex);
    assert_eq!(
        plan.arguments,
        ["exec", "resume", "--skip-git-repo-check", THREAD, "-"]
    );
    assert_eq!(
        plan.environment.get("CODEX_HOME").map(PathBuf::from),
        Some(data.clone())
    );
    assert_eq!(input, "fixture prompt only");
    assert!(runner.opened().is_empty(), "no app to wake");
}

/// A thread Agent HUD took over runs in its own `codex exec resume` even
/// where the desktop app is installed, whose queue would wake the app to
/// take it back; once another program holds it again, nothing runs.
#[test]
fn a_thread_agent_hud_took_over_runs_in_its_own_codex_exec() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let codex = temp.path().join("bin").join("codex");
    let applications = temp.path().join("Applications");
    std::fs::create_dir_all(applications.join("ChatGPT.app")).unwrap(); // plain directory
    let route = QueueRoute {
        executable: Some(codex.clone()),
        environment: Default::default(),
        applications: vec![applications],
    };
    let runner = FakeClaude::new(temp.path().join("claude"));
    let receipt = codex::deliver_own(
        &runner,
        &data,
        &target(Provider::Codex),
        &request(Provider::Codex),
        Some(&route),
    )
    .unwrap();
    assert_eq!(receipt.state, DeliveryState::Started);
    let launches = runner.launches();
    let [(plan, _)] = launches.as_slice() else {
        panic!("{launches:?}");
    };
    assert_eq!(
        plan.arguments,
        ["exec", "resume", "--skip-git-repo-check", THREAD, "-"]
    );
    assert!(runner.opened().is_empty(), "the app is not woken");

    // Another program holds the thread's writer lock again: a lock is the
    // open file's, so this one conflicts with the check's own open.
    let locks = data.join("thread-writer-locks");
    std::fs::create_dir_all(&locks).unwrap(); // plain directory
    let lock = std::fs::File::create(locks.join(format!("{THREAD}.lock"))).unwrap();
    lock.lock().unwrap();
    let refused = codex::deliver_own(
        &runner,
        &data,
        &target(Provider::Codex),
        &request(Provider::Codex),
        Some(&route),
    );
    assert!(
        matches!(refused, Err(Failure::Unavailable(_))),
        "{refused:?}"
    );
    assert_eq!(runner.launches().len(), 1, "nothing more ran");
}
