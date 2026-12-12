//! A held permission request across a relaunch of the app, on this system's
//! channel (a Unix socket, or a named pipe on Windows).
use super::*;
use crate::hooks::now_ms;
use agent_hud_core::requests::Requests;
use serde_json::json;
use std::sync::Arc;

/// Starts an app's side of the channel. Another test starting a program can
/// hold a copy of the lock the app before it just let go, for the moment
/// between its fork and its exec, so a refusal is tried again for a while.
fn start(data: &std::path::Path, requests: &Requests) -> Server {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        match Server::start(
            data,
            requests.clone(),
            Arc::new(|| {}),
            super::super::reminders::Reminders::default(),
        ) {
            Ok(server) => return server,
            Err(error) if std::time::Instant::now() >= deadline => panic!("{error}"),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
}

fn waiting(requests: &Requests) -> Option<String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        if let Some(view) = requests.views(now_ms()).into_iter().next() {
            return view["id"].as_str().map(str::to_owned);
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    None
}

/// The app relaunches (a test build, an update) while a request waits: the
/// hook hands the request to the new app, whose answer reaches the client.
#[test]
fn a_waiting_request_survives_a_relaunch_of_the_app() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    let first = Requests::default();
    let server = start(&data, &first);
    let payload = json!({"session_id":"s1","cwd":"/w","hook_event_name":"PermissionRequest",
        "tool_name":"Bash","tool_input":{"command":"cargo test"},"transcript_path":null});
    let hook = {
        let data = data.clone();
        std::thread::spawn(move || send(&data, "claude", "--permission-hook", &payload))
    };
    assert!(waiting(&first).is_some(), "the first app holds the request");
    drop(server);
    let second = Requests::default();
    let _server = start(&data, &second);
    let id = waiting(&second).expect("the next app holds the request again");
    second
        .answer(&id, &json!({"kind":"allow"}), now_ms())
        .unwrap();
    let reply = hook.join().unwrap().unwrap().unwrap();
    assert_eq!(reply["hookSpecificOutput"]["decision"]["behavior"], "allow");
}

/// A request the running app does not take (no client of its own asks it)
/// is left to the client at once, not handed over again.
#[test]
fn a_request_the_app_leaves_returns_at_once() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    let requests = Requests::default();
    let _server = start(&data, &requests);
    let started = std::time::Instant::now();
    let payload = json!({"session_id":"s1","tool_name":"Bash","tool_input":{}});
    let reply = send(&data, "no-such-client", "--permission-hook", &payload).unwrap();
    assert_eq!(reply, None);
    assert!(requests.views(now_ms()).is_empty());
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
}
