use super::watch::changed_paths;
use super::*;
use notify::{Event, EventKind};
use serde_json::json;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn a_session_record_keeps_its_first_surface() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path();
    let at = now_ms() - 10_000;
    let origin = |offset: i64, surface: &str| HookEvent {
        source: "claude".into(),
        session_id: "s1".into(),
        kind: "origin".into(),
        at_ms: at + offset,
        data: json!({"host":"cli","surface":surface}),
    };
    for (offset, surface) in [(0, "cli:iterm"), (5, "cli:ghostty"), (9, "cli:warp")] {
        record_event(data, &origin(offset, surface)).unwrap();
    }
    let path = data
        .join("hooks/inbox")
        .join(format!("{}.json", key(&origin(0, ""))));
    let (kept, _) = read(&path).unwrap();
    assert_eq!(kept.data["surface"], "cli:warp");
    assert_eq!(kept.data["first"], json!({"surface":"cli:iterm","at":at}));
    // An older report changes nothing.
    record_event(data, &origin(-5, "cli:terminal")).unwrap();
    assert_eq!(read(&path).unwrap().0.data, kept.data);
    let surface = agent_hud_agents::naming::surfaces::Surface::parse("mobile:iphone").unwrap();
    record_delivery(data, "claude", "s1", &surface, at).unwrap();
    record_delivery(data, "claude", "s1", &surface, at + 1).unwrap();
    let delivery = HookEvent {
        kind: "delivery".into(),
        ..origin(0, "")
    };
    let path = data
        .join("hooks/inbox")
        .join(format!("{}.json", key(&delivery)));
    let (kept, _) = read(&path).unwrap();
    assert_eq!(
        kept.data["first"],
        json!({"surface":"mobile:iphone","at":at})
    );
}

#[test]
fn a_session_keeps_the_title_its_first_prompt_gave() {
    let root = tempfile::tempdir().unwrap();
    let data = &root.path().join("data");
    let at = now_ms() - 10_000;
    let observation = |offset: i64, title: Option<&str>| HookEvent {
        source: "trae".into(),
        session_id: "trae:c1".into(),
        kind: "session-observation".into(),
        at_ms: at + offset,
        data: json!({"turnId":"c1","state":"running","title":title}),
    };
    record_event(data, &observation(0, Some("Fix the login"))).unwrap();
    record_event(data, &observation(5, None)).unwrap();
    let path = data
        .join("hooks/inbox")
        .join(format!("{}.json", key(&observation(0, None))));
    let (kept, _) = read(&path).unwrap();
    assert_eq!(kept.at_ms, at + 5);
    assert_eq!(kept.data["title"], "Fix the login");
    // A later prompt does not rename it.
    record_event(data, &observation(9, Some("Add tests"))).unwrap();
    assert_eq!(read(&path).unwrap().0.data["title"], "Fix the login");
}

#[test]
fn concurrent_account_callbacks_keep_the_newest_report() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path();
    let directory = data.join("hooks/inbox");
    prepare(&data.join("hooks")).unwrap();
    prepare(&directory).unwrap();
    let lock = lock(&directory, ACCOUNT_LOCK).unwrap();
    let (started_tx, started_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let at = now_ms() - 1_000;
    let mut workers = Vec::new();
    for index in 0..16 {
        let data = data.to_path_buf();
        let started = started_tx.clone();
        let done = done_tx.clone();
        workers.push(std::thread::spawn(move || {
            let event = HookEvent {
                source: "antigravity".into(),
                session_id: "one-account".into(),
                kind: "account".into(),
                at_ms: at + index,
                data: json!({"sample": index}),
            };
            started.send(()).unwrap();
            record_event(&data, &event).unwrap();
            done.send(()).unwrap();
        }));
    }
    for _ in 0..16 {
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    assert!(
        matches!(
            done_rx.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ),
        "callbacks must wait for the other writer's timestamp/rename transaction"
    );
    drop(lock);
    for worker in workers {
        worker.join().unwrap();
    }
    let records = fs::read_dir(&directory)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_record(path))
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 1);
    let (event, _) = read(&records[0]).unwrap();
    assert_eq!(event.at_ms, at + 15);
    assert_eq!(event.data["sample"], 15);
    for lock in [ACCOUNT_LOCK, STANDING_LOCK] {
        let event = Event::new(EventKind::Any).add_path(directory.join(lock));
        assert!(changed_paths(&directory, Ok(event)).is_none(), "{lock}");
    }
}

mod standings {
    use super::super::*;
    use agent_hud_agents::acp::standing::{Hook, Prompted, Runner};
    use serde_json::json;

    const KIMI: (&str, &str) = ("kimi", "kimi:session_1:main");

    fn hook(runner: Runner) -> Hook {
        Hook {
            id: None,
            runner: Some(runner),
            process: Some("7@1".into()),
        }
    }

    /// Whether the session is proven, its latest prompt come at `at`.
    fn proven(data: &Path, session: (&str, &str), at: i64) -> bool {
        standing(data, session).proven(&Prompted {
            at: Some(at),
            desktop_at: None,
        })
    }

    #[test]
    fn a_sessions_standing_is_kept_on_disk_and_is_its_own() {
        let root = tempfile::tempdir().unwrap();
        let (data, now) = (root.path().join("data"), now_ms());
        assert!(!proven(&data, KIMI, now), "none is kept");
        note_turn(&data, KIMI, Event::Began(hook(Runner::Cli)), now).unwrap();
        // Another process notes the turn's end, from what the first kept.
        let ended = Event::Ended(Hook {
            id: None,
            runner: None,
            process: Some("7@1".into()),
        });
        note_turn(&data, KIMI, ended, now + 1).unwrap();
        assert!(proven(&data, KIMI, now));
        for other in [
            ("kimi", "kimi:session_2:main"),
            ("claude", "kimi:session_1:main"),
        ] {
            assert!(!proven(&data, other, now), "{other:?}");
        }
        note_turn(&data, KIMI, Event::Ended(hook(Runner::Other)), now + 2).unwrap();
        assert!(!proven(&data, KIMI, now));
    }

    /// What says where a session started, whenever it comes and whatever it
    /// says, is no proof and takes none away; nor does it have to come.
    #[test]
    fn no_origin_changes_whose_a_session_is() {
        let root = tempfile::tempdir().unwrap();
        let now = now_ms();
        for (runner, expected) in [(Runner::Cli, true), (Runner::Other, false)] {
            let data = root.path().join(format!("{runner:?}"));
            note_turn(&data, KIMI, Event::Began(hook(runner)), now).unwrap();
            note_turn(&data, KIMI, Event::Ended(hook(runner)), now + 10).unwrap();
            assert_eq!(proven(&data, KIMI, now), expected, "none came");
            for (event_name, host, surface, at) in [
                // A session's start, where there is no lock yet.
                ("SessionStart", "unsupported", None, now + 20),
                // The same prompt's, done after the one that reports it.
                ("UserPromptSubmit", "unsupported", None, now + 5),
                (
                    "UserPromptSubmit",
                    "desktop",
                    Some("desktop:kimi"),
                    now + 30,
                ),
                ("UserPromptSubmit", "cli", Some("cli:iterm"), now + 40),
            ] {
                let origin = HookEvent {
                    source: KIMI.0.into(),
                    session_id: KIMI.1.into(),
                    at_ms: at,
                    kind: "origin".into(),
                    data: json!({"eventName":event_name,"host":host,"surface":surface}),
                };
                record_event(&data, &origin).unwrap();
                assert_eq!(proven(&data, KIMI, now), expected, "{event_name} {host}");
            }
        }
    }

    #[test]
    fn a_standing_that_cannot_be_read_or_is_old_proves_nothing() {
        let root = tempfile::tempdir().unwrap();
        let (data, now) = (root.path().join("data"), now_ms());
        let month = 30 * 86_400_000;
        note_turn(
            &data,
            KIMI,
            Event::Ended(hook(Runner::Cli)),
            now - month + 60_000,
        )
        .unwrap();
        assert!(proven(&data, KIMI, now - month));
        note_turn(
            &data,
            ("kimi", "old"),
            Event::Ended(hook(Runner::Cli)),
            now - month,
        )
        .unwrap();
        assert!(!proven(&data, ("kimi", "old"), now - month));
        let path = data
            .join("hooks/inbox")
            .join(format!("{}.json", key(&standing_record(KIMI.0, KIMI.1))));
        for spoilt in ["", "{", "[]"] {
            fs::write(&path, spoilt).unwrap();
            assert!(!proven(&data, KIMI, now - month), "{spoilt}");
        }
        // The next turn proves it again.
        note_turn(&data, KIMI, Event::Ended(hook(Runner::Cli)), now).unwrap();
        assert!(proven(&data, KIMI, now));
    }

    /// Many hooks at once each add to what the others kept.
    #[test]
    fn notes_made_at_once_are_all_kept() {
        let root = tempfile::tempdir().unwrap();
        let (data, now) = (root.path().join("data"), now_ms());
        note_turn(&data, KIMI, Event::Ended(hook(Runner::Cli)), now).unwrap();
        std::thread::scope(|scope| {
            for n in 0..16 {
                let data = &data;
                scope.spawn(move || match n {
                    7 => note_turn(data, KIMI, Event::Ended(hook(Runner::Other)), now + 1),
                    _ => note_turn(data, KIMI, Event::Sent, now + n),
                });
            }
        });
        assert!(!proven(&data, KIMI, now), "{:?}", standing(&data, KIMI));
    }
}

#[test]
fn concurrent_subagents_have_distinct_slots_and_each_stop_replaces_its_start() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let at = now_ms();
    let event = |name: &str, id: &str, offset| {
        agent_hud_agents::parse_event(
            "claude",
            "--session-origin-hook",
            &json!({"hook_event_name":name,"session_id":"s","agent_id":id}),
            at + offset,
        )
        .unwrap()
        .unwrap()
    };
    let first = event("SubagentStart", "a", 0);
    let second = event("SubagentStart", "b", 0);
    let stop = event("SubagentStop", "a", 1);
    for e in [&first, &second, &stop, &first] {
        record_event(&data, e).unwrap();
    }
    for e in [&stop, &second] {
        let path = data
            .join("hooks/inbox")
            .join(format!("{}.json", key(e)));
        assert_eq!(read(&path).unwrap().0.data, e.data);
    }
}
