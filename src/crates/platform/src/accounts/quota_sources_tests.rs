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
        json!({"quotaSource": {"claude": "external-file"}}),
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
        agents::account::QuotaReading::Full,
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
