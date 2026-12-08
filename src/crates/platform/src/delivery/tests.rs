use super::journal::{digest, write_attempt, Attempt};
use super::*;
use serde_json::{json, Value};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

#[cfg(unix)]
mod codex_queue;
mod known;
mod take_back;
mod turn_controls;

const SESSION: &str = "00000000-0000-4000-8000-000000000001";
const THREAD: &str = "00000000-0000-4000-8000-000000000002";
const REQUEST: &str = "00000000-0000-4000-8000-000000000003";
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = host::fixture_root().join(format!(
            "lc-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..12]
        ));
        fs::create_dir_all(&path).unwrap(); // plain directory
        Self(path)
    }
    fn paths(&self) -> LocalClientPaths {
        LocalClientPaths {
            claude_channel: self.0.join("claude"),
            codex_data: self.0.join("codex"),
            receipts: self.0.join("receipts"),
        }
    }
    fn service(&self, provider: Provider) -> LocalClients {
        LocalClients::new(self.paths(), vec![target(provider)]).unwrap()
    }
    fn checkin(&self) {
        let folder = self.paths().claude_channel.join("sessions");
        private_dir(&folder).unwrap();
        atomic_json(
            &folder.join(format!("{SESSION}.json")),
            &json!({"at":millis(SystemTime::now())}),
        )
        .unwrap();
    }
    fn prompt(&self) -> PathBuf {
        self.paths()
            .claude_channel
            .join("prompts")
            .join(SESSION)
            .join(format!("{REQUEST}.json"))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn target(provider: Provider) -> SessionTarget {
    SessionTarget {
        provider,
        session_id: SESSION.into(),
        thread_id: (provider == Provider::Codex).then(|| THREAD.into()),
        parent_id: None,
    }
}
fn request(provider: Provider) -> SendRequest {
    SendRequest {
        provider,
        session_id: SESSION.into(),
        request_id: REQUEST.into(),
        text: "fixture prompt only".into(),
        form: PromptForm::Labelled,
        operation: Operation::Automatic,
        expected_turn_id: None,
        model: None,
        images: Vec::new(),
        permission: None,
        reasoning_effort: None,
    }
}

#[test]
fn codex_targets_defer_owner_availability_until_submission() {
    let fixture = Fixture::new();
    let service = fixture.service(Provider::Codex);
    let capability = service
        .capabilities()
        .into_iter()
        .find(|value| value.provider == Provider::Codex)
        .unwrap();
    assert!(capability.supported);
    for operation in [
        Operation::Automatic,
        Operation::Start,
        Operation::Steer,
        Operation::Enqueue,
    ] {
        assert!(capability.operations.contains(&operation));
    }
    assert_eq!(capability.operations, codex::OPERATIONS);
    assert_eq!(service.targets(SystemTime::now())[0].reachable, None);
    let mut invalid = target(Provider::Codex);
    invalid.thread_id = Some("not-a-thread-identity".into());
    service.update_targets(vec![invalid]);
    assert_eq!(service.targets(SystemTime::now())[0].reachable, Some(false));
}

/// Who asked is kept in the message's own file, for what hands it over, and
/// is no part of the request: the same one sent again for someone else is
/// still that attempt, and the file says who asked first.
#[test]
fn who_asked_is_kept_with_the_message_and_out_of_its_identity() {
    let fixture = Fixture::new();
    let service = fixture.service(Provider::Cursor);
    let channel =
        crate::claude_plugin::ClaudeChannel::new(fixture.paths().receipts.join("hook-channel"));
    let key = hook_session_key(Provider::Cursor, SESSION).unwrap();
    let now = SystemTime::now();
    let ask = |by| Asked { by, agent: None };
    let first = service
        .send_as(request(Provider::Cursor), ask(By::Remote), now)
        .unwrap();
    assert_eq!(first.state, DeliveryState::Waiting);
    assert_eq!(channel.asked_by(&key, REQUEST), By::Remote);
    let again = service
        .send_as(request(Provider::Cursor), ask(By::Agent), now)
        .unwrap();
    assert_eq!(again.state, DeliveryState::Waiting);
    assert_eq!(channel.asked_by(&key, REQUEST), By::Remote);

    // Nobody named, a file from before this was kept, one that says something
    // else and no file at all: an agent.
    let unnamed = "00000000-0000-4000-8000-000000000004";
    let mut plain = request(Provider::Cursor);
    plain.request_id = unnamed.into();
    service.send(plain).unwrap();
    assert_eq!(channel.asked_by(&key, unnamed), By::Agent);
    let file = channel
        .directory()
        .join("prompts")
        .join(&key)
        .join(format!("{REQUEST}.json"));
    let mut prompt: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    for by in [Some(json!("owner")), Some(json!(1)), None] {
        match by {
            Some(by) => prompt["by"] = by,
            None => drop(prompt.as_object_mut().unwrap().remove("by")),
        }
        fs::write(&file, prompt.to_string()).unwrap();
        assert_eq!(channel.asked_by(&key, REQUEST), By::Agent, "{prompt}");
    }
    assert_eq!(channel.asked_by(&key, "missing"), By::Agent);
}

/// A rule for agents alone stops only them, and whoever does not say; a
/// session whose id names its edition is read under that edition's rule.
#[test]
fn a_rule_for_agents_leaves_the_person_and_the_other_edition() {
    static RULES: [Closed; 1] = [Closed {
        agent: "trae-cn",
        uses: &[Use::Messages],
        by: &[By::Agent],
        basis: Basis::Terms,
        opened_by: &[],
        policy: "",
        about: None,
        checked: "",
    }];
    let fixture = Fixture::new();
    let targets = ["trae-cn:a", "trae:b", "c"].map(|session| SessionTarget {
        session_id: session.into(),
        ..target(Provider::Trae)
    });
    let service = LocalClients::new(fixture.paths(), targets.into())
        .unwrap()
        .with_access(Access::of(&RULES));
    let mut sent = 0;
    let mut send = |session: &str, by, agent| {
        sent += 1;
        let mut request = request(Provider::Trae);
        request.session_id = session.into();
        request.request_id = format!("00000000-0000-4000-8000-00000000010{sent}");
        service.send_as(request, Asked { by, agent }, SystemTime::now())
    };
    let refused = |sent: Result<Receipt>| matches!(sent, Err(Failure::Unsupported(_)));
    assert!(refused(send("trae-cn:a", By::Agent, None)));
    assert!(!refused(send("trae-cn:a", By::Here, None)));
    assert!(!refused(send("trae-cn:a", By::Remote, Some("trae-cn"))));
    assert!(!refused(send("trae:b", By::Agent, None)));
    assert!(refused(send("c", By::Agent, None)), "edition not known");
    assert!(!refused(send("c", By::Agent, Some("trae"))));
    // Open to the person, so the client is not shown as closed.
    assert!(service
        .capabilities()
        .iter()
        .all(|capability| !capability.notice.contains("trae-cn")));
}

/// Agent HUD has closed Antigravity: nothing reaches its route or the
/// journal, whoever sends and whatever the operation. What went before it was
/// closed still reads as it went.
#[test]
fn a_closed_client_takes_nothing_and_keeps_its_earlier_receipts() {
    let fixture = Fixture::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let service = |access| {
        fixture
            .service(Provider::Antigravity)
            .with_access(access)
            .with_antigravity_transport(Arc::new(FakeAntigravity {
                calls: calls.clone(),
            }))
    };
    let closed = service(Access::with_route(None));
    for operation in [
        Operation::Automatic,
        Operation::Start,
        Operation::Enqueue,
        Operation::Interrupt,
    ] {
        let mut request = request(Provider::Antigravity);
        request.operation = operation;
        assert!(
            matches!(closed.send(request), Err(Failure::Unsupported(_))),
            "{operation:?}"
        );
    }
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let capability = closed
        .capabilities()
        .into_iter()
        .find(|value| value.provider == Provider::Antigravity)
        .unwrap();
    assert!(!capability.supported);
    assert!(capability.operations.is_empty());
    assert_eq!(closed.targets(SystemTime::now())[0].reachable, Some(false));

    // Nothing was journaled, so the same request goes once it is open.
    let sent = service(Access::OPEN)
        .send(request(Provider::Antigravity))
        .unwrap();
    assert_eq!(sent.state, DeliveryState::Started);
    let read = closed.send(request(Provider::Antigravity)).unwrap();
    assert_eq!(read.state, DeliveryState::Started);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

/// On the `agy` route a message goes to the command line's ACP server and
/// never to the language server, whoever asks; where no server is driven
/// it fails, and still the language server is not asked. The language
/// server's route takes the same request itself.
#[test]
fn the_agy_route_sends_to_its_own_server_alone_and_the_language_servers_to_its() {
    use agent_hud_agents::antigravity::routes::{AGY, LANGUAGE_SERVER};
    let fixture = Fixture::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let fake = crate::acp::fake::Fake::new(Default::default());
    let driven = |route, driven: bool| {
        let acp = acp::AcpDriver::with_helper(
            agent_hud_core::requests::Requests::default(),
            fake.launcher(),
            StartConfig::find(&fixture.0),
            fixture.0.join("agy"),
        );
        fixture
            .service(Provider::Antigravity)
            .with_access(Access::with_route(Some(route)))
            .with_acp(driven.then_some(acp))
            .with_antigravity_transport(Arc::new(FakeAntigravity {
                calls: calls.clone(),
            }))
    };
    let service = |route| driven(route, true);
    let numbered = |number: usize, operation| {
        let mut request = request(Provider::Antigravity);
        request.request_id = format!("00000000-0000-4000-8000-0000000001{number:02}");
        request.operation = operation;
        request
    };
    let agy = service(&AGY);
    let acp = agy.acp().unwrap();
    let noted = acp.started(Provider::Antigravity, SESSION, &fixture.0);
    noted.unwrap();
    for (number, by) in [By::Here, By::Remote, By::Agent].into_iter().enumerate() {
        let asked = Asked { by, agent: None };
        let request = numbered(number, Operation::Automatic);
        let sent = agy.send_as(request, asked, SystemTime::now()).unwrap();
        assert_eq!(sent.state, DeliveryState::Started, "{by:?}");
    }
    assert_eq!(fake.count(&format!("open {SESSION}")), 3);
    // A turn is not stopped through that server.
    let stopped = agy.send(numbered(10, Operation::Interrupt)).unwrap();
    assert_eq!(stopped.state, DeliveryState::Failed);
    let row = &agy.targets(SystemTime::now())[0];
    assert!(row.notice.contains("ACP server"), "{}", row.notice);
    // With no server to drive, nothing goes anywhere.
    let alone = driven(&AGY, false);
    let unsent = alone.send(numbered(20, Operation::Automatic)).unwrap();
    assert_eq!(unsent.state, DeliveryState::Failed);
    assert!(unsent.reason.unwrap().contains("does not drive"));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    agy.stop();

    let server = service(&LANGUAGE_SERVER);
    let row = |service: &LocalClients| {
        let mut rows = service.capabilities().into_iter();
        rows.find(|row| row.provider == Provider::Antigravity)
            .unwrap()
    };
    assert!(row(&agy).supported && !row(&alone).supported);
    // Its server takes a second prompt into a turn it runs, and stops it.
    assert_eq!(
        row(&agy).operations,
        [Operation::Automatic, Operation::Steer, Operation::Interrupt]
    );
    assert!(row(&server).supported && row(&server).operations.len() > 1);
    for by in [By::Here, By::Remote, By::Agent] {
        let mut request = request(Provider::Antigravity);
        request.request_id = format!("00000000-0000-4000-8000-00000000020{}", by as u8);
        let asked = Asked { by, agent: None };
        let sent = server.send_as(request, asked, SystemTime::now()).unwrap();
        assert_eq!(sent.state, DeliveryState::Started);
    }
    assert_eq!(calls.load(Ordering::SeqCst), 3);
}

/// With both of Antigravity's routes on, a session Agent HUD started with
/// `agy acp` goes to that server, and every other session to the language
/// server, as with its route alone.
#[test]
fn with_both_routes_on_each_session_goes_to_what_has_it() {
    use agent_hud_agents::antigravity::routes::{AGY, LANGUAGE_SERVER};
    let calls = Arc::new(AtomicUsize::new(0));
    let fake = crate::acp::fake::Fake::new(Default::default());
    let both = |fixture: &Fixture| {
        let acp = acp::AcpDriver::with_helper(
            agent_hud_core::requests::Requests::default(),
            fake.launcher(),
            StartConfig::find(&fixture.0),
            fixture.0.join("agy"),
        );
        fixture
            .service(Provider::Antigravity)
            .with_access(Access::with_routes(&AGY, &LANGUAGE_SERVER))
            .with_acp(Some(acp))
            .with_antigravity_transport(Arc::new(FakeAntigravity {
                calls: calls.clone(),
            }))
    };
    // One the server started: the server takes it, the language server none.
    let ours = Fixture::new();
    let service = both(&ours);
    let acp = service.acp().unwrap();
    acp.started(Provider::Antigravity, SESSION, &ours.0)
        .unwrap();
    assert!(service.started_here(Provider::Antigravity, SESSION));
    let sent = service.send(request(Provider::Antigravity)).unwrap();
    assert_eq!(sent.state, DeliveryState::Started);
    assert_eq!(fake.count(&format!("open {SESSION}")), 1);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    // A mode the person changed it to goes on before the next words, and
    // is the session's mode from then on.
    let mut changed = request(Provider::Antigravity);
    changed.permission = Some("plan".into());
    changed.request_id = "22222222-2222-4222-8222-222222222222".into();
    let sent = service.send(changed).unwrap();
    assert_eq!(sent.state, DeliveryState::Started, "{sent:?}");
    assert_eq!(fake.count("set mode plan"), 1);
    assert_eq!(
        service
            .permission_mode(Provider::Antigravity, SESSION)
            .as_deref(),
        Some("plan")
    );
    // It takes words, and a permission mode the next words set first;
    // no model or thinking level.
    let choices = service.message_choices(Provider::Antigravity, SESSION, By::Here);
    assert_eq!(
        choices,
        MessageChoices {
            permission: true,
            ..MessageChoices::default()
        }
    );
    service.stop();
    // One the apps have: the language server, and the server is not asked.
    let theirs = Fixture::new();
    let service = both(&theirs);
    assert!(!service.started_here(Provider::Antigravity, SESSION));
    let sent = service.send(request(Provider::Antigravity)).unwrap();
    assert_eq!(sent.state, DeliveryState::Started);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    // Still the two opens of the session ours sent to, none more.
    assert_eq!(fake.count(&format!("open {SESSION}")), 2);
    // The language server's route alone never asks the server for its own.
    let alone = theirs
        .service(Provider::Antigravity)
        .with_access(Access::with_route(Some(&LANGUAGE_SERVER)));
    assert!(!alone.started_here(Provider::Antigravity, SESSION));
    service.stop();
}

struct FakeAntigravity {
    calls: Arc<AtomicUsize>,
}
impl AntigravityTransport for FakeAntigravity {
    fn deliver(
        &self,
        target: &SessionTarget,
        request: &SendRequest,
        _: Duration,
    ) -> Result<Receipt> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(Receipt {
            provider: Provider::Antigravity,
            session_id: target.session_id.clone(),
            thread_id: None,
            request_id: request.request_id.clone(),
            client_request_id: format!("agent-hud:{}", request.request_id),
            turn_id: request.expected_turn_id.clone(),
            owner_client_id: None,
            state: match request.operation {
                Operation::Interrupt => DeliveryState::Interrupted,
                Operation::Steer => DeliveryState::Steered,
                Operation::Enqueue => DeliveryState::Queued,
                Operation::Start | Operation::Automatic => DeliveryState::Started,
            },
            at_ms: millis(SystemTime::now()),
            reason: None,
        })
    }
}

#[test]
fn antigravity_targets_and_delivery_preserve_durable_identity() {
    let fixture = Fixture::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let service = fixture
        .service(Provider::Antigravity)
        .with_access(Access::OPEN)
        .with_antigravity_transport(Arc::new(FakeAntigravity {
            calls: calls.clone(),
        }));
    let capability = service
        .capabilities()
        .into_iter()
        .find(|value| value.provider == Provider::Antigravity)
        .unwrap();
    assert!(capability.supported);
    // What its brand says of the language server, its switch on.
    assert_eq!(capability.operations, antigravity::OPERATIONS);
    assert!(!capability
        .notice
        .to_ascii_lowercase()
        .contains("unavailable"));
    assert_eq!(service.targets(SystemTime::now())[0].reachable, None);
    let receipt = service.send(request(Provider::Antigravity)).unwrap();
    assert_eq!(receipt.state, DeliveryState::Started);
    assert_eq!(
        service.send(request(Provider::Antigravity)).unwrap().state,
        DeliveryState::Started
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn claude_loaded_forms_and_idle_handoff() {
    let fixture = Fixture::new();
    fixture.checkin();
    let service = fixture.service(Provider::Claude);
    assert_eq!(service.targets(SystemTime::now())[0].reachable, Some(true));
    let receipt = service.send(request(Provider::Claude)).unwrap();
    assert_eq!(receipt.state, DeliveryState::Waiting);
    let payload: Value = serde_json::from_slice(&fs::read(fixture.prompt()).unwrap()).unwrap();
    assert_eq!(payload["text"], "fixture prompt only");
    assert_eq!(payload["asUser"], false);
    assert_eq!(
        payload["expiresAt"].as_u64().unwrap() - payload["at"].as_u64().unwrap(),
        3_600_000
    );
    atomic_json(&fixture.prompt(), &json!({"takenAt":1})).unwrap();
    assert_eq!(
        service
            .receipt(Provider::Claude, SESSION, REQUEST)
            .unwrap()
            .unwrap()
            .state,
        DeliveryState::Taken
    );
    atomic_json(&fixture.prompt(), &json!({"takenAt":1,"startedAt":2})).unwrap();
    assert_eq!(
        service
            .receipt(Provider::Claude, SESSION, REQUEST)
            .unwrap()
            .unwrap()
            .state,
        DeliveryState::Started
    );
    let mut own = request(Provider::Claude);
    own.request_id = "own-fixture".into();
    own.form = PromptForm::Own;
    service.send(own).unwrap();
    let payload: Value = serde_json::from_slice(
        &fs::read(fixture.prompt().with_file_name("own-fixture.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(payload["asUser"], true);
}
#[test]
fn claude_expired_checkin_ended_and_child_not_targeted() {
    let fixture = Fixture::new();
    fixture.checkin();
    let service = fixture.service(Provider::Claude);
    assert_eq!(
        service.targets(SystemTime::now() + Duration::from_secs(21))[0].reachable,
        Some(false)
    );
    atomic_json(
        &fixture
            .paths()
            .claude_channel
            .join("sessions")
            .join(format!("{SESSION}.json")),
        &json!({"ended":1}),
    )
    .unwrap();
    assert_eq!(service.targets(SystemTime::now())[0].reachable, Some(false));
    assert!(matches!(
        service.send(request(Provider::Claude)),
        Err(Failure::Unavailable(_))
    ));
    let mut child = target(Provider::Claude);
    child.parent_id = Some("parent".into());
    service.update_targets(vec![child]);
    assert!(service.targets(SystemTime::now()).is_empty());
}
#[test]
fn claude_unavailable_does_not_journal_and_same_identity_recovers_after_restart() {
    let fixture = Fixture::new();
    let service = fixture.service(Provider::Claude);
    assert!(matches!(
        service.send(request(Provider::Claude)),
        Err(Failure::Unavailable(_))
    ));
    fixture.checkin();
    assert!(matches!(
        service.send_at(
            request(Provider::Claude),
            SystemTime::now() + Duration::from_secs(21)
        ),
        Err(Failure::Unavailable(_))
    ));
    assert!(service.known_receipts().unwrap().is_empty());
    assert!(!fixture.prompt().exists());
    drop(service);

    let service = fixture.service(Provider::Claude);
    assert_eq!(
        service.send(request(Provider::Claude)).unwrap().state,
        DeliveryState::Waiting
    );
    let queued = fs::read(fixture.prompt()).unwrap();
    assert_eq!(
        service.send(request(Provider::Claude)).unwrap().state,
        DeliveryState::Waiting
    );
    assert_eq!(fs::read(fixture.prompt()).unwrap(), queued);
    assert_eq!(service.known_receipts().unwrap().len(), 1);
}
#[test]
fn claude_unavailable_receipt_recovers_without_retrying_other_failures() {
    for retryable in [false, true] {
        let fixture = Fixture::new();
        let service = fixture.service(Provider::Claude);
        let request = request(Provider::Claude);
        let file = service.attempt_path(Provider::Claude, SESSION, REQUEST);
        let reason = if retryable {
            Failure::Unavailable(claude::UNAVAILABLE_REASON.into()).to_string()
        } else {
            Failure::Io("Queue write failed".into()).to_string()
        };
        write_attempt(
            &file,
            &Attempt {
                fingerprint: digest(&serde_json::to_vec(&request).unwrap()),
                receipt: Receipt {
                    provider: Provider::Claude,
                    session_id: SESSION.into(),
                    thread_id: None,
                    request_id: REQUEST.into(),
                    client_request_id: format!("agent-hud:{REQUEST}"),
                    turn_id: None,
                    owner_client_id: None,
                    state: DeliveryState::Failed,
                    at_ms: millis(SystemTime::now()),
                    reason: Some(reason),
                },
                settled: false,
            },
            true,
        )
        .unwrap();
        let mut conflicting = request.clone();
        conflicting.text = "different input".into();
        assert_eq!(
            service.send(conflicting).unwrap_err(),
            Failure::IdentityConflict
        );
        assert!(file.exists());
        if retryable {
            assert!(matches!(
                service.send(request.clone()),
                Err(Failure::Unavailable(_))
            ));
            assert!(service
                .receipt(Provider::Claude, SESSION, REQUEST)
                .unwrap()
                .is_none());
        }
        fixture.checkin();
        assert_eq!(
            service.send(request).unwrap().state,
            if retryable {
                DeliveryState::Waiting
            } else {
                DeliveryState::Failed
            }
        );
        assert_eq!(fixture.prompt().exists(), retryable);
    }
}
#[test]
fn claude_cancel_is_request_until_plugin_ack() {
    let fixture = Fixture::new();
    fixture.checkin();
    let service = fixture.service(Provider::Claude);
    service.send(request(Provider::Claude)).unwrap();
    assert_eq!(
        service
            .cancel(Provider::Claude, SESSION, REQUEST)
            .unwrap()
            .state,
        DeliveryState::CancelRequested
    );
    assert!(fixture.prompt().exists()); // no race-prone delete described as success
    atomic_json(&fixture.prompt(), &json!({"cancelledAt":2})).unwrap();
    assert_eq!(
        service
            .receipt(Provider::Claude, SESSION, REQUEST)
            .unwrap()
            .unwrap()
            .state,
        DeliveryState::Cancelled
    );
}
#[test]
fn claude_input_validation_and_refusal() {
    let fixture = Fixture::new();
    fixture.checkin();
    let service = fixture.service(Provider::Claude);
    let mut invalid = request(Provider::Claude);
    invalid.request_id = "../escape".into();
    assert!(matches!(
        service.send(invalid),
        Err(Failure::InvalidInput(_))
    ));
    let mut slash = request(Provider::Claude);
    slash.text = "/clear".into();
    assert!(matches!(service.send(slash), Err(Failure::Rejected(_))));
    assert!(!fixture.prompt().exists());
    assert!(service.known_receipts().unwrap().is_empty());
}

/// A DeepSeek Harness session as the snapshot names it, and as Harness and
/// its plugin name it. Its plugin's folder is the fixture's, never `~/.dsh`
/// or the app's.
const HARNESS: &str = "deepseek:session-00000000-0000-4000-8000-0000000000d5";
const HARNESS_OWN: &str = "session-00000000-0000-4000-8000-0000000000d5";
impl Fixture {
    fn harness_channel(&self) -> PathBuf {
        self.0.join("deepseek-channel")
    }
    fn harness(&self) -> LocalClients {
        LocalClients::new(
            self.paths(),
            vec![SessionTarget {
                provider: Provider::DeepSeek,
                session_id: HARNESS.into(),
                thread_id: None,
                parent_id: None,
            }],
        )
        .unwrap()
        .with_deepseek_channel(Some(self.harness_channel()))
    }
    fn harness_checkin(&self) {
        let folder = self.harness_channel().join("sessions");
        private_dir(&folder).unwrap();
        atomic_json(
            &folder.join(format!("{HARNESS_OWN}.json")),
            &json!({"at":millis(SystemTime::now()),"host":1,"channelVersion":1}),
        )
        .unwrap();
    }
    fn harness_prompt(&self) -> PathBuf {
        self.harness_channel()
            .join("prompts")
            .join(HARNESS_OWN)
            .join(format!("{REQUEST}.json"))
    }
}
fn harness_request() -> SendRequest {
    SendRequest {
        provider: Provider::DeepSeek,
        session_id: HARNESS.into(),
        request_id: REQUEST.into(),
        text: "fixture prompt only".into(),
        form: PromptForm::Labelled,
        operation: Operation::Enqueue,
        expected_turn_id: None,
        model: None,
        images: Vec::new(),
        permission: None,
        reasoning_effort: None,
    }
}
#[test]
fn deepseek_words_go_to_the_plugin_under_harnesss_own_session_id() {
    let fixture = Fixture::new();
    let service = fixture.harness();
    let capability = service
        .capabilities()
        .into_iter()
        .find(|c| c.provider == Provider::DeepSeek)
        .unwrap();
    assert!(capability.supported && capability.plugin_preparation);
    assert_eq!(service.targets(SystemTime::now())[0].reachable, Some(false));
    fixture.harness_checkin();
    assert_eq!(service.targets(SystemTime::now())[0].reachable, Some(true));
    let receipt = service.send(harness_request()).unwrap();
    assert_eq!(receipt.state, DeliveryState::Waiting);
    assert_eq!(receipt.session_id, HARNESS);
    // Harness's bare session id matches the snapshot-prefixed target too.
    let mut bare = harness_request();
    bare.session_id = HARNESS_OWN.into();
    bare.request_id = "req_bare_harness".into();
    let bare_receipt = service.send(bare).unwrap();
    assert_eq!(bare_receipt.state, DeliveryState::Waiting);
    let payload: Value =
        serde_json::from_slice(&fs::read(fixture.harness_prompt()).unwrap()).unwrap();
    assert_eq!(payload["id"], REQUEST);
    assert_eq!(payload["text"], "fixture prompt only");
    assert_eq!(
        payload["expiresAt"].as_u64().unwrap() - payload["at"].as_u64().unwrap(),
        3_600_000
    );
    // The plugin claimed it, then Harness queued it as the next message.
    atomic_json(&fixture.harness_prompt(), &json!({"takenAt":1})).unwrap();
    let state = |service: &LocalClients| {
        service
            .receipt(Provider::DeepSeek, HARNESS, REQUEST)
            .unwrap()
            .unwrap()
            .state
    };
    assert_eq!(state(&service), DeliveryState::Taken);
    atomic_json(
        &fixture.harness_prompt(),
        &json!({"takenAt":1,"startedAt":2}),
    )
    .unwrap();
    assert_eq!(state(&service), DeliveryState::Started);
    // Harness refused another one: the plugin says why, and maintenance
    // keeps it before the plugin's file goes.
    let mut other = harness_request();
    other.request_id = "other-fixture".into();
    service.send(other).unwrap();
    atomic_json(
        &fixture
            .harness_prompt()
            .with_file_name("other-fixture.json"),
        &json!({"takenAt":1,"refused":"session is closed"}),
    )
    .unwrap();
    service.maintain(SystemTime::now()).unwrap();
    let receipt = service
        .known_receipts()
        .unwrap()
        .into_iter()
        .find(|r| r.request_id == "other-fixture")
        .unwrap();
    assert_eq!(receipt.state, DeliveryState::Refused);
    assert_eq!(receipt.reason.as_deref(), Some("session is closed"));
}
#[test]
fn deepseek_refuses_what_its_plugin_cannot_queue_before_journaling() {
    let fixture = Fixture::new();
    let service = fixture.harness();
    // Not checked in: nothing journaled, and the same identity goes later.
    assert!(matches!(
        service.send(harness_request()),
        Err(Failure::Unavailable(_))
    ));
    assert!(service.known_receipts().unwrap().is_empty());
    assert!(!fixture.harness_prompt().exists());
    fixture.harness_checkin();
    let mut start = harness_request();
    start.operation = Operation::Start;
    assert!(matches!(service.send(start), Err(Failure::Unsupported(_))));
    let mut slash = harness_request();
    slash.text = "/compact".into();
    assert!(matches!(service.send(slash), Err(Failure::Rejected(_))));
    let mut escape = harness_request();
    escape.session_id = "deepseek:../escape".into();
    assert!(matches!(
        service.send(escape),
        Err(Failure::InvalidInput(_))
    ));
    assert!(service.known_receipts().unwrap().is_empty());
    assert_eq!(
        service.send(harness_request()).unwrap().state,
        DeliveryState::Waiting
    );
    // A sub-agent is never a target.
    service.update_targets(vec![SessionTarget {
        provider: Provider::DeepSeek,
        session_id: HARNESS.into(),
        thread_id: None,
        parent_id: Some("deepseek:session-parent".into()),
    }]);
    assert!(service.targets(SystemTime::now()).is_empty());
    // With no plugin folder, no Harness session takes a message.
    let bare = LocalClients::new(
        fixture.paths(),
        vec![SessionTarget {
            provider: Provider::DeepSeek,
            session_id: HARNESS.into(),
            thread_id: None,
            parent_id: None,
        }],
    )
    .unwrap();
    assert_eq!(bare.targets(SystemTime::now())[0].reachable, Some(false));
    let mut other = harness_request();
    other.request_id = "other-fixture".into();
    assert!(matches!(bare.send(other), Err(Failure::Unavailable(_))));
}
#[test]
fn deepseek_cancel_is_request_until_plugin_ack() {
    let fixture = Fixture::new();
    fixture.harness_checkin();
    let service = fixture.harness();
    service.send(harness_request()).unwrap();
    assert_eq!(
        service
            .cancel(Provider::DeepSeek, HARNESS, REQUEST)
            .unwrap()
            .state,
        DeliveryState::CancelRequested
    );
    assert!(fixture.harness_prompt().with_extension("cancel").exists());
    atomic_json(&fixture.harness_prompt(), &json!({"cancelledAt":2})).unwrap();
    assert_eq!(
        service
            .receipt(Provider::DeepSeek, HARNESS, REQUEST)
            .unwrap()
            .unwrap()
            .state,
        DeliveryState::Cancelled
    );
}

struct FakeCodex {
    calls: Arc<AtomicUsize>,
    uncertain: bool,
}
impl CodexTransport for FakeCodex {
    fn deliver(
        &self,
        _: &Path,
        target: &SessionTarget,
        request: &SendRequest,
        _: Duration,
    ) -> Result<Receipt> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.uncertain {
            return Err(Failure::AcceptanceUncertain);
        }
        Ok(Receipt {
            provider: Provider::Codex,
            session_id: target.session_id.clone(),
            thread_id: target.thread_id.clone(),
            request_id: request.request_id.clone(),
            client_request_id: format!("agent-hud:{}", request.request_id),
            turn_id: Some("turn-fixture".into()),
            owner_client_id: Some("owner-fixture".into()),
            state: DeliveryState::Started,
            at_ms: millis(SystemTime::now()),
            reason: None,
        })
    }
}
#[test]
fn durable_identity_deduplicates_across_restart_and_rejects_changed_text() {
    let fixture = Fixture::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let transport = Arc::new(FakeCodex {
        calls: calls.clone(),
        uncertain: false,
    });
    {
        let service = LocalClients::with_transport(
            fixture.paths(),
            vec![target(Provider::Codex)],
            transport.clone(),
            Duration::from_secs(1),
        )
        .unwrap();
        service.send(request(Provider::Codex)).unwrap();
        service.send(request(Provider::Codex)).unwrap();
        let mut changed = request(Provider::Codex);
        changed.text = "different".into();
        assert_eq!(
            service.send(changed).unwrap_err(),
            Failure::IdentityConflict
        );
    }
    let service = LocalClients::with_transport(
        fixture.paths(),
        vec![target(Provider::Codex)],
        transport,
        Duration::from_secs(1),
    )
    .unwrap();
    assert_eq!(
        service.send(request(Provider::Codex)).unwrap().state,
        DeliveryState::Started
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let journal = fs::read_dir(fixture.paths().receipts)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(!fs::read_to_string(journal)
        .unwrap()
        .contains("fixture prompt"));
}
#[test]
fn uncertain_attempt_is_never_resent() {
    let fixture = Fixture::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let service = LocalClients::with_transport(
        fixture.paths(),
        vec![target(Provider::Codex)],
        Arc::new(FakeCodex {
            calls: calls.clone(),
            uncertain: true,
        }),
        Duration::from_secs(1),
    )
    .unwrap();
    assert_eq!(
        service.send(request(Provider::Codex)).unwrap().state,
        DeliveryState::Uncertain
    );
    assert_eq!(
        service.send(request(Provider::Codex)).unwrap().state,
        DeliveryState::Uncertain
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

/// An accepted write whose receipt cannot be updated must not look like a
/// refusal to the sender. The durable pre-send record still blocks retries.
#[test]
fn failed_post_send_receipt_write_is_uncertain_and_not_resent() {
    struct LostReceiptDirectory {
        path: PathBuf,
        moved: PathBuf,
        calls: Arc<AtomicUsize>,
    }
    impl AntigravityTransport for LostReceiptDirectory {
        fn deliver(
            &self,
            target: &SessionTarget,
            request: &SendRequest,
            _: Duration,
        ) -> Result<Receipt> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            fs::rename(&self.path, &self.moved)?;
            fs::write(&self.path, b"not a directory")?;
            Ok(Receipt {
                provider: Provider::Antigravity,
                session_id: target.session_id.clone(),
                thread_id: None,
                request_id: request.request_id.clone(),
                client_request_id: format!("agent-hud:{}", request.request_id),
                turn_id: None,
                owner_client_id: None,
                state: DeliveryState::Queued,
                at_ms: millis(SystemTime::now()),
                reason: None,
            })
        }
    }
    let fixture = Fixture::new();
    let paths = fixture.paths();
    let saved = fixture.0.join("receipts-saved");
    let calls = Arc::new(AtomicUsize::new(0));
    let service = fixture
        .service(Provider::Antigravity)
        .with_access(Access::OPEN)
        .with_antigravity_transport(Arc::new(LostReceiptDirectory {
            path: paths.receipts.clone(),
            moved: saved.clone(),
            calls: calls.clone(),
        }));
    assert_eq!(
        service.send(request(Provider::Antigravity)).unwrap().state,
        DeliveryState::Uncertain
    );
    fs::remove_file(&paths.receipts).unwrap();
    fs::rename(saved, &paths.receipts).unwrap();
    assert_eq!(
        service.send(request(Provider::Antigravity)).unwrap().state,
        DeliveryState::Uncertain
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
#[test]
fn canonical_desktop_current_turn_matches_source() {
    assert_eq!(
        codex::current_desktop_turn(&json!({"turns":[]})).unwrap(),
        None
    );
    assert_eq!(codex::current_desktop_turn(&json!({"turns":[{"turnId":"done","status":"completed"},{"turnId":"active","status":"inProgress"}]})).unwrap(),Some(("active".into(),"inProgress".into())));
    let state = json!({"turns":[],"turnHistory":{"kind":"canonical","history":{"islands":[{"entries":[{"value":"key"}],"newerBoundary":{"status":"exhausted"}}],"entitiesByKey":{"key":{"turnId":"canonical-active","status":"inProgress"}}}}});
    assert_eq!(
        codex::current_desktop_turn(&state).unwrap(),
        Some(("canonical-active".into(), "inProgress".into()))
    );
}

#[cfg(unix)]
mod native {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        os::unix::net::{UnixListener, UnixStream},
        thread,
    };
    fn ws_read(socket: &mut tungstenite::WebSocket<UnixStream>) -> Value {
        let message = socket.read().unwrap();
        serde_json::from_str(message.to_text().unwrap()).unwrap()
    }
    fn ws_reply(socket: &mut tungstenite::WebSocket<UnixStream>, request: &Value, result: Value) {
        socket
            .send(tungstenite::Message::Text(
                json!({"id":request["id"],"result":result})
                    .to_string()
                    .into(),
            ))
            .unwrap();
    }
    fn frame_read(socket: &mut UnixStream) -> Value {
        let mut size = [0; 4];
        socket.read_exact(&mut size).unwrap();
        let mut bytes = vec![0; u32::from_le_bytes(size) as usize];
        socket.read_exact(&mut bytes).unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }
    fn frame_send(socket: &mut UnixStream, value: Value) {
        let data = serde_json::to_vec(&value).unwrap();
        socket
            .write_all(&(data.len() as u32).to_le_bytes())
            .unwrap();
        socket.write_all(&data).unwrap();
    }
    fn desktop_response(socket: &mut UnixStream, request: &Value, result: Value) {
        frame_send(
            socket,
            json!({"type":"response","requestId":request["requestId"],"resultType":"success","handledByClientId":"owner","result":result}),
        );
    }
    #[test]
    fn desktop_start_and_steer_preserve_owner_and_request_identity() {
        for active in [false, true] {
            let fixture = Fixture::new();
            let path = fixture.paths().codex_data.join("ipc/ipc.sock");
            fs::create_dir_all(path.parent().unwrap()).unwrap(); // plain directory
            let listener = UnixListener::bind(path).unwrap();
            let worker = thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let initialize = frame_read(&mut socket);
                assert_eq!(initialize["method"], "initialize");
                desktop_response(
                    &mut socket,
                    &initialize,
                    json!({"clientId":"fixture-client"}),
                );
                let discover = frame_read(&mut socket);
                assert_eq!(discover["params"]["conversationId"], THREAD);
                desktop_response(&mut socket, &discover, json!({}));
                let follow = frame_read(&mut socket);
                assert_eq!(follow["params"]["following"], true);
                frame_send(
                    &mut socket,
                    json!({"type":"client-discovery-request","requestId":"fixture-probe"}),
                );
                frame_send(
                    &mut socket,
                    json!({"type":"broadcast","method":"thread-stream-state-changed","sourceClientId":"owner","version":11,"params":{"hostId":"local","conversationId":THREAD,"change":{"type":"snapshot","conversationState":{"turns":if active{json!([{"turnId":"turn-fixture","status":"inProgress"}])}else{json!([])}}}}}),
                );
                assert_eq!(frame_read(&mut socket)["type"], "client-discovery-response");
                assert_eq!(frame_read(&mut socket)["params"]["following"], false);
                let send = frame_read(&mut socket);
                assert_eq!(send["targetClientId"], "owner");
                assert_eq!(
                    send["method"],
                    if active {
                        "thread-follower-steer-turn"
                    } else {
                        "thread-follower-start-turn"
                    }
                );
                let id = if active {
                    &send["params"]["clientUserMessageId"]
                } else {
                    &send["params"]["turnStart"]["request"]["clientUserMessageId"]
                };
                assert_eq!(id, &json!(format!("agent-hud:{REQUEST}")));
                desktop_response(
                    &mut socket,
                    &send,
                    if active {
                        json!({"result":{"turnId":"turn-fixture"}})
                    } else {
                        json!({"result":{"turn":{"id":"turn-fixture"}}})
                    },
                );
            });
            let receipt = fixture
                .service(Provider::Codex)
                .send(request(Provider::Codex))
                .unwrap();
            assert_eq!(
                receipt.state,
                if active {
                    DeliveryState::Steered
                } else {
                    DeliveryState::Started
                }
            );
            assert_eq!(receipt.owner_client_id.as_deref(), Some("owner"));
            worker.join().unwrap();
        }
    }
    #[test]
    fn desktop_steer_naming_no_turn_goes_into_the_turn_in_progress_or_is_refused() {
        for (active, version) in [(true, 11), (false, 11), (true, 13), (false, 13)] {
            let fixture = Fixture::new();
            let path = fixture.paths().codex_data.join("ipc/ipc.sock");
            fs::create_dir_all(path.parent().unwrap()).unwrap(); // plain directory
            let listener = UnixListener::bind(path).unwrap();
            let worker = thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let initialize = frame_read(&mut socket);
                desktop_response(
                    &mut socket,
                    &initialize,
                    json!({"clientId":"fixture-client"}),
                );
                let discover = frame_read(&mut socket);
                desktop_response(&mut socket, &discover, json!({}));
                assert_eq!(frame_read(&mut socket)["params"]["following"], true);
                frame_send(
                    &mut socket,
                    json!({"type":"broadcast","method":"thread-stream-state-changed","sourceClientId":"owner","version":version,"params":{"hostId":"local","conversationId":THREAD,"change":{"type":"snapshot","conversationState":{"turns":if active{json!([{"turnId":"turn-fixture","status":"inProgress"}])}else{json!([{"turnId":null,"id":"turn-done","status":"completed"}])}}}}}),
                );
                assert_eq!(frame_read(&mut socket)["params"]["following"], false);
                if active {
                    let send = frame_read(&mut socket);
                    assert_eq!(send["method"], "thread-follower-steer-turn");
                    desktop_response(
                        &mut socket,
                        &send,
                        json!({"result":{"turnId":"turn-fixture"}}),
                    );
                }
            });
            let mut steer = request(Provider::Codex);
            steer.operation = Operation::Steer;
            let receipt = fixture.service(Provider::Codex).send(steer).unwrap();
            worker.join().unwrap();
            if active {
                assert_eq!(receipt.state, DeliveryState::Steered);
                assert_eq!(receipt.turn_id.as_deref(), Some("turn-fixture"));
            } else {
                // Nothing was sent: no turn runs, and no new one is started.
                assert_eq!(receipt.state, DeliveryState::Failed);
                assert!(receipt.reason.unwrap().contains(NO_TURN_TO_STEER));
            }
        }
    }
    #[test]
    fn desktop_after_mutation_disconnect_is_uncertain_without_cli_fallback() {
        let fixture = Fixture::new();
        let path = fixture.paths().codex_data.join("ipc/ipc.sock");
        fs::create_dir_all(path.parent().unwrap()).unwrap(); // plain directory
        let listener = UnixListener::bind(path).unwrap();
        let worker = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let initialize = frame_read(&mut socket);
            desktop_response(
                &mut socket,
                &initialize,
                json!({"clientId":"fixture-client"}),
            );
            let discover = frame_read(&mut socket);
            desktop_response(&mut socket, &discover, json!({}));
            let mutation = frame_read(&mut socket);
            assert_eq!(mutation["method"], "thread-follower-start-turn");
        });
        // Keep the thread open so the queue would be eligible after a safe refusal.
        let locks = fixture.paths().codex_data.join("thread-writer-locks");
        fs::create_dir_all(&locks).unwrap(); // plain directory
        let lock = fs::File::create(locks.join(format!("{THREAD}.lock"))).unwrap();
        lock.lock().unwrap();
        let service = fixture.service(Provider::Codex);
        let mut send = request(Provider::Codex);
        send.operation = Operation::Start;
        assert_eq!(
            service.send(send.clone()).unwrap().state,
            DeliveryState::Uncertain
        );
        assert_eq!(service.send(send).unwrap().state, DeliveryState::Uncertain);
        worker.join().unwrap();
    }
    /// A long message to an app-server that stopped reading ends at the
    /// request's deadline, as uncertain, instead of holding the worker.
    #[test]
    fn a_write_to_an_app_server_that_stopped_reading_ends_at_the_deadline() {
        let fixture = Fixture::new();
        let script = fixture.0.join("bin/codex");
        fs::create_dir_all(script.parent().unwrap()).unwrap(); // plain directory
        fs::write(
            &script,
            // A shell, not Python: a busy macOS runner takes longer than the
            // 3 s deadline just to start Python, and `open` then times out.
            // It answers `initialize` (always id 1) and reads nothing more.
            r#"#!/bin/sh
read -r line
echo '{"id":1,"result":{}}'
exec sleep 30
"#,
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let environment = [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into();
        let mut server = process::StdioServer::open(
            &script,
            &fixture.0.join("codex"),
            &environment,
            Duration::from_secs(3),
        )
        .unwrap();
        let started = std::time::Instant::now();
        let text = "x".repeat(1024 * 1024);
        let result = server.mutation(
            "thread/queue/add",
            json!({"threadId": THREAD, "input": [{"type": "text", "text": text}]}),
        );
        assert!(
            matches!(result, Err(Failure::AcceptanceUncertain)),
            "{result:?}"
        );
        // The stand-in sleeps 30 s; the deadline is 3 s.
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
    }
    /// With no shared daemon, a message goes into Codex's queue through a
    /// short-lived app-server (a stand-in script here). A thread some app
    /// holds open takes it from there; one nobody holds waits, and without
    /// a Codex app it is not woken.
    #[test]
    fn enqueue_without_a_daemon_goes_through_a_short_lived_app_server() {
        let fixture = Fixture::new();
        let script = fixture.0.join("bin/codex");
        let log = fixture.0.join("app-server.log");
        fs::create_dir_all(script.parent().unwrap()).unwrap(); // plain directory
        fs::write(
            &script,
            r#"#!/usr/bin/env python3
import json, os, sys
assert sys.argv[1:] == ["app-server", "--listen", "stdio://"], sys.argv
log = open(os.environ["QUEUE_LOG"], "a")
for line in sys.stdin:
    message = json.loads(line)
    log.write(json.dumps({"message": message, "home": os.environ.get("CODEX_HOME")}) + "\n")
    log.flush()
    if "id" not in message:
        continue
    if message["method"] == "initialize":
        reply = {"id": message["id"], "result": {}}
    elif message["method"] == "thread/queue/add":
        reply = {"id": message["id"], "result": {"queuedSubmission": {"id": "q1"}}}
    else:
        reply = {"id": message["id"], "error": {"message": "unexpected"}}
    print(json.dumps(reply), flush=True)
"#,
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let route = QueueRoute {
            executable: Some(script),
            environment: [
                ("PATH".to_owned(), "/usr/bin:/bin".to_owned()),
                ("QUEUE_LOG".to_owned(), log.to_string_lossy().into_owned()),
            ]
            .into(),
            applications: vec![fixture.0.join("Applications")],
        };
        let service = |queue: Option<QueueRoute>| {
            LocalClients::with_transport(
                fixture.paths(),
                vec![target(Provider::Codex)],
                Arc::new(NativeCodexTransport { queue }),
                Duration::from_secs(10),
            )
            .unwrap()
        };
        // Desktop IPC is reachable, but no desktop client owns the thread.
        let path = fixture.paths().codex_data.join("ipc/ipc.sock");
        fs::create_dir_all(path.parent().unwrap()).unwrap(); // plain directory
        let listener = UnixListener::bind(path).unwrap();
        let worker = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let initialize = frame_read(&mut socket);
            desktop_response(
                &mut socket,
                &initialize,
                json!({"clientId":"fixture-client"}),
            );
            let discover = frame_read(&mut socket);
            assert_eq!(discover["method"], "thread-owner-discovery");
            frame_send(
                &mut socket,
                json!({"type":"response","requestId":discover["requestId"],"resultType":"error","error":"no-client-found"}),
            );
        });
        let mut send = request(Provider::Codex);
        send.operation = Operation::Automatic;
        assert!(!super::super::codex_thread_open(
            &fixture.paths().codex_data,
            THREAD
        ));
        let receipt = service(Some(route.clone())).send(send.clone()).unwrap();
        worker.join().unwrap();
        assert_eq!(receipt.state, DeliveryState::Queued);
        assert_eq!(receipt.thread_id.as_deref(), Some(THREAD));
        assert_eq!(
            receipt.reason.as_deref(),
            Some("Queued until Codex opens the thread")
        );
        let lines = fs::read_to_string(&log).unwrap();
        let added = lines
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|line| line["message"]["method"] == "thread/queue/add")
            .unwrap();
        assert_eq!(
            added["home"],
            fixture.paths().codex_data.to_string_lossy().as_ref()
        );
        assert_eq!(
            added["message"]["params"],
            json!({"threadId":THREAD,"clientUserMessageId":format!("agent-hud:{REQUEST}"),"input":[{"type":"text","text":"fixture prompt only","text_elements":[]}]})
        );
        // An open thread without direct IPC falls back to the same queue.
        let locks = fixture.paths().codex_data.join("thread-writer-locks");
        fs::create_dir_all(&locks).unwrap(); // plain directory
        let lock = fs::File::create(locks.join(format!("{THREAD}.lock"))).unwrap();
        lock.lock().unwrap();
        assert!(super::super::codex_thread_open(
            &fixture.paths().codex_data,
            THREAD
        ));
        send.request_id = "00000000-0000-4000-8000-000000000004".into();
        send.operation = Operation::Automatic;
        let receipt = service(Some(route.clone())).send(send.clone()).unwrap();
        assert_eq!(
            (receipt.state, receipt.reason),
            (DeliveryState::Queued, None)
        );
        assert_eq!(receipt.thread_id.as_deref(), Some(THREAD));
        send.operation = Operation::Steer;
        send.request_id = "00000000-0000-4000-8000-000000000006".into();
        let receipt = service(Some(route)).send(send.clone()).unwrap();
        assert_eq!(receipt.state, DeliveryState::Failed);
        let lines = fs::read_to_string(&log).unwrap();
        let queued: Vec<_> = lines
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|line| line["message"]["method"] == "thread/queue/add")
            .collect();
        assert_eq!(queued.len(), 2);
        assert_eq!(queued[1]["message"]["params"]["threadId"], THREAD);
        assert_eq!(
            queued[1]["message"]["params"]["clientUserMessageId"],
            "agent-hud:00000000-0000-4000-8000-000000000004"
        );
        lock.unlock().unwrap();
        assert!(!super::super::codex_thread_open(
            &fixture.paths().codex_data,
            THREAD
        ));
        // No daemon and no route: nothing was sent.
        send.operation = Operation::Enqueue;
        send.request_id = "00000000-0000-4000-8000-000000000005".into();
        let receipt = service(None).send(send).unwrap();
        assert_eq!(receipt.state, DeliveryState::Failed);
        assert!(
            receipt
                .reason
                .as_deref()
                .unwrap()
                .contains("No Codex command line"),
            "{:?}",
            receipt.reason
        );
    }
    /// A shared daemon whose Codex has no queue refuses `thread/queue/add`
    /// by name before queueing anything (Open #94), so the message goes
    /// through the short-lived app-server instead of failing.
    #[test]
    fn enqueue_passes_a_daemon_without_the_queue() {
        let fixture = Fixture::new();
        let path = fixture
            .paths()
            .codex_data
            .join("app-server-control/app-server-control.sock");
        fs::create_dir_all(path.parent().unwrap()).unwrap(); // plain directory
        let listener = UnixListener::bind(path).unwrap();
        let daemon = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut ws = tungstenite::accept(socket).unwrap();
            let initialize = ws_read(&mut ws);
            ws_reply(&mut ws, &initialize, json!({}));
            assert_eq!(ws_read(&mut ws)["method"], "initialized");
            let request = ws_read(&mut ws);
            assert_eq!(request["method"], "thread/queue/add");
            ws.send(tungstenite::Message::Text(
                json!({"id":request["id"],"error":{"code":-32600,"message":"Invalid request: unknown variant `thread/queue/add`, expected one of `initialize`, `thread/start`"}})
                    .to_string()
                    .into(),
            ))
            .unwrap();
        });
        // A shell stand-in: `initialize` is id 1, the queued message id 2.
        let script = fixture.0.join("bin/codex");
        let log = fixture.0.join("app-server.log");
        fs::create_dir_all(script.parent().unwrap()).unwrap(); // plain directory
        fs::write(
            &script,
            r#"#!/bin/sh
read -r line
echo '{"id":1,"result":{}}'
read -r line
read -r line
echo "$line" > "$QUEUE_LOG"
echo '{"id":2,"result":{"queuedSubmission":{"id":"q1"}}}'
"#,
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let route = QueueRoute {
            executable: Some(script),
            environment: [
                ("PATH".to_owned(), "/usr/bin:/bin".to_owned()),
                ("QUEUE_LOG".to_owned(), log.to_string_lossy().into_owned()),
            ]
            .into(),
            applications: vec![fixture.0.join("Applications")],
        };
        let service = LocalClients::with_transport(
            fixture.paths(),
            vec![target(Provider::Codex)],
            Arc::new(NativeCodexTransport { queue: Some(route) }),
            Duration::from_secs(10),
        )
        .unwrap();
        let mut send = request(Provider::Codex);
        send.operation = Operation::Enqueue;
        let receipt = service.send(send).unwrap();
        daemon.join().unwrap();
        assert_eq!(receipt.state, DeliveryState::Queued, "{:?}", receipt.reason);
        let queued: Value = serde_json::from_str(&fs::read_to_string(&log).unwrap()).unwrap();
        assert_eq!(queued["method"], "thread/queue/add");
        assert_eq!(queued["params"]["threadId"], THREAD);
    }
    /// A thread no app has loaded, on a computer with no desktop app: after
    /// the message is queued the daemon is asked to load the thread, which
    /// runs the queue, and the receipt has nothing left to explain.
    #[test]
    fn a_thread_nothing_has_loaded_is_loaded_by_the_daemon_after_queueing() {
        let fixture = Fixture::new();
        let path = fixture
            .paths()
            .codex_data
            .join("app-server-control/app-server-control.sock");
        fs::create_dir_all(path.parent().unwrap()).unwrap(); // plain directory
        let listener = UnixListener::bind(path).unwrap();
        let worker = thread::spawn(move || {
            let mut asked = Vec::new();
            for _ in 0..2 {
                let (socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut ws = tungstenite::accept(socket).unwrap();
                let initialize = ws_read(&mut ws);
                ws_reply(&mut ws, &initialize, json!({}));
                assert_eq!(ws_read(&mut ws)["method"], "initialized");
                let request = ws_read(&mut ws);
                assert_eq!(request["params"]["threadId"], THREAD);
                let method = request["method"].as_str().unwrap().to_owned();
                let answer = match method.as_str() {
                    "thread/queue/add" => json!({"queuedSubmission":{}}),
                    _ => json!({"thread":{"id":THREAD}}),
                };
                ws_reply(&mut ws, &request, answer);
                asked.push(method);
            }
            asked
        });
        let service = LocalClients::with_transport(
            fixture.paths(),
            vec![target(Provider::Codex)],
            Arc::new(NativeCodexTransport { queue: None }),
            Duration::from_secs(10),
        )
        .unwrap();
        let mut send = request(Provider::Codex);
        send.operation = Operation::Enqueue;
        let receipt = service.send(send).unwrap();
        assert_eq!(
            worker.join().unwrap(),
            ["thread/queue/add", "thread/resume"]
        );
        assert_eq!(
            (receipt.state, receipt.reason),
            (DeliveryState::Queued, None)
        );
    }
    #[test]
    fn cli_existing_tui_start_steer_interrupt_and_enqueue() {
        for operation in [
            Operation::Start,
            Operation::Automatic,
            Operation::Steer,
            Operation::Interrupt,
            Operation::Enqueue,
        ] {
            let fixture = Fixture::new();
            let path = fixture
                .paths()
                .codex_data
                .join("app-server-control/app-server-control.sock");
            fs::create_dir_all(path.parent().unwrap()).unwrap(); // plain directory
            let listener = UnixListener::bind(path).unwrap();
            let tui = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = tui.local_addr().unwrap().port();
            let worker = thread::spawn(move || {
                let (socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut ws = tungstenite::accept(socket).unwrap();
                let initialize = ws_read(&mut ws);
                assert_eq!(initialize["method"], "initialize");
                ws_reply(&mut ws, &initialize, json!({}));
                assert_eq!(ws_read(&mut ws)["method"], "initialized");
                if operation == Operation::Enqueue {
                    let request = ws_read(&mut ws);
                    assert_eq!(request["method"], "thread/queue/add");
                    ws_reply(&mut ws, &request, json!({"queuedSubmission":{}}));
                    return;
                }
                let loaded = ws_read(&mut ws);
                assert_eq!(loaded["method"], "thread/loaded/list");
                ws_reply(&mut ws, &loaded, json!({"data":[THREAD],"nextCursor":null}));
                let inventory = ws_read(&mut ws);
                assert_eq!(inventory["method"], "mcpServerStatus/list");
                ws_reply(
                    &mut ws,
                    &inventory,
                    json!({"data":[{"name":"codex_tui","httpOrigin":format!("http://127.0.0.1:{port}")}]}),
                );
                let _ = tui.accept().unwrap();
                if operation != Operation::Start {
                    let state = ws_read(&mut ws);
                    assert_eq!(state["method"], "thread/read");
                    ws_reply(
                        &mut ws,
                        &state,
                        json!({"thread":{"id":THREAD,"status":{"type":"active"}}}),
                    );
                    let turns = ws_read(&mut ws);
                    ws_reply(
                        &mut ws,
                        &turns,
                        json!({"data":[{"id":"turn-fixture","status":"inProgress"}]}),
                    );
                }
                let mutation = ws_read(&mut ws);
                assert_eq!(mutation["params"]["threadId"], THREAD);
                match operation {
                    Operation::Start => {
                        assert_eq!(mutation["method"], "turn/start");
                        ws_reply(&mut ws, &mutation, json!({"turn":{"id":"turn-fixture"}}));
                    }
                    // A steer naming no turn goes into the one in progress.
                    Operation::Automatic | Operation::Steer => {
                        assert_eq!(mutation["method"], "turn/steer");
                        assert_eq!(mutation["params"]["expectedTurnId"], "turn-fixture");
                        ws_reply(&mut ws, &mutation, json!({"turnId":"turn-fixture"}));
                    }
                    Operation::Interrupt => {
                        assert_eq!(mutation["method"], "turn/interrupt");
                        assert_eq!(mutation["params"]["turnId"], "turn-fixture");
                        ws_reply(&mut ws, &mutation, json!({}));
                    }
                    _ => unreachable!(),
                }
            });
            let mut send = request(Provider::Codex);
            send.operation = operation;
            let receipt = fixture.service(Provider::Codex).send(send).unwrap();
            assert_eq!(
                receipt.state,
                match operation {
                    Operation::Start => DeliveryState::Started,
                    Operation::Automatic | Operation::Steer => DeliveryState::Steered,
                    Operation::Interrupt => DeliveryState::Interrupted,
                    Operation::Enqueue => DeliveryState::Queued,
                }
            );
            worker.join().unwrap();
        }
    }
}

#[test]
fn a_steer_naming_no_turn_is_refused_for_a_client_that_finds_no_turn_itself() {
    let fixture = Fixture::new();
    fixture.checkin();
    let service = fixture.service(Provider::Claude);
    let mut steer = request(Provider::Claude);
    steer.operation = Operation::Steer;
    assert!(matches!(service.send(steer), Err(Failure::Unsupported(_))));
    assert!(!fixture.prompt().exists(), "nothing was left");
}

#[test]
fn a_deepseek_steer_waits_for_the_plugin_and_names_the_turn_it_went_into() {
    let fixture = Fixture::new();
    let service = fixture.harness();
    fixture.harness_checkin();
    let mut steer = harness_request();
    steer.operation = Operation::Steer;
    // A plugin older than channel version 3 takes no steer.
    assert!(matches!(
        service.send(steer.clone()),
        Err(Failure::Unsupported(reason)) if reason.contains("older Agent HUD plugin")
    ));
    let folder = fixture.harness_channel().join("sessions");
    atomic_json(
        &folder.join(format!("{HARNESS_OWN}.json")),
        &json!({"at":millis(SystemTime::now()),"host":1,"channelVersion":3}),
    )
    .unwrap();
    let file = fixture.harness_prompt();
    let plugin = std::thread::spawn(move || {
        for _ in 0..400 {
            if let Some(left) = fs::read(&file)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            {
                atomic_json(&file, &json!({"takenAt":1,"startedAt":2,"steeredInto":"7"})).unwrap();
                return left;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no steer was left");
    });
    let receipt = service.send(steer).unwrap();
    let left = plugin.join().unwrap();
    assert_eq!(left["mode"], "steer");
    assert_eq!(
        left["expiresAt"].as_u64().unwrap() - left["at"].as_u64().unwrap(),
        8_000,
        "a steer is taken only while it is current"
    );
    assert_eq!(
        receipt.state,
        DeliveryState::Steered,
        "{:?}",
        receipt.reason
    );
    assert_eq!(receipt.turn_id.as_deref(), Some("7"));
}

#[test]
fn a_deepseek_stop_waits_for_the_plugin_and_names_the_turn_it_stopped() {
    let fixture = Fixture::new();
    let service = fixture.harness();
    let folder = fixture.harness_channel().join("sessions");
    let check_in = |version: u64| {
        atomic_json(
            &folder.join(format!("{HARNESS_OWN}.json")),
            &json!({"at":millis(SystemTime::now()),"host":1,"channelVersion":version}),
        )
        .unwrap()
    };
    let mut stop = harness_request();
    stop.operation = Operation::Interrupt;
    stop.text = String::new();
    // A plugin older than channel version 5 takes no stop.
    check_in(4);
    assert!(matches!(
        service.send(stop.clone()),
        Err(Failure::Unsupported(reason)) if reason.contains("cannot stop a turn")
    ));
    check_in(5);
    let file = fixture.harness_prompt();
    let plugin = std::thread::spawn(move || {
        for _ in 0..400 {
            if let Some(left) = fs::read(&file)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            {
                atomic_json(&file, &json!({"takenAt":1,"stoppedAt":2,"stopped":"7"})).unwrap();
                return left;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no stop was left");
    });
    // The send box names the turn it saw; the plugin stops only that one.
    stop.expected_turn_id = Some("7".into());
    let receipt = service.send(stop);
    let left = plugin.join().unwrap();
    let receipt = receipt.unwrap();
    assert_eq!(left["mode"], "stop");
    assert_eq!(left["text"], "");
    assert_eq!(left["turn"], "7");
    assert_eq!(
        receipt.state,
        DeliveryState::Interrupted,
        "{:?}",
        receipt.reason
    );
    assert_eq!(receipt.turn_id.as_deref(), Some("7"));
}

#[test]
fn codex_open_threads_and_active_checks_exclude_archived_deleted_and_subagents() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("codex");
    let locks = data.join("thread-writer-locks");
    let archived = data.join("archived_sessions");
    let sessions = data.join("sessions");
    fs::create_dir_all(&locks).unwrap(); // plain directory
    fs::create_dir_all(&archived).unwrap(); // plain directory
    fs::create_dir_all(&sessions).unwrap(); // plain directory

    let locked = fs::File::create(locks.join("t-open.lock")).unwrap();
    locked.lock().unwrap();
    let _unlocked = fs::File::create(locks.join("t-closed.lock")).unwrap();
    let in_snap = fs::File::create(locks.join("t-in-snap.lock")).unwrap();
    in_snap.lock().unwrap();
    assert_eq!(
        codex_open_threads_excluding(&data, |id| id == "t-in-snap"),
        vec!["t-open"]
    );
    assert!(codex_thread_active(&data, "t-open"));
    assert!(!codex_thread_active(&data, "t-closed"));
    assert!(!codex_thread_active(&data, "t-deleted"));

    // An archived rollout in archived_sessions disqualifies even a locked id.
    fs::write(archived.join("rollout-2026-t-open.jsonl"), "{}\n").unwrap();
    assert!(codex_thread_archived(&data, "t-open"));
    assert!(!codex_thread_active(&data, "t-open"));

    // state_5.sqlite distinguishes active root threads from archived, deleted, and subagent rows.
    let db = rusqlite::Connection::open(data.join("state_5.sqlite")).unwrap();
    db.execute(
        "CREATE TABLE threads (id TEXT PRIMARY KEY, archived INTEGER NOT NULL, rollout_path TEXT NOT NULL, source TEXT NOT NULL)",
        [],
    )
    .unwrap();
    let live_rollout = sessions.join("rollout-t-live.jsonl");
    fs::write(&live_rollout, "{}\n").unwrap();
    db.execute(
        "INSERT INTO threads VALUES (?1, 0, ?2, 'vscode')",
        rusqlite::params!["t-live", live_rollout.to_string_lossy().as_ref()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO threads VALUES ('t-db-archived', 1, ?1, 'vscode')",
        rusqlite::params![live_rollout.to_string_lossy().as_ref()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO threads VALUES ('t-subagent', 0, ?1, '{\"subagent\":{\"other\":\"guardian\"}}')",
        rusqlite::params![live_rollout.to_string_lossy().as_ref()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO threads VALUES ('t-missing-file', 0, ?1, 'vscode')",
        rusqlite::params![sessions.join("gone.jsonl").to_string_lossy().as_ref()],
    )
    .unwrap();
    drop(db);

    assert!(codex_thread_active(&data, "t-live"));
    assert!(!codex_thread_archived(&data, "t-live"));
    assert!(!codex_thread_active(&data, "t-db-archived"));
    assert!(codex_thread_archived(&data, "t-db-archived"));
    assert!(!codex_thread_active(&data, "t-subagent"));
    assert!(codex_thread_archived(&data, "t-subagent"));
    assert!(!codex_thread_active(&data, "t-missing-file"));
}

/// A session reads as out of reach, with the choice named, where the person
/// chose one engine alone and it cannot take a message: Antigravity's
/// desktop app alone while the language server's switch is off. With the
/// switch on it can; Codex's desktop app alone takes one; nothing chosen
/// refuses nothing here (each client then says for itself).
#[test]
fn reach_follows_the_engine_chosen_alone() {
    use agent_hud_agents::brand::{Brand, Choice, Switch};
    let fixture = Fixture::new();
    let clients = fixture.service(Provider::Antigravity);
    let desktop = |_: &Brand| Choice::Desktop;
    let smart = |_: &Brand| Choice::Smart;
    let off = |_: &Switch| false;
    let on = |_: &Switch| true;
    let antigravity = |on: &dyn Fn(&Switch) -> bool, chosen: &dyn Fn(&Brand) -> Choice| {
        clients.refused_by((Provider::Antigravity, SESSION, None), on, chosen)
    };
    assert_eq!(
        antigravity(&off, &desktop),
        Some("Only the desktop app is chosen for this agent in Settings, and its way to do this is one you have not turned on.")
    );
    assert_eq!(antigravity(&on, &desktop), None);
    assert_eq!(antigravity(&off, &smart), None);
    assert_eq!(
        clients.refused_by((Provider::Codex, THREAD, None), &off, &desktop),
        None
    );
    // A Claude session of its command line, with the desktop app alone.
    let cli_session = (Provider::Claude, SESSION, Some("claude"));
    assert_eq!(
        clients.refused_by(cli_session, &off, &desktop),
        Some("Only the desktop app is chosen for this agent in Settings, and this session belongs to another app of it.")
    );
    let desktop_session = (Provider::Claude, SESSION, Some("claude-desktop"));
    assert_eq!(clients.refused_by(desktop_session, &off, &desktop), None);
}
