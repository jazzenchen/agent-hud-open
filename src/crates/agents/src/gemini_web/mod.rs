//! Gemini Web usage. Only an explicit receipt from a fresh usage page.
//! No chat source, sign-in file, API endpoint or task signal.
use crate::account::{
    legacy_unresolved, status, Host, Provider, QuotaReading, Reading, Reported, Unread,
};
use crate::brand::{Brand, Engine, Kind, Sessions};
use crate::l10n::tr;
use crate::{Agent, Discovery, Location, PerOs, Support};
use serde_json::{json, Value};

const ID: &str = "gemini-web";
const NAME: &str = "Gemini Web";
const FILE: &str = "gemini-web-usage.opt-in";
const SCRIPT: &str = include_str!("usage.js");
const SOURCE: &str = "gemini_usage_page";
static DISCOVERY: Discovery = Discovery {
    settings: &[Location::home(&["AGENTHUD_DATA_DIR"], &[".agenthud"], FILE)],
    ..Discovery::NONE
};
pub static AGENT: Agent = Agent {
    id: ID,
    name: NAME,
    sessions: None,
    hooks: None,
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: None,
    sources: PerOs {
        macos: Support::Unsupported("No session source"),
        linux: Support::Unsupported("No session source"),
        windows: Support::Unsupported("Quota only"),
    },
    discovery: &DISCOVERY,
};
pub static BRAND: Brand = Brand {
    id: ID,
    name: NAME,
    engines: &[Engine {
        kind: Kind::Desktop,
        id: ID,
        name: NAME,
        found: &DISCOVERY,
        ways: &[],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[ID],
};
pub static PROVIDER: Provider = Provider {
    reported: Some(Reported {
        source: SOURCE,
        stale_after_seconds: 300,
        stale_notice: || tr("Waiting for Gemini Web usage to update"),
    }),
    ..Provider::new(ID, read)
};

fn read(host: &dyn Host) -> Result<Reading, Unread> {
    let enabled = || {
        host.os() == crate::Os::Windows
            && host.quota_reading(ID) == QuotaReading::Full
            && !host.cancelled()
            && host.read_own(FILE, 1).found().as_deref() == Some(b"1")
    };
    let unavailable = || {
        Unread::transient(tr(
            "Could not read Gemini Web usage. Check your sign-in from the tray menu.",
        ))
    };
    if !enabled() {
        return Err(Unread::Failed(tr("Gemini Web usage reading is disabled.")));
    }
    let report = host
        .usage_page(ID, SCRIPT, &|| !enabled())
        .filter(Value::is_object);
    if !enabled() {
        return Err(Unread::Failed(tr("Gemini Web usage reading is disabled.")));
    }
    let report = report.ok_or_else(unavailable)?;
    if report["phase"] == "signed-out" {
        return Err(Unread::SignedOut(tr(
            "Sign in to Gemini Web from the tray menu.",
        )));
    }
    parse(&report, chrono::Utc::now().timestamp_millis()).ok_or_else(unavailable)
}

// WebView2 may serialize an integer as a floating point value.
fn integer(v: &Value, max: i64) -> Option<i64> {
    let n = v.as_f64()?;
    (n.fract() == 0. && (0.0..=max as f64).contains(&n)).then_some(n as i64)
}

fn parse(v: &Value, now: i64) -> Option<Reading> {
    // Observe the new page locally, but honor any older update age shown.
    let minutes = if v["age"].is_null() {
        0
    } else {
        integer(&v["age"], 999)?
    };
    let observed = crate::iso(now.checked_sub(minutes * 60000)?)?;
    let stale = minutes >= 5;
    let id = legacy_unresolved(NAME, ID);
    let mut r = Reading::empty(ID);
    for (key, reset, label, seconds) in [
        ("current", "reset", "Current usage", 18000),
        ("week", "weekReset", "Weekly limit", 604800),
    ] {
        let used = integer(&v[key], 100)?;
        let reset = integer(&v[reset], 9_007_199_254_740_991)
            .filter(|t| {
                *t > now
                    && *t - now
                        <= if key == "week" {
                            8 * 86_400_000
                        } else {
                            6 * 3_600_000
                        }
            })
            .and_then(crate::iso);
        r.quotas.push(json!({
            "id":format!("{id}/{ID}:{key}"),"windowKey":format!("{ID}:{key}"),
            "vendor":ID,"consumerSource":ID,"accountId":id,"source":SOURCE,
            "name":tr(label),"usedPercent":used,"resetAt":reset,
            "shortLabel":crate::naming::window_names::Period::from_seconds(Some(seconds as f64))
                .map(|p|p.short_name()),
            "windowDurationSeconds":seconds,"allModels":true,
            "observedAt":observed,"status":if stale{"stale"}else{status(used as f64)}
        }));
    }
    r.account = Some(json!({"id":id,"provider":ID,"label":NAME,"source":SOURCE,
        "checkedAt":observed,"stale":stale}));
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neither_desktop_nor_muse_consent_enables_web_reading() {
        let mut h = crate::account::fake::FakeHost::new("home");
        h.os = crate::Os::Windows;
        h.own
            .borrow_mut()
            .insert("muse-usage.opt-in".into(), b"1".to_vec());
        assert!(matches!(read(&h), Err(Unread::Failed(_))));
        h.own.borrow_mut().insert(FILE.into(), b"1".to_vec());
        assert!(matches!(read(&h), Err(Unread::Transient { .. })));
        h.quota_levels.insert(ID.into(), QuotaReading::Off);
        assert!(matches!(read(&h), Err(Unread::Failed(_))));
    }
    #[test]
    fn web_age_and_window_identity_survive_zero_and_missing_reset() {
        let r = parse(
            &json!({"current":0.0,"week":100,"age":5.0,"weekReset":720000.0}),
            600000,
        )
        .unwrap();
        assert_eq!(r.quotas[0]["resetAt"], Value::Null);
        assert_eq!(r.quotas[1]["resetAt"], json!(crate::iso(720000)));
        assert_eq!(r.quotas[0]["usedPercent"], 0);
        assert_eq!(r.quotas[1]["usedPercent"], 100);
        assert_eq!(r.quotas[0]["observedAt"], json!(crate::iso(300000)));
        assert_eq!(r.quotas[1]["status"], "stale");
        let live = parse(
            &json!({"current":1,"week":0,"reset":1000,"weekReset":999999999}),
            600000,
        )
        .unwrap();
        assert!(live
            .quotas
            .iter()
            .all(|q| q["resetAt"].is_null() && q["vendor"] == ID));
        assert_eq!(
            live.account.unwrap()["checkedAt"],
            json!(crate::iso(600000))
        );
    }
    #[test]
    fn reject_incomplete_or_malformed_reports() {
        for bad in [
            json!({"week":2}),
            json!({"current":1}),
            json!({"current":0,"week":-1}),
            json!({"current":101,"week":0}),
            json!({"current":0,"week":0.5}),
            json!({"current":0,"week":3,"age":"0"}),
        ] {
            assert!(parse(&bad, 600000).is_none());
        }
    }
}
