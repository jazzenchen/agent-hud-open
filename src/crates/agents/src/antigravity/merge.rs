//! Several readings of Antigravity's accounts as one: the newest of each
//! quota window, each account once with every client it was read through,
//! and a stale CLI report giving way to a current one.
use crate::account::ways::{self, Way};
use crate::account::{add_readers, Reading};
use serde_json::{json, Value};

/// Takes out of `reading` the stale CLI report (`stale`: account id and
/// lowercased email) of the account `next` reads now with windows of its
/// own: by its id, or by its email, as the CLI names an account without its
/// team. The CLI is named among the account's readers again while its saved
/// sign-in names the account (`cli_email`).
pub(super) fn drop_stale(reading: &mut Reading, stale: &[(String, String)], next: &Reading) {
    let Some(account) = next.account.as_ref().filter(|_| !next.quotas.is_empty()) else {
        return;
    };
    let email = account["label"].as_str().map(str::to_lowercase);
    for (id, label) in stale {
        if account["id"] != id.as_str() && email.as_deref() != Some(label.as_str()) {
            continue;
        }
        reading
            .quotas
            .retain(|quota| quota["accountId"] != id.as_str());
        if reading
            .account
            .as_ref()
            .is_some_and(|row| row["id"] == id.as_str())
        {
            reading.account = (!reading.additional_accounts.is_empty())
                .then(|| reading.additional_accounts.remove(0));
        } else {
            reading
                .additional_accounts
                .retain(|row| row["id"] != id.as_str());
        }
    }
}

pub(super) fn merge(reading: &mut Reading, next: Reading) {
    for quota in next.quotas {
        if let Some(existing) = reading
            .quotas
            .iter_mut()
            .find(|row| row["id"] == quota["id"])
        {
            let resets = (timestamp(existing, "resetAt"), timestamp(&quota, "resetAt"));
            let observations = (
                timestamp(existing, "observedAt"),
                timestamp(&quota, "observedAt"),
            );
            let replace = match (resets, observations) {
                ((Some(old), Some(new)), _) if old != new => new > old,
                (_, (Some(old), Some(new))) if old != new => new > old,
                ((Some(old), Some(new)), _) if old == new => {
                    quota["usedPercent"].as_f64() > existing["usedPercent"].as_f64()
                }
                _ => false,
            };
            if replace {
                *existing = quota;
            }
        } else {
            reading.quotas.push(quota);
        }
    }
    for mut account in next.account.into_iter().chain(next.additional_accounts) {
        if reading.account.is_none() {
            reading.account = Some(account);
        } else if let Some(existing) = reading
            .account
            .iter_mut()
            .chain(reading.additional_accounts.iter_mut())
            .find(|row| row["id"] == account["id"])
        {
            // One account through two clients: the newer reading, read by
            // both, in the order they were read.
            if timestamp(&account, "checkedAt") > timestamp(existing, "checkedAt") {
                let mut readers = json!({ "readBy": existing["readBy"].take() });
                add_readers(&mut readers, &account);
                account["readBy"] = readers["readBy"].take();
                ways::also_read_from(&mut account, existing);
                *existing = account;
            } else {
                add_readers(existing, &account);
                ways::also_read_from(existing, &account);
            }
        } else {
            reading.additional_accounts.push(account);
        }
    }
}

/// `client` among the readers of the accounts in `reading` that `which`
/// picks, and `way`, where it read them, among the ways they were read by.
pub(super) fn add_reader(
    reading: &mut Reading,
    client: &str,
    way: Option<&Way>,
    which: impl Fn(&Value) -> bool,
) {
    let mut reader = json!({ "readBy": [client] });
    if let Some(way) = way {
        reader["readFrom"] = ways::origin(way);
    }
    for row in reading
        .account
        .iter_mut()
        .chain(reading.additional_accounts.iter_mut())
        .filter(|row| which(row))
    {
        add_readers(row, &reader);
        ways::also_read_from(row, &reader);
    }
}

pub(super) fn timestamp(row: &Value, field: &str) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    row[field]
        .as_str()
        .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
}
