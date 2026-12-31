//! Antigravity's quota one way at a time (`account::ways`), on the fixtures
//! of the reader's own tests.
use super::*;

fn way<'a>(reading: &'a Reading, id: &str) -> &'a Value {
    reading
        .tried
        .iter()
        .find(|row| row["id"] == id)
        .unwrap_or_else(|| panic!("nothing is said of {id}"))
}

/// A service, a command line and a status-line report of another account.
fn reported() -> FakeHost {
    let mut host = everything_there();
    host.account_reports.insert(
        "antigravity".into(),
        vec![report(
            "other@example.com",
            &Utc::now().to_rfc3339(),
            0.75,
            "2099-12-30T00:00:00Z",
        )],
    );
    host
}

/// On every route, a report's rows are the status line's and a server's
/// account is the language server's.
#[test]
fn every_row_says_which_way_read_it() {
    let reading = read(&reported()).unwrap();
    let ways: Vec<_> = reading
        .account
        .iter()
        .chain(&reading.additional_accounts)
        .map(|account| account["readFrom"]["id"].clone())
        .collect();
    assert_eq!(ways, [json!("statusLine"), json!("languageServer")]);
    assert!(reading
        .quotas
        .iter()
        .all(|row| row["readFrom"]["id"].is_string()));
}

/// As Agent HUD is built, with no route turned on: the status line reads,
/// and the ways that need a route say so.
#[test]
fn a_way_whose_route_is_off_says_so() {
    let mut host = reported();
    host.quota_sources
        .insert("antigravity".into(), "statusLine".into());
    let reading = crate::account::ways::read(&PROVIDER, &host).unwrap();
    assert!(reading.failure.is_none());
    assert_eq!(
        reading.account.as_ref().unwrap()["label"],
        "other@example.com"
    );
    assert_eq!(way(&reading, "statusLine")["state"], "read");

    host.quota_sources
        .insert("antigravity".into(), "languageServer".into());
    let reading = crate::account::ways::read(&PROVIDER, &host).unwrap();
    assert!(reading
        .failure
        .as_ref()
        .unwrap()
        .reason()
        .contains("language server turned on"));
    assert!(reading.quotas.is_empty());
    assert_eq!(way(&reading, "statusLine")["state"], "notAsked");
    assert_eq!(way(&reading, "usage")["state"], "notAsked");
    assert!(host.started.borrow().is_empty(), "agy is never started");
}

#[test]
fn smart_distinguishes_a_closed_route_from_an_unsuccessful_attempt() {
    let mut host = reported();
    let off = ways::read(&PROVIDER, &host).unwrap();
    assert_eq!(way(&off, "languageServer")["state"], "notAsked");
    for answer in [
        Err("process list unavailable".to_owned()),
        Ok(json!({"accounts":[], "partial":true})),
        Ok(json!({"accounts":[{"source":"desktop","status":{}}]})),
        Ok(json!({"accounts":[{}]})),
        Ok(json!({})),
    ] {
        host.natives
            .insert(("antigravity".into(), "ReadAccounts".into()), answer);
        let reading = read(&host).unwrap();
        assert_eq!(reading.quotas, off.quotas);
        assert!(reading.failure.is_none());
        assert_eq!(way(&reading, "statusLine")["state"], "read");
        let server = way(&reading, "languageServer");
        assert_eq!(server["state"], "unread");
        assert!(server["reason"].is_string());
        assert_eq!(way(&reading, "usage")["state"], "notAsked");
    }
    assert!(host.started.borrow().is_empty());
}

#[test]
fn smart_keeps_server_diagnostics_through_fallback_and_failed_refresh() {
    let mut host = everything_there();
    host.natives.insert(
        ("antigravity".into(), "ReadAccounts".into()),
        Ok(json!({"accounts":[], "cliExecutable":"/installed/agy"})),
    );
    let empty = read(&host).unwrap();
    assert_eq!(way(&empty, "languageServer")["failure"], "transient");
    assert_eq!(way(&empty, "usage")["state"], "notAsked");
    assert!(host.started.borrow().is_empty());

    host.occasion = Occasion::Asked;
    let cli = read(&host).unwrap();
    assert_eq!(way(&cli, "languageServer"), way(&empty, "languageServer"));
    assert_eq!(way(&cli, "usage")["state"], "read");
    assert_eq!(cli.quotas[0]["usedPercent"], 75.0);
    assert_eq!(host.started.borrow().len(), 1);

    host.engine_output.insert(
        "usage".into(),
        vec![json!({"status":"ERROR","error":"Not eligible."})],
    );
    let failed = read(&host).unwrap();
    assert!(failed.failure.is_some());
    assert_eq!(failed.quotas, cli.quotas);
    assert_eq!(
        way(&failed, "languageServer"),
        way(&empty, "languageServer")
    );
    assert_eq!(way(&failed, "usage")["state"], "unread");
    assert!(way(&failed, "usage")["reason"]
        .as_str()
        .unwrap()
        .ends_with("Not eligible."));
    assert_eq!(host.started.borrow().len(), 2);
}

#[test]
fn smart_keeps_the_actual_error_when_no_source_succeeded() {
    let host = answering(Err("no process list".into()));
    let failed = read(&host).unwrap();
    let server = way(&failed, "languageServer");
    assert_eq!(server["state"], "unread");
    assert_eq!(server["failure"], "failed");
    assert_eq!(server["reason"], "no process list");
    assert_eq!(way(&failed, "usage")["state"], "notAsked");
    assert!(host.started.borrow().is_empty());
}

#[test]
fn smart_replacing_a_stale_report_preserves_both_attempts() {
    let mut host = everything_there();
    host.account_reports.insert(
        "antigravity".into(),
        vec![report(
            "me@example.com",
            "2020-10-23T08:00:00Z",
            0.75,
            "2099-10-30T00:00:00Z",
        )],
    );
    let reading = read(&host).unwrap();
    assert_eq!(way(&reading, "statusLine")["state"], "read");
    assert_eq!(way(&reading, "languageServer")["state"], "read");
    assert_eq!(way(&reading, "usage")["state"], "notAsked");
    assert!(reading
        .quotas
        .iter()
        .all(|q| q["readFrom"]["id"] == "languageServer"));
    assert_eq!(reading.quotas.len(), 2);
    assert!(host.started.borrow().is_empty());
}
