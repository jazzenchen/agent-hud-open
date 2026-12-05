//! A provider's accounts shown as one (`quotaAccounts`): each kind of window
//! once, with the figures of the account closest to its limit, and every
//! account's own figures kept under it.
//!
//! Windows are the same kind when they are equally long and are the same
//! window of their accounts (`windowKey`, or their name): a 5-hour window
//! never stands in for a weekly one. A window with no length is matched by
//! its key or name alone.
use super::ways::named;
use serde_json::{json, Value};

/// The setting key: an object from a provider's id to `apart` or `merged`.
pub const SETTING: &str = "quotaAccounts";
pub const APART: &str = "apart";
pub const MERGED: &str = "merged";

/// Whether `value` is a valid `quotaAccounts` setting.
pub fn valid(value: &Value) -> bool {
    value.as_object().is_some_and(|providers| {
        providers.len() <= 64
            && providers.iter().all(|(provider, mode)| {
                named(provider) && matches!(mode.as_str(), Some(APART | MERGED))
            })
    })
}

/// Whether `setting` asks for `provider`'s accounts as one.
pub fn merged(setting: &Value, provider: &str) -> bool {
    setting[provider] == MERGED
}

/// The id of the row that stands for all of `provider`'s accounts.
pub fn account_id(provider: &str) -> String {
    format!("{provider}:merged")
}

/// What makes two accounts' windows the same kind.
fn kind(row: &Value) -> (String, Option<u64>) {
    let seconds = row["windowDurationSeconds"]
        .as_f64()
        .filter(|seconds| *seconds > 0.0)
        .map(|seconds| seconds.round() as u64);
    let key = window_key(row)
        .or_else(|| row["name"].as_str())
        .unwrap_or_default()
        .to_lowercase();
    (key, seconds)
}

/// The key a panel layout names a window by whichever account it is of: its
/// `windowKey`, else its `legacyWindowId` without the account before the
/// slash (`{accountId}/{window}`). None where the row has neither.
fn window_key(row: &Value) -> Option<&str> {
    row["windowKey"].as_str().or_else(|| {
        row["legacyWindowId"]
            .as_str()?
            .strip_prefix(row["accountId"].as_str()?)?
            .strip_prefix('/')
    })
}

/// How much of a window is used, for telling the tightest; a window with no
/// share is the loosest.
fn used(row: &Value) -> f64 {
    row["usedPercent"].as_f64().unwrap_or(-1.0)
}

/// `provider`'s accounts and windows as one: `(account, windows)`. None with
/// fewer than two accounts that have a window, since there is nothing to put
/// together.
///
/// The account row is `{id, provider, label, merged: true, accounts}`,
/// `accounts` being the ids put together. Each window is the tightest
/// account's row under an id of its own (`{provider}:merged:{key}:{seconds}`)
/// with `accountId` the merged account's, `merged: true`, `tightest` (the
/// account its figures are) and `parts`: every account's own `{accountId,
/// account, id, windowKey, legacyWindowId, usedPercent, resetAt, status,
/// readFrom}`, tightest first.
///
/// A layout keeps naming the window as it did: the merged row's `windowKey`
/// is the accounts' own account-free key, its `legacyWindowId` that key
/// after the merged account's id, and each part keeps the keys of the row it
/// was, which name the merged row too (the HUD's `row_matches`).
pub fn together(
    provider: &str,
    accounts: &[Value],
    quotas: &[Value],
) -> Option<(Value, Vec<Value>)> {
    let label = |id: &Value| {
        accounts
            .iter()
            .find(|account| account["id"] == *id)
            .map_or(Value::Null, |account| account["label"].clone())
    };
    let mut ids: Vec<&Value> = Vec::new();
    let mut kinds: Vec<((String, Option<u64>), Vec<&Value>)> = Vec::new();
    for row in quotas {
        if !ids.contains(&&row["accountId"]) {
            ids.push(&row["accountId"]);
        }
        let kind = kind(row);
        match kinds.iter_mut().find(|(known, _)| *known == kind) {
            Some((_, rows)) => rows.push(row),
            None => kinds.push((kind, vec![row])),
        }
    }
    if ids.len() < 2 {
        return None;
    }
    let id = account_id(provider);
    let windows = kinds
        .into_iter()
        .map(|((key, seconds), mut rows)| {
            // The tightest first; among equals, the one that was listed first.
            rows.sort_by(|a, b| used(b).total_cmp(&used(a)));
            let mut window = rows[0].clone();
            if let Some(shared) = window_key(rows[0]).map(str::to_owned) {
                if window["legacyWindowId"].is_string() {
                    window["legacyWindowId"] = json!(format!("{id}/{shared}"));
                }
                window["windowKey"] = json!(shared);
            }
            window["tightest"] = window["accountId"].clone();
            window["id"] = json!(format!(
                "{id}:{key}:{}",
                seconds.map_or_else(|| "-".to_owned(), |seconds| seconds.to_string())
            ));
            window["accountId"] = json!(id);
            window["merged"] = json!(true);
            window["parts"] = rows
                .iter()
                .map(|row| {
                    json!({
                        "accountId": row["accountId"],
                        "account": label(&row["accountId"]),
                        "id": row["id"],
                        "windowKey": row["windowKey"],
                        "legacyWindowId": row["legacyWindowId"],
                        "usedPercent": row["usedPercent"],
                        "resetAt": row["resetAt"],
                        "status": row["status"],
                        "readFrom": row["readFrom"],
                    })
                })
                .collect();
            window
        })
        .collect();
    let account = json!({
        "id": id,
        "provider": provider,
        "label": Value::Null,
        "merged": true,
        "accounts": ids,
    });
    Some((account, windows))
}

#[cfg(test)]
#[path = "together_tests.rs"]
mod tests;
