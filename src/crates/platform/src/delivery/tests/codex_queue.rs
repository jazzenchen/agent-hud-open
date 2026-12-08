//! Which Codex queues a message when no shared daemon runs: the apps' own
//! copies before the person's, and the next copy when one has no queue
//! (agent-hud-open#248).
use super::*;
use crate::installs::{Program, Programs, Source};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn copy(path: &str, source: Source) -> Program {
    Program {
        path: PathBuf::from(path),
        source,
    }
}

#[test]
fn the_apps_own_codex_queues_before_the_persons_older_one() {
    let found = Programs {
        found: vec![
            copy("local/bin/codex", Source::Folder),
            copy("homebrew/bin/codex", Source::Path),
            copy("ChatGPT.app/codex-cli/bin/codex", Source::App),
        ],
        ..Programs::default()
    };
    assert_eq!(
        codex::queue_order(found),
        [
            "ChatGPT.app/codex-cli/bin/codex",
            "local/bin/codex",
            "homebrew/bin/codex"
        ]
        .map(PathBuf::from)
    );
    // A path set in Settings is the only copy the record gives, and it stays.
    let written = Programs {
        found: vec![copy("chosen/codex", Source::Manual)],
        written: Some(PathBuf::from("chosen/codex")),
        ..Programs::default()
    };
    assert_eq!(codex::queue_order(written), [PathBuf::from("chosen/codex")]);
}

/// A stand-in `codex app-server` that answers `thread/queue/add` as `answer`
/// says, logging each call to `log`.
fn stand_in(dir: &Path, name: &str, answer: &str, log: &Path) -> PathBuf {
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
    if message["method"] == "thread/queue/add":
        open({log:?}, "a").write({name:?} + "\n")
        reply = {answer}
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
    script
}

const NO_QUEUE: &str = r#"{"error": {"code": -32600, "message": "Invalid request: unknown variant `thread/queue/add`, expected one of `initialize`, `thread/start`"}}"#;
const QUEUED: &str = r#"{"result": {"queuedSubmission": {"id": "q1"}}}"#;

#[test]
fn a_codex_without_a_queue_gives_way_to_the_next_copy() {
    let temp = tempfile::tempdir().unwrap();
    let bin = temp.path().join("bin");
    fs::create_dir_all(&bin).unwrap(); // plain directory
    let log = bin.join("calls.log");
    let old = stand_in(&bin, "old", NO_QUEUE, &log);
    let new = stand_in(&bin, "new", QUEUED, &log);
    let data = temp.path().join("data");
    let environment = [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into();
    let params = json!({"threadId": "t", "input": []});
    let queue = |programs: &[PathBuf]| {
        codex::enqueue_through(
            programs,
            &environment,
            &data,
            params.clone(),
            Duration::from_secs(10),
        )
    };

    assert_eq!(queue(&[old.clone(), new]), Ok(()));
    assert_eq!(fs::read_to_string(&log).unwrap(), "old\nnew\n");

    // Only copies without a queue: the refusal says Codex is too old.
    match queue(&[old]) {
        Err(Failure::Unsupported(reason)) => assert!(reason.contains("too old"), "{reason}"),
        other => panic!("{other:?}"),
    }
}
