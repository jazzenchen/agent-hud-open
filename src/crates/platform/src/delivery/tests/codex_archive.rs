//! Archiving threads in Codex through a stand-in `codex app-server`.
use super::*;
use std::os::unix::fs::PermissionsExt;

const HELD: &str = "00000000-0000-4000-8000-00000000000a";
const FREE: &str = "00000000-0000-4000-8000-00000000000b";
const GONE: &str = "00000000-0000-4000-8000-00000000000c";

fn codex(dir: &Path, name: &str, knows: bool, log: &Path) -> PathBuf {
    let script = dir.join(name);
    fs::write(
        &script,
        format!(
            r#"#!/usr/bin/env python3
import json, sys
for line in sys.stdin:
    message = json.loads(line)
    if "id" not in message:
        continue
    method = message["method"]
    reply = {{"result": {{}}}}
    if method.startswith("thread/"):
        thread = message["params"]["threadId"]
        open({log:?}, "a").write({name:?} + " " + method + " " + thread + "\n")
        if not {knows}:
            reply = {{"error": {{"message": "Invalid request: unknown variant `" + method + "`, expected one of `initialize`"}}}}
        elif thread == {GONE:?}:
            reply = {{"error": {{"message": "no rollout found for thread id " + thread}}}}
    reply["id"] = message["id"]
    print(json.dumps(reply), flush=True)
"#,
            log = log.to_string_lossy(),
            knows = if knows { "True" } else { "False" },
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

fn drivers(fixture: &Fixture, executable: PathBuf) -> SessionDrivers {
    let queue = Some(QueueRoute {
        executable: Some(executable),
        environment: [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into(),
        applications: Vec::new(),
    });
    let clients = LocalClients::with_transport(
        fixture.paths(),
        Vec::new(),
        Arc::new(NativeCodexTransport { queue }),
        Duration::from_secs(10),
    )
    .unwrap();
    let starts = crate::delivery::fixtures::StartFixture::new();
    let mut config = starts.config();
    config.codex_data = fixture.paths().codex_data;
    let starts = SessionStarts::new(config, fixture.paths().receipts.join("starts")).unwrap();
    SessionDrivers::new(&clients, &starts)
}

#[test]
fn threads_are_archived_in_one_codex_and_one_in_use_is_left_for_later() {
    let fixture = Fixture::new();
    let log = fixture.0.join("calls.log");
    let drivers = drivers(&fixture, codex(&fixture.0, "current", true, &log));
    let locks = fixture.paths().codex_data.join("thread-writer-locks");
    fs::create_dir_all(&locks).unwrap(); // plain directory
    let held = fs::File::create(locks.join(format!("{HELD}.lock"))).unwrap();
    held.lock().unwrap();
    let threads = [HELD, FREE, GONE, "not a thread"].map(SessionRef::new);
    assert_eq!(drivers.along(Provider::Codex, "codex"), Along::Yes);
    assert_eq!(
        [0, 1].map(|at: usize| drivers.along_session(Provider::Codex, &threads[at])),
        [Along::WhenFree, Along::Yes],
        "as the card says before anything is archived"
    );
    assert_eq!(
        drivers.archive(Provider::Codex, &threads),
        [Came::IN_USE, Came::Done, Came::REFUSED, Came::REFUSED]
    );
    assert_eq!(
        drivers.restore(Provider::Codex, &threads[1..2]),
        [Came::Done]
    );
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        format!(
            "current thread/archive {FREE}\ncurrent thread/archive {GONE}\ncurrent thread/unarchive {FREE}\n"
        ),
        "the thread in use was never asked about"
    );
}

#[test]
fn a_codex_that_cannot_archive_is_a_refusal() {
    let fixture = Fixture::new();
    let log = fixture.0.join("calls.log");
    let drivers = drivers(&fixture, codex(&fixture.0, "old", false, &log));
    assert_eq!(
        drivers.archive(Provider::Codex, &[SessionRef::new(FREE)]),
        [Came::REFUSED]
    );
}
