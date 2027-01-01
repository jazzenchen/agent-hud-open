//! Kimi Code over KAP, against a stand-in server in a Kimi folder of the
//! test's own (`kap::stand_in`): no real Kimi data, key or program.
use super::KapDriver;
use crate::claude_plugin::ClaudeChannel;
use crate::delivery::fixtures::StartFixture;
use crate::delivery::*;
use crate::kap::stand_in::{self, StandIn};
use agent_hud_agents::access::{Access, By};
use agent_hud_agents::acp::standing::Prompted;
use agent_hud_agents::kimi::kap::KAP;
use serde_json::{json, Value};
use std::time::SystemTime;

const SESSION: &str = "kimi:session_1:main";
const PROMPTED: Prompted = Prompted {
    at: Some(1),
    desktop_at: None,
};
/// Kimi's route turned on, as only the person can.
const ON: Access = Access::with_route(Some(&KAP));

fn kimi_clients(fixture: &StartFixture, access: Access) -> LocalClients {
    let target = SessionTarget {
        provider: Provider::Kimi,
        session_id: SESSION.into(),
        thread_id: None,
        parent_id: None,
    };
    let paths = LocalClientPaths {
        claude_channel: fixture.root.join("claude-channel"),
        codex_data: fixture.home().join(".codex"),
        receipts: fixture.receipts(),
    };
    let kimi = fixture.root.join("kimi-code");
    LocalClients::new(paths, vec![target])
        .unwrap()
        .with_kap(Some(KapDriver::at(&kimi, access)))
        .with_access(access)
}

fn leave(clients: &LocalClients, id: &str) {
    let request = SendRequest {
        provider: Provider::Kimi,
        session_id: SESSION.into(),
        request_id: id.into(),
        text: "Look at the tests".into(),
        form: PromptForm::Labelled,
        operation: Operation::Enqueue,
        expected_turn_id: None,
        model: None,
        images: Vec::new(),
        permission: None,
        reasoning_effort: None,
    };
    assert_eq!(
        clients.queue_for_wake(request).unwrap().state,
        DeliveryState::Waiting
    );
}

fn hook_takes(fixture: &StartFixture) -> Option<String> {
    let channel = ClaudeChannel::new(fixture.receipts().join("hook-channel"));
    let taken = channel.take_next("kimi--session_1", SystemTime::now());
    taken.unwrap().map(|(id, _)| id)
}

/// A stand-in that answers prompts with `prompt` and everything else as the
/// desktop app does.
fn kimi(fixture: &StartFixture, prompt: (u16, Value)) -> StandIn {
    let prompt = std::sync::Mutex::new(Some(prompt));
    StandIn::start(
        &fixture.root.join("kimi-code"),
        "kimi-code-desktop",
        move |request| {
            if request.path.ends_with("/prompts") {
                let answer = prompt.lock().unwrap().take();
                return answer.unwrap_or_else(|| stand_in::refused(40927, "sent twice"));
            }
            stand_in::desktop(request)
        },
    )
}

#[test]
fn an_idle_session_takes_its_message_over_kap_once_and_its_hook_never_does() {
    let fixture = StartFixture::new();
    let server = kimi(&fixture, stand_in::ok(json!({"status": "running"})));
    let clients = kimi_clients(&fixture, ON);
    assert!(clients.wakes_idle_now(Provider::Kimi));
    assert_eq!(clients.kap_off(Provider::Kimi), None);
    // Any Kimi session: nothing need prove it is the command line's.
    assert!(clients.may_wake(Provider::Kimi, SESSION, &Prompted::default(), By::Agent));
    leave(&clients, "m-1");
    let folder = fixture.home().join("project");
    let woken = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
    let woken = woken.unwrap();
    assert_eq!(woken.channel, Some(agent_hud_agents::brand::Means::Kap));
    assert_eq!((woken.state, woken.reason), (DeliveryState::Started, None));
    assert_eq!(server.prompts().len(), 1);
    let sent = &server.requests()[0];
    assert_eq!(sent.path, "/api/v1/sessions/session_1/prompts");
    assert_eq!(sent.body["prompt_id"], "agent-hud-m-1");
    assert!(sent.body["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Look at the tests"));
    assert_eq!(hook_takes(&fixture), None);
    let again = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
    let again = again.unwrap();
    assert_eq!(again.state, DeliveryState::Started);
    assert_eq!(again.channel, woken.channel);
    assert_eq!(again.request_id, woken.request_id);
    assert_eq!(server.prompts().len(), 1);
}

#[test]
fn a_session_kimi_holds_elsewhere_keeps_its_message_for_its_stop_hook() {
    let fixture = StartFixture::new();
    let _server = kimi(
        &fixture,
        stand_in::refused(40931, "session locked by another process"),
    );
    let clients = kimi_clients(&fixture, ON);
    leave(&clients, "m-1");
    let folder = fixture.home().join("project");
    let woken = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
    let woken = woken.unwrap();
    assert_eq!(woken.state, DeliveryState::Waiting);
    assert_eq!(woken.channel, None);
    assert_eq!(woken.reason.as_deref(), Some(crate::delivery::acp::IN_USE));
    assert_eq!(hook_takes(&fixture).as_deref(), Some("m-1"));
}

#[test]
fn a_refusal_gives_it_back_and_an_unclear_answer_never_sends_it_again() {
    let fixture = StartFixture::new();
    let _server = kimi(&fixture, stand_in::refused(40401, "session not found"));
    let clients = kimi_clients(&fixture, ON);
    leave(&clients, "m-1");
    let folder = fixture.home().join("project");
    let woken = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
    let woken = woken.unwrap();
    assert_eq!(woken.state, DeliveryState::Waiting);
    assert_eq!(woken.channel, None);
    let reason = woken.reason.unwrap_or_default();
    assert!(reason.contains("session not found"), "{reason}");
    assert_eq!(hook_takes(&fixture).as_deref(), Some("m-1"));

    let fixture = StartFixture::new();
    let _server = kimi(&fixture, stand_in::refused(50000, "internal error"));
    let clients = kimi_clients(&fixture, ON);
    leave(&clients, "m-2");
    let woken = clients.wake(Provider::Kimi, SESSION, "m-2", &folder, &PROMPTED);
    assert_eq!(woken.unwrap().state, DeliveryState::Uncertain);
    assert_eq!(hook_takes(&fixture), None);
}

#[test]
fn with_the_route_off_or_no_kimi_open_nothing_is_read_or_sent() {
    let fixture = StartFixture::new();
    let server = kimi(&fixture, stand_in::ok(json!({"status": "running"})));
    // Off: not even the server's guide is asked for.
    let off = kimi_clients(&fixture, Access::with_route(None));
    assert_eq!(off.kap_off(Provider::Kimi), Some(super::KapOff::Route));
    assert!(!off.may_wake(Provider::Kimi, SESSION, &PROMPTED, By::Here));
    leave(&off, "m-1");
    let folder = fixture.home().join("project");
    let left = off.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
    assert_eq!(left.unwrap().state, DeliveryState::Waiting);
    assert!(server.requests().is_empty());
    assert_eq!(hook_takes(&fixture).as_deref(), Some("m-1"));

    // On, with no Kimi Code open: the message waits for the stop hook.
    let fixture = StartFixture::new();
    let clients = kimi_clients(&fixture, ON);
    assert_eq!(
        clients.kap_off(Provider::Kimi),
        Some(super::KapOff::NotRunning)
    );
    assert!(!clients.may_wake(Provider::Kimi, SESSION, &PROMPTED, By::Agent));
    // Never another client's way in: no ACP for Kimi while KAP is set.
    assert!(!clients.wakes_idle_now(Provider::Kimi));
}

#[test]
fn a_start_makes_a_session_in_the_folder_and_sends_its_first_message() {
    let fixture = StartFixture::new();
    let server = kimi(&fixture, stand_in::ok(json!({"status": "running"})));
    let kap = KapDriver::at(&fixture.root.join("kimi-code"), ON);
    let folder = fixture.home().join("project");
    let started = kap.start(&folder, "r-1", "Write the plan").unwrap();
    assert_eq!(started, "kimi:session_new:main");
    assert_eq!(
        server.prompts(),
        [("session_new".into(), "Write the plan".into())]
    );
    // A slash command is never sent.
    let refused = kap.start(&folder, "r-2", "/clear");
    assert!(matches!(refused, Err(crate::kap::KapError::Failed(_))));
    assert_eq!(server.prompts().len(), 1);
    // Made, but the first message refused: the start fails and says so.
    let fixture = StartFixture::new();
    let _server = kimi(&fixture, stand_in::refused(40001, "bad prompt"));
    let kap = KapDriver::at(&fixture.root.join("kimi-code"), ON);
    let refused = kap.start(&folder, "r-3", "Write the plan").unwrap_err();
    assert!(refused.to_string().contains("session_new"), "{refused}");
}
