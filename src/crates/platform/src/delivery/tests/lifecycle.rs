//! End-to-end through the durable journal and the same collector interface as the host.
use super::*;
use agent_hud_core::conversation_feed::{Fact, TurnObserver};
use fixtures::StartFixture;
use rusqlite::Connection;

fn turn(text: &str, id: &str, outcome: &str) -> [Fact; 2] {
    let at = millis(SystemTime::now()) as i64 + 10;
    [
        Fact::TurnStarted {
            turn: id.into(),
            prompt: Some(text.into()),
            origin: None,
            at_ms: Some(at),
        },
        Fact::TurnEnded {
            turn: id.into(),
            at_ms: Some(at + 1),
            outcome: Some(outcome.into()),
        },
    ]
}

#[test]
fn grok_build_start_keeps_the_acknowledged_turn_through_restart() {
    let f = Fixture::new();
    let clients = f.service(Provider::Cursor);
    let a = StartFixture::new();
    let starts = a.starts();
    let session = format!("cursor:{SESSION}");
    let path = super::super::starts::start::receipt_path(&a.receipts(), Provider::Grok, REQUEST);
    let receipt = StartReceipt {
        channel: Some(agent_hud_agents::brand::Means::AgentHost),
        state: "started".into(),
        session_id: Some(session.clone()),
        turn_id: Some(THREAD.into()),
        ..StartReceipt::blank(Provider::Cursor, REQUEST.into())
    };
    let trace = super::super::lifecycle::Trace::new("same", None, millis(SystemTime::now()));
    private_dir(&a.receipts()).unwrap();
    atomic_json(&path, &json!({"receipt":receipt,"trace":trace})).unwrap();
    let progress = || starts.start_progress(Provider::Cursor, REQUEST).unwrap();
    assert_eq!(progress()["state"], "running");
    let tracker = Lifecycle::install(&clients, &a.receipts());
    assert!(tracker.interested("cursor", &session));
    tracker.observe(
        "cursor",
        &session,
        &turn("same", "other", "failed"),
        &|_| None,
    );
    tracker.maintain(&clients, &starts, |_, _| None);
    assert_eq!(progress()["state"], "running");
    let resumed = Lifecycle::install(&clients, &a.receipts());
    // No text match is required when the host already returned an id.
    resumed.observe(
        "cursor",
        &session,
        &turn("native", THREAD, "completed"),
        &|_| None,
    );
    resumed.maintain(&clients, &starts, |_, _| None);
    let done = progress();
    assert_eq!(done["turnId"], THREAD);
    assert_eq!(done["state"], "completed");
    assert!(done["startedAtMs"].is_number());
    assert!(done["endedAtMs"].is_number());
    assert_eq!(starts.start_progress(Provider::Grok, REQUEST), Some(done));
    let row: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert!(row["trace"].get("turn").is_none());
    assert!(!Lifecycle::install(&clients, &a.receipts()).interested("cursor", &session));
}

#[test]
fn lifecycle_start_and_uncertain_send_follow_only_their_own_turn() {
    let f = Fixture::new();
    let a = StartFixture::new();
    let starts = a.starts();
    let calls = Arc::new(AtomicUsize::new(0));
    let clients = LocalClients::with_transport(
        f.paths(),
        vec![target(Provider::Codex)],
        Arc::new(FakeCodex {
            calls: calls.clone(),
            uncertain: true,
        }),
        Duration::from_secs(2),
    )
    .unwrap();
    let req = request(Provider::Codex);
    assert_eq!(
        clients.send(req.clone()).unwrap().state,
        DeliveryState::Uncertain
    );
    let initial = a.request();
    let start = starts
        .start_with(initial.clone(), &starts.offers_for(&a.sessions()))
        .unwrap();
    let session = start.session_id.unwrap();
    let tracker = Lifecycle::install(&clients, &a.receipts());
    assert!(!tracker.interested("codex", "unrelated"));
    tracker.observe(
        "codex",
        SESSION,
        &turn("other", "wrong", "completed"),
        &|_| None,
    );
    tracker.observe(
        "claude",
        &session,
        &turn(&initial.text, "first", "interrupted"),
        &|_| None,
    );
    tracker.maintain(&clients, &starts, |_, _| None);
    assert_eq!(
        clients.send(req.clone()).unwrap().state,
        DeliveryState::Uncertain
    );
    let resumed = Lifecycle::install(&clients, &a.receipts());
    assert!(!resumed.interested("claude", &session));
    let mut facts = turn(&req.text, "ours", "failed");
    let started = millis(SystemTime::now()) as i64;
    // Codex can put task_started and user_message in different reads.
    if let Fact::TurnStarted { at_ms, .. } = &mut facts[0] {
        *at_ms = None;
    }
    resumed.observe("codex", SESSION, &facts[..1], &|turn| {
        assert_eq!(turn, "ours");
        Some(started)
    });
    resumed.maintain(&clients, &starts, |_, _| None);
    assert_eq!(
        clients.send(req.clone()).unwrap().turn_id.as_deref(),
        Some("ours")
    );
    let resumed = Lifecycle::install(&clients, &a.receipts());
    resumed.observe("codex", SESSION, &facts[1..], &|_| None);
    resumed.maintain(&clients, &starts, |_, _| None);
    let began = std::time::Instant::now();
    for _ in 0..10_000 {
        resumed.maintain(&clients, &starts, |_, _| panic!("settled"));
    }
    eprintln!("10,000 idle lifecycle checks: {:?}", began.elapsed());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let progress = clients
        .send_progress(Provider::Codex, SESSION, REQUEST)
        .unwrap();
    assert_eq!(progress["startedAtMs"], started);
    assert!(
        progress["queuedAtMs"].is_null(),
        "an uncertain send is not a queue receipt"
    );
    let bytes =
        fs::read_to_string(clients.attempt_path(Provider::Codex, SESSION, REQUEST)).unwrap();
    assert!(!bytes.contains(&req.text));
    assert_eq!(
        serde_json::from_str::<Value>(&bytes).unwrap()["trace"]["outcome"],
        "failed"
    );
    let bytes = fs::read_to_string(
        a.receipts()
            .join(format!("start-Claude-{}.json", initial.request_id)),
    )
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&bytes).unwrap()["trace"]["outcome"],
        "interrupted"
    );
}

#[test]
fn only_the_matching_live_turn_can_supply_the_start_clock() {
    let f = Fixture::new();
    let a = StartFixture::new();
    let starts = a.starts();
    let clients = LocalClients::with_transport(
        f.paths(),
        vec![target(Provider::Codex)],
        Arc::new(FakeCodex {
            calls: Arc::new(AtomicUsize::new(0)),
            uncertain: false,
        }),
        Duration::from_secs(2),
    )
    .unwrap();
    let sent = clients.send(request(Provider::Codex)).unwrap();
    let tracker = Lifecycle::install(&clients, &a.receipts());
    let progress = || {
        clients
            .send_progress(Provider::Codex, SESSION, REQUEST)
            .unwrap()
    };
    let look = |turn: &str, started: &str| {
        let row = json!({"liveFacts":{"turnId":turn,"turnStartedAt":started}});
        tracker.maintain(&clients, &starts, |_, _| Some(&row));
    };
    let now = chrono::Utc::now();
    let id = sent.turn_id.as_deref().unwrap();
    look("another", &now.to_rfc3339());
    look(id, "unknown");
    assert!(progress()["startedAtMs"].is_null());
    look(id, &now.to_rfc3339());
    assert_eq!(progress()["startedAtMs"], now.timestamp_millis());
    assert!(progress()["queuedAtMs"].is_null());
}

#[test]
fn lifecycle_queue_release() {
    release(None)
}
#[test]
#[ignore = "requires HUD_TEST_CODEX pointing to a real Codex executable"]
fn lifecycle_native_codex() {
    release(Some(std::env::var_os("HUD_TEST_CODEX").unwrap().into()))
}

fn release(executable: Option<PathBuf>) {
    let fixture = Fixture::new();
    let a = StartFixture::new();
    a.install("Codex.app", false, true);
    let starts = a.starts();
    let data = fixture.paths().codex_data;
    let route = QueueRoute {
        executable: executable.clone(),
        environment: Default::default(),
        applications: vec![a.root.join("Applications")],
    };
    let clients = LocalClients::with_transport(
        fixture.paths(),
        vec![target(Provider::Codex)],
        Arc::new(NativeCodexTransport {
            queue: Some(route),
            ..Default::default()
        }),
        Duration::from_secs(15),
    )
    .unwrap();
    let folder = data.join("sessions/2026/12/21");
    crate::os::private_directory(&folder).unwrap();
    let log = folder.join(format!("rollout-2026-12-21T00-00-00-{THREAD}.jsonl"));
    let at = "2026-12-21T00:00:00.000Z";
    let meta = json!({"timestamp":at,"type":"session_meta","payload":{"id":THREAD,"cwd":data,"timestamp":at,"originator":"codex_cli_rs","cli_version":"0.177.4","source":"cli"}});
    let end = |kind: &str| {
        fs::write(
            &log,
            format!(
                "{}\n{}\n",
                meta,
                json!({"timestamp":at,"type":"event_msg","payload":{"type":kind}})
            ),
        )
        .unwrap()
    };
    end("task_complete");
    let locks = data.join("thread-writer-locks");
    crate::os::private_directory(&locks).unwrap();
    let lock = fs::File::create(locks.join(format!("{THREAD}.lock"))).unwrap();
    lock.lock().unwrap();
    let req = request(Provider::Codex);
    if executable.is_some() {
        let sent = clients.send(req.clone()).unwrap();
        assert_eq!(sent.state, DeliveryState::Queued, "{sent:?}");
        assert!(undelivered::waiting_code(&sent).is_some());
    } else {
        let db = Connection::open(data.join("queue_1.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE queued_items(thread_id TEXT,payload_json TEXT)")
            .unwrap();
        db.execute(
            "INSERT INTO queued_items VALUES(?1,?2)",
            [
                THREAD,
                &json!({"UserInput":{"client_id":format!("agent-hud:{REQUEST}")}}).to_string(),
            ],
        )
        .unwrap();
        let receipt = Receipt {
            provider: Provider::Codex,
            session_id: SESSION.into(),
            thread_id: Some(THREAD.into()),
            request_id: REQUEST.into(),
            client_request_id: format!("agent-hud:{REQUEST}"),
            turn_id: None,
            channel: Some(agent_hud_agents::brand::Means::Queue),
            owner_client_id: None,
            state: DeliveryState::Queued,
            at_ms: millis(SystemTime::now()),
            reason: Some(undelivered::held_elsewhere(None)),
        };
        write_attempt(
            &clients.attempt_path(Provider::Codex, SESSION, REQUEST),
            &Attempt {
                trace: Some(super::super::lifecycle::Trace::new(
                    &req.text,
                    None,
                    receipt.at_ms,
                )),
                fingerprint: digest(&serde_json::to_vec(&req).unwrap()),
                receipt,
                settled: false,
            },
            true,
        )
        .unwrap();
    }
    let db = Connection::open(data.join("state_5.sqlite")).unwrap();
    db.execute_batch("CREATE TABLE IF NOT EXISTS threads(id TEXT,archived INTEGER,rollout_path TEXT,source TEXT)").unwrap();
    if db
        .query_row("SELECT count(*) FROM threads WHERE id=?1", [THREAD], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
        == 0
    {
        db.execute(
            "INSERT INTO threads(id,archived,rollout_path,source) VALUES (?1,0,?2,'cli')",
            [THREAD, log.to_str().unwrap()],
        )
        .unwrap();
    }
    drop(db);
    let tracker = Lifecycle::install(&clients, &a.receipts());
    let idle = json!({"state":"idle","liveFacts":{"outcome":"completed"}});
    let queued = clients
        .send_progress(Provider::Codex, SESSION, REQUEST)
        .unwrap();
    assert!(queued["queuedAtMs"].is_number());
    assert!(queued["startedAtMs"].is_null());
    let look = |t: &Lifecycle| t.maintain(&clients, &starts, |_, _| Some(&idle));
    look(&tracker);
    lock.unlock().unwrap();
    end("turn_aborted");
    look(&tracker);
    assert!(a.fake.opened().is_empty());
    end("task_complete");
    let stopped = json!({"state":"idle","liveFacts":{"outcome":"interrupted"}});
    tracker.maintain(&clients, &starts, |_, _| Some(&stopped));
    assert!(a.fake.opened().is_empty());
    look(&tracker);
    look(&tracker);
    let resumed = Lifecycle::install(&clients, &a.receipts());
    look(&resumed);
    assert_eq!(a.fake.opened(), [format!("codex://threads/wake/{THREAD}")]);
    let db = Connection::open(data.join("queue_1.sqlite")).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM queued_items", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    resumed.observe(
        "codex",
        SESSION,
        &turn(&req.text, "ours", "completed"),
        &|_| None,
    );
    look(&resumed);
    assert_eq!(clients.send(req).unwrap().state, DeliveryState::Started);
    let progress = clients
        .send_progress(Provider::Codex, SESSION, REQUEST)
        .unwrap();
    assert_eq!(progress["state"], "completed");
    assert_eq!(progress["turnId"], "ours");
    assert_eq!(progress["queuedAtMs"], queued["queuedAtMs"]);
    assert_eq!(
        progress["startedAtMs"].as_i64().unwrap() + 1,
        progress["endedAtMs"].as_i64().unwrap()
    );
    assert_eq!(a.fake.opened().len(), 1);
}
