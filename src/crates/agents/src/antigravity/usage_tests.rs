use super::*;
use crate::account::fake::FakeHost;
use crate::account::pace::{Every, Pace, ANTIGRAVITY_USAGE};
use crate::Os;

const AGY: &str = "/installed/agy";

fn answering(fraction: f64) -> FakeHost {
    let mut host = FakeHost::new("/u");
    answer(&mut host, fraction);
    host
}

fn answer(host: &mut FakeHost, fraction: f64) {
    let buckets = json!([{"id":"gemini-5h","window":"5h","remaining_fraction":fraction}]);
    host.engine_output.insert(
        "usage".into(),
        vec![
            json!({"status":"SUCCESS","command":{"name":"usage","data":{"groups":[
                {"name":"Gemini Models","buckets":buckets}
            ]}}}),
        ],
    );
}

fn refuse(host: &mut FakeHost) {
    host.engine_output.insert(
        "usage".into(),
        vec![json!({"status":"ERROR","error":"Not eligible."})],
    );
}

fn read_on(
    host: &mut FakeHost,
    occasion: Occasion,
    at: DateTime<Utc>,
) -> Option<Result<Reading, Unread>> {
    host.occasion = occasion;
    read_at(host, Path::new(AGY), at)
}

fn time() -> DateTime<Utc> {
    "2026-12-01T08:00:00Z".parse().unwrap()
}

fn runs(host: &FakeHost) -> usize {
    host.started.borrow().len()
}

fn every_quarter_hour(host: &mut FakeHost) {
    host.paces.insert(
        ANTIGRAVITY_USAGE.into(),
        Pace {
            every: Every::M15,
            spread: false,
        },
    );
}

#[test]
fn windows_quota_retries_never_start_interactive_print_mode() {
    let mut host = FakeHost::new("/u");
    host.os = Os::Windows;
    host.executable_versions.insert(AGY.into(), "1.6.5".into());
    every_quarter_hour(&mut host);
    host.engine_output.insert(
        "usage".into(),
        vec![json!({"status":"ERROR","error":"Sign in to see quota."})],
    );
    for minute in [0, 15, 30, 45] {
        let result = read_on(
            &mut host,
            Occasion::Schedule,
            time() + Duration::minutes(minute),
        );
        let started = host.started.borrow();
        assert_eq!(started.len(), 1 + minute as usize / 15);
        assert_eq!(started.last().unwrap().1, ["usage", "--json"]);
        assert!(result
            .unwrap()
            .err()
            .unwrap()
            .reason()
            .ends_with("Sign in to see quota."));
    }
    // A manual retry on a supported CLI must be noninteractive too.
    read_on(&mut host, Occasion::Asked, time() + Duration::minutes(46));
    assert_eq!(runs(&host), 5);
    assert!(host
        .started
        .borrow()
        .iter()
        .all(|run| run.1 == ["usage", "--json"]));
}

#[test]
fn legacy_print_is_manual_only_and_an_upgrade_reenables_the_saved_schedule() {
    let mut host = answering(0.75);
    host.os = Os::Windows;
    every_quarter_hour(&mut host);
    host.executable_versions.insert(AGY.into(), "1.5.21".into());
    let legacy = host.engine_output.remove("usage").unwrap();
    host.engine_output.insert("-p".into(), legacy);
    assert!(read_on(&mut host, Occasion::Schedule, time()).is_none());
    assert_eq!(runs(&host), 0);
    let original = read_on(&mut host, Occasion::Asked, time())
        .unwrap()
        .unwrap();
    assert_eq!(
        host.started.borrow()[0].1,
        ["-p", "/usage", "--output-format", "json"]
    );
    let before = host.own.borrow()[FILE].clone();
    let due = time() + Duration::minutes(15);
    let cached = read_on(&mut host, Occasion::Schedule, due)
        .unwrap()
        .unwrap();
    assert_eq!(cached.quotas, original.quotas);
    assert_eq!(host.own.borrow()[FILE], before);
    assert_eq!(runs(&host), 1);
    host.executable_versions.insert(AGY.into(), "1.5.22".into());
    answer(&mut host, 0.5);
    let new = read_on(&mut host, Occasion::Schedule, due)
        .unwrap()
        .unwrap();
    assert_eq!(host.started.borrow()[1].1, ["usage", "--json"]);
    assert_eq!(new.quotas[0]["usedPercent"], 50.0);
}

#[test]
fn it_runs_only_when_asked() {
    let mut host = answering(0.75);
    assert!(read_on(&mut host, Occasion::Schedule, time()).is_none());
    assert_eq!(runs(&host), 0);
    for _ in 0..2 {
        read_on(&mut host, Occasion::Asked, time());
    }
    assert_eq!(runs(&host), 2);
    // Nor for one too old to show.
    let later = time() + Duration::days(31);
    assert!(read_on(&mut host, Occasion::Schedule, later).is_none());
    assert_eq!(runs(&host), 2);
}

#[test]
fn between_runs_the_last_reading_keeps_its_own_time() {
    let mut host = answering(0.75);
    read_on(&mut host, Occasion::Asked, time());
    answer(&mut host, 0.5);
    for hours in [3, 9] {
        let later = time() + Duration::hours(hours);
        let reading = read_on(&mut host, Occasion::Schedule, later)
            .unwrap()
            .unwrap();
        let account = reading.account.unwrap();
        assert_eq!(account["checkedAt"], "2026-12-01T08:00:00+00:00");
        assert_eq!(account["identity"], "local-home");
        let quota = &reading.quotas[0];
        assert_eq!(quota["usedPercent"], 25.0);
        assert_eq!(quota["observedAt"], "2026-12-01T08:00:00+00:00");
        // What makes the app age them by that time.
        let reported = crate::antigravity::account::PROVIDER.reported.unwrap();
        assert_eq!(quota["source"], reported.source);
        assert_eq!(account["source"], reported.source);
    }
    let asked = time() + Duration::hours(4);
    let reading = read_on(&mut host, Occasion::Asked, asked).unwrap().unwrap();
    assert_eq!(reading.quotas[0]["usedPercent"], 50.0);
    assert_eq!(reading.quotas[0]["observedAt"], "2026-12-01T12:00:00+00:00");
}

#[test]
fn a_failed_run_waits_to_be_asked_again_and_keeps_the_last_reading() {
    let mut host = FakeHost::new("/u");
    refuse(&mut host);
    // Its reason stays, which the next scheduled reading would otherwise clear.
    for occasion in [Occasion::Asked, Occasion::Schedule] {
        let failed = read_on(&mut host, occasion, time()).unwrap();
        assert!(failed.err().unwrap().reason().ends_with("Not eligible."));
    }
    assert_eq!(runs(&host), 1);

    answer(&mut host, 0.75);
    let reading = read_on(&mut host, Occasion::Asked, time()).unwrap();
    assert_eq!(reading.unwrap().failure, None);
    refuse(&mut host);
    let later = time() + Duration::hours(1);
    for occasion in [Occasion::Asked, Occasion::Schedule] {
        let reading = read_on(&mut host, occasion, later).unwrap().unwrap();
        assert_eq!(reading.quotas[0]["observedAt"], "2026-12-01T08:00:00+00:00");
        assert!(reading.failure.is_some(), "{occasion:?}");
    }
    assert_eq!(runs(&host), 3);
}

#[test]
fn a_damaged_file_is_no_reading() {
    for text in [
        "",
        "[]",
        r#"{"at":"yesterday"}"#,
        r#"{"at":"2026-12-01T08:00:00Z","quotas":[1],"account":{}}"#,
    ] {
        let mut host = answering(0.75);
        host.own.borrow_mut().insert(FILE.into(), text.into());
        let scheduled = read_on(&mut host, Occasion::Schedule, time());
        assert!(scheduled.is_none(), "{text}");
        assert!(read_on(&mut host, Occasion::Asked, time()).unwrap().is_ok());
    }
}

#[test]
fn with_a_step_of_its_own_it_runs_on_schedule_at_that_step() {
    let mut host = answering(0.75);
    every_quarter_hour(&mut host);
    // Never run: it runs at once.
    assert!(read_on(&mut host, Occasion::Schedule, time()).is_some());
    assert_eq!(runs(&host), 1);
    // Within the step it keeps the last reading.
    read_on(
        &mut host,
        Occasion::Schedule,
        time() + Duration::minutes(13),
    );
    assert_eq!(runs(&host), 1);
    read_on(
        &mut host,
        Occasion::Schedule,
        time() + Duration::minutes(15),
    );
    assert_eq!(runs(&host), 2);
    // A failed run waits its step as one that read.
    refuse(&mut host);
    read_on(
        &mut host,
        Occasion::Schedule,
        time() + Duration::minutes(30),
    );
    assert_eq!(runs(&host), 3);
    read_on(
        &mut host,
        Occasion::Schedule,
        time() + Duration::minutes(31),
    );
    assert_eq!(runs(&host), 3);
}
