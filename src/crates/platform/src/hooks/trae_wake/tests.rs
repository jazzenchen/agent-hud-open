use super::*;
use crate::claude_plugin::PromptState;
use std::path::PathBuf;

const ID: &str = "trae-cn:abcd";
const KEY: &str = "trae--abcd";
const TOKEN: &str = "ab7c903b70014a46aff1045169d53dd0";

fn write_json(path: &Path, value: &Value) {
    crate::claude_plugin::write_json(path, value).unwrap();
}

fn prepare(root: &Path) -> (ClaudeChannel, PathBuf, Value) {
    let folder = root.join("hook-channel");
    let file = folder.join("trae-wake").join(format!("{TOKEN}.json"));
    let channel = ClaudeChannel::new(folder);
    channel
        .leave_with(
            KEY,
            "m-1",
            "quoted request",
            false,
            Some(("targetSession", json!(ID))),
            SystemTime::now(),
        )
        .unwrap();
    write_json(
        &file,
        &json!({"sessionId":ID,"at":super::super::now_ms(),"workspace":"E:/sample","requestId":"m-1"}),
    );
    let hook = json!({"hook_event_name":"UserPromptSubmit", "session_id":"abcd",
        "workspace_roots":["e:\\sample"],"prompt":format!("{PREFIX}{TOKEN}")});
    let event = agent_hud_agents::parse_event(
        "trae-cn",
        "--completion-hook",
        &hook,
        super::super::now_ms(),
    )
    .unwrap()
    .unwrap();
    (channel, file, json!({"traeWake":TOKEN, "event":event}))
}

#[test]
fn ordinary_prompts_and_other_hooks_are_untouched() {
    let mut payload =
        json!({"hook_event_name":"UserPromptSubmit","prompt":format!("{PREFIX}{TOKEN}")});
    assert_eq!(
        reference("trae-cn", "--completion-hook", &payload),
        Some(TOKEN)
    );
    assert!(reference("trae", "--completion-hook", &payload).is_none());
    assert!(reference("trae-cn", "--attention-hook", &payload).is_none());
    payload["prompt"] = json!("Please explain Agent HUD wake");
    assert!(reference("trae-cn", "--completion-hook", &payload).is_none());
    for response in [None, Some(json!({})), Some(json!({"decision":"allow"}))] {
        assert_eq!(checked_reply(response)["decision"], "block");
    }
}

#[test]
fn one_real_submit_redeems_the_exact_message_once() {
    let root = tempfile::tempdir().unwrap();
    let (channel, _, payload) = prepare(root.path());
    assert!(channel
        .take_next_for(KEY, Some("trae:abcd"), SystemTime::now())
        .unwrap()
        .is_none());
    let reply = checked_reply(Some(receive(root.path(), &payload)));
    assert_eq!(
        reply["hookSpecificOutput"]["additionalContext"],
        "quoted request"
    );
    assert_eq!(
        channel
            .state(KEY, "m-1", SystemTime::now())
            .unwrap()
            .unwrap()
            .0,
        PromptState::Started
    );
    assert_eq!(receive(root.path(), &payload)["decision"], "block");
    assert!(channel
        .take_next_for(KEY, Some(ID), SystemTime::now())
        .unwrap()
        .is_none());
}

#[test]
fn probe_cannot_release_any_body_or_report_running() {
    let root = tempfile::tempdir().unwrap();
    let (channel, file, payload) = prepare(root.path());
    write_json(
        &file,
        &json!({"sessionId":ID,"at":super::super::now_ms(),"workspace":"E:/sample","probe":true,"requestId":"m-1"}),
    );
    assert_eq!(receive(root.path(), &payload)["decision"], "block");
    let reply: Value =
        serde_json::from_slice(&fs::read(file.with_extension("result")).unwrap()).unwrap();
    assert_eq!(reply["session"], true);
    assert_eq!(reply["project"], true);
    assert!(reply.get("sessionId").is_none());
    assert!(!root.path().join("hooks/inbox").exists());
    assert_eq!(
        channel
            .state(KEY, "m-1", SystemTime::now())
            .unwrap()
            .unwrap()
            .0,
        PromptState::Waiting
    );
}

#[test]
fn explicit_register_probe_records_only_the_real_new_idle_session_once() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("hook-channel");
    let file = folder.join("trae-wake").join(format!("{TOKEN}.json"));
    write_json(
        &file,
        &json!({"sessionId":ID,"expectedSessionId":"trae-cn:new1","at":super::super::now_ms(),"workspace":"E:/sample","probe":true,"register":true}),
    );
    let hook = json!({"hook_event_name":"UserPromptSubmit", "session_id":"new1",
        "workspace_roots":["e:\\sample"],"prompt":format!("{PREFIX}{TOKEN}")});
    let event = agent_hud_agents::parse_event(
        "trae-cn",
        "--completion-hook",
        &hook,
        super::super::now_ms(),
    )
    .unwrap()
    .unwrap();
    let payload = json!({"traeWake":TOKEN, "event":event});
    assert_eq!(receive(root.path(), &payload)["decision"], "block");
    let result: Value =
        serde_json::from_slice(&fs::read(file.with_extension("result")).unwrap()).unwrap();
    assert_eq!(result["registered"], true);
    assert_eq!(result["project"], true);
    assert_eq!(result["sessionId"], "trae-cn:new1");
    let inbox = root.path().join("hooks/inbox");
    let records: Vec<agent_hud_agents::HookEvent> = fs::read_dir(&inbox)
        .unwrap()
        .flatten()
        .filter_map(|entry| serde_json::from_slice(&fs::read(entry.path()).ok()?).ok())
        .collect();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].kind, "session-observation");
    assert_eq!(records[0].source, "trae-cn");
    assert_eq!(records[0].session_id, "trae-cn:new1");
    assert_eq!(records[0].data["state"], "idle");
    assert!(records[0].data.get("prompt").is_none());
    assert!(records.iter().all(|record| record.kind != "completion"));

    // One-time: the used ticket cannot register a second native id.
    let hook2 = json!({"hook_event_name":"UserPromptSubmit", "session_id":"new2",
        "workspace_roots":["e:\\sample"],"prompt":format!("{PREFIX}{TOKEN}")});
    let event2 = agent_hud_agents::parse_event(
        "trae-cn",
        "--completion-hook",
        &hook2,
        super::super::now_ms(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        receive(root.path(), &json!({"traeWake":TOKEN, "event":event2}))["decision"],
        "block"
    );
    assert_eq!(fs::read_dir(&inbox).unwrap().count(), 1);

    // A wrong workspace registers nothing.
    let root2 = tempfile::tempdir().unwrap();
    let folder2 = root2.path().join("hook-channel");
    let file2 = folder2.join("trae-wake").join(format!("{TOKEN}.json"));
    write_json(
        &file2,
        &json!({"sessionId":ID,"expectedSessionId":"trae-cn:new1","at":super::super::now_ms(),"workspace":"E:/wrong","probe":true,"register":true}),
    );
    assert_eq!(receive(root2.path(), &payload)["decision"], "block");
    let wrong: Value =
        serde_json::from_slice(&fs::read(file2.with_extension("result")).unwrap()).unwrap();
    assert_eq!(wrong["registered"], false);
    assert!(!root2.path().join("hooks/inbox").exists());

    // An expected id different from the actual hook, or equal to the old
    // bound session, never registers anything.
    for expected in ["trae-cn:other", ID] {
        let root3 = tempfile::tempdir().unwrap();
        let folder3 = root3.path().join("hook-channel");
        let file3 = folder3.join("trae-wake").join(format!("{TOKEN}.json"));
        write_json(
            &file3,
            &json!({"sessionId":ID,"expectedSessionId":expected,"at":super::super::now_ms(),"workspace":"E:/sample","probe":true,"register":true}),
        );
        assert_eq!(receive(root3.path(), &payload)["decision"], "block");
        let result3: Value =
            serde_json::from_slice(&fs::read(file3.with_extension("result")).unwrap()).unwrap();
        assert_eq!(result3["registered"], false, "{expected}");
        assert!(!root3.path().join("hooks/inbox").exists(), "{expected}");
    }
}

#[test]
fn mismatches_cancellation_expiry_and_stop_winning_are_closed() {
    for case in [
        "session",
        "workspace",
        "client",
        "cancel",
        "expiry",
        "stop",
        "nonce",
        "ticket",
        "message",
        "untagged",
        "invalid",
    ] {
        let root = tempfile::tempdir().unwrap();
        let (channel, file, mut payload) = prepare(root.path());
        match case {
            "session" => payload["event"]["sessionId"] = json!("trae-cn:other"),
            "workspace" => payload["event"]["data"]["workspace"] = json!("E:/wrong"),
            "client" => payload["event"]["source"] = json!("trae"),
            "cancel" => {
                channel.cancel(KEY, "m-1").unwrap();
            }
            "expiry" => {
                let p = channel.prompt(KEY, "m-1").unwrap();
                let mut queued = channel.outcome(KEY, "m-1").unwrap().unwrap();
                queued["expiresAt"] = json!(10);
                write_json(&p, &queued);
            }
            "stop" => {
                assert!(channel
                    .take_next_for(KEY, Some(ID), SystemTime::now())
                    .unwrap()
                    .is_some());
            }
            "nonce" => payload["traeWake"] = json!("../outside"),
            "ticket" | "message" | "invalid" => {
                let mut ticket: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
                if case == "ticket" {
                    ticket["at"] = json!(1)
                } else if case == "message" {
                    ticket["requestId"] = json!("m-2")
                } else {
                    ticket["sessionId"] = json!("trae:abcd")
                }
                write_json(&file, &ticket);
            }
            "untagged" => {
                let mut queued = channel.outcome(KEY, "m-1").unwrap().unwrap();
                queued["targetSession"] = Value::Null;
                write_json(&channel.prompt(KEY, "m-1").unwrap(), &queued);
            }
            _ => unreachable!(),
        }
        assert_eq!(receive(root.path(), &payload), reject(), "{case}");
        if case != "stop" {
            assert!(
                channel
                    .outcome(KEY, "m-1")
                    .unwrap()
                    .unwrap()
                    .get("startedAt")
                    .is_none(),
                "{case}"
            );
        }
    }
}
