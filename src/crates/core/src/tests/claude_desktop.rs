//! The Claude desktop app: which sessions it opens, its archive, and the
//! questions it asks in its own window and how they are answered.
use super::*;

#[test]
fn claude_desktop_targets_only_its_own_sessions_and_archiving_there_shows_without_a_log_change() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let root = home.join(".claude/projects/test");
    fs::create_dir_all(&root).unwrap();
    let cli = "66666666-6666-4666-8666-666666666666";
    let desk = "77777777-7777-4777-8777-777777777777";
    let at = Utc::now().to_rfc3339();
    for (id, entrypoint) in [(cli, "cli"), (desk, "claude-desktop")] {
        let line = json!({"sessionId":id,"entrypoint":entrypoint,"timestamp":at,"type":"assistant","message":{"id":format!("m-{id}"),"model":"claude-fable-5","usage":{"input_tokens":1,"output_tokens":1}}});
        fs::write(root.join(format!("{id}.jsonl")), format!("{line}\n")).unwrap();
    }
    let tabs = home.join("Library/Application Support/Claude/claude-code-sessions/org/acct");
    fs::create_dir_all(&tabs).unwrap();
    let tab = |local: &str, cli_id: &str, archived: bool| {
        fs::write(
            tabs.join(format!("{local}.json")),
            json!({"sessionId":local,"cliSessionId":cli_id,"isArchived":archived}).to_string(),
        )
        .unwrap();
    };
    let cli_tab = "local_88888888-8888-4888-8888-888888888888";
    let desk_tab = "local_99999999-9999-4999-8999-999999999999";
    tab(cli_tab, cli, false);
    tab(desk_tab, desk, false);
    let mut backend = fixture(home);
    let snapshot = backend.request("snapshot", json!({})).unwrap();
    let target = |snapshot: &Value, id: &str| {
        snapshot["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id)
            .map(|s| s["navigationTarget"].clone())
    };
    assert_eq!(
        target(&snapshot, cli),
        Some(Value::Null),
        "a CLI session open in a Desktop tab stays where it runs"
    );
    assert_eq!(
        target(&snapshot, desk),
        Some(json!({"kind":"claude-desktop","id":desk_tab}))
    );
    tab(desk_tab, desk, true);
    let snapshot = backend.request("refresh", json!({})).unwrap();
    assert_eq!(
        target(&snapshot, desk),
        None,
        "archived in the app: no longer listed, no log change needed"
    );
}

#[test]
fn a_claude_job_returns_to_its_imported_tab_before_the_transcript_changes() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let id = "11111111-2222-4333-8444-555555555555";
    let tab = "local_66666666-7777-4888-8999-000000000000";
    let project = home.join(".claude/projects/test");
    let job = home.join(".claude/jobs/abc123");
    let tabs = home.join("Library/Application Support/Claude/claude-code-sessions/org/acct");
    for directory in [&project, &job, &tabs] {
        fs::create_dir_all(directory).unwrap();
    }
    let line = json!({
        "sessionId":id,"entrypoint":"cli","timestamp":Utc::now().to_rfc3339(),"type":"assistant",
        "message":{"id":"m-job","model":"claude-fable-5","usage":{"input_tokens":1,"output_tokens":1}}
    });
    fs::write(project.join(format!("{id}.jsonl")), format!("{line}\n")).unwrap();
    fs::write(
        job.join("state.json"),
        json!({"state":"done","sessionId":id}).to_string(),
    )
    .unwrap();
    let mut backend = fixture(home);
    let mut target = || {
        let snapshot = backend.request("refresh", json!({})).unwrap();
        let rows = snapshot["sessions"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["id"], id);
        rows[0]["navigationTarget"].clone()
    };
    assert_eq!(
        target(),
        json!({"kind":"claude-background-job","id":id,"job":"abc123"})
    );
    // Claude has imported the job but kept its state file and CLI transcript.
    fs::write(
        tabs.join(format!("{tab}.json")),
        json!({"sessionId":tab,"cliSessionId":id,"isArchived":false}).to_string(),
    )
    .unwrap();
    assert_eq!(target(), json!({"kind":"claude-desktop","id":tab}));
}

#[test]
fn claude_desktop_archive_filtering_navigation_targets_and_asks() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let claude_root = home.join(".claude/projects/test");
    fs::create_dir_all(&claude_root).unwrap();

    let active_id = "11111111-2222-3333-4444-555555555555";
    let archived_id = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
    let local_active = "local_99999999-8888-7777-6666-555555555555";
    let local_archived = "local_00000000-1111-2222-3333-444444444444";

    let desktop_dir =
        home.join("Library/Application Support/Claude/claude-code-sessions/org1/acct1");
    fs::create_dir_all(&desktop_dir).unwrap();
    fs::write(
        desktop_dir.join(format!("{local_active}.json")),
        json!({
            "sessionId": local_active,
            "cliSessionId": active_id,
            "isArchived": false
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        desktop_dir.join(format!("{local_archived}.json")),
        json!({
            "sessionId": local_archived,
            "cliSessionId": archived_id,
            "isArchived": true
        })
        .to_string(),
    )
    .unwrap();

    let now = Utc::now().to_rfc3339();
    let active_path = claude_root.join(format!("{active_id}.jsonl"));
    fs::write(
        &active_path,
        format!(
            "{}\n{}\n",
            json!({
                "sessionId": active_id,
                "entrypoint": "claude-desktop",
                "timestamp": now,
                "type": "user",
                "uuid": "u1",
                "message": {"role": "user", "content": "Ship feature"}
            }),
            json!({
                "sessionId": active_id,
                "entrypoint": "claude-desktop",
                "timestamp": now,
                "type": "assistant",
                "message": {
                    "id": "m1",
                    "role": "assistant",
                    "model": "claude-sonnet-4-6",
                    "usage": {"input_tokens": 100, "output_tokens": 50},
                    "content": [{
                        "type": "tool_use",
                        "id": "toolu_wrap1",
                        "name": "mcp__ccd_turn__wrap_up",
                        "input": {
                            "recap": "Implemented the feature and passed tests.",
                            "ask": "Would you like me to commit and open a PR?",
                            "actions": [
                                {"action": "commit"},
                                {"label": "Run benchmarks", "message": "Please run benchmarks first"}
                            ]
                        }
                    }]
                }
            })
        ),
    )
    .unwrap();

    let archived_path = claude_root.join(format!("{archived_id}.jsonl"));
    fs::write(
        &archived_path,
        format!(
            "{}\n",
            json!({
                "sessionId": archived_id,
                "timestamp": now,
                "type": "assistant",
                "message": {
                    "id": "m2",
                    "role": "assistant",
                    "model": "claude-sonnet-4-6",
                    "usage": {"input_tokens": 200, "output_tokens": 40}
                }
            })
        ),
    )
    .unwrap();

    let mut backend = fixture(home);
    let snap = backend.request("snapshot", json!({})).unwrap();
    // Totals include both active (150) and archived (240) = 390
    assert_eq!(snap["totals"]["total"], 390);
    // Only the non-archived session is listed
    let sessions = snap["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0]["id"], active_id);
    assert_eq!(
        sessions[0]["navigationTarget"],
        json!({"kind": "claude-desktop", "id": local_active})
    );
    assert_eq!(sessions[0]["state"], "waiting");

    // The wrap_up next-step box is surfaced in approvals
    let approvals = snap["approvals"].as_array().unwrap();
    assert_eq!(approvals.len(), 1);
    assert_eq!(approvals[0]["sessionId"], active_id);
    assert_eq!(approvals[0]["toolName"], "mcp__ccd_turn__wrap_up");
    assert_eq!(approvals[0]["answersQuestion"], false);
    assert_eq!(
        approvals[0]["questions"][0]["options"],
        json!([
            {"label": "Commit", "description": null},
            {"label": "Run benchmarks", "description": "Please run benchmarks first"}
        ])
    );
}

/// A host that reaches the sessions in `reached`, records what it is
/// given, and refuses with `refusal` when one is set.
#[derive(Default)]
struct FakeReplies {
    reached: std::sync::Mutex<HashSet<String>>,
    refusal: std::sync::Mutex<Option<String>>,
    sent: std::sync::Mutex<Vec<(String, String, String)>>,
}
impl replies::SessionReplies for FakeReplies {
    fn reaches(&self, _source: &str, session: &str) -> Result<(), replies::Unreachable> {
        if self.reached.lock().unwrap().contains(session) {
            Ok(())
        } else {
            Err(replies::Unreachable::new(
                "plugin not loaded".into(),
                Some(replies::AnswerFix::ReloadPlugins),
            ))
        }
    }
    fn reply(&self, source: &str, session: &str, words: &str) -> Result<(), String> {
        if let Some(refusal) = self.refusal.lock().unwrap().clone() {
            return Err(refusal);
        }
        self.sent
            .lock()
            .unwrap()
            .push((source.into(), session.into(), words.into()));
        Ok(())
    }
}

/// A Claude desktop session whose last line asks `name` with `input`.
fn desktop_asking(root: &Path, session: &str, call: &str, name: &str, input: Value) {
    let now = Utc::now().to_rfc3339();
    fs::write(
        root.join(format!("{session}.jsonl")),
        format!(
            "{}\n{}\n",
            json!({"sessionId": session, "entrypoint": "claude-desktop", "timestamp": now, "type": "user",
                   "uuid": format!("u-{call}"), "message": {"role": "user", "content": "Ship feature"}}),
            json!({"sessionId": session, "entrypoint": "claude-desktop", "timestamp": now, "type": "assistant",
                   "message": {"id": format!("m-{call}"), "role": "assistant", "model": "claude-sonnet-4-6",
                               "usage": {"input_tokens": 10, "output_tokens": 5},
                               "content": [{"type": "tool_use", "id": call, "name": name, "input": input}]}})
        ),
    )
    .unwrap();
}

fn desktop_cards(backend: &mut AgentHudCore) -> Vec<Value> {
    backend.request("snapshot", json!({})).unwrap()["approvals"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|card| {
            card["id"]
                .as_str()
                .unwrap_or("")
                .starts_with("claude-desktop-ask:")
        })
        .cloned()
        .collect()
}

#[test]
fn a_claude_desktop_box_is_answered_into_its_session_where_the_host_reaches_it() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let root = home.join(".claude/projects/test");
    fs::create_dir_all(&root).unwrap();
    let boxed = "11111111-2222-3333-4444-555555555555";
    let offered = "66666666-7777-8888-9999-000000000000";
    desktop_asking(
        &root,
        boxed,
        "toolu_box",
        "mcp__ccd_turn__wrap_up",
        json!({
            "recap": "The catch-up task is pushed.",
            "ask": "Put a build on your iPhone?",
            "actions": [
                {"label": "Install on my iPhone", "message": "Build and install it on my iPhone"},
                {"action": "commit"}
            ]
        }),
    );
    desktop_asking(
        &root,
        offered,
        "toolu_offer",
        "mcp__ccd_session__start_session",
        json!({"initiation": "offer", "title": "Clean the build folder", "prompt": "Clean it"}),
    );

    // The public build has no way into a session: both cards say why.
    let mut backend = fixture(home);
    let cards = desktop_cards(&mut backend);
    assert_eq!(cards.len(), 2);
    for card in &cards {
        assert_eq!(card["answersQuestion"], false);
        assert!(card["answerNote"]
            .as_str()
            .is_some_and(|note| !note.is_empty()));
        // Nothing on this Mac would let the public build answer them.
        assert_eq!(card["answerFix"], Value::Null);
    }
    let shown = cards
        .iter()
        .find(|card| card["sessionId"] == boxed)
        .unwrap()["id"]
        .clone();
    let answer =
        json!({"kind": "answer", "answers": {"toolu_box": {"selected": ["Install on my iPhone"]}}});
    assert!(backend
        .request("answer_request", json!({"id": shown, "decision": answer}))
        .is_err());

    // A host that does not reach the session: the box stays display only, with the host's reason.
    let host = std::sync::Arc::new(FakeReplies::default());
    backend.set_session_replies(Some(host.clone()));
    let cards = desktop_cards(&mut backend);
    let card = cards
        .iter()
        .find(|card| card["sessionId"] == boxed)
        .unwrap();
    assert_eq!(card["answersQuestion"], false);
    assert_eq!(card["answerNote"], "plugin not loaded");
    // With the step that would let it answer, for the HUD and the phone to word.
    assert_eq!(card["answerFix"], "reloadPlugins");

    // Once it reaches the session the box is another card, an answerable one; the offer's buttons are the
    // app's own actions, so it stays display only.
    host.reached
        .lock()
        .unwrap()
        .extend([boxed.to_string(), offered.to_string()]);
    let cards = desktop_cards(&mut backend);
    assert_eq!(
        cards.len(),
        2,
        "the display-only box card was replaced, not kept beside"
    );
    let card = cards
        .iter()
        .find(|card| card["sessionId"] == boxed)
        .unwrap()
        .clone();
    assert!(card["id"]
        .as_str()
        .unwrap()
        .starts_with("claude-desktop-ask:reply:"));
    assert_eq!(card["answersQuestion"], true);
    assert_eq!(card["answerNote"], Value::Null);
    assert_eq!(card["answerFix"], Value::Null);
    let offer = cards
        .iter()
        .find(|card| card["sessionId"] == offered)
        .unwrap();
    assert_eq!(offer["answersQuestion"], false);
    assert!(offer["answerNote"].is_string());
    // Its buttons work only in Claude's window, plugin or not.
    assert_eq!(offer["answerFix"], Value::Null);

    // A session the host stops reaching for a while keeps its answerable card; the answer is refused instead.
    host.reached.lock().unwrap().remove(boxed);
    assert!(
        desktop_cards(&mut backend)
            .iter()
            .any(|shown| shown["id"] == card["id"]),
        "not replaced back"
    );
    host.reached.lock().unwrap().insert(boxed.to_string());

    // A refusal leaves the card waiting and says why.
    *host.refusal.lock().unwrap() = Some("the words could not be left".into());
    let refused = backend.request(
        "answer_request",
        json!({"id": card["id"], "decision": answer}),
    );
    assert_eq!(refused.unwrap_err(), "the words could not be left");
    assert!(desktop_cards(&mut backend)
        .iter()
        .any(|shown| shown["id"] == card["id"]));

    // Picking a button sends its message into the session, and the card goes while the log still shows the box.
    *host.refusal.lock().unwrap() = None;
    backend
        .request(
            "answer_request",
            json!({"id": card["id"], "decision": answer}),
        )
        .unwrap();
    assert_eq!(
        *host.sent.lock().unwrap(),
        vec![(
            "claude".to_string(),
            boxed.to_string(),
            "Build and install it on my iPhone".to_string()
        )]
    );
    let cards = desktop_cards(&mut backend);
    assert!(
        cards.iter().all(|shown| shown["sessionId"] != boxed),
        "an answered box has no card, answerable or not"
    );
    host.reached.lock().unwrap().remove(boxed);
    assert!(desktop_cards(&mut backend)
        .iter()
        .all(|shown| shown["sessionId"] != boxed));
}

#[test]
fn answering_claudes_questions_cannot_be_turned_off() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let root = home.join(".claude/projects/test");
    fs::create_dir_all(&root).unwrap();
    let boxed = "11111111-2222-3333-4444-555555555555";
    desktop_asking(
        &root,
        boxed,
        "toolu_box",
        "mcp__ccd_turn__wrap_up",
        json!({
            "recap": "The catch-up task is pushed.",
            "ask": "Put a build on your iPhone?",
            "actions": [{"label": "Install on my iPhone", "message": "Build and install it on my iPhone"}]
        }),
    );
    let mut backend = fixture(home);
    let host = std::sync::Arc::new(FakeReplies::default());
    host.reached.lock().unwrap().insert(boxed.to_string());
    backend.set_session_replies(Some(host.clone()));
    assert_eq!(desktop_cards(&mut backend)[0]["answersQuestion"], true);
    assert_eq!(
        backend.request("snapshot", json!({})).unwrap()["settings"]["claudeAnswers"],
        true
    );

    // A saved or newly set "off" is kept nowhere: the box stays answerable.
    let snapshot = backend
        .request(
            "set_setting",
            json!({"key": "claudeAnswers", "value": false}),
        )
        .unwrap();
    assert_eq!(snapshot["settings"]["claudeAnswers"], true);
    assert_eq!(desktop_cards(&mut backend)[0]["answersQuestion"], true);
}

#[test]
fn a_claude_desktop_box_sends_a_button_label_or_the_users_own_words_and_a_dismissal_sends_nothing()
{
    let view = agent_hud_agents::claude::transcript::desktop_ask_view(
        "claude-desktop-ask:reply:k",
        "s1",
        None,
        &live_facts::DesktopAsk {
            id: "toolu_box".into(),
            response: None,
            kind: "next_step".into(),
            question: "Commit it?".into(),
            recap: Some("Done.".into()),
            options: vec![
                live_facts::DesktopAskOption {
                    label: "Commit".into(),
                    message: None,
                },
                live_facts::DesktopAskOption {
                    label: "Not yet".into(),
                    message: Some("Leave it uncommitted".into()),
                },
            ],
            at: 0,
            offset: None,
        },
        None,
    );
    let words =
        |decision: Value| agent_hud_agents::claude::transcript::desktop_ask_words(&view, &decision);
    assert_eq!(
        words(json!({"kind": "answer", "answers": {"toolu_box": {"selected": ["Commit"]}}}))
            .as_deref(),
        Some("Commit")
    );
    assert_eq!(
        words(json!({"kind": "answer", "answers": {"toolu_box": {"selected": ["Not yet"]}}}))
            .as_deref(),
        Some("Leave it uncommitted")
    );
    assert_eq!(
        words(json!({"kind": "answer", "answers": {"toolu_box": {"selected": [], "custom": "  Wait for CI  "}}})).as_deref(),
        Some("Wait for CI")
    );
    assert_eq!(
        words(json!({"kind": "answer", "answers": {}})),
        None,
        "skipped"
    );
    assert_eq!(words(json!({"kind": "leave"})), None);

    // Put away on the HUD, a box sends nothing and has no card again while it stands, not even an answerable
    // one once the host reaches its session.
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let root = home.join(".claude/projects/test");
    fs::create_dir_all(&root).unwrap();
    let boxed = "11111111-2222-3333-4444-555555555555";
    desktop_asking(
        &root,
        boxed,
        "toolu_box",
        "mcp__ccd_turn__wrap_up",
        json!({"recap": "Done.", "ask": "Commit it?", "actions": [{"action": "commit"}]}),
    );
    let mut backend = fixture(home);
    let host = std::sync::Arc::new(FakeReplies::default());
    backend.set_session_replies(Some(host.clone()));
    let card = desktop_cards(&mut backend).remove(0);
    assert_eq!(card["answersQuestion"], false);
    backend
        .request(
            "answer_request",
            json!({"id": card["id"], "decision": "leave"}),
        )
        .unwrap();
    assert!(host.sent.lock().unwrap().is_empty());
    host.reached.lock().unwrap().insert(boxed.into());
    assert!(
        desktop_cards(&mut backend).is_empty(),
        "nor comes back as an answerable card"
    );
}

/// A Claude desktop session whose turn ended on the answer line `answer`,
/// with `after` written to its log after that, and the app's own record of
/// it holding `answer_box`.
fn desktop_answered(
    home: &Path,
    session: &str,
    tab: &str,
    answer: &str,
    after: Option<Value>,
    answer_box: Value,
) {
    let root = home.join(".claude/projects/test");
    fs::create_dir_all(&root).unwrap();
    let now = Utc::now().to_rfc3339();
    let mut lines = vec![
        json!({"sessionId": session, "entrypoint": "claude-desktop", "timestamp": now, "type": "user",
               "uuid": format!("u-{session}"), "message": {"role": "user", "content": "Check the clip"}}),
        json!({"sessionId": session, "entrypoint": "claude-desktop", "timestamp": now, "type": "assistant",
               "uuid": answer,
               "message": {"id": format!("m-{session}"), "role": "assistant", "model": "claude-sonnet-4-6",
                           "stop_reason": "end_turn",
                           "usage": {"input_tokens": 10, "output_tokens": 5},
                           "content": [{"type": "text", "text": "One moment needs your call.\n\nKeep that moment?"}]}}),
    ];
    lines.extend(after);
    fs::write(
        root.join(format!("{session}.jsonl")),
        lines
            .iter()
            .map(|line| format!("{line}\n"))
            .collect::<String>(),
    )
    .unwrap();
    let account = home.join("Library/Application Support/Claude/claude-code-sessions/org1/acct1");
    fs::create_dir_all(&account).unwrap();
    fs::write(
        account.join(format!("{tab}.json")),
        json!({"sessionId": tab, "cliSessionId": session, "isArchived": false, "answerBox": answer_box})
            .to_string(),
    )
    .unwrap();
}

#[test]
fn a_box_the_claude_app_drew_itself_is_a_card_while_it_stands_under_the_latest_answer() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let boxed = "11111111-2222-3333-4444-555555555555";
    let stale = "22222222-3333-4444-5555-666666666666";
    let answered = "33333333-4444-5555-6666-777777777777";
    let recapped = "44444444-5555-6666-7777-888888888888";
    let answer = |n: u8| format!("8b0db660-0000-4000-8000-00000000000{n}");
    let asks = |after: &str| {
        json!({"afterUuid": after, "recap": "Checked the clip.", "ask": "Keep that moment?",
               "actions": [{"label": "Cut it"}, {"label": "Keep it"}]})
    };
    // The box stands under the answer the session's turn ended with.
    desktop_answered(
        home,
        boxed,
        "local_11111111-1111-4111-8111-111111111111",
        &answer(1),
        None,
        asks(&answer(1)),
    );
    // A box the app still keeps from an earlier answer is not this answer's.
    desktop_answered(
        home,
        stale,
        "local_22222222-2222-4222-8222-222222222222",
        &answer(2),
        None,
        asks(&answer(9)),
    );
    // Answered in the app: the next prompt follows the answer in the log,
    // whatever the app's record still holds.
    desktop_answered(
        home,
        answered,
        "local_33333333-3333-4333-8333-333333333333",
        &answer(3),
        Some(
            // A second on: Windows' clock can give the same instant twice.
            json!({"sessionId": answered, "entrypoint": "claude-desktop",
                   "timestamp": (Utc::now() + chrono::Duration::seconds(1)).to_rfc3339(),
                   "type": "user", "uuid": "u-next", "message": {"role": "user", "content": "Cut it"}}),
        ),
        asks(&answer(3)),
    );
    // A box that only recaps the turn asks nothing.
    desktop_answered(
        home,
        recapped,
        "local_44444444-4444-4444-8444-444444444444",
        &answer(4),
        None,
        json!({"afterUuid": answer(4), "recap": "Explained it."}),
    );

    let mut backend = fixture(home);
    let host = std::sync::Arc::new(FakeReplies::default());
    backend.set_session_replies(Some(host.clone()));
    let cards = desktop_cards(&mut backend);
    assert_eq!(cards.len(), 1, "{cards:?}");
    let card = &cards[0];
    assert_eq!(card["sessionId"], boxed);
    // The same card as a wrap-up call's box, for every reader of it.
    assert_eq!(card["kind"], "question");
    assert_eq!(card["toolName"], "mcp__ccd_turn__wrap_up");
    assert_eq!(card["summary"], "Keep that moment?");
    assert_eq!(card["detail"], "Checked the clip.");
    assert_eq!(
        card["questions"][0]["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|option| option["label"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["Cut it", "Keep it"]
    );
    // The host does not reach the session yet: display only.
    assert_eq!(card["answersQuestion"], false);
    // Its session waits on its owner, as one with a call's box does.
    let snapshot = backend.request("snapshot", json!({})).unwrap();
    let state = |snapshot: &Value, id: &str| {
        snapshot["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|session| session["id"] == id)
            .map(|session| session["state"].clone())
    };
    assert_eq!(state(&snapshot, boxed), Some(json!("waiting")));
    assert_eq!(state(&snapshot, stale), Some(json!("idle")));

    // Reached, a button's words go into the session as the app's own click sends them.
    host.reached.lock().unwrap().insert(boxed.into());
    let card = desktop_cards(&mut backend).remove(0);
    assert_eq!(card["answersQuestion"], true);
    let key = card["questions"][0]["answerKey"].as_str().unwrap();
    assert_eq!(key, format!("answer-box:{}", answer(1)));
    backend
        .request(
            "answer_request",
            json!({"id": card["id"], "decision": {"kind": "answer", "answers": {key: {"selected": ["Cut it"]}}}}),
        )
        .unwrap();
    assert_eq!(
        *host.sent.lock().unwrap(),
        vec![(
            "claude".to_string(),
            boxed.to_string(),
            "Cut it".to_string()
        )]
    );
    assert!(
        desktop_cards(&mut backend).is_empty(),
        "an answered box has no card while the app's record still holds it"
    );
}
