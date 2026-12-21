use super::*;
/// Explicit opt-in only. Uses the signed-in CLI, a fresh temporary workspace
/// and real inference. The only answer this test gives a live card is denial.
#[test]
#[ignore = "requires a signed-in Codex and spends inference credits"]
fn live_codex_denial_and_interrupt() {
    use crate::delivery::{
        codex::managed, process::StdioServer, Operation, PromptForm, Provider, SendRequest,
    };
    use std::time::{Duration, Instant};
    let home = crate::clients::codex::data_directory().unwrap();
    let exe = std::path::PathBuf::from(
        std::env::var_os("HUD_TEST_CODEX").expect("absolute Codex binary"),
    );
    let folder = tempfile::tempdir().unwrap();
    let mut server =
        StdioServer::for_turn(&exe, &home, &Default::default(), Duration::from_secs(30)).unwrap();
    let started=server.mutation("thread/start",json!({"cwd":folder.path(),"sandbox":"read-only","approvalPolicy":"on-request","ephemeral":true})).unwrap();
    let thread = started["thread"]["id"].as_str().unwrap();
    let requests = Requests::default();
    let turn=managed::start(server,&home,thread,"Integration test. Request explicit user approval via the shell tool with sandbox_permissions require_escalated for the sole command: touch ./hud_m4_check in this temporary directory. Do not run anything else. If denied, reply DENIED and stop.",Some(requests.clone())).unwrap();
    let until = Instant::now() + Duration::from_secs(90);
    let mut denied = false;
    while managed::current(&home, thread).is_some() && Instant::now() < until {
        if let Some(card) = requests.views(0).first() {
            assert_eq!(card["sessionId"], thread);
            assert_eq!(card["kind"], "permission");
            requests
                .answer(
                    card["id"].as_str().unwrap(),
                    &json!({"kind":"deny"}),
                    crate::hooks::now_ms(),
                )
                .unwrap();
            denied = true;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(!folder.path().join("hud_m4_check").exists());
    assert!(denied, "no command permission reached the HUD");
    assert!(
        managed::current(&home, thread).is_none(),
        "denied turn did not finish: {turn}"
    );
    assert!(requests.views(0).is_empty());
    let mut server =
        StdioServer::for_turn(&exe, &home, &Default::default(), Duration::from_secs(30)).unwrap();
    let started=server.mutation("thread/start",json!({"cwd":folder.path(),"sandbox":"read-only","approvalPolicy":"on-request","ephemeral":true})).unwrap();
    let thread = started["thread"]["id"].as_str().unwrap();
    let turn = managed::start(
        server,
        &home,
        thread,
        "Without tools, count from one to two hundred in words.",
        Some(requests.clone()),
    )
    .unwrap();
    let mut request = SendRequest {
        provider: Provider::Codex,
        session_id: thread.into(),
        request_id: "live-control".into(),
        operation: Operation::Steer,
        expected_turn_id: Some(turn),
        text: "Use French instead.".into(),
        form: PromptForm::Own,
        model: None,
        permission: None,
        reasoning_effort: None,
        images: vec![],
    };
    managed::control(&home, &request).unwrap();
    request.operation = Operation::Interrupt;
    request.text.clear();
    managed::control(&home, &request).unwrap();
    assert!(managed::current(&home, thread).is_none());
}
