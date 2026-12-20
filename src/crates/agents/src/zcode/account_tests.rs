use super::credentials::{credential_key_from_secret, open_value, v2_dir, Opener};
use super::*;
use crate::account::account_id;
use crate::account::fake::FakeHost;
use crate::account::Answer;
use crate::account::HttpFailure;
use serde_json::json;

fn home() -> String {
    std::env::temp_dir()
        .join("agent-hud-zcode-fixture")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn decrypts_official_enc_v1_fixture_and_queries_zcode_balance_with_bundle_version() {
    let key =
        credential_key_from_secret("zcode-credential-fallback:darwin:/Users/zcode-test:test-user");
    let cipher = "enc:v1:AAECAwQFBgcICQoL.NTIF8rgqI66J7hvPIwTD8g.QTtgwDlfAEvz72ttQggYC2KZyVwLVA";
    assert_eq!(
        open_value(cipher, &key).as_deref(),
        Some("official-fixture-token")
    );

    let base = home();
    let creds_path = std::path::Path::new(&base).join(".zcode/v2/credentials.json");
    let plist_path = std::path::Path::new(&base).join("Applications/ZCode.app/Contents/Info.plist");
    let host = FakeHost::new(&base)
        .env(
            "ZCODE_CREDENTIAL_SECRET",
            "zcode-credential-fallback:darwin:/Users/zcode-test:test-user",
        )
        .file(
            plist_path.to_str().unwrap(),
            "<plist><dict><key>CFBundleShortVersionString</key><string>3.17.2</string></dict></plist>",
        )
        .file(
            creds_path.to_str().unwrap(),
            &json!({
                "zcodejwttoken": cipher,
                "oauth:active_provider": "bigmodel",
                "oauth:bigmodel:user_info": json!({
                    "id": "z-user-1",
                    "email": "zcode@example.com",
                    "name": "ZCode User"
                }).to_string(),
            })
            .to_string(),
        )
        .answer_for(
            "https://zcode.z.ai/api/v1/zcode-plan/billing/balance?app_version=3.17.2",
            "Bearer official-fixture-token",
            Ok(json!({
                "success": true,
                "data": {
                    "plans": [{"name": "ZCode Pro", "status": "active"}],
                    "balances": [{
                        "name": "Monthly Credits",
                        "total_units": 1000,
                        "used_units": 250,
                        "remaining_units": 750,
                        "period_end": 1_796_083_200_i64
                    }]
                }
            })),
        );

    let reading = read(&host).unwrap();
    assert_eq!(reading.provider, "zcode");
    assert_eq!(reading.quotas.len(), 1);
    assert_eq!(reading.quotas[0]["vendor"], "zcode");
    assert_eq!(reading.quotas[0]["usedPercent"], 25.0);
    assert_eq!(reading.quotas[0]["nativeUsage"]["capacity"], 1000.0);
    assert_eq!(reading.quotas[0]["nativeUsage"]["unit"], "units");
    let acc = reading.account.unwrap();
    assert_eq!(acc["provider"], "zcode");
    assert_eq!(acc["plan"], "ZCode Pro");
    assert_eq!(acc["email"], "zcode@example.com");

    // 401 maps to signedOut.
    let expired = host.answer_for(
        "https://zcode.z.ai/api/v1/zcode-plan/billing/balance?app_version=3.17.2",
        "Bearer official-fixture-token",
        Err(HttpFailure::Status(401)),
    );
    assert_eq!(read(&expired).err().unwrap().kind(), "signedOut");
}

const V2_PATH: &str = "/tmp/zc/.zcode/v2/credentials.json";

/// `V2_PATH` as `read` builds it from the home folder, with this system's separators.
fn v2_path() -> std::path::PathBuf {
    v2_dir(&FakeHost::new("/tmp/zc")).join("credentials.json")
}

/// The account for `v2_path`: ZCode hashes the path as written on its own system.
fn v2_account() -> String {
    let hash = ring::digest::digest(
        &ring::digest::SHA256,
        v2_path().to_string_lossy().as_bytes(),
    );
    hash.as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn zcode_4_files_its_key_under_the_hash_of_its_credentials_path_as_the_system_writes_it() {
    // Joined part by part, so Windows gets a backslash before every part, as ZCode's
    // Node code writes the path it hashes; "/tmp/zc/.zcode/v2/credentials.json" on Unix.
    let host = FakeHost::new("/tmp/zc");
    let native = host
        .home()
        .join(".zcode")
        .join("v2")
        .join("credentials.json");
    assert_eq!(v2_path().to_string_lossy(), native.to_string_lossy());
}
/// Sealed by Node's crypto as ZCode 4.0 does, under 32 bytes of 7.
const V2_OS: &str = "enc:v2:os:4bb06f8e4e3a7715d201d573:AQEBAQEBAQEBAQEB.olvYDp-KcMF_owVnlh9o6A.ANOk0fnHmHujsfFVH1wVXw";
const V2_OS_KEY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc";

fn v2_host(key: Answer<String>) -> FakeHost {
    let mut host = FakeHost::new("/tmp/zc");
    host.secrets
        .insert(format!("ZCode Credential Encryption|{}", v2_account()), key);
    host
}

#[test]
fn opens_zcode_4_values_with_the_key_from_the_credential_store() {
    let host = v2_host(Answer::Found(format!("{V2_OS_KEY}\n")));
    let opener = Opener::new(&host, v2_path());
    assert_eq!(opener.open(V2_OS).unwrap(), "v2-fixture-token");
}

#[test]
fn zcode_4_values_under_another_key_are_not_unlocked() {
    let host = v2_host(Answer::Found(
        "CAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAg".into(),
    ));
    let opener = Opener::new(&host, v2_path());
    assert_eq!(
        opener.open(V2_OS).unwrap_err().reason(),
        "ZCode's encrypted sign-in could not be unlocked."
    );
}

#[test]
fn zcode_4_says_why_its_key_could_not_be_read_instead_of_signed_out() {
    for (answer, kind, reason) in [
        (Answer::Denied, "failed", "ZCode encrypted its sign-in, and keychain access was refused. Agent HUD asks again after it restarts."),
        (Answer::Missing, "failed", "ZCode encrypted its sign-in, but its keychain item is missing."),
        (Answer::Unsupported, "failed", "ZCode encrypted its sign-in; this system cannot unlock it yet."),
    ] {
        let host = v2_host(answer).file(
            V2_PATH,
            &json!({ "zcodejwttoken": V2_OS }).to_string(),
        );
        let unread = read(&host).err().unwrap();
        assert_eq!((unread.kind(), unread.reason()), (kind, reason));
        assert!(host.asked.borrow().is_empty());
    }
}

#[test]
fn opens_zcode_4_values_under_a_managed_secret_file() {
    let host = FakeHost::new("/tmp/zc").file(
        "/tmp/zc/.zcode/v2/credential-secret",
        "managed-secret-0123456789abcdefghijklmnop",
    );
    let opener = Opener::new(&host, v2_path());
    assert_eq!(
        opener
            .open("enc:v2:env:0653c83e72b32bebce1be480:AQEBAQEBAQEBAQEB.eYr2PijK4Y9BtSsY-yibbA.QtRkl4D0T-Q99NXI")
            .unwrap(),
        "v2-env-token"
    );
}

#[test]
fn an_unknown_zcode_format_is_not_sent_as_a_token() {
    let host = FakeHost::new("/tmp/zc").file(
        V2_PATH,
        &json!({ "zcodejwttoken": "enc:v3:something" }).to_string(),
    );
    assert_eq!(
        read(&host).err().unwrap().reason(),
        "ZCode encrypted its sign-in; this system cannot unlock it yet."
    );
    assert!(host.asked.borrow().is_empty());
}

const BIGMODEL_QUOTA: &str = "https://open.bigmodel.cn/api/monitor/usage/quota/limit";
const ZAI_QUOTA: &str = "https://api.z.ai/api/monitor/usage/quota/limit";
const BALANCE: &str = "https://zcode.z.ai/api/v1/zcode-plan/billing/balance?app_version=3.17.2";
/// Sealed as `V2_OS` is: the login, its profile, the BigModel account linked
/// to it, a login of the plan's own family and a link to another login.
const V2_LOGIN: &str =
    "enc:v2:os:4bb06f8e4e3a7715d201d573:EBAQEBAQEBAQEBAQ.pdjrxcjWVKi3-o3GR2Mx1Q.3-TtB50M";
const V2_PROFILE: &str = "enc:v2:os:4bb06f8e4e3a7715d201d573:ERERERERERERERER.MqVqQ_tYMINoBTPGfRDe-A.2aZxzXCbAVxIwqAC0lzydtDMR6kYT155bekz0PzDQ-oCLGw53HXFK8v3-qT5l1YEZnGz9ChWsK2NMnmDhHjGPoy8naCp_Q";
const V2_LINKED: &str = "enc:v2:os:4bb06f8e4e3a7715d201d573:EhISEhISEhISEhIS.SuJQIVdmqB9_STd4KJWUtA.vXI6Pj9tVd8VxyQwh9LB7o82mvx-KZO07m_b1lwtWnNAihlhGd7NSjzqWHwAhmEjNEeElTb96Yc4jNOm1-8lrr5MlxUWQKISckfEIGEG-yMj6e0m";
const V2_OWN_LOGIN: &str =
    "enc:v2:os:4bb06f8e4e3a7715d201d573:ExMTExMTExMTExMT.tuqLqQ3n67jUqgzZDXm8aA.2XDkzv_aSo0";
const V2_OWN_TOKEN: &str = "enc:v2:os:4bb06f8e4e3a7715d201d573:FBQUFBQUFBQUFBQU.fgEn7k3OoUVt3_xjkuvonw.4-L3b7p8dD2FKM3GN_KPG6I";
const V2_OWN_PROFILE: &str = "enc:v2:os:4bb06f8e4e3a7715d201d573:FRUVFRUVFRUVFRUV.3sQnVBQqF7u9zRSe1VG6cQ.kvC_IqVh3Pc_oxtowhNfKH8wjV685Em1F94B9D-eF-4Byph-EEc_leYPTLWVww";
const V2_FOREIGN_LINK: &str = "enc:v2:os:4bb06f8e4e3a7715d201d573:FhYWFhYWFhYWFhYW.Wek02sBP9LAUjzXwhFMmSA.6MbLlPD0jnMI5g-wVNX5bYu04096GPQAfKc87KwlGboT_Ur2i7gOaQmZpToBKUbM04U6gPwipmwSql2CGR1jnZUHta35BlK0lKcOtCguhYOauAul5Ws2iE0";

/// The plan's credit windows as BigModel answers: five hours and a week.
fn credit_limits() -> Value {
    let soon = chrono::Utc::now().timestamp_millis() + 3_600_000;
    json!({"success": true, "code": 200, "data": {"level": "lite", "limits": [
        {"type": "CREDIT_LIMIT", "unit": 3, "number": 5, "usage": 2000,
         "currentValue": 500, "remaining": 1500, "percentage": 25, "nextResetTime": soon},
        {"type": "CREDIT_LIMIT", "unit": 6, "number": 1, "usage": 1000,
         "currentValue": 50, "remaining": 950, "percentage": 5,
         "nextResetTime": soon + 604_800_000},
    ]}})
}

fn linked_login(quota: Result<Value, HttpFailure>) -> FakeHost {
    v2_host(Answer::Found(format!("{V2_OS_KEY}\n")))
        .file(
            V2_PATH,
            &json!({
                "zcodejwttoken": V2_OS,
                "oauth:active_provider": V2_LOGIN,
                "oauth:zai_cn:user_info": V2_PROFILE,
                "oauth:linked_bigmodel": V2_LINKED,
            })
            .to_string(),
        )
        .answer_for(BIGMODEL_QUOTA, "Bearer linked-plan-token", quota)
}

fn own_login(quota: Result<Value, HttpFailure>) -> FakeHost {
    v2_host(Answer::Found(format!("{V2_OS_KEY}\n")))
        .file(
            V2_PATH,
            &json!({
                "zcodejwttoken": V2_OS,
                "oauth:active_provider": V2_OWN_LOGIN,
                "oauth:bigmodel:user_info": V2_OWN_PROFILE,
                "oauth:bigmodel:access_token": V2_OWN_TOKEN,
            })
            .to_string(),
        )
        .answer_for(BIGMODEL_QUOTA, "Bearer direct-plan-token", quota)
}

fn balance() -> Value {
    json!({"success": true, "data": {
        "plans": [{"name": "ZCode Pro", "status": "active"}],
        "balances": [{"name": "Monthly Credits", "total_units": 1000, "used_units": 250}],
    }})
}

fn two_plan_login(bigmodel: Result<Value, HttpFailure>) -> FakeHost {
    FakeHost::new("/tmp/zc")
        .file(
            V2_PATH,
            &json!({
                "zcodejwttoken": "start-token",
                "oauth:active_provider": "zai",
                "oauth:zai:user_info": json!({"id": "zai-user"}).to_string(),
                "oauth:zai:access_token": "zai-plan-token",
                "oauth:linked_bigmodel": json!({
                    "userId": "zai-user", "customerId": "bm-customer-1",
                    "accessToken": "linked-plan-token",
                }).to_string(),
            })
            .to_string(),
        )
        .answer_for(BIGMODEL_QUOTA, "Bearer linked-plan-token", bigmodel)
        .answer_for(ZAI_QUOTA, "Bearer zai-plan-token", Ok(credit_limits()))
        .answer_for(BALANCE, "Bearer start-token", Ok(balance()))
}

#[test]
fn reads_the_coding_plan_through_the_bigmodel_account_linked_to_the_login() {
    let host = linked_login(Ok(credit_limits()));
    let reading = read(&host).unwrap();
    let id = account_id("zcode", &["bm-customer-1"]);
    let account = reading.account.unwrap();
    assert_eq!(account["id"], id.as_str());
    assert_eq!(account["provider"], "zcode");
    assert_eq!(account["label"], "zcode@example.com");
    assert_eq!(account["email"], "zcode@example.com");
    assert_eq!(account["plan"], "lite");
    assert_eq!(account["signIn"], "local");
    assert_eq!(reading.quotas.len(), 2);
    let five_hours = &reading.quotas[0];
    assert_eq!(five_hours["id"], format!("{id}:CREDIT_LIMIT:3:5").as_str());
    assert_eq!(five_hours["vendor"], "zcode");
    assert_eq!(five_hours["windowDurationSeconds"], 18000.0);
    assert_eq!(five_hours["usedPercent"], 25.0);
    assert!(five_hours["resetAt"].as_str().is_some());
    assert_eq!(
        five_hours["nativeUsage"],
        json!({"used": 500.0, "capacity": 2000.0, "unit": "credits"})
    );
    assert_eq!(five_hours["consumerSource"], "zcode");
    assert_eq!(
        five_hours["consumerRoutes"],
        json!(["zhipuai-coding-plan", "pi#zai-coding-cn"])
    );
    assert_eq!(
        reading.quotas[1]["id"],
        format!("{id}:CREDIT_LIMIT:6:1").as_str()
    );
    assert_eq!(reading.quotas[1]["windowDurationSeconds"], 604800.0);
    assert_eq!(reading.quotas[1]["usedPercent"], 5.0);
    // The start plan is asked for as well, so that an account with both
    // shows both. The fake answers Unreachable: the plan's windows are
    // returned with a transient failure, not as a complete reading.
    assert_eq!(
        *host.asked.borrow(),
        [
            (
                BIGMODEL_QUOTA.to_owned(),
                Some("Bearer linked-plan-token".into())
            ),
            (BALANCE.to_owned(), Some("Bearer v2-fixture-token".into())),
        ]
    );
    assert!(reading.additional_accounts.is_empty());
    assert!(reading.notice.is_none());
    assert!(matches!(reading.failure, Some(Unread::Transient { .. })));
}

#[test]
fn an_account_with_a_coding_plan_and_the_start_plan_shows_both() {
    let host = linked_login(Ok(credit_limits())).answer_for(
        BALANCE,
        "Bearer v2-fixture-token",
        Ok(balance()),
    );
    let reading = read(&host).unwrap();
    let plan = reading.account.clone().unwrap();
    let start_plan = &reading.additional_accounts[0];
    assert_eq!(plan["plan"], "lite");
    assert_eq!(start_plan["plan"], "ZCode Pro");
    assert_ne!(plan["id"], start_plan["id"]);
    // Each account keeps the windows read for it.
    let owners: Vec<&str> = reading
        .quotas
        .iter()
        .map(|quota| quota["accountId"].as_str().unwrap())
        .collect();
    assert_eq!(
        owners,
        [
            plan["id"].as_str().unwrap(),
            plan["id"].as_str().unwrap(),
            start_plan["id"].as_str().unwrap(),
        ]
    );
    assert_eq!(reading.quotas[2]["usedPercent"], 25.0);
    assert!(reading.failure.is_none());

    // A start plan without allowances adds no account and no notice.
    let host = linked_login(Ok(credit_limits())).answer_for(
        BALANCE,
        "Bearer v2-fixture-token",
        Ok(json!({"success": true, "data": {"plans": [], "balances": []}})),
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 2);
    assert!(reading.additional_accounts.is_empty());
    assert!(reading.notice.is_none());
    assert!(reading.failure.is_none());
}

/// What ZCode 4.2's service answers for an account with a start plan, as its
/// own log shows it: one plan granting GLM-5.4 tokens once, until it ends.
fn weekend_build() -> Value {
    json!({"code": 0, "msg": "", "data": {
        "server_time": 1_797_649_550,
        "plans": [{
            "user_plan_id": "upl-1",
            "plan_id": "zcode-v3-start-plan-1218-e38c",
            "name": "ZCODE WEEKEND BUILD",
            "status": "active",
            "starts_at": 1_797_599_826,
            "ends_at": 1_797_814_800,
            "entitlements": [{
                "entitlement_id": "ent-zcode-v3-start-plan-1218-e38c-1",
                "show_name": "GLM-5.4",
                "meter": "model_usage",
                "unit_type": "token",
                "capabilities": ["model:glm-5.4"],
                "grant_units": 100_000_000,
                "period": "one_time",
            }],
        }],
        "balances": [{
            "bucket_id": "bucket-1",
            "plan_id": "zcode-v3-start-plan-1218-e38c",
            "entitlement_id": "ent-zcode-v3-start-plan-1218-e38c-1",
            "show_name": "GLM-5.4",
            "unit_type": "token",
            "capabilities": ["model:glm-5.4"],
            "total_units": 100_000_000,
            "used_units": 25_000_000,
            "remaining_units": 75_000_000,
            "period_start": 1_797_599_826,
            "period_end": 1_797_814_800,
            "expires_at": 1_797_814_800,
        }],
    }})
}

#[test]
fn the_start_plan_is_asked_for_with_the_device_zcode_names() {
    let state = v2_path().with_file_name("telemetry-state.json");
    let host = linked_login(Ok(credit_limits()))
        .file(
            state.to_str().unwrap(),
            r#"{"deviceMid":"device-1","lastDailyActiveDate":"2026-12-18"}"#,
        )
        .answer_for(BALANCE, "Bearer v2-fixture-token", Ok(weekend_build()));
    let reading = read(&host).unwrap();
    // Each is asked with only what its service needs: the device is ZCode's
    // own, and none of ZCode's other headers are sent.
    assert_eq!(
        *host.headers.borrow(),
        [
            vec![],
            vec![
                ("Accept".to_owned(), "application/json".to_owned()),
                ("X-Device-Mid".to_owned(), "device-1".to_owned()),
            ],
        ]
    );
    let plan = reading.account.clone().unwrap();
    let start_plan = &reading.additional_accounts[0];
    assert_eq!(plan["plan"], "lite");
    assert_eq!(start_plan["plan"], "ZCODE WEEKEND BUILD");
    assert_eq!(reading.quotas.len(), 3);
    let row = &reading.quotas[2];
    assert_eq!(
        row["id"],
        format!("{}:balance", start_plan["id"].as_str().unwrap()).as_str()
    );
    // Named for its plan, as a coding plan's windows are, and for its model.
    assert_eq!(row["accountId"], start_plan["id"].as_str().unwrap());
    assert_eq!(row["account"], "ZCODE WEEKEND BUILD");
    assert_eq!(row["name"], "GLM-5.4");
    assert_eq!(row["shortLabel"], "GLM-5.4");
    assert_eq!(row["usedPercent"], 25.0);
    assert_eq!(row["resetAt"], "2026-12-21T01:00:00+00:00");
    assert_eq!(
        row["nativeUsage"],
        json!({"used": 25_000_000.0, "capacity": 100_000_000.0, "unit": "tokens"})
    );

    // Without the file no device is named. A balance that names no model
    // otherwise is named for the one it is for.
    let host = linked_login(Ok(credit_limits())).answer_for(
        BALANCE,
        "Bearer v2-fixture-token",
        Ok(weekend_build()),
    );
    let reading = read(&host).unwrap();
    assert_eq!(
        *host.headers.borrow(),
        [
            vec![],
            vec![("Accept".to_owned(), "application/json".to_owned())]
        ]
    );
    assert_eq!(reading.quotas[2]["name"], "GLM-5.4");
    // ... otherwise for the one it is for, as the service spells its id.
    let mut unnamed = weekend_build();
    unnamed["data"]["balances"][0]
        .as_object_mut()
        .unwrap()
        .remove("show_name");
    let host = linked_login(Ok(credit_limits())).answer_for(
        BALANCE,
        "Bearer v2-fixture-token",
        Ok(unnamed),
    );
    assert_eq!(read(&host).unwrap().quotas[2]["name"], "glm-5.4");
}

#[test]
fn a_refused_balance_request_keeps_the_coding_plan_without_a_transient_failure() {
    // Asked without the device ZCode names, the service answers HTTP 400:
    // neither a sign-in's end nor a temporary failure. The coding plan stands
    // as read.
    let host = linked_login(Ok(credit_limits())).answer_for(
        BALANCE,
        "Bearer v2-fixture-token",
        Err(HttpFailure::Status(400)),
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 2);
    assert!(reading.failure.is_none());
    assert!(reading.notice.is_none());
}

#[test]
fn a_login_of_the_plan_family_reads_it_with_its_own_sign_in() {
    let host = own_login(Ok(credit_limits()));
    let reading = read(&host).unwrap();
    let account = reading.account.unwrap();
    assert_eq!(account["id"], account_id("zcode", &["bm-user-1"]).as_str());
    assert_eq!(account["label"], "coder@example.com");
    assert_eq!(reading.quotas.len(), 2);
}

#[test]
fn without_a_coding_plan_the_start_plan_is_read_as_before() {
    let host = own_login(Ok(json!({
        "code": 500,
        "success": false,
        "msg": "The current user does not have a coding plan",
    })))
    .answer_for(
        BALANCE,
        "Bearer v2-fixture-token",
        Ok(json!({"success": true, "data": {
            "plans": [{"name": "ZCode Pro", "status": "active"}],
            "balances": [],
        }})),
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.account.unwrap()["plan"], "ZCode Pro");
    assert_eq!(
        *host.asked.borrow(),
        [
            (
                BIGMODEL_QUOTA.to_owned(),
                Some("Bearer direct-plan-token".into())
            ),
            (BALANCE.to_owned(), Some("Bearer v2-fixture-token".into())),
        ]
    );
}

#[test]
fn a_linked_account_of_another_login_is_not_used() {
    let host = v2_host(Answer::Found(format!("{V2_OS_KEY}\n")))
        .file(
            V2_PATH,
            &json!({
                "zcodejwttoken": V2_OS,
                "oauth:active_provider": V2_LOGIN,
                "oauth:zai_cn:user_info": V2_PROFILE,
                "oauth:linked_bigmodel": V2_FOREIGN_LINK,
            })
            .to_string(),
        )
        .answer_for(
            BALANCE,
            "Bearer v2-fixture-token",
            Ok(json!({"success": true, "data": {"plans": [], "balances": []}})),
        );
    assert!(read(&host).unwrap().account.is_some());
    assert_eq!(
        *host.asked.borrow(),
        [(BALANCE.to_owned(), Some("Bearer v2-fixture-token".into()))]
    );
}

#[test]
fn an_ended_coding_plan_sign_in_does_not_hide_other_plans() {
    // The service refuses it in the answer as well as with the status.
    for quota in [
        Err(HttpFailure::Status(401)),
        Err(HttpFailure::Status(403)),
        Ok(json!({"code": 401, "msg": "token expired or incorrect"})),
        Ok(json!({"code": 403, "msg": "token expired or incorrect"})),
    ] {
        let host = linked_login(quota.clone()).answer_for(
            BALANCE,
            "Bearer v2-fixture-token",
            Ok(balance()),
        );
        let reading = read(&host).unwrap();
        assert_eq!(reading.quotas.len(), 1);
        assert_eq!(reading.account.unwrap()["plan"], "ZCode Pro");
        assert!(reading.failure.is_none());
        assert!(reading
            .notice
            .unwrap()
            .contains("BigModel coding plan sign-in has ended"));
        assert_eq!(host.asked.borrow().len(), 2);

        let host = two_plan_login(quota.clone());
        let reading = read(&host).unwrap();
        assert_eq!(reading.quotas.len(), 3);
        assert!(reading.failure.is_none());
        assert!(reading
            .notice
            .unwrap()
            .contains("BigModel coding plan sign-in has ended"));
        assert_eq!(host.asked.borrow().len(), 3);

        let host = linked_login(quota).answer_for(
            BALANCE,
            "Bearer v2-fixture-token",
            Err(HttpFailure::Status(401)),
        );
        assert_eq!(read(&host).err().unwrap().kind(), "signedOut");
        assert_eq!(host.asked.borrow().len(), 2);
    }
}

#[test]
fn an_ended_start_plan_sign_in_does_not_hide_the_coding_plan() {
    for status in [401, 403] {
        let host = linked_login(Ok(credit_limits())).answer_for(
            BALANCE,
            "Bearer v2-fixture-token",
            Err(HttpFailure::Status(status)),
        );
        let reading = read(&host).unwrap();
        assert_eq!(reading.quotas.len(), 2);
        assert_eq!(reading.account.unwrap()["plan"], "lite");
        assert!(reading.failure.is_none());
        assert!(reading
            .notice
            .unwrap()
            .contains("start plan sign-in has ended"));
    }
}

#[test]
fn temporary_failures_return_partial_readings_with_a_transient_failure() {
    for failure in [
        HttpFailure::Unreachable,
        HttpFailure::Status(429),
        HttpFailure::Status(503),
        HttpFailure::Limited {
            retry_after: Some(60),
        },
    ] {
        let host = linked_login(Err(failure)).answer_for(
            BALANCE,
            "Bearer v2-fixture-token",
            Ok(balance()),
        );
        let reading = read(&host).unwrap();
        assert_eq!(reading.quotas.len(), 1);
        assert_eq!(reading.account.unwrap()["plan"], "ZCode Pro");
        assert_eq!(reading.failure, Some(failure.unread()));

        let host = linked_login(Ok(credit_limits())).answer_for(
            BALANCE,
            "Bearer v2-fixture-token",
            Err(failure),
        );
        let reading = read(&host).unwrap();
        assert_eq!(reading.quotas.len(), 2);
        assert_eq!(reading.account.unwrap()["plan"], "lite");
        assert_eq!(reading.failure, Some(failure.unread()));
    }
    let host = two_plan_login(Err(HttpFailure::Unreachable));
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 3);
    assert!(matches!(reading.failure, Some(Unread::Transient { .. })));
}

#[test]
fn an_unrecognized_no_plan_answer_does_not_fail_the_start_plan_reading() {
    let host = linked_login(Ok(json!({
        "code": 500, "success": false, "msg": "This account is not entitled to a coding plan",
    })))
    .answer_for(BALANCE, "Bearer v2-fixture-token", Ok(balance()));
    let reading = read(&host).unwrap();
    assert_eq!(reading.account.unwrap()["plan"], "ZCode Pro");
    assert_eq!(reading.quotas.len(), 1);
    assert!(reading.failure.is_none());
}

#[test]
fn cancellation_stops_before_each_remaining_request() {
    for count in 0..3 {
        let mut host = two_plan_login(Ok(credit_limits()));
        host.cancel_after_requests = Some(count);
        assert_eq!(
            read(&host).err().unwrap().reason(),
            "Account reading was stopped"
        );
        let asked = host.asked.borrow();
        let urls: Vec<_> = asked.iter().map(|(url, _)| url.as_str()).collect();
        assert_eq!(urls, [BIGMODEL_QUOTA, ZAI_QUOTA, BALANCE][..count]);
    }
}
