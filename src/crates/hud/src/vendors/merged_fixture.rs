//! Claude's windows for two accounts, apart and as one, in the shape the
//! account engine gives them: the fields are those of a real reading put
//! together by agents `account::together` (its test
//! `accounts_shown_as_one_keep_their_window_keys_and_order` prints one), with
//! the hashes in the ids shortened. Claude's rows have no `windowKey` of
//! their own; a layout names them by `legacyWindowId`.
use serde_json::{json, Value};

pub const CODE: &str = "account:code";
pub const DESK: &str = "account:desk";

fn label(account: &str) -> &'static str {
    if account == CODE {
        "me@example.com"
    } else {
        "desk@example.com"
    }
}

fn own(account: &str, hash: &str, key: &str, used: f64) -> Value {
    json!({
        "id": format!("claude:{hash}:{key}"),
        "vendor": "claude",
        "name": if key == "claude-session" { "Current session" } else { "Weekly limit · All models" },
        "shortLabel": if key == "claude-session" { "5h" } else { "Weekly" },
        "usedPercent": used,
        "resetAt": null,
        "status": if used >= 90.0 { "critical" } else { "normal" },
        "account": label(account),
        "accountId": account,
        "legacyWindowId": format!("{account}/{key}"),
        "windowDurationSeconds": if key == "claude-session" { 18_000 } else { 604_800 },
        "allModels": true,
    })
}

/// The four rows while the accounts show apart: Claude Code's account's
/// session and week, then the desktop app's.
pub fn apart() -> Vec<Value> {
    vec![
        own(CODE, "code-hash", "claude-session", 12.0),
        own(CODE, "code-hash", "claude-weekly", 95.0),
        own(DESK, "desk-hash", "claude-session", 18.0),
        own(DESK, "desk-hash", "claude-weekly", 40.0),
    ]
}

/// The same as one: each window once, the tightest account's figures, each
/// account's own under it with the keys its row had.
pub fn merged() -> Vec<Value> {
    let rows = apart();
    ["claude-session", "claude-weekly"]
        .into_iter()
        .map(|key| {
            let mut parts: Vec<&Value> = rows
                .iter()
                .filter(|row| row["legacyWindowId"].as_str().unwrap().ends_with(key))
                .collect();
            parts.sort_by(|a, b| {
                b["usedPercent"]
                    .as_f64()
                    .unwrap()
                    .total_cmp(&a["usedPercent"].as_f64().unwrap())
            });
            let mut row = parts[0].clone();
            let seconds = row["windowDurationSeconds"].clone();
            row["tightest"] = row["accountId"].clone();
            row["id"] = json!(format!("claude:merged:{key}:{seconds}"));
            row["accountId"] = json!("claude:merged");
            row["legacyWindowId"] = json!(format!("claude:merged/{key}"));
            row["windowKey"] = json!(key);
            row["merged"] = json!(true);
            row["parts"] = parts
                .iter()
                .map(|part| {
                    json!({
                        "accountId": part["accountId"],
                        "account": part["account"],
                        "id": part["id"],
                        "windowKey": null,
                        "legacyWindowId": part["legacyWindowId"],
                        "usedPercent": part["usedPercent"],
                        "resetAt": part["resetAt"],
                        "status": part["status"],
                        "readFrom": null,
                    })
                })
                .collect();
            row
        })
        .collect()
}
