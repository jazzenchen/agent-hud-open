//! MiniMax Code's (`id: "minimax-code"`) read-only local account reader.
//! Reads `~/.minimax/auth/<env>/<region>/mcode-public/auth.json` (and companion
//! `auth-state.json`) without ever calling `/oauth2/token` (which single-use
//! rotates MiniMax's refresh token). The plan's 5-hour and weekly windows come
//! from MiniMax's API host (`plan`); the account's name, plan tier and credit
//! balance from MiniMax Agent's user and membership APIs, which only add to
//! the windows once those are read.
use crate::account::{account_id, Host, HttpFailure, HttpRequest, Provider, Reading, Unread};
use crate::l10n::tr;
use crate::minimax::remains::Parsed;
use chrono::Utc;
use serde_json::{json, Value};
use std::time::Duration;

mod local;
mod plan;
use local::{discover_auth, str_field};

const ORIGIN_CN: &str = "https://agent.minimax.cn";
const ORIGIN_EN: &str = "https://agent.minimax.io";

pub static PROVIDER: Provider = Provider {
    work_sources: &["minimax-code"],
    ..Provider::new("minimax-code", read)
};

pub fn read(host: &dyn Host) -> Result<Reading, Unread> {
    let Some(local) = discover_auth(host)? else {
        return Ok(Reading::empty("minimax-code"));
    };
    let global = ["en", "global", "io"]
        .iter()
        .any(|name| local.region.eq_ignore_ascii_case(name));
    let origin = if global { ORIGIN_EN } else { ORIGIN_CN };
    let bearer = format!("Bearer {}", local.access_token);
    let windows = match plan::windows(host, global, &bearer) {
        Err(Unread::SignedOut(why)) => return Err(Unread::SignedOut(why)),
        other => other,
    };
    // With the windows read, the agent site's details only add to them: a
    // plan still shows when its membership is not answered (Open #217).
    let required = !matches!(&windows, Ok(plan::Plan::Parsed(parsed)) if !parsed.unverifiable);
    let details = details(host, origin, &bearer, required);
    match (windows, details) {
        (Ok(plan::Plan::Parsed(parsed)), details) if !parsed.unverifiable => {
            build_reading(&local.region, details.unwrap_or_default(), Some(parsed))
        }
        (Ok(plan::Plan::Parsed(parsed)), Ok(details)) => {
            if details.token_plan() || (parsed.plan.is_some() && !details.unsubscribed()) {
                let mut reading = build_reading(&local.region, details, Some(parsed))?;
                reading.notice = Some(tr!("MiniMax did not return a verifiable plan quota"));
                Ok(reading)
            } else {
                build_reading(&local.region, details, None)
            }
        }
        (Ok(plan::Plan::Unrecognized), Ok(details)) => {
            let has_plan = details.token_plan();
            let mut reading = build_reading(&local.region, details, None)?;
            if has_plan {
                reading.notice = Some(tr!("MiniMax did not return a verifiable plan quota"));
            }
            Ok(reading)
        }
        (Ok(plan::Plan::Absent), details) => build_reading(&local.region, details?, None),
        (Ok(plan::Plan::Parsed(_) | plan::Plan::Unrecognized), Err(why)) => Err(why),
        // Credits alone stand for an account without a token plan; one with
        // a plan whose windows failed waits for them.
        (Err(_), Ok(details)) if !details.token_plan() => {
            build_reading(&local.region, details, None)
        }
        (Err(why), _) => Err(why),
    }
}

/// What MiniMax Agent's APIs say of the account.
#[derive(Default)]
struct Details {
    uid: Option<String>,
    nickname: Option<String>,
    email: Option<String>,
    workspace: Option<Value>,
    membership: Option<Value>,
}

impl Details {
    /// Whether the membership names a token plan, whose windows a reading
    /// carries.
    fn token_plan(&self) -> bool {
        self.membership.as_ref().is_some_and(|membership| {
            membership["subscription_type"] != "none"
                && str_field(&membership["token_plan_tier"]).is_some()
        })
    }

    fn unsubscribed(&self) -> bool {
        self.membership
            .as_ref()
            .is_some_and(|membership| membership["subscription_type"] == "none")
    }
}

/// The account's name, personal workspace and membership. When `required`,
/// the first failure ends the reading; otherwise what fails is left out.
fn details(host: &dyn Host, origin: &str, bearer: &str, required: bool) -> Result<Details, Unread> {
    let ask = |path: &str, body: Option<&Value>| match request(
        host,
        &format!("{origin}{path}"),
        bearer,
        body,
        false,
    ) {
        Ok(value) => Ok(value),
        Err(why) if required => Err(why),
        Err(_) => Ok(None),
    };
    // MiniMax Code can use its plan without this optional profile answer.
    // Only this endpoint's HTTP 400 is optional, including when the other
    // details are required for a credits fallback. Every other error and
    // every other endpoint keeps the `required` behavior above.
    let info = match request(
        host,
        &format!("{origin}/v1/api/user/info"),
        bearer,
        None,
        true,
    ) {
        Ok(value) => value,
        Err(why) if required => return Err(why),
        Err(_) => None,
    };
    let (uid, nickname, email) = info.as_ref().map(parse_user_info).unwrap_or_default();
    let extra = ask("/matrix/api/v1/user/get_user_extra_info", Some(&json!({})))?;
    let workspace = extra.as_ref().and_then(|extra| {
        extra["workspaces"]
            .as_array()?
            .iter()
            .find(|w| w["workspace_type"] == 0)
            .cloned()
    });
    let ws_body = workspace
        .as_ref()
        .and_then(|w| w.get("workspace_id"))
        .filter(|v| !v.is_null())
        .map(|id| json!({"workspace_id": id}))
        .unwrap_or_else(|| json!({}));
    let membership = ask(
        "/matrix/api/v1/commerce/get_membership_info",
        Some(&ws_body),
    )?;
    Ok(Details {
        uid,
        nickname,
        email,
        workspace,
        membership,
    })
}

fn request(
    host: &dyn Host,
    url: &str,
    bearer: &str,
    body: Option<&Value>,
    optional_bad_request: bool,
) -> Result<Option<Value>, Unread> {
    let root = match host.http_json(&HttpRequest {
        url,
        secrets: &[("Authorization", bearer)],
        headers: &[("Accept", "application/json")],
        body,
        timeout: Duration::from_secs(15),
    }) {
        Ok(root) => root,
        Err(HttpFailure::Status(400)) if optional_bad_request => return Ok(None),
        Err(failure) => {
            return Err(match failure {
                HttpFailure::Status(401 | 403) => signed_out(),
                other => other.unread(),
            });
        }
    };
    check_envelope(&root)?;
    Ok(Some(root))
}

fn check_envelope(body: &Value) -> Result<(), Unread> {
    if let Some(err) = body["error"].as_str().filter(|s| !s.is_empty()) {
        if err.to_ascii_lowercase().contains("token") || err.to_ascii_lowercase().contains("auth") {
            return Err(signed_out());
        }
        return Err(Unread::from(err.to_owned()));
    }
    for (env_key, code_key) in [("base_resp", "status_code"), ("statusInfo", "code")] {
        if let Some(code) = body[env_key][code_key].as_i64() {
            if code == 1004 || code == 401 {
                return Err(signed_out());
            }
            if code != 0 {
                return Err(format_err());
            }
        }
    }
    Ok(())
}

fn parse_user_info(root: &Value) -> (Option<String>, Option<String>, Option<String>) {
    let inner = root
        .get("data")
        .or_else(|| root.get("userInfo"))
        .or_else(|| root.get("user_info"))
        .filter(|v| v.is_object())
        .unwrap_or(root);
    let uid = str_field(&inner["id"])
        .or_else(|| str_field(&inner["user_id"]))
        .or_else(|| str_field(&inner["userId"]));
    let nickname = str_field(&inner["name"])
        .or_else(|| str_field(&inner["nickname"]))
        .or_else(|| str_field(&inner["username"]));
    let email = str_field(&inner["email"]);
    (uid, nickname, email)
}

fn build_reading(
    region: &str,
    details: Details,
    parsed: Option<Parsed>,
) -> Result<Reading, Unread> {
    let membership = details.membership.as_ref().filter(|membership| {
        membership.get("subscription_type").is_some()
            || membership.get("op_credit_summary").is_some()
            || membership.get("opcredit_balance").is_some()
    });
    if parsed.is_none() && membership.is_none() {
        return Err(format_err());
    }
    let membership = membership.unwrap_or(&Value::Null);
    let credits = &membership["op_credit_summary"];
    let total = credit_num(&credits["total_remaining_amount"])
        .or_else(|| credit_num(&membership["opcredit_balance"]))
        .or_else(|| (details.workspace.as_ref()).and_then(|w| credit_num(&w["opcredit_balance"])));
    let purchased = credit_num(&credits["purchased_remaining_amount"])
        .or_else(|| credit_num(&credits["purchased_credit"]));
    let gifted = credit_num(&credits["free_remaining_amount"])
        .or_else(|| credit_num(&credits["free_credit"]));

    let unsubscribed = membership["subscription_type"] == "none";
    let plan = (!unsubscribed)
        .then(|| {
            str_field(&membership["token_plan_tier"])
                .or_else(|| str_field(&membership["plan_name"]))
        })
        .flatten()
        .or_else(|| parsed.as_ref().and_then(|parsed| parsed.plan.clone()));

    let id = account_id(
        "minimax-code",
        &[
            region,
            (details.uid.as_deref())
                .or(details.email.as_deref())
                .unwrap_or("default"),
        ],
    );
    let label = (details.email.as_deref())
        .or(details.nickname.as_deref())
        .unwrap_or("MiniMax Code")
        .to_owned();

    let mut reading = Reading::empty("minimax-code");
    if let Some(amount) = total.filter(|&n| n > 0.0 || !unsubscribed) {
        reading.billing.push(json!({
            "id": format!("{id}:credits"),
            "vendor": "minimax-code",
            "consumerSource": "minimax-code",
            "accountId": id,
            "account": label,
            "label": tr!("Available credits"),
            "amount": round2(amount),
            "currency": "credits",
            "planCredits": purchased.filter(|&n| n > 0.0).map(round2),
            "rewardCredits": gifted.filter(|&n| n > 0.0).map(round2),
        }));
    } else if parsed.is_none() {
        reading.notice = Some(tr!(
            "MiniMax Code reports no active plan or credit balance for this account."
        ));
    }
    if let Some(parsed) = &parsed {
        for window in &parsed.windows {
            let mut row = window.row(&id, Some(&label));
            row["vendor"] = json!("minimax-code");
            row["consumerSource"] = json!("minimax-code");
            reading.quotas.push(row);
        }
        if reading.quotas.is_empty() && reading.billing.is_empty() {
            reading.notice = Some(tr!("The MiniMax plan reports no limited window right now"));
        }
    }

    let mut acc = json!({
        "id": id,
        "provider": "minimax-code",
        "label": label,
        "plan": plan,
        "checkedAt": Utc::now().to_rfc3339(),
        "signIn": "local",
    });
    if let Some(email) = details.email {
        acc["email"] = json!(email);
    }
    reading.account = Some(acc);
    Ok(reading)
}

fn credit_num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let cleaned = s.replace(',', "");
            let trimmed = cleaned.trim();
            (!trimmed.is_empty())
                .then(|| trimmed.parse::<f64>().ok())
                .flatten()
        }
        _ => None,
    }
    .filter(|n| n.is_finite() && *n >= 0.0)
}

fn round2(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

pub(super) fn signed_out() -> Unread {
    Unread::SignedOut(tr!(
        "{{name}}'s saved sign-in has ended; sign in again in {{name}}.",
        name = "MiniMax Code"
    ))
}

fn format_err() -> Unread {
    Unread::from(tr!(
        "MiniMax Code's membership response has an unsupported format."
    ))
}

#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
