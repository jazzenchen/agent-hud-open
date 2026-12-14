//! ZCode's coding plans, read as its usage page reads them: each with the
//! sign-in ZCode holds for the plan's family, from the plan's own quota
//! endpoint. A login (`oauth:active_provider`) is one family's own; a BigModel
//! plan is also reached through the BigModel account linked to the login
//! (`oauth:linked_bigmodel`, the login's own while its `userId` is the
//! profile's id), as ZCode's `materialFromSnapshot` has it.
use super::credentials::{str_field, Opener};
use crate::account::{account_id, Host, HttpFailure, HttpRequest, Reading, Unread};
use crate::coding_plans;
use crate::l10n::tr;
use chrono::Utc;
use serde_json::{json, Value};
use std::time::Duration;

/// Each family's quota endpoint: BigModel's plan in China, Z.ai's abroad.
const FAMILIES: [(&str, &str); 2] = [
    (
        "bigmodel",
        "https://open.bigmodel.cn/api/monitor/usage/quota/limit",
    ),
    ("zai", "https://api.z.ai/api/monitor/usage/quota/limit"),
];

/// A plan ZCode holds a sign-in for.
struct Plan {
    quota: &'static str,
    token: String,
    /// The linked BigModel account, else the login: whose plan it is.
    identity: String,
}

/// The plans `creds` holds a sign-in for.
fn plans(creds: &Value, opener: &Opener, uid: Option<&str>) -> Vec<Plan> {
    let text = |key: String| {
        creds
            .get(&key)
            .and_then(Value::as_str)
            .and_then(|raw| opener.open(raw).ok())
            .map(|plain| plain.trim().to_owned())
            .filter(|plain| !plain.is_empty())
    };
    let object =
        |key: String| text(key).and_then(|plain| serde_json::from_str::<Value>(&plain).ok());
    let Some(login) = text("oauth:active_provider".into()) else {
        return Vec::new();
    };
    let profile_id = object(format!("oauth:{login}:user_info"))
        .and_then(|info| str_field(&info["id"]).or_else(|| str_field(&info["user_id"])));
    let linked = object("oauth:linked_bigmodel".into()).filter(|link| {
        str_field(&link["userId"]).is_some_and(|user| Some(user) == profile_id)
            && str_field(&link["customerId"]).is_some()
            && str_field(&link["accessToken"]).is_some()
    });
    FAMILIES
        .iter()
        .filter_map(|&(family, quota)| {
            let linked = linked.as_ref().filter(|_| family == "bigmodel");
            if login != family && linked.is_none() {
                return None;
            }
            let token = linked
                .and_then(|link| str_field(&link["accessToken"]))
                .or_else(|| text(format!("oauth:{login}:access_token")))?;
            Some(Plan {
                quota,
                token,
                identity: linked
                    .and_then(|link| str_field(&link["customerId"]))
                    .or_else(|| profile_id.clone())
                    .or_else(|| uid.map(str::to_owned))?,
            })
        })
        .collect()
}

fn signed_out() -> Unread {
    Unread::SignedOut(tr!(
        "{{name}}'s saved sign-in has ended; sign in again in {{name}}.",
        name = "ZCode"
    ))
}

/// The plans' windows and accounts; None when ZCode holds no plan's sign-in,
/// or no plan of the account could be read. Only a refused sign-in is an
/// error: a plan that could not be read another way is left out, and the
/// start plan's balance is read in its place (`super::read`).
pub(super) fn read(
    host: &dyn Host,
    creds: &Value,
    opener: &Opener,
    uid: Option<&str>,
    email: Option<&str>,
    name: Option<&str>,
) -> Result<Option<Reading>, Unread> {
    let mut reading = Reading::empty("zcode");
    for plan in plans(creds, opener, uid) {
        let bearer = format!("Bearer {}", plan.token);
        let asked = host.http_json(&HttpRequest {
            url: plan.quota,
            secrets: &[("Authorization", &bearer)],
            headers: &[],
            body: None,
            timeout: Duration::from_secs(15),
        });
        // The service refuses an ended sign-in with the status or, with HTTP
        // 200, in its answer. That alone is the sign-in's end.
        if matches!(asked, Err(HttpFailure::Status(401 | 403))) {
            return Err(signed_out());
        }
        // No answer, the service busy or down, an answer that is no plan's,
        // or one that names no plan this reader knows: none of these is the
        // sign-in's doing. The start plan's balance stands in for the plan.
        let Ok(body) = asked else {
            continue;
        };
        if matches!(body["code"].as_i64(), Some(401 | 403)) {
            return Err(signed_out());
        }
        let id = account_id("zcode", &[&plan.identity]);
        let Some(Ok((quotas, level))) = coding_plans::signed_in_plan(&body, plan.quota, &id) else {
            continue;
        };
        let mut account = json!({
            "id": id,
            "provider": "zcode",
            "label": email.or(name).unwrap_or("ZCode"),
            "plan": level,
            "checkedAt": Utc::now().to_rfc3339(),
            "signIn": "local",
        });
        if let Some(email) = email {
            account["email"] = json!(email);
        }
        reading.quotas.extend(quotas);
        if reading.account.is_none() {
            reading.account = Some(account);
        } else {
            reading.additional_accounts.push(account);
        }
    }
    Ok(reading.account.is_some().then_some(reading))
}
