use super::*;

fn window(account: &str, key: &str, seconds: Option<u64>, used: Option<f64>) -> Value {
    json!({
        "id": format!("{account}:{key}"),
        "accountId": account,
        "vendor": "claude",
        "windowKey": key,
        "name": key,
        "windowDurationSeconds": seconds,
        "usedPercent": used,
        "resetAt": format!("reset-{account}-{key}"),
    })
}

fn accounts() -> Vec<Value> {
    vec![
        json!({"id": "one", "label": "one@example.com"}),
        json!({"id": "two", "label": "two@example.com"}),
    ]
}

#[test]
fn the_setting_names_apart_or_merged_by_provider() {
    assert!(valid(&json!({})));
    assert!(valid(&json!({"claude": "merged", "codex": "apart"})));
    for refused in [
        json!([]),
        json!({"claude": true}),
        json!({"claude": "both"}),
        json!({"": "merged"}),
    ] {
        assert!(!valid(&refused), "{refused}");
    }
    let setting = json!({"claude": "merged", "codex": "apart"});
    assert!(merged(&setting, "claude"));
    assert!(!merged(&setting, "codex") && !merged(&setting, "cursor"));
}

/// Both HUDs use this example for layouts saved by legacy window id.
#[test]
fn the_hud_fixture_matches_the_account_engine() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../packages/protocol/test/merged-quotas.json"
    ))
    .unwrap();
    let apart = fixture["apart"].as_array().unwrap();
    let mut accounts: Vec<_> = apart
        .iter()
        .map(|row| json!({"id": row["accountId"], "label": row["account"]}))
        .collect();
    accounts.dedup();
    let (_, rows) = together("claude", &accounts, apart).unwrap();
    assert_eq!(rows, *fixture["merged"].as_array().unwrap());
}

/// Each kind of window once, with the figures of the account closest to its
/// limit, and each account's own under it.
#[test]
fn each_kind_of_window_takes_the_tightest_account() {
    let quotas = [
        window("one", "session", Some(18_000), Some(20.0)),
        window("one", "weekly", Some(604_800), Some(90.0)),
        window("two", "session", Some(18_000), Some(75.0)),
        window("two", "weekly", Some(604_800), Some(10.0)),
    ];
    let (account, windows) = together("claude", &accounts(), &quotas).unwrap();
    assert_eq!(
        account,
        json!({"id": "claude:merged", "provider": "claude", "label": null, "merged": true, "accounts": ["one", "two"]})
    );
    assert_eq!(windows.len(), 2);
    let session = &windows[0];
    assert_eq!(session["id"], "claude:merged:session:18000");
    assert_eq!(session["accountId"], "claude:merged");
    assert_eq!(session["merged"], true);
    assert_eq!(session["tightest"], "two");
    assert_eq!(session["usedPercent"], 75.0);
    assert_eq!(session["resetAt"], "reset-two-session");
    assert_eq!(
        session["parts"],
        json!([
            {"accountId": "two", "account": "two@example.com", "id": "two:session", "usedPercent": 75.0,
             "resetAt": "reset-two-session", "status": null, "readFrom": null,
             "windowKey": "session", "legacyWindowId": null},
            {"accountId": "one", "account": "one@example.com", "id": "one:session", "usedPercent": 20.0,
             "resetAt": "reset-one-session", "status": null, "readFrom": null,
             "windowKey": "session", "legacyWindowId": null},
        ])
    );
    assert_eq!(windows[1]["tightest"], "one");
    assert_eq!(windows[1]["usedPercent"], 90.0);
}

/// A 5-hour window never stands in for a weekly one, whatever they are
/// called; a window only one account has is its own; one with no share is
/// the loosest.
#[test]
fn windows_align_by_what_they_are_and_how_long() {
    let quotas = [
        window("one", "limit", Some(18_000), Some(50.0)),
        window("two", "limit", Some(604_800), Some(60.0)),
        window("two", "credits", None, None),
        window("one", "credits", None, Some(5.0)),
    ];
    let (_, windows) = together("codex", &accounts(), &quotas).unwrap();
    let ids: Vec<_> = windows.iter().map(|row| row["id"].clone()).collect();
    assert_eq!(
        ids,
        [
            "codex:merged:limit:18000",
            "codex:merged:limit:604800",
            "codex:merged:credits:-"
        ]
    );
    assert_eq!(windows[0]["parts"].as_array().unwrap().len(), 1);
    assert_eq!(windows[2]["tightest"], "one");
    assert_eq!(windows[2]["parts"][1]["usedPercent"], Value::Null);
}

#[test]
fn one_account_is_nothing_to_put_together() {
    let quotas = [
        window("one", "session", Some(18_000), Some(20.0)),
        window("one", "weekly", Some(604_800), Some(90.0)),
    ];
    assert!(together("claude", &accounts(), &quotas).is_none());
    assert!(together("claude", &accounts(), &[]).is_none());
}
