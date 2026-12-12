//! TeleAgent points reader: obtains a session via Agent HUD's own web sign-in
//! window (`WebSignIn`), extracts the `operationToken` cookie as `X-Token`, and
//! calls `GET /meter/super-agent/user/portal/companyStore/userCenter` along with
//! the 7-day and 90-day spend endpoints. Never reads credentials stored by
//! another application.
use crate::account::{
    Host, HttpFailure, HttpRequest, Provider, Reading, Unread, WebSession, WebSignIn, WebSite,
    WEB_USER_AGENT,
};
use crate::l10n::tr;
use serde_json::Value;
use std::time::Duration;

mod reading;
mod spend;

use reading::parse;
use spend::recent_spend;

pub(super) const ORIGIN: &str = "https://agent.teleai.com.cn";
pub(super) const REFERER: &str =
    "https://agent.teleai.com.cn/meter/teleagent/user/portal/star-bill";
pub(super) const BASE: &str = "https://agent.teleai.com.cn/meter/super-agent";
const CENTER: &str = "/user/portal/companyStore/userCenter";
pub(super) const OVERVIEW: &str = "/user/portal/usage/stats/overview";
pub(super) const RECORDS: &str = "/user/portal/usage/stats/record";
/// Number of days included in the daily average spend window (inclusive of today).
pub(super) const SPEND_DAYS: i64 = 7;
/// Daily spend bar chart horizon on the statistics page (90 days).
pub(super) const HISTORY_DAYS: i64 = 90;
pub(super) const PAGE_SIZE: i64 = 100;
pub(super) const PAGE_LIMIT: i64 = 4;

const SITE: WebSite = WebSite {
    host: "agent.teleai.com.cn",
    name: "TeleAgent",
    sign_in: "https://agent.teleai.com.cn/meter/teleagent/user/portal/star-bill",
};

pub static WEB: WebSignIn = WebSignIn { sites: &[SITE] };

pub static PROVIDER: Provider = Provider {
    work_sources: &["teleagent"],
    web: Some(&WEB),
    ..Provider::new("teleagent", read)
};

pub fn read(host: &dyn Host) -> Result<Reading, Unread> {
    let Some(session) = host.web_session("teleagent", SITE.host) else {
        return Ok(Reading::empty("teleagent"));
    };
    let Some(token) = operation_token(&session.cookie) else {
        return Ok(Reading::empty("teleagent"));
    };
    let url = format!("{BASE}{CENTER}");
    let os = match host.os() {
        crate::Os::MacOs => "macOS",
        crate::Os::Windows => "Windows",
        crate::Os::Linux => "Linux",
    };
    let body = host
        .http_json(&HttpRequest {
            url: &url,
            secrets: &[("X-Token", &token), ("Cookie", &session.cookie)],
            headers: &[
                ("Accept", "application/json, text/plain, */*"),
                ("User-Agent", user_agent(&session)),
                ("Origin", ORIGIN),
                ("Referer", REFERER),
                ("X-OS-Type", os),
            ],
            body: None,
            timeout: Duration::from_secs(12),
        })
        .map_err(|failure| match failure {
            HttpFailure::Status(401 | 403) => signed_out(),
            HttpFailure::Unreachable => Unread::transient(tr!(
                "TeleAgent's points could not be reached; check the connection"
            )),
            other => other.unread(),
        })?;
    let payload = data(&body)?;
    // Spend statistics failures do not block the primary points balance display.
    let spend = recent_spend(host, &session, &token, os);
    parse(SITE.host, &payload, spend)
}

/// Extracts and percent-decodes `operationToken` (also accepting `operToken` and
/// `user_token`) from the `Cookie` header.
pub(super) fn operation_token(cookie: &str) -> Option<String> {
    for target in ["operationToken", "operToken", "user_token"] {
        for part in cookie.split(';') {
            let Some((name, raw)) = part.trim().split_once('=') else {
                continue;
            };
            if name.trim() == target {
                let decoded = percent_decode(raw.trim());
                let trimmed = decoded.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_owned());
                }
            }
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub(super) fn user_agent(session: &WebSession) -> &str {
    let agent = session.user_agent.trim();
    if agent.is_empty() {
        WEB_USER_AGENT
    } else {
        agent
    }
}

fn signed_out() -> Unread {
    Unread::SignedOut(tr!(
        "{{site}}'s sign-in in Agent HUD has ended. Sign in again on the agent's page under Settings > Quota, or below its quota in the HUD panel.",
        site = SITE.name
    ))
}

/// Unwraps `data` when `code` is 0 or 200; maps explicit sign-out or invalid-token
/// errors to `Unread::SignedOut`.
fn data(body: &Value) -> Result<Value, Unread> {
    let ok = body["code"] == 0 || body["code"] == 200 || body["success"] == true;
    if ok {
        return Ok(body["data"].clone());
    }
    let code = body["code"].as_i64().or_else(|| {
        body["code"]
            .as_str()
            .and_then(|text| text.trim().parse().ok())
    });
    let message = body["msg"]
        .as_str()
        .or_else(|| body["message"].as_str())
        .unwrap_or("")
        .trim();
    let lower = message.to_ascii_lowercase();
    if matches!(code, Some(401 | 403 | 4001))
        || message.contains("登录")
        || message.contains("令牌")
        || lower.contains("login")
        || lower.contains("token")
        || lower.contains("unauthorized")
    {
        return Err(signed_out());
    }
    if body["current_points_balance"].is_number() || body["activities"].is_array() {
        return Ok(body.clone());
    }
    Err(Unread::Failed(tr!(
        "TeleAgent's points have an unsupported format"
    )))
}

pub(super) fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.trim().trim_end_matches('%').parse().ok())
        .filter(|n| n.is_finite() && *n >= 0.0)
}

pub(super) fn label_text(value: &Value) -> Option<&str> {
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::fake::FakeHost;
    use crate::account::HttpFailure;
    use serde_json::json;

    const URL: &str =
        "https://agent.teleai.com.cn/meter/super-agent/user/portal/companyStore/userCenter";

    fn host_with(body: Result<Value, HttpFailure>) -> FakeHost {
        let mut host = FakeHost::new("/u").answer(URL, body);
        host.web_sessions.insert(
            format!("teleagent|{}", SITE.host),
            WebSession {
                host: SITE.host.into(),
                cookie: "operationToken=tok%2B123; uid=1".into(),
                user_agent: "TestBrowser/1.0".into(),
            },
        );
        host
    }

    #[test]
    fn the_points_balance_and_each_activity_are_read() {
        let body = json!({
            "code": 0,
            "data": {
                "plan_display_name": "免费版",
                "current_points_balance": 19575.06,
                "activities": [{
                    "name": "积分福利社",
                    "balance": 12875,
                    "remaining_activity_points": 19575.06,
                    "total_activity_points": 19700,
                    "usage_percent": "99.37%",
                    "expire_days": 18
                }]
            }
        });
        let host = host_with(Ok(body));
        let reading = read(&host).unwrap();
        assert!(reading.quotas.is_empty());
        assert_eq!(reading.billing.len(), 1);
        assert_eq!(reading.billing[0]["currency"], "credits");
        let group = &reading.billing[0]["pointsDetail"]["groups"][0];
        assert_eq!(group["total"], 19700.0);
        assert!((group["remaining"].as_f64().unwrap() - 19575.06).abs() < 0.001);
        assert!((group["percent"].as_f64().unwrap() - 99.37).abs() < 0.001);
        assert_eq!(group["grant"]["name"], "积分福利社");
        assert_eq!(group["grant"]["points"], 12875.0);
        assert_eq!(group["grant"]["expireDays"], 18);
        assert!(reading.billing[0]["pointsDetail"]["spent"].is_null());
    }

    #[test]
    fn the_recent_spend_is_a_daily_rate() {
        let today = chrono::Local::now().date_naive();
        let start = today - chrono::Duration::days(6);
        let overview = format!(
            "{BASE}{OVERVIEW}?startDate={}&endDate={}",
            start.format("%Y-%m-%d"),
            today.format("%Y-%m-%d")
        );
        let mut host = host_with(Ok(json!({
            "code": 0,
            "data": {
                "current_points_balance": 100,
                "activities": [{
                    "name": "积分福利社",
                    "remaining_activity_points": 80,
                    "total_activity_points": 100,
                    "usage_percent": "80%"
                }]
            }
        })));
        let history_start = today - chrono::Duration::days(HISTORY_DAYS - 1);
        let records = format!(
            "{BASE}{RECORDS}?startDate={}&endDate={}&page=1&pageSize={PAGE_SIZE}",
            history_start.format("%Y-%m-%d"),
            today.format("%Y-%m-%d")
        );
        host.web
            .insert(overview, Ok(json!({"code": 0, "data": {"pointsUsed": 70}})));
        host.web.insert(
            records,
            Ok(json!({
                "code": 0,
                "data": {
                    "total": 1,
                    "list": [{
                        "statTime": format!("{} 09:00:00", today.format("%Y-%m-%d")),
                        "totalUsage": 20
                    }]
                }
            })),
        );
        let reading = read(&host).unwrap();
        let detail = &reading.billing[0]["pointsDetail"];
        assert_eq!(detail["spent"]["days"], 7);
        assert!((detail["spent"]["perDay"].as_f64().unwrap() - 10.0).abs() < 0.001);
        let today_key = today.format("%Y-%m-%d").to_string();
        let today_row = detail["days"]
            .as_array()
            .unwrap()
            .iter()
            .find(|day| day["date"] == today_key)
            .unwrap();
        assert_eq!(today_row["points"], 20.0);
    }

    #[test]
    fn the_request_sends_operation_token_as_x_token_and_user_agent() {
        let host = host_with(Ok(json!({
            "code": 200,
            "data": {"current_points_balance": 1, "plan_display_name": "个人版"}
        })));
        read(&host).unwrap();
        let sent = host.sent.borrow();
        assert_eq!(sent[0].0[0].0, "X-Token");
        assert_eq!(sent[0].0[0].1, "tok+123");
        assert_eq!(sent[0].0[1].0, "Cookie");
        let headers = host.headers.borrow();
        assert!(headers[0]
            .iter()
            .any(|(k, v)| k == "User-Agent" && v == "TestBrowser/1.0"));
        assert!(host.read.borrow().is_empty(), "must not read local files");
    }

    #[test]
    fn without_web_session_or_operation_token_there_is_nothing_to_say() {
        let reading = read(&FakeHost::new("/u")).unwrap();
        assert!(reading.account.is_none() && reading.billing.is_empty());

        let mut host = FakeHost::new("/u");
        host.web_sessions.insert(
            format!("teleagent|{}", SITE.host),
            WebSession {
                host: SITE.host.into(),
                cookie: "other=1".into(),
                user_agent: "TestBrowser/1.0".into(),
            },
        );
        let reading = read(&host).unwrap();
        assert!(reading.account.is_none() && reading.billing.is_empty());
    }

    #[test]
    fn an_expired_sign_in_says_so() {
        let host = host_with(Err(HttpFailure::Status(401)));
        let Err(error) = read(&host) else {
            panic!("expired sign-in must return an error");
        };
        assert_eq!(error.kind(), "signedOut");

        let host_body = host_with(Ok(json!({"code": "4001", "message": "当前令牌是否存在"})));
        let Err(body_error) = read(&host_body) else {
            panic!("business code 4001 must return SignedOut");
        };
        assert_eq!(body_error.kind(), "signedOut");
    }
}
