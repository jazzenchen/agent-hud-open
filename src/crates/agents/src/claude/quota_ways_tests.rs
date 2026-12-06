//! Claude's quota one way at a time (`account::ways`), on the fixtures of the
//! reader's own tests.
use super::*;

fn ways_read(host: &FakeHost) -> Reading {
    crate::account::ways::read(&PROVIDER, host).unwrap()
}

fn tried<'a>(reading: &'a Reading, way: &str) -> &'a Value {
    reading
        .tried
        .iter()
        .find(|row| row["id"] == way)
        .unwrap_or_else(|| panic!("nothing is said of {way}"))
}

/// Two accounts, one through each client: each row says which way read it.
#[test]
fn in_its_own_order_each_account_says_which_way_read_it() {
    let host = desktop_signed_in(installed(limits()), "user-9");
    let reading = ways_read(&host);
    let code = reading.account.as_ref().unwrap();
    let desktop = &reading.additional_accounts[0];
    assert_eq!(code["readFrom"]["id"], "cli");
    assert_eq!(code["readFrom"]["kind"], "clientAsks");
    assert_eq!(desktop["readFrom"]["id"], "desktop");
    assert_eq!(desktop["readFrom"]["kind"], "desktopSignIn");
    assert_eq!(desktop["readFrom"]["client"], "claude-desktop");
    for row in &reading.quotas {
        assert!(row["readFrom"]["id"].is_string(), "{row}");
    }
    assert_eq!(tried(&reading, "cli")["state"], "read");
    assert_eq!(tried(&reading, "desktop")["state"], "read");
    assert_eq!(
        tried(&reading, "desktop")["accounts"],
        json!(["desk@example.com"])
    );
}

/// One account read both ways is one account: it keeps the way whose
/// figures are shown and names the other.
#[test]
fn an_account_read_both_ways_names_both() {
    let host = desktop_signed_in(installed(limits()), "user-1").file(
        "/u/.claude.json",
        &json!({"oauthAccount": {
            "accountUuid": "user-1", "organizationUuid": "0a1b-2c3d",
            "emailAddress": "me@example.com", "organizationType": "claude_max",
        }})
        .to_string(),
    );
    let reading = ways_read(&host);
    assert!(reading.additional_accounts.is_empty());
    let account = reading.account.as_ref().unwrap();
    assert_eq!(account["readFrom"]["id"], "cli");
    assert_eq!(account["alsoReadFrom"][0]["id"], "desktop");
    assert_eq!(tried(&reading, "desktop")["state"], "read");
}

#[test]
fn the_desktop_sign_in_alone_starts_no_engine() {
    let mut host = desktop_signed_in(installed(limits()), "user-9");
    host.quota_sources.insert("claude".into(), "desktop".into());
    let reading = ways_read(&host);
    assert!(reading.failure.is_none());
    assert_eq!(
        reading.account.as_ref().unwrap()["label"],
        "desk@example.com"
    );
    assert!(reading.additional_accounts.is_empty());
    assert!(host.started.borrow().is_empty(), "claude is not started");
    assert_eq!(tried(&reading, "cli")["state"], "notAsked");
}

/// Claude Code alone never falls back to the desktop app's sign-in: a
/// signed-out Claude Code is the failure, and the desktop app's account is
/// told as what else reads.
#[test]
fn claude_code_alone_stays_signed_out_and_tells_the_desktop_reads() {
    let mut host = desktop_signed_in(signed_out(), "user-9");
    host.quota_sources.insert("claude".into(), "cli".into());
    let reading = ways_read(&host);
    assert_eq!(reading.failure.as_ref().unwrap().kind(), "signedOut");
    assert!(reading
        .account
        .iter()
        .chain(&reading.additional_accounts)
        .all(|account| account["label"] != "desk@example.com"));
    assert_eq!(tried(&reading, "cli")["state"], "unread");
    assert_eq!(tried(&reading, "cli")["failure"], "signedOut");
    let desktop = tried(&reading, "desktop");
    assert_eq!(desktop["state"], "read");
    assert_eq!(desktop["accounts"], json!(["desk@example.com"]));
}

#[test]
fn the_desktop_sign_in_alone_says_when_there_is_none() {
    let mut host = installed(limits());
    host.quota_sources.insert("claude".into(), "desktop".into());
    let reading = ways_read(&host);
    assert_eq!(
        reading.failure.as_ref().unwrap(),
        "Only the desktop app is chosen for this quota in Settings, and it read nothing: \
         The Claude desktop app has no sign-in to read on this computer."
    );
    assert_eq!(tried(&reading, "cli")["state"], "read");
    // The level that keeps to Claude Code's own client leaves it out.
    let mut host = at(
        desktop_signed_in(installed(limits()), "user-9"),
        crate::account::QuotaReading::Official,
    );
    host.quota_sources.insert("claude".into(), "desktop".into());
    let reading = ways_read(&host);
    assert_eq!(tried(&reading, "desktop")["state"], "notAllowed");
    assert!(host.asked.borrow().is_empty(), "the sign-in is not sent");
}

/// Two real accounts' windows shown as one keep the keys a panel layout
/// names them by: the merged row's key is the accounts' own account-free
/// one, in the order the reader gave the windows, and each account's own
/// keys stay under it.
#[test]
fn accounts_shown_as_one_keep_their_window_keys_and_order() {
    use crate::account::together::together;
    let reading = ways_read(&desktop_signed_in(installed(limits()), "user-9"));
    let accounts: Vec<Value> = reading
        .account
        .iter()
        .chain(&reading.additional_accounts)
        .cloned()
        .collect();
    let (account, windows) = together("claude", &accounts, &reading.quotas).unwrap();
    assert_eq!(account["id"], "claude:merged");
    let own = accounts[0]["id"].as_str().unwrap();
    // Every window Claude Code's account has, in its order, then any only
    // the desktop app's account has.
    let apart: Vec<&str> = reading
        .quotas
        .iter()
        .filter(|row| row["accountId"] == own)
        .map(|row| {
            let legacy = row["legacyWindowId"].as_str().unwrap();
            legacy.strip_prefix(&format!("{own}/")).unwrap()
        })
        .collect();
    let merged: Vec<&str> = windows
        .iter()
        .map(|row| row["windowKey"].as_str().unwrap())
        .collect();
    assert_eq!(merged[..apart.len()], apart[..]);
    for row in &windows {
        let key = row["windowKey"].as_str().unwrap();
        assert_eq!(row["legacyWindowId"], format!("claude:merged/{key}"));
        assert_eq!(row["accountId"], "claude:merged");
        for part in row["parts"].as_array().unwrap() {
            let account = part["accountId"].as_str().unwrap();
            assert_eq!(part["legacyWindowId"], format!("{account}/{key}"));
            assert!(reading.quotas.iter().any(|own| own["id"] == part["id"]));
        }
    }
    let session = &windows[0];
    assert_eq!(session["windowKey"], "claude-session");
    assert_eq!(session["parts"].as_array().unwrap().len(), 2);
}
