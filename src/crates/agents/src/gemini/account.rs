//! Percentages from the English Usage limits pane. No account identifier
//! is exposed there, so never pool these readings with Antigravity.
use crate::account::{legacy_unresolved, status, Host, Provider, Reading, Unread};
use crate::iso;
use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveTime, TimeZone};
use serde_json::{json, Value};

pub static PROVIDER: Provider = Provider::new(super::ID, read);

fn read(host: &dyn Host) -> Result<Reading, Unread> {
    let value = host
        .native(super::ID, "UsageLimits", &Value::Null)
        .map_err(Unread::transient)?;
    parse(value.as_str().unwrap_or_default(), Local::now()).ok_or_else(|| {
        Unread::transient("Refresh Usage limits in Gemini Desktop (English interface).")
    })
}

fn parse(text: &str, now: DateTime<Local>) -> Option<Reading> {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let (before, usage) = normalized.split_once("Current usage ")?;
    let age = before.rsplit_once("Updated ")?.1.trim();
    let minutes = if age == "just now" {
        0
    } else {
        age.strip_suffix(" min ago")?.parse::<u32>().ok()?
    };
    let observed = now - chrono::Duration::minutes(minutes.into());
    let (current, weekly) = usage.split_once(" Weekly limit ")?;
    let mut reading = Reading::empty(super::ID);
    let id = legacy_unresolved(super::NAME, super::BUNDLE);
    let at = iso(observed.timestamp_millis());
    for (key, label, seconds, line) in [
        ("current", "Current usage", 18000, current),
        ("week", "Weekly limit", 604800, weekly),
    ] {
        let (percent, rest) = line.split_once("% used")?;
        let used = percent.parse::<u8>().ok().filter(|p| *p <= 100)?;
        let reset = reset_at(rest.trim(), observed, key == "week").and_then(iso);
        reading.quotas.push(json!({
            "id": format!("{id}/gemini:{key}"),
            "vendor": super::ID, "consumerSource": super::ID, "accountId": id,
            "name": label, "usedPercent": used, "resetAt": reset,
            "shortLabel": crate::naming::window_names::Period::from_seconds(Some(seconds as f64))
                .map(|p| p.short_name()),
            "windowDurationSeconds": seconds, "allModels": true,
            "observedAt": at, "status": status(used.into())
        }));
    }
    reading.account =
        Some(json!({"id":id,"provider":super::ID,"label":super::NAME,"checkedAt":at}));
    Some(reading)
}
fn reset_at(text: &str, observed: DateTime<Local>, weekly: bool) -> Option<i64> {
    let (day, time) = text.strip_prefix("Resets ")?.split_once("at ")?;
    let time = NaiveTime::parse_from_str(time.split_whitespace().next()?, "%H:%M").ok()?;
    let mut date = observed.date_naive();
    if weekly {
        let parse = |y| NaiveDate::parse_from_str(&format!("{} {y}", day.trim()), "%d %b %Y").ok();
        date = parse(observed.year())?;
        if date < observed.date_naive() {
            date = parse(observed.year() + 1)?;
        }
    } else if time < observed.time() {
        date = date.succ_opt()?;
    }
    let reset = Local.from_local_datetime(&date.and_time(time)).single()?;
    (reset > observed && reset - observed <= chrono::Duration::days(if weekly { 7 } else { 1 }))
        .then_some(reset.timestamp_millis())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gemini_usage_handles_midnight_and_new_year() {
        let now = Local
            .with_ymd_and_hms(2026, 12, 31, 20, 0, 0)
            .single()
            .unwrap();
        let s = "Updated just now Current usage 1% used Resets at 00:26
                 Weekly limit 0% used Resets 4 Jan at 00:26 Use AI credits";
        let reading = parse(s, now).unwrap();
        assert_eq!(reading.quotas[0]["usedPercent"], 1);
        assert_eq!(reading.quotas[1]["usedPercent"], 0);
        for (i, d) in [(0, 1), (1, 4)] {
            assert_eq!(
                reading.quotas[i]["resetAt"],
                iso(Local
                    .with_ymd_and_hms(2027, 1, d, 0, 26, 0)
                    .single()
                    .unwrap()
                    .timestamp_millis())
                .unwrap()
            );
        }
        assert!(parse(&s.replace("1%", "101%"), now).is_none());
        assert!(parse("Current usage", now).is_none());
    }
}
