use super::*;
use crate::account::fake::FakeHost;
use crate::account::{
    account_id, client_home_key, legacy_account, legacy_unresolved, Answer, HttpFailure,
};
use std::collections::HashMap;

fn installed(usage: Value) -> FakeHost {
    let mut host = FakeHost::new("/u").file(
        "/u/.claude.json",
        &json!({"oauthAccount": {
            "accountUuid": "user-1", "organizationUuid": "org-1",
            "emailAddress": "me@example.com", "organizationType": "claude_max",
            "userRateLimitTier": "default_claude_max_20x",
        }})
        .to_string(),
    );
    host.executables
        .insert("claude".into(), "/bin/claude".into());
    host.engine_output.insert(
        "-p".into(),
        vec![
            json!({"type": "system"}),
            json!({"type": "control_response", "response": usage}),
        ],
    );
    host
}

fn limits() -> Value {
    json!({"subtype": "success", "response": {
        "rate_limits_available": true, "subscription_type": "max",
        "rate_limits": {"five_hour": {"utilization": 12.0}, "seven_day": {"utilization": 40.0}},
    }})
}

#[test]
fn the_engine_reports_the_plans_windows() {
    let host = installed(limits());
    let reading = read(&host).unwrap();
    let identity = legacy_account("Claude", "user-1", "org-1").unwrap();
    let account = reading.account.unwrap();
    assert_eq!(account["id"], identity.as_str());
    assert_eq!(account["label"], "me@example.com");
    assert_eq!(account["plan"], "max_20x");
    // Claude's own account id: a phone joins this account's readings from every computer.
    assert_eq!(account["identity"], "account");
    assert_eq!(reading.quotas.len(), 2);
    let id = account_id("claude", &["user-1", "org-1"]);
    assert_eq!(reading.quotas[0]["id"], format!("{id}:claude-session"));
    assert_eq!(reading.quotas[0]["windowDurationSeconds"], 18000);
    let started = host.started.borrow();
    assert_eq!(started[0].0, PathBuf::from("/bin/claude"));
    assert_eq!(started[0].2, "claude");
    assert!(started[0]
        .1
        .contains(&r#"{"disableAllHooks":true}"#.to_owned()));
    assert_eq!(
        started[0].3,
        [("CLAUDE_CODE_ENTRYPOINT".to_owned(), "agent-hud".to_owned())]
    );
    assert_eq!(
        host.engine_sent.borrow()[0]["request"]["subtype"],
        "get_usage"
    );
}

#[test]
fn without_plan_limits_auth_status_tells_signed_out_from_api_keys() {
    let none = json!({"subtype": "success", "response": {"rate_limits_available": false}});
    let mut host = installed(none.clone());
    host.engine_output
        .insert("auth".into(), vec![json!({"loggedIn": false})]);
    // Signed out fails the read, so the last reading stays.
    assert_eq!(
        read(&host).err().as_ref().map(Unread::reason),
        Some("Claude Code is signed out. Run claude to sign in again to update the quota")
    );
    assert_eq!(host.started.borrow()[1].1, ["auth", "status", "--json"]);
    let mut host = installed(none);
    host.engine_output
        .insert("auth".into(), vec![json!({"loggedIn": true})]);
    let reading = read(&host).unwrap();
    assert!(reading.quotas.is_empty());
    assert!(reading.account.is_none());
    assert_eq!(
        reading.notice.as_deref(),
        Some("No plan limits for this login (API key or third-party platform)")
    );
    assert_eq!(host.started.borrow()[1].1, ["auth", "status", "--json"]);
}

#[test]
fn auth_status_start_failure_is_a_failed_read() {
    let mut host = installed(json!({
        "subtype": "success", "response": {"rate_limits_available": false},
    }));
    host.engine_start_errors
        .insert("auth".into(), "could not start".into());
    assert_eq!(
        read(&host).err().unwrap(),
        "Couldn't read the Claude quota this time; retrying shortly"
    );
    assert_eq!(host.started.borrow()[1].1, ["auth", "status", "--json"]);
}

#[test]
fn auth_status_without_a_parsed_response_is_a_failed_read() {
    // No parsed response covers empty or invalid JSON output and a timeout.
    for ends in [true, false] {
        let mut host = installed(json!({
            "subtype": "success", "response": {"rate_limits_available": false},
        }));
        host.engine_ends = ends;
        assert_eq!(
            read(&host).err().unwrap(),
            "Couldn't read the Claude quota this time; retrying shortly"
        );
        assert_eq!(host.started.borrow()[1].1, ["auth", "status", "--json"]);
    }
}

#[test]
fn auth_status_without_a_boolean_login_state_is_a_failed_read() {
    for output in [
        Value::Null,
        json!({}),
        json!({"loggedIn": null}),
        json!({"loggedIn": "false"}),
        json!({"loggedIn": 0}),
    ] {
        let mut host = installed(json!({
            "subtype": "success", "response": {"rate_limits_available": false},
        }));
        host.engine_output.insert("auth".into(), vec![output]);
        assert_eq!(
            read(&host).err().unwrap(),
            "Couldn't read the Claude quota this time; retrying shortly"
        );
    }
}

#[test]
fn plan_limits_without_numbers_are_a_failed_read_not_a_login_without_limits() {
    // Claude Code 2.1.307 answers this way when its usage lookup fails and
    // it has no numbers seen earlier; `auth status` is not asked.
    let empty = json!({"subtype": "success", "response": {
        "rate_limits_available": true, "subscription_type": "max", "rate_limits": null,
    }});
    let host = installed(empty);
    assert_eq!(
        read(&host).err().unwrap(),
        "Couldn't read the Claude quota this time; retrying shortly"
    );
    assert_eq!(host.started.borrow().len(), 1);
}

#[test]
fn engine_failures_are_worded_as_open_words_them() {
    let host = installed(json!({"subtype": "error", "error": "boom"}));
    assert_eq!(
        read(&host).err().unwrap(),
        "Claude Code engine query failed: boom"
    );
    let mut silent = installed(limits());
    silent.engine_output.clear();
    assert_eq!(
        read(&silent).err().unwrap(),
        "Claude Code engine query failed: The engine returned no usage within 40 s"
    );
    assert_eq!(
        read(&FakeHost::new("/u")).err().unwrap(),
        "Claude Code engine (claude command) not found"
    );
}

#[test]
fn a_login_without_an_account_is_the_config_folders() {
    let mut host = installed(limits());
    host.files.clear();
    let reading = read(&host).unwrap();
    assert_eq!(
        reading.account.unwrap()["id"],
        legacy_unresolved("Claude", "").as_str()
    );
    let config = host.home().join(".claude");
    let id = account_id("claude", &["unresolved", &config.to_string_lossy()]);
    assert_eq!(reading.quotas[0]["id"], format!("{id}:claude-session"));
}

#[test]
fn windows_follow_claude_codes_order_with_families_alphabetical() {
    let limits = json!({
        "five_hour": {"utilization": 12.0, "resets_at": "2026-10-21T15:00:00Z"},
        "seven_day": {"utilization": 40.0, "resets_at": "2026-10-25T00:00:00Z"},
        "seven_day_sonnet": {"utilization": 5.0},
        "seven_day_opus": {"utilization": 30.0},
        "limits": [
            {"kind": "weekly_scoped", "percent": 55.0, "scope": {"model": {"display_name": "Claude Fable 5"}}},
            {"kind": "weekly_scoped", "percent": 31.0, "scope": {"model": {"id": "claude-opus-5-1"}}},
            {"kind": "session", "percent": 99.0}
        ]
    });
    let rows = windows(&limits).unwrap();
    let keys = rows.iter().map(|row| row.key.as_str()).collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            "claude-session",
            "claude-weekly",
            "claude-weekly-fable",
            "claude-weekly-opus",
            "claude-weekly-sonnet"
        ]
    );
    assert_eq!(rows[2].name, "Weekly limit · Fable");
    assert_eq!(
        rows[3].percent, 31.0,
        "a weekly_scoped entry wins over seven_day_<family>"
    );
    assert_eq!(rows[0].reset.as_deref(), Some("2026-10-21T15:00:00Z"));
}

#[test]
fn a_reading_without_the_session_or_weekly_window_is_unrecognised() {
    let only_family = json!({"seven_day_opus": {"utilization": 30.0}, "five_hour": null});
    assert!(windows(&only_family).is_none());
    let weekly_only = json!({"seven_day": {"utilization": 1}});
    assert_eq!(windows(&weekly_only).unwrap().len(), 1);
}

/// An engine that is installed but signed out, and the desktop app signed in
/// to the same account beside it, keeping a token that may read the usage.
fn signed_out_with_desktop() -> FakeHost {
    let mut host =
        installed(json!({"subtype": "success", "response": {"rate_limits_available": false}}));
    host.engine_output
        .insert("auth".into(), vec![json!({"loggedIn": false})]);
    desktop_tokens(host, "user-1", &[DESKTOP_TOKEN])
}

fn web_limits() -> Value {
    json!({
        "five_hour": {"utilization": 18.0, "resets_at": "2026-10-31T15:00:00.394+00:00"},
        "seven_day": {"utilization": 79.0, "resets_at": "2026-11-03T12:00:00.394+00:00"},
        "seven_day_fable": {"utilization": 0.0, "resets_at": "2026-11-03T12:00:00+00:00"},
    })
}

#[test]
fn an_unreadable_desktop_login_keeps_the_same_accounts_stale_reading() {
    for sealed in [Answer::Failed, Answer::Found("not JSON".into())] {
        let mut host = signed_out_with_desktop();
        host.sealed.insert(b"v10sealed".to_vec(), sealed);
        let fetched = record(&mut host, "/u/.claude.json", 2 * 3_600_000, None);
        let reading = read(&host).unwrap();
        let failure = reading.failure.unwrap();
        assert_eq!(failure.kind(), "transient");
        assert_eq!(
            failure.reason(),
            "Couldn't read the Claude desktop app's sign-in right now · Showing Claude Code's own reading from 2h ago"
        );
        assert_eq!(reading.quotas[0]["observedAt"], json!(crate::iso(fetched)));
        assert!(host.asked.borrow().is_empty());
    }
}

#[test]
fn a_denied_safe_storage_read_keeps_the_claude_code_reason_without_a_request() {
    let mut host = signed_out_with_desktop();
    host.sealed.insert(b"v10sealed".to_vec(), Answer::Denied);
    let failure = read(&host).err().unwrap();
    assert_eq!(failure, Unread::SignedOut(SIGNED_OUT.into()));
    assert!(host.asked.borrow().is_empty());
}

#[test]
fn failed_or_invalid_desktop_config_reads_are_temporary_failures() {
    for config in [
        Answer::Denied,
        Answer::Found(b"[".to_vec()),
        Answer::Found(b"[]".to_vec()),
    ] {
        let mut host = signed_out();
        host.files
            .insert("/u/AppData/Claude/config.json".into(), config);
        let failure = read(&host).err().unwrap();
        assert_eq!(failure.kind(), "transient");
        assert_eq!(
            failure.reason(),
            "Couldn't read the Claude desktop app's sign-in right now"
        );
        assert!(host.asked.borrow().is_empty());
    }
}

#[test]
fn expired_desktop_tokens_ask_the_user_to_open_the_desktop_app() {
    let host = desktop_tokens(
        signed_out(),
        "user-1",
        &[
            ("old", "user:profile", "test-expired", -DAY),
            ("soon", "user:profile", "test-nearly-expired", 30_000),
            ("other", "user:inference", "test-no-profile-scope", DAY),
        ],
    );
    let failure = read(&host).err().unwrap();
    assert_eq!(failure.kind(), "failed");
    assert!(failure.reason().contains("Open the Claude desktop app"));
    assert!(host.asked.borrow().is_empty());
}

#[test]
fn a_last_known_desktop_account_without_a_matching_token_keeps_the_cli_sign_out() {
    let path = "/u/AppData/Claude/config.json";
    let other = desktop_tokens(signed_out(), "user-2", &[DESKTOP_TOKEN]);
    let mut config = read_json(&other, Path::new(path)).unwrap();
    config["lastKnownAccountUuid"] = json!("user-1");
    for host in [
        signed_out().file(path, r#"{"lastKnownAccountUuid":"user-1"}"#),
        signed_out().file(
            path,
            r#"{"lastKnownAccountUuid":"user-1","oauth:tokenCacheV2":""}"#,
        ),
        desktop_tokens(signed_out(), "user-1", &[]),
        other.file(path, &config.to_string()),
    ] {
        let failure = read(&host).err().unwrap();
        assert_eq!(failure, Unread::SignedOut(SIGNED_OUT.into()));
        assert!(host.asked.borrow().is_empty());
    }
}

#[test]
fn another_desktop_accounts_failure_keeps_the_claude_code_sign_out() {
    // Claude Code signed in as user-1 signs itself out; the desktop app is
    // on user-2 and its tokens expired a day ago. Opening the desktop app
    // would bring back user-2's quota, so Claude Code's reason stays.
    let expired = [("0a1b-2c3d", "user:profile", "test-expired", -DAY)];
    let host = desktop_tokens(signed_out(), "user-2", &expired);
    let failure = read(&host).err().unwrap();
    assert!(matches!(failure, Unread::SignedOut(_)));
    let (own, desktop) = failure.reason().split_once('\n').unwrap();
    assert_eq!(own, SIGNED_OUT);
    assert!(desktop.starts_with("Claude Desktop: "));
    assert!(desktop.contains("Open the Claude desktop app"));
    assert!(host.asked.borrow().is_empty());

    // With Claude Code's own record, that record is kept under its own
    // sign-out, and the desktop's reason is added under it.
    let mut host = desktop_tokens(signed_out(), "user-2", &expired);
    record(&mut host, "/u/.claude.json", 2 * 3_600_000, None);
    let reading = read(&host).unwrap();
    let failure = reading.failure.unwrap();
    assert!(matches!(failure, Unread::SignedOut(_)));
    assert_eq!(
        failure.reason(),
        format!("{SIGNED_OUT} · Showing Claude Code's own reading from 2h ago")
    );
    assert!(reading
        .notice
        .unwrap()
        .starts_with("Claude Desktop: The Claude desktop app's sign-in token has expired"));
}

#[test]
fn a_desktop_token_without_quota_scope_keeps_the_cli_reason() {
    let host = desktop_tokens(
        signed_out(),
        "user-1",
        &[("org", "user:inference", "test-no-quota-scope", DAY)],
    );
    let failure = read(&host).err().unwrap();
    assert_eq!(failure, Unread::SignedOut(SIGNED_OUT.into()));
    assert!(host.asked.borrow().is_empty());
}

#[test]
fn a_missing_desktop_login_keeps_the_claude_code_sign_out() {
    for host in [
        signed_out(),
        signed_out().file("/u/AppData/Claude/config.json", "{}"),
    ] {
        let failure = read(&host).err().unwrap();
        assert_eq!(failure, Unread::SignedOut(SIGNED_OUT.into()));
        assert!(host.asked.borrow().is_empty());
    }
}

#[test]
fn a_refused_desktop_token_leaves_the_engines_reason_and_is_not_sent_again() {
    // A token the service refuses is not sent again while the desktop app
    // keeps the same one.
    for status in [401, 403] {
        let ended = signed_out_with_desktop().answer(TOKEN_USAGE, Err(HttpFailure::Status(status)));
        for _ in 0..2 {
            assert_eq!(
                read(&ended).err().unwrap(),
                Unread::SignedOut(SIGNED_OUT.into())
            );
        }
        assert_eq!(ended.asked.borrow().len(), 1);
    }
}

/// A token reading that only missed an answer passes, and waits its pace
/// like one that read.
#[test]
fn a_token_reading_that_misses_an_answer_passes() {
    let desktop_only = desktop_tokens(FakeHost::new("/u"), "user-9", &[DESKTOP_TOKEN])
        .answer(TOKEN_USAGE, Err(HttpFailure::Challenged));
    for _ in 0..2 {
        let failure = read(&desktop_only).err().unwrap();
        assert!(matches!(failure, Unread::Transient { .. }));
        assert_eq!(
            failure.reason(),
            "The quota service asked for a browser check; retrying later"
        );
    }
    assert_eq!(desktop_only.asked.borrow().len(), 1);
}

/// A folder added in Settings, signed in to `user`'s own account, whose
/// engine answers `usage`.
fn added(host: &mut FakeHost, folder: &Path, user: &str, usage: Value) {
    host.account_homes
        .entry("claude".into())
        .or_default()
        .push(folder.to_path_buf());
    let profile = json!({"oauthAccount": {
        "accountUuid": user, "organizationUuid": format!("{user}-org"),
        "emailAddress": format!("{user}@example.com"), "organizationType": "claude_pro",
    }});
    host.files.insert(
        folder.join(".claude.json"),
        Answer::Found(profile.to_string().into_bytes()),
    );
    host.engine_output_by_home.insert(
        folder.to_path_buf(),
        HashMap::from([(
            "-p".to_owned(),
            vec![
                json!({"type": "system"}),
                json!({"type": "control_response", "response": usage}),
            ],
        )]),
    );
}

#[test]
fn each_added_folder_is_its_own_account_with_its_own_windows() {
    let mut host = installed(limits());
    let work = host.home().join("claude-work");
    let mut usage = limits();
    usage["response"]["rate_limits"]["five_hour"]["utilization"] = json!(75.0);
    added(&mut host, &work, "work", usage);

    let reading = read(&host).unwrap();
    let started = host.started.borrow();
    assert_eq!(started.len(), 2);
    let entrypoint = ("CLAUDE_CODE_ENTRYPOINT".to_owned(), "agent-hud".to_owned());
    // The default folder's engine keeps the user's own environment.
    assert_eq!(started[0].3, std::slice::from_ref(&entrypoint));
    assert_eq!(
        started[1].3,
        [
            entrypoint,
            (
                "CLAUDE_CONFIG_DIR".to_owned(),
                work.to_string_lossy().into_owned()
            )
        ]
    );
    assert_eq!(reading.account.unwrap()["label"], "me@example.com");
    assert_eq!(reading.additional_accounts.len(), 1);
    assert_eq!(reading.additional_accounts[0]["label"], "work@example.com");
    assert_eq!(reading.additional_accounts[0]["plan"], "pro");
    assert_eq!(reading.quotas.len(), 4);
    assert_eq!(reading.quotas[0]["usedPercent"], 12.0);
    assert_eq!(reading.quotas[2]["usedPercent"], 75.0);
    let id = account_id("claude", &["work", "work-org"]);
    assert_eq!(reading.quotas[2]["id"], format!("{id}:claude-session"));
    assert_ne!(reading.quotas[0]["id"], reading.quotas[2]["id"]);
    assert_ne!(
        reading.quotas[0]["accountId"],
        reading.quotas[2]["accountId"]
    );
    assert!(reading.notice.is_none());
}

#[test]
fn an_added_folder_never_reads_the_desktop_apps_sign_in() {
    // The default folder is signed out and reads through the desktop
    // app's sign-in; a signed-out added folder stays signed out.
    let mut host = signed_out_with_desktop()
        .file(
            "/u/.claude.json",
            &json!({"oauthAccount": {
                "accountUuid": "user-1", "organizationUuid": "0a1b-2c3d",
                "emailAddress": "me@example.com", "organizationType": "claude_max",
            }})
            .to_string(),
        )
        .answer(TOKEN_USAGE, Ok(web_limits()));
    let work = host.home().join("claude-work");
    added(
        &mut host,
        &work,
        "work",
        json!({"subtype": "success", "response": {"rate_limits_available": false}}),
    );
    host.engine_output_by_home
        .get_mut(&work)
        .unwrap()
        .insert("auth".into(), vec![json!({"loggedIn": false})]);
    let signed_out = "Claude Code is signed out. Run claude to sign in again to update the quota";

    let reading = read(&host).unwrap();
    assert_eq!(reading.account.unwrap()["label"], "me@example.com");
    assert_eq!(reading.quotas.len(), 3);
    assert!(reading.additional_accounts.is_empty());
    assert_eq!(
        host.asked.borrow().len(),
        1,
        "only the default folder asks with the desktop app's sign-in"
    );
    // The default folder says how it was read; the added one stays signed out.
    assert_eq!(
        reading.notice,
        Some(format!(
            "{}: {}\n{}: {signed_out}",
            host.home().join(".claude").display(),
            through_desktop(true),
            work.display()
        ))
    );
    {
        let started = host.started.borrow();
        assert_eq!(started.len(), 4);
        assert_eq!(started[3].1, ["auth", "status", "--json"]);
        assert!(started[3].3.contains(&(
            "CLAUDE_CONFIG_DIR".to_owned(),
            work.to_string_lossy().into_owned()
        )));
    }

    // An unreadable desktop sign-in affects only the default folder.
    host.sealed.insert(b"v10sealed".to_vec(), Answer::Failed);
    let error = read(&host).err().unwrap();
    assert_eq!(error.kind(), "failed");
    assert!(error
        .reason()
        .contains("Couldn't read the Claude desktop app's sign-in right now"));
    assert_eq!(error.reason().matches(signed_out).count(), 1);

    // Without a desktop sign-in both folders are signed out.
    let config = host.app_data("Claude").join("config.json");
    host.files.remove(&config);
    let error = read(&host).err().unwrap();
    assert!(matches!(error, Unread::SignedOut(_)));
    assert_eq!(error.reason().matches(signed_out).count(), 2);
    assert!(error.reason().contains(&*work.to_string_lossy()));
    assert_eq!(host.asked.borrow().len(), 1);
}

#[test]
fn the_default_folder_added_again_is_read_once() {
    let mut host = installed(limits());
    let default = host.home().join(".claude");
    let alias = host.home().join("claude-alias");
    host.canonical_paths.insert(alias.clone(), default.clone());
    host.account_homes
        .insert("claude".into(), vec![default, alias]);
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 2);
    assert!(reading.notice.is_none());
    assert_eq!(host.started.borrow().len(), 1);
    assert_eq!(
        host.started.borrow()[0].3.len(),
        1,
        "the default folder's engine gets no CLAUDE_CONFIG_DIR"
    );

    // A CLAUDE_CONFIG_DIR of the user's own is the default folder too.
    let mut host = installed(limits());
    let configured = host.home().join("claude-config");
    host.env.insert(
        "CLAUDE_CONFIG_DIR".into(),
        configured.to_string_lossy().into_owned(),
    );
    host.account_homes.insert("claude".into(), vec![configured]);
    assert_eq!(read(&host).unwrap().quotas.len(), 2);
    assert_eq!(host.started.borrow().len(), 1);
}

#[test]
fn the_same_account_in_two_folders_is_not_duplicated() {
    let mut host = installed(limits());
    let work = host.home().join("claude-work");
    added(&mut host, &work, "work", limits());
    let profile = host.files[&host.home().join(".claude.json")].clone();
    host.files.insert(work.join(".claude.json"), profile);
    let reading = read(&host).unwrap();
    assert_eq!(host.started.borrow().len(), 2);
    assert_eq!(reading.quotas.len(), 2);
    assert!(reading.additional_accounts.is_empty());
}

#[test]
fn an_added_folder_without_an_account_is_that_folders() {
    let mut host = installed(limits());
    let work = host.home().join("claude-work");
    added(&mut host, &work, "work", limits());
    host.files.remove(&work.join(".claude.json"));
    let reading = read(&host).unwrap();
    let key = client_home_key(&host, &work, &host.home().join(".claude"));
    assert!(!key.is_empty());
    assert_eq!(
        reading.additional_accounts[0]["id"],
        legacy_unresolved("Claude", &key).as_str()
    );
    // A folder's own key names nothing beyond this computer, so it is never joined.
    assert_eq!(reading.additional_accounts[0]["identity"], "local-home");
    let id = account_id("claude", &["unresolved", &work.to_string_lossy()]);
    assert_eq!(reading.quotas[2]["id"], format!("{id}:claude-session"));
}

/// A usage answer shaped as Claude Code records it: windows the plan
/// has, the ones it does not as null, extra usage, and `limits[]` with a
/// model-scoped week and one scoped to a surface.
fn usage() -> Value {
    let window = |used: f64, reset: &str| {
        json!({"utilization": used, "resets_at": reset, "limit_dollars": null,
                   "used_dollars": null, "remaining_dollars": null, "locked_reason": null})
    };
    json!({
        "five_hour": window(21.0, "2026-11-04T15:00:00.000000+00:00"),
        "seven_day": window(63.0, "2026-11-08T12:00:00.000000+00:00"),
        "seven_day_opus": null, "seven_day_sonnet": null, "seven_day_cowork": null,
        "extra_usage": {"is_enabled": true, "monthly_limit": 5000, "used_credits": 1200,
                        "utilization": 24.0, "currency": "USD", "disabled_reason": null},
        "limits": [
            {"kind": "session", "group": "session", "percent": 21, "severity": "normal",
             "resets_at": "2026-11-04T15:00:00.000000+00:00", "scope": null, "is_active": true},
            {"kind": "weekly_all", "group": "weekly", "percent": 63, "severity": "normal",
             "resets_at": "2026-11-08T12:00:00.000000+00:00", "scope": null, "is_active": true},
            {"kind": "weekly_scoped", "group": "weekly", "percent": 40, "severity": "normal",
             "resets_at": "2026-11-08T12:00:00.000000+00:00", "is_active": true,
             "scope": {"model": {"id": "claude-fable-5", "display_name": "Fable"}, "surface": null}},
            {"kind": "weekly_scoped", "group": "weekly", "percent": 12, "severity": "normal",
             "resets_at": null, "is_active": true,
             "scope": {"model": null, "surface": {"display_name": "Cowork"}}}
        ],
        "spend": {"used": {"amount_minor": 0, "currency": "USD", "exponent": 2}, "percent": 0},
    })
}

/// Claude Code's record of `utilization`, fetched `age_ms` ago, written
/// into the `.claude.json` at `file` for the account that file names (or
/// for `account`).
fn record(host: &mut FakeHost, file: &str, age_ms: i64, account: Option<&str>) -> i64 {
    let fetched = chrono::Utc::now().timestamp_millis() - age_ms;
    let mut config = read_json(host, Path::new(file)).unwrap();
    let account = account
        .map(Value::from)
        .unwrap_or_else(|| config["oauthAccount"]["accountUuid"].clone());
    config["cachedUsageUtilization"] =
        json!({"fetchedAtMs": fetched, "accountUuid": account, "utilization": usage()});
    host.files
        .insert(file.into(), Answer::Found(config.to_string().into_bytes()));
    fetched
}

fn signed_out() -> FakeHost {
    let mut host =
        installed(json!({"subtype": "success", "response": {"rate_limits_available": false}}));
    host.engine_output
        .insert("auth".into(), vec![json!({"loggedIn": false})]);
    host
}

const SIGNED_OUT: &str =
    "Claude Code is signed out. Run claude to sign in again to update the quota";

#[test]
fn a_fresh_record_stands_for_the_engine_without_starting_it() {
    let mut host = installed(limits());
    let fetched = record(&mut host, "/u/.claude.json", 10_000, None);
    let reading = read(&host).unwrap();
    assert!(host.started.borrow().is_empty(), "no engine was started");
    assert!(reading.failure.is_none());
    let id = account_id("claude", &["user-1", "org-1"]);
    let identity = legacy_account("Claude", "user-1", "org-1").unwrap();
    let ids = reading
        .quotas
        .iter()
        .map(|row| row["id"].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        ids,
        [
            format!("{id}:claude-session"),
            format!("{id}:claude-weekly"),
            format!("{id}:claude-weekly-fable")
        ],
        "null windows, extra usage and a week scoped to a surface are left out"
    );
    let used = reading
        .quotas
        .iter()
        .map(|row| row["usedPercent"].clone())
        .collect::<Vec<_>>();
    assert_eq!(used, [21.0, 63.0, 40.0]);
    for row in &reading.quotas {
        assert_eq!(
            row["observedAt"],
            json!(crate::iso(fetched)),
            "read when Claude Code read it"
        );
        assert_eq!(row["accountId"], identity.as_str());
    }
    assert_eq!(
        reading.quotas[2]["legacyWindowId"],
        format!("{identity}/claude-weekly-fable")
    );
    let account = reading.account.unwrap();
    assert_eq!(account["id"], identity.as_str());
    assert_eq!(account["label"], "me@example.com");
    assert_eq!(account["plan"], "max_20x");
    assert_eq!(account["checkedAt"], json!(crate::iso(fetched)));
}

#[test]
fn the_record_and_the_engine_name_each_window_alike() {
    let mut engine = limits();
    engine["response"]["rate_limits"] = usage();
    let engine = read(&installed(engine)).unwrap();
    let mut host = installed(limits());
    record(&mut host, "/u/.claude.json", 0, None);
    let recorded = read(&host).unwrap();
    let rows = |reading: &Reading| {
        reading
            .quotas
            .iter()
            .map(|row| {
                let mut row = row.clone();
                row.as_object_mut().unwrap().remove("observedAt");
                row
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&recorded), rows(&engine));
    assert_eq!(
        recorded.account.unwrap()["id"],
        engine.account.unwrap()["id"]
    );
}

#[test]
fn a_minute_old_record_or_another_accounts_is_not_taken_for_a_reading() {
    let mut old = installed(limits());
    record(&mut old, "/u/.claude.json", usage_record::FRESH_MS, None);
    assert_eq!(read(&old).unwrap().quotas[0]["usedPercent"], 12.0);
    assert_eq!(old.started.borrow().len(), 1, "the engine is asked");

    let mut other = installed(limits());
    record(&mut other, "/u/.claude.json", 0, Some("user-2"));
    let reading = read(&other).unwrap();
    assert_eq!(reading.quotas[0]["usedPercent"], 12.0);
    assert!(reading.quotas[0]["observedAt"].is_null());
    assert_eq!(other.started.borrow().len(), 1);
}

#[test]
fn a_signed_out_claude_code_shows_its_last_record_and_stays_signed_out() {
    let mut host = signed_out();
    let fetched = record(&mut host, "/u/.claude.json", 2 * 3_600_000, None);
    let reading = read(&host).unwrap();
    let failure = reading.failure.as_ref().unwrap();
    assert!(
        matches!(failure, Unread::SignedOut(_)),
        "still told to sign in"
    );
    assert_eq!(
        failure.reason(),
        format!("{SIGNED_OUT} · Showing Claude Code's own reading from 2h ago")
    );
    assert_eq!(reading.quotas.len(), 3);
    assert_eq!(reading.quotas[0]["observedAt"], json!(crate::iso(fetched)));
    assert_eq!(
        reading.account.as_ref().unwrap()["checkedAt"],
        json!(crate::iso(fetched))
    );
    assert_eq!(host.started.borrow()[1].1, ["auth", "status", "--json"]);

    // Another account's record is not shown for this one.
    let mut other = signed_out();
    record(&mut other, "/u/.claude.json", 60_000, Some("user-2"));
    let error = read(&other).err().unwrap();
    assert!(matches!(error, Unread::SignedOut(_)));
    assert_eq!(error.reason(), SIGNED_OUT);
}

#[test]
fn a_failure_that_passes_keeps_its_kind_beside_the_record() {
    let mut silent = installed(limits());
    silent.engine_output.clear();
    record(&mut silent, "/u/.claude.json", 30 * 60_000, None);
    let failure = read(&silent).unwrap().failure.unwrap();
    assert!(matches!(failure, Unread::Transient { .. }));
    assert_eq!(
            failure.reason(),
            "Claude Code engine query failed: The engine returned no usage within 40 s · Showing Claude Code's own reading from 30m ago"
        );

    // Signed out, and the desktop app's sign-in got no answer.
    let mut unanswered =
        signed_out_with_desktop().answer(TOKEN_USAGE, Err(HttpFailure::Unreachable));
    record(&mut unanswered, "/u/.claude.json", 5 * 86_400_000, None);
    let reading = read(&unanswered).unwrap();
    let failure = reading.failure.unwrap();
    assert!(matches!(failure, Unread::Transient { .. }));
    assert!(failure
        .reason()
        .starts_with("The quota service could not be reached"));
    assert!(failure
        .reason()
        .ends_with(" · Showing Claude Code's own reading from 5d ago"));
    assert_eq!(reading.quotas.len(), 3);
}

#[test]
fn claude_codes_record_never_stands_in_for_another_desktop_account() {
    // Signed out; the desktop app last signed in to someone else, and
    // its reading failed: the record is of an account not being read.
    let mut other = desktop_tokens(signed_out_with_desktop(), "user-2", &[DESKTOP_TOKEN])
        .answer(TOKEN_USAGE, Err(HttpFailure::Status(500)));
    record(&mut other, "/u/.claude.json", 5 * 86_400_000, None);
    // Claude Code's own sign-out stays the reason, so its record is shown
    // as Claude Code's, never as the desktop account's.
    let reading = read(&other).unwrap();
    let failure = reading.failure.unwrap();
    assert!(matches!(failure, Unread::SignedOut(_)));
    assert!(failure.reason().starts_with(SIGNED_OUT));
    assert!(reading.notice.unwrap().starts_with("Claude Desktop: "));
    assert_eq!(reading.account.unwrap()["label"], "me@example.com");
}

#[test]
fn a_failed_folder_shows_its_record_stale_beside_the_folders_that_read() {
    let mut host = installed(limits());
    let work = host.home().join("claude-work");
    added(
        &mut host,
        &work,
        "work",
        json!({"subtype": "success", "response": {"rate_limits_available": false}}),
    );
    host.engine_output_by_home
        .get_mut(&work)
        .unwrap()
        .insert("auth".into(), vec![json!({"loggedIn": false})]);
    let file = work.join(".claude.json");
    let fetched = record(&mut host, &file.to_string_lossy(), 3_600_000, None);
    let reading = read(&host).unwrap();
    assert!(reading.failure.is_none(), "the default folder read");
    assert_eq!(reading.quotas.len(), 5);
    assert_eq!(reading.quotas[0]["status"], "normal");
    let id = account_id("claude", &["work", "work-org"]);
    assert_eq!(reading.quotas[2]["id"], format!("{id}:claude-session"));
    assert_eq!(reading.quotas[2]["status"], "stale");
    assert_eq!(reading.quotas[2]["observedAt"], json!(crate::iso(fetched)));
    let work_account = &reading.additional_accounts[0];
    assert_eq!(work_account["stale"], true);
    assert_eq!(work_account["checkedAt"], json!(crate::iso(fetched)));
    assert_eq!(
        reading.notice,
        Some(format!(
            "{}: {SIGNED_OUT} · Showing Claude Code's own reading from 1h ago",
            work.display()
        ))
    );

    // When every folder fails, the records come with the failures.
    let mut both = signed_out();
    added(
        &mut both,
        &work,
        "work",
        json!({"subtype": "success", "response": {"rate_limits_available": false}}),
    );
    both.engine_output_by_home
        .get_mut(&work)
        .unwrap()
        .insert("auth".into(), vec![json!({"loggedIn": false})]);
    record(&mut both, &file.to_string_lossy(), 3_600_000, None);
    let reading = read(&both).unwrap();
    let failure = reading.failure.unwrap();
    assert!(matches!(failure, Unread::SignedOut(_)));
    assert_eq!(failure.reason().matches(SIGNED_OUT).count(), 2);
    assert_eq!(reading.quotas.len(), 3, "only the folder with a record");
    assert_eq!(
        reading.quotas[0]["status"], "normal",
        "stale once the engine files the failure"
    );
    assert_eq!(reading.account.unwrap()["label"], "work@example.com");
}

/// A signed-in engine and the desktop app are both read; a desktop sign-in
/// that fails, for an account no folder reads, is a notice beside the
/// engine's windows.
#[test]
fn a_signed_in_engine_reads_the_desktop_app_too() {
    let host = desktop_tokens(installed(limits()), "user-9", &[DESKTOP_TOKEN]);
    let reading = read(&host).unwrap();
    assert_eq!(reading.quotas.len(), 2);
    assert!(!host.asked.borrow().is_empty());
    assert!(reading.notice.unwrap().starts_with("Claude Desktop: "));
}

fn desktop_signed_in(host: FakeHost, user: &str) -> FakeHost {
    desktop_tokens(host, user, &[DESKTOP_TOKEN])
        .answer(TOKEN_USAGE, Ok(web_limits()))
        .answer(
            "https://api.anthropic.com/api/oauth/profile",
            Ok(json!({"account": {"email": "desk@example.com"}})),
        )
}

/// The desktop app signed in to another account than Claude Code: each is
/// read, with its own windows (a desktop app and a command line are separate
/// clients).
#[test]
fn the_desktop_apps_other_account_is_read_beside_claude_codes() {
    let host = desktop_signed_in(installed(limits()), "user-9");
    let reading = read(&host).unwrap();
    let labels: Vec<_> = reading
        .account
        .iter()
        .chain(&reading.additional_accounts)
        .map(|account| account["label"].clone())
        .collect();
    assert_eq!(labels, [json!("me@example.com"), json!("desk@example.com")]);
    // Each read through its own client: neither is merged.
    assert_eq!(
        reading.account.as_ref().unwrap()["readBy"],
        json!(["claude"])
    );
    assert_eq!(
        reading.additional_accounts[0]["readBy"],
        json!(["claude-desktop"])
    );
    let desktop = account_id("claude", &["user-9", "0a1b-2c3d"]);
    assert!(reading
        .quotas
        .iter()
        .any(|row| row["id"] == format!("{desktop}:claude-session")));
    assert_eq!(reading.quotas.len(), 5);
}

/// The desktop app on Claude Code's own account is read too and shows once:
/// Claude Code's windows, with any the desktop app's reading adds.
#[test]
fn the_desktop_apps_same_account_shows_once() {
    let host = desktop_signed_in(installed(limits()), "user-1").file(
        "/u/.claude.json",
        &json!({"oauthAccount": {
            "accountUuid": "user-1", "organizationUuid": "0a1b-2c3d",
            "emailAddress": "me@example.com", "organizationType": "claude_max",
        }})
        .to_string(),
    );
    let reading = read(&host).unwrap();
    assert!(reading.additional_accounts.is_empty());
    // Read through both clients: merged.
    assert_eq!(
        reading.account.as_ref().unwrap()["readBy"],
        json!(["claude", "claude-desktop"])
    );
    // Claude Code's session and weekly windows, and the Fable window only
    // the desktop app's reading has.
    assert_eq!(reading.quotas.len(), 3);
    assert_eq!(reading.quotas[0]["usedPercent"], 12.0);
    assert_eq!(host.asked.borrow().len(), 1);
    assert_eq!(reading.notice, None);
}

/// Claude Code on an API key or a relay, the desktop app on a subscription:
/// the desktop app's account shows, and Claude Code's "no plan limits" is no
/// news beside it (its own page tells where its calls go).
#[test]
fn a_login_without_plan_limits_is_no_news_beside_the_desktop_apps_account() {
    let mut host = installed(json!({
        "subtype": "success", "response": {"rate_limits_available": false},
    }));
    host.engine_output
        .insert("auth".into(), vec![json!({"loggedIn": true})]);
    let reading = read(&desktop_signed_in(host, "user-9")).unwrap();
    assert_eq!(reading.account.unwrap()["label"], "desk@example.com");
    assert!(!reading.quotas.is_empty());
    assert_eq!(reading.notice, None);
}

/// The desktop app on Claude Code's account, its own reading unanswered:
/// nothing is said, and the account is still used
/// in both.
#[test]
fn the_desktop_apps_account_counts_as_merged_when_its_reading_fails() {
    let host = desktop_signed_in(installed(limits()), "user-1")
        .file(
            "/u/.claude.json",
            &json!({"oauthAccount": {
                "accountUuid": "user-1", "organizationUuid": "0a1b-2c3d",
                "emailAddress": "me@example.com", "organizationType": "claude_max",
            }})
            .to_string(),
        )
        .answer(TOKEN_USAGE, Err(HttpFailure::Unreachable));
    let reading = read(&host).unwrap();
    assert_eq!(reading.notice, None);
    assert_eq!(
        reading.account.unwrap()["readBy"],
        json!(["claude", "claude-desktop"])
    );
}

fn at(mut host: FakeHost, level: crate::account::QuotaReading) -> FakeHost {
    host.quota_levels.insert("claude".into(), level);
    host
}

#[test]
fn official_quota_reading_asks_the_engine_but_not_the_desktop_sign_in() {
    let host = at(installed(limits()), crate::account::QuotaReading::Official);
    assert_eq!(read(&host).unwrap().quotas.len(), 2);
    assert_eq!(host.started.borrow().len(), 1, "the engine answered");
    let host = at(
        signed_out_with_desktop(),
        crate::account::QuotaReading::Official,
    );
    let _ = read(&host);
    assert!(
        host.asked
            .borrow()
            .iter()
            .all(|(url, _)| !url.contains("/api/oauth/")),
        "the desktop app's sign-in is never sent"
    );
}

const TOKEN_USAGE: &str = "https://api.anthropic.com/api/oauth/usage";

/// The desktop app signed in as `user`, keeping `entries` in its token cache
/// (`(organization, scopes, token, expires in ms from now)`).
fn desktop_tokens(host: FakeHost, user: &str, entries: &[(&str, &str, &str, i64)]) -> FakeHost {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let now = chrono::Utc::now().timestamp_millis();
    let cache: serde_json::Map<String, Value> = entries
        .iter()
        .map(|(organization, scopes, token, lasts)| {
            (
                format!("acct:{user}|client-1:{organization}:https://api.anthropic.com:{scopes}"),
                json!({"token": token, "refreshToken": "never-sent", "expiresAt": now + lasts,
                    "subscriptionType": "max", "rateLimitTier": "default_claude_max_5x"}),
            )
        })
        .collect();
    let mut host = host.file(
        "/u/AppData/Claude/config.json",
        &json!({"lastKnownAccountUuid": user, "oauth:tokenCacheV2": STANDARD.encode(b"v10sealed")})
            .to_string(),
    );
    host.sealed.insert(
        b"v10sealed".to_vec(),
        Answer::Found(Value::Object(cache).to_string()),
    );
    host
}
const DAY: i64 = 86_400_000;
/// A token of organization `0a1b-2c3d` that may read the usage.
const DESKTOP_TOKEN: (&str, &str, &str, i64) = ("0a1b-2c3d", "user:profile", "tok-profile", DAY);

/// Signed out, the desktop app on the same account: its token reads the
/// usage from api.anthropic.com, and the user is told
/// the sign-in ended and why the quota now moves less often.
#[test]
fn a_signed_out_engine_reads_with_the_desktop_apps_token() {
    let host = desktop_tokens(
        signed_out_with_desktop().file(
            "/u/.claude.json",
            &json!({"oauthAccount": {
                "accountUuid": "user-1", "organizationUuid": "0a1b-2c3d",
                "emailAddress": "me@example.com", "organizationType": "claude_max",
                "organizationRateLimitTier": "default_claude_max_20x",
            }})
            .to_string(),
        ),
        "user-1",
        &[
            ("0a1b-2c3d", "user:inference", "tok-inference", DAY),
            ("0a1b-2c3d", "user:inference user:profile", "tok-expired", 0),
            ("ffff", "user:profile", "tok-other-org", 9 * DAY),
            (
                "0a1b-2c3d",
                "user:inference user:file_upload user:profile",
                "tok-profile",
                DAY,
            ),
        ],
    )
    .answer(TOKEN_USAGE, Ok(web_limits()));
    let reading = read(&host).unwrap();
    assert_eq!(
        *host.asked.borrow(),
        vec![(
            TOKEN_USAGE.to_owned(),
            Some("Bearer tok-profile".to_owned())
        )],
        "the organization last used, a token that may read the usage, nothing else"
    );
    let id = account_id("claude", &["user-1", "0a1b-2c3d"]);
    assert_eq!(reading.quotas[1]["id"], format!("{id}:claude-weekly"));
    assert_eq!(reading.quotas[1]["usedPercent"], 79.0);
    let account = reading.account.unwrap();
    assert_eq!(account["label"], "me@example.com");
    assert_eq!(account["plan"], "max_20x");
    assert_eq!(account["readBy"], json!(["claude-desktop"]));
    let notice = reading.notice.unwrap();
    assert!(notice.starts_with("Claude Code's sign-in has ended"));
    assert!(notice.contains("only every 5 minutes"));
}

/// No Claude Code: the token's account names itself once, the user is told
/// to install Claude Code, and a second reading inside the pace asks nothing.
#[test]
fn without_claude_code_the_token_is_asked_at_most_once_in_its_pace() {
    let host = desktop_tokens(
        FakeHost::new("/u"),
        "user-9",
        &[("0a1b-2c3d", "user:profile", "tok-profile", DAY)],
    )
    .answer(TOKEN_USAGE, Ok(web_limits()))
    .answer(
        "https://api.anthropic.com/api/oauth/profile",
        Ok(json!({"account": {"email": "desk@example.com"}})),
    );
    let first = read(&host).unwrap();
    let account = first.account.unwrap();
    assert_eq!(account["label"], "desk@example.com");
    assert_eq!(account["plan"], "max_5x");
    assert!(account["checkedAt"].is_null(), "read just now");
    assert!(first
        .notice
        .unwrap()
        .contains("Install Claude Code (the claude command)"));
    assert_eq!(host.asked.borrow().len(), 2);

    let second = read(&host).unwrap();
    assert_eq!(host.asked.borrow().len(), 2, "the kept answer stands");
    assert_eq!(second.quotas, {
        let mut rows = first.quotas.clone();
        for row in &mut rows {
            row["observedAt"] = second.quotas[0]["observedAt"].clone();
        }
        rows
    });
    assert!(
        second.quotas[0]["observedAt"].is_string(),
        "as old as it is"
    );
    assert!(second.notice.unwrap().contains("Install Claude Code"));

    // The pace over, the usage is asked again; the name is not.
    let mut memo: Value =
        serde_json::from_slice(&host.own.borrow()["claude-desktop-reading.json"]).unwrap();
    // Each asking is due five minutes on, give or take half a minute.
    let wait = memo["due"].as_i64().unwrap() - memo["at"].as_i64().unwrap();
    assert!((270_000..=330_000).contains(&wait));
    memo["due"] = memo["at"].clone();
    host.own.borrow_mut().insert(
        "claude-desktop-reading.json".into(),
        memo.to_string().into_bytes(),
    );
    read(&host).unwrap();
    let asked = host.asked.borrow();
    assert_eq!(asked.len(), 3);
    assert_eq!(asked[2].0, TOKEN_USAGE);
}

#[path = "quota_ways_tests.rs"]
mod one_way;
