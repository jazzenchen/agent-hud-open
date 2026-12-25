//! Percentages from the Usage limits pane (English or Chinese). No account
//! identifier is exposed there, so never pool these readings with Antigravity.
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
        Unread::transient("Refresh Usage limits in Gemini Desktop (Settings → Usage limits).")
    })
}

fn parse(text: &str, now: DateTime<Local>) -> Option<Reading> {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    parse_english(&normalized, now).or_else(|| parse_chinese(&normalized, now))
}

fn parse_english(normalized: &str, now: DateTime<Local>) -> Option<Reading> {
    let (before, usage) = normalized.split_once("Current usage ")?;
    let age = before.rsplit_once("Updated ")?.1.trim();
    let minutes = if age == "just now" {
        0
    } else {
        age.strip_suffix(" min ago")?.parse::<u32>().ok()?
    };
    let observed = now - chrono::Duration::minutes(minutes.into());
    let (current, weekly) = usage.split_once(" Weekly limit ")?;
    let mut items = Vec::with_capacity(2);
    for (key, label, seconds, line) in [
        ("current", "Current usage", 18000, current),
        ("week", "Weekly limit", 604800, weekly),
    ] {
        let (percent, rest) = line.split_once("% used")?;
        let used = percent.trim().parse::<u8>().ok().filter(|p| *p <= 100)?;
        let reset = reset_at(rest.trim(), observed, key == "week").and_then(iso);
        items.push((key, label, seconds, used, reset));
    }
    Some(build_reading(observed, items))
}

fn parse_chinese(normalized: &str, now: DateTime<Local>) -> Option<Reading> {
    let (before, usage) = normalized.split_once("当前用量")?;
    let minutes = parse_chinese_age(before).unwrap_or(0);
    let observed = now - chrono::Duration::minutes(minutes.into());
    let (current, weekly) = usage.split_once("每周限额")?;
    let mut items = Vec::with_capacity(2);
    for (key, label, seconds, line) in [
        ("current", "Current usage", 18000, current),
        ("week", "Weekly limit", 604800, weekly),
    ] {
        let used = extract_chinese_percent(line)?;
        let reset = reset_at_chinese(line, observed, key == "week").and_then(iso);
        items.push((key, label, seconds, used, reset));
    }
    Some(build_reading(observed, items))
}

fn build_reading(
    observed: DateTime<Local>,
    items: Vec<(&str, &str, i64, u8, Option<String>)>,
) -> Reading {
    let mut reading = Reading::empty(super::ID);
    let id = legacy_unresolved(super::NAME, super::BUNDLE);
    let at = iso(observed.timestamp_millis());
    for (key, label, seconds, used, reset) in items {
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
    reading
}

fn parse_chinese_age(before: &str) -> Option<u32> {
    if before.contains("刚刚更新") {
        return Some(0);
    }
    let prefix = before.rsplit_once("分钟前更新")?.0.trim();
    let digits: String = prefix
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.parse::<u32>().ok()
}

fn extract_chinese_percent(segment: &str) -> Option<u8> {
    let (_, after) = segment.split_once("已使用")?;
    let trimmed = after.trim_start();
    let (num, _) = trimmed.split_once('%')?;
    num.trim().parse::<u8>().ok().filter(|p| *p <= 100)
}

fn parse_hhmm(raw: &str) -> Option<NaiveTime> {
    let (h, m) = raw.split_once(':')?;
    let hour: u32 = h.trim().parse().ok()?;
    let min_digits: String = m.chars().take_while(|c| c.is_ascii_digit()).collect();
    let min: u32 = min_digits.parse().ok()?;
    NaiveTime::from_hms_opt(hour, min, 0)
}

fn reset_at_chinese(segment: &str, observed: DateTime<Local>, weekly: bool) -> Option<i64> {
    let after = segment
        .split_once("重置时间：")
        .or_else(|| segment.split_once("重置时间:"))?
        .1
        .trim_start();
    let mut date = observed.date_naive();
    let time = if weekly {
        let (month_str, rest) = after.split_once('月')?;
        let (day_str, time_rest) = rest.split_once('日')?;
        let month: u32 = month_str.trim().parse().ok()?;
        let day: u32 = day_str.trim().parse().ok()?;
        let make = |y| NaiveDate::from_ymd_opt(y, month, day);
        date = make(observed.year())?;
        if date < observed.date_naive() {
            date = make(observed.year() + 1)?;
        }
        parse_hhmm(time_rest.trim_start())?
    } else {
        let t = parse_hhmm(after)?;
        if t < observed.time() {
            date = date.succ_opt()?;
        }
        t
    };
    let reset = Local.from_local_datetime(&date.and_time(time)).single()?;
    (reset > observed && reset - observed <= chrono::Duration::days(if weekly { 7 } else { 1 }))
        .then_some(reset.timestamp_millis())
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

    #[test]
    fn gemini_usage_parses_chinese_pane() {
        let now = Local
            .with_ymd_and_hms(2026, 12, 25, 16, 40, 0)
            .single()
            .unwrap();
        let s = "用量限额 刚刚更新 当前用量已使用 15%重置时间：19:31 当前用量 已使用 15% 每周限额重置时间：12月26日9:31已使用 44% 每周限额 已使用 44%";
        let reading = parse(s, now).unwrap();
        assert_eq!(reading.quotas[0]["usedPercent"], 15);
        assert_eq!(reading.quotas[1]["usedPercent"], 44);
        assert_eq!(
            reading.quotas[0]["resetAt"],
            iso(Local
                .with_ymd_and_hms(2026, 12, 25, 19, 31, 0)
                .single()
                .unwrap()
                .timestamp_millis())
            .unwrap()
        );
        assert_eq!(
            reading.quotas[1]["resetAt"],
            iso(Local
                .with_ymd_and_hms(2026, 12, 26, 9, 31, 0)
                .single()
                .unwrap()
                .timestamp_millis())
            .unwrap()
        );
    }
}
