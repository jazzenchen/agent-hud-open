//! Claude-compatible callbacks are attributed to a registration, never to Claude itself.
use super::*;
use crate::os::ProcessAncestor;
use agent_hud_core::{
    requests::{Requests, Ticket},
    StandardEvent,
};
use std::path::PathBuf;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Claude {
    pub name: String,
    pub executable: PathBuf,
    pub directory: PathBuf,
    pub command: String,
}

pub(super) const EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "Notification",
    "PermissionRequest",
    "PostCompact",
    "Stop",
    "StopFailure",
    "SessionEnd",
];

impl Claude {
    pub fn matches(&self, parents: &[ProcessAncestor]) -> bool {
        // A script's process is the interpreter. Match the script path too.
        let Ok(expected) = self.executable.canonicalize() else {
            return false;
        };
        parents.iter().any(|p| {
            std::iter::once(p.executable.as_path())
                .chain(p.arguments.iter().take(2).map(Path::new))
                .any(|path| {
                    path.is_absolute()
                        && (path == expected
                            || path == self.executable
                            || path.canonicalize().is_ok_and(|v| v == expected))
                })
        })
    }
}

fn report(input: &Value) -> Option<Value> {
    let event = input["hook_event_name"].as_str()?;
    let kind = match event {
        "SessionStart" if input["source"] != "compact" => "session.created",
        "UserPromptSubmit" => "session.turn.started",
        "Notification" if input["notification_type"] == "idle_prompt" => "session.waiting",
        "PostCompact" => "session.context.compacted",
        "Stop" => "session.turn.completed",
        "StopFailure" => "session.turn.failed",
        "SessionEnd" => "session.ended",
        _ => return None,
    };
    let mut row = json!({"type":kind});
    for key in [
        "session_id",
        "turn_id",
        "cwd",
        "prompt",
        "message",
        "trigger",
        "reason",
    ] {
        if let Some(value) = input[key].as_str() {
            row[key] = json!(value);
        }
    }
    if event == "Stop" {
        row["message"] = input["last_assistant_message"].clone();
    }
    if event == "StopFailure" {
        row["error"] = json!(input["error_details"].as_str().or(input["error"].as_str()));
    }
    Some(row)
}

pub(super) fn send(data: &Path, source: &str, input: &Value, output: &mut dyn std::io::Write) {
    if StandardEvent::custom_session(source, input).is_none() {
        return;
    }
    if input["hook_event_name"] == "PermissionRequest" {
        let Some(request) = agent_hud_agents::parse_request("claude", input)
            .ok()
            .flatten()
        else {
            return;
        };
        if let Ok(Some(answer)) =
            super::super::transport::send(data, source, "--permission-hook", input)
        {
            if let Ok(Some(reply)) = request.response(&answer) {
                let _ = writeln!(output, "{reply}");
            }
        }
    } else if let Some(row) = report(input) {
        let _ = super::super::transport::send(data, source, "hook", &row);
    }
}

pub(super) fn ask(source: &str, name: &str, input: &Value, requests: &Requests) -> Option<Ticket> {
    if input["hook_event_name"] != "PermissionRequest" {
        return None;
    }
    let session = StandardEvent::custom_session(source, input)?;
    let request = agent_hud_agents::parse_request("claude", input).ok()??;
    let now = super::super::now_ms();
    let id = format!(
        "custom:{}",
        json!([
            session,
            input["tool_use_id"]
                .as_str()
                .or(input["request_id"].as_str())
                .map(String::from)
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
        ])
    );
    let mut view = request.view(&id, now);
    view["source"] = json!(source);
    view["vendor"] = json!(name);
    view["sessionId"] = json!(session);
    view["hudOnly"] = json!(true);
    view["allowsAlways"] = json!(false);
    view["suggestions"] = json!([]);
    view["alwaysAllowRule"] = Value::Null;
    requests.register_native_held(id, view, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supported_callbacks_feed_standard_reports() {
        for event in EVENTS {
            if *event == "PermissionRequest" {
                continue;
            }
            let payload = json!({"session_id":"s","hook_event_name":event,"notification_type":"idle_prompt","last_assistant_message":"done","prompt":"hello","error":"failed"});
            let row = report(&payload).unwrap();
            if *event == "Stop" {
                assert_eq!(row["message"], "done");
            }
            assert!(StandardEvent::custom_report("custom-demo", "Demo", &row, 1).is_some());
        }
        assert!(report(
            &json!({"hook_event_name":"Notification","notification_type":"permission_prompt"})
        )
        .is_none());
        assert!(report(&json!({"hook_event_name":"SubagentStop"})).is_none());
    }
}

#[cfg(all(test, unix))]
#[test]
fn registered_executable_reports_and_receives_native_permission_reply() {
    use crate::hooks::{reminders::Reminders, transport::Server};
    use std::sync::Arc;
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let requests = Requests::default();
    let reminders = Reminders::default();
    let _server =
        Server::start(&data, requests.clone(), Arc::new(|| {}), reminders.clone()).unwrap();
    let source = "custom-demo";
    let executable = std::env::current_exe().unwrap();
    let agent = Claude {
        name: "My Agent".into(),
        executable: executable.clone(),
        directory: tmp.path().into(),
        command: String::new(),
    };
    crate::delivery::atomic_json(&data.join("custom-agents.json"), &json!({source:agent})).unwrap();
    let invoke = move |data: &Path, input: Value| {
        let mut out = Vec::new();
        super::send(data, source, &input, &mut out, &|| {
            vec![ProcessAncestor {
                pid: None,
                executable: executable.clone(),
                arguments: vec![],
                bundle: None,
            }]
        });
        out
    };
    let started = json!({"session_id":"s","hook_event_name":"UserPromptSubmit","prompt":"hello"});
    super::send(&data, source, &started, &mut Vec::new(), &Vec::new);
    assert!(reminders.reports.lock().unwrap().is_empty());
    invoke(&data, started);
    assert_eq!(
        reminders.reports.lock().unwrap()[0].session_id,
        "custom-demo:s"
    );
    let worker = std::thread::spawn(move || {
        invoke(
            &data,
            json!({"session_id":"s","hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"echo hi"}}),
        )
    });
    let card = (0..200)
        .find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            requests.views(crate::hooks::now_ms()).pop()
        })
        .unwrap();
    assert_eq!(card["source"], source);
    assert_eq!(card["sessionId"], "custom-demo:s");
    requests
        .answer(
            card["id"].as_str().unwrap(),
            &json!({"kind":"allow"}),
            crate::hooks::now_ms(),
        )
        .unwrap();
    let reply: Value = serde_json::from_slice(&worker.join().unwrap()).unwrap();
    assert_eq!(reply["hookSpecificOutput"]["decision"]["behavior"], "allow");
}
