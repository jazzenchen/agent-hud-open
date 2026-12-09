//! When the CLI's `/usage` (`cli`) is run, and what it said last.
//!
//! By default it runs only when the person presses Refresh. Each run makes
//! Antigravity refresh the quota on its servers, and Google publishes no
//! interval at which that is safe: it advises against running it unattended
//! on a timer, and calls running it when the person presses Refresh
//! reasonable
//! (<https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602>).
//! And any `agy` that starts can disturb one at work (`routes::AGY`). The
//! person may still give it a step of its own (`pace::ANTIGRAVITY_USAGE`,
//! owner 2026-12-09), Settings saying why it is off by default; it then
//! runs at that step, moved by its spread, when its provider is read. In
//! between, the last reading stands as old as it is. Agent HUD keeps it in
//! its own folder, so a restart does not run the command again.
use crate::account::{pace, Host, Occasion, Reading, Unread};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use std::path::Path;

const FILE: &str = "antigravity-usage.json";
/// How long a reading counts as known: as long as the app shows one.
const KEPT_DAYS: i64 = 30;

/// The last `/usage` reading, after running `executable` for a new one where
/// this reading may. None while there is nothing to show.
pub(super) fn read(host: &dyn Host, executable: &Path) -> Option<Result<Reading, Unread>> {
    read_at(host, executable, Utc::now())
}

fn read_at(
    host: &dyn Host,
    executable: &Path,
    now: DateTime<Utc>,
) -> Option<Result<Reading, Unread>> {
    let mut memo = host
        .read_own(FILE, 1024 * 1024)
        .found()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    if host.occasion() == Occasion::Asked || due(&memo, host.pace(pace::ANTIGRAVITY_USAGE), now) {
        let moved = pace::draw(host.pace(pace::ANTIGRAVITY_USAGE)).as_millis() as i64;
        match super::cli::read(host, executable) {
            Ok(reading) => {
                memo = json!({
                    "at": now.to_rfc3339(),
                    "quotas": reading.quotas,
                    "account": reading.account,
                    "notice": reading.notice,
                });
            }
            // The last good reading outlives a failed run.
            Err(reason) => memo["failed"] = json!(reason),
        }
        // When it last ran, failed or not, and how far its next run moves.
        memo["tried"] = json!(now.to_rfc3339());
        memo["moved"] = json!(moved);
        // Unwritten, the reading is shown until the next scheduled one.
        let _ = host.write_own(FILE, memo.to_string().as_bytes());
    }
    let failure = memo["failed"].as_str().map(Unread::from);
    match (kept(&memo, now), failure) {
        (Some(mut reading), failure) => {
            reading.failure = failure;
            Some(Ok(reading))
        }
        (None, Some(failure)) => Some(Err(failure)),
        (None, None) => None,
    }
}

/// Whether `pace` has the command run again, on its own: never while it
/// reads only on Refresh; else its step, moved as drawn, after it last ran,
/// at once where it never has.
fn due(memo: &Value, pace: pace::Pace, now: DateTime<Utc>) -> bool {
    let Some(every) = pace.interval() else {
        return false;
    };
    let Some(tried) = memo["tried"]
        .as_str()
        .or(memo["at"].as_str())
        .and_then(|at| DateTime::parse_from_rfc3339(at).ok())
    else {
        return true;
    };
    // A spread drawn at a wider step counts no further than this one's.
    let moved = memo["moved"]
        .as_i64()
        .unwrap_or(0)
        .clamp(0, pace.spread_most().as_millis() as i64);
    let wait = Duration::milliseconds(every.as_millis() as i64 + moved);
    now.signed_duration_since(tried) >= wait
}

/// The reading `memo` keeps, its rows dated when it was read. They are
/// sampled rather than read again each time, as the CLI's status-line reports
/// are, and go stale and expire by that date the same way (`Reported`).
fn kept(memo: &Value, now: DateTime<Utc>) -> Option<Reading> {
    let at = memo["at"].as_str()?;
    let read_at = DateTime::parse_from_rfc3339(at).ok()?;
    if now.signed_duration_since(read_at) >= Duration::days(KEPT_DAYS) {
        return None;
    }
    let source = super::account::REPORTED.source;
    let mut reading = Reading::empty(super::AGENT.id);
    reading.quotas = memo["quotas"].as_array()?.clone();
    for quota in &mut reading.quotas {
        quota.as_object()?;
        quota["source"] = json!(source);
        quota["observedAt"] = json!(at);
    }
    let mut account = memo["account"].clone();
    account.as_object()?;
    account["source"] = json!(source);
    account["checkedAt"] = json!(at);
    reading.account = Some(account);
    reading.notice = memo["notice"].as_str().map(str::to_owned);
    Some(reading)
}

#[cfg(test)]
#[path = "usage_tests.rs"]
mod tests;
