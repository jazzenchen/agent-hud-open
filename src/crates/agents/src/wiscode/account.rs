//! Named model groups and windows from WisCode's own usage screen.
use crate::account::{status, Answer, Host, Provider, QuotaReading, Reading, Unread};
use crate::l10n::tr;
use chrono::DateTime;
use serde_json::{json, Number, Value};
use std::collections::HashSet;

pub static PROVIDER: Provider = Provider::new("wiscode", read);

fn read(host: &dyn Host) -> Result<Reading, Unread> {
    if !host
        .quota_reading(PROVIDER.id)
        .allows(QuotaReading::Official)
    {
        let mut reading = Reading::empty(PROVIDER.id);
        reading.notice = Some(crate::account::quota_reading::off_notice());
        return Ok(reading);
    }
    match host.wiscode_visible_quota() {
        Answer::Found(report) => normalize(&report),
        Answer::Missing => Err(Unread::Failed(tr!(
            "Open Settings → Usage in WisCode to read its current quotas."
        ))),
        Answer::Unsupported => Err(Unread::Failed(tr!(
            "WisCode's usage screen is unavailable to Agent HUD on this system."
        ))),
        Answer::Denied => Err(Unread::Failed(tr!(
            "Agent HUD could not access WisCode's usage screen."
        ))),
        Answer::Failed => Err(Unread::Failed(tr!(
            "WisCode's usage screen could not be read; retrying later."
        ))),
    }
}

fn normalize(report: &Value) -> Result<Reading, Unread> {
    let unsupported = || {
        Unread::Failed(tr!(
            "WisCode's usage screen did not report a recognized quota format."
        ))
    };
    let observed_at = rfc3339(&report["observedAt"]).ok_or_else(unsupported)?;
    let groups = report["groups"].as_array().ok_or_else(unsupported)?;
    let mut reading = Reading::empty(PROVIDER.id);
    let mut seen = HashSet::new();
    for group in groups {
        let Some(group_id) = group["id"].as_str() else {
            continue;
        };
        let group_name = match group_id {
            "360-intranet" => tr!("360 Intranet"),
            "360-extranet" => tr!("360 Extranet"),
            "wisgpt" => "WisGPT".into(),
            "thankmodel" => "ThankModel".into(),
            _ => continue,
        };
        let Some(windows) = group["windows"].as_array() else {
            continue;
        };
        for window in windows {
            if let Some((id, row)) = window_row(group_id, &group_name, window, observed_at) {
                if !seen.insert(id) {
                    return Err(unsupported());
                }
                reading.quotas.push(row);
            }
        }
    }
    if reading.quotas.is_empty() {
        return Err(unsupported());
    }
    Ok(reading)
}

fn window_row(
    group_id: &str,
    group: &str,
    window: &Value,
    observed_at: &str,
) -> Option<(String, Value)> {
    let window_id = window["id"].as_str()?;
    let (label, duration) = match window_id {
        "five-hour" => (tr!("5-hour limit"), Some(18_000)),
        "daily" => (tr!("Daily limit"), Some(86_400)),
        "weekly" => (tr!("Weekly limit"), Some(604_800)),
        "monthly" => (tr!("Monthly limit"), None),
        _ => return None,
    };
    let unit = window["unit"].as_str()?;
    if !matches!(unit, "credits" | "tokens") {
        return None;
    }
    let (used, used_number) = amount(&window["used"])?;
    let (capacity, capacity_number) = amount(&window["total"])?;
    let (remaining, remaining_number) = amount(&window["remaining"])?;
    if capacity <= 0.0 || (remaining - (capacity - used).max(0.0)).abs() > 1e-6 {
        return None;
    }
    let percent = used / capacity * 100.0;
    let reset_at = rfc3339(&window["resetsAt"]);
    let name = format!("{group} · {label}");
    let id = format!("wiscode:{group_id}:{window_id}:{unit}");
    let row = json!({
        "id": id,
        "vendor": PROVIDER.id,
        "account": null,
        "name": name,
        "shortLabel": name,
        "allModels": false,
        "usedPercent": percent,
        "resetAt": reset_at,
        "windowDurationSeconds": duration,
        "status": status(percent),
        "observedAt": observed_at,
        "nativeUsage": {
            "used": used_number,
            "capacity": capacity_number,
            "remaining": remaining_number,
            "unit": unit,
        },
    });
    Some((id, row))
}

fn rfc3339(value: &Value) -> Option<&str> {
    let text = value.as_str()?;
    DateTime::parse_from_rfc3339(text).ok()?;
    Some(text)
}

fn amount(value: &Value) -> Option<(f64, &Number)> {
    let number = value.as_number()?;
    let amount = number.as_f64()?;
    (0.0..=9_007_199_254_740_991.0)
        .contains(&amount)
        .then_some((amount, number))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBSERVED: &str = "2026-11-26T16:01:02+08:00";

    fn group(id: &str, windows: Vec<Value>) -> Value {
        json!({"id": id, "label": "unexpected account identifier", "windows": windows})
    }

    fn report(groups: Vec<Value>) -> Value {
        json!({"observedAt": OBSERVED, "groups": groups})
    }

    #[test]
    fn native_windows_keep_group_unit_timestamp_and_exact_amounts() {
        let reading = normalize(&report(vec![
            group("360-intranet", vec![
                json!({"id":"five-hour", "unit":"credits", "used":0, "total":200, "remaining":200, "resetsAt":null}),
                json!({"id":"monthly", "unit":"credits", "used":12.5, "total":200, "remaining":187.5, "expiresAt":"2026-12-30T09:01:02+08:00"}),
            ]),
            group("wisgpt", vec![
                json!({"id":"daily", "unit":"tokens", "used":202, "total":1000, "remaining":798, "resetsAt":"2026-11-27T00:00:00+08:00"}),
            ]),
        ])).unwrap();
        assert_eq!(reading.provider, "wiscode");
        assert!(reading.account.is_none());
        assert_eq!(reading.quotas.len(), 3);
        let [short, monthly, daily]: &[Value; 3] = reading.quotas.as_slice().try_into().unwrap();
        assert_eq!(short["id"], "wiscode:360-intranet:five-hour:credits");
        assert_eq!(short["observedAt"], OBSERVED);
        assert_eq!(short["usedPercent"], 0.0);
        assert_eq!(
            short["nativeUsage"],
            json!({"used":0, "capacity":200, "remaining":200, "unit":"credits"})
        );
        assert_eq!(short["allModels"], false);
        assert!(short["consumerSource"].is_null());
        assert_eq!(monthly["nativeUsage"]["remaining"], 187.5);
        assert!(monthly["resetAt"].is_null());
        assert!(monthly["windowDurationSeconds"].is_null());
        assert_eq!(daily["resetAt"], "2026-11-27T00:00:00+08:00");
        assert_eq!(
            daily["nativeUsage"],
            json!({"used":202, "capacity":1000, "remaining":798, "unit":"tokens"})
        );
        assert!(!daily.to_string().contains("unexpected account identifier"));
    }

    #[test]
    fn refuses_unknown_groups_rounded_units_conflicts_and_incomplete_amounts() {
        let valid =
            json!({"id":"weekly", "unit":"credits", "used":60, "total":200, "remaining":140});
        assert!(normalize(&report(vec![group("unknown", vec![valid.clone()])])).is_err());
        assert!(normalize(&report(vec![group(
            "360-intranet",
            vec![valid.clone(), valid.clone()]
        )]))
        .is_err());
        for (field, bad) in [
            ("used", json!(null)),
            ("unit", json!("quota")),
            ("id", json!("hourly")),
            ("remaining", json!(100)),
            ("remaining", json!("140")),
            ("used", json!(-2)),
            ("total", json!(0)),
        ] {
            let mut window = valid.clone();
            window[field] = bad;
            assert!(normalize(&report(vec![group("360-intranet", vec![window])])).is_err());
        }
        let mut data = report(vec![group("360-intranet", vec![valid])]);
        data["observedAt"] = json!("no capture timestamp");
        assert!(normalize(&data).is_err());
    }
}
