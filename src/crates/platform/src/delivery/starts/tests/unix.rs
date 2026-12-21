use super::*;

pub(super) const CODEX_WITHOUT_DESKTOP: Option<&str> = Some("cli");

// The Unix start route does not read a project catalog.
pub(super) fn mock_empty_codex_projects(_fixture: &StartFixture, _starts: &mut SessionStarts) {}

#[test]
fn a_kept_folder_is_offered_to_codex_wherever_it_is() {
    use super::kept::{folders, kept};
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    // Outside the folders Claude Code trusts, and used by no session.
    let outside = fixture.root.join("outside");
    fs::create_dir_all(&outside).unwrap(); // plain directory
    let written = outside.to_string_lossy().into_owned();
    let offers = starts.offers_kept(&[], By::Agent, &kept(&[&written, "~/gone"]));
    assert_eq!(
        folders(&offers, Provider::Codex),
        std::slice::from_ref(&written)
    );
    assert!(folders(&offers, Provider::Claude).is_empty());
}

/// A stand-in `codex app-server` at the fixture's Codex: it starts a thread
/// and queues a message, logging each request it is sent.
fn codex_app_server(fixture: &StartFixture) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let log = fixture.root.join("app-server.log");
    let script = fixture.root.join("bin/codex");
    fs::write(
        &script,
        format!(
            r#"#!/usr/bin/env python3
import json, sys
log = open({log:?}, "a")
for line in sys.stdin:
    message = json.loads(line)
    if "id" not in message:
        continue
    log.write(json.dumps(message) + "\n")
    log.flush()
    if message["method"] == "thread/start":
        reply = {{"result": {{"thread": {{"id": "{THREAD}"}}}}}}
    elif message["method"] == "thread/queue/add":
        reply = {{"result": {{"queuedSubmission": {{"id": "q1"}}}}}}
    else:
        reply = {{"result": {{}}}}
    reply["id"] = message["id"]
    print(json.dumps(reply), flush=True)
"#,
            log = log.to_string_lossy(),
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    log
}
const THREAD: &str = "11111111-2222-4333-8444-555555555555";

fn requests(log: &Path, method: &str) -> Vec<Value> {
    fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|line| line["method"] == method)
        .collect()
}

/// A new Codex thread starts with the permission level's approval policy
/// and sandbox, and its first message goes the way any message does: with
/// no desktop app, into a `codex exec resume` of the new thread; with the
/// app, into Codex's queue, and the app is asked to open the thread.
#[test]
fn a_codex_start_hands_its_first_message_to_exec_or_to_the_queue() {
    for app in [false, true] {
        let fixture = StartFixture::new();
        let log = codex_app_server(&fixture);
        fixture.install("Codex.app", false, app);
        let mut starts = fixture.starts();
        starts.update_offers(&[]);
        let request = StartRequest {
            provider: Provider::Codex,
            folder: String::new(),
            ..fixture.request()
        };
        let receipt = starts.start(request.clone()).unwrap();
        assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
        assert_eq!(receipt.thread_id.as_deref(), Some(THREAD));
        use agent_hud_agents::brand::Means;
        let expected = if app { Means::Queue } else { Means::Run };
        assert_eq!(receipt.channel, Some(expected));
        assert_eq!(starts.start(request).unwrap().channel, receipt.channel);
        let started = requests(&log, "thread/start");
        assert_eq!(started[0]["params"]["approvalPolicy"], "on-request");
        assert_eq!(started[0]["params"]["sandbox"], "workspace-write");
        let launches = fixture.fake.launches();
        let queued = requests(&log, "thread/queue/add");
        if app {
            assert!(launches.is_empty());
            assert_eq!(queued.len(), 1);
            assert_eq!(queued[0]["params"]["threadId"], THREAD);
            assert_eq!(
                fixture.fake.opened(),
                [format!("codex://threads/wake/{THREAD}")]
            );
        } else {
            assert!(queued.is_empty());
            let [(plan, input)] = launches.as_slice() else {
                panic!("{launches:?}");
            };
            assert_eq!(plan.arguments[..2], ["exec", "resume"]);
            assert!(plan.arguments.contains(&THREAD.to_owned()));
            assert_eq!(input, &fixture.request().text);
        }
    }
}
