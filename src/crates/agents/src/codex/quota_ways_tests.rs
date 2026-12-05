//! Codex's quota one way at a time (`account::ways`), on the fixtures of the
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

#[test]
fn in_its_own_order_every_row_says_which_way_read_it() {
    let host = pi_signed_in(installed(limits(), json!({"email": "a@example.com"})));
    let reading = ways_read(&host);
    let own = reading.account.as_ref().unwrap();
    assert_eq!(own["readFrom"]["id"], "cli");
    assert_eq!(own["readFrom"]["kind"], "clientAsks");
    assert_eq!(own["readFrom"]["client"], "codex");
    let pi = &reading.additional_accounts[0];
    assert_eq!(pi["readFrom"]["id"], "pi");
    assert_eq!(pi["readFrom"]["kind"], "credentialsFile");
    for row in &reading.quotas {
        let way = if row["accountId"] == pi["id"] {
            "pi"
        } else {
            "cli"
        };
        assert_eq!(row["readFrom"]["id"], way, "{row}");
    }
    assert_eq!(tried(&reading, "cli")["state"], "read");
    assert_eq!(tried(&reading, "cli")["accounts"], json!(["a@example.com"]));
    assert_eq!(tried(&reading, "cli")["windows"], 2);
    assert_eq!(tried(&reading, "pi")["state"], "read");
    assert_eq!(tried(&reading, "sessions")["state"], "notAsked");
}

#[test]
fn a_chosen_way_is_the_only_one_read() {
    let mut host = pi_signed_in(installed(limits(), json!({"email": "a@example.com"})));
    host.quota_sources.insert("codex".into(), "pi".into());
    let reading = ways_read(&host);
    assert!(reading.failure.is_none());
    assert_eq!(reading.quotas.len(), 1);
    assert_eq!(reading.account.as_ref().unwrap()["label"], "p@example.com");
    assert!(reading.additional_accounts.is_empty());
    assert!(host.started.borrow().is_empty(), "no app-server is started");
    assert_eq!(tried(&reading, "pi")["state"], "read");
    assert_eq!(tried(&reading, "cli")["state"], "notAsked");

    // The command line alone: Pi's sign-in is neither read nor sent.
    host.quota_sources.insert("codex".into(), "cli".into());
    let reading = ways_read(&host);
    assert_eq!(reading.quotas.len(), 2);
    assert!(reading.additional_accounts.is_empty());
    assert_eq!(host.asked.borrow().len(), 1, "only the reading before");
}

#[test]
fn a_chosen_way_that_reads_nothing_fails_and_tells_what_else_reads() {
    let mut host = installed(limits(), json!({"email": "a@example.com"}));
    host.quota_sources.insert("codex".into(), "pi".into());
    let reading = ways_read(&host);
    assert_eq!(
        reading.failure.as_ref().unwrap(),
        "Pi is not signed in to ChatGPT."
    );
    // Nothing of the other ways is shown in its place.
    assert!(reading.quotas.is_empty() && reading.account.is_none());
    let pi = tried(&reading, "pi");
    assert_eq!(pi["state"], "unread");
    assert_eq!(pi["failure"], "failed");
    assert_eq!(pi["reason"], "Pi is not signed in to ChatGPT.");
    let cli = tried(&reading, "cli");
    assert_eq!(cli["state"], "read");
    assert_eq!(cli["accounts"], json!(["a@example.com"]));
    assert_eq!(cli["windows"], 2);
    assert_eq!(tried(&reading, "sessions")["state"], "unread");
}

#[test]
fn a_chosen_way_the_level_leaves_out_says_so_and_is_not_read() {
    let mut host = pi_signed_in(installed(limits(), json!({"email": "a@example.com"})));
    host.quota_sources.insert("codex".into(), "pi".into());
    host.quota_levels
        .insert("codex".into(), crate::account::QuotaReading::Official);
    let reading = ways_read(&host);
    assert!(reading
        .failure
        .as_ref()
        .unwrap()
        .reason()
        .contains("does not allow this source"));
    assert_eq!(tried(&reading, "pi")["state"], "notAllowed");
    assert!(host.asked.borrow().is_empty(), "Pi's sign-in is not sent");
    // Pi's own level closes it too.
    host.quota_levels.clear();
    host.quota_levels
        .insert("pi".into(), crate::account::QuotaReading::Off);
    let reading = ways_read(&host);
    assert!(reading
        .failure
        .as_ref()
        .unwrap()
        .reason()
        .contains("off for Pi"));
    assert!(host.asked.borrow().is_empty());
}

#[test]
fn a_way_the_setting_does_not_know_reads_in_the_providers_own_order() {
    let mut host = pi_signed_in(installed(limits(), json!({"email": "a@example.com"})));
    host.quota_sources
        .insert("codex".into(), "telepathy".into());
    assert_eq!(ways_read(&host).quotas.len(), 3);
}
