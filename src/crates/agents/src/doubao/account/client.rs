//! 豆包网页版会话请求构造与业务错误解析（纯 WebSignIn，不读取本地应用数据）。
use crate::account::{Host, HttpFailure, HttpRequest, Unread, WebSession, WEB_USER_AGENT};
use crate::l10n::tr;
use serde_json::Value;
use std::time::Duration;

pub(super) const ORIGIN: &str = "https://www.doubao.com";
const REFERER: &str = "https://www.doubao.com/chat/";
const WEB_QUERY: &str = "version_code=20800&language=zh&device_platform=web&aid=497858&real_aid=497858&pkg_type=release_version&region=CN&sys_region=CN&samantha_web=1&use-olympus-account=1&runtime=web";

/// 豆包网页版额度接口地址。
pub(super) fn endpoint(path: &str) -> String {
    format!("{ORIGIN}{path}?{WEB_QUERY}")
}

fn user_agent(session: &WebSession) -> &str {
    let agent = session.user_agent.trim();
    if agent.is_empty() {
        WEB_USER_AGENT
    } else {
        agent
    }
}

pub(super) fn signed_out() -> Unread {
    Unread::SignedOut(tr!(
        "{{site}}'s sign-in in Agent HUD has ended. Sign in again on the agent's page under Settings > Quota, or below its quota in the HUD panel.",
        site = "豆包"
    ))
}

/// 识别非成功业务码；登录过期转为 `SignedOut`，其他保留接口文案。
pub(super) fn refusal(body: &Value) -> Option<Unread> {
    let code = code_of(body)?;
    if code == 0 || code == 200 {
        return None;
    }
    let message = body["msg"]
        .as_str()
        .or_else(|| body["message"].as_str())
        .unwrap_or("")
        .trim();
    let signed_out_hit = code == 710_012_001
        || message.contains("登录")
        || message.to_ascii_lowercase().contains("login");
    if signed_out_hit {
        return Some(signed_out());
    }
    let reason = if message.is_empty() {
        tr!("Doubao did not return a quota")
    } else {
        message.to_owned()
    };
    Some(Unread::Failed(reason))
}

fn code_of(body: &Value) -> Option<i64> {
    match body.get("code")? {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

pub(super) fn post(
    host: &dyn Host,
    session: &WebSession,
    path: &str,
    body: Option<&Value>,
) -> Result<Value, Unread> {
    let url = endpoint(path);
    host.http_json(&HttpRequest {
        url: &url,
        secrets: &[("Cookie", &session.cookie)],
        headers: &[
            ("Accept", "application/json, text/plain, */*"),
            ("Origin", ORIGIN),
            ("Referer", REFERER),
            ("User-Agent", user_agent(session)),
            ("Agw-Js-Conv", "str"),
        ],
        body,
        timeout: Duration::from_secs(12),
    })
    .map_err(|failure| match failure {
        HttpFailure::Status(401 | 403) => signed_out(),
        HttpFailure::Unreachable => Unread::transient(tr!(
            "Doubao's quota could not be reached; check the connection"
        )),
        other => other.unread(),
    })
}
