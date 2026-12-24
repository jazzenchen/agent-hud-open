use super::*;
use crate::Log;
use serde_json::json;
use std::path::PathBuf;

#[test]
fn managed_and_desktop_transcripts_share_the_session_and_step_identity() {
    let id = "3cf2b221-f0d4-479a-a3ea-0fded6c3cb92";
    let answer = "发布计划".repeat(2200);
    let step = json!({
        "type": "PLANNER_RESPONSE", "step_index": 111, "status": "DONE",
        "source": "MODEL", "created_at": "2026-12-24T06:41:37Z", "content": answer,
    });
    for (folder, client) in [("antigravity-agent-hud", "CLI"), ("antigravity", "Desktop")] {
        let dir = PathBuf::from(format!(
            "/home/.gemini/{folder}/brain/{id}/.system_generated/logs"
        ));
        let full = dir.join(FULL);
        let compact = dir.join(COMPACT);
        for candidate in [&compact, &full] {
            assert_eq!(preferred_path(candidate, |p| p == full), full);
            assert_eq!(preferred_path(candidate, |_| false), compact);
            let mut log = Log::new(candidate.clone(), "antigravity");
            log.parse(&step);
            assert_eq!(log.id, format!("antigravity:{id}"));
            assert_eq!(log.client.as_deref(), Some(client));
        }
        let unrelated = dir.join("other.jsonl");
        assert_eq!(preferred_path(&unrelated, |_| true), unrelated);
    }
    let items = (ITEMS.read)(&step, 0);
    assert_eq!(items[0].id, "step-111:text");
    assert_eq!(items[0].text.as_deref(), Some(answer.as_str()));
}

#[test]
fn cleans_user_request_tags_and_metadata() {
    let raw = "<USER_REQUEST>\nFix the tests\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nnow\n</ADDITIONAL_METADATA>";
    assert_eq!(clean_user_content(raw), "Fix the tests");
    let without_wrapper = "Hello world\n<ADDITIONAL_METADATA>\nnow\n</ADDITIONAL_METADATA>";
    assert_eq!(clean_user_content(without_wrapper), "Hello world");
}

#[test]
fn reduces_transcript_lifecycle_tools_and_items() {
    let path = PathBuf::from(
            "/Users/test/.gemini/antigravity/brain/3e144c9b-bb25-4894-af49-508ecf3540c3/.system_generated/logs/transcript.jsonl",
        );
    let mut log = Log::new(path, "antigravity");
    let step0 = json!({
        "step_index": 0,
        "source": "USER_EXPLICIT",
        "type": "USER_INPUT",
        "status": "DONE",
        "created_at": "2026-10-26T05:58:56Z",
        "content": "<USER_REQUEST>\nInspect the workspace\n</USER_REQUEST>"
    });
    log.parse(&step0);
    assert_eq!(log.id, "antigravity:3e144c9b-bb25-4894-af49-508ecf3540c3");
    assert_eq!(log.client.as_deref(), Some("Desktop"));
    assert!(log.live.turns.back().unwrap().running);

    let step1 = json!({
        "step_index": 1,
        "source": "MODEL",
        "type": "PLANNER_RESPONSE",
        "status": "DONE",
        "created_at": "2026-10-26T05:59:00Z",
        "model": "gemini-4-hydrogen-medium",
        "input_tokens": 1000,
        "cache_read_tokens": 500,
        "output_tokens": 120,
        "thinking": "Reading files first.",
        "tool_calls": [{"name": "read_file", "args": {"Path": "/tmp/a"}}]
    });
    log.parse(&step1);
    assert_eq!(log.model, "gemini-4-hydrogen-medium");
    assert!(log.live.turns.back().unwrap().running);
    assert_eq!(log.usage.input, 1000);
    assert_eq!(log.usage.read, 500);
    assert_eq!(log.usage.output, 120);

    let step2 = json!({
        "step_index": 2,
        "source": "MODEL",
        "type": "PLANNER_RESPONSE",
        "status": "DONE",
        "created_at": "2026-10-26T05:59:10Z",
        "input_tokens": 1200,
        "cache_read_tokens": 1000,
        "output_tokens": 80,
        "content": "All done."
    });
    log.parse(&step2);
    assert_eq!(log.model, "gemini-4-hydrogen-medium");
    let turn = log.live.turns.back().unwrap();
    assert!(!turn.running);
    assert_eq!(turn.outcome.as_deref(), Some("completed"));
    assert_eq!(turn.message.as_deref(), Some("All done."));

    // A separate inference record owns usage, but the session still follows model switches.
    log.source_state["hasInference"] = json!(true);
    let counted = log.usage.total();
    let mut response = step2.clone();
    response["step_index"] = json!(3);
    response["model"] = json!("gemini-4-neon-xhigh");
    log.parse(&response);
    assert_eq!(log.model, "gemini-4-neon-xhigh");
    assert_eq!(log.usage.total(), counted);

    let items0 = (ITEMS.read)(&step0, 0);
    assert_eq!(items0.len(), 1);
    assert!(items0[0].is_prompt);
    assert_eq!(items0[0].text.as_deref(), Some("Inspect the workspace"));

    let items1 = (ITEMS.read)(&step1, 100);
    assert_eq!(items1.len(), 2);
    assert_eq!(items1[0].kind, LineKind::Thinking);
    assert_eq!(items1[1].kind, LineKind::Tool);
}

/// `agy acp` writes nothing after the person refuses a request and ends the
/// turn there, so the refusal's line ends it; in a folder of Antigravity's
/// other programs, which were not measured, the turn runs on.
#[test]
fn a_refused_request_ends_the_turn_of_agent_huds_own_server() {
    let lines = [
        json!({"step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE",
               "created_at": "2026-12-05T16:20:46Z", "content": "Write a file"}),
        json!({"step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "status": "DONE",
               "created_at": "2026-12-05T16:20:48Z", "input_tokens": 10, "output_tokens": 2,
               "tool_calls": [{"name": "write_file", "args": {"Path": "/tmp/a"}}]}),
        json!({"step_index": 2, "source": "MODEL", "type": "GENERIC", "status": "ERROR",
               "created_at": "2026-12-05T16:20:52Z",
               "error": "permission check failed for write_file \"/tmp/a\": user denied permission for write_file(/tmp/a)"}),
    ];
    let running = |folder: &str| {
        let path = format!("/Users/test/.gemini/{folder}/brain/3e144c9b-bb25-4894-af49-508ecf3540c3/.system_generated/logs/transcript.jsonl");
        let mut log = Log::new(PathBuf::from(path), "antigravity");
        lines.iter().for_each(|line| log.parse(line));
        let turn = log.live.turns.back().unwrap();
        (turn.running, turn.outcome.clone())
    };
    assert_eq!(
        running("antigravity-agent-hud"),
        (false, Some("interrupted".into()))
    );
    assert_eq!(running("antigravity-cli"), (true, None));
}

/// Stopped through its server, a turn ends at the line that says its tool
/// was canceled, which is the last one the server writes.
#[test]
fn a_stopped_turn_of_agent_huds_own_server_ends_at_the_canceled_tool() {
    let path = "/Users/test/.gemini/antigravity-agent-hud/brain/3cf2b221-f0d4-479a-a3ea-0fded6c3cb92/.system_generated/logs/transcript.jsonl";
    let mut log = Log::new(PathBuf::from(path), "antigravity");
    for line in [
        json!({"step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE",
               "created_at": "2026-12-05T16:49:42Z", "content": "Run sleep 120"}),
        json!({"step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "status": "DONE",
               "created_at": "2026-12-05T16:49:43Z", "input_tokens": 10, "output_tokens": 2,
               "tool_calls": [{"name": "run_command", "args": {"CommandLine": "sleep 120"}}]}),
        json!({"step_index": 2, "source": "MODEL", "type": "GENERIC", "status": "CANCELED",
               "created_at": "2026-12-05T16:49:49Z", "content": "Created At: 2026-12-06T00:49:49+08:00"}),
    ] {
        log.parse(&line);
    }
    let turn = log.live.turns.back().unwrap();
    assert_eq!(
        (turn.running, turn.outcome.as_deref()),
        (false, Some("interrupted"))
    );
}

/// Antigravity Desktop 2.43 (#322). A planner can report DONE between
/// background messages, even when another task is still running.
struct BackgroundLog {
    log: Log,
    step: u64,
}

impl BackgroundLog {
    fn new() -> Self {
        let path = "/home/.gemini/antigravity/brain/chat/.system_generated/logs/transcript.jsonl";
        Self {
            log: Log::new(path.into(), "antigravity"),
            step: 0,
        }
    }

    fn event(&mut self, mut value: Value) {
        self.step += 1;
        value["step_index"] = json!(self.step);
        value["timestamp"] = json!(1_800_000_000_000_u64 + self.step);
        self.log.parse(&value);
    }

    fn start(&mut self, id: u64, description: &str) {
        self.event(json!({"type":"GENERIC","source":"MODEL","status":"RUNNING",
            "content":format!("Tool is running as a background task with task id: chat/task-{id}\nTask Description: {description}")}));
    }

    fn system(&mut self, content: &str) {
        self.event(
            json!({"type":"SYSTEM_MESSAGE","source":"SYSTEM","status":"DONE","content":content}),
        );
    }

    fn message(&mut self, id: u64, body: &str) {
        self.system(&format!("[Message] timestamp=now sender=chat/task-{id} priority=MESSAGE_PRIORITY_HIGH content={body}"));
    }

    fn done(&mut self) {
        self.event(
            json!({"type":"PLANNER_RESPONSE","source":"MODEL","status":"DONE","tool_calls":[]}),
        );
    }

    fn running(&self) -> bool {
        self.log.live.turns.back().unwrap().running
    }
}

#[test]
fn background_commands_keep_one_turn_open_through_the_final_wakeup() {
    let mut log = BackgroundLog::new();
    log.event(json!({"type":"USER_INPUT","source":"USER_EXPLICIT","content":"Build"}));
    log.event(
        json!({"type":"PLANNER_RESPONSE","status":"DONE","tool_calls":[{"name":"run_command"}]}),
    );
    log.start(1, "build");
    log.start(2, "check");
    log.done();
    assert!(log.running());
    assert!(log.log.live.activity.as_ref().unwrap().calls.is_empty());
    log.message(1, "Background command is still running after 300s: build");
    log.message(
        2,
        r#"Task id "chat/task-2" was canceled with result: stopped"#,
    );
    log.done();
    assert!(log.running());
    log.message(1, r#"Task id "chat/task-1" finished with result: ok"#);
    assert!(log.running());
    log.done();
    assert!(!log.running());
    assert_eq!(log.log.live.turns.len(), 1);
    assert_eq!(
        log.log.live.turns.back().unwrap().outcome.as_deref(),
        Some("completed")
    );
}

#[test]
fn only_the_tracked_timer_sender_can_finish_it_with_a_plain_prompt() {
    let mut log = BackgroundLog::new();
    log.start(3, "Timer: 30s, Prompt: check again");
    log.done();
    log.message(4, "check again");
    log.done();
    assert!(log.running());
    log.message(3, "check again");
    assert!(log.running());
    log.done();
    assert!(!log.running());
    log.message(3, "check again");
    assert!(!log.running());
}

#[test]
fn server_restart_clears_background_work_even_without_a_planner_response() {
    for subject in ["background tasks", "subagents and background tasks"] {
        let mut log = BackgroundLog::new();
        log.start(1, "build");
        log.start(2, "check");
        log.done();
        assert!(log.running());
        log.system(&format!(
            "[Notice] All your {subject} have been stopped due to server restart."
        ));
        assert!(!log.running());
        log.done();
        assert!(!log.running());
    }
}
