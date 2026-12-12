use super::*;
use crate::account::fake::FakeHost;
use crate::Os;

const KEYCHAIN: &str = "ai.meta.dev.credentials|meta";

fn keychain_host(answer: Result<Value, HttpFailure>) -> FakeHost {
    let mut host = FakeHost::new("/home/test");
    host.secrets.insert(
        KEYCHAIN.into(),
        Answer::Found(json!({"access_token": "dca:test-token"}).to_string()),
    );
    host.answer(KEY_URL, answer)
}

#[test]
fn both_windows_and_the_plan_are_read_with_the_keychain_token() {
    let host = keychain_host(Ok(json!({
        "subs_tier_name": "Muse Code Power Usage",
        "key": "LLM|discarded",
        "subs_usage": {
            "five_hour": {"used_percent": 42.0, "resets_at": "2026-12-12T20:00:00Z"},
            "weekly": {"used_percent": 10.0, "resets_at": 1793000000}
        }
    })));
    let reading = read(&host).unwrap();
    assert_eq!(reading.provider, "muse-code");
    assert_eq!(reading.quotas.len(), 2);
    assert_eq!(reading.quotas[0]["name"], "5-hour limit");
    assert_eq!(reading.quotas[0]["usedPercent"], 42.0);
    assert_eq!(reading.quotas[0]["windowDurationSeconds"], 18000.0);
    assert_eq!(reading.quotas[0]["resetAt"], "2026-12-12T20:00:00+00:00");
    assert_eq!(reading.quotas[0]["vendor"], "muse-code");
    assert_eq!(reading.quotas[1]["name"], "Weekly limit");
    assert_eq!(reading.quotas[1]["windowDurationSeconds"], 604800.0);
    let account = reading.account.unwrap();
    assert_eq!(account["plan"], "Muse Code Power Usage");
    // The token went only to the CLI's own subscription request, and the
    // inference key in the answer is nowhere in the reading.
    assert_eq!(host.asked.borrow().len(), 1);
    assert_eq!(host.asked.borrow()[0].0, KEY_URL);
    assert!(!format!("{:?}", reading.quotas).contains("discarded"));
}

#[test]
fn an_idle_window_is_omitted_and_the_plan_still_shows() {
    let host = keychain_host(Ok(json!({"subs_tier_name": "Muse Code Power Usage"})));
    let reading = read(&host).unwrap();
    assert!(reading.quotas.is_empty());
    assert!(reading.notice.is_some());
    assert_eq!(reading.account.unwrap()["plan"], "Muse Code Power Usage");
    assert!(PROVIDER.keeps_unreported_windows);
}

#[test]
fn a_refused_sign_in_is_signed_out() {
    for status in [401, 403] {
        let host = keychain_host(Err(HttpFailure::Status(status)));
        assert!(matches!(read(&host), Err(Unread::SignedOut(_))));
    }
}

#[test]
fn no_sign_in_is_a_notice_not_a_failure() {
    let host = FakeHost::new("/home/test");
    let reading = read(&host).unwrap();
    assert!(reading.quotas.is_empty());
    assert!(reading.account.is_none());
    assert!(reading.notice.unwrap().contains("muse login"));
    assert!(host.asked.borrow().is_empty());
}

#[test]
fn the_auth_file_stands_in_where_there_is_no_keychain() {
    let mut host = FakeHost::new("/home/test");
    host.os = Os::Linux;
    let host = host
        .file(
            "/home/test/.config/muse/auth.json",
            &json!({"token": "dca:linux-token"}).to_string(),
        )
        .answer(
            KEY_URL,
            Ok(json!({
                "subs_tier_name": "Muse Code High Usage",
                "subs_usage": [
                    {"window_seconds": 18000, "used_percent": 5.0, "resets_at": "2026-12-12T20:00:00Z"},
                    {"window_seconds": 604800, "used_percent": 80.0, "resets_at": "2026-12-19T20:00:00Z"}
                ]
            })),
        );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 2);
    assert_eq!(reading.quotas[1]["status"], "warning");
    assert_eq!(
        host.asked.borrow()[0].1.as_deref(),
        Some("Bearer dca:linux-token")
    );
}
