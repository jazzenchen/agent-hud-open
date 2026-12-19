//! ZCode's (`id: "zcode"`) read-only local account reader.
//! Opens `~/.zcode/v2/credentials.json` (`enc:v1:` and `enc:v2:` AES-256-GCM credentials)
//! in memory, reads the coding plans it holds a sign-in for (`coding_plan`) and the
//! start plan's balance from `https://zcode.z.ai/api/v1/zcode-plan/billing/balance`.
use crate::account::{
    account_id, append_notice, merge, names_none, read_json_bounded, status, Answer, Host,
    HttpFailure, HttpRequest, Provider, Reading, Unread,
};
use crate::l10n::tr;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::time::Duration;

mod coding_plan;
mod credentials;
use credentials::{detect_version, extract_profile, str_field, v2_dir, Opener, MAX_JSON};

const BALANCE_URL: &str = "https://zcode.z.ai/api/v1/zcode-plan/billing/balance";
/// Where ZCode 4 keeps the device it names in its requests: `deviceMid`.
const DEVICE_STATE: &str = "telemetry-state.json";

pub static PROVIDER: Provider = Provider {
    work_sources: &["zcode"],
    ..Provider::new("zcode", read)
};

pub fn read(host: &dyn Host) -> Result<Reading, Unread> {
    let creds_path = v2_dir(host).join("credentials.json");
    let creds = match read_json_bounded(host, &creds_path, MAX_JSON) {
        Answer::Found(v) => v,
        Answer::Missing => return Ok(Reading::empty("zcode")),
        Answer::Denied => {
            return Err(tr!("Permission denied reading ZCode's local credentials.").into())
        }
        _ => return Err(auth_format().into()),
    };
    let opener = Opener::new(host, creds_path);
    let Some(raw_token) = creds.get("zcodejwttoken").and_then(Value::as_str) else {
        return Ok(Reading::empty("zcode"));
    };
    if raw_token.trim().is_empty() {
        return Ok(Reading::empty("zcode"));
    }
    let jwt = opener.open(raw_token)?;
    if jwt.trim().is_empty() {
        return Ok(Reading::empty("zcode"));
    }

    let (uid, email, name) = extract_profile(&creds, &opener, &jwt);
    let (uid, email, name) = (uid.as_deref(), email.as_deref(), name.as_deref());
    let (mut reading, mut failures) = coding_plan::read(host, &creds, &opener, uid, email, name)?;
    // An account can hold a coding plan and the start plan: both are shown.
    // A plan's sign-in is independent of the start plan's sign-in. Try both,
    // unless the engine stops the reading between requests.
    if host.cancelled() {
        return Err(tr!("Account reading was stopped").into());
    }
    let planned = !names_none(&reading);
    match start_plan(host, &jwt, uid, email, name) {
        Ok(found) if !planned || !found.quotas.is_empty() => merge(&mut reading, found),
        Ok(_) => {}
        Err(unread) => failures.push(unread),
    }
    if names_none(&reading) {
        // Report an ended sign-in only when no account could be read.
        if let Some(unread) = failures
            .iter()
            .find(|unread| matches!(unread, Unread::SignedOut(_)))
        {
            return Err(unread.clone());
        }
        if let Some(unread) = Unread::combined(failures) {
            return Err(unread);
        }
        return Ok(reading);
    }
    let mut transient = Vec::new();
    for unread in failures {
        match unread {
            Unread::SignedOut(notice) => append_notice(&mut reading, notice),
            Unread::Transient { .. } => transient.push(unread),
            Unread::Failed(_) => {}
        }
    }
    // A temporary failure must not replace the last complete reading with
    // only the accounts we could reach this time.
    reading.failure = Unread::combined(transient);
    Ok(reading)
}

/// The start plan's balance, as ZCode's own usage page reads it. The service
/// asks which device asks: ZCode names its own in `X-Device-Mid`, and without
/// one it answers HTTP 400, "Invalid request parameters", whatever else is sent.
fn start_plan(
    host: &dyn Host,
    jwt: &str,
    uid: Option<&str>,
    email: Option<&str>,
    name: Option<&str>,
) -> Result<Reading, Unread> {
    let version = detect_version(host);
    let url = format!("{BALANCE_URL}?app_version={version}");
    let bearer = format!("Bearer {}", jwt.trim());
    let device = device_id(host);
    let mut headers = vec![("Accept", "application/json")];
    if let Some(device) = device.as_deref() {
        headers.push(("X-Device-Mid", device));
    }
    let body = host
        .http_json(&HttpRequest {
            url: &url,
            secrets: &[("Authorization", &bearer)],
            // ZCode 4 names only its sign-in, its version and its device: the
            // service refuses the browser and ZCode headers 3.x accepted.
            headers: &headers,
            body: None,
            timeout: Duration::from_secs(15),
        })
        .map_err(|failure| match failure {
            HttpFailure::Status(401 | 403) => Unread::SignedOut(tr!(
                "ZCode's start plan sign-in has ended; sign in again in ZCode."
            )),
            other => other.unread(),
        })?;
    parse_balance(&body, uid, email, name)
}

/// The device ZCode names in its requests, from the file it keeps it in.
fn device_id(host: &dyn Host) -> Option<String> {
    match read_json_bounded(host, &v2_dir(host).join(DEVICE_STATE), 64 * 1024) {
        Answer::Found(state) => str_field(&state["deviceMid"]),
        _ => None,
    }
}

fn parse_balance(
    root: &Value,
    uid: Option<&str>,
    email: Option<&str>,
    name: Option<&str>,
) -> Result<Reading, Unread> {
    if root["success"] == false {
        return Err(format_err());
    }
    if let Some(code) = root["code"].as_i64() {
        if code != 0 && code != 200 {
            return Err(format_err());
        }
    }
    let data = root.get("data").filter(|d| d.is_object()).unwrap_or(root);
    let plans = data["plans"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let plan = plans
        .iter()
        .find(|p| p["status"] == "active")
        .or_else(|| plans.first())
        .and_then(|p| {
            str_field(&p["name"])
                .or_else(|| str_field(&p["plan_name"]))
                .or_else(|| str_field(&p["plan_id"]))
        });

    let id = account_id("zcode", &[uid.or(email).unwrap_or("zcode")]);
    let label = email.or(name).unwrap_or("ZCode").to_owned();
    // As a coding plan's windows do, each row names its plan, so the panel
    // tells the start plan's account from a coding plan's shown beside it.
    let owner = plan.clone().unwrap_or_else(|| label.clone());

    let mut reading = Reading::empty("zcode");
    let balances = data["balances"].as_array().ok_or_else(format_err)?;
    for (idx, item) in balances.iter().enumerate() {
        let total = num(item
            .get("total_units")
            .or_else(|| item.get("total_balance"))
            .or_else(|| item.get("total")));
        let Some(total) = total.filter(|&t| t > 0.0) else {
            continue;
        };
        let used = num(item
            .get("used_units")
            .or_else(|| item.get("used_balance"))
            .or_else(|| item.get("used")))
        .or_else(|| {
            let rem = num(item
                .get("remaining_units")
                .or_else(|| item.get("available_units"))
                .or_else(|| item.get("remaining_balance")))?;
            Some((total - rem).max(0.0))
        })
        .unwrap_or(0.0);
        let share = (used / total * 100.0).clamp(0.0, 100.0);
        let title = str_field(&item["show_name"])
            .or_else(|| models(&item["capabilities"]))
            .or_else(|| str_field(&item["name"]))
            .or_else(|| str_field(&item["cycle_type"]))
            .unwrap_or_else(|| "Plan balance".into());
        let unit = match item["unit_type"].as_str().map(str::trim) {
            Some("token") => "tokens".to_owned(),
            Some(other) if !other.is_empty() => other.to_owned(),
            _ => "units".to_owned(),
        };
        let reset = parse_reset(
            item.get("period_end")
                .or_else(|| item.get("expires_at"))
                .or_else(|| item.get("next_reset_time")),
        );
        let suffix = if balances.len() == 1 {
            "balance".into()
        } else {
            format!("balance-{idx}")
        };
        reading.quotas.push(json!({
            "id": format!("{id}:{suffix}"),
            "vendor": "zcode",
            "consumerSource": "zcode",
            "accountId": id,
            "account": owner,
            "name": title,
            "shortLabel": title,
            "usedPercent": share,
            "resetAt": reset,
            "allModels": true,
            "status": status(share),
            "nativeUsage": {"used": used, "capacity": total, "unit": unit},
        }));
    }
    if reading.quotas.is_empty() {
        reading.notice = Some(tr!(
            "ZCode reports no active plan allowance for this account."
        ));
    }
    let mut acc = json!({
        "id": id,
        "provider": "zcode",
        "label": label,
        "plan": plan,
        "checkedAt": Utc::now().to_rfc3339(),
        "signIn": "local",
    });
    if let Some(email) = email {
        acc["email"] = json!(email);
    }
    reading.account = Some(acc);
    Ok(reading)
}

fn num(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
    .filter(|n| n.is_finite() && *n >= 0.0)
}

/// The models a balance is for, as ZCode's capabilities name them (`model:glm-5.4`).
fn models(capabilities: &Value) -> Option<String> {
    let names = capabilities
        .as_array()?
        .iter()
        .filter_map(|capability| capability.as_str())
        .filter_map(|capability| capability.strip_prefix("model:"))
        .filter(|model| !model.is_empty())
        .collect::<Vec<_>>();
    (!names.is_empty()).then(|| names.join(", "))
}

fn parse_reset(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::Number(n) => n.as_i64().filter(|&at| at > 0).and_then(|at| {
            let ms = if at > 10_000_000_000 { at } else { at * 1000 };
            DateTime::<Utc>::from_timestamp_millis(ms)
        }),
        Value::String(s) => s
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|&at| at > 0)
            .and_then(|at| {
                let ms = if at > 10_000_000_000 { at } else { at * 1000 };
                DateTime::<Utc>::from_timestamp_millis(ms)
            })
            .or_else(|| {
                DateTime::parse_from_rfc3339(s.trim())
                    .ok()
                    .map(|d| d.with_timezone(&Utc))
            }),
        _ => None,
    }
    .map(|at| at.to_rfc3339())
}

fn auth_format() -> String {
    tr!("ZCode credentials have an unsupported format.")
}

fn format_err() -> Unread {
    Unread::from(tr!("ZCode's balance response has an unsupported format."))
}

#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
