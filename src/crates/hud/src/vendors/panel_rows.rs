//! The rows the panel shows of an agent's windows and balances under a
//! screen's layout, which its HUD mark follows too.
use super::{list, mark, money_amount};
use serde_json::Value;
use std::borrow::Cow;

/// DeepSeek can return several currencies for the same account. The row ID,
/// rather than account ID, identifies the individual display preference.
pub(super) fn deepseek_balances<'a>(
    snapshot: &'a Value,
    layout: &Value,
) -> (Option<String>, &'a str) {
    let mut rows: Vec<&Value> = list(snapshot, "billing")
        .filter(|row| mark(row["vendor"].as_str().unwrap_or("")) == "deepseek")
        .filter(|row| {
            let id = row["id"].as_str().unwrap_or("");
            let account = row["accountId"].as_str().unwrap_or(id);
            let has = |key: &str, value: &str| {
                layout[key]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(value)))
            };
            !has("hiddenRows", id)
                && !has("hiddenAccounts", account)
                && (layout["accounts"]
                    .as_array()
                    .is_none_or(|items| items.is_empty())
                    || has("accounts", account))
        })
        .collect();
    let order = layout["rows"].as_array();
    rows.sort_by_key(|row| {
        order
            .and_then(|items| items.iter().position(|item| item == &row["id"]))
            .unwrap_or(usize::MAX)
    });
    let level = if rows.iter().any(|row| row["level"] == "critical") {
        "critical"
    } else if rows.iter().any(|row| row["level"] == "warning") {
        "warning"
    } else if rows.iter().any(|row| row["level"] == "normal") {
        "normal"
    } else {
        "stale"
    };
    let balance = (!rows.is_empty()).then(|| {
        rows.iter()
            .map(|row| money_amount(&row["amount"], row["currency"].as_str().unwrap_or("USD")))
            .collect::<Vec<_>>()
            .join(" · ")
    });
    (balance, level)
}

/// Whether a block's layout names a row by `key`: its id, its account-free
/// window key, its Swift window id, or that window id without the account
/// (quota-rows.ts `quotaRowMatches`). A row that stands for several accounts
/// (`merged`) is named by any key that names one of theirs (`parts`), so a
/// layout made while they showed apart still orders and hides it.
fn row_matches(row: &Value, key: &str) -> bool {
    let legacy = row["legacyWindowId"].as_str();
    row["id"].as_str() == Some(key)
        || row["windowKey"].as_str() == Some(key)
        || legacy == Some(key)
        || row["accountId"].as_str().is_some_and(|account| {
            legacy.and_then(|legacy| legacy.strip_prefix(account)?.strip_prefix('/')) == Some(key)
        })
        || parts(row).any(|part| row_matches(part, key))
}

/// The accounts' own rows a merged row stands for; none for any other row.
fn parts(row: &Value) -> impl Iterator<Item = &Value> {
    row["parts"]
        .as_array()
        .filter(|_| row["merged"] == true)
        .into_iter()
        .flatten()
}

/// A quota row as the panel shows it under its block's layout: none when it
/// is hidden, of a hidden account, or of no named account when the block
/// names some (quota-rows.ts `blockRows`).
///
/// A merged row is of a named account when any of its accounts is. An
/// account hidden by itself is left out of it: the row then shows the
/// tightest of the accounts that remain, and none when none does. Hiding the
/// merged row (by its own account id) and hiding an account are apart: each
/// stays in the layout as it was.
pub(super) fn row_shown<'a>(row: &'a Value, block: &Value) -> Option<Cow<'a, Value>> {
    let keys = |name: &str| {
        block[name]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
    };
    let account = row["accountId"]
        .as_str()
        .or_else(|| row["account"].as_str())
        .unwrap_or("unassigned");
    let of = |name: &str, account: &str| keys(name).any(|key| key == account);
    let part_account = |part: &Value| part["accountId"].as_str().unwrap_or("").to_owned();
    let named = keys("accounts").next().is_none()
        || of("accounts", account)
        || parts(row).any(|part| of("accounts", &part_account(part)));
    if keys("hiddenRows").any(|key| row_matches(row, key))
        || of("hiddenAccounts", account)
        || !named
    {
        return None;
    }
    if parts(row).next().is_none() {
        return Some(Cow::Borrowed(row));
    }
    let left: Vec<&Value> = parts(row)
        .filter(|part| !of("hiddenAccounts", &part_account(part)))
        .collect();
    let first = *left.first()?;
    if left.len() == parts(row).count() {
        return Some(Cow::Borrowed(row));
    }
    let mut shown = row.clone();
    if first["accountId"] != row["tightest"] {
        // The figures of the tightest account that is left; what was
        // measured of the hidden one's window goes with it.
        for key in ["usedPercent", "resetAt", "status", "account", "readFrom"] {
            shown[key] = first[key].clone();
        }
        shown["tightest"] = first["accountId"].clone();
        shown["metrics"] = Value::Null;
    }
    shown["parts"] = left.into_iter().cloned().collect();
    Some(Cow::Owned(shown))
}
