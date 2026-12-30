pub(super) fn installed(executable: &str, id: &str) -> String {
    format!("'{}' hook {id}", executable.replace('\'', "'\\''"))
}
pub(super) use installed as terminal;

#[test]
fn shell_quotes_the_owner() {
    assert!(
        installed("/Agent HUD/Test's App", "custom-demo").contains(r"'/Agent HUD/Test'\''s App'")
    );
}

#[test]
fn registered_executable_reports_and_receives_native_permission_reply() {
    use super::*;
    use crate::hooks::{reminders::Reminders, transport::Server};
    use crate::os::ProcessAncestor;
    use agent_hud_core::requests::Requests;
    use std::sync::Arc;
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let requests = Requests::default();
    let reminders = Reminders::default();
    let _server =
        Server::start(&data, requests.clone(), Arc::new(|| {}), reminders.clone()).unwrap();
    let source = "custom-demo";
    let executable = std::env::current_exe().unwrap();
    let agent = super::claude::Claude {
        name: "My Agent".into(),
        executable: executable.clone(),
        directory: tmp.path().into(),
        command: String::new(),
        icon: None,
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
