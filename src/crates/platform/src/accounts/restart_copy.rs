//! The restart copy: the last account readings, kept across launches so
//! quotas, balances and accounts are on screen from launch while each account
//! is read again (agent-hud-native-open's `RetainedUsageProvider` and its
//! `last-usage-report.json`). A restored reading keeps the time it was read,
//! is due again at once, and is replaced by the first reading of this run, or
//! kept and marked stale if that reading fails.
//!
//! The copy is rewritten at most every five minutes, as Open does, at once
//! after a reading the person asked for, and once more when the service
//! stops, so the next launch starts from the readings the app last showed.
use super::{AccountReading, Entry, Providers};
use agent_hud_agents::account::Unread;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

const FILE: &str = "last-account-readings.json";
const VERSION: u64 = 1;
const LIMIT: u64 = 32 * 1024 * 1024;
/// The restart copy is written at most this often.
pub(super) const SAVE_INTERVAL: Duration = Duration::from_secs(300);

#[derive(Default)]
pub(super) struct Restored {
    pub readings: Vec<RestoredReading>,
    /// Scope of the cached readings, compared with current settings before use.
    pub account_homes: HashMap<String, Vec<PathBuf>>,
}

pub(super) struct RestoredReading {
    pub reading: AccountReading,
    pub checked_at: String,
    pub failed: bool,
    pub failure: Option<Unread>,
    pub notice: Option<String>,
    pub failing_since: Option<i64>,
}

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
}

/// An explicit local record is itself the durable copy. It is re-read
/// when selected on startup. Never let a restart after a crash restore
/// its rows under another source (especially automatic on manual pace).
fn local_record(reading: &AccountReading) -> bool {
    reading
        .account
        .iter()
        .chain(&reading.additional_accounts)
        .chain(&reading.quotas)
        .any(|row| row["readFrom"]["id"] == "external-file")
}

/// The kept readings of the providers in `readers`, each with the time it was
/// read. A missing, unreadable or foreign file restores nothing.
pub(super) fn load(data_dir: &Path, readers: Providers) -> Restored {
    let path = path(data_dir);
    let Some(copy) = fs::metadata(&path)
        .ok()
        .filter(|metadata| metadata.is_file() && metadata.len() <= LIMIT)
        .and_then(|_| fs::read(&path).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .filter(|copy| copy["version"] == VERSION)
    else {
        return Restored::default();
    };
    let rows = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let readings = copy["providers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|saved| {
            let facts = readers.iter().find(|facts| saved["provider"] == facts.id)?;
            if facts.live_web_only {
                return None;
            }
            // A crash can leave a copy written before consent was removed.
            if facts
                .usage_page
                .is_some_and(|page| !super::page::granted(data_dir, page))
            {
                return None;
            }
            let checked_at = saved["checkedAt"].as_str()?.to_owned();
            let mut reading = AccountReading {
                provider: facts.id,
                quotas: rows(&saved["quotas"]),
                billing: rows(&saved["billing"]),
                account: Some(saved["account"].clone()).filter(Value::is_object),
                additional_accounts: rows(&saved["additionalAccounts"]),
                notice: saved["notice"].as_str().map(str::to_owned),
                session_records: rows(&saved["sessionRecords"]),
                services: rows(&saved["services"]),
                failure: None,
                unreviewed_hooks: vec![],
                tried: rows(&saved["tried"]),
            };
            // Earlier version 1 copies can contain these rows.
            if local_record(&reading) {
                return None;
            }
            super::settle::discard_shadowed_fallback(facts, &mut reading);
            let failed = saved["failed"].as_bool().unwrap_or(false);
            let notice = if failed {
                saved["failureNotice"]
                    .as_str()
                    .or_else(|| saved["notice"].as_str())
            } else {
                saved["notice"].as_str()
            }
            .map(str::to_owned);
            // Version 1 stores the failure kind and notice separately.
            // Restored readings are due immediately, without a retry delay.
            let reason = || notice.clone().unwrap_or_default();
            let failure = match saved["failure"].as_str() {
                Some("signedOut") => Some(Unread::SignedOut(reason())),
                Some("transient") => Some(Unread::transient(reason())),
                Some("failed") => Some(Unread::Failed(reason())),
                _ => None,
            };
            Some(RestoredReading {
                reading,
                checked_at,
                failed,
                failure,
                notice,
                failing_since: saved["failingSince"].as_i64(),
            })
        })
        .collect();
    Restored {
        readings,
        account_homes: serde_json::from_value(copy["accountHomes"].clone()).unwrap_or_default(),
    }
}

/// Keep the last good reading of providers without their own durable copy.
pub(super) fn copy(
    entries: &BTreeMap<&'static str, Entry>,
    account_homes: &HashMap<String, Vec<PathBuf>>,
) -> Value {
    let providers = entries
        .values()
        .filter_map(|entry| {
            let checked_at = entry.checked_at.as_ref()?;
            let reading = &entry.reading;
            if local_record(reading)
                || agent_hud_agents::account_provider(reading.provider)
                    .is_some_and(|p| p.live_web_only)
            {
                return None;
            }
            Some(json!({
                "provider": reading.provider,
                "checkedAt": checked_at,
                "quotas": reading.quotas,
                "billing": reading.billing,
                "account": reading.account,
                "additionalAccounts": reading.additional_accounts,
                "notice": reading.notice,
                "failed": entry.failed,
                "failure": entry.failure.as_ref().map(Unread::kind),
                "failureNotice": entry.notice,
                "failingSince": entry.failing_since,
                "sessionRecords": reading.session_records,
                "services": reading.services,
                "tried": reading.tried,
            }))
        })
        .collect::<Vec<_>>();
    json!({"version": VERSION, "providers": providers, "accountHomes": account_homes})
}

/// Replaces the copy in `data_dir` with `copy`, readable by this user only.
pub(super) fn save(data_dir: &Path, copy: &Value) {
    let result = fs::create_dir_all(data_dir).and_then(|_| {
        crate::claude_plugin::write_private(&path(data_dir), copy.to_string().as_bytes())
    });
    if let Err(error) = result {
        eprintln!("The restart copy of account readings could not be saved: {error}");
    }
}
