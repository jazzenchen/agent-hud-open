//! The restart copy: the last account readings, kept across launches so
//! quotas, balances and accounts are on screen from launch while each account
//! is read again (agent-hud-native-open's `RetainedUsageProvider` and its
//! `last-usage-report.json`). A restored reading keeps the time it was read,
//! is due again at once, and is replaced by the first reading of this run, or
//! kept and marked stale if that reading fails.
//!
//! The copy is rewritten at most every five minutes, as Open does, and once
//! more when the service stops, so the next launch starts from the readings
//! the app last showed.
use super::{AccountReading, Entry, Providers};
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
    pub include_extra_account_transcripts: bool,
    pub readings: Vec<(AccountReading, String)>,
    /// Scope of the cached readings, compared with current settings before use.
    pub account_homes: HashMap<String, Vec<PathBuf>>,
}

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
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
            let provider = readers
                .iter()
                .map(|facts| facts.id)
                .find(|provider| saved["provider"] == *provider)?;
            let checked_at = saved["checkedAt"].as_str()?.to_owned();
            let reading = AccountReading {
                provider,
                quotas: rows(&saved["quotas"]),
                billing: rows(&saved["billing"]),
                account: Some(saved["account"].clone()).filter(Value::is_object),
                additional_accounts: rows(&saved["additionalAccounts"]),
                notice: saved["notice"].as_str().map(str::to_owned),
                session_records: rows(&saved["sessionRecords"]),
                services: rows(&saved["services"]),
                failure: None,
                unreviewed_hooks: vec![],
            };
            Some((reading, checked_at))
        })
        .collect();
    Restored {
        // Before the switch, the Codex reader included its added homes' session windows.
        include_extra_account_transcripts: copy["includeExtraAccountTranscripts"]
            .as_bool()
            .unwrap_or_else(|| {
                copy["accountHomes"]["codex"]
                    .as_array()
                    .is_some_and(|v| !v.is_empty())
            }),
        readings,
        account_homes: serde_json::from_value(copy["accountHomes"].clone()).unwrap_or_default(),
    }
}

/// The copy of `entries`: every provider that has been read at least once,
/// with its last good reading.
pub(super) fn copy(
    entries: &BTreeMap<&'static str, Entry>,
    account_homes: &HashMap<String, Vec<PathBuf>>,
    include_extra_account_transcripts: bool,
) -> Value {
    let providers = entries
        .values()
        .filter_map(|entry| {
            let checked_at = entry.checked_at.as_ref()?;
            let reading = &entry.reading;
            Some(json!({
                "provider": reading.provider,
                "checkedAt": checked_at,
                "quotas": reading.quotas,
                "billing": reading.billing,
                "account": reading.account,
                "additionalAccounts": reading.additional_accounts,
                "notice": reading.notice,
                "sessionRecords": reading.session_records,
                "services": reading.services,
            }))
        })
        .collect::<Vec<_>>();
    json!({"version": VERSION, "providers": providers, "accountHomes": account_homes, "includeExtraAccountTranscripts": include_extra_account_transcripts})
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
