use super::schedule::{due_after, MOST_BACKOFF, MOST_TRANSIENT_BACKOFF};
use super::settle::{failed_reading, retain_windows, settle};
use super::*;
use agents::account::Unread;
use std::sync::atomic::AtomicUsize;

static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
static DONE: AtomicUsize = AtomicUsize::new(0);
static GATE: Mutex<Option<CollectionGate>> = Mutex::new(None);

fn reading(provider: &'static str) -> Result<AccountReading, Unread> {
    let active = ACTIVE.fetch_add(1, Ordering::SeqCst) + 1;
    MOST.fetch_max(active, Ordering::SeqCst);
    let gate = GATE.lock().unwrap().clone().unwrap();
    assert!(
        gate.try_lock().is_none(),
        "a reading holds the collection gate"
    );
    std::thread::sleep(Duration::from_millis(30));
    ACTIVE.fetch_sub(1, Ordering::SeqCst);
    DONE.fetch_add(1, Ordering::SeqCst);
    Ok(AccountReading::empty(provider))
}
fn first(_: &dyn agents::Host) -> Result<AccountReading, Unread> {
    reading("first")
}
fn second(_: &dyn agents::Host) -> Result<AccountReading, Unread> {
    reading("second")
}
fn third(_: &dyn agents::Host) -> Result<AccountReading, Unread> {
    reading("third")
}
static FIRST: Provider = Provider::new("first", first);
static SECOND: Provider = Provider::new("second", second);
static THIRD: Provider = Provider::new("third", third);
static FAKE: [&Provider; 3] = [&FIRST, &SECOND, &THIRD];
fn facts(provider: &str) -> &'static Provider {
    agents::account_provider(provider).unwrap()
}

fn control() -> Control {
    Control {
        stopped: false,
        force: HashSet::new(),
        asked: HashSet::new(),
        asking: None,
        web_versions: HashMap::new(),
        enabled: HashSet::new(),
        running: HashSet::new(),
        finished: HashMap::new(),
        paces: HashMap::new(),
        entries: BTreeMap::new(),
        pages: HashMap::new(),
        account_homes: HashMap::new(),
        waker: None,
    }
}

#[test]
fn callback_samples_age_and_expire_even_when_the_provider_cannot_be_read() {
    let directory = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        directory.path().into(),
        directory.path().into(),
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    let now = chrono::Utc::now();
    let stale = (now - chrono::Duration::seconds(301)).to_rfc3339();
    let expired = (now - chrono::Duration::days(31)).to_rfc3339();
    let mut reading = AccountReading::empty("antigravity");
    reading.account =
        Some(json!({"id":"recent","source":"antigravity_cli","checkedAt":stale,"stale":false}));
    reading.additional_accounts = vec![
        json!({"id":"expired","source":"antigravity_cli","checkedAt":expired}),
        json!({"id":"native","checkedAt":expired}),
    ];
    reading.quotas = vec![
        json!({"id":"recent","source":"antigravity_cli","observedAt":stale,"usedPercent":20,"status":"normal"}),
        json!({"id":"expired","source":"antigravity_cli","observedAt":expired}),
        json!({"id":"native","observedAt":expired,"status":"normal"}),
    ];
    {
        let mut state = service.shared.state.lock().unwrap();
        state.enabled.insert("antigravity".into());
        state.entries.insert(
            "antigravity",
            entry(reading, Some(&now.to_rfc3339()), false),
        );
    }
    for failed in [false, true] {
        service
            .shared
            .state
            .lock()
            .unwrap()
            .entries
            .get_mut("antigravity")
            .unwrap()
            .failed = failed;
        let projection = service.projection();
        assert_eq!(projection.accounts.len(), 2);
        assert_eq!(projection.quotas.len(), 2);
        assert_eq!(projection.accounts[0]["stale"], true);
        assert_eq!(projection.quotas[0]["status"], "stale");
        assert_eq!(projection.quotas[0]["observedAt"], stale);
        assert_eq!(projection.quotas[1]["id"], "native");
    }
}

#[test]
fn only_stale_status_line_reports_say_where_a_new_one_comes_from() {
    let directory = tempfile::tempdir().unwrap();
    let data = directory.path().join("data");
    let service = AccountService::with_readers(
        data.clone(),
        data,
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    let now = chrono::Utc::now();
    let at = |seconds| (now - chrono::Duration::seconds(seconds)).to_rfc3339();
    let report = |id: &str, checked: &str| json!({"id":id,"source":"antigravity_cli","checkedAt":checked,"stale":false});
    let notice = |accounts: Vec<Value>, failed: bool| {
        let mut reading = AccountReading::empty("antigravity");
        let mut accounts = accounts.into_iter();
        reading.account = accounts.next();
        reading.additional_accounts = accounts.collect();
        reading.quotas =
            vec![json!({"source":"antigravity_cli","observedAt":at(3600),"usedPercent":20})];
        let mut state = service.shared.state.lock().unwrap();
        state.enabled.insert("antigravity".into());
        let mut read = entry(reading, Some(&now.to_rfc3339()), false);
        read.failed = failed;
        read.notice = failed.then(|| "It failed.".to_owned());
        state.entries.insert("antigravity", read);
        drop(state);
        let projection = service.projection();
        // Under each old report too, which is where the panel shows it.
        for account in &projection.accounts {
            let old = account["stale"] == true && account["source"] == "antigravity_cli";
            assert_eq!(
                account["notice"]
                    .as_str()
                    .is_some_and(|n| n.starts_with("Out of date")),
                old && !failed
            );
        }
        projection.providers["antigravity"]["notice"].clone()
    };
    let out_of_date = notice(vec![report("a", &at(3600)), report("b", &at(600))], false);
    assert!(out_of_date.as_str().unwrap().starts_with("Out of date"));
    // One current report, or one account read some other way: not all old.
    assert!(notice(vec![report("a", &at(3600)), report("b", &at(10))], false).is_null());
    let native = json!({"id":"native","checkedAt":at(3600)});
    assert!(notice(vec![report("a", &at(3600)), native], false).is_null());
    // Nothing shown, or a failed read: the reading's own notice stands.
    assert!(notice(vec![], false).is_null());
    assert_eq!(notice(vec![report("a", &at(3600))], true), "It failed.");
}

#[test]
fn a_failed_read_keeps_its_windows_and_says_why_under_its_account() {
    let directory = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        directory.path().join("home"),
        directory.path().join("data"),
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    let mut reading = AccountReading::empty("claude");
    reading.account = Some(json!({"id":"me","provider":"claude"}));
    reading.additional_accounts = vec![json!({"id":"other","provider":"claude"})];
    reading.quotas = vec![json!({"id":"me:claude-session","usedPercent":18,"status":"normal"})];
    let checked = chrono::Utc::now().to_rfc3339();
    {
        let mut state = service.shared.state.lock().unwrap();
        state.enabled.insert("claude".into());
        state
            .entries
            .insert("claude", entry(reading, Some(&checked), false));
    }
    let projection = service.projection();
    assert!(projection.accounts[0]["notice"].is_null());

    {
        let mut state = service.shared.state.lock().unwrap();
        let entry = state.entries.get_mut("claude").unwrap();
        entry.failed = true;
        entry.notice = Some("Claude Code is signed out".into());
    }
    let projection = service.projection();
    assert_eq!(projection.quotas[0]["usedPercent"], 18);
    assert_eq!(projection.quotas[0]["status"], "stale");
    assert_eq!(projection.accounts[0]["stale"], true);
    assert_eq!(projection.accounts[0]["checkedAt"], checked);
    assert_eq!(
        projection.accounts[0]["notice"],
        "Claude Code is signed out"
    );
    // The read failed for the signed-in account, not for another one.
    assert!(projection.accounts[1]["notice"].is_null());
}

#[test]
fn connected_cli_reports_use_account_cadence_and_callback_requests_respect_spacing() {
    let mut state = control();
    let mut reading = AccountReading::empty("antigravity");
    reading
        .quotas
        .push(json!({"resetAt": (chrono::Utc::now()+chrono::Duration::days(7)).to_rfc3339()}));
    let fresh = entry(reading, Some("2026-10-23T08:00:00Z"), false);
    let quiet = due_after(facts("antigravity"), &fresh, &state);
    assert!(quiet > Duration::from_secs(175) && quiet <= Duration::from_secs(180));
    state
        .account_homes
        .insert("antigravity".into(), vec!["/tmp/config.json".into()]);
    let homes = due_after(facts("antigravity"), &fresh, &state);
    assert!(homes > Duration::from_secs(175) && homes <= Duration::from_secs(180));
    state.force.insert("antigravity".into());
    let pause = due_after(facts("antigravity"), &fresh, &state);
    assert!(pause > Duration::from_secs(59) && pause <= Duration::from_secs(60));
}

#[test]
fn a_callback_during_an_account_read_remains_pending_after_that_read_commits() {
    fn blocked(host: &dyn agents::Host) -> Result<AccountReading, Unread> {
        assert_eq!(
            host.account_homes("antigravity"),
            [host.home().join("cli/settings.json")],
        );
        std::fs::write(host.home().join("read-started"), "").map_err(|error| error.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while !host.home().join("release-read").exists() {
            if host.cancelled() || Instant::now() >= deadline {
                return Err("fixture read was cancelled or timed out".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(AccountReading::empty("antigravity"))
    }
    static BLOCKED: Provider = Provider::new("antigravity", blocked);
    static READERS: [&Provider; 1] = [&BLOCKED];
    let directory = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        directory.path().into(),
        directory.path().join("data"),
        HashSet::new(),
        CollectionGate::default(),
        &READERS,
    )
    .unwrap();
    service.update_sources(&json!({
        "settings":{"antigravityCliSettings":["~/cli/settings.json"]},
        "providers":[{"id":"antigravity","enabled":true,"detected":false}],
        "sessions":[],
    }));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !directory.path().join("read-started").exists() {
        assert!(
            Instant::now() < deadline,
            "the fixture reader did not start"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    service.account_changed("antigravity");
    std::fs::write(directory.path().join("release-read"), "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let (pending, pause, elapsed, failed) = loop {
        let state = service.shared.state.lock().unwrap();
        if let Some(entry) = state.entries.get("antigravity") {
            break (
                state.force.contains("antigravity"),
                due_after(&BLOCKED, entry, &state),
                entry.attempted.elapsed(),
                entry.failed,
            );
        }
        drop(state);
        assert!(
            Instant::now() < deadline,
            "the fixture reading did not commit"
        );
        std::thread::sleep(Duration::from_millis(2));
    };
    service.stop();
    assert!(
        !failed,
        "the controlled account reading completed successfully"
    );
    assert!(
        pending,
        "a callback received during I/O still needs a new reading"
    );
    assert!(pause > Duration::ZERO && pause <= Duration::from_secs(60));
    assert!(
        pause >= Duration::from_secs(60).saturating_sub(elapsed),
        "the pending callback respects the account's 60-second request spacing",
    );
}

#[test]
fn callback_inbox_reaches_only_the_selected_account_context() {
    let directory = tempfile::tempdir().unwrap();
    let configuration = directory.path().join("settings.json");
    std::fs::write(&configuration, "{}").unwrap();
    let configuration = configuration.canonicalize().unwrap();
    let data = directory.path().join("data");
    let args = vec![
        "fixture".into(),
        "--antigravity-statusline-hook".into(),
        data.to_str().unwrap().into(),
        configuration.to_str().unwrap().into(),
    ];
    let mut input = std::io::Cursor::new(br#"{"email":"account@example.com","quota":{"gemini-weekly":{"remaining_fraction":0.4}},"transcript_path":"private"}"#);
    let mut output = Vec::new();
    assert_eq!(
        crate::hooks::handle_with_io(&args, &data, &mut input, &mut output),
        Some(0)
    );
    assert!(output.is_empty());
    let service = AccountService::with_readers(
        directory.path().into(),
        data,
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    let mut context = service.context.clone();
    assert!(agents::Host::account_reports(&context, "antigravity").is_empty());
    context
        .account_homes
        .insert("antigravity".into(), vec![configuration]);
    let reports = agents::Host::account_reports(&context, "antigravity");
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0]["email"], "account@example.com");
    assert!(!reports[0].to_string().contains("private"));
    context.account_homes.clear();
    assert!(agents::Host::account_reports(&context, "antigravity").is_empty());
}

fn entry(reading: AccountReading, checked_at: Option<&str>, restored: bool) -> Entry {
    Entry {
        reading,
        checked_at: checked_at.map(str::to_owned),
        attempted: Instant::now(),
        attempted_ms: chrono::Utc::now().timestamp_millis(),
        notice: None,
        failed: checked_at.is_none(),
        spread: 0,
        restored,
        failures: 0,
        failure: None,
        failing_since: None,
        retry_at: None,
    }
}

#[test]
fn configured_homes_enable_undetected_accounts_and_changes_retire_old_readings() {
    for (provider, setting) in [("codex", "codexHomes"), ("claude", "claudeHomes")] {
        let directory = tempfile::tempdir().unwrap();
        let service = AccountService::with_readers(
            directory.path().into(),
            directory.path().into(),
            HashSet::new(),
            CollectionGate::default(),
            &[],
        )
        .unwrap();
        let mut snapshot = json!({
            "settings": {},
            "providers": [{"id":provider, "enabled":true, "detected":false}],
            "sessions": [],
        });
        snapshot["settings"][setting] = json!(["~/work"]);
        service.update_sources(&snapshot);
        {
            let mut state = service.shared.state.lock().unwrap();
            assert!(state.enabled.contains(provider));
            assert_eq!(
                state.account_homes[provider],
                vec![directory.path().join("work")]
            );
            state.entries.insert(
                provider,
                entry(AccountReading::empty(provider), None, false),
            );
        }
        // Routine snapshot updates preserve the cache; edits retire its old homes.
        service.update_sources(&snapshot);
        assert!(service
            .shared
            .state
            .lock()
            .unwrap()
            .entries
            .contains_key(provider));
        snapshot["settings"][setting] = json!(["~/other"]);
        service.update_sources(&snapshot);
        {
            let mut state = service.shared.state.lock().unwrap();
            assert!(!state.entries.contains_key(provider), "{provider}");
            assert!(state.force.contains(provider), "{provider}");
            state.entries.insert(
                provider,
                entry(AccountReading::empty(provider), None, false),
            );
        }
        snapshot["settings"][setting] = json!([]);
        service.update_sources(&snapshot);
        {
            let state = service.shared.state.lock().unwrap();
            assert!(!state.entries.contains_key(provider), "{provider}");
            assert!(!state.enabled.contains(provider), "{provider}");
            assert!(state.account_homes.is_empty());
        }
        snapshot["settings"][setting] = json!(["~/work"]);
        snapshot["providers"][0]["enabled"] = json!(false);
        service.update_sources(&snapshot);
        assert!(!service
            .shared
            .state
            .lock()
            .unwrap()
            .enabled
            .contains(provider));
        assert!(service
            .validate_account_homes(&json!(["relative"]))
            .is_err());
    }
}

#[test]
fn the_restart_copy_keeps_each_last_good_reading_with_its_time() {
    let directory = tempfile::tempdir().unwrap();
    let mut good = AccountReading::empty("second");
    good.quotas = vec![json!({"id":"second:5h","usedPercent":42,"resetAt":"2026-10-20T15:00:00Z"})];
    good.billing = vec![json!({"id":"second:balance","amount":"12.50"})];
    good.account = Some(json!({"id":"second:account","email":"a@example.com"}));
    good.notice = Some("Plan from the last sign-in".into());
    let mut entries = BTreeMap::new();
    entries.insert(
        "second",
        entry(good, Some("2026-10-20T10:00:00+00:00"), false),
    );
    // A provider that has only failed has nothing to keep.
    entries.insert("third", entry(AccountReading::empty("third"), None, false));
    restart_copy::save(
        directory.path(),
        &restart_copy::copy(&entries, &HashMap::new()),
    );

    let restored = restart_copy::load(directory.path(), &FAKE).readings;
    assert_eq!(restored.len(), 1);
    let saved = &restored[0];
    let reading = &saved.reading;
    assert_eq!(reading.provider, "second");
    assert_eq!(
        saved.checked_at, "2026-10-20T10:00:00+00:00",
        "a kept reading keeps the time it was read"
    );
    assert_eq!(reading.quotas[0]["usedPercent"], 42);
    assert_eq!(reading.billing[0]["amount"], "12.50");
    assert_eq!(reading.account.as_ref().unwrap()["id"], "second:account");
    assert_eq!(
        reading.notice.as_deref(),
        Some("Plan from the last sign-in")
    );
    assert!(
        restart_copy::load(directory.path(), &FAKE[..1])
            .readings
            .is_empty(),
        "providers this build does not read are left out"
    );

    std::fs::write(
        directory.path().join("last-account-readings.json"),
        "{\"version\":99}",
    )
    .unwrap();
    assert!(
        restart_copy::load(directory.path(), &FAKE)
            .readings
            .is_empty(),
        "a copy in another format restores nothing"
    );
}

#[test]
fn the_restart_copy_keeps_a_failed_reading_failed_on_restore() {
    let directory = tempfile::tempdir().unwrap();
    let data = directory.path().join("data");
    let mut reading = AccountReading::empty("second");
    reading.quotas = vec![json!({"id":"second:5h","usedPercent":100,"status":"normal"})];
    let mut failed = entry(reading, Some("2026-10-20T10:00:00+00:00"), false);
    failed.failed = true;
    failed.failure = Some(Unread::SignedOut("Sign in again".into()));
    failed.notice = Some("Sign in again".into());
    failed.failing_since = Some(1234);
    let copy = restart_copy::copy(&BTreeMap::from([("second", failed)]), &HashMap::new());
    assert_eq!(copy["providers"][0]["failure"], "signedOut");
    restart_copy::save(&data, &copy);

    let service = AccountService::with_readers(
        directory.path().join("home"),
        data.clone(),
        HashSet::new(),
        CollectionGate::default(),
        &FAKE,
    )
    .unwrap();
    let state = service.shared.state.lock().unwrap();
    let restored = &state.entries["second"];
    assert!(restored.failed);
    assert_eq!(
        restored.failure,
        Some(Unread::SignedOut("Sign in again".into()))
    );
    assert_eq!(restored.notice.as_deref(), Some("Sign in again"));
    assert_eq!(restored.failing_since, Some(1234));
    drop(state);
    service.stop();

    // Counter-example: an older restart copy without failure fields restores as non-failed.
    std::fs::write(
        data.join("last-account-readings.json"),
        json!({
            "version": 1,
            "providers": [{
                "provider": "second",
                "checkedAt": "2026-10-20T10:00:00+00:00",
                "quotas": [{"id": "second:5h", "usedPercent": 42, "status": "normal"}],
                "notice": "Kept notice"
            }]
        })
        .to_string(),
    )
    .unwrap();
    let legacy = restart_copy::load(&data, &FAKE).readings;
    assert_eq!(legacy.len(), 1);
    assert!(!legacy[0].failed);
    assert_eq!(legacy[0].failure, None);
    assert_eq!(legacy[0].failing_since, None);
    assert_eq!(legacy[0].notice.as_deref(), Some("Kept notice"));
}

#[test]
fn restored_accounts_keep_their_home_scope_and_removed_homes_do_not_return() {
    fn unread(_: &dyn agents::Host) -> Result<AccountReading, Unread> {
        panic!("the collection gate keeps this fixture read-only")
    }
    static CODEX: Provider = Provider::new("codex", unread);
    static CLAUDE: Provider = Provider::new("claude", unread);
    static ANTIGRAVITY: Provider = Provider::new("antigravity", unread);
    static READERS: [&Provider; 3] = [&CODEX, &CLAUDE, &ANTIGRAVITY];
    for (provider, setting) in [
        ("codex", "codexHomes"),
        ("claude", "claudeHomes"),
        ("antigravity", "antigravityCliSettings"),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let homes = HashMap::from([(provider.into(), vec![directory.path().join("work")])]);
        let entries = BTreeMap::from([(
            provider,
            entry(
                AccountReading::empty(provider),
                Some("2026-10-22T12:00:00Z"),
                false,
            ),
        )]);
        for (configured, retained) in [(json!(["~/work"]), true), (json!([]), false)] {
            restart_copy::save(directory.path(), &restart_copy::copy(&entries, &homes));
            let gate = CollectionGate::default();
            let pass = gate.lock();
            let service = AccountService::with_readers(
                directory.path().into(),
                directory.path().into(),
                HashSet::new(),
                Arc::clone(&gate),
                &READERS,
            )
            .unwrap();
            let mut snapshot = json!({
                "settings":{},
                "providers":[{"id":provider,"enabled":true,"detected":true}],
            });
            snapshot["settings"][setting] = configured;
            service.update_sources(&snapshot);
            assert_eq!(
                service
                    .shared
                    .state
                    .lock()
                    .unwrap()
                    .entries
                    .contains_key(provider),
                retained,
                "{provider} must use the restored account's selected source scope",
            );
            service.stop();
            drop(pass);
        }
    }
}

#[test]
fn a_restored_reading_is_due_at_once_and_a_fresh_one_waits() {
    let state = control();
    let restored = entry(
        AccountReading::empty("first"),
        Some("2026-10-20T10:00:00+00:00"),
        true,
    );
    assert_eq!(due_after(&FIRST, &restored, &state), Duration::ZERO);
    let fresh = entry(
        AccountReading::empty("first"),
        Some("2026-10-20T10:00:00+00:00"),
        false,
    );
    assert!(
        due_after(&FIRST, &fresh, &state) >= Duration::from_secs(60),
        "never sooner than 60 s after a reading"
    );
}

#[test]
fn readings_run_one_at_a_time_and_never_beside_a_local_pass() {
    let gate = CollectionGate::default();
    *GATE.lock().unwrap() = Some(Arc::clone(&gate));
    let enabled = ["first", "second", "third"].map(String::from).into();
    let directory = tempfile::tempdir().unwrap();
    // A local pass is in progress: no reading may start until it ends.
    let pass = gate.lock();
    let service = AccountService::with_readers(
        directory.path().into(),
        directory.path().into(),
        enabled,
        Arc::clone(&gate),
        &FAKE,
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        DONE.load(Ordering::SeqCst),
        0,
        "readings wait for the local pass"
    );
    drop(pass);
    let deadline = Instant::now() + Duration::from_secs(5);
    while DONE.load(Ordering::SeqCst) < 3 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    service.stop();
    assert_eq!(DONE.load(Ordering::SeqCst), 3);
    assert_eq!(MOST.load(Ordering::SeqCst), 1, "never two readings at once");
}

fn reset_later(provider: &'static str) -> Entry {
    let mut reading = AccountReading::empty(provider);
    let reset = (chrono::Utc::now() + chrono::Duration::hours(3)).to_rfc3339();
    reading.quotas = vec![json!({"id":"w","usedPercent":10,"resetAt":reset})];
    let mut entry = entry(reading, Some("2026-10-21T08:00:00+00:00"), false);
    // The last reading ran ten minutes ago.
    entry.attempted -= Duration::from_secs(600);
    entry.attempted_ms -= 600_000;
    entry
}

/// A provider whose last reading ran `ago` seconds ago.
fn read_ago(provider: &'static str, ago: u64) -> Entry {
    let mut entry = entry(
        AccountReading::empty(provider),
        Some("2026-11-20T08:00:00+00:00"),
        false,
    );
    entry.attempted -= Duration::from_secs(ago);
    entry.attempted_ms -= ago as i64 * 1000;
    entry
}

#[test]
fn every_provider_is_read_on_the_interval_whether_or_not_it_is_used_here() {
    let mut state = control();
    // Whether used here or also on other devices, and with a reset hours
    // away, an idle provider is read again after 180 s.
    for provider in [
        "claude",
        "codex",
        "cursor",
        "grok-bot",
        "copilot",
        "antigravity",
        "devin",
        "kimi",
        "minimax",
    ] {
        assert_eq!(
            due_after(facts(provider), &reset_later(provider), &state),
            Duration::ZERO,
            "{provider}: ten minutes since the last reading"
        );
        let quiet = due_after(facts(provider), &read_ago(provider, 90), &state);
        assert!(
            quiet > Duration::from_secs(85) && quiet <= Duration::from_secs(90),
            "{provider}: every 180 s, {quiet:?}"
        );
    }
    // A session that is quiet but not done changes nothing; a turn running
    // reads every 120 s.
    state.running.insert("codex".into());
    let running = due_after(facts("codex"), &read_ago("codex", 90), &state);
    assert!(
        running > Duration::from_secs(25) && running <= Duration::from_secs(30),
        "{running:?}"
    );
}

#[test]
fn a_turn_that_ended_is_read_once_its_sources_have_settled() {
    let mut state = control();
    let now = chrono::Utc::now().timestamp_millis();
    let mut codex = read_ago("codex", 90);
    // A Codex turn that ended now is read 5 s later, also for a provider
    // other devices spend and while another of its sessions still runs.
    state.finished.insert("codex".into(), now);
    let settled = due_after(facts("codex"), &codex, &state);
    assert!(
        settled > Duration::from_secs(4) && settled <= Duration::from_secs(5),
        "{settled:?}"
    );
    state.running.insert("codex".into());
    let beside = due_after(facts("codex"), &codex, &state);
    assert!(
        beside > Duration::from_secs(4) && beside <= Duration::from_secs(5),
        "{beside:?}"
    );
    state.running.clear();
    // The spread adds up to 10 s, so readings one turn's end makes due are
    // not asked back to back.
    codex.spread = 60;
    let staggered = due_after(facts("codex"), &codex, &state);
    assert!(
        staggered > Duration::from_secs(14) && staggered <= Duration::from_secs(15),
        "{staggered:?}"
    );
    codex.spread = 0;
    // A turn that ends meanwhile puts the reading off again: the two are
    // read once, after the second.
    state.finished.insert("codex".into(), now + 4_000);
    let again = due_after(facts("codex"), &codex, &state);
    assert!(
        again > Duration::from_secs(8) && again <= Duration::from_secs(9),
        "{again:?}"
    );
    // Turns that keep ending wait no longer than the interval.
    state.finished.insert("codex".into(), now + 600_000);
    let capped = due_after(facts("codex"), &codex, &state);
    assert!(
        capped > Duration::from_secs(85) && capped <= Duration::from_secs(90),
        "{capped:?}"
    );
    // A turn that ended before the last reading is not read again.
    state
        .finished
        .insert("codex".into(), codex.attempted_ms - 1);
    assert!(due_after(facts("codex"), &codex, &state) > Duration::from_secs(85));
    // No reading follows another within 60 s.
    let recent = read_ago("codex", 20);
    state.finished.insert("codex".into(), now);
    let spaced = due_after(facts("codex"), &recent, &state);
    assert!(
        spaced > Duration::from_secs(35) && spaced <= Duration::from_secs(40),
        "{spaced:?}"
    );
    // An open agent's turn is the coding plans' work.
    state.finished.insert("opencode".into(), now);
    let glm = due_after(facts("glm"), &read_ago("glm", 90), &state);
    assert!(
        glm > Duration::from_secs(4) && glm <= Duration::from_secs(5),
        "{glm:?}"
    );
}

#[test]
fn a_deepseek_key_in_another_client_reads_the_balance_with_that_clients_work() {
    let mut state = control();
    let mut deepseek = entry(
        AccountReading::empty("deepseek"),
        Some("2026-11-18T08:00:00+00:00"),
        false,
    );
    // The last reading ran 90 s ago.
    deepseek.attempted -= Duration::from_secs(90);
    deepseek.attempted_ms -= 90_000;
    let quiet = due_after(facts("deepseek"), &deepseek, &state);
    assert!(
        quiet > Duration::from_secs(85) && quiet <= Duration::from_secs(90),
        "quiet: every 180 s"
    );
    state.running.insert("claude".into());
    let running = due_after(facts("deepseek"), &deepseek, &state);
    assert!(
        running > Duration::from_secs(25) && running <= Duration::from_secs(30),
        "a Claude Code turn running: every 120 s"
    );
    state.running.clear();
    state
        .finished
        .insert("pi".into(), chrono::Utc::now().timestamp_millis());
    let settled = due_after(facts("deepseek"), &deepseek, &state);
    assert!(
        settled > Duration::from_secs(4) && settled <= Duration::from_secs(5),
        "a Pi turn ended, with no spread: 5 s later, {settled:?}"
    );
    // The spread puts the reading after a turn's end off by up to 15 s.
    deepseek.spread = 60;
    let staggered = due_after(facts("deepseek"), &deepseek, &state);
    assert!(
        staggered > Duration::from_secs(14) && staggered <= Duration::from_secs(15),
        "{staggered:?}"
    );
}

#[test]
fn a_missed_answer_keeps_a_fresh_reading_as_it_was_and_backs_off() {
    let mut reading = AccountReading::empty("claude");
    reading.quotas = vec![json!({"id":"w","usedPercent":10})];
    let checked = chrono::Utc::now().to_rfc3339();
    let mut entry = entry(reading, Some(&checked), false);
    let now = Instant::now();
    let now_ms = chrono::Utc::now().timestamp_millis();
    failed_reading(&mut entry, None, Unread::transient("offline"), now, now_ms);
    assert!(!entry.failed, "within the grace nothing changes on screen");
    assert_eq!(entry.notice, None);
    assert_eq!(entry.failures, 1);
    let state = control();
    let first = due_after(facts("claude"), &entry, &state);
    assert!(first > Duration::from_secs(55) && first <= Duration::from_secs(60));
    failed_reading(&mut entry, None, Unread::transient("offline"), now, now_ms);
    failed_reading(&mut entry, None, Unread::transient("offline"), now, now_ms);
    let third = due_after(facts("claude"), &entry, &state);
    assert!(third > Duration::from_secs(235) && third <= Duration::from_secs(240));
    for _ in 0..10 {
        failed_reading(&mut entry, None, Unread::transient("offline"), now, now_ms);
    }
    assert!(due_after(facts("claude"), &entry, &state) <= MOST_BACKOFF);
    // A refresh the user asks for tries again at once, past the spacing.
    let mut asked = control();
    asked.force.insert("claude".into());
    assert!(due_after(facts("claude"), &entry, &asked) <= Duration::from_secs(60));
}

#[test]
fn a_failure_that_passes_by_itself_waits_no_longer_than_five_minutes() {
    let now = Instant::now();
    let now_ms = chrono::Utc::now().timestamp_millis();
    let mut passing = entry(AccountReading::empty("antigravity"), None, false);
    for _ in 0..13 {
        failed_reading(
            &mut passing,
            None,
            Unread::transient("no service yet"),
            now,
            now_ms,
        );
    }
    assert_eq!(
        passing.failure.as_ref().map(Unread::kind),
        Some("transient"),
        "and it is not shown as one that stays"
    );
    let wait = due_after(facts("antigravity"), &passing, &control());
    assert!(
        wait > Duration::from_secs(60) && wait <= MOST_TRANSIENT_BACKOFF,
        "{wait:?}"
    );
    // One that stays backs off as far as before.
    let mut refused = entry(AccountReading::empty("antigravity"), None, false);
    for _ in 0..13 {
        failed_reading(
            &mut refused,
            None,
            Unread::Failed("the service refused the token".into()),
            now,
            now_ms,
        );
    }
    assert!(
        due_after(facts("antigravity"), &refused, &control()) > MOST_TRANSIENT_BACKOFF,
        "a failure that stays waits longer than five minutes"
    );
}

#[test]
fn an_old_reading_or_a_sign_out_shows_the_failure_at_once() {
    let now = Instant::now();
    let now_ms = chrono::Utc::now().timestamp_millis();
    let old = (chrono::Utc::now() - chrono::Duration::minutes(11)).to_rfc3339();
    let mut stale = entry(AccountReading::empty("claude"), Some(&old), false);
    failed_reading(&mut stale, None, Unread::transient("offline"), now, now_ms);
    assert!(stale.failed);
    assert_eq!(stale.failure.as_ref().map(Unread::kind), Some("transient"));
    assert_eq!(stale.notice.as_deref(), Some("offline"));

    let fresh = chrono::Utc::now().to_rfc3339();
    let mut signed_out = entry(AccountReading::empty("claude"), Some(&fresh), false);
    failed_reading(
        &mut signed_out,
        None,
        Unread::SignedOut("sign in again".into()),
        now,
        now_ms,
    );
    assert!(signed_out.failed, "the agent's own state is not hidden");
    assert_eq!(
        signed_out.failure.as_ref().map(Unread::kind),
        Some("signedOut")
    );
    assert_eq!(signed_out.failing_since, Some(now_ms));
}

#[test]
fn antigravity_usage_is_a_fallback_even_after_failure_and_restart() {
    let provider = facts("antigravity");
    let attempted = (Instant::now(), chrono::Utc::now().timestamp_millis());
    let mut entries = BTreeMap::new();
    let mut native = AccountReading::empty(provider.id);
    native.account = Some(json!({"id":"one","readFrom":{"id":"languageServer"}}));
    native
        .additional_accounts
        .push(json!({"id":"two","readFrom":{"id":"languageServer"}}));
    for id in ["one", "two"] {
        native
            .quotas
            .push(json!({"id":format!("{id}:weekly"),"accountId":id,
            "readFrom":{"id":"languageServer"},"usedPercent":11}));
    }
    let fallback = || {
        let mut cli = AccountReading::empty(provider.id);
        cli.account = Some(json!({"id":"cli","identity":"local-home","readFrom":{"id":"usage"}}));
        cli.quotas.push(
            json!({"id":"cli:weekly","accountId":"cli","readFrom":{"id":"usage"},"usedPercent":11}),
        );
        cli.failure = Some(Unread::Failed("offline".into()));
        cli.tried.push(json!({"id":"usage","state":"unread"}));
        cli
    };
    let cli = fallback();
    settle(&mut entries, provider, None, Ok(native), attempted, 0);
    settle(&mut entries, provider, None, Ok(fallback()), attempted, 0);
    let kept = &entries[provider.id].reading;
    assert_eq!(kept.quotas.len(), 2);
    assert_eq!(kept.additional_accounts.len(), 1);
    assert_eq!(kept.tried, cli.tried);

    // The restart copy written by older versions already contains both.
    let mut copy = restart_copy::copy(&entries, &HashMap::new());
    let saved = &mut copy["providers"][0];
    saved["additionalAccounts"]
        .as_array_mut()
        .unwrap()
        .push(cli.account.clone().unwrap());
    saved["quotas"]
        .as_array_mut()
        .unwrap()
        .push(cli.quotas[0].clone());
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    crate::os::private_directory(&data).unwrap();
    std::fs::write(data.join("last-account-readings.json"), copy.to_string()).unwrap();
    static READERS: Providers = &[&agents::antigravity::account::PROVIDER];
    let restored = restart_copy::load(&data, READERS);
    let kept = &restored.readings[0].reading;
    assert_eq!(kept.quotas.len(), 2);
    assert_eq!(kept.additional_accounts.len(), 1);

    entries.clear();
    settle(&mut entries, provider, None, Ok(cli), attempted, 0);
    assert_eq!(entries[provider.id].reading.quotas.len(), 1);
}

#[test]
fn a_failed_reading_brings_the_agents_own_record_where_it_is_newer() {
    let facts = &agents::claude::account::PROVIDER;
    let now = chrono::Utc::now();
    let ago = |minutes: i64| (now - chrono::Duration::minutes(minutes)).to_rfc3339();
    // The windows the agent recorded `minutes` ago, brought by a failure.
    let record = |minutes: i64, used: u64, failure: Unread| {
        let mut record = AccountReading::empty("claude");
        record.account = Some(json!({"id":"acct","label":"me","checkedAt":ago(minutes)}));
        record.quotas = vec![
            json!({"id":"acct:claude-session","usedPercent":used,"accountId":"acct","observedAt":ago(minutes)}),
            json!({"id":"acct:claude-weekly-fable","usedPercent":3,"accountId":"acct","observedAt":ago(minutes)}),
        ];
        record.failure = Some(failure);
        Ok(record)
    };
    let attempted = (Instant::now(), now.timestamp_millis());

    // Nothing read yet: the record shows, with the failure as it is.
    let mut entries = BTreeMap::new();
    let signed_out = || Unread::SignedOut("sign in again".into());
    settle(
        &mut entries,
        facts,
        None,
        record(120, 30, signed_out()),
        attempted,
        0,
    );
    let kept = &entries["claude"];
    assert!(kept.failed);
    assert_eq!(kept.failure.as_ref().map(Unread::kind), Some("signedOut"));
    assert_eq!(kept.notice.as_deref(), Some("sign in again"));
    assert_eq!(kept.checked_at, None, "no good reading yet");
    assert_eq!(kept.reading.quotas.len(), 2);
    assert_eq!(
        kept.reading.account.as_ref().unwrap()["checkedAt"],
        ago(120)
    );

    // An older record leaves the last good reading as it was.
    let mut good = AccountReading::empty("claude");
    good.account = Some(json!({"id":"acct","label":"me"}));
    good.quotas = vec![json!({"id":"acct:claude-session","usedPercent":40,"accountId":"acct"})];
    let mut entries = BTreeMap::from([("claude", entry(good, Some(&ago(2)), false))]);
    settle(
        &mut entries,
        facts,
        None,
        record(3, 35, signed_out()),
        attempted,
        0,
    );
    let kept = &entries["claude"];
    assert_eq!(kept.reading.quotas[0]["usedPercent"], 40);
    assert!(kept.reading.quotas[0]["observedAt"].is_null());
    assert!(kept.reading.account.as_ref().unwrap()["checkedAt"].is_null());
    assert_eq!(
        kept.reading.quotas[1]["id"], "acct:claude-weekly-fable",
        "a window it does not show is added"
    );
    assert!(kept.failed, "a sign-out shows at once");

    // A newer one takes its place; a failure that passes still changes
    // nothing else within the grace.
    let mut good = AccountReading::empty("claude");
    good.account = Some(json!({"id":"acct","label":"me"}));
    good.quotas = vec![json!({"id":"acct:claude-session","usedPercent":40,"accountId":"acct"})];
    let mut entries = BTreeMap::from([("claude", entry(good, Some(&ago(2)), false))]);
    settle(
        &mut entries,
        facts,
        None,
        record(1, 45, Unread::transient("busy")),
        attempted,
        0,
    );
    let kept = &entries["claude"];
    assert_eq!(kept.reading.quotas[0]["usedPercent"], 45);
    assert_eq!(kept.reading.quotas[0]["observedAt"], ago(1));
    assert_eq!(kept.reading.account.as_ref().unwrap()["checkedAt"], ago(1));
    assert!(!kept.failed);
    assert_eq!(kept.failures, 1, "and the next try backs off");
}

#[test]
fn a_service_that_asks_to_wait_is_not_asked_sooner() {
    let fresh = chrono::Utc::now().to_rfc3339();
    let mut limited = entry(AccountReading::empty("codex"), Some(&fresh), false);
    failed_reading(
        &mut limited,
        None,
        Unread::Transient {
            reason: "busy".into(),
            retry_after: Some(Duration::from_secs(1800)),
        },
        Instant::now(),
        chrono::Utc::now().timestamp_millis(),
    );
    let mut state = control();
    state.force.insert("codex".into());
    assert!(due_after(facts("codex"), &limited, &state) > Duration::from_secs(1790));
}

#[test]
fn readings_run_in_opens_source_order() {
    let order = agents::ACCOUNTS
        .iter()
        .map(|facts| facts.id)
        .collect::<Vec<_>>();
    assert_eq!(&order[..3], ["claude", "codex", "deepseek"]);
}

#[test]
fn a_claude_window_left_out_keeps_its_last_reading_while_the_account_stays() {
    let row = |id: &str, used: u64, account: &str| json!({"id":id,"usedPercent":used,"accountId":account});
    let mut before = AccountReading::empty("claude");
    before.account = Some(json!({"id":"acct-a"}));
    before.quotas = vec![
        row("a:claude-session", 10, "acct-a"),
        row("a:claude-weekly-opus", 40, "acct-a"),
    ];
    let previous = entry(before, Some("2026-10-21T08:00:00+00:00"), false);
    let now = date_ms("2026-10-21T09:00:00+00:00").unwrap();

    let mut next = AccountReading::empty("claude");
    next.account = Some(json!({"id":"acct-a"}));
    next.quotas = vec![row("a:claude-session", 12, "acct-a")];
    retain_windows(Some(&previous), &mut next, now);
    assert_eq!(next.quotas.len(), 2);
    assert_eq!(
        next.quotas[0]["usedPercent"], 12,
        "a reported window takes its new reading"
    );
    assert_eq!(
        next.quotas[1]["usedPercent"], 40,
        "a window left out keeps its last one"
    );
    assert_eq!(
        next.quotas[1]["observedAt"], "2026-10-21T08:00:00+00:00",
        "and the time it was read"
    );

    let mut other = AccountReading::empty("claude");
    other.account = Some(json!({"id":"acct-b"}));
    other.quotas = vec![row("b:claude-session", 1, "acct-b")];
    retain_windows(Some(&previous), &mut other, now);
    assert_eq!(
        other.quotas.len(),
        1,
        "another account's windows are not kept"
    );

    // An account read from another Claude folder keeps its windows too.
    let mut both = AccountReading::empty("claude");
    both.account = Some(json!({"id":"acct-b"}));
    both.additional_accounts = vec![json!({"id":"acct-a"})];
    both.quotas = vec![
        row("b:claude-session", 1, "acct-b"),
        row("a:claude-session", 12, "acct-a"),
    ];
    retain_windows(Some(&previous), &mut both, now);
    assert_eq!(both.quotas.len(), 3);
    assert_eq!(both.quotas[2]["id"], "a:claude-weekly-opus");

    let mut late = AccountReading::empty("claude");
    late.account = Some(json!({"id":"acct-a"}));
    retain_windows(Some(&previous), &mut late, now + 31 * 86_400_000);
    assert!(
        late.quotas.is_empty(),
        "a window unseen for 30 days retires"
    );

    // Only a provider that reports the windows in use keeps the others;
    // Codex reports its whole inventory.
    assert!(agents::claude::account::PROVIDER.keeps_unreported_windows);
    assert!(!agents::codex::account::PROVIDER.keeps_unreported_windows);
}

#[test]
fn naming_an_agents_quota_reading_full_keeps_its_reading_as_before() {
    let directory = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        directory.path().join("home"),
        directory.path().join("data"),
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    let mut snapshot = json!({
        "settings": {"quotaReading": {"claude": "full"}},
        "providers": [{"id": "claude", "enabled": true, "detected": true}],
        "sessions": [],
    });
    let kept = |service: &AccountService| {
        let state = service.shared.state.lock().unwrap();
        state.entries.contains_key("claude") && !state.force.contains("claude")
    };
    service
        .shared
        .state
        .lock()
        .unwrap()
        .entries
        .insert("claude", entry(AccountReading::empty("claude"), None, true));
    // As at launch: the saved `full` is what was read before, not a change.
    service.update_sources(&snapshot);
    assert!(kept(&service), "a restored reading stays and is not forced");
    snapshot["settings"]["quotaReading"] = json!({});
    service.update_sources(&snapshot);
    assert!(kept(&service), "full named or not is the same level");
    snapshot["settings"]["quotaReading"] = json!({"claude": "off"});
    service.update_sources(&snapshot);
    let state = service.shared.state.lock().unwrap();
    assert!(!state.entries.contains_key("claude") && state.force.contains("claude"));
}

static OFF_READS: AtomicUsize = AtomicUsize::new(0);
fn counted(_: &dyn agents::Host) -> Result<AccountReading, Unread> {
    OFF_READS.fetch_add(1, Ordering::SeqCst);
    Ok(AccountReading::empty("claude"))
}
static COUNTED: Provider = Provider::new("claude", counted);
static COUNTED_ONLY: [&Provider; 1] = [&COUNTED];

#[test]
fn an_agent_whose_quota_reading_is_off_is_not_read_and_says_so() {
    let directory = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        directory.path().join("home"),
        directory.path().join("data"),
        HashSet::new(),
        CollectionGate::default(),
        &COUNTED_ONLY,
    )
    .unwrap();
    service.update_sources(&json!({
        "settings": {"quotaReading": {"claude": "off"}},
        "providers": [{"id": "claude", "enabled": true, "detected": true}],
        "sessions": [],
    }));
    let deadline = Instant::now() + Duration::from_secs(5);
    let notice = loop {
        let state = service.shared.state.lock().unwrap();
        if let Some(entry) = state.entries.get("claude") {
            break entry.reading.notice.clone();
        }
        drop(state);
        assert!(Instant::now() < deadline, "the off reading arrives");
        std::thread::sleep(Duration::from_millis(10));
    };
    service.stop();
    assert_eq!(notice, Some(agents::account::quota_reading::off_notice()));
    assert_eq!(OFF_READS.load(Ordering::SeqCst), 0, "the reader never ran");
}

#[test]
fn changing_pis_quota_reading_reads_codex_again() {
    let directory = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        directory.path().join("home"),
        directory.path().join("data"),
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    service
        .shared
        .state
        .lock()
        .unwrap()
        .entries
        .insert("codex", entry(AccountReading::empty("codex"), None, true));
    service.update_sources(&json!({
        "settings": {"quotaReading": {"pi": "off"}},
        "providers": [{"id": "codex", "enabled": true, "detected": true}],
        "sessions": [],
    }));
    let state = service.shared.state.lock().unwrap();
    assert!(!state.entries.contains_key("codex") && state.force.contains("codex"));
    assert!(!state.force.contains("pi"));
}

#[test]
fn grok_bot_consent_is_separate_and_rechecks_the_bot_in_both_directions() {
    use agents::account::Host;
    let directory = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        directory.path().join("home"),
        directory.path().join("data"),
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    let setting = agents::grok::account::CONSENT;
    assert!(!service.context.consented(setting));
    for enabled in [true, false] {
        service.shared.state.lock().unwrap().entries.insert(
            "grok-bot",
            entry(AccountReading::empty("grok-bot"), None, true),
        );
        service.update_sources(&json!({
            "settings": {(setting): enabled},
            "providers": [{"id":"grok-bot", "enabled":true, "detected":true}],
            "sessions": [],
        }));
        assert_eq!(service.context.consented(setting), enabled);
        assert!(!service.context.consented(agents::copilot::account::CONSENT));
        let mut state = service.shared.state.lock().unwrap();
        assert!(!state.entries.contains_key("grok-bot"));
        assert!(state.force.remove("grok-bot"));
    }
}

#[test]
fn changing_cursors_quota_reading_reads_cursor_and_grok_bot_again() {
    let directory = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        directory.path().join("home"),
        directory.path().join("data"),
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    for provider in ["cursor", "grok-bot", "codex"] {
        service
            .shared
            .state
            .lock()
            .unwrap()
            .entries
            .insert(provider, entry(AccountReading::empty(provider), None, true));
    }
    service.update_sources(&json!({
        "settings": {"quotaReading": {"cursor": "off"}},
        "providers": [{"id": "cursor", "enabled": true, "detected": true}],
        "sessions": [],
    }));
    let state = service.shared.state.lock().unwrap();
    for provider in ["cursor", "grok-bot"] {
        assert!(!state.entries.contains_key(provider), "{provider}");
        assert!(state.force.contains(provider), "{provider}");
    }
    assert!(state.entries.contains_key("codex") && !state.force.contains("codex"));
}

static OCCASIONS: Mutex<Vec<agents::account::Occasion>> = Mutex::new(Vec::new());

#[test]
fn only_a_refresh_the_person_asked_for_is_told_to_the_reader_as_one() {
    use agents::account::Occasion;
    fn noted(host: &dyn agents::Host) -> Result<AccountReading, Unread> {
        OCCASIONS.lock().unwrap().push(host.occasion());
        Ok(AccountReading::empty("claude"))
    }
    static NOTED: Provider = Provider::new("claude", noted);
    static READERS: [&Provider; 1] = [&NOTED];
    let directory = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        directory.path().join("home"),
        directory.path().join("data"),
        HashSet::from(["claude".to_owned()]),
        CollectionGate::default(),
        &READERS,
    )
    .unwrap();
    // The entry lands after the reader ran: each step waits for it, then
    // moves it back past the 60 s between readings.
    let ran = |count: usize| {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let mut state = service.shared.state.lock().unwrap();
            if OCCASIONS.lock().unwrap().len() == count {
                if let Some(entry) = state.entries.get_mut("claude") {
                    if entry.attempted.elapsed() < Duration::from_secs(60) {
                        entry.attempted -= Duration::from_secs(90);
                        return;
                    }
                }
            }
            drop(state);
            assert!(Instant::now() < deadline, "reading {count} arrives");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    ran(1);
    // A client's callback forces a reading, and nobody asked for it.
    service.account_changed("claude");
    ran(2);
    service.refresh(Some("antigravity"));
    assert!(service.projection().asking.is_empty());
    service.refresh(Some("claude"));
    ran(3);
    // The refresh is spent, also once a changed setting dropped the entry.
    service.shared.state.lock().unwrap().entries.clear();
    service.account_changed("claude");
    ran(4);
    service.stop();
    assert_eq!(
        *OCCASIONS.lock().unwrap(),
        [
            Occasion::Schedule,
            Occasion::Schedule,
            Occasion::Asked,
            Occasion::Schedule
        ]
    );
}

/// What the other route read goes at once, with a refresh asked for on it;
/// the same route again changes nothing, and nor does another agent.
#[test]
fn a_changed_route_drops_what_the_other_one_read() {
    use agents::antigravity::routes::{AGY, LANGUAGE_SERVER};
    fn read(_: &dyn agents::Host) -> Result<AccountReading, Unread> {
        Ok(AccountReading::empty("antigravity"))
    }
    static READER: Provider = Provider::new("antigravity", read);
    static READERS: [&Provider; 1] = [&READER];
    let directory = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        directory.path().join("home"),
        directory.path().join("data"),
        HashSet::from(["antigravity".to_owned()]),
        CollectionGate::default(),
        &READERS,
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while service.shared.state.lock().unwrap().entries.is_empty() {
        assert!(Instant::now() < deadline, "the first reading arrives");
        std::thread::sleep(Duration::from_millis(5));
    }
    // Stopped, so nothing reads again and what is dropped stays so.
    service.stop();
    let entry = || service.shared.state.lock().unwrap().entries.len();
    let taken = service
        .shared
        .state
        .lock()
        .unwrap()
        .entries
        .remove("antigravity");
    let mut kept = taken;
    for (routes, dropped) in [
        (vec![], false),
        (vec![&AGY], true),
        (vec![&AGY], false),
        (vec![&LANGUAGE_SERVER], true),
        (vec![], true),
    ] {
        {
            let mut state = service.shared.state.lock().unwrap();
            if let Some(entry) = kept.take() {
                state.entries.insert("antigravity", entry);
            }
            state.force.clear();
            state.asked.insert("antigravity".into());
        }
        let before = entry();
        service.update_routes(routes.clone());
        let mut state = service.shared.state.lock().unwrap();
        assert_eq!(state.force.contains("antigravity"), dropped, "{routes:?}");
        assert_eq!(!state.asked.contains("antigravity"), dropped, "{routes:?}");
        assert!(!dropped || state.entries.is_empty());
        assert!(dropped || state.entries.len() == before);
        kept = state.entries.remove("antigravity");
    }
}

#[path = "quota_sources_tests.rs"]
mod quota_sources;

#[test]
fn each_provider_reads_at_its_own_pace_and_a_refresh_is_not_held_back() {
    use agents::account::pace::{Every, Pace};
    let mut state = control();
    let fresh = entry(
        AccountReading::empty("codex"),
        Some("2026-12-09T03:00:00Z"),
        false,
    );
    // An hour: the step, no sooner.
    state.paces.insert(
        "codex".into(),
        Pace {
            every: Every::H1,
            spread: true,
        },
    );
    let hour = due_after(facts("codex"), &fresh, &state);
    assert!(hour > Duration::from_secs(3_595) && hour <= Duration::from_secs(3_600));
    // 15 s: a third of it apart, and the step.
    state.paces.insert(
        "codex".into(),
        Pace {
            every: Every::S15,
            spread: false,
        },
    );
    let quick = due_after(facts("codex"), &fresh, &state);
    assert!(quick > Duration::from_secs(14) && quick <= Duration::from_secs(15));
    // Only on refresh: no timer, and a turn's end reads nothing.
    state.paces.insert(
        "codex".into(),
        Pace {
            every: Every::Manual,
            spread: true,
        },
    );
    state
        .finished
        .insert("codex".into(), fresh.attempted_ms + 1);
    assert!(due_after(facts("codex"), &fresh, &state) > Duration::from_secs(86_400));
    let restored = entry(
        AccountReading::empty("codex"),
        Some("2026-12-09T03:00:00Z"),
        true,
    );
    assert!(due_after(facts("codex"), &restored, &state) > Duration::from_secs(86_400));
    // A refresh the person asked for reads at once, even just after a reading.
    state.force.insert("codex".into());
    state.asked.insert("codex".into());
    assert_eq!(due_after(facts("codex"), &fresh, &state), Duration::ZERO);
    // One a setting forced keeps the spacing.
    state.asked.clear();
    let forced = due_after(facts("codex"), &fresh, &state);
    assert!(forced > Duration::from_secs(59) && forced <= Duration::from_secs(60));
}

#[test]
fn rows_read_through_agy_usage_go_stale_by_their_own_pace() {
    use agents::account::pace::{Every, Pace, ANTIGRAVITY_USAGE};
    let directory = tempfile::tempdir().unwrap();
    let data = directory.path().join("data");
    let service = AccountService::with_readers(
        data.clone(),
        data,
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    let now = chrono::Utc::now();
    let ago = |minutes| (now - chrono::Duration::minutes(minutes)).to_rfc3339();
    let usage = json!({"id": "usage"});
    let quota = |at: String| json!({"id":"q","source":"antigravity_cli","observedAt":at,"usedPercent":20,"status":"normal","readFrom":usage});
    let status = |minutes| {
        let mut reading = AccountReading::empty("antigravity");
        reading.account = Some(
            json!({"id":"a","source":"antigravity_cli","checkedAt":ago(minutes),"readFrom":usage}),
        );
        reading.quotas = vec![quota(ago(minutes))];
        {
            let mut state = service.shared.state.lock().unwrap();
            state.enabled.insert("antigravity".into());
            state.entries.insert(
                "antigravity",
                entry(reading, Some(&now.to_rfc3339()), false),
            );
        }
        service.projection().quotas[0]["status"].clone()
    };
    // Five minutes and its spread, read six minutes ago: still fresh.
    service.shared.state.lock().unwrap().paces.insert(
        ANTIGRAVITY_USAGE.into(),
        Pace {
            every: Every::M5,
            spread: true,
        },
    );
    assert_eq!(status(6), "normal");
    assert_eq!(status(9), "stale");
    // Only on refresh: never by its age.
    service.shared.state.lock().unwrap().paces.clear();
    assert_eq!(status(60), "normal");
}

#[test]
fn a_refresh_asks_only_for_what_the_worker_reads() {
    let directory = tempfile::tempdir().unwrap();
    let data = directory.path().join("data");
    let service = AccountService::with_readers(
        data.clone(),
        data,
        HashSet::from(["pi".to_owned()]),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    service.refresh(None);
    assert!(service.projection().asking.is_empty());
}

#[test]
fn manual_gemini_waits_for_refresh_even_without_a_restart_copy() {
    let mut state = control();
    assert!(super::schedule::next_read(facts("gemini"), &state) > Duration::from_secs(86400));
    assert_eq!(
        super::schedule::next_read(facts("codex"), &state),
        Duration::ZERO
    );
    state.force.insert("gemini".into());
    assert_eq!(
        super::schedule::next_read(facts("gemini"), &state),
        Duration::ZERO
    );
}

#[test]
fn gemini_before_manual_refresh_is_not_perpetually_loading() {
    let dir = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        dir.path().join("home"),
        dir.path().join("data"),
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    service
        .shared
        .state
        .lock()
        .unwrap()
        .enabled
        .insert("gemini".into());
    assert_eq!(
        service.projection().providers["gemini"]["status"],
        "unavailable"
    );
    service.shared.state.lock().unwrap().asking = Some("gemini");
    assert_eq!(
        service.projection().providers["gemini"]["status"],
        "loading"
    );
}

#[test]
fn gemini_window_access_gates_scheduled_and_global_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let service = AccountService::with_readers(
        dir.path().join("home"),
        dir.path().join("data"),
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    let mut snapshot =
        json!({"providers":[{"id":"gemini","enabled":true,"detected":true}],"settings":{}});
    service.update_sources(&snapshot);
    assert!(!service
        .shared
        .state
        .lock()
        .unwrap()
        .enabled
        .contains("gemini"));
    snapshot["settings"][agents::gemini::WINDOW_ACCESS] = json!(true);
    service.update_sources(&snapshot);
    {
        let mut state = service.shared.state.lock().unwrap();
        assert!(state.enabled.contains("gemini"));
        state.force.insert("gemini".into());
        state.asked.insert("gemini".into());
    }
    snapshot["settings"][agents::gemini::WINDOW_ACCESS] = json!(false);
    service.update_sources(&snapshot);
    let state = service.shared.state.lock().unwrap();
    assert!(!state.enabled.contains("gemini"));
    assert!(!state.force.contains("gemini"));
    assert!(!state.asked.contains("gemini"));
}

mod live_web {
    use super::*;

    const ID: &str = "workbuddy-intl";
    const SITE: &str = "www.workbuddy.ai";

    fn balance() -> AccountReading {
        let mut reading = AccountReading::empty(ID);
        reading.billing.push(json!({"vendor": ID, "amount": 12.34}));
        reading.account = Some(json!({"id": "fixture"}));
        reading
    }

    fn snapshot(enabled: bool, level: &str) -> Value {
        json!({
            "settings": {"quotaReading": {(ID): level}},
            "providers": [{"id": ID, "enabled": enabled, "detected": true}],
            "sessions": []
        })
    }

    #[test]
    fn fresh_install_offers_international_sign_in_without_a_client() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = agent_hud_core::AgentHudCore::new(vec![], dir.path().join("app"));
        let service = AccountService::with_readers(
            dir.path().join("home"),
            dir.path().join("data"),
            HashSet::new(),
            CollectionGate::default(),
            &[],
        )
        .unwrap();
        let initial = core.request("request_snapshot", json!({})).unwrap();
        service.update_sources(&initial);
        assert!(service.web_sign_in_desk().site(ID, SITE).is_some());
        assert!(!service.projection().providers.contains_key("workbuddy"));
        let reader = agents::account_provider(ID).unwrap();
        let reading = (reader.read)(&service.context).unwrap();
        assert!(reading.account.is_none() && reading.billing.is_empty());
        service
            .shared
            .state
            .lock()
            .unwrap()
            .entries
            .insert(ID, entry(reading, None, false));
        core.set_account_projection(service.projection());
        let snapshot = core.request("request_snapshot", json!({})).unwrap();
        let row = snapshot["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == ID)
            .unwrap();
        assert_eq!(row["detected"], false);
        let site = &row["accountStatus"]["webSignIn"]["sites"][0];
        assert_eq!(site["host"], SITE);
        assert_eq!(site["signedIn"], false);
    }

    #[test]
    fn disabling_or_signing_out_invalidates_the_balance_and_open_windows() {
        let dir = tempfile::tempdir().unwrap();
        let service = AccountService::with_readers(
            dir.path().join("home"),
            dir.path().join("data"),
            HashSet::new(),
            CollectionGate::default(),
            &[],
        )
        .unwrap();
        let on = snapshot(true, "full");
        for change in [
            Some(snapshot(true, "off")),
            Some(snapshot(false, "full")),
            None,
        ] {
            service.update_sources(&on);
            let desk = service.web_sign_in_desk();
            let projection = service.projection();
            assert_eq!(
                projection.providers[ID]["webSignIn"]["sites"][0]["host"],
                SITE
            );
            assert!(desk.site(ID, SITE).is_some());
            assert!(desk.site(ID, "www.workbuddy.cn").is_none());
            service
                .shared
                .state
                .lock()
                .unwrap()
                .entries
                .insert(ID, entry(balance(), Some("2026-10-20T10:00:00Z"), false));
            assert_eq!(service.projection().billing.len(), 1);
            if let Some(change) = change {
                service.update_sources(&change);
                assert!(service.web_sign_in_desk().site(ID, SITE).is_none());
            } else {
                service
                    .web_sign_out(&json!({"provider": ID, "host": SITE}))
                    .unwrap();
            }
            assert!(service.projection().billing.is_empty());
            service.update_sources(&on);
            assert!(desk.site(ID, SITE).is_none());
            assert!(service.projection().billing.is_empty());
        }
        service.stop();
    }

    #[test]
    fn a_live_balance_never_survives_failure_or_a_restart_copy() {
        let mut entries = BTreeMap::new();
        for failure in [
            Unread::SignedOut("expired".into()),
            Unread::transient("offline"),
        ] {
            entries.insert(ID, entry(balance(), Some("2026-10-20T10:00:00Z"), false));
            let mut copy = restart_copy::copy(&entries, &HashMap::new());
            assert_eq!(copy["providers"], json!([]));
            // A copy written by a version that retained this provider.
            copy["providers"] = json!([{
                "provider": ID, "checkedAt": "2026-10-20T10:00:00Z", "billing": balance().billing
            }, {
                "provider": "workbuddy", "checkedAt": "2026-10-20T10:00:00Z"
            }]);
            let dir = tempfile::tempdir().unwrap();
            let data = dir.path().join("data");
            restart_copy::save(&data, &copy);
            let restored = restart_copy::load(&data, agents::ACCOUNTS).readings;
            assert_eq!(restored.len(), 1);
            assert_eq!(restored[0].reading.provider, "workbuddy");
            settle(
                &mut entries,
                facts(ID),
                None,
                Err(failure),
                (Instant::now(), 0),
                0,
            );
            assert!(entries[ID].reading.billing.is_empty());
            assert!(entries[ID].reading.account.is_none());
            assert!(entries[ID].failed);
        }
    }

    #[test]
    fn an_in_flight_read_cannot_republish_after_switching_off() {
        static STARTED: AtomicBool = AtomicBool::new(false);
        static RELEASE: AtomicBool = AtomicBool::new(false);
        fn delayed(_: &dyn agents::Host) -> Result<AccountReading, Unread> {
            STARTED.store(true, Ordering::Release);
            wait(&RELEASE);
            Ok(balance())
        }
        fn wait(flag: &AtomicBool) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !flag.load(Ordering::Acquire) {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        static READERS: [&Provider; 1] = [&READER];
        static READER: Provider = Provider {
            live_web_only: true,
            ..Provider::new(ID, delayed)
        };
        let dir = tempfile::tempdir().unwrap();
        let service = AccountService::with_readers(
            dir.path().join("home"),
            dir.path().join("data"),
            HashSet::new(),
            CollectionGate::default(),
            &READERS,
        )
        .unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        service.set_waker(Arc::new(move || {
            let _ = send.send(());
        }));
        service.update_sources(&snapshot(true, "full"));
        wait(&STARTED);
        service.update_sources(&snapshot(true, "off"));
        RELEASE.store(true, Ordering::Release);
        receive.recv_timeout(Duration::from_secs(5)).unwrap();
        let state = service.shared.state.lock().unwrap();
        assert!(state.entries[ID].reading.billing.is_empty());
        assert_eq!(
            state.entries[ID].reading.notice,
            Some(agents::account::quota_reading::off_notice())
        );
        drop(state);
        service.stop();
    }
}
#[test]
fn desktop_usage_reads_run_under_the_collection_gate() {
    fn collect(host: &dyn agents::Host) -> Result<AccountReading, Unread> {
        host.usage_page("test-page", "fixture", &|| false)
            .ok_or_else(|| Unread::transient("No page"))?;
        Ok(AccountReading::empty("test-page"))
    }
    static PAGES: [&Provider; 1] = [&PAGE];
    static PAGE: Provider = Provider::new("test-page", collect);
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("data");
    crate::os::private_directory(&data).unwrap();
    let gate = CollectionGate::default();
    let service = AccountService::with_readers(
        folder.path().join("home"),
        data,
        HashSet::new(),
        gate.clone(),
        &PAGES,
    )
    .unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    service.set_page_reader(move |id, script, _cancel| {
        assert_eq!((id, script), ("test-page", "fixture"));
        tx.send(gate.try_lock().is_none()).unwrap();
        Some(json!({}))
    });
    service
        .update_sources(&json!({"providers":[{"id":"test-page","enabled":true,"detected":true}]}));
    assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap());
}

#[test]
fn stopping_page_reading_clears_the_restart_copy() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    crate::os::private_directory(&data).unwrap();
    let service = AccountService::with_readers(
        dir.path().join("home"),
        data.clone(),
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap();
    let mut reading = AccountReading::empty("muse");
    reading.quotas.push(json!({"id":"weekly","usedPercent":0}));
    {
        let mut state = service.shared.state.lock().unwrap();
        state.entries.insert(
            "muse",
            entry(reading, Some(&chrono::Utc::now().to_rfc3339()), false),
        );
        state.enabled.insert("muse".into());
        state.force.insert("muse".into());
    }
    service.forget_page("muse");
    let state = service.shared.state.lock().unwrap();
    assert!(!state.enabled.contains("muse") && !state.force.contains("muse"));
    assert!(!state.entries.contains_key("muse"));
    let copy: Value =
        serde_json::from_slice(&std::fs::read(data.join("last-account-readings.json")).unwrap())
            .unwrap();
    assert!(copy["providers"].as_array().unwrap().is_empty());
}

#[test]
fn page_readings_need_their_own_consent_even_after_an_interrupted_shutdown() {
    let dir = tempfile::tempdir().unwrap();
    let data = &dir.path().join("data");
    crate::os::private_directory(data).unwrap();
    let checked = chrono::Utc::now().to_rfc3339();
    let entries = ["muse", "gemini-web", "codex"]
        .into_iter()
        .map(|id| {
            let mut reading = AccountReading::empty(id);
            reading.quotas.push(json!({"id":"weekly","usedPercent":42}));
            (id, entry(reading, Some(&checked), false))
        })
        .collect();
    restart_copy::save(data, &restart_copy::copy(&entries, &HashMap::new()));
    let restored = || {
        restart_copy::load(data, agents::ACCOUNTS)
            .readings
            .into_iter()
            .map(|entry| entry.reading.provider)
            .collect::<Vec<_>>()
    };
    assert_eq!(restored(), ["codex"]);
    for id in ["muse", "gemini-web"] {
        let supported = crate::os::OS == agents::Os::Windows;
        let change = |enable| crate::set_page_consent(data, id, enable);
        assert_eq!(change(true).is_ok(), supported);
        assert_eq!(change(true).is_ok(), supported);
        assert_eq!(restored().contains(&id), supported);
        assert_eq!(restored().len(), 1 + usize::from(supported));
        // Stop between deleting the marker and rewriting the old snapshot.
        assert_eq!(change(false).is_ok(), supported);
        assert_eq!(restored(), ["codex"]);
        std::fs::write(data.join(format!("{id}-usage.opt-in")), b"10").unwrap();
        assert!(change(true).is_err());
        assert_eq!(restored(), ["codex"]);
    }
    assert!(crate::set_page_consent(data, "codex", true).is_err());
}

#[test]
fn revocation_after_read_cannot_restore_a_page() {
    revoke_during_publication(false);
}

#[test]
fn revocation_before_save_cannot_restore_a_pending_snapshot() {
    revoke_during_publication(true);
}

fn revoke_during_publication(before_save: bool) {
    use std::sync::mpsc::channel;
    fn collect(_: &dyn agents::Host) -> Result<AccountReading, Unread> {
        let mut reading = AccountReading::empty("muse");
        reading.quotas.push(json!({"id":"weekly","usedPercent":42}));
        Ok(reading)
    }
    static PAGES: [&Provider; 1] = [&PAGE];
    static PAGE: Provider = Provider::new("muse", collect);
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    crate::os::private_directory(&data).unwrap();
    let gate = CollectionGate::default();
    let service = AccountService::with_readers(
        dir.path().join("home"),
        data.clone(),
        HashSet::new(),
        gate.clone(),
        &PAGES,
    )
    .unwrap();

    let timeout = Duration::from_secs(5);
    let (paused, ready) = channel();
    let (resume, wait) = channel();
    let wait = Mutex::new(wait);
    let (done, finished) = channel();
    service.set_waker(Arc::new(move || done.send(()).unwrap()));
    let hook = if before_save {
        &service.shared.before_save
    } else {
        &service.shared.before_publish
    };
    hook.get_or_init(|| {
        Arc::new(move || {
            paused.send(()).unwrap();
            wait.lock().unwrap().recv_timeout(timeout).unwrap();
        })
    });
    service.update_sources(&json!({"providers":[{"id":"muse","enabled":true,"detected":true}]}));
    ready.recv_timeout(timeout).unwrap();

    // Revoke immediately if the worker left a gap. Otherwise it must finish
    // publishing before the revocation can acquire the same gate as the host.
    if let Some(_turn) = gate.try_lock() {
        service.forget_page("muse");
        resume.send(()).unwrap();
    } else {
        resume.send(()).unwrap();
        let _turn = gate
            .try_lock_for(timeout)
            .expect("worker released the gate");
        service.forget_page("muse");
    }
    finished.recv_timeout(timeout).unwrap();
    let copy: Value =
        serde_json::from_slice(&std::fs::read(data.join("last-account-readings.json")).unwrap())
            .unwrap();
    assert_eq!(copy["providers"], json!([]));
    assert!(!service
        .shared
        .state
        .lock()
        .unwrap()
        .entries
        .contains_key("muse"));
}

#[test]
fn trae_cn_live_usage_reads_every_fifteen_to_twentyfour_seconds_then_returns_to_its_pace() {
    use agents::account::pace::pace as read_pace;
    let live = |records: Value| {
        let mut reading = AccountReading::empty("trae-cn");
        reading.session_records = records.as_array().cloned().unwrap_or_default();
        entry(reading, Some(&chrono::Utc::now().to_rfc3339()), false)
    };
    let running = || live(json!([{"state":"running","settling":false}]));
    let mut state = control();
    let item = running();
    state.entries.insert("trae-cn", running());
    let wait = due_after(facts("trae-cn"), &item, &state);
    assert!(
        wait <= Duration::from_secs(16) && wait >= Duration::from_secs(13),
        "a live running turn reads on the 15 s clock: {wait:?}"
    );

    // A finalized reading awaiting its post-settle re-check stays live too.
    let item = live(json!([{"state":"final","settling":true}]));
    state
        .entries
        .insert("trae-cn", live(json!([{"state":"final","settling":true}])));
    let wait = due_after(facts("trae-cn"), &item, &state);
    assert!(
        wait <= Duration::from_secs(16) && wait >= Duration::from_secs(13),
        "a settling turn reads on the 15 s clock: {wait:?}"
    );

    // Once settled and confirmed, the normal pace (its 2-minute running step
    // included) applies again.
    let settled = || live(json!([{"state":"final","settling":false}]));
    let item = settled();
    state.entries.insert("trae-cn", settled());
    let wait = due_after(facts("trae-cn"), &item, &state);
    assert!(wait >= Duration::from_secs(119), "settled: {wait:?}");

    // A hook-reported running turn uses the live clock before any reading.
    let item = settled();
    state.entries.insert("trae-cn", settled());
    state.running.insert("trae-cn".into());
    let wait = due_after(facts("trae-cn"), &item, &state);
    assert!(
        wait <= Duration::from_secs(16) && wait >= Duration::from_secs(13),
        "hook running: {wait:?}"
    );
    state.running.clear();

    // Spread still moves a live reading later, but only by at most 8 s.
    let mut item = running();
    item.spread = 60;
    state.entries.insert("trae-cn", running());
    let wait = due_after(facts("trae-cn"), &item, &state);
    assert!(
        wait <= Duration::from_secs(24) && wait >= Duration::from_secs(22),
        "bounded spread: {wait:?}"
    );

    // Refresh only keeps its manual clock even while a turn runs.
    state.paces.insert(
        "trae-cn".into(),
        read_pace(&json!({"trae-cn":{"every":"manual"}}), "trae-cn"),
    );
    let item = running();
    state.entries.insert("trae-cn", running());
    let wait = due_after(facts("trae-cn"), &item, &state);
    assert!(wait > Duration::from_secs(86_400), "manual: {wait:?}");
    state.paces.clear();

    // A failed reading keeps its retry backoff: the live clock does not
    // shorten it to 15 s.
    let mut item = running();
    item.failures = 1;
    item.failure = None;
    state.entries.insert("trae-cn", running());
    let wait = due_after(facts("trae-cn"), &item, &state);
    assert!(wait >= Duration::from_secs(59), "backoff: {wait:?}");
}
