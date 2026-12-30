use super::super::merge::timestamp;
use super::*;
use crate::account::fake::FakeHost;
use crate::account::{account_id, legacy_account, legacy_unresolved, Occasion};
use crate::Os;
use chrono::Utc;

/// These tests are of every route; Agent HUD has closed some of them.
fn read(host: &dyn Host) -> Result<Reading, Unread> {
    static SMART: Provider = Provider {
        read: |host| Ok(read_with(host, Access::OPEN)),
        ..PROVIDER
    };
    ways::read(&SMART, host)
}

const SIGN_IN: &str = "/u/.gemini/antigravity-cli/antigravity-oauth-token";

/// A service that answers, a running `agy` and a saved sign-in.
fn everything_there() -> FakeHost {
    let mut host = FakeHost::new("/u").file(
        SIGN_IN,
        &json!({"id_token_email": "me@example.com"}).to_string(),
    );
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({
            "accounts":[{"source":"service-1","status":status_body()}],
            "cliExecutable":"/installed/agy"
        })),
    );
    host.executables
        .insert("agy".into(), "/installed/agy".into());
    host.engine_output.insert("usage".into(), vec![json!({
            "status":"SUCCESS","command":{"name":"usage","data":{"groups":[
                {"name":"Gemini Models","buckets":[{"id":"gemini-5h","window":"5h","remaining_fraction":0.25}]}
            ]}}
        })]);
    host
}

#[test]
fn agent_hud_reads_only_the_status_line() {
    // Nothing reported: no quota, and the notice says how to see it.
    let host = everything_there();
    let reading = super::read(&host).unwrap();
    assert!(reading.account.is_none() && reading.quotas.is_empty());
    assert!(reading.notice.unwrap().contains("Antigravity CLI"));
    assert!(host.started.borrow().is_empty());
    // Windows can connect the status line even without completion hooks.
    let mut windows = everything_there();
    windows.os = Os::Windows;
    let notice = super::read(&windows).unwrap().notice.unwrap();
    assert!(notice.contains("connect the Antigravity CLI"), "{notice}");
    assert!(notice.contains("language server"), "{notice}");

    // Reported: that account alone, and nothing else is asked or opened.
    let mut host = everything_there();
    let now = Utc::now().to_rfc3339();
    host.account_reports.insert(
        "antigravity".into(),
        vec![report(
            "other@example.com",
            &now,
            0.75,
            "2099-12-30T00:00:00Z",
        )],
    );
    let reading = super::read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 1);
    assert!(reading.additional_accounts.is_empty());
    assert_eq!(reading.account.unwrap()["label"], "other@example.com");
    assert_eq!(reading.notice, None);
    assert!(host.started.borrow().is_empty());
    assert!(!host.read.borrow().contains(&SIGN_IN.into()));
}

/// The status line and `/usage` open; the service and the sign-in closed.
static AGY: Access = Access::with_route(Some(&crate::antigravity::routes::AGY));

#[test]
fn with_only_its_command_open_the_cli_is_found_without_the_service() {
    for os in [Os::MacOs, Os::Windows, Os::Linux] {
        let mut host = everything_there();
        host.os = os;
        host.occasion = Occasion::Asked;
        let reading = read_with(&host, AGY);
        assert_eq!(reading.quotas[0]["usedPercent"], 75.0);
        let account = reading.account.unwrap();
        assert_eq!(account["label"], "Antigravity CLI");
        assert_eq!(account["identity"], "local-home");
        assert_eq!(account["readBy"], json!([ANTIGRAVITY_CLI]));
        assert_eq!(reading.notice, None);
        assert_eq!(host.started.borrow().len(), 1);
        assert!(!host.read.borrow().contains(&SIGN_IN.into()));
    }
}

/// The language server's route reads that server, and never runs `/usage`
/// or opens the sign-in, even where the server gives nothing.
#[test]
fn the_language_servers_route_never_runs_the_command() {
    let server = Access::with_route(Some(&crate::antigravity::routes::LANGUAGE_SERVER));
    let mut host = everything_there();
    host.occasion = Occasion::Asked;
    let reading = read_with(&host, server);
    assert_eq!(reading.account.unwrap()["readBy"], json!(["antigravity"]));
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({"accounts":[],"cliExecutable":"/installed/agy"})),
    );
    assert!(read_with(&host, server).failure.is_some());
    assert!(host.started.borrow().is_empty());
    assert!(!host.read.borrow().contains(&SIGN_IN.into()));
}

#[test]
fn the_command_never_runs_on_the_schedule_or_beside_a_status_line_report() {
    let open = AGY;
    let mut host = everything_there();
    let reading = read_with(&host, open);
    assert!(reading.account.is_none() && reading.quotas.is_empty());
    assert!(host.started.borrow().is_empty());
    // A report is the reading whoever asks, however old it is.
    host.account_reports.insert(
        "antigravity".into(),
        vec![json!({
            "observedAt":"2026-11-25T08:00:00Z",
            "email":"me@example.com",
            "quota":{"gemini-5h":{"remaining_fraction":0.5}},
        })],
    );
    for occasion in [Occasion::Asked, Occasion::Schedule] {
        host.occasion = occasion;
        let reading = read_with(&host, open);
        assert_eq!(reading.account.unwrap()["label"], "me@example.com");
        assert!(host.started.borrow().is_empty(), "{occasion:?}");
    }
}

#[test]
fn with_nothing_read_the_notice_says_what_would_read_it() {
    let notice = |host: &FakeHost| {
        let reading = read_with(host, AGY);
        reading.notice.unwrap()
    };
    // The CLI without a status line, connected or not: the language
    // server's switch reads it on its own, a refresh once.
    let mut host = everything_there();
    let refresh = "To read Antigravity's quota on its own, turn on its language server in Settings → Agents → Antigravity. To read it once now, press refresh: it runs agy /usage.";
    assert_eq!(notice(&host), refresh);
    host.account_homes
        .insert("antigravity".into(), vec!["/u/settings.json".into()]);
    assert_eq!(notice(&host), refresh);
    let mut windows = everything_there();
    windows.os = Os::Windows;
    assert_eq!(notice(&windows), refresh);
    // No CLI, on any system, even when the person asks.
    for os in [Os::MacOs, Os::Windows, Os::Linux] {
        let mut host = everything_there();
        host.os = os;
        host.occasion = Occasion::Asked;
        host.executables.clear();
        assert!(notice(&host).contains("its CLI, which wasn't found"));
        assert!(host.started.borrow().is_empty());
    }
}

#[test]
fn the_desktop_ides_launcher_is_not_run_as_the_cli() {
    for (program, text) in [
        ("/ide/bin/agy", "#!/usr/bin/env bash\n"),
        ("/ide/bin/antigravity", ""),
        (r"C:\ide\bin\agy.cmd", "@echo off\r\n"),
    ] {
        let mut host = everything_there().file(program, text);
        host.executables.insert("agy".into(), program.into());
        host.occasion = Occasion::Asked;
        let reading = read_with(&host, AGY);
        assert!(reading.notice.unwrap().contains("wasn't found"));
        assert!(host.started.borrow().is_empty(), "{program}");
    }
    // Homebrew's cask wrapper is read as the CLI it runs, so long as that is native.
    // Absolute on every system, as the wrapper's target must be.
    let brew = std::env::temp_dir().join("homebrew");
    let (agy, cask) = (brew.join("bin/agy"), brew.join("cask/antigravity"));
    let (agy, cask) = (agy.to_str().unwrap(), cask.to_str().unwrap());
    let wrapper =
        format!("#!/bin/bash\nAGY_CLI_DISABLE_AUTO_UPDATE=\"true\" exec \"{cask}\"  \"$@\"\n");
    for (target, found) in [("\u{cf}", true), ("#!/bin/sh\n", false)] {
        let mut host = everything_there().file(agy, &wrapper).file(cask, target);
        host.executables.insert("agy".into(), agy.into());
        host.occasion = Occasion::Asked;
        let reading = read_with(&host, AGY);
        assert_eq!(reading.account.is_some(), found, "{target}");
    }
    let program = r"C:\Users\me\AppData\Local\agy\bin\agy.exe";
    let mut host = everything_there().file(program, "MZ");
    host.executables.insert("agy".into(), program.into());
    host.occasion = Occasion::Asked;
    let reading = read_with(&host, AGY);
    assert!(reading.account.is_some());
}

fn status_body() -> Value {
    json!({"userStatus": {
        "email": "Me@Example.com",
        "userTier": {"name": "Pro"},
        "cascadeModelConfigData": {"clientModelConfigs": [
            {"label": "Gemini 3 Pro", "modelOrAlias": {"model": "gemini-3-pro"},
             "quotaInfo": {"remainingFraction": 0.25, "resetTime": "2026-10-23T00:00:00Z"}},
            {"label": "Gemini 3 Flash", "modelOrAlias": {"model": "gemini-3-flash"},
             "quotaInfo": {"remainingFraction": 0.5}},
            {"label": "Claude Sonnet", "modelOrAlias": {"model": "claude-sonnet"},
             "quotaInfo": {"remainingFraction": 1.0}},
            {"label": "Gemini Lite", "modelOrAlias": {"model": "gemini-lite"},
             "quotaInfo": {"remainingFraction": 0.0}},
        ]},
    }})
}

fn answering(body: Result<Value, String>) -> FakeHost {
    let mut host = FakeHost::new("/u");
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        body.map(|status| json!({"accounts":[{"source":"/u","status":status}]})),
    );
    host
}

#[test]
fn families_keep_their_most_used_model() {
    let reading = read(&answering(Ok(status_body()))).unwrap();
    let identity = legacy_account("Antigravity", "me@example.com", "").unwrap();
    assert_eq!(reading.quotas.len(), 2);
    let gemini = &reading.quotas[1];
    assert_eq!(gemini["name"], "Gemini Models");
    assert_eq!(gemini["usedPercent"], 75.0);
    assert_eq!(gemini["status"], "warning");
    assert_eq!(gemini["resetAt"], "2026-10-23T00:00:00Z");
    assert_eq!(gemini["accountId"], identity.as_str());
    assert_eq!(gemini["allModels"], false);
    assert_eq!(gemini["consumerSource"], "antigravity");
    let id = account_id("antigravity", &["me@example.com", ""]);
    assert_eq!(gemini["id"], format!("{id}:legacy:gemini"));
    assert_eq!(reading.quotas[0]["modelFamilies"], json!(["claude", "gpt"]));
    // The Swift app's account for me@example.com, as its quota history keys it.
    let open = "account:53881ee06d7a6f9562ecf52163857631d9ffdf31717da2d0a7b37b430ff6d1e2";
    assert_eq!(identity, open);
    assert_eq!(
        reading.quotas[0]["legacyWindowId"],
        format!("{open}/antigravity:legacy:claude-gpt")
    );
    assert_eq!(
        gemini["legacyWindowId"],
        format!("{open}/antigravity:legacy:gemini")
    );
    let account = reading.account.unwrap();
    assert_eq!(account["plan"], "Pro");
    assert_eq!(account["identity"], "account");
}

#[test]
fn without_an_email_the_account_is_the_home() {
    let mut body = status_body();
    body["userStatus"]["email"] = json!(" ");
    let reading = read(&answering(Ok(body))).unwrap();
    let account = reading.account.unwrap();
    assert_eq!(account["identity"], "local-home");
    assert_eq!(
        account["id"],
        legacy_unresolved("Antigravity", "/u").as_str()
    );
    assert!(reading.quotas[0]["legacyWindowId"].is_null());
}

#[test]
fn windows_reads_the_account_service() {
    let mut host = answering(Ok(status_body()));
    host.os = Os::Windows;
    let reading = read(&host).unwrap();
    assert!(!reading.quotas.is_empty());
}

#[test]
fn a_service_error_or_odd_answer_is_an_error() {
    assert_eq!(
        read(&answering(Err("no service".into())))
            .unwrap()
            .failure
            .unwrap(),
        "no service"
    );
    assert!(read(&answering(Ok(json!({"userStatus": {}}))))
        .unwrap()
        .failure
        .is_some());
}

#[test]
fn no_service_yet_passes_by_itself_and_a_native_error_stays() {
    let mut host = FakeHost::new("/u");
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({"accounts":[]})),
    );
    assert!(matches!(
        read(&host).unwrap().failure,
        Some(Unread::Transient { .. })
    ));
    assert!(matches!(
        read(&answering(Err("no process list".into())))
            .unwrap()
            .failure,
        Some(Unread::Failed(_))
    ));
}

#[test]
fn every_account_is_kept_and_the_same_sign_in_is_not_duplicated() {
    let first = status_body();
    let mut second = status_body();
    second["userStatus"]["email"] = json!("work@example.com");
    let mut duplicate = first.clone();
    duplicate["userStatus"]["cascadeModelConfigData"]["clientModelConfigs"][0]["quotaInfo"]
        ["remainingFraction"] = json!(0.1);
    let mut host = FakeHost::new("/u");
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({"accounts":[
            {"source":"service-1","status":first},
            {"source":"service-2","status":second},
            {"source":"service-3","status":duplicate}
        ]})),
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 4);
    assert_eq!(reading.additional_accounts.len(), 1);
    assert_eq!(reading.additional_accounts[0]["label"], "work@example.com");
    assert_eq!(reading.quotas[1]["usedPercent"], 90.0);
    assert!(reading.notice.is_none());
}

#[test]
fn anonymous_services_stay_separate_and_partial_failure_keeps_good_quota() {
    let mut anonymous = status_body();
    anonymous["userStatus"]["email"] = Value::Null;
    let mut host = FakeHost::new("/u");
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({"accounts":[
            {"source":"service-1","status":anonymous},
            {"source":"service-2","status":anonymous},
            {"source":"service-3","status":{}}
        ]})),
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 4);
    assert_eq!(reading.additional_accounts.len(), 1);
    assert_ne!(
        reading.quotas[0]["accountId"],
        reading.quotas[2]["accountId"]
    );
    assert_eq!(
        reading.notice.as_deref(),
        Some("Some Antigravity accounts could not be read.")
    );
}

#[test]
fn a_readable_native_account_does_not_launch_the_cli() {
    let mut host = FakeHost::new("/u");
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({
            "accounts":[{"source":"service-1","status":status_body()}],
            "cliExecutable":"/installed/agy"
        })),
    );
    assert!(!read(&host).unwrap().quotas.is_empty());
    assert!(host.started.borrow().is_empty());
}

#[test]
fn a_tokenless_running_cli_is_read_when_no_native_quota_is_available() {
    let mut host = FakeHost::new("/u");
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({"accounts":[],"cliExecutable":"/installed/agy"})),
    );
    host.occasion = Occasion::Asked;
    host.engine_output.insert("usage".into(), vec![json!({
            "status":"SUCCESS","command":{"name":"usage","data":{"groups":[
                {"name":"Gemini Models","buckets":[{"id":"gemini-5h","window":"5h","remaining_fraction":0.25}]}
            ]}}
        })]);
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas[0]["usedPercent"], 75.0);
    assert_eq!(reading.account.unwrap()["label"], "Antigravity CLI");
    assert_eq!(host.started.borrow().len(), 1);
}

#[test]
fn native_quota_summary_supplies_exact_windows_without_legacy_configs() {
    let mut status = status_body();
    status["userStatus"]
        .as_object_mut()
        .unwrap()
        .remove("cascadeModelConfigData");
    let mut host = FakeHost::new("/u");
    host.natives.insert(
            ("antigravity".into(), "ReadAccounts".into()),
            Ok(json!({
                "accounts":[{
                    "source":"service-1",
                    "status":status,
                    "summary":{
                        "response":{
                            "groups":[
                                {
                                    "displayName":"Gemini Models",
                                    "buckets":[
                                        {"bucketId":"gemini-weekly","displayName":"Weekly Limit Remaining","window":"weekly","remainingFraction":0.75,"resetTime":"2026-11-02T00:00:00Z"},
                                        {"bucketId":"gemini-5h","displayName":"Five Hour Limit Remaining","window":"5h","remainingFraction":1.0,"resetTime":"2026-10-26T12:00:00Z"}
                                    ]
                                },
                                {
                                    "displayName":"Claude and GPT models",
                                    "buckets":[
                                        {"bucketId":"3p-weekly","displayName":"Weekly Limit Remaining","window":"weekly","remainingFraction":0.2,"resetTime":"2026-10-26T15:00:00Z"},
                                        {"bucketId":"3p-5h","displayName":"Five Hour Limit Remaining","window":"5h","remainingFraction":0.5,"resetTime":"2026-10-26T12:00:00Z"}
                                    ]
                                }
                            ]
                        }
                    }
                }]
            })),
        );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 4);
    assert_eq!(reading.quotas[0]["shortLabel"], "Gemini 7d");
    assert_eq!(reading.quotas[0]["windowDurationSeconds"], 604800);
    assert_eq!(reading.quotas[0]["usedPercent"], 25.0);
    assert_eq!(reading.quotas[1]["shortLabel"], "Gemini 5h");
    assert_eq!(reading.quotas[1]["windowDurationSeconds"], 18000);
    assert_eq!(reading.quotas[2]["shortLabel"], "3rd-party 7d");
    assert!((reading.quotas[2]["usedPercent"].as_f64().unwrap() - 80.0).abs() < 0.001);
    assert_eq!(reading.quotas[2]["modelFamilies"], json!(["claude", "gpt"]));
    assert_eq!(reading.quotas[0]["windowKey"], "antigravity:gemini-weekly");
    assert_eq!(reading.quotas[1]["windowKey"], "antigravity:gemini-5h");
    assert_eq!(reading.quotas[2]["windowKey"], "antigravity:3p-weekly");
    assert_eq!(reading.quotas[3]["windowKey"], "antigravity:3p-5h");
    // Each pool's windows name it, so they stop together (the HUD's `open_windows`).
    assert_eq!(reading.quotas[0]["pool"], reading.quotas[1]["pool"]);
    assert_eq!(reading.quotas[2]["pool"], "3rd-party");
    assert_eq!(reading.quotas[3]["pool"], "3rd-party");
    assert_ne!(reading.quotas[0]["pool"], reading.quotas[2]["pool"]);
    assert_eq!(reading.quotas[3]["shortLabel"], "3rd-party 5h");
    assert_eq!(reading.quotas[3]["account"], "Me@Example.com");
}

#[test]
fn summary_window_keys_stay_stable_across_accounts() {
    let summary = json!({
        "response": {
            "groups": [{
                "displayName": "Gemini Models",
                "buckets": [
                    {"bucketId": "gemini-weekly", "displayName": "Weekly Limit Remaining", "window": "weekly", "remainingFraction": 0.75},
                    {"bucketId": "gemini-5h", "displayName": "Five Hour Limit Remaining", "window": "5h", "remainingFraction": 0.5}
                ]
            }]
        }
    });
    let mut second = status_body();
    second["userStatus"]["email"] = json!("work@example.com");
    let mut host = FakeHost::new("/u");
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({
            "accounts": [
                {"source": "service-1", "status": status_body(), "summary": summary},
                {"source": "service-2", "status": second, "summary": summary}
            ]
        })),
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 4);
    assert_ne!(reading.quotas[0]["id"], reading.quotas[2]["id"]);
    assert_ne!(
        reading.quotas[0]["accountId"],
        reading.quotas[2]["accountId"]
    );
    assert_eq!(reading.quotas[0]["windowKey"], "antigravity:gemini-weekly");
    assert_eq!(reading.quotas[2]["windowKey"], "antigravity:gemini-weekly");
    assert_eq!(reading.quotas[1]["windowKey"], "antigravity:gemini-5h");
    assert_eq!(reading.quotas[3]["windowKey"], "antigravity:gemini-5h");
}

fn report(email: &str, observed_at: &str, remaining: f64, reset: &str) -> Value {
    super::super::statusline::sanitize(
        &json!({"email":email,"plan_tier":"Pro",
            "quota":{"gemini-weekly":{"remaining_fraction":remaining,"reset_time":reset}}
        }),
        observed_at,
    )
    .unwrap()
}

#[test]
fn cli_reports_track_multiple_accounts_without_a_running_service() {
    let mut host = FakeHost::new("/u");
    host.os = Os::Windows;
    host.account_reports.insert(
        "antigravity".into(),
        vec![
            report(
                "Me@Example.com",
                "2026-10-23T08:00:00Z",
                0.75,
                "2026-10-30T00:00:00Z",
            ),
            report(
                "work@example.com",
                "2026-10-23T08:00:00Z",
                0.5,
                "2026-10-30T00:00:00Z",
            ),
        ],
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 2);
    assert_eq!(reading.additional_accounts.len(), 1);
    assert_ne!(
        reading.quotas[0]["accountId"],
        reading.quotas[1]["accountId"]
    );
    assert_eq!(reading.quotas[0]["observedAt"], "2026-10-23T08:00:00+00:00");
    assert!(host.started.borrow().is_empty());
}

#[test]
fn cli_summary_supersedes_native_same_account_and_keeps_other_accounts() {
    let mut other = status_body();
    other["userStatus"]["email"] = json!("other@example.com");
    let mut host = FakeHost::new("/u");
    host.natives.insert(("antigravity".into(), "ReadAccounts".into()), Ok(json!({
            "accounts":[{"source":"ide-1","status":status_body()},{"source":"ide-2","status":other}],
            "cliExecutable":"/installed/agy"
        })));
    let observed = chrono::Utc::now().to_rfc3339();
    host.account_reports.insert(
        "antigravity".into(),
        vec![report(
            "me@example.com",
            &observed,
            0.75,
            "2099-10-30T00:00:00Z",
        )],
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 3);
    assert_eq!(reading.additional_accounts.len(), 1);
    let account = legacy_account("Antigravity", "me@example.com", "").unwrap();
    let cli_rows: Vec<_> = reading
        .quotas
        .iter()
        .filter(|row| row["accountId"] == account)
        .collect();
    assert_eq!(cli_rows.len(), 1);
    assert_eq!(cli_rows[0]["windowDurationSeconds"], 604800);
    assert_eq!(
        timestamp(reading.account.as_ref().unwrap(), "checkedAt"),
        chrono::DateTime::parse_from_rfc3339(&observed).ok()
    );
    assert!(host.started.borrow().is_empty());
}

/// A report the CLI stopped sending days ago gives way to a service that
/// reads the same account now, with or without its team; another account's
/// old report stays, as nothing reads it now.
#[test]
fn a_stale_cli_report_gives_way_to_a_service_reading_the_account_now() {
    for team in [None, Some("team-1")] {
        let mut status = status_body();
        if let Some(team) = team {
            status["userStatus"]["teamId"] = json!(team);
        }
        let mut host = FakeHost::new("/u");
        host.natives.insert(
            ("antigravity".into(), "ReadAccounts".into()),
            Ok(json!({"accounts":[{"source":"desktop","client":"antigravity","status":status}]})),
        );
        host.account_reports.insert(
            "antigravity".into(),
            vec![
                report(
                    "me@example.com",
                    "2026-10-23T08:00:00Z",
                    0.75,
                    "2099-10-30T00:00:00Z",
                ),
                report(
                    "work@example.com",
                    "2026-10-23T08:00:00Z",
                    0.5,
                    "2099-10-30T00:00:00Z",
                ),
            ],
        );
        let reading = read(&host).unwrap();
        let rows = |email: &str| {
            let account = reading
                .account
                .iter()
                .chain(&reading.additional_accounts)
                .find(|row| row["label"].as_str().map(str::to_lowercase).as_deref() == Some(email))
                .unwrap_or_else(|| panic!("{email} is kept"));
            reading
                .quotas
                .iter()
                .filter(|quota| quota["accountId"] == account["id"])
                .collect::<Vec<_>>()
        };
        let mine = rows("me@example.com");
        assert_eq!(mine.len(), 2, "the service's two families, team {team:?}");
        assert!(mine.iter().all(|quota| quota["status"] != "stale"));
        let work = rows("work@example.com");
        assert_eq!(work.len(), 1);
        assert_eq!(work[0]["status"], "stale");
        assert_eq!(reading.additional_accounts.len(), 1);
    }
}

#[test]
fn unknown_cli_quota_preserves_identity_and_readable_native_windows() {
    let mut host = answering(Ok(status_body()));
    host.account_reports.insert(
        "antigravity".into(),
        vec![json!({
            "email":"me@example.com","observedAt":"2026-10-23T08:00:00Z","quota":{}
        })],
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 2);
    assert!(reading.additional_accounts.is_empty());
}

#[test]
fn fresh_empty_or_expired_reports_yield_to_live_quota_for_the_same_account() {
    let server = Access::with_route(Some(&crate::antigravity::routes::LANGUAGE_SERVER));
    for os in [Os::MacOs, Os::Windows, Os::Linux] {
        for empty in [false, true] {
            let mut status = status_body();
            status["userStatus"]["userTier"]["name"] = json!("Free");
            status["userStatus"]["teamId"] = json!("team");
            status["userStatus"]["cascadeModelConfigData"]["clientModelConfigs"] = json!([
                {"label":"Gemini","quotaInfo":{"remainingFraction":1.0,"resetTime":"2099-01-01T00:00:00Z"}}
            ]);
            let mut host = answering(Ok(status));
            host.os = os;
            let now = Utc::now().to_rfc3339();
            let mut mine = report("me@example.com", &now, 0.0, "2020-01-01T00:00:00Z");
            mine["plan_tier"] = json!("Free");
            if empty {
                mine["quota"] = json!({});
            }
            let other = report("other@example.com", &now, 0.0, "2020-01-01T00:00:00Z");
            host.account_reports
                .insert("antigravity".into(), vec![mine, other]);
            let reading = read_with(&host, server);
            assert_eq!(reading.additional_accounts.len(), 1);
            assert_eq!(reading.quotas.len(), 2);
            let live = reading
                .quotas
                .iter()
                .find(|q| q["readFrom"]["id"] == "languageServer")
                .unwrap();
            assert_eq!(live["usedPercent"], 0.0);
            assert_eq!(live["accountId"], reading.account.as_ref().unwrap()["id"]);
            let old = reading
                .quotas
                .iter()
                .find(|q| q["account"] == "other@example.com")
                .unwrap();
            assert_eq!(old["status"], "stale");
            assert!(host.started.borrow().is_empty());
        }
    }
}

#[test]
fn a_live_cli_window_keeps_priority_but_its_expired_sibling_can_roll_over() {
    let mut host = everything_there();
    let now = Utc::now().to_rfc3339();
    let mut current = report("me@example.com", &now, 0.4, "2099-01-01T00:00:00Z");
    current["quota"]["gemini-5h"] =
        json!({"remaining_fraction":0.0,"reset_time":"2020-01-01T00:00:00Z"});
    host.account_reports
        .insert("antigravity".into(), vec![current]);
    let summary = json!({"groups":[{"buckets":[
        {"id":"gemini-weekly","remainingFraction":0.2},
        {"id":"gemini-5h","remainingFraction":1.0,"resetTime":"2099-01-01T00:00:00Z"}
    ]}]});
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({"accounts":[{"source":"desktop","status":status_body(),"summary":summary}]})),
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 2);
    let bucket = |key: &str| {
        reading
            .quotas
            .iter()
            .find(|q| q["windowKey"] == key)
            .unwrap()
    };
    assert_eq!(bucket("antigravity:gemini-weekly")["usedPercent"], 60.0);
    assert_eq!(
        bucket("antigravity:gemini-weekly")["readFrom"]["id"],
        "statusLine"
    );
    assert_eq!(bucket("antigravity:gemini-5h")["usedPercent"], 0.0);
    assert_eq!(
        bucket("antigravity:gemini-5h")["readFrom"]["id"],
        "languageServer"
    );
    assert!(reading.additional_accounts.is_empty());
}

#[test]
fn no_live_service_window_keeps_the_last_report_and_does_not_run_agy() {
    let mut host = everything_there();
    let now = Utc::now().to_rfc3339();
    let expired = report("me@example.com", &now, 0.0, "2020-01-01T00:00:00Z");
    host.account_reports
        .insert("antigravity".into(), vec![expired]);
    host.occasion = Occasion::Asked;
    for reset in [Value::Null, json!("2020-01-02T00:00:00Z")] {
        let mut status = status_body();
        status["userStatus"]["cascadeModelConfigData"]["clientModelConfigs"] = if reset.is_null() {
            json!([])
        } else {
            json!([{"label":"Gemini","quotaInfo":{"remainingFraction":1.0,"resetTime":reset}}])
        };
        host.natives.insert(
            ("antigravity".into(), "ReadAccounts".into()),
            Ok(json!({"accounts":[{"source":"desktop","status":status}]})),
        );
        for reading in [read(&host).unwrap(), read_with(&host, AGY)] {
            assert_eq!(reading.quotas.len(), 1);
            assert_eq!(reading.quotas[0]["status"], "stale");
            assert_eq!(reading.quotas[0]["usedPercent"], 100.0);
            assert_eq!(reading.quotas[0]["readFrom"]["id"], "statusLine");
        }
    }
    assert!(host.started.borrow().is_empty());
}

#[test]
fn a_native_failure_does_not_discard_identified_cli_accounts() {
    let mut host = answering(Err("unavailable".into()));
    host.account_reports.insert(
        "antigravity".into(),
        vec![report(
            "me@example.com",
            "2026-10-23T08:00:00Z",
            0.75,
            "2026-10-30T00:00:00Z",
        )],
    );
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 1);
    assert_eq!(
        reading.notice.as_deref(),
        Some("Some Antigravity accounts could not be read.")
    );
}

#[test]
fn duplicate_cli_reports_use_newer_cycle_then_newer_sample_in_any_order() {
    let old = report(
        "me@example.com",
        "2026-10-23T08:00:00Z",
        0.05,
        "2026-10-23T09:00:00Z",
    );
    let new = report(
        "ME@example.com",
        "2026-10-23T09:01:00Z",
        0.95,
        "2026-10-30T09:00:00Z",
    );
    for reports in [[old.clone(), new.clone()], [new.clone(), old]] {
        let mut reading = Reading::empty("antigravity");
        for report in reports {
            merge(
                &mut reading,
                super::super::statusline::parse(&report).unwrap(),
            );
        }
        assert_eq!(reading.quotas.len(), 1);
        assert!((reading.quotas[0]["usedPercent"].as_f64().unwrap() - 5.0).abs() < 0.001);
        assert_eq!(reading.quotas[0]["resetAt"], "2026-10-30T09:00:00+00:00");
        assert!(reading.additional_accounts.is_empty());
    }
    let newer = report(
        "me@example.com",
        "2026-10-23T09:02:00Z",
        0.97,
        "2026-10-30T09:00:00Z",
    );
    for reports in [[new.clone(), newer.clone()], [newer, new]] {
        let mut reading = Reading::empty("antigravity");
        for report in reports {
            merge(
                &mut reading,
                super::super::statusline::parse(&report).unwrap(),
            );
        }
        assert!((reading.quotas[0]["usedPercent"].as_f64().unwrap() - 3.0).abs() < 0.001);
        assert_eq!(reading.quotas[0]["observedAt"], "2026-10-23T09:02:00+00:00");
        assert_eq!(
            reading.account.unwrap()["checkedAt"],
            "2026-10-23T09:02:00+00:00"
        );
    }
}

/// A current CLI report names its account by email alone; the language
/// server names the same account with its team. They are one account, read
/// through the CLI's exact windows.
#[test]
fn a_cli_report_is_the_servers_account_of_the_same_email_and_any_team() {
    let mut status = status_body();
    status["userStatus"]["teamId"] = json!("team-1");
    let mut host = FakeHost::new("/u");
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({"accounts":[{"source":"desktop","status":status}]})),
    );
    host.account_reports.insert(
        "antigravity".into(),
        vec![report(
            "me@example.com",
            &chrono::Utc::now().to_rfc3339(),
            0.75,
            "2099-12-30T00:00:00Z",
        )],
    );
    let reading = read(&host).unwrap();
    assert!(reading.additional_accounts.is_empty());
    assert_eq!(reading.quotas.len(), 1);
    assert_eq!(reading.quotas[0]["windowDurationSeconds"], 604800);
}

#[test]
fn an_account_signed_in_to_in_several_clients_is_read_through_each() {
    let mut other = status_body();
    other["userStatus"]["email"] = json!("other@example.com");
    let mut host = FakeHost::new("/u");
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({"accounts":[
            {"source":"desktop-1","client":"antigravity","status":status_body()},
            {"source":"ide-1","client":"antigravity-ide","status":status_body()},
            {"source":"ide-2","client":"antigravity-ide","status":other}
        ]})),
    );
    let reading = read(&host).unwrap();
    // The desktop app's and the IDE's servers on one account: shown once.
    assert_eq!(
        reading.account.as_ref().unwrap()["readBy"],
        json!(["antigravity", "antigravity-ide"])
    );
    assert_eq!(
        reading.additional_accounts[0]["readBy"],
        json!(["antigravity-ide"])
    );
    // The CLI reports the same account: its report stands, read by all three.
    host.account_reports.insert(
        "antigravity".into(),
        vec![report(
            "me@example.com",
            &chrono::Utc::now().to_rfc3339(),
            0.75,
            "2099-10-30T00:00:00Z",
        )],
    );
    let reading = read(&host).unwrap();
    assert_eq!(
        reading.account.as_ref().unwrap()["readBy"],
        json!(["antigravity-cli", "antigravity", "antigravity-ide"])
    );
}

#[test]
fn the_clis_saved_sign_in_counts_while_it_is_not_running() {
    let token = "/u/.gemini/antigravity-cli/antigravity-oauth-token";
    let sign_in = |email: &str| {
        json!({"token": {"access_token": "secret", "refresh_token": "secret"},
               "auth_method": "oauth", "id_token_email": email})
        .to_string()
    };
    let desktop = || {
        let mut host = FakeHost::new("/u");
        host.natives.insert(
            ("antigravity".into(), "ReadAccounts".into()),
            Ok(json!({"accounts":[
                {"source":"desktop-1","client":"antigravity","status":status_body()}
            ]})),
        );
        host
    };
    // Only the desktop app runs; the CLI is signed in to the same account.
    let host = desktop().file(token, &sign_in("me@example.com"));
    assert_eq!(
        read(&host).unwrap().account.unwrap()["readBy"],
        json!(["antigravity", "antigravity-cli"])
    );
    // Signed in to another account, or not at all: the desktop app's alone.
    let host = desktop().file(token, &sign_in("other@example.com"));
    assert_eq!(
        read(&host).unwrap().account.unwrap()["readBy"],
        json!(["antigravity"])
    );
    assert_eq!(
        read(&desktop()).unwrap().account.unwrap()["readBy"],
        json!(["antigravity"])
    );
}

#[path = "quota_ways_tests.rs"]
mod one_way;
