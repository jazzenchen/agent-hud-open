use super::{account::read, cache};
use crate::account::{fake::FakeHost, Answer, FileInfo, HttpFailure, QuotaReading, Unread};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use chrono::Utc;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::atomic::Ordering};

const SLOT: &str = "test|personal";
const FILE: &str = "/u/AppData/Grok Bot/sand-secrets.json";
const DIR: &str = "/u/AppData/Grok Bot/sand-client-persistence";
const WEEKLY: &str = "https://api2.cursor.sh/aiserver.v1.DashboardService/GetSandUsageStatus";
const BLOB: &[u8] = b"v10abcdefghijklmnop";

fn token(subject: &str, left: i64) -> String {
    let claims = json!({"sub":subject,"exp":Utc::now().timestamp()+left});
    format!("fake.{}.test", URL_SAFE_NO_PAD.encode(claims.to_string()))
}

fn record(slot: &str, team: bool) -> String {
    let id = format!("{:x}", Sha256::digest(slot.as_bytes()));
    let mut account = json!({"cursor-access-token":STANDARD.encode(BLOB)});
    if team {
        account["cursor-selected-team-id"] = json!("team");
    }
    let accounts = json!({"active":id,"accounts":{(id):account}});
    json!({"version":1,"cursor-accounts":accounts.to_string()}).to_string()
}

fn stored(host: FakeHost, key: &str, schema: u64, value: Value) -> FakeHost {
    let file = cache::path(Path::new(DIR), key);
    host.file(
        file.to_str().unwrap(),
        &json!({"schemaVersion":schema,"value":value}).to_string(),
    )
}

fn fixture(opened: Answer<String>) -> FakeHost {
    let mut host = stored(FakeHost::new("/u"), cache::ACCOUNT_KEY, 1, json!(SLOT))
        .file(FILE, &record(SLOT, false));
    host.sealed
        .insert([b"Grok Bot|".as_slice(), BLOB].concat(), opened);
    host.consent.store(true, Ordering::Relaxed);
    host.quota_levels.insert("cursor".into(), QuotaReading::Off);
    host
}

fn signed_in() -> FakeHost {
    fixture(Answer::Found(token(SLOT, 3600)))
}

fn cached(host: FakeHost) -> FakeHost {
    let now = Utc::now().timestamp_millis();
    stored(
        host,
        &cache::quota_key(SLOT),
        3,
        json!({
            "kind":"present","selectedTeamId":null,"expiresAtMs":now+60_000,
            "reading":{"readAtMs":now-60_000,"usage":{
                "hasNonZeroIncludedLimit":true,"isSandTrial":false,"percentUsed":4.0
            }}
        }),
    )
}

#[test]
fn the_bot_can_read_its_own_week_without_cursor_or_a_quota_cache() {
    let key = token(SLOT, 3600);
    let status = json!({
        "usagePercent": 12.75,
        "hasNonZeroIncludedLimit": true,
        "isUnified": true,
        "cursorPlanName": "Premium",
        "nextResetTimestampUtc": "2030-01-02T11:00:00Z"
    });
    let host = fixture(Answer::Found(key.clone())).answer_for(
        WEEKLY,
        &format!("Bearer {key}"),
        Ok(status),
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 1);
    assert_eq!(reading.quotas[0]["usedPercent"], 12.75);
    assert_eq!(reading.quotas[0]["resetAt"], "2030-01-02T11:00:00+00:00");
    let account = reading.account.unwrap();
    assert_eq!(account["plan"], "Premium");
    assert_eq!(account["readBy"], json!(["grok-bot"]));
    assert_eq!(host.asked.borrow().len(), 1);
    assert_eq!(host.asked.borrow()[0].0, WEEKLY);
    assert!(host.read.borrow().iter().all(|p| p == Path::new("Grok Bot")
        || p == Path::new(FILE)
        || *p == cache::path(Path::new(DIR), cache::ACCOUNT_KEY)));
}

#[test]
fn without_cursor_installed_the_live_meter_takes_precedence_over_the_cache() {
    let mut host = cached(signed_in());
    host.quota_levels.clear();
    let host = host.answer(
        WEEKLY,
        Ok(json!({
            "usagePercent": 23.0, "hasNonZeroIncludedLimit": true
        })),
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas[0]["usedPercent"], 23.0);
    assert_eq!(host.asked.borrow().len(), 1);
}

#[test]
fn the_bot_sign_in_is_opt_in_and_macos_only() {
    let no_consent = signed_in();
    no_consent.consent.store(false, Ordering::Relaxed);
    let mut off = signed_in();
    off.quota_levels
        .insert("grok-bot".into(), QuotaReading::Off);
    let mut windows = signed_in();
    windows.os = crate::Os::Windows;
    let mut cancelled = signed_in();
    cancelled.cancelled = true;
    for host in [no_consent, off, windows, cancelled] {
        let host = cached(host);
        let _ = read(&host);
        assert!(host.asked.borrow().is_empty());
        assert!(!host
            .read
            .borrow()
            .iter()
            .any(|p| p == Path::new(FILE) || p == Path::new("Grok Bot")));
    }
}

#[test]
fn no_keychain_request_for_a_different_account_team_or_linked_file() {
    let mut linked = signed_in();
    linked.info.insert(
        FILE.into(),
        FileInfo {
            symlink: true,
            len: 300,
            modified_ms: None,
        },
    );
    let mut oversized = signed_in();
    oversized.info.insert(
        FILE.into(),
        FileInfo {
            symlink: false,
            len: 1024 * 1024 + 1,
            modified_ms: None,
        },
    );
    for host in [
        oversized,
        linked,
        signed_in().file(FILE, &record("other", false)),
        signed_in().file(FILE, &record(SLOT, true)),
        signed_in().file(FILE, "{}"),
    ] {
        let host = cached(host);
        assert_eq!(read(&host).unwrap().quotas[0]["usedPercent"], 4.0);
        assert!(host.asked.borrow().is_empty());
        assert!(!host
            .read
            .borrow()
            .iter()
            .any(|p| p == Path::new("Grok Bot")));
    }
}

#[test]
fn denial_expiry_and_mismatched_subject_keep_the_cache_without_a_request() {
    for answer in [
        Answer::Denied,
        Answer::Missing,
        Answer::Found(token(SLOT, 30)),
        Answer::Found(token("other|personal", 3600)),
        Answer::Found("not a token".into()),
    ] {
        let host = cached(fixture(answer));
        assert_eq!(read(&host).unwrap().quotas[0]["usedPercent"], 4.0);
        assert!(host.asked.borrow().is_empty());
    }
}

#[test]
fn the_bot_respects_backoff_instead_of_rolling_back_to_the_cache() {
    let host = cached(signed_in()).answer(
        WEEKLY,
        Err(HttpFailure::Limited {
            retry_after: Some(90),
        }),
    );
    assert!(
        matches!(read(&host), Err(Unread::Transient { retry_after: Some(wait), .. }) if wait.as_secs() == 90)
    );
    assert_eq!(host.asked.borrow().len(), 1);
}

#[test]
fn a_rejected_access_token_is_not_renewed() {
    let host = cached(signed_in()).answer(WEEKLY, Err(HttpFailure::Status(401)));
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas[0]["usedPercent"], 4.0);
    assert_eq!(host.asked.borrow().len(), 1);
    assert_eq!(host.asked.borrow()[0].0, WEEKLY);
}
