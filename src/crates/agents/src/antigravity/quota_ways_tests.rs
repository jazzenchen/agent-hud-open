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
            "2026-12-30T00:00:00Z",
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
        .contains("route to Antigravity turned on"));
    assert!(reading.quotas.is_empty());
    assert_eq!(way(&reading, "statusLine")["state"], "read");
    assert_eq!(way(&reading, "usage")["state"], "unread");
    assert!(host.started.borrow().is_empty(), "agy is never started");
}
