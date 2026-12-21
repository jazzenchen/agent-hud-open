use super::*;
use crate::account::fake::FakeHost;

fn account(label: &str) -> Reading {
    let mut reading = Reading::empty("fixture");
    reading.account = Some(json!({"id": format!("account:{label}"), "label": label}));
    reading.quotas =
        vec![json!({"id": format!("{label}:week"), "accountId": format!("account:{label}")})];
    reading
}

static FIRST: Way = Way {
    id: "first",
    kind: Kind::ClientAsks,
    client: Some("fixture"),
    level: QuotaReading::Official,
    name: || "First".into(),
    read: |_| Ok(account("a@example.com")),
    pool: None,
    engines: &[crate::brand::Kind::Cli],
};
static SECOND: Way = Way {
    id: "second",
    kind: Kind::DesktopSignIn,
    client: Some("fixture-desktop"),
    level: QuotaReading::Full,
    name: || "Second".into(),
    read: |_| Err(Unread::SignedOut("Sign in again".into())),
    pool: None,
    engines: &[crate::brand::Kind::Desktop],
};
static APART: Way = Way {
    id: "apart",
    kind: Kind::DesktopSignIn,
    client: None,
    level: QuotaReading::Full,
    name: || "Apart".into(),
    read: |_| Ok(account("a@example.com")),
    pool: Some("desktop"),
    engines: &[crate::brand::Kind::Desktop],
};
static FIXTURE: Provider = Provider {
    ways: &[&FIRST, &SECOND],
    ..Provider::new("fixture", |_| Ok(account("own@example.com")))
};

#[test]
fn the_setting_names_a_way_by_provider_and_nothing_else() {
    assert!(valid(&json!({})));
    assert!(valid(&json!({"claude": "auto", "codex": "pi"})));
    for refused in [
        json!([]),
        json!({"claude": 1}),
        json!({"claude": ""}),
        json!({"": "cli"}),
        json!({"claude": "a way"}),
        json!({"cl/aude": "cli"}),
    ] {
        assert!(!valid(&refused), "{refused}");
    }
    assert_eq!(
        chosen(&json!({"fixture": "second"}), &FIXTURE).unwrap().id,
        "second"
    );
    // Automatic, a way it does not have, and anything else: its own order.
    for own in [
        json!({}),
        json!({"fixture": "auto"}),
        json!({"fixture": "nine"}),
        json!(7),
    ] {
        assert!(chosen(&own, &FIXTURE).is_none(), "{own}");
    }
}

#[test]
fn a_row_keeps_the_first_way_that_marked_it() {
    let mut reading = account("a@example.com");
    mark(&mut reading, &FIRST);
    mark(&mut reading, &SECOND);
    let origin = &reading.account.as_ref().unwrap()["readFrom"];
    assert_eq!(
        *origin,
        json!({"id": "first", "kind": "clientAsks", "client": "fixture", "name": "First"})
    );
    assert_eq!(reading.quotas[0]["readFrom"]["id"], "first");
}

#[test]
fn an_account_two_ways_read_names_the_other_once() {
    let mut first = account("a@example.com");
    mark(&mut first, &FIRST);
    let mut second = account("a@example.com");
    mark(&mut second, &SECOND);
    let other = second.account.clone().unwrap();
    crate::account::merge(&mut first, second);
    crate::account::merge(&mut first, {
        let mut again = Reading::empty("fixture");
        again.account = Some(other);
        again
    });
    let shown = first.account.unwrap();
    assert_eq!(shown["readFrom"]["id"], "first");
    assert_eq!(shown["alsoReadFrom"].as_array().unwrap().len(), 1);
    assert_eq!(shown["alsoReadFrom"][0]["id"], "second");
    assert_eq!(first.quotas.len(), 1, "one window, the first way's");
}

/// A way that is a pool of its own keeps its account apart from the same
/// account read another way.
#[test]
fn a_pool_of_its_own_stays_another_account() {
    let mut first = account("a@example.com");
    mark(&mut first, &FIRST);
    let mut pool = account("a@example.com");
    mark(&mut pool, &APART);
    crate::account::merge(&mut first, pool);
    assert_eq!(first.additional_accounts.len(), 1);
    let apart = &first.additional_accounts[0];
    assert_eq!(apart["id"], "account:a@example.com@desktop");
    assert_eq!(apart["pool"], "desktop");
    assert_eq!(first.quotas.len(), 2);
    assert_eq!(
        first.quotas[1]["accountId"],
        "account:a@example.com@desktop"
    );
}

#[test]
fn a_chosen_way_is_read_alone_even_on_failure() {
    let mut host = FakeHost::new("/u");
    // Its own order: the provider's reading, each way told.
    let own = read(&FIXTURE, &host).unwrap();
    assert_eq!(own.account.as_ref().unwrap()["label"], "own@example.com");
    assert_eq!(own.tried.len(), 2);

    host.quota_sources.insert("fixture".into(), "first".into());
    let first = read(&FIXTURE, &host).unwrap();
    assert!(first.failure.is_none());
    assert_eq!(first.account.as_ref().unwrap()["readFrom"]["id"], "first");
    assert_eq!(first.tried[0]["state"], "read");
    assert_eq!(first.tried[1]["state"], "notAsked");

    host.quota_sources.insert("fixture".into(), "second".into());
    let second = read(&FIXTURE, &host).unwrap();
    assert_eq!(
        second.failure,
        Some(Unread::SignedOut("Sign in again".into()))
    );
    assert!(second.account.is_none() && second.quotas.is_empty());
    assert_eq!(second.tried[0]["id"], "second");
    assert_eq!(second.tried[0]["failure"], "signedOut");
    assert_eq!(second.tried[1]["state"], "notAsked");
    assert_eq!(second.tried[1]["accounts"], json!([]));
}

/// A chosen way that failed and brings what the agent last recorded is
/// still unread. Keep the record and the failure without probing other ways.
#[test]
fn a_chosen_ways_old_record_is_no_reading() {
    static RECORD: Way = Way {
        id: "record",
        kind: Kind::ClientAsks,
        client: None,
        level: QuotaReading::Official,
        name: || "Record".into(),
        read: |_| {
            let mut reading = account("old@example.com");
            reading.failure = Some(Unread::transient("No answer"));
            Ok(reading)
        },
        pool: None,
        engines: &[],
    };
    static KEPT: Provider = Provider {
        ways: &[&RECORD, &FIRST],
        ..Provider::new("kept", |_| Err("unused".into()))
    };
    let mut host = FakeHost::new("/u");
    host.quota_sources.insert("kept".into(), "record".into());
    let reading = read(&KEPT, &host).unwrap();
    assert_eq!(reading.failure, Some(Unread::transient("No answer")));
    assert_eq!(
        reading.account.as_ref().unwrap()["label"],
        "old@example.com"
    );
    assert_eq!(reading.tried[0]["state"], "unread");
    assert_eq!(reading.tried[0]["failure"], "transient");
    assert_eq!(reading.tried[1]["state"], "notAsked");
}

#[test]
fn settings_are_shown_each_way_with_what_it_came_to() {
    let tried =
        [json!({"id": "first", "state": "read", "accounts": ["a@example.com"], "windows": 1})];
    let shown = status(&FIXTURE, QuotaReading::Official, Some("first"), &tried).unwrap();
    assert_eq!(shown["choice"], "first");
    assert_eq!(shown["choices"], json!(["auto", "first", "second"]));
    let ways = shown["ways"].as_array().unwrap();
    assert_eq!(ways[0]["allowed"], true);
    assert_eq!(ways[0]["state"], "read");
    assert_eq!(ways[0]["accounts"], json!(["a@example.com"]));
    assert_eq!(ways[1]["level"], "full");
    assert_eq!(ways[1]["allowed"], false, "the level leaves it out");
    assert!(ways[1]["state"].is_null(), "nothing said of it yet");
    assert_eq!(
        status(&FIXTURE, QuotaReading::Full, Some("nine"), &[]).unwrap()["choice"],
        "auto"
    );
    // A provider read one way only has nothing to choose.
    static PLAIN: Provider = Provider::new("plain", |_| Err("no".into()));
    assert!(status(&PLAIN, QuotaReading::Full, None, &[]).is_none());
}

/// Every way of every reader has an id of its own that the setting can
/// name, and the readers split into ways are the ones Settings is told of.
#[test]
fn every_readers_ways_can_be_named() {
    let mut split = Vec::new();
    for facts in crate::ACCOUNTS {
        let mut ids: Vec<&str> = facts.ways.iter().map(|way| way.id).collect();
        assert!(
            ids.iter().all(|id| named(id) && *id != AUTO),
            "{}",
            facts.id
        );
        if !ids.is_empty() {
            split.push(facts.id);
            assert!(ids.len() > 1, "{}: one way is no choice", facts.id);
        }
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), facts.ways.len(), "{}", facts.id);
    }
    assert_eq!(split, ["claude", "codex", "antigravity"]);
}

/// One engine alone: only its ways are shown, a failure names the choice
/// and keeps its kind, and the other engine's reading is never shown.
#[test]
fn an_engine_chosen_alone_reads_through_its_ways_and_never_falls_back() {
    use crate::brand::Choice;
    assert_eq!(
        engine_choices(&FIXTURE),
        [Choice::Smart, Choice::Desktop, Choice::Cli]
    );
    let mut host = FakeHost::new("/u");
    host.quota_sources.insert("fixture".into(), "cli".into());
    let reading = read(&FIXTURE, &host).unwrap();
    assert!(reading.failure.is_none());
    assert_eq!(reading.account.unwrap()["label"], "a@example.com");
    host.quota_sources
        .insert("fixture".into(), "desktop".into());
    let reading = read(&FIXTURE, &host).unwrap();
    assert!(reading.account.is_none() && reading.quotas.is_empty());
    let failure = reading.failure.unwrap();
    assert_eq!(failure.kind(), "signedOut");
    assert_eq!(
        failure.reason(),
        "Only the desktop app is chosen for this quota in Settings, and it read nothing: Sign in again"
    );
    let first = reading
        .tried
        .iter()
        .find(|row| row["id"] == "first")
        .unwrap();
    assert_eq!(first["state"], "notAsked");
    // "smart", "auto" and a choice not offered are the provider's own order.
    for saved in ["smart", "auto", "ide"] {
        assert!(matches!(chosen_of(Some(saved), &FIXTURE), Chosen::Smart));
    }
}

#[test]
fn a_chosen_engine_can_try_its_next_way_but_never_a_different_engine() {
    static MULTIPLE: Provider = Provider {
        ways: &[&FIRST, &SECOND, &APART],
        ..Provider::new("fixture", |_| panic!("smart reader must not run"))
    };
    let host = FakeHost::new("/u");
    let reading = read_from(&MULTIPLE, &host, Some("desktop")).unwrap();
    assert!(reading.failure.is_none());
    assert_eq!(reading.account.unwrap()["readFrom"]["id"], "apart");
    let attempts: Vec<_> = reading
        .tried
        .iter()
        .map(|row| (row["id"].as_str().unwrap(), row["state"].as_str().unwrap()))
        .collect();
    assert_eq!(
        attempts,
        [
            ("second", "unread"),
            ("apart", "read"),
            ("first", "notAsked")
        ]
    );
}

/// A way an earlier build saved becomes the engine it reads for; one that
/// reads for none stays as it was.
#[test]
fn a_saved_way_becomes_its_engine() {
    let saved = json!({"fixture": "second", "kept": "record", "other": "x"});
    let migrated = migrate(&saved, &[&FIXTURE]);
    assert_eq!(
        migrated,
        json!({"fixture": "desktop", "kept": "record", "other": "x"})
    );
    assert_eq!(kept(&migrated, &FIXTURE).as_deref(), Some("desktop"));
    assert_eq!(kept(&json!({"fixture": "smart"}), &FIXTURE), None);
    assert_eq!(
        kept(&json!({"fixture": "first"}), &FIXTURE).as_deref(),
        Some("first")
    );
}

/// Claude, Codex and Antigravity offer the choice, in their brands' order;
/// an earlier saved way maps to its engine where it is all that engine
/// reads by, and Pi's sign-in to none.
#[test]
fn the_three_brands_quota_choices() {
    use crate::brand::Choice::*;
    let by = |id: &str| *crate::ACCOUNTS.iter().find(|one| one.id == id).unwrap();
    assert_eq!(engine_choices(by("claude")), [Smart, Desktop, Cli]);
    assert_eq!(engine_choices(by("codex")), [Smart, Desktop, Cli]);
    assert_eq!(
        engine_choices(by("antigravity")),
        [Smart, Cli, Desktop, Ide]
    );
    let saved = json!({"claude": "desktop", "codex": "pi", "antigravity": "languageServer"});
    let providers = [by("claude"), by("codex"), by("antigravity")];
    assert_eq!(
        migrate(&saved, &providers),
        json!({"claude": "desktop", "codex": "pi", "antigravity": "desktop"})
    );
    // `/usage` is one of two ways of Antigravity's command line: it stays
    // the way it was, so it reads as before (not the status line too).
    let saved = json!({"codex": "cli", "antigravity": "usage"});
    assert_eq!(
        migrate(&saved, &providers),
        json!({"codex": "cli", "antigravity": "usage"})
    );
}
