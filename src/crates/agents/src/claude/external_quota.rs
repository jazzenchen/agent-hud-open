//! Explicitly selected, local-only subscription quota records. Never query
//! Claude when this source is unavailable.
use super::quota_windows::{plan_reading, windows};
use crate::account::ways::{Kind, Way, LOCAL_RECORD_FRESH_MS, LOCAL_RECORD_RETENTION_MS};
use crate::account::{Host, QuotaReading, Reading, Unread};
use crate::l10n::tr;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

pub(super) static FILE: Way = Way {
    id: "external-file",
    kind: Kind::ClientRecord,
    client: None,
    // Explicit local selection is compatible with legacy readers being off.
    level: QuotaReading::Off,
    name: || tr!("External local quota file"),
    read,
    pool: None,
    engines: &[],
};
const FILE_NAME: &str = "external-claude-quota.json";
const MAX_BYTES: u64 = 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u32,
    account_key: String,
    plan: Option<String>,
    observed_at: String,
    status: State,
    limits: Limits,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum State {
    Ok,
    Stale,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Limits {
    five_hour: Option<Limit>,
    seven_day: Option<Limit>,
    seven_day_opus: Option<Limit>,
    seven_day_sonnet: Option<Limit>,
    seven_day_haiku: Option<Limit>,
    seven_day_fable: Option<Limit>,
    seven_day_mythos: Option<Limit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Limit {
    utilization: f64,
    resets_at: String,
}

fn unavailable() -> Unread {
    Unread::Failed(tr!(
        "External Claude quota file is missing, invalid or too old. No network fallback is used."
    ))
}

fn read(host: &dyn Host) -> Result<Reading, Unread> {
    let bytes = host
        .read_own(FILE_NAME, MAX_BYTES)
        .found()
        .ok_or_else(unavailable)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(unavailable());
    }
    let snapshot: Snapshot = serde_json::from_slice(&bytes).map_err(|_| unavailable())?;
    let now = chrono::Utc::now().timestamp_millis();
    let fetched = chrono::DateTime::parse_from_rfc3339(&snapshot.observed_at)
        .map_err(|_| unavailable())?
        .timestamp_millis();
    let age = now
        .checked_sub(fetched)
        .filter(|age| (0..LOCAL_RECORD_RETENTION_MS).contains(age))
        .ok_or_else(unavailable)?;
    if snapshot.version != 1
        || snapshot.account_key.len() != 64
        || !snapshot
            .account_key
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(unavailable());
    }
    let mut limits = serde_json::Map::new();
    let mut ended = false;
    for (key, limit) in [
        ("five_hour", snapshot.limits.five_hour),
        ("seven_day", snapshot.limits.seven_day),
        ("seven_day_opus", snapshot.limits.seven_day_opus),
        ("seven_day_sonnet", snapshot.limits.seven_day_sonnet),
        ("seven_day_haiku", snapshot.limits.seven_day_haiku),
        ("seven_day_fable", snapshot.limits.seven_day_fable),
        ("seven_day_mythos", snapshot.limits.seven_day_mythos),
    ] {
        if let Some(limit) = limit {
            if !(0.0..=100.0).contains(&limit.utilization) {
                return Err(unavailable());
            }
            let reset = chrono::DateTime::parse_from_rfc3339(&limit.resets_at)
                .map_err(|_| unavailable())?;
            ended |= reset.timestamp_millis() <= now;
            limits.insert(
                key.into(),
                json!({"utilization":limit.utilization,"resets_at":limit.resets_at}),
            );
        }
    }
    let rows = windows(&Value::Object(limits)).ok_or_else(unavailable)?;
    // Only the producer's opaque key distinguishes accounts, never a real
    // account ID, email, or credential file.
    let profile = json!({"accountUuid":snapshot.account_key});
    let plan = snapshot.plan.filter(|p| {
        matches!(
            p.as_str(),
            "pro" | "max" | "max_5x" | "max_20x" | "team" | "enterprise"
        )
    });
    let mut reading = plan_reading(host, rows, &profile, plan, Path::new(FILE_NAME));
    let observed = json!(crate::iso(fetched));
    let stale = snapshot.status == State::Stale || age >= LOCAL_RECORD_FRESH_MS || ended;
    for row in &mut reading.quotas {
        row["observedAt"] = observed.clone();
        if stale {
            row["status"] = json!("stale");
        }
    }
    if let Some(account) = &mut reading.account {
        account["checkedAt"] = observed;
        if stale {
            account["stale"] = json!(true);
        }
    }
    if stale {
        reading.failure = Some(Unread::Failed(tr!(
            "External Claude quota is stale. Waiting for the local producer; no network fallback is used."
        )));
    }
    Ok(reading)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::{fake::FakeHost, ways};
    fn fixture() -> Value {
        let now = chrono::Utc::now();
        json!({"version":1,"account_key":"a".repeat(64),"plan":"pro",
        "observed_at":(now-chrono::Duration::seconds(5)).to_rfc3339(),"status":"ok",
        "limits":{
            "five_hour":{"utilization":12.5,"resets_at":(now+chrono::Duration::hours(2)).to_rfc3339()},
            "seven_day":{"utilization":22.0,"resets_at":(now+chrono::Duration::days(5)).to_rfc3339()}
        }})
    }
    fn selected(value: Option<Value>) -> FakeHost {
        let mut host = FakeHost::new("/u");
        if let Some(value) = value {
            host.own
                .borrow_mut()
                .insert(FILE_NAME.into(), serde_json::to_vec(&value).unwrap());
        }
        host.quota_sources
            .insert("claude".into(), "external-file".into());
        host.quota_levels.insert("claude".into(), QuotaReading::Off);
        host
    }
    fn exclusively_local(host: &FakeHost) {
        assert!(host.started.borrow().is_empty());
        assert!(host.asked.borrow().is_empty());
        assert!(host.read.borrow().is_empty());
        assert!(host.renewals.borrow().is_empty());
    }
    fn load(host: &FakeHost) -> Reading {
        ways::read(&super::super::account::PROVIDER, host).unwrap()
    }
    #[test]
    fn off_without_an_explicit_local_choice_never_reads_any_source() {
        for source in ["auto", "cli", "desktop", "unknown"] {
            let mut host = selected(Some(fixture()));
            host.quota_sources.insert("claude".into(), source.into());
            let reading = load(&host);
            assert!(reading.quotas.is_empty());
            assert!(reading.notice.is_some());
            exclusively_local(&host);
        }
    }
    #[test]
    fn reads_selected_record_without_network_or_client() {
        let host = selected(Some(fixture()));
        let reading = load(&host);
        assert!(reading.failure.is_none());
        assert_eq!(reading.quotas.len(), 2);
        assert_eq!(reading.quotas[0]["usedPercent"], 12.5);
        assert_eq!(reading.quotas[1]["usedPercent"], 22.0);
        assert_eq!(reading.quotas[0]["readFrom"]["id"], "external-file");
        for other in ["cli", "desktop"] {
            assert!(reading
                .tried
                .iter()
                .any(|row| row["id"] == other && row["state"] == "notAsked"));
        }
        exclusively_local(&host);
    }
    #[test]
    fn missing_invalid_or_overlarge_record_never_falls_back() {
        let mut bad = fixture();
        bad["limits"]["five_hour"]["utilization"] = json!(101);
        let mut wrong = fixture();
        wrong["version"] = json!(2);
        let mut future = fixture();
        future["observed_at"] =
            json!((chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339());
        let mut injected = fixture();
        injected["credential"] = json!("fake");
        for value in [
            None,
            Some(bad),
            Some(wrong),
            Some(future),
            Some(injected),
            Some(json!({"oversized":"x".repeat(MAX_BYTES as usize)})),
        ] {
            let host = selected(value);
            let reading = load(&host);
            assert!(reading.failure.is_some());
            assert!(reading.quotas.is_empty());
            exclusively_local(&host);
        }
    }
    #[test]
    fn valid_but_overlarge_record_is_refused() {
        let host = selected(None);
        let mut bytes = serde_json::to_vec(&fixture()).unwrap();
        bytes.resize(MAX_BYTES as usize + 1, b' ');
        host.own.borrow_mut().insert(FILE_NAME.into(), bytes);
        let reading = load(&host);
        assert!(reading.failure.is_some());
        assert!(reading.quotas.is_empty());
        exclusively_local(&host);
    }
    #[test]
    fn stale_or_past_reset_keeps_only_dated_observation() {
        let mut stale = fixture();
        stale["status"] = json!("stale");
        let mut old = fixture();
        old["observed_at"] =
            json!((chrono::Utc::now() - chrono::Duration::minutes(16)).to_rfc3339());
        let mut ended = fixture();
        ended["limits"]["five_hour"]["resets_at"] =
            json!((chrono::Utc::now() - chrono::Duration::minutes(1)).to_rfc3339());
        for value in [stale, old, ended] {
            let host = selected(Some(value));
            let reading = load(&host);
            assert!(reading.failure.is_some());
            assert!(reading
                .quotas
                .iter()
                .all(|row| row["status"] == "stale" && row["observedAt"].is_string()));
            exclusively_local(&host);
        }
    }
}
