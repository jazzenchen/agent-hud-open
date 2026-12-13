//! Qwen Code's daemon as a stand-in plays it, and what its files say of who
//! has a session open. The last test starts the real one, in a home of its
//! own, and runs only when asked to.
use super::super::{
    driver::{Along, Came, Cannot, SessionDriver as _, SessionRef},
    fixtures::StartFixture,
    starts::StartConfig,
};
use super::{daemon, session::SessionDriver};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

const A: &str = "11111111-2222-4333-8444-000000000001";
const B: &str = "11111111-2222-4333-8444-000000000002";

/// A `qwen serve` with `features`, which answers each other request with the
/// next of `answers`: what it was asked.
fn stand_in(features: Value, answers: Vec<(u16, Value)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = asked.clone();
    std::thread::spawn(move || {
        let mut answers = answers.into_iter();
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut head, mut length) = (String::new(), 0);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
                head += &line;
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let first = head.lines().next().unwrap().to_owned();
            let (status, answer) = if !head.contains("Bearer key") {
                (401, json!({"error":"Unauthorized"}))
            } else if first.starts_with("GET /capabilities ") {
                (200, json!({"v":1,"features":features}))
            } else {
                let body = String::from_utf8(body).unwrap();
                kept.lock().unwrap().push(format!("{first} {body}"));
                answers.next().unwrap()
            };
            let answer = answer.to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            );
        }
    });
    (origin, asked)
}

fn over(origin: String) -> Result<daemon::Daemon, Came> {
    daemon::Daemon::over(origin, "key".into(), None)
}

#[test]
fn the_daemon_is_asked_once_it_is_ready_and_its_answer_read_by_session() {
    let starting = json!({"error":"…","code":"daemon_runtime_starting"});
    let answer = json!({
        "archived":[A],"alreadyArchived":[],"notFound":[],
        "errors":[{"sessionId":B,"error":"This session is already open in another Qwen process."}],
    });
    let (origin, asked) = stand_in(
        json!(["session_archive"]),
        vec![(503, starting), (200, answer)],
    );
    let daemon = over(origin).ok().unwrap();
    assert_eq!(daemon.pass(&[A, B], true), [Came::Done, Came::IN_USE]);
    let body = json!({"sessionIds":[A,B]}).to_string();
    let request = format!("POST /sessions/archive HTTP/1.1 {body}");
    assert_eq!(*asked.lock().unwrap(), [request.clone(), request]);
}

#[test]
fn only_an_idle_session_is_archived_where_the_daemon_can_tell() {
    let features = json!(["session_archive", "session_archive_idle_guard"]);
    let restored = json!({"unarchived":[A],"alreadyActive":[],"notFound":[],"errors":[]});
    let (origin, asked) = stand_in(features, vec![(500, json!({})), (200, restored)]);
    let daemon = over(origin).ok().unwrap();
    assert_eq!(daemon.pass(&[A], true), [Came::NO_ANSWER]);
    assert_eq!(daemon.pass(&[A], false), [Came::Done]);
    let asked = asked.lock().unwrap();
    assert!(asked[0].contains(r#""requireIdle":true"#), "{asked:?}");
    assert!(asked[1].starts_with("POST /sessions/unarchive ") && !asked[1].contains("requireIdle"));
}

#[test]
fn a_qwen_without_an_archive_needs_an_update() {
    let (origin, _) = stand_in(json!(["session_list"]), Vec::new());
    let needs = Came::cannot(Cannot::NeedsUpdate);
    assert_eq!(over(origin).err(), Some(needs));
    let (origin, _) = stand_in(json!([]), Vec::new());
    let wrong = daemon::Daemon::over(origin, "other".into(), None);
    assert_eq!(wrong.err(), Some(Came::NO_ANSWER), "not its key");
}

#[test]
fn each_session_is_told_by_the_list_it_is_in() {
    let error = |words: &str| json!({"errors":[{"sessionId":A,"error":words}]});
    let said = |words: &str| Came::Refused {
        said: Some(words.into()),
    };
    for (answer, came) in [
        (json!({"alreadyArchived":[A]}), Came::Done),
        (json!({"alreadyActive":[A]}), Came::Done),
        (json!({"notFound":[A]}), Came::REFUSED),
        (json!({"archived":[B]}), Came::NO_ANSWER),
        (
            error("Session x has active or unconfirmed work"),
            Came::IN_USE,
        ),
        (
            error("Session write ownership could not be verified."),
            Came::NO_ANSWER,
        ),
        (error("exists in both"), said("exists in both")),
        (Value::Null, Came::NO_ANSWER),
    ] {
        assert_eq!(daemon::came(&answer, A), came, "{answer}");
    }
}

#[test]
fn its_address_is_read_from_the_line_it_prints() {
    let line = "qwen serve listening on http://127.0.0.1:55051 (mode=http-bridge, workspace=/w)";
    assert_eq!(
        daemon::listens_at(line).as_deref(),
        Some("http://127.0.0.1:55051")
    );
    for other in [
        "",
        "qwen serve: bound",
        "http://0.0.0.0:1",
        "http://127.0.0.1:x",
    ] {
        assert_eq!(daemon::listens_at(other), None);
    }
}

/// A home of Qwen's own in the fixture's folder.
fn config(fixture: &StartFixture) -> (StartConfig, PathBuf) {
    let home = fixture.root.join("qwen");
    let mut config = fixture.config();
    for variable in ["QWEN_HOME", "QWEN_RUNTIME_DIR"] {
        let value = home.to_string_lossy().into_owned();
        config.environment.insert(variable.into(), value);
    }
    (config, home)
}

fn session(id: &str, folder: &Path) -> SessionRef {
    SessionRef {
        folder: Some(folder.into()),
        ..SessionRef::new(format!("qwen:{id}"))
    }
}

/// The daemon runs on loopback with a key of its own and none of the
/// person's servers and hooks.
#[test]
fn it_is_started_for_one_folder_with_a_key_and_in_safe_mode() {
    let fixture = StartFixture::new();
    let (config, _) = config(&fixture);
    let plan = daemon::serve(&config, &fixture.root.join("qwen"), &fixture.root, "key");
    let folder = fixture.root.to_string_lossy().into_owned();
    assert_eq!(plan.arguments[..3], ["serve", "--hostname", "127.0.0.1"]);
    assert!(plan.arguments.contains(&"--require-auth".to_owned()));
    assert_eq!(
        plan.arguments[plan.arguments.len() - 2..],
        ["--workspace".to_owned(), folder]
    );
    assert_eq!(plan.environment["QWEN_SERVER_TOKEN"], "key");
    assert_eq!(plan.environment["QWEN_CODE_SAFE_MODE"], "1");
    assert_eq!(plan.directory.as_deref(), Some(fixture.root.as_path()));
}

#[test]
fn nothing_is_started_for_a_session_that_is_open_or_whose_folder_is_gone() {
    let fixture = StartFixture::new();
    let (config, home) = config(&fixture);
    let registry = home.join("sessions");
    let chats = home.join("projects/-w/chats");
    fs::create_dir_all(&registry).unwrap();
    fs::create_dir_all(&chats).unwrap();
    // No such program: it fails the test where it is started all the same.
    let driver = SessionDriver::new(config.clone(), |_, _| {
        Some(std::env::temp_dir().join("none"))
    });
    let open = session(A, &fixture.root);
    let gone = session(B, &fixture.root.join("gone"));
    assert_eq!(driver.along_session(&open), Along::Yes);
    assert_eq!(driver.along_session(&gone), Along::No(Cannot::FolderGone));
    let now = chrono::Utc::now().timestamp_millis();
    let pid = std::process::id();
    let register = |pid: u32, at: i64| {
        let record = json!({"pid":pid,"sessionId":A,"startedAt":at});
        fs::write(registry.join("1.json"), record.to_string()).unwrap();
    };
    register(pid, now);
    assert_eq!(driver.along_session(&open), Along::WhenFree);
    assert_eq!(
        driver.archive(&[open.clone(), gone]),
        [Came::IN_USE, Came::cannot(Cannot::FolderGone)]
    );
    // A process that is gone, and the file beside the log alone.
    register(999_999_999, now);
    assert_eq!(driver.along_session(&open), Along::Yes);
    let beside = json!({"pid":pid,"session_id":A,"started_at":now as f64 / 1000.0});
    fs::write(chats.join(format!("{A}.runtime.json")), beside.to_string()).unwrap();
    assert_eq!(driver.along_session(&open), Along::WhenFree);
    let none = SessionDriver::new(config, |_, _| None);
    assert_eq!(none.along(), Along::No(Cannot::NotInstalled));
    assert_eq!(none.along_session(&open), Along::No(Cannot::NotInstalled));
}

/// The Qwen Code on this computer, or the one `AGENT_HUD_TEST_QWEN` names,
/// in a home and a folder of the test's own. No model is asked.
#[test]
#[ignore = "starts the Qwen Code on this computer"]
fn the_real_one_archives_and_restores() {
    let fixture = StartFixture::new();
    let (config, home) = config(&fixture);
    let driver = SessionDriver::new(config, |_, _| {
        let named = std::env::var_os("AGENT_HUD_TEST_QWEN").map(PathBuf::from);
        named.or_else(|| {
            let env = std::env::vars().collect();
            crate::os::find_engine(&crate::os::home_dir().ok()?, &env, "qwen")
        })
    });
    let work = fixture.root.canonicalize().unwrap();
    let project = work
        .to_string_lossy()
        .replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    let chats = home.join("projects").join(project).join("chats");
    fs::create_dir_all(&chats).unwrap();
    let line = json!({"uuid":"a1","parentUuid":null,"sessionId":A,"type":"user",
        "timestamp":"2026-12-13T10:00:00.000Z","cwd":work,"version":"0.24.3",
        "message":{"role":"user","parts":[{"text":"hello"}]}});
    let log = chats.join(format!("{A}.jsonl"));
    let archived = chats.join("archive").join(format!("{A}.jsonl"));
    fs::write(&log, format!("{line}\n")).unwrap();
    let both = [session(A, &work), session(B, &work)];
    let began = std::time::Instant::now();
    assert_eq!(driver.archive(&both), [Came::Done, Came::REFUSED]);
    println!("archived in {:?}", began.elapsed());
    assert!(!log.exists() && archived.exists());
    assert_eq!(driver.archive(&both[..1]), [Came::Done], "it is already");
    assert_eq!(driver.restore(&both[..1]), [Came::Done]);
    assert!(log.exists() && !archived.exists());
    assert_eq!(driver.restore(&both[..1]), [Came::Done]);
}
