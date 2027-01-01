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
use std::collections::BTreeSet;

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
///
/// `credits` is the real `credits_float` the service reports for this one
/// userMessageId (read, never estimated from tokens, context or characters).
/// It is kept beside the token readings, not turned into tokens.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SessionUsage {
    pub groups: Vec<TokenUsage>,
    pub extra_info: Option<TokenUsage>,
    pub credits: Option<f64>,
    /// The model name the service reports for this reading, only when every
    /// name it reports agrees. TRAE CN's metering reports `"Auto"` when no
    /// concrete routed model is disclosed; that native value is kept as
    /// `"Auto"` with `model_disclosed == false`, never turned into a made-up
    /// model id. A named receipt identifies the billed label, not proof of
    /// a manual selection or an individual backend invocation.
    pub model: Option<String>,
    pub model_disclosed: bool,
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

fn credits_of(value: &Value) -> Option<f64> {
    let credits = value.get("credits_float")?.as_f64()?;
    (credits.is_finite() && credits >= 0.0).then_some(credits)
}

/// A model name as the service reports it, only from explicit model fields.
/// `"Auto"` is kept as the service's own label (undisclosed routing); empty,
/// `"unknown"` and similar non-names are not a reading.
fn model_of(value: &Value) -> Option<String> {
    for key in [
        "model_name",
        "model",
        "model_id",
        "model_display_name",
        "model_code",
    ] {
        let Some(text) = value.get(key).and_then(Value::as_str) else {
            continue;
        };
        let name = text.trim();
        if name.is_empty() || name.len() > 64 {
            continue;
        }
        if !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-./:+ ".contains(&b))
        {
            continue;
        }
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "default" | "unknown" | "none" | "null" | "mixed"
        ) {
            continue;
        }
        return Some(name.to_owned());
    }
    None
}

/// Whether the receipt names a model beyond the native Auto label.
pub fn model_is_disclosed(name: &str) -> bool {
    !name.eq_ignore_ascii_case("auto")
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
        // Retain empty groups for cardinality. Dropping one could turn a
        // partial breakdown into an apparently complete single-group bill.
        .collect::<Vec<_>>();
    let extra = session
        .get("extra_info")
        .or_else(|| data.get("extra_info"))
        .or_else(|| body.get("extra_info"))
        .map(metric_usage)
        .filter(TokenUsage::any);
    let credits = credits_of(session);
    let mut names = BTreeSet::new();
    for detail in details {
        if let Some(name) = model_of(detail).or_else(|| detail.get("extra_info").and_then(model_of))
        {
            names.insert(name);
        }
    }
    if let Some(name) = model_of(session) {
        names.insert(name);
    }
    // Different names for one reading are never merged under one model
    // (case-insensitive agreement on one name is still one model).
    let names = names
        .into_iter()
        .map(|name| (name.to_ascii_lowercase(), name))
        .collect::<std::collections::BTreeMap<_, _>>();
    let model = if names.len() == 1 {
        names.into_values().next()
    } else {
        None
    };
    let model_disclosed = model.as_deref().is_some_and(model_is_disclosed);
    (extra.is_some() || groups.iter().any(TokenUsage::any)).then_some(SessionUsage {
        groups,
        extra_info: extra,
        credits,
        model,
        model_disclosed,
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
        assert_eq!(usage.credits, None);
        assert_eq!(usage.model, None);
        assert!(!usage.model_disclosed);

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
    fn a_real_model_is_kept_only_when_named_and_never_taken_from_auto() {
        let tokens = json!({"input_token": 10, "output_token": 2, "cache_read_token": 0, "cache_write_token": 0});
        let body = |name: &str| {
            json!({"code": 0, "data": {"user_usage_group_by_session": {
                "session_id": ID,
                "model_name": name,
                "extra_info": tokens.clone(),
                "usage_group_details": [{"model_name": name, "extra_info": tokens.clone()}]
            }}})
        };
        let concrete = usage_from_body(&body("claude-sonnet-4-5"), ID).unwrap();
        assert_eq!(concrete.model.as_deref(), Some("claude-sonnet-4-5"));
        assert!(concrete.model_disclosed);
        // The service's own Auto label is kept as "Auto", flagged undisclosed.
        for auto in ["Auto", "auto"] {
            let reading = usage_from_body(&body(auto), ID).unwrap();
            assert_eq!(reading.model.as_deref(), Some(auto));
            assert!(!reading.model_disclosed);
        }
        for strategy in ["default", "unknown", ""] {
            assert_eq!(
                usage_from_body(&body(strategy), ID).unwrap().model,
                None,
                "{strategy}"
            );
        }
        // Two different real model names in one reading are not merged.
        let mixed = json!({"code": 0, "data": {"user_usage_group_by_session": {
            "session_id": ID,
            "extra_info": tokens.clone(),
            "usage_group_details": [
                {"model_name": "claude-sonnet-4-5", "extra_info": tokens.clone()},
                {"model_name": "gpt-5.5", "extra_info": tokens.clone()}
            ]
        }}});
        let mixed = usage_from_body(&mixed, ID).unwrap();
        assert_eq!(mixed.model, None);
        assert!(!mixed.model_disclosed);
    }

    #[test]
    fn real_turn_credits_are_read_as_reported_and_never_derived_from_tokens() {
        let same = json!({
            "input_token": 100,
            "output_token": 20,
            "cache_read_token": 0,
            "cache_write_token": 0
        });
        let body = json!({"code": 0, "data": {"user_usage_group_by_session": {
            "session_id": ID,
            "credits_float": 9.5,
            "extra_info": same,
            "usage_group_details": [{"extra_info": same}]
        }}});
        let usage = usage_from_body(&body, ID).unwrap();
        assert_eq!(usage.credits, Some(9.5));
        assert_eq!(usage.extra_info.as_ref().unwrap().input_token, Some(100));

        // Credits beside no token reading are still credits, never token zeros.
        let credits_only = json!({"code": 0, "data": {"user_usage_group_by_session": {
            "session_id": ID,
            "credits_float": 2.0
        }}});
        assert!(usage_from_body(&credits_only, ID).is_none());

        // Negative or non-numeric credits are not real readings.
        for bad in [json!(-1.0), Value::Null, json!("9.5")] {
            let body = json!({"code": 0, "data": {"user_usage_group_by_session": {
                "session_id": ID,
                "credits_float": bad,
                "extra_info": {"input_token": 1, "output_token": 1, "cache_read_token": 0, "cache_write_token": 0}
            }}});
            let usage = usage_from_body(&body, ID).unwrap();
            assert_eq!(usage.credits, None);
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
