use super::*;
use crate::account::fake::FakeHost;
use serde_json::json;

const PLAN_CN: &str = "https://api.minimaxi.com/backend/account/token_plan/remains_percent";
const PLAN_EN: &str = "https://api.minimax.io/backend/account/token_plan/remains_percent";
const INFO_CN: &str = "https://agent.minimax.cn/v1/api/user/info";
const EXTRA_CN: &str = "https://agent.minimax.cn/matrix/api/v1/user/get_user_extra_info";
const MEMBERSHIP_CN: &str = "https://agent.minimax.cn/matrix/api/v1/commerce/get_membership_info";

fn reset_only_remains() -> serde_json::Value {
    // Defensive fixture: a successful envelope carrying reset times only,
    // without usage percentage or count fields.
    json!({"base_resp": {"status_code": 0, "status_msg": "success"}, "model_remains": [{
        "model_name": "general", "start_time": 1_800_000_000_000_i64,
        "end_time": 1_800_018_000_000_i64, "remains_time": 18_000_000,
        "weekly_start_time": 1_800_000_000_000_i64,
        "weekly_end_time": 1_800_604_800_000_i64, "weekly_remains_time": 604_800_000
    }]})
}

fn detail_host(
    plan: Option<Result<serde_json::Value, HttpFailure>>,
    info: Result<serde_json::Value, HttpFailure>,
    membership: Result<serde_json::Value, HttpFailure>,
) -> FakeHost {
    let host = signed_in("cn");
    let host = match plan {
        Some(answer) => host.answer_for(PLAN_CN, "Bearer plan-token", answer),
        None => host,
    };
    host.answer_for(INFO_CN, "Bearer plan-token", info)
        .answer_for(
            EXTRA_CN,
            "Bearer plan-token",
            Ok(json!({"workspaces": [], "base_resp": {"status_code": 0}})),
        )
        .answer_for(MEMBERSHIP_CN, "Bearer plan-token", membership)
}

/// MiniMax Code's own usage panel's answer (Open #217): the text models'
/// 5-hour window is limited; their week and the video models are not.
fn remains_percent() -> serde_json::Value {
    let lane = |model: &str, used: &str, status: i64| {
        json!({
            "model_name": model,
            "current_interval_used_percent": used,
            "current_interval_total_percent": "100%",
            "current_interval_status": status,
            "end_time": 2_099_000_000_000_i64,
            "current_weekly_used_percent": "0%",
            "current_weekly_total_percent": "100%",
            "current_weekly_status": 3,
            "weekly_end_time": 2_099_000_000_000_i64
        })
    };
    json!({"model_remains": [lane("general", "25%", 1), lane("video", "0%", 3)]})
}

fn signed_in(region: &str) -> FakeHost {
    let base = home();
    let auth_path = std::path::Path::new(&base).join(format!(
        ".minimax/auth/prod/{region}/mcode-public/auth.json"
    ));
    FakeHost::new(&base).file(
        auth_path.to_str().unwrap(),
        &json!({"accessToken": "plan-token", "expiresAtMs": 2_099_000_000_000_i64, "region": region})
            .to_string(),
    )
}

fn home() -> String {
    std::env::temp_dir()
        .join("agent-hud-minimax-code-fixture")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn reads_plaintext_auth_json_and_membership_balance_under_minimax_code_provider() {
    let base = home();
    let auth_path =
        std::path::Path::new(&base).join(".minimax/auth/prod/cn/mcode-public/auth.json");
    let host = FakeHost::new(&base)
        .file(
            auth_path.to_str().unwrap(),
            &json!({
                "accessToken": "mcode-token-1",
                "refreshToken": "do-not-rotate",
                "expiresAtMs": 2_099_000_000_000_i64,
                "region": "cn"
            })
            .to_string(),
        )
        .answer_for(PLAN_CN, "Bearer mcode-token-1", Ok(remains_percent()))
        .answer_for(
            "https://agent.minimax.cn/v1/api/user/info",
            "Bearer mcode-token-1",
            Ok(json!({
                "data": {"id": "mm-1", "name": "MiniMax Dev", "email": "dev@minimax.cn"},
                "base_resp": {"status_code": 0}
            })),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/user/get_user_extra_info",
            "Bearer mcode-token-1",
            Ok(json!({
                "workspaces": [{"workspace_id": "ws-personal", "workspace_type": 0}],
                "base_resp": {"status_code": 0}
            })),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/commerce/get_membership_info",
            "Bearer mcode-token-1",
            Ok(json!({
                "subscription_type": "monthly",
                "token_plan_tier": "M Plan Plus",
                "op_credit_summary": {
                    "total_remaining_amount": "1,250.50",
                    "purchased_remaining_amount": "1,000.50",
                    "free_remaining_amount": "250"
                },
                "base_resp": {"status_code": 0}
            })),
        );

    let reading = read(&host).unwrap();
    assert_eq!(reading.provider, "minimax-code");
    assert_eq!(reading.billing.len(), 1);
    assert_eq!(reading.billing[0]["vendor"], "minimax-code");
    assert_eq!(reading.billing[0]["amount"], 1250.5);
    assert_eq!(reading.billing[0]["planCredits"], 1000.5);
    assert_eq!(reading.billing[0]["rewardCredits"], 250.0);
    assert_eq!(reading.quotas.len(), 1);
    let acc = reading.account.unwrap();
    assert_eq!(acc["provider"], "minimax-code");
    assert_eq!(acc["plan"], "M Plan Plus");
    assert_eq!(acc["email"], "dev@minimax.cn");
}

#[test]
fn respects_signed_out_companion_state_and_never_rotates_expired_refresh_token() {
    let base = home();
    let folder = std::path::Path::new(&base).join(".minimax/auth/prod/cn/mcode-public");
    let auth_path = folder.join("auth.json");
    let state_path = folder.join("auth-state.json");

    // Signed out in auth-state.json -> empty reading, zero HTTP calls.
    let signed_out_host = FakeHost::new(&base)
        .file(
            auth_path.to_str().unwrap(),
            &json!({"accessToken": "tok", "expiresAtMs": 2_099_000_000_000_i64}).to_string(),
        )
        .file(
            state_path.to_str().unwrap(),
            &json!({"status": "signed_out"}).to_string(),
        );
    let empty = read(&signed_out_host).unwrap();
    assert!(empty.billing.is_empty() && empty.account.is_none());
    assert!(signed_out_host.asked.borrow().is_empty());

    // Expired access token -> transient Unread, zero HTTP calls (/oauth2/token never touched).
    let expired_host = FakeHost::new(&base).file(
        auth_path.to_str().unwrap(),
        &json!({
            "accessToken": "stale",
            "refreshToken": "single-use",
            "expiresAtMs": 1_700_000_000_000_i64
        })
        .to_string(),
    );
    assert_eq!(read(&expired_host).err().unwrap().kind(), "transient");
    assert!(expired_host.asked.borrow().is_empty());
}

#[test]
fn reads_the_current_record_from_the_auth_envelope_without_using_an_older_login() {
    let base = home();
    let folder = std::path::Path::new(&base).join(".minimax/auth/prod/cn/mcode-public");
    let auth_path = folder.join("auth.json");
    let current = json!({
        "schemaVersion": 1,
        "records": {
            "opaque-old": {
                "accessToken": "old-login",
                "refreshToken": "do-not-use-old-refresh",
                "expiresAtMs": 2_099_000_000_000_i64,
                "generation": 1,
                "loginEpoch": "100"
            },
            "opaque-current": {
                "accessToken": "current-login",
                "refreshToken": "do-not-rotate-current-refresh",
                "expiresAtMs": 2_099_000_000_000_i64,
                "generation": 2,
                "loginEpoch": "200",
                "region": "cn"
            }
        }
    });
    let host = FakeHost::new(&base)
        .file(auth_path.to_str().unwrap(), &current.to_string())
        .answer_for(
            "https://agent.minimax.cn/v1/api/user/info",
            "Bearer current-login",
            Ok(json!({"data": {"id": "mm-current"}, "base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/user/get_user_extra_info",
            "Bearer current-login",
            Ok(json!({"workspaces": [], "base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/commerce/get_membership_info",
            "Bearer current-login",
            Ok(json!({
                "subscription_type": "monthly",
                "opcredit_balance": 25,
                "base_resp": {"status_code": 0}
            })),
        );

    let reading = read(&host).unwrap();
    assert_eq!(reading.billing[0]["amount"], 25.0);
    // The plan's windows were asked first, and did not answer: an account
    // without a token plan still shows its credits.
    assert_eq!(host.asked.borrow().len(), 4);

    // An expired current generation must not silently reuse an older, still
    // unexpired access token. No request or refresh-token rotation is allowed.
    let mut expired = current.clone();
    expired["records"]["opaque-current"]["expiresAtMs"] = json!(1_700_000_000_000_i64);
    let expired_host = FakeHost::new(&base).file(auth_path.to_str().unwrap(), &expired.to_string());
    assert_eq!(read(&expired_host).err().unwrap().kind(), "transient");
    assert!(expired_host.asked.borrow().is_empty());
}

#[test]
fn the_plan_windows_show_when_the_membership_is_not_answered() {
    let ok = |body: serde_json::Value| Ok(body);
    let host = signed_in("cn")
        .answer_for(PLAN_CN, "Bearer plan-token", ok(remains_percent()))
        .answer_for(
            "https://agent.minimax.cn/v1/api/user/info",
            "Bearer plan-token",
            ok(json!({"data": {"id": "mm-7", "email": "plan@minimax.cn"}, "base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/user/get_user_extra_info",
            "Bearer plan-token",
            ok(json!({"workspaces": [], "base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/commerce/get_membership_info",
            "Bearer plan-token",
            Err(HttpFailure::Status(400)),
        );
    let reading = read(&host).unwrap();
    // One row: the text models' 5-hour window. The week and the video
    // models, which MiniMax does not limit, get none.
    assert_eq!(reading.quotas.len(), 1, "{:?}", reading.quotas);
    let row = &reading.quotas[0];
    assert_eq!(row["vendor"], "minimax-code");
    assert_eq!(row["usedPercent"], 25.0);
    assert_eq!(row["windowDurationSeconds"], 18_000.0);
    assert_eq!(row["account"], "plan@minimax.cn");
    let account = reading.account.unwrap();
    assert_eq!(account["id"], account_id("minimax-code", &["cn", "mm-7"]));
    assert_eq!(row["accountId"], account["id"]);
    assert!(reading.billing.is_empty() && reading.notice.is_none());
}

#[test]
fn a_global_sign_in_reads_its_plan_on_the_global_api_host() {
    let host = signed_in("en").answer_for(PLAN_EN, "Bearer plan-token", Ok(remains_percent()));
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 1);
    let asked = host.asked.borrow();
    assert_eq!(asked[0].0, PLAN_EN);
    // The agent site is still asked; without its answer only the name is lost.
    assert!(asked[1..]
        .iter()
        .all(|(url, _)| url.starts_with("https://agent.minimax.io/")));
    assert_eq!(reading.account.unwrap()["label"], "MiniMax Code");
}

#[test]
fn a_refused_plan_token_is_a_sign_in_that_ended() {
    let host = signed_in("cn").answer_for(
        PLAN_CN,
        "Bearer plan-token",
        Ok(json!({"base_resp": {"status_code": 1016, "status_msg": "invalid api key"}})),
    );
    assert_eq!(read(&host).err().unwrap().kind(), "signedOut");
    assert_eq!(host.asked.borrow().len(), 1);
}

#[test]
fn a_token_plan_whose_windows_did_not_answer_is_not_shown_as_credits_alone() {
    let ok = |body: serde_json::Value| Ok(body);
    let host = signed_in("cn")
        .answer_for(
            "https://agent.minimax.cn/v1/api/user/info",
            "Bearer plan-token",
            ok(json!({"data": {"id": "mm-7"}, "base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/user/get_user_extra_info",
            "Bearer plan-token",
            ok(json!({"workspaces": [], "base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/commerce/get_membership_info",
            "Bearer plan-token",
            ok(json!({"subscription_type": "monthly", "token_plan_tier": "M Plan Plus", "opcredit_balance": 10, "base_resp": {"status_code": 0}})),
        );
    assert_eq!(read(&host).err().unwrap().kind(), "transient");
}

#[test]
fn an_unrecognized_plan_answer_keeps_token_plan_details_with_notice() {
    let ok = |body: serde_json::Value| Ok(body);
    let host = signed_in("cn")
        .answer_for(
            PLAN_CN,
            "Bearer plan-token",
            ok(json!({"base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/v1/api/user/info",
            "Bearer plan-token",
            ok(json!({"data": {"id": "mm-7"}, "base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/user/get_user_extra_info",
            "Bearer plan-token",
            ok(json!({"workspaces": [], "base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/commerce/get_membership_info",
            "Bearer plan-token",
            ok(json!({"subscription_type": "monthly", "token_plan_tier": "M Plan Plus", "opcredit_balance": 10, "base_resp": {"status_code": 0}})),
        );
    let reading = read(&host).unwrap();
    assert!(reading.quotas.is_empty());
    assert_eq!(reading.account.unwrap()["plan"], "M Plan Plus");
    assert_eq!(reading.billing[0]["amount"], 10.0);
    assert_eq!(
        reading.notice.as_deref(),
        Some("MiniMax did not return a verifiable plan quota")
    );
}

#[test]
fn reset_only_plan_answers_keep_the_reading_and_only_notice_token_plans() {
    for membership in [
        json!({"subscription_type": "monthly", "token_plan_tier": "M Plan Plus", "opcredit_balance": 10, "base_resp": {"status_code": 0}}),
        json!({"subscription_type": "none", "opcredit_balance": 40, "base_resp": {"status_code": 0}}),
    ] {
        let host = detail_host(
            Some(Ok(reset_only_remains())),
            Err(HttpFailure::Status(400)),
            Ok(membership.clone()),
        );
        let reading = read(&host).unwrap();
        assert!(reading.quotas.is_empty());
        if membership["subscription_type"] == "none" {
            assert_eq!(reading.billing[0]["amount"], 40.0);
            assert!(reading.notice.is_none());
        } else {
            assert_eq!(reading.account.unwrap()["plan"], "M Plan Plus");
            assert_eq!(reading.billing[0]["amount"], 10.0);
            assert_eq!(
                reading.notice.as_deref(),
                Some("MiniMax did not return a verifiable plan quota")
            );
        }
        assert_eq!(
            host.asked.borrow().len(),
            4,
            "user/info 400 does not stop details"
        );
    }
}

#[test]
fn credit_only_accounts_keep_credits_without_a_plan_notice_after_user_info_400() {
    for plan in [
        json!({"base_resp": {"status_code": 2062, "status_msg": "no plan"}}),
        json!({"base_resp": {"status_code": 0}}),
        reset_only_remains(),
    ] {
        let host = detail_host(
            Some(Ok(plan)),
            Err(HttpFailure::Status(400)),
            Ok(
                json!({"subscription_type": "none", "opcredit_balance": 40, "base_resp": {"status_code": 0}}),
            ),
        );
        let reading = read(&host).unwrap();
        assert!(reading.quotas.is_empty());
        assert_eq!(reading.billing[0]["amount"], 40.0);
        assert!(reading.notice.is_none());
        assert_eq!(host.asked.borrow().len(), 4);
    }
}

#[test]
fn only_user_info_http_400_is_optional_when_details_are_required() {
    for (failure, kind) in [
        (HttpFailure::Status(401), "signedOut"),
        (HttpFailure::Status(403), "signedOut"),
        (HttpFailure::Status(503), "transient"),
        (HttpFailure::Unreachable, "transient"),
        (HttpFailure::NotJson, "failed"),
    ] {
        let host = detail_host(
            Some(Ok(json!({"base_resp": {"status_code": 2062}}))),
            Err(failure),
            Ok(json!({"subscription_type": "none", "opcredit_balance": 40})),
        );
        assert_eq!(read(&host).err().unwrap().kind(), kind, "{failure:?}");
        assert_eq!(
            host.asked.borrow().len(),
            2,
            "extra/membership are not asked"
        );
    }
    let host = detail_host(
        Some(Ok(json!({"base_resp": {"status_code": 2062}}))),
        Ok(json!({"base_resp": {"status_code": 500}})),
        Ok(json!({"subscription_type": "none", "opcredit_balance": 40})),
    );
    assert_eq!(read(&host).err().unwrap().kind(), "failed");
    assert_eq!(host.asked.borrow().len(), 2);

    let host = detail_host(
        Some(Ok(json!({"base_resp": {"status_code": 2062}}))),
        Err(HttpFailure::Status(400)),
        Err(HttpFailure::Status(400)),
    );
    assert_eq!(read(&host).err().unwrap().kind(), "failed");
    assert_eq!(host.asked.borrow().len(), 4);
}

#[test]
fn a_plan_transport_failure_keeps_token_plan_errors_but_not_credit_only_accounts() {
    let credits = detail_host(
        None,
        Err(HttpFailure::Status(400)),
        Ok(
            json!({"subscription_type": "none", "opcredit_balance": 40, "base_resp": {"status_code": 0}}),
        ),
    );
    let reading = read(&credits).unwrap();
    assert_eq!(reading.billing[0]["amount"], 40.0);
    assert!(reading.notice.is_none());

    let token_plan = detail_host(
        None,
        Err(HttpFailure::Status(400)),
        Ok(
            json!({"subscription_type": "monthly", "token_plan_tier": "M Plan Plus", "opcredit_balance": 10, "base_resp": {"status_code": 0}}),
        ),
    );
    assert_eq!(read(&token_plan).err().unwrap().kind(), "transient");
}

#[test]
fn an_account_without_a_plan_shows_its_credits() {
    let ok = |body: serde_json::Value| Ok(body);
    let host = signed_in("cn")
        .answer_for(
            PLAN_CN,
            "Bearer plan-token",
            ok(json!({"base_resp": {"status_code": 2062, "status_msg": "no plan"}})),
        )
        .answer_for(
            "https://agent.minimax.cn/v1/api/user/info",
            "Bearer plan-token",
            ok(json!({"data": {"id": "mm-8"}, "base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/user/get_user_extra_info",
            "Bearer plan-token",
            ok(json!({"workspaces": [], "base_resp": {"status_code": 0}})),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/commerce/get_membership_info",
            "Bearer plan-token",
            ok(json!({"subscription_type": "none", "opcredit_balance": 40, "base_resp": {"status_code": 0}})),
        );
    let reading = read(&host).unwrap();
    assert!(reading.quotas.is_empty());
    assert_eq!(reading.billing[0]["amount"], 40.0);
    assert_eq!(reading.account.unwrap()["plan"], serde_json::Value::Null);
}

#[test]
fn profile_http_400_does_not_hide_a_credit_balance() {
    let profile = "https://agent.minimax.cn/v1/api/user/info";
    let membership = "https://agent.minimax.cn/matrix/api/v1/commerce/get_membership_info";
    let bearer = "Bearer plan-token";
    let host = signed_in("cn")
        .answer_for(
            PLAN_CN,
            bearer,
            Ok(json!({"base_resp": {"status_code": 0}})),
        )
        .answer_for(profile, bearer, Err(HttpFailure::Status(400)))
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/user/get_user_extra_info",
            bearer,
            Ok(json!({"workspaces": [{"workspace_id": "personal", "workspace_type": 0}]})),
        )
        .answer_for(
            membership,
            bearer,
            Ok(json!({"subscription_type": "none", "opcredit_balance": 40})),
        );

    let reading = read(&host).unwrap();
    assert_eq!(reading.billing[0]["amount"], 40.0);
    assert!(reading.quotas.is_empty());
    assert_eq!(reading.account.unwrap()["label"], "MiniMax Code");
    assert_eq!(
        host.sent.borrow().last().unwrap().1,
        Some(json!({"workspace_id": "personal"}))
    );

    let host = host.answer_for(profile, bearer, Err(HttpFailure::Status(403)));
    assert_eq!(read(&host).err().unwrap().kind(), "signedOut");

    let host = host.answer_for(profile, bearer, Err(HttpFailure::Status(401)));
    assert_eq!(read(&host).err().unwrap().kind(), "signedOut");

    // An application-level error in a successful profile response is not HTTP 400.
    let host = host.answer_for(
        profile,
        bearer,
        Ok(json!({"base_resp": {"status_code": 400}})),
    );
    assert_eq!(read(&host).err().unwrap().reason(), format_err().reason());

    let host = host
        .answer_for(profile, bearer, Err(HttpFailure::Status(400)))
        .answer_for(membership, bearer, Err(HttpFailure::Status(400)));
    assert_eq!(
        read(&host).err().unwrap().reason(),
        HttpFailure::Status(400).message()
    );
}

#[test]
fn reads_the_nested_user_info_shape() {
    let ok = |body: serde_json::Value| Ok(body);
    let host = signed_in("cn")
        .answer_for(
            PLAN_CN,
            "Bearer plan-token",
            ok(json!({"base_resp": {"status_code": 2062, "status_msg": "no plan"}})),
        )
        .answer_for(
            "https://agent.minimax.cn/v1/api/user/info",
            "Bearer plan-token",
            ok(json!({
                "data": {"userInfo": {
                    "name": "MiniMax Dev",
                    "userID": "123456789012",
                    "realUserID": "572252440422465542",
                    "email": ""
                }},
                "statusInfo": {"code": 0, "message": "成功"}
            })),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/user/get_user_extra_info",
            "Bearer plan-token",
            ok(json!({
                "workspaces": [{"workspace_id": 0, "workspace_type": 0}],
                "base_resp": {"status_code": 0}
            })),
        )
        .answer_for(
            "https://agent.minimax.cn/matrix/api/v1/commerce/get_membership_info",
            "Bearer plan-token",
            ok(json!({
                "subscription_type": "none",
                "op_credit_summary": {
                    "total_remaining_amount": "0.849",
                    "purchased_remaining_amount": "0",
                    "free_remaining_amount": "0.849"
                },
                "base_resp": {"status_code": 0}
            })),
        );

    let reading = read(&host).unwrap();
    assert!(reading.quotas.is_empty());
    assert_eq!(reading.billing[0]["amount"], 0.85);
    let account = reading.account.unwrap();
    assert_eq!(account["label"], "MiniMax Dev");
    assert_eq!(
        account["id"],
        account_id("minimax-code", &["cn", "572252440422465542"])
    );
}
