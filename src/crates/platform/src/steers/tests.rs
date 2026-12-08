use super::*;
use crate::hooks::rewake::Process;

/// `ms` after a moment fixed for the whole test run.
pub(crate) fn at(ms: u64) -> SystemTime {
    static BASE: std::sync::OnceLock<SystemTime> = std::sync::OnceLock::new();
    *BASE.get_or_init(SystemTime::now) + std::time::Duration::from_millis(ms)
}

fn me() -> Process {
    Process::of(std::process::id() as i32)
}
fn gone() -> Process {
    Process {
        pid: i32::MAX - 7,
        started: Some(1),
    }
}

#[test]
fn a_message_is_left_only_for_a_turn_whose_hooks_and_client_run() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    assert_eq!(steers.leave("s1", "m-1", "words", at(1)).unwrap(), None);
    assert!(steers.begin("s1", "t1", (gone(), me()), 1));
    assert_eq!(steers.in_progress("s1"), None, "its client quit");
    assert!(steers.begin("s1", "t1", (me(), me()), 1));
    assert_eq!(
        steers
            .leave("s1", "m-1", "words", at(1))
            .unwrap()
            .as_deref(),
        Some("t1")
    );
    assert_eq!(
        steers.state("s1", "m-1", std::time::SystemTime::now()),
        Steered::Waiting
    );
    assert!(steers.leave("s1", "../m", "words", at(1)).is_err());
    assert_eq!(steers.leave("../s", "m-1", "words", at(1)).unwrap(), None);
}

#[test]
fn each_message_is_told_once_read_once_and_reminded_once_at_the_end() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    steers.begin("s1", "t1", (me(), me()), 1);
    steers.leave("s1", "m-b", "second", at(2)).unwrap();
    steers.leave("s1", "m-a", "first", at(1)).unwrap();
    assert_eq!(steers.tell("s1", "t1"), ["m-a", "m-b"]);
    assert!(steers.tell("s1", "t1").is_empty());
    assert_eq!(steers.tell_at_end("s1", "t1"), ["m-a", "m-b"]);
    assert!(steers.tell_at_end("s1", "t1").is_empty());
    let read = steers.read("s1", Some("t1"), None);
    assert_eq!(
        read.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
        ["first", "second"]
    );
    assert!(steers.read("s1", Some("t1"), None).is_empty());
    assert_eq!(
        steers.state("s1", "m-a", std::time::SystemTime::now()),
        Steered::Read("t1".into())
    );
    // Told and read before the turn ends: nothing to carry it on for.
    steers.leave("s1", "m-c", "third", at(3)).unwrap();
    steers.read("s1", None, None);
    assert!(steers.tell_at_end("s1", "t1").is_empty());
}

#[test]
fn a_message_never_reaches_a_later_turn() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    steers.begin("s1", "t1", (me(), me()), 1);
    steers.leave("s1", "m-1", "words", at(1)).unwrap();
    // The caller says it is in another turn.
    assert!(steers.read("s1", Some("t2"), None).is_empty());
    steers.end("s1", "other", false, 1);
    assert_eq!(
        steers.state("s1", "m-1", std::time::SystemTime::now()),
        Steered::Waiting
    );
    steers.end("s1", "t1", false, 1);
    assert_eq!(
        steers.state("s1", "m-1", std::time::SystemTime::now()),
        Steered::Missed
    );
    assert_eq!(steers.leave("s1", "m-2", "words", at(2)).unwrap(), None);
    steers.begin("s1", "t2", (me(), me()), 1);
    assert!(steers.tell("s1", "t2").is_empty());
    assert!(steers.read("s1", Some("t2"), None).is_empty());
    assert_eq!(
        steers.state("s1", "m-1", std::time::SystemTime::now()),
        Steered::Missed
    );
}

#[test]
fn a_turn_begins_again_only_for_a_hook_started_after_it_ended() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    let at = |started| Process { started, ..me() };
    let began = |hook, now| steers.begin("s1", "t1", (me(), hook), now);
    assert!(began(at(Some(10)), 10_000));
    steers.end("s1", "t1", false, 12_500);
    // The read's own tool call started this one; the turn was over first.
    assert!(!began(at(Some(12)), 13_900));
    assert_eq!(steers.in_progress("s1"), None);
    // Someone else's stop hook carried the turn on.
    assert!(began(at(Some(13)), 14_000));
    assert_eq!(steers.in_progress("s1").as_deref(), Some("t1"));
    steers.end("s1", "t1", false, 20_000);
    assert!(!began(at(None), 24_000));
    assert!(began(at(None), 25_000));
    // Stopped by the user: never again.
    steers.end("s1", "t1", true, 30_000);
    assert!(!began(at(Some(40)), 40_000));
    assert!(steers.begin("s1", "t2", (me(), me()), 1));
}

#[test]
fn after_a_compaction_what_the_turn_was_told_and_read_is_there_again() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    steers.begin("s1", "t1", (me(), me()), 1);
    steers.leave("s1", "m-1", "words", at(1)).unwrap();
    steers.tell("s1", "t1");
    steers.read("s1", Some("t1"), None);
    assert_eq!(steers.tell_again("s1"), ["m-1"]);
    assert_eq!(steers.read("s1", Some("t1"), None).len(), 1);
    assert!(steers.read("s1", Some("t1"), None).is_empty());
    assert_eq!(
        steers.state("s1", "m-1", std::time::SystemTime::now()),
        Steered::Read("t1".into())
    );
    steers.end("s1", "t1", false, 1);
    assert!(steers.tell_again("s1").is_empty());
}

#[test]
fn a_message_unread_when_its_time_ends_is_missed() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    steers.begin("s1", "t1", (me(), me()), 1);
    steers.leave("s1", "m-1", "words", at(0)).unwrap();
    steers.tell("s1", "t1");
    let lifetime = crate::claude_plugin::PROMPT_LIFETIME.as_millis() as u64;
    assert_eq!(
        steers.state("s1", "m-1", at(lifetime - 1)),
        Steered::Waiting
    );
    assert_eq!(steers.state("s1", "m-1", at(lifetime)), Steered::Missed);
    assert!(steers.read("s1", Some("t1"), None).is_empty());
}

#[test]
fn a_withdrawn_message_is_never_told_or_read() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    steers.begin("s1", "t1", (me(), me()), 1);
    steers.leave("s1", "m-1", "words", at(0)).unwrap();
    // Settled at once: no other claimer would confirm it.
    assert_eq!(steers.cancel("s1", "m-1").unwrap(), Steered::Withdrawn);
    assert!(steers.tell("s1", "t1").is_empty());
    assert!(steers.read("s1", Some("t1"), None).is_empty());
    assert_eq!(steers.state("s1", "m-1", at(1)), Steered::Withdrawn);
    // Read first: it cannot be withdrawn any more.
    steers.leave("s1", "m-2", "more", at(2)).unwrap();
    assert_eq!(steers.read("s1", Some("t1"), None).len(), 1);
    assert_eq!(
        steers.cancel("s1", "m-2").unwrap(),
        Steered::Read("t1".into())
    );
    assert_eq!(steers.state("s1", "m-2", at(3)), Steered::Read("t1".into()));
}

#[test]
fn a_message_waits_in_the_shared_prompts_folder() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    steers.begin("s1", "t1", (me(), me()), 1);
    steers.leave("s1", "m-1", "words", at(0)).unwrap();
    let channel = ClaudeChannel::new(data.path().join("data/hook-channel"));
    assert_eq!(
        channel.state("codex--s1", "m-1", at(1)).unwrap().unwrap().0,
        PromptState::Waiting
    );
    steers.read("s1", Some("t1"), None);
    assert_eq!(
        channel.state("codex--s1", "m-1", at(1)).unwrap().unwrap().0,
        PromptState::Started
    );
    // A taken steer stays for a compaction past the folder's minute and its
    // hour, with its markers, and goes after a day.
    channel.sweep(at(2 * 3_600_000));
    assert!(channel.state("codex--s1", "m-1", at(1)).unwrap().is_some());
    let claim = data
        .path()
        .join("data/hook-channel/prompts/codex--s1/m-1.claim");
    assert!(claim.exists());
    channel.sweep(at(25 * 3_600_000));
    assert!(channel.state("codex--s1", "m-1", at(1)).unwrap().is_none());
    assert!(!data.path().join("data/steers").exists());
}

#[test]
fn a_turn_that_reads_as_its_message_expires_either_has_it_or_does_not() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    steers.begin("s1", "t1", (me(), me()), 1);
    steers.leave("s1", "m-1", "words", at(0)).unwrap();
    // The turn ends while it reads: whoever makes the claim first wins.
    std::fs::File::create(
        data.path()
            .join("data/hook-channel/prompts/codex--s1/m-1.claim"),
    )
    .unwrap();
    steers.end("s1", "t1", false, 2);
    assert_eq!(steers.state("s1", "m-1", at(2)), Steered::Waiting);
    let file = data
        .path()
        .join("data/hook-channel/prompts/codex--s1/m-1.json");
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert!(value.get("expiredAt").is_none(), "{value}");
    // With no claim, the end writes it expired, and no read takes it then.
    steers.begin("s1", "t2", (me(), me()), 1);
    steers.leave("s1", "m-3", "more", at(3)).unwrap();
    steers.end("s1", "t2", false, 4);
    assert_eq!(steers.state("s1", "m-3", at(4)), Steered::Missed);
    assert!(data
        .path()
        .join("data/hook-channel/prompts/codex--s1/m-3.claim")
        .exists());
}

/// Turn ids as Codex makes them: version 7 UUIDs, the earlier sorting first.
const T1: &str = "01a22b00-0000-7000-8000-000000000001";
const T2: &str = "01a22b00-0000-7000-8000-000000000002";

#[test]
fn a_late_hook_of_an_earlier_turn_never_replaces_the_one_in_progress() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    assert!(steers.begin("s1", T1, (me(), me()), 1));
    assert!(steers.begin("s1", T2, (me(), me()), 2));
    steers.leave("s1", "m-1", "words", at(0)).unwrap();
    // t1's PreToolUse hook starts after t2 began.
    assert!(!steers.begin("s1", T1, (me(), me()), 3));
    assert_eq!(steers.in_progress("s1").as_deref(), Some(T2));
    assert_eq!(steers.state("s1", "m-1", at(1)), Steered::Waiting);
    // And its end, or its interrupt, leaves t2 running.
    steers.end("s1", T1, true, 4);
    assert_eq!(steers.in_progress("s1").as_deref(), Some(T2));
    assert_eq!(steers.read("s1", Some(T2), None).len(), 1);
}

#[test]
fn an_end_that_read_the_record_first_never_writes_over_a_turn_begun_meanwhile() {
    let data = tempfile::tempdir().unwrap();
    let steers = std::sync::Arc::new(Steers::new(&data.path().join("data")));
    steers.turn_on(1);
    assert!(steers.begin("s1", T1, (me(), me()), 1));
    let (read_it, go_on) = (std::sync::mpsc::channel(), std::sync::mpsc::channel());
    let ending = std::thread::spawn({
        let steers = steers.clone();
        let (read_it, go_on) = (read_it.0, go_on.1);
        move || {
            // t1's end: it has read the record and has not written yet.
            steers.update_turn("s1", |known| {
                read_it.send(()).unwrap();
                go_on.recv().unwrap();
                let mut known = known.unwrap();
                known.ended = Some(5);
                (Some(known), ())
            });
        }
    });
    read_it.1.recv().unwrap();
    // t2 begins meanwhile: it waits for the end to finish, then takes over.
    let beginning = std::thread::spawn({
        let steers = steers.clone();
        move || steers.begin("s1", T2, (me(), me()), 6)
    });
    std::thread::sleep(std::time::Duration::from_millis(100));
    go_on.0.send(()).unwrap();
    ending.join().unwrap();
    assert!(beginning.join().unwrap());
    let turn = steers.turn("s1").unwrap();
    assert_eq!((turn.id.as_str(), turn.ended), (T2, None));
}

/// A message left with words to queue: the one call that ends it unread
/// gets them, so they are queued once; a later call, or one whose turn read
/// it or that was withdrawn, gets none.
#[test]
fn only_the_call_that_ends_a_message_unread_gets_its_words_to_queue() {
    let data = tempfile::tempdir().unwrap();
    let steers = Steers::new(&data.path().join("data"));
    steers.turn_on(1);
    steers.begin("s1", "t1", (me(), me()), 1);
    let leave = |id| {
        steers
            .leave_queueing("s1", id, "words", Some("queued words"), at(0))
            .unwrap()
    };
    leave("m-read");
    assert_eq!(steers.read("s1", Some("t1"), None).len(), 1);
    leave("m-withdrawn");
    steers.cancel("s1", "m-withdrawn").unwrap();
    leave("m-unread");
    assert_eq!(steers.state("s1", "m-unread", at(1)), Steered::Waiting);
    // The turn ends: the next one began.
    steers.begin("s1", "t2", (me(), me()), 2);
    assert_eq!(
        steers.state("s1", "m-unread", at(3)),
        Steered::Unread("queued words".into())
    );
    assert_eq!(steers.state("s1", "m-unread", at(4)), Steered::Missed);
    assert_eq!(
        steers.state("s1", "m-read", at(4)),
        Steered::Read("t1".into())
    );
    assert_eq!(steers.state("s1", "m-withdrawn", at(4)), Steered::Withdrawn);
    // One left with no words to queue is missed as before.
    steers.leave("s1", "m-plain", "words", at(5)).unwrap();
    steers.begin("s1", "t3", (me(), me()), 6);
    assert_eq!(steers.state("s1", "m-plain", at(7)), Steered::Missed);
}
