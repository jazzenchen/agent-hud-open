//! Muse Code's (`id: "muse-code"`) read-only account reader.
//!
//! The CLI's own sign-in is read where it keeps it — the macOS keychain item
//! `ai.meta.dev.credentials` (account `meta`), or `~/.config/muse/auth.json`
//! where there is no keychain to read — and its device-code token (`dca:…`)
//! is sent only to the CLI's own subscription request,
//! `POST https://api.meta.ai/muse-code/key`. The answer names the plan
//! (`subs_tier_name`) and, while a window is in use, the 5-hour and weekly
//! windows (`subs_usage`); an idle 5-hour window is omitted, so unreported
//! windows keep their last reading. The inference key in the answer is
//! discarded: never kept, written or logged.
use crate::account::{
    account_id, read_json_bounded, status, Answer, Host, HttpFailure, HttpRequest, Provider,
    Reading, Unread,
};
use crate::l10n::tr;
use crate::Base;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::time::Duration;

const KEY_URL: &str = "https://api.meta.ai/muse-code/key";
const KEYCHAIN_SERVICE: &str = "ai.meta.dev.credentials";
const KEYCHAIN_ACCOUNT: &str = "meta";
const MAX_AUTH: u64 = 1024 * 1024;

pub static PROVIDER: Provider = Provider {
    work_sources: &["muse-code"],
    keeps_unreported_windows: true,
    ..Provider::new("muse-code", read)
};

pub fn read(host: &dyn Host) -> Result<Reading, Unread> {
    let Some(token) = token(host) else {
        let mut reading = Reading::empty("muse-code");
        reading.notice = Some(tr!(
            "No Muse Code sign-in was found; run muse login to sign in"
        ));
        return Ok(reading);
    };
    let authorization = format!("Bearer {token}");
    let body = json!({});
    let answer = host
        .http_json(&HttpRequest {
            url: KEY_URL,
            secrets: &[("Authorization", &authorization)],
            headers: &[("Accept", "application/json")],
            body: Some(&body),
            timeout: Duration::from_secs(15),
        })
        .map_err(|failure| match failure {
            HttpFailure::Status(401 | 403) => Unread::SignedOut(tr!(
                "{{name}}'s saved sign-in has ended; sign in again in {{name}}.",
                name = "Muse Code"
            )),
            other => other.unread(),
        })?;
    Ok(parse(&answer, &token))
}

/// The device-code token of the CLI's sign-in, from the keychain where the
/// host reads it, else from the CLI's auth file. The stored shape is the
/// CLI's own; only a `dca:` token is taken out of it, wherever it sits.
fn token(host: &dyn Host) -> Option<String> {
    if let Answer::Found(secret) = host.app_secret(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT) {
        if let Some(token) = dca_token(&secret) {
            return Some(token);
        }
    }
    let path = host.folder(Base::ConfigHome).join("muse").join("auth.json");
    match read_json_bounded(host, &path, MAX_AUTH) {
        Answer::Found(value) => dca_token(&value.to_string()),
        _ => None,
    }
}

/// The first `dca:` token in a stored credential, raw or inside JSON.
fn dca_token(stored: &str) -> Option<String> {
    let start = stored.find("dca:")?;
    let token: String = stored[start..]
        .chars()
        .take_while(|c| {
            c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '_' | '-' | '+' | '/' | '=')
        })
        .collect();
    (token.len() > "dca:".len()).then_some(token)
}

fn parse(root: &Value, token: &str) -> Reading {
    let data = root.get("data").filter(|d| d.is_object()).unwrap_or(root);
    let plan = ["subs_tier_name", "tier_name", "plan_name", "plan"]
        .iter()
        .find_map(|key| text(&data[key]).or_else(|| text(&root[key])));
    let id = account_id("muse-code", &[token]);
    let label = plan.clone().unwrap_or_else(|| "Muse Code".into());
    let mut reading = Reading::empty("muse-code");
    for window in windows(data).into_iter().chain(windows(root)) {
        let (key, name, short, seconds, used, reset) = window;
        if reading
            .quotas
            .iter()
            .any(|row| row["id"] == format!("{id}:{key}"))
        {
            continue;
        }
        let used = used.clamp(0.0, 100.0);
        reading.quotas.push(json!({
            "id": format!("{id}:{key}"),
            "vendor": "muse-code",
            "consumerSource": "muse-code",
            "accountId": id,
            "account": label,
            "name": name,
            "shortLabel": short,
            "usedPercent": used,
            "resetAt": reset,
            "windowDurationSeconds": seconds,
            "allModels": true,
            "status": status(used),
        }));
    }
    if reading.quotas.is_empty() {
        // Meta omits the windows while the 5-hour window is idle; the last
        // reading stands (`keeps_unreported_windows`).
        reading.notice = Some(tr!(
            "Muse Code reports its quota windows only while a window is in use"
        ));
    }
    reading.account = Some(json!({
        "id": id,
        "provider": "muse-code",
        "label": label,
        "plan": plan,
        "checkedAt": Utc::now().to_rfc3339(),
        "signIn": "local",
    }));
    reading
}

/// One quota window: its key, names, length, share used and reset.
type Window = (String, &'static str, &'static str, f64, f64, Value);

/// The windows one answer object reports, in the shapes readers of the CLI's
/// subscription answer have seen: a `subs_usage` object naming each window,
/// or a list of windows with their lengths.
fn windows(root: &Value) -> Vec<Window> {
    let usage = ["subs_usage", "usage", "quota"]
        .iter()
        .map(|key| &root[key])
        .find(|value| value.is_object() || value.is_array())
        .unwrap_or(&Value::Null);
    let mut found = Vec::new();
    if let Some(list) = usage.as_array().or_else(|| usage["windows"].as_array()) {
        for item in list {
            let seconds =
                number(item, &["window_seconds", "duration_seconds", "seconds"]).or_else(|| {
                    number(item, &["window_hours", "duration_hours"]).map(|hours| hours * 3600.0)
                });
            if let Some(window) = window(item, seconds) {
                found.push(window);
            }
        }
        return found;
    }
    for (fields, seconds) in [
        (
            ["five_hour", "fiveHour", "5h", "session", "rolling"].as_slice(),
            18000.0,
        ),
        (["weekly", "week", "7d", "seven_day"].as_slice(), 604800.0),
    ] {
        if let Some(item) = fields
            .iter()
            .map(|field| &usage[field])
            .find(|value| value.is_object())
        {
            if let Some(window) = window(item, Some(seconds)) {
                found.push(window);
            }
        }
    }
    found
}

fn window(item: &Value, seconds: Option<f64>) -> Option<Window> {
    let seconds = seconds.filter(|seconds| *seconds > 0.0)?;
    let used = number(
        item,
        &["used_percent", "usedPercent", "percent", "used_percentage"],
    )?;
    let (key, name, short) = if seconds <= 18000.0 {
        ("five-hour", "5-hour limit", "5h")
    } else {
        ("weekly", "Weekly limit", "7d")
    };
    let reset = ["resets_at", "reset_at", "resetsAt", "resetAt"]
        .iter()
        .find_map(|field| reset_at(&item[field]))
        .map_or(Value::Null, |at| json!(at));
    Some((key.into(), name, short, seconds, used, reset))
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn number(item: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter()
        .find_map(|key| {
            item[key]
                .as_f64()
                .or_else(|| item[key].as_str()?.trim().parse().ok())
        })
        .filter(|value| value.is_finite() && *value >= 0.0)
}

/// A reset as RFC 3339: the answer's own string, or an epoch in seconds or
/// milliseconds.
fn reset_at(value: &Value) -> Option<String> {
    if let Some(raw) = value.as_str() {
        if let Ok(at) = DateTime::parse_from_rfc3339(raw.trim()) {
            return Some(at.with_timezone(&Utc).to_rfc3339());
        }
    }
    let epoch = number(&json!({"at": value}), &["at"])?;
    let millis = if epoch > 10_000_000_000.0 {
        epoch
    } else {
        epoch * 1000.0
    };
    DateTime::<Utc>::from_timestamp_millis(millis as i64).map(|at| at.to_rfc3339())
}

#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
