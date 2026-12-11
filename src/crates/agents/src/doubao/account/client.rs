//! 豆包网页版会话请求构造与业务错误解析（纯 WebSignIn，不读取本地应用数据）。
use crate::account::{Host, HttpFailure, HttpRequest, Unread, WebSession, WEB_USER_AGENT};
use crate::l10n::tr;
use serde_json::Value;
use std::time::Duration;

pub(super) const ORIGIN: &str = "https://www.doubao.com";
const REFERER: &str = "https://www.doubao.com/chat/";
const WEB_QUERY: &str = "version_code=20800&language=zh&device_platform=web&aid=497858&real_aid=497858&pkg_type=release_version&region=CN&sys_region=CN&samantha_web=1&use-olympus-account=1&runtime=web";
const DESKTOP_QUERY: &str = "version_code=20800&language=zh&device_platform=web&doubao_device_platform=desktop&aid=582478&real_aid=582478&pkg_type=release_version&region=CN&sys_region=CN&samantha_web=1&web_platform=desktop&use-olympus-account=1&runtime=web&client_platform=pc_client";

#[derive(Clone, Copy)]
pub(super) enum ClientProfile {
    Web,
    Desktop,
}

/// 只有在拿到真实登录 Cookie 后才请求额度接口，避免登录窗口打开初期无效轮询。
pub(super) fn has_login_cookie(cookie: &str) -> bool {
    cookie.split(';').any(|part| {
        let Some((name, value)) = part.trim().split_once('=') else {
            return false;
        };
        let name = name.trim();
        let value = value.trim();
        !value.is_empty()
            && matches!(
                name,
                "sessionid" | "sessionid_ss" | "sid_tt" | "sid_ucp_v1" | "ssid_ucp_v1"
            )
    })
}

/// 由当前会话 Cookie 派生稳定的 19 位数字设备标识，满足网关对 `device_id` / `web_id` 的校验，
/// 不读取任何本地客户端文件。
pub(super) fn device_id(cookie: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in cookie.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let id = 7_000_000_000_000_000_000_u64 + (hash % 999_999_999_999_999_999_u64);
    id.to_string()
}

/// 豆包额度接口地址（带 `aid` 与 `device_id`/`web_id`/`tea_uuid`）。
pub(super) fn endpoint(path: &str, cookie: &str, profile: ClientProfile) -> String {
    let base = match profile {
        ClientProfile::Web => WEB_QUERY,
        ClientProfile::Desktop => DESKTOP_QUERY,
    };
    let id = device_id(cookie);
    format!("{ORIGIN}{path}?{base}&device_id={id}&web_id={id}&tea_uuid={id}")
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
    profile: ClientProfile,
) -> Result<Value, Unread> {
    let url = endpoint(path, &session.cookie, profile);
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
