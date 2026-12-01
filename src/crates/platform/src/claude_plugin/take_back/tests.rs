use super::*;

const LATER: Duration = Duration::from_secs(6);

fn channel(temp: &tempfile::TempDir) -> ClaudeChannel {
    ClaudeChannel::new(temp.path().join("channel"))
}

fn file(channel: &ClaudeChannel, id: &str) -> Value {
    serde_json::from_slice(&fs::read(channel.prompt("s1", id).unwrap()).unwrap()).unwrap()
}

fn write(channel: &ClaudeChannel, id: &str, value: Value) {
    write_json(&channel.prompt("s1", id).unwrap(), &value).unwrap();
}

#[test]
fn a_hooks_message_is_taken_back_at_once_and_never_handed_over() {
    let temp = tempfile::tempdir().unwrap();
    let channel = channel(&temp);
    let now = SystemTime::now();
    channel.leave("s1", "a", "Secret", false, now).unwrap();
    // A withdrawal asked for before does not get in the way.
    channel.cancel("s1", "a").unwrap();
    let back = || channel.take_back("s1", "a", true, now);
    assert_eq!(back(), Ok(TakenBack::Yes));
    assert_eq!(back(), Ok(TakenBack::Yes), "and stays so");
    assert_eq!(channel.take_next("s1", now), Ok(None));
    assert_eq!(channel.claim("s1", "a", now), Ok(None));
    let state = channel.state("s1", "a", now).unwrap().unwrap().0;
    assert_eq!(state, PromptState::Cancelled);
    assert!(file(&channel, "a").get("text").is_none(), "words are gone");
}

#[test]
fn a_hook_that_took_the_message_keeps_it() {
    let temp = tempfile::tempdir().unwrap();
    let channel = channel(&temp);
    let now = SystemTime::now();
    channel.leave("s1", "a", "Hello", false, now).unwrap();
    channel.take_next("s1", now).unwrap().unwrap();
    assert_eq!(channel.take_back("s1", "a", true, now), Ok(TakenBack::No));
}

/// Two hooks look at once as the words expire: one claims them, and the
/// other writes its `expiredAt` over the first one's `takenAt`.
#[test]
fn an_expiry_written_over_a_hooks_mark_proves_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let channel = channel(&temp);
    let now = SystemTime::now();
    for mark in ["expiredAt", "cancelledAt"] {
        channel.leave("s1", mark, "Hello", false, now).unwrap();
        let mut before = file(&channel, mark);
        channel.take_next("s1", now).unwrap().unwrap();
        before[mark] = millis(now).into();
        write(&channel, mark, before);
        let back = |at| channel.take_back("s1", mark, true, at);
        assert_eq!(back(now), Ok(TakenBack::NotYet), "{mark}");
        assert_eq!(back(now + LATER), Ok(TakenBack::Unknown), "{mark}");
    }
}

/// The app stopped between creating its claim and writing the file.
#[test]
fn a_take_back_that_stopped_halfway_is_finished() {
    let temp = tempfile::tempdir().unwrap();
    let channel = channel(&temp);
    let now = SystemTime::now();
    channel.leave("s1", "a", "Hello", false, now).unwrap();
    assert!(claim_back(&channel.prompt("s1", "a").unwrap()).unwrap());
    assert_eq!(channel.take_next("s1", now), Ok(None));
    assert_eq!(channel.take_back("s1", "a", true, now), Ok(TakenBack::Yes));
}

#[test]
fn a_plugins_message_is_taken_back_once_its_withdrawal_has_stood() {
    let temp = tempfile::tempdir().unwrap();
    let channel = channel(&temp);
    let now = SystemTime::now();
    let back = |id: &str, at| channel.take_back("s1", id, false, at);

    channel.leave("s1", "quiet", "Hello", false, now).unwrap();
    assert_eq!(back("quiet", now), Ok(TakenBack::NotYet));
    assert!(channel.cancel_path("s1", "quiet").unwrap().exists());
    assert_eq!(back("quiet", now + LATER), Ok(TakenBack::Yes));
    assert!(file(&channel, "quiet").get("text").is_none());

    // The plugin looked just before the withdrawal, and took it after.
    channel.leave("s1", "crossed", "Hello", false, now).unwrap();
    assert_eq!(back("crossed", now), Ok(TakenBack::NotYet));
    write(&channel, "crossed", serde_json::json!({"takenAt": 1}));
    assert_eq!(back("crossed", now + LATER), Ok(TakenBack::No));

    // Claude Code's saw it after all, before it submitted anything.
    write(
        &channel,
        "crossed",
        serde_json::json!({"takenAt": 1, "cancelledAt": 2}),
    );
    assert_eq!(back("crossed", now), Ok(TakenBack::Yes));

    // The plugin answered: no need to wait.
    for mark in ["cancelledAt", "expiredAt"] {
        channel.leave("s1", mark, "Hello", false, now).unwrap();
        write(&channel, mark, serde_json::json!({mark: 1}));
        assert_eq!(back(mark, now), Ok(TakenBack::Yes), "{mark}");
    }

    write(
        &channel,
        "refused",
        serde_json::json!({"takenAt": 1, "refused": "busy"}),
    );
    assert_eq!(back("refused", now), Ok(TakenBack::Refused("busy".into())));
}

#[test]
fn a_message_whose_file_is_gone_may_have_been_taken() {
    let temp = tempfile::tempdir().unwrap();
    let channel = channel(&temp);
    for claims in [true, false] {
        assert_eq!(
            channel.take_back("s1", "gone", claims, SystemTime::now()),
            Ok(TakenBack::Unknown)
        );
    }
}

/// A sweep meets the files in any order. A hook's claim swept before its
/// message would read as words nothing took, and they would go in twice.
#[test]
fn a_claim_or_a_withdrawal_stays_as_long_as_its_message() {
    let temp = tempfile::tempdir().unwrap();
    let channel = channel(&temp);
    let now = SystemTime::now();
    channel.leave("s1", "a", "Hello", false, now).unwrap();
    let path = channel.prompt("s1", "a").unwrap();
    let beside = ["claim", "cancel"].map(|kind| path.with_extension(kind));
    for file in &beside {
        let file = crate::os::private_file(file, true).unwrap();
        file.set_modified(now - 2 * PROMPT_LIFETIME).unwrap();
    }
    channel.sweep(now);
    assert!(beside.iter().all(|file| file.exists()));
    assert_eq!(
        channel.take_back("s1", "a", true, now),
        Ok(TakenBack::Unknown)
    );
    // They go once it has.
    fs::remove_file(&path).unwrap();
    channel.sweep(now);
    assert!(!beside.iter().any(|file| file.exists()));
}

/// The app was closed while the words expired: its first sweep keeps the
/// proof that nothing took them, without the words.
#[test]
fn the_sweep_keeps_the_proof_that_nothing_took_expired_words() {
    let temp = tempfile::tempdir().unwrap();
    let channel = channel(&temp);
    let now = SystemTime::now();
    for id in ["untaken", "taken", "claimed"] {
        channel.leave("s1", id, "Secret", false, now).unwrap();
    }
    write(&channel, "taken", serde_json::json!({"takenAt": 1}));
    // Claimed by a hook that stopped before it wrote anything.
    let claim = channel.prompt("s1", "claimed").unwrap();
    crate::os::private_file(&claim.with_extension("claim"), true).unwrap();

    let expired = now + PROMPT_LIFETIME + LATER;
    channel.sweep(expired);
    assert!(file(&channel, "untaken").get("text").is_none());
    let state = channel.state("s1", "untaken", expired).unwrap().unwrap().0;
    assert_eq!(state, PromptState::Expired);
    for (id, back) in [
        ("untaken", TakenBack::Yes),
        ("taken", TakenBack::Unknown),
        ("claimed", TakenBack::Unknown),
    ] {
        for claims in [true, false] {
            let found = channel.take_back("s1", id, claims, expired);
            assert_eq!(found, Ok(back.clone()), "{id}");
        }
    }
    // Nor does it stay for ever.
    channel.sweep(now + UNTAKEN_LIFETIME - LATER);
    assert!(channel.prompt("s1", "untaken").unwrap().exists());
    channel.sweep(now + UNTAKEN_LIFETIME + LATER);
    assert!(!channel.prompt("s1", "untaken").unwrap().exists());
}
