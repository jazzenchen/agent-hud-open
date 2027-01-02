//! Read-only TRAE CN per-turn token usage through the application's own
//! commercial endpoint. Only a HUD-known 24-character message id is accepted;
//! authentication stays inside the existing local-auth helper. No body,
//! credential or user identity is returned or logged by this module.
use super::byte_crypto::read_local_auth;
use super::entitlements::{post_local, LOCAL_UA};
use super::CHINA;
use crate::account::{Host, HttpFailure, Unread};
use serde::Serialize;
use serde_json::{json, Value};

const USAGE_PATH: &str = "/api/v1/commercial/get_session_usage";
const AGENT_HOST: &str = "https://trae-api-cn.mchost.guru";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TokenUsage {
    pub input_token: Option<u64>,
    pub output_token: Option<u64>,
    pub cache_read_token: Option<u64>,
    pub cache_write_token: Option<u64>,
}
impl TokenUsage {
    pub(super) fn any(&self) -> bool {
        self.input_token.is_some()
            || self.output_token.is_some()
            || self.cache_read_token.is_some()
            || self.cache_write_token.is_some()
    }
}

/// Values exactly as the service reports them per usage group and, when
/// present, in a top-level `extra_info`. The caller prefers the top level and
/// never adds the top level and a group together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SessionUsage {
    pub groups: Vec<TokenUsage>,
    pub extra_info: Option<TokenUsage>,
}

fn checked_native(native: &str) -> Result<&str, Unread> {
    if native.len() == 24
        && native
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    {
        Ok(native)
    } else {
        Err(Unread::from(
            "TRAE CN usage needs a 24-character message id.",
        ))
    }
}

fn count(value: &Value) -> Option<u64> {
    if let Some(value) = value.as_u64() {
        return Some(value);
    }
    if let Some(value) = value.as_i64().filter(|value| *value >= 0) {
        return u64::try_from(value).ok();
    }
    value
        .as_f64()
        .filter(|value| value.is_finite() && *value >= 0.0 && value.fract() == 0.0)
        .and_then(|value| u64::try_from(value as u128).ok())
}

fn metric_usage(value: &Value) -> TokenUsage {
    TokenUsage {
        input_token: value.get("input_token").and_then(count),
        output_token: value.get("output_token").and_then(count),
        cache_read_token: value.get("cache_read_token").and_then(count),
        cache_write_token: value.get("cache_write_token").and_then(count),
    }
}

fn business_code(body: &Value) -> Option<i64> {
    body.get("code").and_then(|code| {
        code.as_i64()
            .or_else(|| code.as_str().and_then(|text| text.trim().parse().ok()))
    })
}

fn code_ok(code: Option<i64>) -> bool {
    code.is_none_or(|code| code == 0)
}

fn session_of<'a>(body: &'a Value, native: &str) -> Option<&'a Value> {
    let data = body
        .get("data")
        .filter(|value| value.is_object())
        .unwrap_or(body);
    let Some(group) = data.get("user_usage_group_by_session") else {
        return Some(data);
    };
    match group {
        Value::Object(_) => Some(group),
        Value::Array(items) => items
            .iter()
            .find(|item| item.get("session_id").and_then(Value::as_str) == Some(native)),
        _ => None,
    }
}

fn usage_from_body(body: &Value, native: &str) -> Option<SessionUsage> {
    if !code_ok(business_code(body)) {
        return None;
    }
    let data = body
        .get("data")
        .filter(|value| value.is_object())
        .unwrap_or(body);
    let session = session_of(body, native)?;
    if session.get("session_id").and_then(Value::as_str) != Some(native) {
        return None;
    }
    let details = session
        .get("usage_group_details")
        .or_else(|| data.get("usage_group_details"))
        .or_else(|| body.get("usage_group_details"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let groups = details
        .iter()
        .map(|detail| detail.get("extra_info").unwrap_or(detail))
        .map(metric_usage)
        .filter(TokenUsage::any)
        .collect::<Vec<_>>();
    let extra = session
        .get("extra_info")
        .or_else(|| data.get("extra_info"))
        .or_else(|| body.get("extra_info"))
        .map(metric_usage)
        .filter(TokenUsage::any);
    (extra.is_some() || !groups.is_empty()).then_some(SessionUsage {
        groups,
        extra_info: extra,
    })
}

enum FetchFailure {
    Auth(Unread),
    Http(HttpFailure),
}

fn fetch_body(host: &dyn Host, native: &str) -> Result<Option<Value>, FetchFailure> {
    let Some(auth) =
        read_local_auth(host, CHINA.dirs, CHINA.site.name).map_err(FetchFailure::Auth)?
    else {
        return Ok(None);
    };
    let authorization = format!("Cloud-IDE-JWT {}", auth.token);
    let headers = [
        ("Accept", "application/json, text/plain, */*"),
        ("User-Agent", LOCAL_UA),
    ];
    let body = post_local(
        host,
        &format!("{AGENT_HOST}{USAGE_PATH}"),
        &authorization,
        &headers,
        &json!({"session_id": native}),
    )
    .map_err(FetchFailure::Http)?;
    Ok(Some(body))
}

/// Read the app's commercial per-session usage for one HUD-known message id.
/// `Ok(None)` means no saved local sign-in, a non-zero business code, a
/// mismatched/missing session id, or no recognized token fields; only a
/// matching response with at least one token value is returned.
pub fn read_session_usage(
    host: &dyn Host,
    native_id: &str,
) -> Result<Option<SessionUsage>, Unread> {
    let native = checked_native(native_id)?;
    let body = match fetch_body(host, native) {
        Ok(Some(body)) => body,
        Ok(None) => return Ok(None),
        Err(FetchFailure::Auth(why)) => return Err(why),
        Err(FetchFailure::Http(failure)) => return Err(failure.unread()),
    };
    Ok(usage_from_body(&body, native))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::fake::FakeHost;
    use crate::account::Answer;
    use serde_json::json;

    const ID: &str = "0123456789abcdef01234567";
    const URL: &str = "https://trae-api-cn.mchost.guru/api/v1/commercial/get_session_usage";

    #[test]
    fn exact_match_reads_groups_and_top_level_separately_without_adding_them() {
        let same = json!({
            "input_token": 1_200,
            "output_token": 34,
            "cache_read_token": 0,
            "cache_write_token": 0
        });
        let body = json!({"code": 0, "data": {"user_usage_group_by_session": {
            "session_id": ID,
            "extra_info": same.clone(),
            "usage_group_details": [{"extra_info": same}]
        }}});
        let usage = usage_from_body(&body, ID).unwrap();
        assert_eq!(usage.extra_info.as_ref().unwrap().input_token, Some(1_200));
        assert_eq!(usage.extra_info.as_ref().unwrap().output_token, Some(34));
        assert_eq!(usage.groups.len(), 1);
        assert_eq!(usage.groups[0].input_token, Some(1_200));
        assert_eq!(usage.groups[0].cache_write_token, Some(0));

        for wrong in [
            json!({"code": 0, "data": {"user_usage_group_by_session": {
                "session_id": "aaaaaaaaaaaaaaaaaaaaaaaa",
                "extra_info": {"input_token": 5}
            }}}),
            json!({"code": 7, "data": {"user_usage_group_by_session": {
                "session_id": ID, "extra_info": {"input_token": 5}
            }}}),
            json!({"code": 0, "data": {"user_usage_group_by_session": {
                "session_id": ID, "extra_info": {"credits_float": 9.5}
            }}}),
        ] {
            assert!(usage_from_body(&wrong, ID).is_none());
        }
    }

    #[test]
    fn request_uses_fixed_agent_host_existing_auth_and_exact_body_without_leaking() {
        let home = std::env::temp_dir().join("agent-hud-trae-usage-fixture");
        let mut host = FakeHost::new(home.to_str().unwrap());
        let storage = home.join("AppData/Trae CN/User/globalStorage/storage.json");
        host.files.insert(
            storage,
            Answer::Found(
                json!({"iCubeAuthInfo://icube.cloudide": {
                    "token": "fixture-usage-jwt",
                    "userId": "fixture-user"
                }})
                .to_string()
                .into_bytes(),
            ),
        );
        host.web_for.insert(
            (URL.into(), "Cloud-IDE-JWT fixture-usage-jwt".into()),
            Ok(json!({
                "code": 0,
                "data": {"user_usage_group_by_session": {
                    "session_id": ID,
                    "usage_group_details": [
                        {"extra_info": {"input_token": 11, "output_token": 6, "cache_read_token": 3, "cache_write_token": 2}}
                    ]
                }}
            })),
        );
        let usage = read_session_usage(&host, ID).unwrap().unwrap();
        assert_eq!(host.asked.borrow().len(), 1);
        assert_eq!(host.asked.borrow()[0].0.as_str(), URL);
        assert_eq!(
            host.asked.borrow()[0].1.as_deref(),
            Some("Cloud-IDE-JWT fixture-usage-jwt")
        );
        assert_eq!(host.sent.borrow()[0].1, Some(json!({"session_id": ID})));
        assert_eq!(usage.groups[0].input_token, Some(11));
        assert_eq!(usage.groups[0].output_token, Some(6));
        assert_eq!(usage.groups[0].cache_read_token, Some(3));
        assert_eq!(usage.groups[0].cache_write_token, Some(2));
        let serialized = serde_json::to_string(&usage).unwrap();
        assert!(!serialized.contains("fixture-usage-jwt"));
        assert!(!serialized.contains("fixture-user"));
    }

    #[test]
    fn invalid_session_ids_never_make_a_request_and_http_failure_is_an_error() {
        let home = std::env::temp_dir().join("agent-hud-trae-usage-failure");
        let mut host = FakeHost::new(home.to_str().unwrap());
        let storage = home.join("AppData/Trae CN/User/globalStorage/storage.json");
        host.files.insert(
            storage,
            Answer::Found(
                json!({"iCubeAuthInfo://icube.cloudide": {
                    "token": "fixture-usage-jwt"
                }})
                .to_string()
                .into_bytes(),
            ),
        );
        assert!(read_session_usage(&host, "short").is_err());
        assert!(read_session_usage(&host, "trae-cn:0123456789abcdef01234567").is_err());
        assert!(host.asked.borrow().is_empty());
        host.web_for.insert(
            (URL.into(), "Cloud-IDE-JWT fixture-usage-jwt".into()),
            Err(HttpFailure::Status(404)),
        );
        let error = read_session_usage(&host, ID).unwrap_err();
        assert!(!error.reason().contains("fixture-usage-jwt"));
        assert!(!error.reason().contains("fixture-user"));
        assert_eq!(host.asked.borrow().len(), 1);
    }
}
