//! Personal Muse's (`id: "muse"`) account reader: the bridge status file
//! the agent maintains at `~/.local/share/muse-hud-bridge/status.json`.
//!
//! The file's shape, written by the bridge and only read here:
//!
//! ```json
//! {
//!   "version": 1,
//!   "updated_at": "2026-12-12T17:00:00+08:00",
//!   "title": "嘻嘻",
//!   "state": "idle",
//!   "model": "Muse Spark",
//!   "plan": "Free",
//!   "quota": {
//!     "used_percent": 1.0,
//!     "reset_at": "2026-12-17T14:52:00+08:00",
//!     "window_seconds": 604800,
//!     "label": "Weekly limit"
//!   },
//!   "extra_tokens_left": 31000000000
//! }
//! ```
//!
//! `updated_at` (RFC 3339, or epoch milliseconds) is the heartbeat: a file
//! missing, unreadable or older than an hour is a notice, never a failure,
//! and a stale quota still shows with its age said. `quota` and
//! `extra_tokens_left` may be null where the agent does not know them.
use crate::account::{read_json_bounded, status, Answer, Host, Provider, Reading, Unread};
use crate::l10n::tr;
use crate::Base;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

const MAX_STATUS: u64 = 256 * 1024;
/// How old a heartbeat may be before the reading says it is stale.
const STALE_MS: i64 = 60 * 60 * 1000;

pub static PROVIDER: Provider = Provider {
    work_sources: &["muse"],
    ..Provider::new("muse", read)
};

pub fn read(host: &dyn Host) -> Result<Reading, Unread> {
    let path = host
        .folder(Base::DataHome)
        .join("muse-hud-bridge")
        .join("status.json");
    let mut reading = Reading::empty("muse");
    let value = match read_json_bounded(host, &path, MAX_STATUS) {
        Answer::Found(value) if value.is_object() => value,
        _ => {
            reading.notice = Some(tr!("Muse's bridge has not reported on this computer yet"));
            return Ok(reading);
        }
    };
    let updated = instant(&value["updated_at"]);
    let now = Utc::now().timestamp_millis();
    if updated.is_none_or(|at| now - at > STALE_MS) {
        reading.notice = Some(tr!(
            "Muse's bridge last reported over an hour ago; its quota may be out of date"
        ));
    }
    let title = text(&value["title"]).unwrap_or_else(|| "Muse".into());
    let plan = text(&value["plan"]);
    if let Some(quota) = value["quota"].as_object() {
        if let Some(used) = quota.get("used_percent").and_then(Value::as_f64) {
            let used = used.clamp(0.0, 100.0);
            let seconds = quota
                .get("window_seconds")
                .and_then(Value::as_f64)
                .filter(|s| *s > 0.0);
            let name = text(quota.get("label").unwrap_or(&Value::Null))
                .unwrap_or_else(|| "Weekly limit".into());
            let short = match seconds {
                Some(s) if s <= 18000.0 => "5h",
                Some(s) if s >= 604800.0 => "7d",
                _ => "quota",
            };
            reading.quotas.push(json!({
                "id": "muse:quota",
                "vendor": "muse",
                "consumerSource": "muse",
                "accountId": "muse",
                "account": title,
                "name": name,
                "shortLabel": short,
                "usedPercent": used,
                "resetAt": instant(quota.get("reset_at").unwrap_or(&Value::Null)).and_then(crate::iso),
                "windowDurationSeconds": seconds,
                "allModels": true,
                "status": status(used),
                "observedAt": updated.and_then(crate::iso),
            }));
        }
    }
    if let Some(extra) = value["extra_tokens_left"].as_f64().filter(|n| *n >= 0.0) {
        reading.billing.push(json!({
            "id": "muse:extra-tokens",
            "vendor": "muse",
            "consumerSource": "muse",
            "accountId": "muse",
            "account": title,
            "label": tr!("Extra tokens left"),
            "amount": extra,
            // The unit every surface already renders as a plain number;
            // "tokens" is not a currency code and Intl throws on it,
            // which blanked the hover panel.
            "currency": "credits",
        }));
    }
    reading.account = Some(json!({
        "id": "muse",
        "provider": "muse",
        "label": title,
        "plan": plan,
        "checkedAt": updated.and_then(crate::iso),
        "signIn": "bridge",
    }));
    Ok(reading)
}

/// An instant as RFC 3339 text or epoch milliseconds (or seconds).
fn instant(value: &Value) -> Option<i64> {
    if let Some(text) = value.as_str() {
        return DateTime::parse_from_rfc3339(text.trim())
            .ok()
            .map(|at| at.timestamp_millis());
    }
    let number = value.as_f64()?;
    Some(if number > 1e12 {
        number as i64
    } else {
        (number * 1000.0) as i64
    })
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::fake::FakeHost;

    fn host(status: Option<Value>) -> FakeHost {
        let host = FakeHost::new("/home/test");
        match status {
            Some(value) => host.file(
                "/home/test/.local/share/muse-hud-bridge/status.json",
                &value.to_string(),
            ),
            None => host,
        }
    }

    #[test]
    fn a_fresh_status_reports_the_window_and_the_extra_tokens() {
        let now = Utc::now().to_rfc3339();
        let reading = read(&host(Some(json!({
            "version": 1,
            "updated_at": now,
            "title": "嘻嘻",
            "state": "idle",
            "plan": "Free",
            "quota": {"used_percent": 1.0, "reset_at": "2026-12-17T14:52:00+08:00",
                      "window_seconds": 604800, "label": "Weekly limit"},
            "extra_tokens_left": 31_000_000_000u64
        }))))
        .unwrap();
        assert!(reading.notice.is_none());
        assert_eq!(reading.quotas.len(), 1);
        assert_eq!(reading.quotas[0]["vendor"], "muse");
        assert_eq!(reading.quotas[0]["usedPercent"], 1.0);
        assert_eq!(reading.quotas[0]["shortLabel"], "7d");
        assert_eq!(reading.billing[0]["amount"], 31_000_000_000f64);
        assert_eq!(reading.billing[0]["currency"], "credits");
        let account = reading.account.unwrap();
        assert_eq!(account["label"], "嘻嘻");
        assert_eq!(account["plan"], "Free");
    }

    #[test]
    fn a_missing_or_stale_status_is_a_notice_not_a_failure() {
        let reading = read(&host(None)).unwrap();
        assert!(reading.quotas.is_empty());
        assert!(reading.account.is_none());
        assert!(reading.notice.is_some());

        let reading = read(&host(Some(json!({
            "updated_at": "2020-01-01T00:00:00Z",
            "quota": {"used_percent": 50.0, "window_seconds": 604800}
        }))))
        .unwrap();
        // The stale window still shows, with the notice saying its age.
        assert_eq!(reading.quotas.len(), 1);
        assert!(reading.notice.is_some());
    }
}
