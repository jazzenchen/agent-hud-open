//! Window names and periods shared by the three Antigravity quota reports.
use crate::naming::{vendor_windows, window_names::Period};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Pool<'a> {
    Carbon,
    Argon,
    Gemini(&'a str),
    ThirdParty,
    OtherGroup(&'a str),
    UnknownKey(&'a str),
}

pub(super) struct Bucket<'a> {
    pub pool: Pool<'a>,
    duration: Option<i32>,
}

fn window_seconds(tag: &str) -> Option<i32> {
    match tag.trim() {
        "5h" => Some(18_000),
        "weekly" => Some(604_800),
        _ => None,
    }
}

pub(super) fn classify<'a>(
    key: &'a str,
    group: Option<&'a str>,
    window: Option<&str>,
) -> Bucket<'a> {
    let key_lower = key.trim().to_ascii_lowercase();
    let mut parts = key_lower.rsplitn(2, ['-', '_']);
    let suffix = parts.next().unwrap_or_default();
    let inferred = window_seconds(suffix);
    let family = parts
        .next()
        .filter(|_| inferred.is_some())
        .unwrap_or(&key_lower);
    let duration = window
        .filter(|tag| !tag.trim().is_empty())
        .map_or(inferred, window_seconds);
    let name = group.unwrap_or_default().trim();
    let group_lower = name.to_ascii_lowercase();
    let has_word = |word| {
        group_lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|part| part == word)
    };
    let pool = match family {
        "gemini-carbon" => Pool::Carbon,
        "gemini-argon" => Pool::Argon,
        "3p" => Pool::ThirdParty,
        _ if has_word("carbon") => Pool::Carbon,
        _ if has_word("argon") => Pool::Argon,
        "gemini" if name.is_empty() => Pool::Gemini("Gemini"),
        "gemini" => Pool::Gemini(name),
        _ if group_lower.contains("gemini") => Pool::Gemini(name),
        _ if group_lower.contains("claude") || group_lower.contains("gpt") || has_word("3rd") => {
            Pool::ThirdParty
        }
        _ if group.is_some() => Pool::OtherGroup(if name.is_empty() { key } else { name }),
        _ => Pool::UnknownKey(key),
    };
    Bucket { pool, duration }
}

impl Bucket<'_> {
    fn word(&self) -> String {
        match self.pool {
            Pool::UnknownKey(key) => key.into(),
            Pool::Carbon => "Carbon".into(),
            Pool::Argon => "Argon".into(),
            Pool::ThirdParty => "3rd-party".into(),
            Pool::Gemini(name) | Pool::OtherGroup(name) => {
                vendor_windows::antigravity_group_word(name)
            }
        }
    }

    fn period(&self) -> Option<Period> {
        Period::from_seconds(self.duration.map(f64::from))
    }

    /// Status-line reports supply keys without the other reports' display names.
    pub fn name(&self) -> String {
        if let Pool::UnknownKey(key) = self.pool {
            return key.into();
        }
        let name = self.word();
        match self.period() {
            Some(period) => format!("{name} · {}", period.short_name()),
            None => name,
        }
    }

    pub fn apply(&self, row: &mut Value) {
        let word = self.word();
        // Windows of one pool stop together once one is spent (the HUD's
        // `open_windows`).
        row["pool"] = json!(&word);
        row["shortLabel"] = json!(match (self.pool, self.period()) {
            (Pool::UnknownKey(_), _) | (_, None) => word,
            (_, Some(period)) => format!("{word} {}", period.after_word()),
        });
        row["windowDurationSeconds"] = json!(self.duration);
        // The ledger recognizes Gemini as a family, but cannot tell which calls
        // spent Carbon or Argon. Only the aggregate pools have a model-family link.
        row["consumerSource"] = json!("antigravity");
        match self.pool {
            Pool::Gemini(_) => row["modelFamilies"] = json!(["gemini"]),
            Pool::ThirdParty => row["modelFamilies"] = json!(["claude", "gpt"]),
            _ => {}
        }
    }
}

pub(super) fn finish<'a>(rows: &mut [Value], mut pools: impl Iterator<Item = Pool<'a>>) {
    // An explicit group can cover all models. An unknown status-line key or a
    // named Gemini subpool cannot, even when it is the only pool reported.
    let all = matches!(
        pools.next(),
        Some(Pool::Gemini(_) | Pool::ThirdParty | Pool::OtherGroup(_))
    ) && pools.next().is_none();
    for row in rows {
        row["allModels"] = json!(all);
        if all {
            if let Some(period) = Period::from_seconds(row["windowDurationSeconds"].as_f64()) {
                row["shortLabel"] = json!(period.short_name());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::fake::FakeHost;
    use crate::antigravity::{cli, quotas, statusline};

    #[test]
    fn explicit_window_wins_and_only_complete_suffixes_supply_a_period() {
        assert_eq!(
            classify("gemini-carbon-weekly", None, Some("5h")).duration,
            Some(18_000)
        );
        assert_eq!(classify("3p_weekly", None, None).duration, Some(604_800));
        assert_eq!(classify("weekly-preview", None, None).duration, None);
        assert_eq!(classify("3p-weekly", None, Some("daily")).duration, None);
    }

    #[test]
    fn group_names_can_identify_a_pool_without_guessing_from_partial_words() {
        assert!(matches!(
            classify("5h", Some("Gemini Argon Models"), None).pool,
            Pool::Argon
        ));
        assert!(matches!(
            classify("gemini-carbonate-5h", None, None).pool,
            Pool::UnknownKey(_)
        ));
    }

    #[test]
    fn a_single_carbon_window_does_not_cover_every_gemini_call() {
        let bucket = classify("gemini-carbon-5h", None, None);
        let mut rows = [json!({})];
        bucket.apply(&mut rows[0]);
        finish(&mut rows, std::iter::once(bucket.pool));
        assert_eq!(rows[0]["shortLabel"], "Carbon 5h");
        assert_eq!(rows[0]["allModels"], false);
        assert!(rows[0]["modelFamilies"].is_null());
    }

    #[test]
    fn carbon_and_argon_keep_distinct_windows_in_all_three_quota_reports() {
        let home = std::env::temp_dir().join("agy-test");
        let mut host = FakeHost::new(&home.to_string_lossy());
        host.engine_output.insert(
            "usage".into(),
            vec![json!({
                "status": "SUCCESS", "command": {"name": "usage", "data": {"groups": [
                    {"name": "Gemini Models", "buckets": [
                        {"id": "gemini-argon-weekly", "remaining_fraction": 0.5},
                        {"id": "gemini-carbon-5h", "remaining_fraction": 0.75}
                    ]}
                ]}}
            })],
        );
        let cli = cli::read(&host, &home.join("agy")).unwrap().unwrap();
        let callback = statusline::parse(&json!({
            "email": "me@example.com", "observedAt": "2026-11-27T10:00:00Z",
            "quota": {
                "gemini-argon-weekly": {"remaining_fraction": 0.5},
                "gemini-carbon-5h": {"remaining_fraction": 0.75}
            }
        }))
        .unwrap();
        let summary = json!({"groups": [{"displayName": "Gemini Models", "buckets": [
            {"bucketId": "gemini-argon-weekly", "remainingFraction": 0.5},
            {"bucketId": "gemini-carbon-5h", "remainingFraction": 0.75}
        ]}]});
        let status = json!({"userStatus":{"cascadeModelConfigData":{"clientModelConfigs":[]}}});
        let service = quotas::parse("desktop", &status, &summary).unwrap();

        for reading in [cli, callback, service] {
            assert_eq!(reading.quotas.len(), 2);
            for (quota, (key, label, duration)) in reading.quotas.iter().zip([
                ("antigravity:gemini-argon-weekly", "Argon 7d", 604800),
                ("antigravity:gemini-carbon-5h", "Carbon 5h", 18000),
            ]) {
                assert_eq!(quota["windowKey"], key);
                assert_eq!(quota["shortLabel"], label);
                assert_eq!(quota["windowDurationSeconds"], duration);
                assert!(quota["modelFamilies"].is_null());
                assert_eq!(quota["consumerSource"], "antigravity");
                assert_eq!(quota["allModels"], false);
            }
        }
    }
}
