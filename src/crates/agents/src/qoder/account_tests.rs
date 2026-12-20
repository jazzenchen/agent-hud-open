use super::*;
use crate::account::fake::FakeHost;
use crate::account::{Answer, HttpFailure, WebSession};
use rusqlite::Connection;
use serde_json::{json, Value};

const OPENAPI_GLOBAL: &str = "https://openapi.qoder.sh/sash/api/v2/me/usage";
const OPENAPI_CN: &str = "https://openapi.qoder.com.cn/sash/api/v2/me/usage";
const WEB_GLOBAL_CREDITS: &str = "https://qoder.com/api/v2/me/usages/big_model_credits";
const WEB_GLOBAL_ORG_SHARED: &str =
    "https://qoder.com/api/v1/me/organization-shared-usages/big_model_credits";
const WEB_CN_CREDITS: &str = "https://qoder.com.cn/api/v2/me/usages/big_model_credits";

fn home() -> String {
    std::env::temp_dir()
        .join("agent-hud-qoder-fixture")
        .to_string_lossy()
        .into_owned()
}

fn write_qoder_vscdb(path: &std::path::Path, rows: &[(&str, &str)]) {
    let conn = Connection::open(path).unwrap();
    conn.execute(
        "CREATE TABLE ItemTable(key TEXT PRIMARY KEY, value TEXT)",
        [],
    )
    .unwrap();
    for (k, v) in rows {
        conn.execute("INSERT INTO ItemTable VALUES (?1, ?2)", [k, v])
            .unwrap();
    }
}

#[test]
fn qoder_desktop_auth_v1_dat_queries_sash_usage_and_keeps_provider_qoder() {
    let base = home();
    let dat_path = std::path::Path::new(&base).join("AppData/com.qoder.app.stable/auth.v1.dat");
    let cipher = b"v10-qoder-app-dat".to_vec();
    let mut host = FakeHost::new(&base).answer_for(
        OPENAPI_GLOBAL,
        "Bearer qoder-desktop-token",
        Ok(json!({
            "result": {
                "qoderUsage": {
                    "plan_tier_name": "Pro",
                    "expiresAt": 1_794_000_000_000_i64,
                    "userQuota": {"used": 250, "total": 1000, "percentage": 25},
                    "addOnQuota": {"used": 50, "total": 1000}
                }
            }
        })),
    );
    host.files.insert(dat_path, Answer::Found(cipher.clone()));
    host.sealed.insert(
        [b"Qoder App|".as_slice(), cipher.as_slice()].concat(),
        Answer::Found(
            json!({
                "id": "u-qoder-1",
                "email": "user@qoder.com",
                "token": "qoder-desktop-token"
            })
            .to_string(),
        ),
    );

    let reading = read_qoder(&host).unwrap();
    assert_eq!(reading.provider, "qoder");
    assert_eq!(reading.quotas[0]["vendor"], "qoder");
    assert_eq!(reading.quotas[0]["usedPercent"], 15.0);
    assert_eq!(reading.quotas[0]["nativeUsage"]["capacity"], 2000.0);
    let acc = reading.account.unwrap();
    assert_eq!(acc["provider"], "qoder");
    assert_eq!(acc["plan"], "Pro");
    assert_eq!(acc["email"], "user@qoder.com");
    assert_eq!(acc["signIn"], "local");
}

#[test]
fn qoder_cn_reads_state_vscdb_and_a_refused_qoder_work_token_is_a_sign_out() {
    let temp = tempfile::tempdir().unwrap();
    let cn_db = temp.path().join("qodercn.vscdb");
    let work_db = temp.path().join("qoderwork.vscdb");

    let cn_user = b"v10-cn-u".to_vec();
    write_qoder_vscdb(
        &cn_db,
        &[(
            "secret://aicoding.auth.userInfo",
            &json!({"type": "Buffer", "data": cn_user}).to_string(),
        )],
    );

    let work_user = b"v10-work-u".to_vec();
    let work_plan = b"v10-work-p".to_vec();
    let work_usage = b"v10-work-q".to_vec();
    write_qoder_vscdb(
        &work_db,
        &[
            (
                "secret://aicoding.auth.userInfo",
                &json!({"type": "Buffer", "data": work_user}).to_string(),
            ),
            (
                "secret://aicoding.auth.userPlan",
                &json!({"type": "Buffer", "data": work_plan}).to_string(),
            ),
            (
                "secret://aicoding.auth.creditUsage",
                &json!({"type": "Buffer", "data": work_usage}).to_string(),
            ),
        ],
    );

    let base = home();
    let mut host = FakeHost::new(&base)
        .answer_for(
            OPENAPI_CN,
            "Bearer cn-token",
            Ok(json!({
                "qoderUsage": {
                    "plan_tier_name": "CN Pro",
                    "userQuota": {"used": 100, "total": 500}
                }
            })),
        )
        // Work token is expired (401): a sign-out, never hidden behind the
        // cached creditUsage, and no refresh is asked for.
        .answer_for(
            OPENAPI_GLOBAL,
            "Bearer expired-work-token",
            Err(HttpFailure::Status(401)),
        );
    host.databases.insert(
        std::path::Path::new(&base).join("AppData/QoderCN/User/globalStorage/state.vscdb"),
        cn_db,
    );
    host.databases.insert(
        std::path::Path::new(&base).join("AppData/QoderWork/User/globalStorage/state.vscdb"),
        work_db,
    );
    host.sealed.insert(
        [b"QoderCN|".as_slice(), cn_user.as_slice()].concat(),
        Answer::Found(
            json!({"id": "cn-1", "name": "cn-dev", "token": "cn-token", "loginMethod": "qodercn"})
                .to_string(),
        ),
    );
    host.sealed.insert(
        [b"QoderWork|".as_slice(), work_user.as_slice()].concat(),
        Answer::Found(
            json!({"id": "wk-1", "name": "wk-dev", "token": "expired-work-token", "loginMethod": "qoder"})
                .to_string(),
        ),
    );
    host.sealed.insert(
        [b"QoderWork|".as_slice(), work_plan.as_slice()].concat(),
        Answer::Found(json!({"plan_tier_name": "Enterprise"}).to_string()),
    );
    host.sealed.insert(
        [b"QoderWork|".as_slice(), work_usage.as_slice()].concat(),
        Answer::Found(json!({"used": 300, "total": 1200}).to_string()),
    );

    let cn = read_qoder_cn(&host).unwrap();
    assert_eq!(cn.provider, "qoder-cn");
    assert_eq!(cn.quotas[0]["vendor"], "qoder-cn");
    assert_eq!(cn.quotas[0]["usedPercent"], 20.0);
    assert_eq!(cn.account.unwrap()["plan"], "CN Pro");

    assert!(matches!(read_qoder_work(&host), Err(Unread::SignedOut(_))));
}

#[test]
fn web_sign_in_fallback_and_legacy_qoder_cn_session_still_work() {
    let mut host = FakeHost::new(&home());
    host.web_sessions.insert(
        "qoder|qoder.com".into(),
        WebSession {
            host: "qoder.com".into(),
            cookie: "sid=g".into(),
            user_agent: crate::account::WEB_USER_AGENT.into(),
        },
    );
    // Legacy CN web session stored under "qoder|qoder.com.cn".
    host.web_sessions.insert(
        "qoder|qoder.com.cn".into(),
        WebSession {
            host: "qoder.com.cn".into(),
            cookie: "sid=c".into(),
            user_agent: crate::account::WEB_USER_AGENT.into(),
        },
    );
    let host = host
        .answer(
            WEB_GLOBAL_CREDITS,
            Ok(json!({
                "totalQuota": {"quotaSummary": {"usedValue": 300, "limitValue": 2000}},
                "nextResetAt": 1_794_000_000_000_i64,
            })),
        )
        .answer(
            WEB_CN_CREDITS,
            Ok(json!({
                "total_quota": {"quota_summary": {"used_value": 100, "limit_value": 1000}},
                "shared_quota": {"quota_summary": {"used_value": 100, "limit_value": 1000}},
            })),
        );

    let g = read_qoder(&host).unwrap();
    assert_eq!(g.quotas[0]["vendor"], "qoder");
    assert_eq!(g.quotas[0]["usedPercent"], 15.0);

    let c = read_qoder_cn(&host).unwrap();
    assert_eq!(c.quotas[0]["vendor"], "qoder-cn");
    assert_eq!(c.quotas[0]["usedPercent"], 10.0);
}

#[test]
fn teams_organization_credits_are_independent_of_personal_credits() {
    let web = FakeHost::new(&home());
    let mut web = web.answer(
        WEB_GLOBAL_CREDITS,
        Ok(json!({
            "data": {
                "qoderUsage": {
                    "planTierName": "Teams",
                    "userQuota": {"used": 0, "total": 0},
                    "orgResourcePackage": {"used": 0, "cap": 3000, "available": true}
                }
            }
        })),
    );
    web.web_sessions.insert(
        "qoder|qoder.com".into(),
        WebSession {
            host: "qoder.com".into(),
            cookie: "fixture".into(),
            user_agent: crate::account::WEB_USER_AGENT.into(),
        },
    );
    let reading = read_qoder(&web).unwrap();
    assert_eq!(reading.notice, None);
    assert_eq!(reading.quotas.len(), 1);
    let quota = &reading.quotas[0];
    assert!(quota["id"].as_str().unwrap().ends_with(":org-credits"));
    assert_eq!(quota["usedPercent"], 0.0);
    assert_eq!(
        quota["nativeUsage"],
        json!({"used":0.0,"capacity":3000.0,"unit":"credits"})
    );
    assert_eq!(reading.account.unwrap()["plan"], "Teams");

    let summary = parse(&json!({
        "userQuota": {"used": 20, "total": 100},
        "org_resource_package": {"used_value": 600, "cap": 3000}
    }))
    .unwrap();
    let reading = finish_reading(
        &SPEC_QODER,
        "fixture",
        "Teams",
        &None,
        None,
        "local",
        summary,
    );
    assert_eq!(reading.quotas.len(), 2);
    assert_eq!(reading.quotas[0]["nativeUsage"]["capacity"], 100.0);
    assert_eq!(reading.quotas[1]["nativeUsage"]["capacity"], 3000.0);
    assert_eq!(reading.quotas[1]["usedPercent"], 20.0);
}

fn teams_reading(personal: Value, package: Value) -> Reading {
    let summary = parse(&json!({
        "qoderUsage": {"userQuota": personal, "orgResourcePackage": package},
        "orgResourcePackage": {"used": 600, "cap": 3000}
    }))
    .unwrap();
    finish_reading(
        &SPEC_QODER,
        "fixture",
        "Teams",
        &None,
        None,
        "local",
        summary,
    )
}

#[test]
fn organization_credits_use_exact_counts_when_percentage_is_a_fraction() {
    let reading = teams_reading(
        json!({"used": 0, "total": 0}),
        json!({"used": 275, "cap": 10000, "percentage": 0.03, "available": true}),
    );
    assert_eq!(reading.quotas.len(), 1);
    assert_eq!(reading.quotas[0]["id"], "fixture:org-credits");
    assert_eq!(reading.quotas[0]["usedPercent"], 2.75);
}

#[test]
fn unavailable_organization_credits_are_noted_when_nothing_else_shows() {
    let reading = teams_reading(json!({"used": 0, "total": 0}), json!({"available": false}));
    assert_eq!(
        reading.notice,
        Some(tr!("Organization credits are unavailable."))
    );
    assert!(reading.quotas.is_empty());
}

#[test]
fn unavailable_organization_credits_keep_personal_credits_without_a_notice() {
    let reading = teams_reading(
        json!({"used": 20, "total": 100}),
        json!({"used": 600, "cap": 3000, "available": false}),
    );
    assert_eq!(reading.notice, None);
    assert_eq!(reading.quotas.len(), 1);
    assert_eq!(reading.quotas[0]["id"], "fixture:credits");
    assert_eq!(reading.quotas[0]["usedPercent"], 20.0);
}

fn web_session(host: &mut FakeHost, provider: &str, site: &str) {
    host.web_sessions.insert(
        format!("{provider}|{site}"),
        WebSession {
            host: site.into(),
            cookie: "fixture".into(),
            user_agent: crate::account::WEB_USER_AGENT.into(),
        },
    );
}

fn zero_enterprise_big_model_credits() -> Value {
    json!({
        "user_id": "u-team-1",
        "quota_key": "big_model_credits",
        "status": "active",
        "plan_quota": {
            "quota_summary": {
                "used_value": 0,
                "limit_value": 0,
                "remaining_value": 0,
                "usage_percentage": 0,
                "unit": "credits"
            },
            "quota_detail": [{
                "id": "plan-1",
                "limit_value": 0,
                "used_value": 0,
                "remaining_value": 0,
                "unit": "credits",
                "is_active": true,
                "usage_percentage": 0,
                "expires_at": 0,
                "source": "PLAN",
                "status": "ACTIVE"
            }]
        },
        "resource_package_quota": {
            "quota_summary": {
                "used_value": 0,
                "limit_value": 0,
                "remaining_value": 0,
                "usage_percentage": 0,
                "unit": "credits"
            },
            "quota_detail": null
        },
        "dedicated_resource_package_quota": {
            "quota_summary": {
                "used_value": 0,
                "limit_value": 0,
                "remaining_value": 0,
                "usage_percentage": 0,
                "unit": "credits"
            },
            "quota_detail": null
        },
        "total_quota": {
            "quota_summary": {
                "used_value": 0,
                "limit_value": 0,
                "remaining_value": 0,
                "usage_percentage": 0,
                "unit": "credits"
            },
            "quota_detail": [{
                "id": "plan-1",
                "limit_value": 0,
                "used_value": 0,
                "remaining_value": 0,
                "unit": "credits",
                "is_active": true,
                "usage_percentage": 0,
                "expires_at": 0,
                "source": "PLAN",
                "status": "ACTIVE"
            }]
        },
        "lastResetAt": 1_768_383_231_230_i64,
        "nextResetAt": 1_790_092_800_000_i64
    })
}

fn shared_org_payload() -> Value {
    json!({
        "user_id": "u-team-1",
        "organization_id": "org-1",
        "quota_key": "big_model_credits",
        "shared_quota": {
            "quota_summary": {
                "used_value": 9580,
                "limit_value": 20000,
                "remaining_value": 10420,
                "usage_percentage": 48,
                "unit": "credits"
            },
            "quota_detail": [{
                "id": "pkg-1",
                "limit_value": 600000,
                "used_value": 0,
                "remaining_value": 600000,
                "unit": "credits",
                "is_active": true,
                "usage_percentage": 0,
                "expires_at": 1_827_244_799_000_i64,
                "source": "ORGANIZATION_RESOURCE_PACKAGE",
                "status": "ACTIVE"
            }]
        },
        "organization_pool": {
            "used_value": 400000,
            "limit_value": 1000000,
            "remaining_value": 600000,
            "usage_percentage": 40,
            "unit": "credits"
        }
    })
}

fn enterprise_local_host(base: &str, token: &str) -> FakeHost {
    let dat_path = std::path::Path::new(base).join("AppData/com.qoder.app.stable/auth.v1.dat");
    let cipher = b"v10-qoder-enterprise".to_vec();
    let mut host = FakeHost::new(base).answer_for(
        OPENAPI_GLOBAL,
        &format!("Bearer {token}"),
        Ok(json!({
            "displayMode": "enterprise",
            "enterpriseUsage": {
                "openMode": "systemDeepLink",
                "detailUrl": "alilang://page?to=token"
            }
        })),
    );
    host.files.insert(dat_path, Answer::Found(cipher.clone()));
    host.sealed.insert(
        [b"Qoder App|".as_slice(), cipher.as_slice()].concat(),
        Answer::Found(
            json!({
                "schemaVersion": 1,
                "token": token,
                "user": {
                    "id": "u-team-1",
                    "name": "Alice",
                    "email": "alice@example.com"
                }
            })
            .to_string(),
        ),
    );
    host
}

#[test]
fn enterprise_local_usage_falls_back_to_web_organization_shared_credits() {
    let base = home();
    let mut host = enterprise_local_host(&base, "qoder-enterprise-token")
        .answer(WEB_GLOBAL_CREDITS, Ok(zero_enterprise_big_model_credits()))
        .answer(WEB_GLOBAL_ORG_SHARED, Ok(shared_org_payload()));
    web_session(&mut host, "qoder", "qoder.com");

    let reading = read_qoder(&host).unwrap();
    assert_eq!(reading.notice, None);
    assert_eq!(reading.quotas.len(), 1);
    let quota = &reading.quotas[0];
    assert!(quota["id"].as_str().unwrap().ends_with(":org-credits"));
    assert_eq!(quota["usedPercent"], 47.9);
    assert_eq!(quota["resetAt"], Value::Null);
    assert_eq!(
        quota["nativeUsage"],
        json!({"used": 9580.0, "capacity": 20000.0, "unit": "credits"})
    );
    assert_eq!(reading.account.unwrap()["signIn"], "web");
}

#[test]
fn enterprise_local_usage_without_web_session_offers_sign_in_instead_of_format_error() {
    let base = home();
    let dat_path = std::path::Path::new(&base).join("AppData/com.qoder.app.stable/auth.v1.dat");
    let work_path = std::path::Path::new(&base).join("AppData/com.qoder.work.stable/auth.v1.dat");
    let cipher = b"v10-qoder-enterprise-only".to_vec();
    let enterprise = json!({
        "displayMode": "enterprise",
        "enterpriseUsage": {"openMode": "systemDeepLink", "detailUrl": "alilang://page?to=token"}
    });
    let mut host = FakeHost::new(&base).answer_for(
        OPENAPI_GLOBAL,
        "Bearer enterprise-only-token",
        Ok(enterprise),
    );
    host.files.insert(dat_path, Answer::Found(cipher.clone()));
    host.files.insert(work_path, Answer::Found(cipher.clone()));
    let auth_json = json!({
        "schemaVersion": 1,
        "token": "enterprise-only-token",
        "user": {"id": "u-ent-1", "name": "Alice"}
    })
    .to_string();
    host.sealed.insert(
        [b"Qoder App|".as_slice(), cipher.as_slice()].concat(),
        Answer::Found(auth_json.clone()),
    );
    host.sealed.insert(
        [b"QoderWork|".as_slice(), cipher.as_slice()].concat(),
        Answer::Found(auth_json),
    );

    let reading = read_qoder(&host).unwrap();
    assert!(reading.quotas.is_empty());
    assert!(reading.account.is_none());
    assert!(reading.notice.is_none());

    // QoderWork has no web sign-in, so an enterprise redirect stays an error.
    assert!(read_qoder_work(&host).is_err());
}

#[test]
fn web_personal_or_shared_quota_in_first_answer_makes_no_second_request() {
    // 1. Web answer already carries shared_quota folded into personal credits:
    //    must not fetch organization-shared-usages and double-count credits.
    let with_shared = json!({
        "total_quota": {"quota_summary": {"used_value": 100, "limit_value": 1000}},
        "shared_quota": {"quota_summary": {"used_value": 9580, "limit_value": 20000}},
    });
    let mut host = FakeHost::new(&home())
        .answer(WEB_GLOBAL_CREDITS, Ok(with_shared.clone()))
        .answer(WEB_GLOBAL_ORG_SHARED, Ok(shared_org_payload()));
    web_session(&mut host, "qoder", "qoder.com");

    let reading = read_qoder(&host).unwrap();
    assert_eq!(reading.notice, None);
    assert_eq!(reading.quotas.len(), 1);
    assert!(reading.quotas[0]["id"]
        .as_str()
        .unwrap()
        .ends_with(":credits"));
    assert_eq!(
        reading.quotas[0]["nativeUsage"],
        json!({"used": 9680.0, "capacity": 21000.0, "unit": "credits"})
    );
    assert_eq!(host.asked.borrow().len(), 1);
    assert_eq!(host.asked.borrow()[0].0, WEB_GLOBAL_CREDITS);

    // 2. Even after an enterprise redirect, folded shared_quota in big_model_credits
    //    must not trigger a second organization-shared-usages request.
    let mut redirected_shared = enterprise_local_host(&home(), "enterprise-shared-token")
        .answer(WEB_GLOBAL_CREDITS, Ok(with_shared))
        .answer(WEB_GLOBAL_ORG_SHARED, Ok(shared_org_payload()));
    web_session(&mut redirected_shared, "qoder", "qoder.com");

    let reading = read_qoder(&redirected_shared).unwrap();
    assert_eq!(reading.quotas.len(), 1);
    assert!(!redirected_shared
        .asked
        .borrow()
        .iter()
        .any(|(url, _)| url == WEB_GLOBAL_ORG_SHARED));

    // 3. Plain web personal credits without enterprise redirect makes only one request.
    let mut personal_web = FakeHost::new(&home())
        .answer(
            WEB_GLOBAL_CREDITS,
            Ok(json!({
                "total_quota": {"quota_summary": {"used_value": 300, "limit_value": 2000}}
            })),
        )
        .answer(WEB_GLOBAL_ORG_SHARED, Ok(shared_org_payload()));
    web_session(&mut personal_web, "qoder", "qoder.com");

    let reading = read_qoder(&personal_web).unwrap();
    assert_eq!(reading.quotas.len(), 1);
    assert_eq!(reading.quotas[0]["usedPercent"], 15.0);
    assert_eq!(personal_web.asked.borrow().len(), 1);
    assert_eq!(personal_web.asked.borrow()[0].0, WEB_GLOBAL_CREDITS);
}

#[test]
fn enterprise_redirect_with_personal_credits_supplements_org_and_ignores_supplement_failure() {
    let base = home();
    let mut host = enterprise_local_host(&base, "enterprise-mixed-token")
        .answer(
            WEB_GLOBAL_CREDITS,
            Ok(json!({
                "userQuota": {"used": 20, "total": 100}
            })),
        )
        .answer(WEB_GLOBAL_ORG_SHARED, Ok(shared_org_payload()));
    web_session(&mut host, "qoder", "qoder.com");

    let reading = read_qoder(&host).unwrap();
    assert_eq!(reading.notice, None);
    assert_eq!(reading.quotas.len(), 2);
    assert!(reading.quotas[0]["id"]
        .as_str()
        .unwrap()
        .ends_with(":credits"));
    assert_eq!(reading.quotas[0]["usedPercent"], 20.0);
    assert_eq!(reading.quotas[0]["nativeUsage"]["capacity"], 100.0);
    assert!(reading.quotas[1]["id"]
        .as_str()
        .unwrap()
        .ends_with(":org-credits"));
    assert_eq!(reading.quotas[1]["usedPercent"], 47.9);
    assert_eq!(reading.quotas[1]["nativeUsage"]["capacity"], 20000.0);

    // When personal credits are shown, supplemental 401/500 does not break them.
    for failure in [HttpFailure::Status(401), HttpFailure::Status(500)] {
        let mut isolated = enterprise_local_host(&base, "enterprise-mixed-token")
            .answer(
                WEB_GLOBAL_CREDITS,
                Ok(json!({"userQuota": {"used": 300, "total": 2000}})),
            )
            .answer(WEB_GLOBAL_ORG_SHARED, Err(failure));
        web_session(&mut isolated, "qoder", "qoder.com");

        let reading = read_qoder(&isolated).unwrap();
        assert_eq!(reading.quotas.len(), 1);
        assert_eq!(reading.quotas[0]["usedPercent"], 15.0);
    }
}

#[test]
fn local_personal_usage_never_sends_web_session_and_parses_user_without_plan_confusion() {
    let base = home();
    let dat_path = std::path::Path::new(&base).join("AppData/com.qoder.app.stable/auth.v1.dat");
    let cipher = b"v10-qoder-local-personal".to_vec();
    let local_auth = json!({
        "schemaVersion": 1,
        "token": "local-personal-token",
        "user": {
            "id": "u-same-1",
            "name": "Alice",
            "email": "alice@example.com"
        }
    })
    .to_string();
    let local_usage = json!({
        "qoderUsage": {
            "userQuota": {"used": 20, "total": 100}
        }
    });

    // Even when a web session is saved, local personal usage must never send
    // the web cookie, and user.name must never be mistaken for a plan name.
    let mut host = FakeHost::new(&base)
        .answer_for(
            OPENAPI_GLOBAL,
            "Bearer local-personal-token",
            Ok(local_usage),
        )
        .answer(WEB_GLOBAL_ORG_SHARED, Ok(shared_org_payload()));
    host.files.insert(dat_path, Answer::Found(cipher.clone()));
    host.sealed.insert(
        [b"Qoder App|".as_slice(), cipher.as_slice()].concat(),
        Answer::Found(local_auth),
    );
    web_session(&mut host, "qoder", "qoder.com");

    let reading = read_qoder(&host).unwrap();
    assert_eq!(reading.quotas.len(), 1);
    assert!(reading.quotas[0]["id"]
        .as_str()
        .unwrap()
        .ends_with(":credits"));
    assert_eq!(reading.quotas[0]["usedPercent"], 20.0);
    assert_eq!(host.asked.borrow().len(), 1);
    assert_eq!(host.asked.borrow()[0].0, OPENAPI_GLOBAL);
    let acc = reading.account.unwrap();
    assert_eq!(acc["signIn"], "local");
    assert_eq!(acc["email"], "alice@example.com");
    assert_eq!(acc["plan"], Value::Null);
}

#[test]
fn organization_shared_fallback_propagates_sole_source_errors_and_never_masks_primary() {
    // 1. Primary 401 -> SignedOut, never calls organization-shared-usages.
    let mut signed_out = FakeHost::new(&home())
        .answer(WEB_GLOBAL_CREDITS, Err(HttpFailure::Status(401)))
        .answer(WEB_GLOBAL_ORG_SHARED, Ok(shared_org_payload()));
    web_session(&mut signed_out, "qoder", "qoder.com");
    assert!(matches!(read_qoder(&signed_out), Err(Unread::SignedOut(_))));
    assert!(!signed_out
        .asked
        .borrow()
        .iter()
        .any(|(url, _)| url == WEB_GLOBAL_ORG_SHARED));

    // 2. Primary 500 -> Transient, never calls organization-shared-usages.
    let mut server_err = FakeHost::new(&home())
        .answer(WEB_GLOBAL_CREDITS, Err(HttpFailure::Status(500)))
        .answer(WEB_GLOBAL_ORG_SHARED, Ok(shared_org_payload()));
    web_session(&mut server_err, "qoder", "qoder.com");
    assert!(matches!(
        read_qoder(&server_err),
        Err(Unread::Transient { .. })
    ));
    assert!(!server_err
        .asked
        .borrow()
        .iter()
        .any(|(url, _)| url == WEB_GLOBAL_ORG_SHARED));

    // 3. Explicit orgResourcePackage.available == false -> never calls organization-shared-usages.
    let mut unavailable = FakeHost::new(&home())
        .answer(
            WEB_GLOBAL_CREDITS,
            Ok(json!({
                "qoderUsage": {
                    "userQuota": {"used": 0, "total": 0},
                    "orgResourcePackage": {"available": false}
                }
            })),
        )
        .answer(WEB_GLOBAL_ORG_SHARED, Ok(shared_org_payload()));
    web_session(&mut unavailable, "qoder", "qoder.com");
    let reading = read_qoder(&unavailable).unwrap();
    assert!(reading.quotas.is_empty());
    assert_eq!(
        reading.notice,
        Some(tr!("Organization credits are unavailable."))
    );
    assert!(!unavailable
        .asked
        .borrow()
        .iter()
        .any(|(url, _)| url == WEB_GLOBAL_ORG_SHARED));

    // 4. Sole-source organization failure must fail the reading rather than
    //    turning into a "no credit allowance" notice: 401 -> SignedOut,
    //    500/timeout -> Transient. 403/404 after a 200 main response means
    //    no organization and keeps the "no credit allowance" notice.
    let expected_signed_out = tr!(
        "{{site}}'s sign-in in Agent HUD has ended. Sign in again on the agent's page under Settings > Quota, or below its quota in the HUD panel.",
        site = "Qoder"
    );
    let mut org_signed_out = FakeHost::new(&home())
        .answer(WEB_GLOBAL_CREDITS, Ok(zero_enterprise_big_model_credits()))
        .answer(WEB_GLOBAL_ORG_SHARED, Err(HttpFailure::Status(401)));
    web_session(&mut org_signed_out, "qoder", "qoder.com");
    match read_qoder(&org_signed_out) {
        Err(Unread::SignedOut(msg)) => assert_eq!(msg, expected_signed_out),
        Err(other) => panic!("expected SignedOut for 401, got {other:?}"),
        Ok(_) => panic!("expected SignedOut for 401, got Ok"),
    }
    let no_allowance = Some(tr!(
        "{{names}} reports no credit allowance for this plan.",
        names = "Qoder"
    ));
    for status_code in [403, 404] {
        let mut no_org = FakeHost::new(&home())
            .answer(WEB_GLOBAL_CREDITS, Ok(zero_enterprise_big_model_credits()))
            .answer(WEB_GLOBAL_ORG_SHARED, Err(HttpFailure::Status(status_code)));
        web_session(&mut no_org, "qoder", "qoder.com");
        let reading = read_qoder(&no_org).unwrap();
        assert!(reading.quotas.is_empty());
        assert_eq!(reading.notice, no_allowance);
    }
    for failure in [HttpFailure::Status(500), HttpFailure::Unreachable] {
        let mut org_failed = enterprise_local_host(&home(), "enterprise-fail-token")
            .answer(WEB_GLOBAL_CREDITS, Ok(zero_enterprise_big_model_credits()))
            .answer(WEB_GLOBAL_ORG_SHARED, Err(failure));
        web_session(&mut org_failed, "qoder", "qoder.com");
        assert!(matches!(
            read_qoder(&org_failed),
            Err(Unread::Transient { .. })
        ));
    }

    // 5. Personal zero allowance with HTTP 200 zero shared org quota keeps the original notice.
    let mut zero_personal = FakeHost::new(&home())
        .answer(WEB_GLOBAL_CREDITS, Ok(zero_enterprise_big_model_credits()))
        .answer(
            WEB_GLOBAL_ORG_SHARED,
            Ok(json!({"shared_quota": {"quota_summary": {"used_value": 0, "limit_value": 0}}})),
        );
    web_session(&mut zero_personal, "qoder", "qoder.com");
    let reading = read_qoder(&zero_personal).unwrap();
    assert!(reading.quotas.is_empty());
    assert_eq!(reading.notice, no_allowance);

    // 6. Unparseable main response still succeeds when organization-shared-usages has quota,
    //    preserves format_err when org is unparseable or 403/404, and surfaces 401.
    let mut main_empty_org_ok = FakeHost::new(&home())
        .answer(WEB_GLOBAL_CREDITS, Ok(json!({})))
        .answer(WEB_GLOBAL_ORG_SHARED, Ok(shared_org_payload()));
    web_session(&mut main_empty_org_ok, "qoder", "qoder.com");
    let reading = read_qoder(&main_empty_org_ok).unwrap();
    assert_eq!(reading.quotas.len(), 1);
    assert_eq!(reading.quotas[0]["usedPercent"], 47.9);

    for org_answer in [
        Ok(json!({})),
        Err(HttpFailure::Status(403)),
        Err(HttpFailure::Status(404)),
    ] {
        let mut both_empty = FakeHost::new(&home())
            .answer(WEB_GLOBAL_CREDITS, Ok(json!({})))
            .answer(WEB_GLOBAL_ORG_SHARED, org_answer);
        web_session(&mut both_empty, "qoder", "qoder.com");
        assert_eq!(read_qoder(&both_empty).err(), Some(format_err("Qoder")));
    }

    let mut main_empty_org_401 = FakeHost::new(&home())
        .answer(WEB_GLOBAL_CREDITS, Ok(json!({})))
        .answer(WEB_GLOBAL_ORG_SHARED, Err(HttpFailure::Status(401)));
    web_session(&mut main_empty_org_401, "qoder", "qoder.com");
    assert!(matches!(
        read_qoder(&main_empty_org_401),
        Err(Unread::SignedOut(_))
    ));
}
