//! The way chosen for a provider's quota and its accounts shown as one
//! (`quotaSource`, `quotaAccounts`), from the settings to what the app shows.
use super::*;

fn service(directory: &tempfile::TempDir) -> AccountService {
    AccountService::with_readers(
        directory.path().join("home"),
        directory.path().join("data"),
        HashSet::new(),
        CollectionGate::default(),
        &[],
    )
    .unwrap()
}

fn snapshot(settings: Value) -> Value {
    json!({
        "settings": settings,
        "providers": [{"id": "claude", "enabled": true, "detected": true}],
        "sessions": [],
    })
}

/// Two Claude accounts, each with a session and a weekly window.
fn two_accounts() -> AccountReading {
    let window = |account: &str, key: &str, seconds: u64, used: f64| {
        json!({"id": format!("{account}:{key}"), "accountId": account, "vendor": "claude",
               "windowKey": key, "name": key, "windowDurationSeconds": seconds, "usedPercent": used})
    };
    let mut reading = AccountReading::empty("claude");
    reading.account = Some(json!({"id": "one", "provider": "claude", "label": "one@example.com"}));
    reading.additional_accounts =
        vec![json!({"id": "two", "provider": "claude", "label": "two@example.com"})];
    reading.quotas = vec![
        window("one", "claude-session", 18_000, 20.0),
        window("one", "claude-weekly", 604_800, 90.0),
        window("two", "claude-session", 18_000, 75.0),
        window("two", "claude-weekly", 604_800, 10.0),
    ];
    reading.tried =
        vec![json!({"id": "cli", "state": "read", "accounts": ["one@example.com"], "windows": 2})];
    reading
}

fn shown(service: &AccountService) {
    let mut state = service.shared.state.lock().unwrap();
    // As after the reading a change asked for.
    state.force.remove("claude");
    state.entries.insert(
        "claude",
        entry(two_accounts(), Some("2026-12-05T00:00:00Z"), false),
    );
}

/// A provider whose way changed is read again at once, what the other way
/// read dropped; the same choice again, or one it does not have, is none.
#[test]
fn choosing_a_way_drops_what_the_other_read_and_reads_again() {
    let directory = tempfile::tempdir().unwrap();
    let service = service(&directory);
    let kept = |service: &AccountService| {
        let state = service.shared.state.lock().unwrap();
        state.entries.contains_key("claude") && !state.force.contains("claude")
    };
    shown(&service);
    for own_order in [
        json!({}),
        json!({"quotaSource": {"claude": "auto"}}),
        json!({"quotaSource": {"claude": "nine"}}),
    ] {
        service.update_sources(&snapshot(own_order));
        assert!(kept(&service));
    }
    service.update_sources(&snapshot(json!({"quotaSource": {"claude": "desktop"}})));
    assert!(!kept(&service), "the reading in its own order is dropped");
    use agents::account::Host;
    assert_eq!(
        service.context.quota_source("claude").as_deref(),
        Some("desktop")
    );
    shown(&service);
    service.update_sources(&snapshot(json!({"quotaSource": {"claude": "desktop"}})));
    assert!(kept(&service), "the same choice changes nothing");
    service.update_sources(&snapshot(json!({})));
    assert!(!kept(&service));
    assert_eq!(service.context.quota_source("claude"), None);
}

/// Settings is shown the provider's ways, the choice and what the last
/// reading said of each; every window says what kind it is.
#[test]
fn the_app_is_shown_the_ways_and_each_windows_kind() {
    let directory = tempfile::tempdir().unwrap();
    let service = service(&directory);
    service.update_sources(&snapshot(
        json!({"quotaSource": {"claude": "cli"}, "quotaReading": {"claude": "official"}}),
    ));
    shown(&service);
    let projection = service.projection();
    let status = &projection.providers["claude"];
    assert_eq!(status["quotaAccounts"], "apart");
    let sources = &status["quotaSources"];
    assert_eq!(sources["choice"], "cli");
    assert_eq!(
        sources["choices"],
        json!(["auto", "cli", "desktop", "external-file"])
    );
    assert_eq!(sources["engineChoice"], "cli");
    assert_eq!(sources["engineChoices"], json!(["smart", "desktop", "cli"]));
    assert_eq!(sources["ways"][0]["engines"], json!(["cli"]));
    assert_eq!(sources["ways"][0]["state"], "read");
    assert_eq!(sources["ways"][0]["kind"], "clientAsks");
    assert_eq!(
        sources["ways"][1]["allowed"], false,
        "official leaves the desktop out"
    );
    assert!(sources["ways"][1]["state"].is_null());
    let kinds: Vec<_> = projection
        .quotas
        .iter()
        .map(|row| row["windowKind"].clone())
        .collect();
    assert_eq!(kinds, ["fiveHours", "week", "fiveHours", "week"]);
    assert_eq!(projection.accounts.len(), 2);
}

/// Selecting an external local source keeps the exclusive selection, drops the
/// previous account and asks only for a new reading on that source.
#[test]
fn external_claude_source_replaces_previous_account_and_is_not_an_engine() {
    let directory = tempfile::tempdir().unwrap();
    let service = service(&directory);
    shown(&service);
    service.update_sources(&snapshot(
        json!({"quotaSource": {"claude": "external-file"}, "quotaReading":{"claude":"off"}}),
    ));
    use agents::account::Host;
    assert_eq!(
        service.context.quota_source("claude").as_deref(),
        Some("external-file")
    );
    {
        let state = service.shared.state.lock().unwrap();
        assert!(!state.entries.contains_key("claude"));
        assert!(state.force.contains("claude"));
    }
    let facts = agents::account_provider("claude").unwrap();
    let status = agents::account::ways::status(
        facts,
        agents::account::QuotaReading::Off,
        Some("external-file"),
        &[],
    )
    .unwrap();
    assert_eq!(status["choice"], "external-file");
    assert_eq!(status["engineChoice"], "smart");
    let way = status["ways"]
        .as_array()
        .unwrap()
        .iter()
        .find(|way| way["id"] == "external-file")
        .unwrap();
    assert!(way["engines"].as_array().unwrap().is_empty());
    assert_eq!(way["allowed"], true);
}

/// Exercise the actual worker with preferences written by the same Core
/// request the UI uses; the legacy guard must not disable the new local source.
#[test]
fn external_quota_worker_reads_only_local_record_with_legacy_off_setting() {
    use agents::account::{ways, Host, Provider, Unread};
    use std::sync::atomic::{AtomicUsize, Ordering};
    static AUTH_READS: AtomicUsize = AtomicUsize::new(0);
    fn unexpected(_: &dyn Host) -> Result<AccountReading, Unread> {
        AUTH_READS.fetch_add(1, Ordering::SeqCst);
        Err(Unread::Failed("authenticated reader must not run".into()))
    }
    static CLI: ways::Way = ways::Way {
        id: "cli",
        kind: ways::Kind::ClientAsks,
        level: agents::account::QuotaReading::Official,
        client: Some("claude"),
        name: || "CLI sentinel".into(),
        read: unexpected,
        pool: None,
        engines: &[agents::brand::Kind::Cli],
    };
    static DESKTOP: ways::Way = ways::Way {
        id: "desktop",
        kind: ways::Kind::DesktopSignIn,
        level: agents::account::QuotaReading::Full,
        client: None,
        name: || "Desktop sentinel".into(),
        read: unexpected,
        pool: None,
        engines: &[agents::brand::Kind::Desktop],
    };
    let external = agents::account_provider("claude")
        .unwrap()
        .way("external-file")
        .unwrap();
    let facts = Box::leak(Box::new(Provider {
        ways: Box::leak(Box::new([&CLI, &DESKTOP, external])),
        // No public status page or actual authenticated ways in this test.
        ..Provider::new("claude", unexpected)
    }));
    let readers: &'static [&'static Provider] = Box::leak(Box::new([&*facts]));
    for has_record in [true, false] {
        let directory = tempfile::tempdir().unwrap();
        let data = directory.path().join("data");
        let mut core = agent_hud_core::AgentHudCore::new(vec![], data.clone());
        core.request(
            "set_setting",
            json!({
                "key":"quotaSource", "value":{"claude":"external-file"}
            }),
        )
        .unwrap();
        let stored: Value =
            serde_json::from_slice(&std::fs::read(data.join("settings.json")).unwrap()).unwrap();
        assert_eq!(stored["settings"]["quotaReading"]["claude"], "off");
        if has_record {
            let now = chrono::Utc::now();
            let record = json!({
                "version":1,"account_key":"a".repeat(64),"status":"ok",
                "observed_at":(now-chrono::Duration::seconds(5)).to_rfc3339(),
                "limits":{"five_hour":{"utilization":15.0,
                    "resets_at":(now+chrono::Duration::hours(2)).to_rfc3339()}}
            });
            std::fs::write(data.join("external-claude-quota.json"), record.to_string()).unwrap();
        }
        let service = AccountService::with_readers(
            directory.path().join("home"),
            data,
            HashSet::new(),
            CollectionGate::default(),
            readers,
        )
        .unwrap();
        service.update_sources(&snapshot(stored["settings"].clone()));
        let deadline = Instant::now() + Duration::from_secs(5);
        let (quotas, tried, failed) = loop {
            let state = service.shared.state.lock().unwrap();
            if let Some(entry) = state.entries.get("claude") {
                break (
                    entry.reading.quotas.clone(),
                    entry.reading.tried.clone(),
                    entry.failed,
                );
            }
            drop(state);
            assert!(Instant::now() < deadline, "local reading arrives");
            std::thread::sleep(Duration::from_millis(10));
        };
        service.stop();
        assert_eq!(quotas.len(), usize::from(has_record));
        assert_eq!(failed, !has_record);
        if has_record {
            assert_eq!(quotas[0]["usedPercent"], 15.0);
        }
        for id in ["cli", "desktop"] {
            assert!(tried
                .iter()
                .any(|row| row["id"] == id && row["state"] == "notAsked"));
        }
        assert_eq!(AUTH_READS.load(Ordering::SeqCst), 0);
    }
}

fn local_reading(account: &str, observed: &str, weekly: bool) -> AccountReading {
    let mut reading = AccountReading::empty("claude");
    let origin = json!({"id":"external-file"});
    reading.account = Some(json!({
        "id":account, "provider":"claude", "checkedAt":observed, "readFrom":origin
    }));
    let row = |key| {
        json!({
            "id":format!("{account}:{key}"), "accountId":account, "vendor":"claude",
            "windowKey":key, "usedPercent":25.0, "observedAt":observed,
            "resetAt":(chrono::Utc::now()+chrono::Duration::days(3)).to_rfc3339(),
            "readFrom":origin
        })
    };
    reading.quotas.push(row("claude-session"));
    if weekly {
        reading.quotas.push(row("claude-weekly"));
    }
    reading
}

#[test]
fn external_quota_never_survives_a_source_switch_in_the_restart_copy() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let observed = chrono::Utc::now().to_rfc3339();
    let local = local_reading("old", &observed, true);
    let other = AccountReading::empty("codex");
    let entries = BTreeMap::from([
        ("claude", entry(local, Some(&observed), false)),
        ("codex", entry(other, Some(&observed), false)),
    ]);
    let homes = HashMap::from([("codex".into(), vec![dir.path().join("work")])]);
    let mut copy = restart_copy::copy(&entries, &homes);
    assert_eq!(copy["providers"].as_array().unwrap().len(), 1);
    assert_eq!(copy["providers"][0]["provider"], "codex");

    // A crash may leave the old format on disk for more than one launch.
    // Exercise the real readers' inventory, without starting a worker.
    let saved = json!({"provider":"claude", "checkedAt":observed,
        "account":{"id":"old","readFrom":{"id":"external-file"}},
        "quotas":[{"accountId":"old","readFrom":{"id":"external-file"}}]});
    copy["providers"].as_array_mut().unwrap().push(saved);
    for field in ["account", "quotas"] {
        let mut older = copy.clone();
        older["providers"][1][field] = Value::Null;
        restart_copy::save(&data, &older);
        let restored = restart_copy::load(&data, agents::ACCOUNTS);
        assert_eq!(restored.account_homes, homes);
        assert_eq!(restored.readings.len(), 1);
        assert_eq!(restored.readings[0].reading.provider, "codex");
    }
    // An ordinary automatic reading can mention the local way in diagnostics.
    copy["providers"][1] = json!({"provider":"claude","checkedAt":observed,
        "account":{"id":"current","readFrom":{"id":"cli"}},
        "tried":[{"id":"external-file","state":"notAsked"}]});
    restart_copy::save(&data, &copy);
    let restored = restart_copy::load(&data, agents::ACCOUNTS);
    assert_eq!(restored.readings.len(), 2);
    assert_eq!(
        restored.readings[1].reading.account.as_ref().unwrap()["id"],
        "current"
    );
}

#[test]
fn external_quota_record_replaces_omitted_windows_and_previous_account_even_when_stale() {
    let facts = agents::account_provider("claude").unwrap();
    let mut entries = BTreeMap::new();
    let now = chrono::Utc::now();
    let observed = now.to_rfc3339();
    let mut put = |reading| {
        super::settle(
            &mut entries,
            facts,
            Some("external-file"),
            Ok(reading),
            (Instant::now(), now.timestamp_millis()),
            0,
        );
    };
    put(local_reading("a", &observed, true));
    put(local_reading("a", &observed, false));
    assert_eq!(entries["claude"].reading.quotas.len(), 1);
    let mut stale = local_reading(
        "b",
        &(now - chrono::Duration::minutes(16)).to_rfc3339(),
        false,
    );
    stale.failure = Some(agents::account::Unread::Failed("stale".into()));
    super::settle(
        &mut entries,
        facts,
        Some("external-file"),
        Ok(stale),
        (Instant::now(), now.timestamp_millis()),
        0,
    );
    let entry = &entries["claude"];
    assert!(entry.failed);
    assert_eq!(entry.reading.account.as_ref().unwrap()["id"], "b");
    assert!(entry.reading.additional_accounts.is_empty());
    assert_eq!(entry.reading.quotas.len(), 1);
    assert_eq!(entry.reading.quotas[0]["accountId"], "b");
}

#[test]
fn external_quota_projection_ages_out_even_if_not_refreshed() {
    let directory = tempfile::tempdir().unwrap();
    let service = service(&directory);
    service.update_sources(&snapshot(json!({
        "quotaSource":{"claude":"external-file"}, "quotaReading":{"claude":"off"}
    })));
    for (minutes, visible, stale) in [
        (5, true, false),
        (16, true, true),
        (31 * 24 * 60, false, true),
    ] {
        let observed = (chrono::Utc::now() - chrono::Duration::minutes(minutes)).to_rfc3339();
        let reading = local_reading("a", &observed, false);
        service
            .shared
            .state
            .lock()
            .unwrap()
            .entries
            .insert("claude", entry(reading, Some(&observed), false));
        let projection = service.projection();
        assert_eq!(!projection.quotas.is_empty(), visible);
        assert_eq!(!projection.accounts.is_empty(), visible);
        if visible {
            assert_eq!(projection.quotas[0]["status"] == "stale", stale);
            assert_eq!(projection.accounts[0]["stale"], stale);
        } else {
            assert_eq!(projection.providers["claude"]["status"], "unavailable");
        }
    }
}

#[test]
fn external_quota_deadlines_age_the_whole_record_without_another_read() {
    let directory = tempfile::tempdir().unwrap();
    let service = service(&directory);
    service.update_sources(&snapshot(json!({
        "quotaSource":{"claude":"external-file"},"quotaReading":{"claude":"off"},
        "quotaPace":{"claude":{"every":"manual"}}
    })));
    let initial = service.projection();
    assert_eq!(
        initial.providers["claude"]["quotaSources"]["choice"],
        "external-file"
    );
    let mut core = agent_hud_core::AgentHudCore::new(vec![], directory.path().join("data"));
    let now = chrono::Utc::now();
    let project = |age: i64, reset_in: i64| {
        let observed = (now - chrono::Duration::seconds(age)).to_rfc3339();
        let mut reading = local_reading("a", &observed, true);
        reading.quotas[0]["resetAt"] =
            json!((now + chrono::Duration::seconds(reset_in)).to_rfc3339());
        service
            .shared
            .state
            .lock()
            .unwrap()
            .entries
            .insert("claude", entry(reading, Some(&observed), false));
        service.projection()
    };
    let mut due = |projection| {
        core.set_account_projection(projection);
        core.next_pass_due()
            .map(|at| at.saturating_duration_since(Instant::now()))
    };
    // The earlier of the reset and the freshness deadline wins.
    let age = due(project(14 * 60, 300)).unwrap();
    assert!((45..=61).contains(&age.as_secs()), "{age:?}");
    let mut fresh = project(5 * 60, 120);
    let reset = due(fresh.clone()).unwrap();
    assert!((105..=121).contains(&reset.as_secs()), "{reset:?}");
    fresh.quotas[0]["resetAt"] = json!(now.to_rfc3339());
    assert_eq!(due(fresh), Some(Duration::ZERO));

    // Only the first window has reset. Both windows and the account age.
    let stale = project(5 * 60, -1);
    assert_eq!(stale.quotas.len(), 2);
    assert!(stale.quotas.iter().all(|row| row["status"] == "stale"));
    assert_eq!(stale.accounts[0]["stale"], true);
    assert!(stale.providers["claude"]["notice"].is_string());
    assert!(due(stale).unwrap() > Duration::from_secs(29 * 86_400));
    assert!(due(project(15 * 60, 300)).unwrap() > Duration::from_secs(29 * 86_400));
    let expired = project(30 * 86_400, -1);
    assert!(expired.quotas.is_empty() && expired.accounts.is_empty());
    assert_eq!(expired.providers["claude"]["status"], "unavailable");
    assert!(expired.providers["claude"]["notice"].is_string());
    assert_eq!(due(expired), None);
}

/// The external record belongs to the collector's data directory, not the
/// user's home. Separate collectors sharing a home cannot read one another's
/// record, and a missing record cannot fall back to the old home path.
#[test]
fn external_claude_source_is_scoped_to_the_data_directory() {
    let directory = tempfile::tempdir().unwrap();
    let home = directory.path().join("home");
    let data_a = directory.path().join("data-a");
    let data_b = directory.path().join("data-b");
    let record = |key: &str, used: f64| {
        let now = chrono::Utc::now();
        json!({
            "version": 1, "account_key": key.repeat(64), "status": "ok",
            "observed_at": (now - chrono::Duration::seconds(5)).to_rfc3339(),
            "limits": { "five_hour": {
                "utilization": used,
                "resets_at": (now + chrono::Duration::hours(2)).to_rfc3339()
            }}
        })
    };
    let write = |path: &std::path::Path, value: Value| {
        crate::os::private_directory(path.parent().unwrap()).unwrap();
        std::fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
    };
    write(
        &home.join(".agenthud/external-quota/claude.json"),
        record("c", 99.0),
    );
    let make_service = |data: &std::path::Path| {
        AccountService::with_readers(
            home.clone(),
            data.to_path_buf(),
            HashSet::new(),
            CollectionGate::default(),
            &[],
        )
        .unwrap()
    };
    let first = make_service(&data_a);
    let second = make_service(&data_b);
    let provider = agents::account_provider("claude").unwrap();
    let read = |service: &AccountService| {
        agents::account::ways::read_from(provider, &service.context, Some("external-file")).unwrap()
    };
    let path_a = data_a.join("external-claude-quota.json");
    let path_b = data_b.join("external-claude-quota.json");
    write(&path_a, record("a", 12.0));
    let only_a = read(&first);
    assert_eq!(only_a.quotas[0]["usedPercent"], 12.0);
    let missing_b = read(&second);
    assert!(missing_b.failure.is_some());
    assert!(missing_b.quotas.is_empty());
    write(&path_b, record("b", 34.0));
    let a = read(&first);
    let b = read(&second);
    assert_eq!(a.quotas[0]["usedPercent"], 12.0);
    assert_eq!(b.quotas[0]["usedPercent"], 34.0);
    assert_ne!(a.account.unwrap()["id"], b.account.unwrap()["id"]);
    for reading in [missing_b, read(&first), read(&second)] {
        for other in ["cli", "desktop"] {
            assert!(reading
                .tried
                .iter()
                .any(|row| row["id"] == other && row["state"] == "notAsked"));
        }
    }
}

/// Asked for as one: each kind of window once with the tightest account's
/// figures, a row for all the accounts first, and each account naming it.
#[test]
fn accounts_asked_for_as_one_show_the_tightest_of_each_window() {
    let directory = tempfile::tempdir().unwrap();
    let service = service(&directory);
    service.update_sources(&snapshot(json!({"quotaAccounts": {"claude": "merged"}})));
    shown(&service);
    let projection = service.projection();
    assert_eq!(projection.providers["claude"]["quotaAccounts"], "merged");
    let ids: Vec<_> = projection
        .accounts
        .iter()
        .map(|row| row["id"].clone())
        .collect();
    assert_eq!(ids, ["claude:merged", "one", "two"]);
    assert_eq!(projection.accounts[1]["mergedInto"], "claude:merged");
    assert_eq!(projection.quotas.len(), 2);
    let session = &projection.quotas[0];
    assert_eq!(session["id"], "claude:merged:claude-session:18000");
    assert_eq!(session["tightest"], "two");
    assert_eq!(session["usedPercent"], 75.0);
    assert_eq!(session["windowKind"], "fiveHours");
    assert_eq!(session["parts"].as_array().unwrap().len(), 2);
    assert_eq!(projection.quotas[1]["tightest"], "one");

    // Apart again: the accounts and their own windows, as read.
    service.update_sources(&snapshot(json!({})));
    let projection = service.projection();
    assert_eq!(projection.quotas.len(), 4);
    assert_eq!(projection.accounts.len(), 2);
    assert!(projection.accounts[0]["mergedInto"].is_null());
}

/// What each way came to is kept for a restart, and a failed reading by a
/// chosen way replaces it though it keeps the last windows.
#[test]
fn what_each_way_came_to_outlives_a_restart_and_a_failure() {
    let mut entries = BTreeMap::new();
    entries.insert(
        "claude",
        entry(
            two_accounts(),
            Some(&chrono::Utc::now().to_rfc3339()),
            false,
        ),
    );
    let copy = restart_copy::copy(&entries, &HashMap::new());
    assert_eq!(copy["providers"][0]["tried"][0]["id"], "cli");

    let mut failed = AccountReading::empty("claude");
    failed.tried = vec![
        json!({"id": "cli", "state": "unread", "reason": "No answer"}),
        json!({"id": "desktop", "state": "notAsked"}),
    ];
    failed.failure = Some(Unread::transient("No answer"));
    settle(
        &mut entries,
        facts("claude"),
        Some("cli"),
        Ok(failed),
        (Instant::now(), chrono::Utc::now().timestamp_millis()),
        0,
    );
    let entry = &entries["claude"];
    assert!(entry.failed);
    assert_eq!(entry.notice.as_deref(), Some("No answer"));
    assert_eq!(
        entry.reading.quotas.len(),
        4,
        "the last windows stay, stale"
    );
    assert_eq!(entry.reading.tried[0]["id"], "cli");
    assert_eq!(entry.reading.tried[1]["state"], "notAsked");
}

#[test]
fn a_failed_smart_refresh_updates_diagnostics_but_keeps_the_previous_windows() {
    let directory = tempfile::tempdir().unwrap();
    let service = service(&directory);
    let provider = facts("antigravity");
    let now = chrono::Utc::now();
    let mut previous = AccountReading::empty(provider.id);
    previous.account = Some(json!({"id":"desktop","label":"me@example.com"}));
    previous.quotas = vec![
        json!({"id":"desktop:gemini-5h","accountId":"desktop","usedPercent":18,"status":"normal"}),
    ];
    previous.tried = vec![json!({"id":"languageServer","state":"read","windows":1})];
    let mut missed = AccountReading::empty(provider.id);
    let error = Unread::transient("No service");
    agents::account::ways::unread(&mut missed, provider.way("languageServer").unwrap(), &error);
    missed.failure = Some(error);
    {
        let mut state = service.shared.state.lock().unwrap();
        state.enabled.insert(provider.id.into());
        state
            .entries
            .insert(provider.id, entry(previous, Some(&now.to_rfc3339()), false));
        settle(
            &mut state.entries,
            provider,
            None,
            Ok(missed),
            (Instant::now(), now.timestamp_millis()),
            0,
        );
    }
    let projection = service.projection();
    assert_eq!(projection.quotas[0]["usedPercent"], 18);
    let status = &projection.providers[provider.id];
    assert_eq!(status["checkedAt"], now.to_rfc3339());
    assert_eq!(status["transientNotice"], "No service");
    assert_eq!(status["status"], "ready");
    assert!(status["notice"].is_null());
    let server = status["quotaSources"]["ways"]
        .as_array()
        .unwrap()
        .iter()
        .find(|way| way["id"] == "languageServer")
        .unwrap();
    assert_eq!(server["state"], "unread");
    assert_eq!(server["reason"], "No service");
}
