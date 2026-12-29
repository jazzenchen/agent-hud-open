//! Personal Meta Muse. Only an explicit receipt from a fresh usage page.
//! No chat source, sign-in file, API endpoint or task signal.
use crate::account::{
    legacy_unresolved, status, Host, Provider, QuotaReading, Reading, Reported, Unread,
};
use crate::brand::{Brand, Engine, Kind, Sessions};
use crate::l10n::tr;
use crate::{Agent, Discovery, Location, PerOs, Support};
use serde_json::{json, Value};

const ID: &str = "muse";
const NAME: &str = "Meta Muse";
const FILE: &str = "muse-usage.opt-in";
const SCRIPT: &str = include_str!("usage.js");
const SOURCE: &str = "muse_usage_page";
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
        stale_notice: || tr("Waiting for Muse usage to update"),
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
            "Could not read Muse usage. Check your sign-in from the tray menu.",
        ))
    };
    if !enabled() {
        return Err(Unread::Failed(tr("Muse usage reading is disabled.")));
    }
    let mut report = host
        .usage_page(ID, SCRIPT, &|| !enabled())
        .filter(Value::is_object)
        .ok_or_else(unavailable)?;
    if !enabled() {
        return Err(Unread::Failed(tr("Muse usage reading is disabled.")));
    }
    if report["phase"] == "signed-out" {
        return Err(Unread::SignedOut(tr("Sign in to Muse from the tray menu.")));
    }
    let at = chrono::Utc::now().timestamp_millis();
    report["at"] = json!(at);
    parse(&report, at).ok_or_else(unavailable)
}

fn parse(v: &Value, now: i64) -> Option<Reading> {
    let at = v["at"].as_i64().filter(|n| *n > 0 && *n <= now)?;
    let observed = crate::iso(at)?;
    let stale = now - at > 300_000;
    let account = legacy_unresolved(NAME, "Muse");
    let mut r = Reading::empty(ID);
    r.account = Some(json!({"id":account,"provider":ID,"label":NAME,
        "source":SOURCE,"checkedAt":observed,"stale":stale}));
    let percent = |k: &str| v[k].as_f64().filter(|p| (0.0..=100.0).contains(p));
    let weekly = percent("week")?;
    let reset = v["weekReset"]
        .as_f64()
        .filter(|n| n.fract() == 0. && (0.0..=9_007_199_254_740_991.0).contains(n))
        .map(|n| n as i64)
        .filter(|t| *t > at && t - at <= 8 * 86_400_000)
        .and_then(crate::iso);
    let mut row = |key: &str, name: &str, p: f64, seconds: Option<i64>, reset: Option<String>| {
        r.quotas.push(json!({
            "id":format!("{account}/muse:{key}"),"windowKey":format!("muse:{key}"),
            "accountId":account,"vendor":ID,"consumerSource":ID,"source":SOURCE,
            "name":name,"shortLabel":if key == "week" {tr("Weekly")} else {tr("Extra")},
            "pool":key,"windowDurationSeconds":seconds,"resetAt":reset,
            "usedPercent":p,"observedAt":observed,"status":if stale {"stale"} else {status(p)}
        }));
    };
    row("week", &tr("Weekly limit"), weekly, Some(604800), reset);
    if let Some(p) = percent("extra") {
        let mut name = tr("Extra usage");
        if let (Some(n), Some(unit)) = (v["amount"].as_str(), v["unit"].as_str()) {
            if n.len() <= 16
                && n.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                && n.parse::<f64>().is_ok()
                && ["亿", "万", "B", "M", "K"].contains(&unit)
            {
                name = format!("{} · ≈ {n}{unit} {}", tr("Remaining"), tr("tokens"));
            }
        }
        row("extra", &name, p, None, None);
    }
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_or_unavailable_hosts_never_report_success() {
        let mut h = crate::account::fake::FakeHost::new("home");
        assert!(matches!(read(&h), Err(Unread::Failed(_))));
        h.os = crate::Os::Windows;
        assert!(matches!(read(&h), Err(Unread::Failed(_))));
        h.own.borrow_mut().insert(FILE.into(), b"1".to_vec());
        assert!(matches!(read(&h), Err(Unread::Transient { .. })));
        h.quota_levels.insert(ID.into(), QuotaReading::Off);
        assert!(matches!(read(&h), Err(Unread::Failed(_))));
        assert!(parse(&json!({"at":9,"week":101}), 10).is_none());
        let r=parse(&json!({"at":9,"week":0,"extra":25,"weekReset":120.0,"amount":"not a number","unit":"M"}),10).unwrap();
        assert!(r.quotas[0]["resetAt"].is_string());
        assert!(!r.quotas[1]["name"].as_str().unwrap().contains("number"));
    }
    #[test]
    fn native_windows_are_separate() {
        let v =
            json!({"week":0,"extra":99.9,"amount":"1.20","unit":"亿","at":1000,"weekReset":90000});
        let r = parse(&v, 1000).unwrap();
        assert_eq!(r.quotas[0]["usedPercent"], 0.0);
        assert!(r.quotas[1]["name"].as_str().unwrap().contains("≈ 1.20亿"));
        assert_eq!(r.quotas[1]["resetAt"], Value::Null);
        assert!(r.quotas[0]["resetAt"].is_string());
        assert_eq!(parse(&v, 400000).unwrap().quotas[1]["status"], "stale");
        assert!(parse(&v, 10).is_none());
        assert!(parse(&json!({"at":1}), 2).is_none());
        assert_eq!(
            parse(&json!({"at":1,"week":100}), 2).unwrap().quotas.len(),
            1
        );
    }
}
