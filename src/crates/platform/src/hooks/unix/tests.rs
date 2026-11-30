use super::*;
use crate::hooks::now_ms;
use agent_hud_agents::HookEvent;
use serde_json::json;

#[test]
fn an_event_a_callback_could_not_write_is_kept_by_the_app() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    let _server = Server::start(
        &data,
        Requests::default(),
        Arc::new(|| {}),
        super::super::reminders::Reminders::default(),
    )
    .unwrap();
    let event = |source: &str| HookEvent {
        source: source.into(),
        session_id: format!("{source}:c1"),
        at_ms: now_ms(),
        kind: "session-observation".into(),
        data: json!({"turnId":"c1","state":"running","title":"Fix the login"}),
    };
    let hand = |source: &str, event: HookEvent| {
        send(
            &data,
            source,
            "--completion-hook",
            &json!({"transcript_path":null,"event":event}),
        )
        .unwrap()
    };
    // Another client's event, or one no hook reports, is not taken.
    hand("trae", event("trae-cn"));
    hand(
        "trae",
        HookEvent {
            kind: "delivery".into(),
            ..event("trae")
        },
    );
    hand("trae", event("trae"));
    let records = fs::read_dir(data.join("hooks/inbox"))
        .unwrap()
        .flatten()
        .filter(|entry| super::super::inbox::is_record(&entry.path()))
        .map(|entry| fs::read(entry.path()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 1);
    let kept: HookEvent = serde_json::from_slice(&records[0]).unwrap();
    assert_eq!(kept.session_id, "trae:c1");
    assert_eq!(kept.data["title"], "Fix the login");
}

/// A hook that cannot keep its event hands it to the app, which hands a
/// message over for it: never in a turn Agent HUD's ACP helper runs, which
/// only the hook can see, and as ever anywhere else.
#[test]
fn the_app_holds_back_what_the_hook_marked_and_hands_the_rest_over_once() {
    use crate::claude_plugin::PromptState;
    use crate::hooks::hand_over_tests::{helper, Computer, KEY};
    let computer = Computer::new();
    let data = computer.data();
    crate::os::private_directory(&data.join("hooks")).unwrap();
    // Where the inbox would be is a file: no event is kept, by anyone.
    fs::write(data.join("hooks/inbox"), "").unwrap();
    let (kimi, own) = ("/me/.kimi-code/bin/kimi", helper("/Resources"));
    let event = HookEvent {
        source: "kimi".into(),
        session_id: "kimi:session_1:main".into(),
        at_ms: now_ms(),
        kind: "completion".into(),
        data: json!({}),
    };
    assert!(crate::hooks::record_event(&data, &event).is_err());
    computer.leave(KEY, &["First", "Second"]);
    assert_eq!(computer.stop(&[kimi]), None, "no app to claim for it");
    assert_eq!(computer.state("First"), PromptState::Waiting);

    let _server = Server::start(
        &data,
        Requests::default(),
        Arc::new(|| {}),
        super::super::reminders::Reminders::default(),
    )
    .unwrap();
    for above in [&[kimi, &*own][..], &["/me/npm/bin/node", &*own]] {
        assert_eq!(computer.stop(above), None, "{above:?}");
        for id in ["First", "Second"] {
            assert_eq!(computer.state(id), PromptState::Waiting, "{above:?}");
        }
    }
    for expected in [Some("First"), Some("Second"), None] {
        assert_eq!(computer.stop(&[kimi]).as_deref(), expected);
    }

    // TRAE, whose sandbox keeps its hooks from writing, needs no mark.
    computer.leave("trae--c1", &["Third"]);
    let stop =
        json!({"session_id":"c1","hook_event_name":"Stop","cwd":"/w","workspace_roots":["/w"]});
    let reply = computer.completion("trae", stop.clone(), &["/bin/trae", &own]);
    assert_eq!(reply, json!({"decision":"block","reason":"Third"}));
    let again = computer.completion("trae", stop, &["/bin/trae"]);
    assert_eq!(again, json!({}));
}

/// The app's own way to a hand-over, whose stop it cannot have seen: it
/// notes nothing that hides a prompt. One the hook noted itself before it
/// handed its event over is still its own.
#[test]
fn what_the_app_hands_over_counts_only_where_the_hook_noted_its_stop() {
    use crate::hooks::hand_over_tests::{
        completion, hides_no_prompt, proven_at, Computer, KEY, KIMI,
    };
    use agent_hud_agents::acp::standing::{Event, Hook, Runner};
    let by_the_app = |computer: &Computer, stop: &HookEvent| {
        let _server = Server::start(
            &computer.data(),
            Requests::default(),
            Arc::new(|| {}),
            super::super::reminders::Reminders::default(),
        )
        .unwrap();
        let handed = json!({"transcript_path":null,"event":stop});
        send(&computer.data(), KIMI.0, "--completion-hook", &handed).unwrap()
    };
    hides_no_prompt(by_the_app);

    let computer = Computer::new();
    let data = computer.data();
    let stop = completion(
        KIMI.0,
        KIMI.1,
        json!({"underAcpHelper":false,"stopId":"its own"}),
    );
    let noted = Event::Ended(Hook {
        id: Some("its own".into()),
        runner: Some(Runner::Cli),
        process: None,
    });
    crate::hooks::note_turn(&data, KIMI, noted, stop.at_ms).unwrap();
    assert!(!proven_at(&data, stop.at_ms + 300));
    computer.leave(KEY, &["First"]);
    assert!(by_the_app(&computer, &stop).is_some());
    assert!(proven_at(&data, stop.at_ms + 300));
}

/// Approving automatically: the app answers and closes its side at once,
/// while Claude Code's callback is still setting up its transcript watch;
/// the answer still reaches it.
#[test]
fn an_answer_at_once_reaches_a_callback_that_watches_its_transcript() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    let requests = Requests::default();
    requests.set_auto_approve(agent_hud_core::requests::AutoApprove::from_settings(
        &json!({"autoApprove": true}),
    ));
    let _server = Server::start(
        &data,
        requests,
        Arc::new(|| {}),
        super::super::reminders::Reminders::default(),
    )
    .unwrap();
    let transcript = root.path().join("s1.jsonl");
    let input = json!({"command":"cargo test"});
    fs::write(
        &transcript,
        format!(
            "{}\n",
            json!({"message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":input}]}})
        ),
    )
    .unwrap();
    let payload = json!({"session_id":"s1","cwd":"/w","hook_event_name":"PermissionRequest",
        "tool_name":"Bash","tool_input":input,"transcript_path":transcript});
    let reply = send(&data, "claude", "--permission-hook", &payload)
        .unwrap()
        .unwrap();
    assert_eq!(reply["hookSpecificOutput"]["decision"]["behavior"], "allow");
}
