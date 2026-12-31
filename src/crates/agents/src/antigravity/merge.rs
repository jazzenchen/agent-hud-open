//! Several readings of Antigravity's accounts as one: the newest of each
//! quota window, each account once with every client it was read through,
//! and a stale CLI report giving way to a current one.
use crate::account::ways;
use crate::account::{add_readers, Reading};
use serde_json::{json, Value};

/// The CLI identifies an account by email, without the server's team.
/// Only current CLI windows take precedence. A recently reported account
/// can already be past its reset, or have no percentages at all.
pub(super) fn merge_server(reading: &mut Reading, mut next: Reading) {
    let Some(server) = next.account.as_mut() else {
        return;
    };
    let email = server["label"].as_str().map(str::to_lowercase);
    let cli = reading
        .account
        .iter_mut()
        .chain(&mut reading.additional_accounts)
        .find(|row| {
            row["readFrom"]["id"] == super::quota_ways::STATUS_LINE.id
                && (row["id"] == server["id"] || row["label"].as_str() == email.as_deref())
        });
    let Some(cli) = cli else {
        return merge(reading, next);
    };

    let now = chrono::Utc::now();
    let live = |quota: &Value| timestamp(quota, "resetAt").is_none_or(|reset| reset > now);
    let current = reading
        .quotas
        .iter()
        .any(|q| q["accountId"] == cli["id"] && q["status"] != "stale");
    if current || !next.quotas.iter().any(live) {
        add_readers(cli, server);
        ways::also_read_from(cli, server);
        // A family total of unknown duration cannot stand in for a CLI
        // window. Only a server summary with the same account and bucket can.
        for old in reading
            .quotas
            .iter_mut()
            .filter(|q| q["accountId"] == cli["id"] && q["status"] == "stale")
        {
            if let Some(fresh) = next.quotas.iter().find(|q| q["id"] == old["id"] && live(q)) {
                *old = fresh.clone();
            }
        }
        return;
    }

    // Preserve this account's place and readers even when the server adds
    // a team to its identity. Another server will now merge by the team id.
    if cli["stale"] != true {
        add_readers(server, cli);
        ways::also_read_from(server, cli);
    }
    reading
        .quotas
        .retain(|quota| quota["accountId"] != cli["id"]);
    *cli = server.take();
    reading.quotas.extend(next.quotas);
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

pub(super) fn timestamp(row: &Value, field: &str) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    row[field]
        .as_str()
        .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
}
