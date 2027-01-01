use super::*;
use crate::acp::{ChoiceKind, PermissionAsk, PermissionChoice, Permissions, Withdrawn};
use agent_hud_core::requests::Requests;
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

fn choice(kind: ChoiceKind) -> PermissionChoice {
    let id = match &kind {
        ChoiceKind::AllowOnce => "allow_once",
        ChoiceKind::AllowAlways => "allow_always",
        ChoiceKind::RejectOnce => "reject_once",
        ChoiceKind::RejectAlways => "reject_always",
        ChoiceKind::Other(name) => name,
    };
    PermissionChoice {
        id: id.into(),
        name: id.into(),
        kind,
    }
}

fn ask(options: Vec<ChoiceKind>) -> PermissionAsk {
    PermissionAsk {
        client: "kimi".into(),
        session: "session_1".into(),
        title: "Run ls".into(),
        kind: Some("execute".into()),
        input: json!({ "command": "ls -la", "timeout": 30 }),
        options: options.into_iter().map(choice).collect(),
        call: None,
    }
}

/// Asks `ask` on a thread of its own and waits for its card; `answer`
/// settles the card, and the thread's answer is returned.
fn asked(
    requests: &Requests,
    ask: PermissionAsk,
    withdrawn: Withdrawn,
    answer: impl FnOnce(&Value),
) -> Option<String> {
    let cards = Cards::new(requests.clone());
    let asking = thread::spawn(move || cards.ask(ask, withdrawn));
    let began = Instant::now();
    let card = loop {
        if let Some(card) = requests.views(0).into_iter().next() {
            break card;
        }
        assert!(began.elapsed() < Duration::from_secs(10), "no card");
        thread::sleep(Duration::from_millis(5));
    };
    answer(&card);
    asking.join().unwrap()
}

fn all() -> Vec<ChoiceKind> {
    vec![
        ChoiceKind::AllowOnce,
        ChoiceKind::AllowAlways,
        ChoiceKind::RejectOnce,
    ]
}

#[test]
fn a_card_shows_the_call_and_the_persons_answer_picks_the_agents_option() {
    for (decision, option) in [
        ("allow", "allow_once"),
        ("always", "allow_always"),
        ("deny", "reject_once"),
    ] {
        let requests = Requests::default();
        let chosen = asked(&requests, ask(all()), Withdrawn::new(|| false), |card| {
            assert_eq!(card["source"], "kimi");
            assert_eq!(card["sessionId"], "kimi:session_1:main");
            assert_eq!(card["kind"], "permission");
            assert_eq!(card["title"], "Run ls");
            assert_eq!(card["toolName"], "execute");
            assert_eq!(card["detail"], "ls -la");
            assert_eq!(card["allowsAlways"], true);
            let id = card["id"].as_str().unwrap();
            requests
                .answer(id, &json!({ "kind": decision }), 0)
                .unwrap();
        });
        assert_eq!(chosen.as_deref(), Some(option), "{decision}");
    }
}

/// Its card is in what the HUD is shown (the core's snapshot), marked as one
/// only the HUD can answer; answering in the HUD cannot be turned off.
#[test]
fn the_card_is_shown_in_the_hud_whatever_was_saved() {
    let data = tempfile::tempdir().unwrap();
    let mut core = agent_hud_core::AgentHudCore::new(Vec::new(), data.path().join("app"));
    let setting = json!({ "key": "answerInHud", "value": false });
    core.request("set_setting", setting).unwrap();
    let requests = core.requests();
    let chosen = asked(&requests, ask(all()), Withdrawn::new(|| false), |card| {
        let snapshot = core.request("snapshot", json!({})).unwrap();
        let approvals = snapshot["approvals"].as_array().unwrap();
        assert_eq!(approvals.len(), 1);
        assert_eq!(approvals[0]["id"], card["id"]);
        assert_eq!(approvals[0]["hudOnly"], true);
        let id = card["id"].as_str().unwrap();
        requests.answer(id, &json!({ "kind": "deny" }), 0).unwrap();
    });
    assert_eq!(chosen.as_deref(), Some("reject_once"));
}

#[test]
fn a_card_left_unanswered_turns_the_call_down_once() {
    let requests = Requests::default();
    requests.set_hold_ms(60_000);
    let expire = |_: &Value| requests.expire(i64::MAX - 1);
    let chosen = asked(&requests, ask(all()), Withdrawn::new(|| false), expire);
    assert_eq!(chosen.as_deref(), Some("reject_once"));
    // An agent that offers no way to turn it down once gets a cancellation,
    // and with no always option the card offers none.
    let options = vec![ChoiceKind::AllowOnce, ChoiceKind::RejectAlways];
    let chosen = asked(&requests, ask(options), Withdrawn::new(|| false), |card| {
        assert_eq!(card["allowsAlways"], false);
        requests.expire(i64::MAX - 1);
    });
    assert_eq!(chosen, None);
}

#[test]
fn a_withdrawn_request_takes_its_card_away() {
    let requests = Requests::default();
    let gone = Arc::new(AtomicBool::new(false));
    let withdrawn = {
        let gone = gone.clone();
        Withdrawn::new(move || gone.load(Ordering::SeqCst))
    };
    let chosen = asked(&requests, ask(all()), withdrawn, |_| {
        gone.store(true, Ordering::SeqCst)
    });
    assert_eq!(chosen, None);
    assert!(requests.views(0).is_empty());
}

#[test]
fn an_approved_client_is_allowed_at_once_with_no_card() {
    // On for every client, or for the command line alone.
    for settings in [
        json!({ "autoApprove": true }),
        json!({ "autoApproveOn": ["kimi"] }),
        json!({ "autoApprove": true, "autoApproveOff": ["kimi-desktop"] }),
    ] {
        let requests = Requests::default();
        requests.apply_settings(&settings);
        // A card would wait for the person.
        let began = Instant::now();
        let waits = Withdrawn::new(move || began.elapsed() > Duration::from_secs(5));
        let chosen = Cards::new(requests.clone()).ask(ask(all()), waits);
        assert_eq!(chosen.as_deref(), Some("allow_once"), "{settings}");
        assert!(requests.views(0).is_empty());
    }
    // On for the desktop app alone, it is not the command line's.
    let requests = Requests::default();
    requests.apply_settings(&json!({ "autoApproveOn": ["kimi-desktop"] }));
    let chosen = asked(&requests, ask(all()), Withdrawn::new(|| false), |card| {
        requests.expire(i64::MAX - 1);
        assert_eq!(card["client"], "kimi");
    });
    assert_eq!(chosen.as_deref(), Some("reject_once"));
}

/// A client whose idle sessions are woken over ACP (`Abilities::acp`) has a
/// definition that is driven on some system. Antigravity's is driven too,
/// for its starts and for messages to what it started alone: its other
/// sessions are not the server's. MiniMax Code only takes a manual continuation.
#[test]
fn every_client_the_table_drives_over_acp_is_driven_somewhere() {
    let mut beside = Vec::new();
    for provider in Provider::ALL {
        let driven = defined(provider.as_str()).is_some_and(|(_, acp)| driven_anywhere(acp));
        assert!(driven || !provider.over_acp(), "{provider:?}");
        beside.extend((driven && !provider.over_acp()).then_some(provider));
    }
    assert_eq!(beside, [Provider::Antigravity, Provider::MiniMaxCode]);
    assert_eq!(name(Provider::Kimi), "Kimi Code CLI");
    assert_eq!(name(Provider::Cursor), "cursor");
}

/// A server is run and understood by its client's definition alone.
#[test]
fn a_command_is_what_the_clients_definition_says() {
    let fixture = crate::delivery::fixtures::StartFixture::new();
    let program = fixture.root.join("bin/kimi");
    let helper = crate::acp::fake::Fake::new(Default::default()).launcher();
    let (requests, config) = (Requests::default(), fixture.config());
    let driver = AcpDriver::with_helper(requests, helper, config, program.clone());
    let command = driver.command(Provider::Kimi).unwrap();
    assert_eq!((&*command.client, command.executable), ("kimi", program));
    assert_eq!(command.arguments, ["acp"]);
    assert_eq!(command.stale.codes, ["session.stale"]);
    assert_eq!(
        command.in_use.codes,
        ["session.occupied", "turn.agent_busy"]
    );
    assert_eq!(command.in_use.words, ["session", "in use"]);
    assert!(driver.ready(Provider::Kimi));
    // One without a definition never is, whatever is installed.
    let provider = Provider::Cursor;
    assert!(driver.command(provider).is_none() && !driver.ready(provider));
    let refused = driver.start(provider, &fixture.root, "hi", &Default::default());
    assert!(matches!(refused, Err(AcpError::Unsupported(_))));
}

/// Who may use it (`agents::access`), apart from how it works.
mod closed;

mod antigravity;

mod wake {
    use super::super::AcpDriver;
    use crate::acp::{
        fake::{Fake, Offers, Stall},
        AcpError,
    };
    use crate::claude_plugin::ClaudeChannel;
    use crate::delivery::fixtures::StartFixture;
    use crate::delivery::*;
    use agent_hud_agents::acp::standing::{Event, Hook, Prompted, Runner};
    use agent_hud_core::requests::Requests;
    use std::{
        sync::Arc,
        time::{Duration, Instant, SystemTime},
    };

    pub(super) const SESSION: &str = "kimi:session_1:main";
    /// A log whose latest prompt is older than any hook here.
    pub(super) const PROMPTED: Prompted = Prompted {
        at: Some(1),
        desktop_at: None,
    };

    /// Notes a turn of the session's, run by `runner`, as its stop hook does.
    fn ran(fixture: &StartFixture, runner: Option<Runner>) {
        let hook = Hook {
            id: None,
            runner,
            process: None,
        };
        let now = crate::hooks::now_ms();
        let session = ("kimi", SESSION);
        crate::hooks::note_turn(&fixture.receipts(), session, Event::Ended(hook), now).unwrap();
    }

    /// Kimi sessions' messages through `fake` as Kimi Code's ACP server, the
    /// session proven to be the command line's. Nothing is closed: this is
    /// the code behind what Agent HUD has closed to agents.
    pub(super) fn clients(fixture: &StartFixture, fake: &Arc<Fake>) -> LocalClients {
        ran(fixture, Some(Runner::Cli));
        unproven_clients(fixture, fake)
    }

    /// The same, with nothing known of the session.
    pub(super) fn unproven_clients(fixture: &StartFixture, fake: &Arc<Fake>) -> LocalClients {
        let kimi = AcpDriver::with_helper(
            Requests::default(),
            fake.launcher(),
            fixture.config(),
            fixture.root.join("bin/kimi"),
        );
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
        LocalClients::new(paths, vec![target])
            .unwrap()
            .with_acp(Some(kimi))
            .with_access(Access::OPEN)
    }

    pub(super) fn request(id: &str, text: &str) -> SendRequest {
        SendRequest {
            provider: Provider::Kimi,
            session_id: SESSION.into(),
            request_id: id.into(),
            text: text.into(),
            form: PromptForm::Labelled,
            operation: Operation::Enqueue,
            expected_turn_id: None,
            model: None,
            images: Vec::new(),
            permission: None,
            reasoning_effort: None,
        }
    }

    // The send way is declared for Windows, so away from Windows the dispatch
    // pick finds nothing and every send fails as unsupported. The scenario is
    // only reachable where the way exists.
    #[test]
    #[cfg(windows)]
    fn minimax_code_only_continues_the_existing_session_from_the_local_hud() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let provider = Provider::MiniMaxCode;
        let native = "mvs_existing";
        let session = format!("minimax-code:{native}");
        let data = fixture.home().join(".minimax");
        let sqlite = data.join("v2/sqlite");
        std::fs::create_dir_all(&sqlite).unwrap(); // plain directory
        let db = rusqlite::Connection::open(sqlite.join("runtime-state.sqlite")).unwrap();
        db.execute_batch(
            "CREATE TABLE local_runtime_sessions (
                 session_id TEXT PRIMARY KEY, workspace_dir TEXT, parent_session_id TEXT, archived INTEGER);
             CREATE TABLE local_runtime_session_locks (session_id TEXT, expires_at_ms INTEGER);",
        ).unwrap();
        let workspace = fixture.home().join("project");
        db.execute(
            "INSERT INTO local_runtime_sessions VALUES (?1, ?2, NULL, 0)",
            [native, workspace.to_str().unwrap()],
        )
        .unwrap();
        drop(db);
        let mut config = fixture.config();
        config
            .environment
            .insert("MINIMAX_DATA_DIR".into(), data.to_str().unwrap().into());
        let acp = AcpDriver::with_helper(
            Requests::default(),
            fake.launcher(),
            config,
            fixture.root.join("bin/mcode"),
        );
        let clients = clients(&fixture, &fake).with_acp(Some(acp));
        clients.update_targets(vec![SessionTarget {
            provider,
            session_id: session.clone(),
            thread_id: None,
            parent_id: None,
        }]);
        assert!(clients.acp_status(provider).unwrap().ready);
        assert!(!clients.wakes_over_acp(provider));
        let send = |id, by, operation| {
            let mut request = request(id, "Continue here");
            request.provider = provider;
            request.session_id = session.clone();
            request.form = PromptForm::Own;
            request.operation = operation;
            clients.send_as(request, Asked { by, agent: None }, SystemTime::now())
        };
        for (id, by, op) in [
            ("agent", By::Agent, Operation::Enqueue),
            ("remote", By::Remote, Operation::Enqueue),
            ("start", By::Here, Operation::Start),
        ] {
            assert!(match send(id, by, op) {
                Ok(receipt) => receipt.state == DeliveryState::Failed,
                Err(_) => true,
            });
        }
        assert!(fake.log().is_empty());
        let receipt = send("manual", By::Here, Operation::Enqueue).unwrap();
        assert_eq!(receipt.session_id, session);
        assert_eq!(receipt.state, DeliveryState::Started);
        assert_eq!(fake.count("prompt mvs_existing Continue here"), 1);
        assert!(!fake.log().iter().any(|line| line.starts_with("new ")));
        clients.stop();
    }

    fn leave(clients: &LocalClients, id: &str) {
        let left = clients
            .queue_for_wake(request(id, "Look at the tests"))
            .unwrap();
        assert_eq!(left.state, DeliveryState::Waiting);
        assert_eq!(left.channel, None);
    }

    /// What the session's own stop hook would take now.
    pub(super) fn hook_takes(fixture: &StartFixture) -> Option<(String, String)> {
        ClaudeChannel::new(fixture.receipts().join("hook-channel"))
            .take_next("kimi--session_1", SystemTime::now())
            .unwrap()
    }

    #[test]
    fn the_hook_can_take_a_message_even_when_acp_was_available() {
        let fixture = StartFixture::new();
        let clients = clients(&fixture, &Fake::new(Offers::default()));
        leave(&clients, "m-1");
        assert_eq!(hook_takes(&fixture).unwrap().0, "m-1");
        let receipt = clients
            .receipt(Provider::Kimi, SESSION, "m-1")
            .unwrap()
            .unwrap();
        assert_eq!(receipt.state, DeliveryState::Started);
        assert_eq!(receipt.channel, Some(agent_hud_agents::brand::Means::Hooks));
        assert_eq!(receipt.request_id, "m-1");
    }

    #[test]
    fn an_idle_session_takes_its_message_over_acp_and_its_hook_never_does() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let clients = clients(&fixture, &fake);
        assert!(clients.wakes_over_acp(Provider::Kimi));
        assert_eq!(clients.acp_off(Provider::Kimi), None);
        assert!(!clients.wakes_over_acp(Provider::Qoder));
        leave(&clients, "m-1");
        let folder = fixture.home().join("project");
        let woken = clients
            .wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED)
            .unwrap();
        assert_eq!((woken.state, woken.reason), (DeliveryState::Started, None));
        assert!(fake.count("open session_1") == 1, "{:?}", fake.log());
        let began = Instant::now();
        while fake.count("prompt session_1 Look at the tests") == 0 {
            assert!(
                began.elapsed() < Duration::from_secs(10),
                "{:?}",
                fake.log()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(hook_takes(&fixture), None);
        let receipt = clients.receipt(Provider::Kimi, SESSION, "m-1").unwrap();
        assert_eq!(receipt.unwrap().state, DeliveryState::Started);
        // Woken again, it is not sent twice.
        let again = clients
            .wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED)
            .unwrap();
        assert_eq!(again.state, DeliveryState::Started);
        assert_eq!(fake.count("prompt session_1 Look at the tests"), 1);
        clients.stop();
    }

    #[test]
    fn a_busy_session_keeps_its_message_for_its_stop_hook() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers {
            in_use: true,
            ..Offers::default()
        });
        let clients = clients(&fixture, &fake);
        leave(&clients, "m-1");
        let folder = fixture.home().join("project");
        let woken = clients
            .wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED)
            .unwrap();
        assert_eq!(woken.state, DeliveryState::Waiting);
        assert_eq!(woken.reason.as_deref(), Some(super::super::IN_USE));
        assert!(!clients.acp_running(Provider::Kimi, SESSION));
        let taken = hook_takes(&fixture).map(|(id, _)| id);
        assert_eq!(taken.as_deref(), Some("m-1"));
        clients.stop();
    }

    #[test]
    fn a_failure_the_message_never_left_for_gives_it_back_to_the_stop_hook() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers {
            silent: true,
            ..Offers::default()
        });
        let clients = clients(&fixture, &fake);
        leave(&clients, "m-1");
        let folder = fixture.home().join("project");
        let woken = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
        let woken = woken.unwrap();
        assert_eq!(woken.state, DeliveryState::Waiting);
        assert_eq!(woken.reason.as_deref(), Some("the ACP helper stopped"));
        assert!(hook_takes(&fixture).is_some());
        clients.stop();
    }

    fn stalled(fake: &Fake) {
        let began = Instant::now();
        while fake.count("stall session_1") == 0 {
            assert!(began.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Whatever leaves a session unproven, it is not opened and its message
    /// is as it was, for its stop hook.
    #[test]
    fn a_session_not_proven_the_command_lines_is_never_opened() {
        let (cli, other) = (Some(Runner::Cli), Some(Runner::Other));
        let now = crate::hooks::now_ms();
        let unseen = |at: i64| Prompted {
            at: Some(at),
            desktop_at: None,
        };
        let marked = Prompted {
            desktop_at: Some(now + 60_000),
            ..PROMPTED
        };
        let unread = Prompted::default();
        for (turns, prompted, what) in [
            (vec![], PROMPTED, "nothing known"),
            (vec![None], PROMPTED, "not proven"),
            (vec![other], PROMPTED, "another client's"),
            (vec![cli, other], PROMPTED, "another client's since"),
            (vec![cli, None], PROMPTED, "not proven since"),
            (
                vec![Some(Runner::AgentHud)],
                PROMPTED,
                "only Agent HUD's own",
            ),
            (
                vec![other, Some(Runner::AgentHud)],
                PROMPTED,
                "own after another",
            ),
            (vec![cli], unseen(now + 3_600_000), "a prompt nothing saw"),
            (vec![cli], marked, "a prompt the desktop app marked"),
            (vec![cli], unread, "a log not read"),
        ] {
            let fixture = StartFixture::new();
            let fake = Fake::new(Offers::default());
            let clients = unproven_clients(&fixture, &fake);
            for runner in turns {
                ran(&fixture, runner);
            }
            leave(&clients, "m-1");
            let client = clients.proven_client(Provider::Kimi, SESSION, &prompted);
            assert_eq!(client, Client::Other, "{what}");
            assert!(
                !clients.may_wake(Provider::Kimi, SESSION, &prompted, By::Agent),
                "{what}"
            );
            let folder = fixture.home().join("project");
            let left = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &prompted);
            let left = left.unwrap();
            assert_eq!((left.state, left.reason), (DeliveryState::Waiting, None));
            assert!(fake.log().is_empty(), "{what}: {:?}", fake.log());
            assert!(hook_takes(&fixture).is_some(), "{what}");
            clients.stop();
        }
        // A proven one may be, however its id is written, but only a client
        // that is driven.
        let fixture = StartFixture::new();
        let clients = clients(&fixture, &Fake::new(Offers::default()));
        for id in [SESSION, "session_1"] {
            assert!(
                clients.may_wake(Provider::Kimi, id, &PROMPTED, By::Agent),
                "{id}"
            );
        }
        for provider in Provider::ALL.into_iter().filter(|p| *p != Provider::Kimi) {
            assert!(
                !clients.may_wake(provider, SESSION, &PROMPTED, By::Agent),
                "{provider:?}"
            );
        }
        clients.stop();
    }

    /// A send and a start of Agent HUD's own are noted: each accounts for
    /// its prompt, and a session it started is proven until used elsewhere.
    #[test]
    fn what_agent_hud_does_over_acp_is_noted_and_proves_only_what_it_started() {
        let fixture = StartFixture::new();
        let clients = clients(&fixture, &Fake::new(Offers::default()));
        leave(&clients, "m-1");
        let folder = fixture.home().join("project");
        let woken = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
        let woken = woken.unwrap();
        assert_eq!(woken.state, DeliveryState::Started);
        assert_eq!(woken.channel, Some(agent_hud_agents::brand::Means::Acp));
        let latest = Prompted {
            at: Some(crate::hooks::now_ms()),
            desktop_at: None,
        };
        assert!(clients.may_wake(Provider::Kimi, SESSION, &latest, By::Agent));
        ran(&fixture, Some(Runner::Other));
        clients.note_acp(Provider::Kimi, SESSION, Event::Sent);
        assert!(!clients.may_wake(Provider::Kimi, SESSION, &PROMPTED, By::Agent));
        clients.stop();

        let started = |state: &str| StartReceipt {
            channel: None,
            code: None,
            words: None,
            provider: Provider::Kimi,
            request_id: "r-1".into(),
            session_id: Some(SESSION.into()),
            thread_id: None,
            state: state.into(),
            reason: None,
            job_id: None,
            handoff_pending: false,
            permission: None,
        };
        let surface = agent_hud_core::naming::surfaces::Surface::parse("mcp:codex").unwrap();
        for (state, expected) in [("uncertain", false), ("started", true)] {
            let fixture = StartFixture::new();
            let clients = unproven_clients(&fixture, &Fake::new(Offers::default()));
            clients.started(&started(state), &surface, 1);
            assert_eq!(
                clients.may_wake(Provider::Kimi, SESSION, &PROMPTED, By::Agent),
                expected
            );
            ran(&fixture, None);
            assert!(!clients.may_wake(Provider::Kimi, SESSION, &PROMPTED, By::Agent));
            clients.stop();
        }
    }

    /// Whichever gets to a message first has it, and it goes in once.
    #[test]
    fn a_stop_hook_and_a_wake_at_once_hand_a_message_over_once() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let clients = clients(&fixture, &fake);
        let folder = fixture.home().join("project");
        let (mut woken, mut taken) = (0, 0);
        for n in 0..40 {
            let (id, text) = (format!("m-{n}"), format!("Message {n}."));
            clients.queue_for_wake(request(&id, &text)).unwrap();
            let barrier = std::sync::Barrier::new(2);
            let (by_wake, by_hook) = std::thread::scope(|scope| {
                let wake = scope.spawn(|| {
                    barrier.wait();
                    std::thread::sleep(Duration::from_micros(100 * (n % 4)));
                    clients.wake(Provider::Kimi, SESSION, &id, &folder, &PROMPTED)
                });
                barrier.wait();
                // Each side has a head start now and then.
                std::thread::sleep(Duration::from_micros(100 * (n / 4 % 4)));
                let hook = hook_takes(&fixture);
                (wake.join().unwrap().unwrap(), hook)
            });
            let sent = fake.count(&format!("prompt session_1 {text}"));
            assert_eq!(sent + usize::from(by_hook.is_some()), 1, "{n}: {by_wake:?}");
            assert_eq!(by_hook.is_none(), sent == 1);
            assert!(by_hook.is_none_or(|(taken, _)| taken == id));
            woken += sent;
            taken += 1 - sent;
            assert_eq!(hook_takes(&fixture), None, "nor later");
            let again = clients.wake(Provider::Kimi, SESSION, &id, &folder, &PROMPTED);
            assert_ne!(again.unwrap().state, DeliveryState::Waiting);
            assert_eq!(fake.count(&format!("prompt session_1 {text}")), sent);
        }
        println!("{woken} by wakes, {taken} by the stop hook");
        clients.stop();
    }

    /// The stop hook leaves what a wake has claimed, and takes what it put
    /// back.
    #[test]
    fn a_stop_hook_leaves_a_claimed_message_and_takes_one_put_back() {
        let in_use = || AcpError::InUse("busy".into());
        let failed = || AcpError::Failed("no".into());
        let off = || AcpError::Unsupported("off".into());
        let unknown = || AcpError::Uncertain("gone".into());
        for (refusal, state, put_back) in [
            (None, DeliveryState::Started, false),
            (Some(in_use()), DeliveryState::Waiting, true),
            (Some(failed()), DeliveryState::Waiting, true),
            (Some(off()), DeliveryState::Waiting, true),
            (Some(unknown()), DeliveryState::Uncertain, false),
        ] {
            let fixture = StartFixture::new();
            let fake = Fake::new(Offers::default());
            let clients = clients(&fixture, &fake);
            leave(&clients, "m-1");
            let folder = fixture.home().join("project");
            if let Some(error) = refusal.clone() {
                fake.refuse("session_1", error);
            }
            fake.stall("session_1", Stall::Paused);
            let woken = std::thread::scope(|scope| {
                let wake = || clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
                let woken = scope.spawn(wake);
                stalled(&fake);
                assert_eq!(hook_takes(&fixture), None, "claimed: {refusal:?}");
                fake.go_on("session_1");
                woken.join().unwrap().unwrap()
            });
            assert_eq!(woken.state, state, "{refusal:?}");
            assert_eq!(hook_takes(&fixture).is_some(), put_back, "{refusal:?}");
            assert_eq!(hook_takes(&fixture), None);
            clients.stop();
        }
    }

    /// The person goes on in the desktop app while the message waits, after
    /// the wake was planned: it is left, and the desktop app's stop hook
    /// takes it. Back in the command line, a message may go over ACP again.
    #[test]
    fn a_session_gone_to_another_client_before_the_claim_keeps_its_message() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let clients = clients(&fixture, &fake);
        let folder = fixture.home().join("project");
        leave(&clients, "m-1");
        assert!(
            clients.may_wake(Provider::Kimi, SESSION, &PROMPTED, By::Agent),
            "planned"
        );
        let begins = Event::Began(Hook {
            id: None,
            runner: Some(Runner::Other),
            process: None,
        });
        clients.note_acp(Provider::Kimi, SESSION, begins);
        let left = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
        let left = left.unwrap();
        assert_eq!((left.state, left.reason), (DeliveryState::Waiting, None));
        assert!(fake.log().is_empty(), "{:?}", fake.log());
        assert_eq!(
            hook_takes(&fixture).map(|(id, _)| id).as_deref(),
            Some("m-1")
        );

        ran(&fixture, Some(Runner::Other));
        leave(&clients, "m-2");
        ran(&fixture, Some(Runner::Cli));
        let woken = clients.wake(Provider::Kimi, SESSION, "m-2", &folder, &PROMPTED);
        assert_eq!(woken.unwrap().state, DeliveryState::Started);
        assert_eq!(hook_takes(&fixture), None);
        clients.stop();
    }

    /// The person goes on elsewhere once the message is claimed, in the gap
    /// nothing closes. Kimi takes it or turns it down, and either way it
    /// goes in once and the session is not opened again.
    #[test]
    fn a_session_gone_to_another_client_after_the_claim_takes_its_message_once() {
        for taken in [true, false] {
            let fixture = StartFixture::new();
            let fake = Fake::new(Offers::default());
            let clients = clients(&fixture, &fake);
            let folder = fixture.home().join("project");
            leave(&clients, "m-1");
            if !taken {
                fake.refuse("session_1", AcpError::InUse("busy".into()));
            }
            fake.stall("session_1", Stall::Paused);
            let woken = std::thread::scope(|scope| {
                let wake = || clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
                let woken = scope.spawn(wake);
                stalled(&fake);
                ran(&fixture, Some(Runner::Other));
                assert_eq!(hook_takes(&fixture), None, "claimed");
                fake.go_on("session_1");
                woken.join().unwrap().unwrap()
            });
            let sent = fake.count("prompt session_1 Look at the tests");
            assert_eq!(sent, usize::from(taken));
            assert_eq!(woken.state == DeliveryState::Started, taken);
            assert!(!clients.may_wake(Provider::Kimi, SESSION, &PROMPTED, By::Agent));
            // Turned down, it is the stop hook's.
            assert_eq!(hook_takes(&fixture).is_some(), !taken);
            let again = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
            again.unwrap();
            assert_eq!(fake.count("prompt session_1 Look at the tests"), sent);
            assert_eq!(fake.count("open session_1"), 1);
            clients.stop();
        }
    }

    /// A command is refused when it is sent, and one behind a space, which
    /// the check for every hook client lets through, when it is woken: it
    /// waits on, and the server never sees it.
    #[test]
    fn a_wake_hands_no_command_to_the_server() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let clients = clients(&fixture, &fake);
        assert!(clients.send(request("m-1", "/compact")).is_err());
        let folder = fixture.home().join("project");
        for (id, text) in [("m-2", " /compact"), ("m-3", "\n\t/compact now")] {
            clients.queue_for_wake(request(id, text)).unwrap();
            let woken = clients
                .wake(Provider::Kimi, SESSION, id, &folder, &PROMPTED)
                .unwrap();
            assert_eq!(woken.state, DeliveryState::Waiting, "{text:?}");
            assert!(woken.reason.unwrap().contains("slash"), "{text:?}");
        }
        assert!(fake.log().is_empty(), "{:?}", fake.log());
        // A slash further on is no command.
        clients.queue_for_wake(request("m-4", "Run a/b")).unwrap();
        let woken = clients.wake(Provider::Kimi, SESSION, "m-4", &folder, &PROMPTED);
        assert_eq!(woken.unwrap().state, DeliveryState::Started);
        clients.stop();
    }

    /// What the helper says once the session was stale and, reopened, stale
    /// again (its own tests show that it does): Kimi took none of it.
    #[test]
    fn a_message_turned_down_as_stale_twice_still_waits_and_did_not_start() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let clients = clients(&fixture, &fake);
        leave(&clients, "m-1");
        let stale =
            "Session was updated by another client. Close and reopen the session, then retry.";
        fake.refuse("session_1", AcpError::Failed(stale.into()));
        let folder = fixture.home().join("project");
        let woken = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
        let woken = woken.unwrap();
        assert_eq!(woken.state, DeliveryState::Waiting);
        assert_eq!(woken.reason.as_deref(), Some(stale));
        assert_eq!(fake.count("refused session_1"), 1, "{:?}", fake.log());
        assert!(!clients.acp_running(Provider::Kimi, SESSION));
        let receipt = clients.receipt(Provider::Kimi, SESSION, "m-1").unwrap();
        assert_eq!(receipt.unwrap().state, DeliveryState::Waiting);
        let taken = hook_takes(&fixture).map(|(id, _)| id);
        assert_eq!(taken.as_deref(), Some("m-1"));
        assert_eq!(hook_takes(&fixture), None);
        clients.stop();
    }

    #[test]
    fn a_message_that_may_have_gone_in_is_uncertain_and_is_never_sent_again() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let clients = clients(&fixture, &fake);
        leave(&clients, "m-1");
        fake.die_at_the_next_order();
        let folder = fixture.home().join("project");
        let wake = || {
            clients
                .wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED)
                .unwrap()
        };
        let woken = wake();
        assert_eq!(woken.state, DeliveryState::Uncertain);
        assert_eq!(woken.reason.as_deref(), Some("AcceptanceUncertain"));
        // Neither its stop hook nor another wake takes it.
        assert_eq!(hook_takes(&fixture), None);
        assert_eq!(wake().state, DeliveryState::Uncertain);
        assert_eq!(fake.count("launch"), 1, "{:?}", fake.log());
        // It stays so, whatever the channel's file says and once it is gone.
        for later in [0, 10 * 60, 2 * 3600] {
            let later = SystemTime::now() + Duration::from_secs(later);
            clients.maintain(later).unwrap();
            let receipt = clients.receipt(Provider::Kimi, SESSION, "m-1");
            let receipt = receipt.unwrap().unwrap();
            assert_eq!(receipt.state, DeliveryState::Uncertain);
            assert_eq!(receipt.reason.as_deref(), Some("AcceptanceUncertain"));
        }
        clients.stop();
    }

    /// A send that hangs holds its message, not its session: the 5-second
    /// look reads every receipt, with the messages locked.
    #[test]
    fn a_wake_under_way_holds_up_nothing_else_in_its_session() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let clients = Arc::new(clients(&fixture, &fake));
        leave(&clients, "m-1");
        fake.stall("session_1", Stall::Opening);
        let folder = fixture.home().join("project");
        let waking = {
            let clients = clients.clone();
            std::thread::spawn(move || {
                clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED)
            })
        };
        let began = Instant::now();
        while fake.count("stall session_1") == 0 {
            assert!(
                began.elapsed() < Duration::from_secs(10),
                "{:?}",
                fake.log()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        clients.maintain(SystemTime::now()).unwrap();
        // Claimed and not started: what a crash now would leave.
        let receipt = clients.receipt(Provider::Kimi, SESSION, "m-1").unwrap();
        assert_eq!(receipt.unwrap().state, DeliveryState::Taken);
        assert!(clients.cancel(Provider::Kimi, SESSION, "m-1").is_err());
        leave(&clients, "m-2");
        assert!(began.elapsed() < Duration::from_secs(20));
        assert!(!waking.is_finished());
        // Quitting ends it. The stop hook takes only the other message.
        clients.stop();
        let woken = waking.join().unwrap().unwrap();
        assert_eq!(woken.state, DeliveryState::Uncertain);
        let taken = hook_takes(&fixture).map(|(id, _)| id);
        assert_eq!(taken.as_deref(), Some("m-2"));
        assert_eq!(hook_takes(&fixture), None);
    }

    /// Whoever reads the targets sends outside agent messages, where
    /// nothing wakes a session: the notice names its stop hook alone.
    #[test]
    fn a_targets_notice_promises_its_stop_hook_alone() {
        for missing in [false, true] {
            let fixture = StartFixture::new();
            let offers = Offers {
                missing,
                ..Offers::default()
            };
            let clients = clients(&fixture, &Fake::new(offers));
            let proven = clients.proven_client(Provider::Kimi, SESSION, &PROMPTED);
            assert_eq!(proven, Client::Cli);
            let notice = &clients.targets(SystemTime::now())[0].notice;
            if crate::hooks::launches_here("kimi") {
                let stop_hook = "Waits for the session's own stop hook, which hands it over when one of its turns ends";
                assert_eq!(notice, stop_hook, "{missing}");
            }
            clients.stop();
        }
    }

    #[test]
    fn without_the_helper_no_session_is_opened() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers {
            missing: true,
            ..Offers::default()
        });
        let clients = clients(&fixture, &fake);
        assert!(!clients.wakes_over_acp(Provider::Kimi));
        assert!(clients.acp_off(Provider::Kimi).is_some());
        // Proven as it is, the session is left to its stop hook.
        let proven = clients.proven_client(Provider::Kimi, SESSION, &PROMPTED);
        assert_eq!(proven, Client::Cli);
        assert!(!clients.may_wake(Provider::Kimi, SESSION, &PROMPTED, By::Agent));
        leave(&clients, "m-1");
        let folder = fixture.home().join("project");
        let left = clients.wake(Provider::Kimi, SESSION, "m-1", &folder, &PROMPTED);
        let left = left.unwrap();
        assert_eq!((left.state, left.reason), (DeliveryState::Waiting, None));
        assert!(hook_takes(&fixture).is_some());
        // Only a client that is driven over ACP has it to miss.
        assert_eq!(clients.acp_off(Provider::Qoder), None);
    }
}

mod start {
    use super::super::AcpDriver;
    use crate::acp::fake::{Fake, Offers};
    use crate::delivery::fixtures::{StartFixture, REQUEST};
    use crate::delivery::*;
    use agent_hud_core::requests::Requests;
    use serde_json::json;
    use std::time::{Duration, Instant};

    #[test]
    fn a_kimi_session_starts_over_acp_in_a_folder_its_sessions_offer() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let kimi = AcpDriver::with_helper(
            Requests::default(),
            fake.launcher(),
            fixture.config(),
            fixture.root.join("bin/kimi"),
        );
        let project = fixture.home().join("project");
        let sessions = vec![
            json!({"id":"kimi:session_old:main","source":"kimi","cwd":project,"updatedAt":"2026-10-21T10:00:00Z","parentId":null}),
        ];
        // Not driven over ACP here: no Kimi session is offered.
        let offered = fixture.starts().offers_for(&sessions);
        assert!(offered.iter().all(|offer| offer.provider != Provider::Kimi));
        let mut starts = fixture
            .starts()
            .with_acp(Some(kimi.clone()))
            .with_access(Access::OPEN);
        let offers = starts.update_offers(&sessions);
        let offer = offers
            .iter()
            .find(|offer| offer.provider == Provider::Kimi)
            .unwrap();
        assert_eq!(
            (offer.folders.as_slice(), offer.without_folder),
            (&["~/project".to_owned()][..], true)
        );
        let receipt = starts
            .start(StartRequest {
                provider: Provider::Kimi,
                request_id: REQUEST.into(),
                text: "Look at the failing test".into(),
                folder: "~/project".into(),
                title: None,
                model: None,
                reasoning_effort: None,
                app: None,
                permission: None,
            })
            .unwrap();
        assert_eq!(receipt.state, "started");
        assert_eq!(receipt.session_id.as_deref(), Some("kimi:session_1:main"));
        let began = Instant::now();
        while fake.count("prompt session_1 Look at the failing test") == 0 {
            assert!(
                began.elapsed() < Duration::from_secs(10),
                "{:?}",
                fake.log()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        kimi.stop();
    }

    /// A Kimi start names its model, thinking level and mode from what Kimi
    /// offers (its settings and its own modes), set on the session before
    /// its first prompt; one it does not offer is refused.
    #[test]
    fn a_kimi_start_sets_the_model_thinking_and_mode_picked() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let kimi = AcpDriver::with_helper(
            Requests::default(),
            fake.launcher(),
            fixture.config(),
            fixture.root.join("bin/kimi"),
        );
        let settings = fixture.home().join(".kimi-code");
        std::fs::create_dir_all(&settings).unwrap(); // plain directory
        std::fs::write(
            settings.join("config.toml"),
            r#"default_model = "kimi-code/k3"

[models."kimi-code/k3"]
display_name = "K3"
support_efforts = [ "low", "high", "max" ]
default_effort = "high"

[models."kimi-code/fast"]
display_name = "Fast"
"#,
        )
        .unwrap();
        let mut starts = fixture
            .starts()
            .with_acp(Some(kimi.clone()))
            .with_access(Access::OPEN);
        let offers = starts.update_offers(&[]);
        let offer = offers
            .iter()
            .find(|o| o.provider == Provider::Kimi)
            .cloned();
        let choices = starts
            .choices(offer.as_ref(), Provider::Kimi, false)
            .unwrap();
        assert_eq!(choices.default.as_deref(), Some("kimi-code/k3"));
        let names: Vec<_> = choices.models.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["K3", "Fast"]);
        let way = &choices.apps[0];
        assert!(way.model_at_start && way.reasoning_effort_at_start);
        let modes: Vec<_> = way.permissions.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(modes, ["default", "plan", "auto", "yolo"]);
        // YOLO asks for nothing: offered last, marked, never the default.
        assert!(way.permissions.last().unwrap().never_asks);
        assert_eq!(way.default_permission.as_deref(), Some("default"));

        let request = |permission: &str| StartRequest {
            provider: Provider::Kimi,
            request_id: REQUEST.into(),
            text: "Look at the failing test".into(),
            folder: String::new(),
            title: None,
            model: Some("kimi-code/k3".into()),
            reasoning_effort: Some("low".into()),
            app: None,
            permission: Some(permission.into()),
        };
        assert!(matches!(
            starts.start(request("ask-nobody")),
            Err(Failure::Unsupported(_))
        ));
        let receipt = starts.start(request("plan")).unwrap();
        assert_eq!(receipt.state, "started");
        let log = fake.log();
        let set: Vec<_> = log.iter().filter(|line| line.starts_with("set ")).collect();
        assert_eq!(
            set,
            [
                "set model kimi-code/k3",
                "set thinking low",
                "set mode plan"
            ]
        );
        kimi.stop();
    }

    /// Both where a start is checked and at the server's door, which is all
    /// there is for whoever else starts one.
    #[test]
    fn a_start_hands_no_command_to_the_server() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let kimi = AcpDriver::with_helper(
            Requests::default(),
            fake.launcher(),
            fixture.config(),
            fixture.root.join("bin/kimi"),
        );
        let mut starts = fixture
            .starts()
            .with_acp(Some(kimi.clone()))
            .with_access(Access::OPEN);
        starts.update_offers(&[]);
        for text in ["/compact", " /compact", "\n\t/compact now"] {
            let request = StartRequest {
                provider: Provider::Kimi,
                folder: String::new(),
                text: text.into(),
                ..fixture.request()
            };
            let refused = starts.start(request);
            assert!(
                matches!(refused, Err(Failure::InvalidInput(_))),
                "{text:?}: {refused:?}"
            );
            let refused = kimi.start(Provider::Kimi, &fixture.root, text, &Default::default());
            assert!(refused.is_err(), "{text:?}");
        }
        assert!(fake.log().is_empty(), "{:?}", fake.log());
        kimi.stop();
    }

    #[test]
    fn a_start_nobody_can_tell_of_is_uncertain_and_not_made_again() {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let kimi = AcpDriver::with_helper(
            Requests::default(),
            fake.launcher(),
            fixture.config(),
            fixture.root.join("bin/kimi"),
        );
        let mut starts = fixture
            .starts()
            .with_acp(Some(kimi.clone()))
            .with_access(Access::OPEN);
        starts.update_offers(&[]);
        let request = StartRequest {
            provider: Provider::Kimi,
            folder: String::new(),
            ..fixture.request()
        };
        fake.die_at_the_next_order();
        for _ in 0..2 {
            let receipt = starts.start(request.clone()).unwrap();
            assert_eq!(receipt.state, "uncertain");
            assert_eq!(receipt.reason.as_deref(), Some("AcceptanceUncertain"));
            assert_eq!(receipt.session_id, None);
        }
        assert_eq!(fake.count("launch"), 1, "{:?}", fake.log());
        kimi.stop();
    }
}
