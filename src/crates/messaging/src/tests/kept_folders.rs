//! Folders the person keeps for starts (Settings, `agentStartFolders`):
//! offered to `start_session` beside the clients' own.
use super::*;

#[test]
fn start_session_starts_in_a_folder_the_person_keeps() {
    let mut world = World::new(Preferences {
        enabled: true,
        start_folders: vec!["~/kept".into()],
        ..every_message_asks()
    });
    for folder in ["kept", "elsewhere"] {
        std::fs::create_dir_all(world.fixture.home().join(folder)).unwrap();
    }
    let list = world.call(Some(("claude", CLAUDE)), "list_sessions", json!({}));
    assert_eq!(
        list["startFolders"]["claude"]["folders"],
        json!(["~/project", "~/kept"]),
        "{list}"
    );
    // A folder nobody kept is refused as before, though it is there.
    let refused = world.call(
        Some(("claude", CLAUDE)),
        "start_session",
        json!({"client":"claude","folder":"~/elsewhere","text":"Look around"}),
    );
    assert_eq!(refused["state"], "refused", "{refused}");
    assert!(world.fixture.fake.calls.lock().unwrap().is_empty());
    let started = world.call(
        Some(("claude", CLAUDE)),
        "start_session",
        json!({"client":"claude","folder":"~/kept","text":"Look around"}),
    );
    assert_eq!(started["state"], "started", "{started}");
}

#[test]
fn a_kept_folder_is_not_offered_once_the_person_drops_it() {
    let mut world = World::on();
    std::fs::create_dir_all(world.fixture.home().join("kept")).unwrap();
    let list = world.call(Some(("claude", CLAUDE)), "list_sessions", json!({}));
    assert_eq!(
        list["startFolders"]["claude"]["folders"],
        json!(["~/project"]),
        "{list}"
    );
    let refused = world.call(
        Some(("claude", CLAUDE)),
        "start_session",
        json!({"client":"claude","folder":"~/kept","text":"Look around"}),
    );
    assert_eq!(refused["state"], "refused", "{refused}");
}

/// A kept folder Claude Code has not trusted is refused with that reason,
/// not as a folder the client never worked in.
#[test]
fn a_kept_folder_claude_code_has_not_trusted_is_refused_as_untrusted() {
    let mut world = World::on();
    // The fixture's Claude Code trusts the home folder only.
    let outside = world.fixture.root.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    let outside = outside.to_string_lossy().into_owned();
    world.snapshot["settings"]["agentStartFolders"] = json!([outside, "~/gone"]);
    for (folder, says) in [
        (outside.as_str(), "Claude Code hasn't trusted it yet"),
        ("~/gone", "it no longer exists"),
    ] {
        let refused = world.call(
            Some(("claude", CLAUDE)),
            "start_session",
            json!({"client":"claude","folder":folder,"text":"Look around"}),
        );
        assert_eq!(refused["state"], "refused", "{refused}");
        let reason = refused["reason"].as_str().unwrap();
        assert!(reason.contains(says), "{reason}");
        assert!(
            reason.contains("~/project"),
            "the folders it may choose: {reason}"
        );
        assert!(
            !reason.contains("not a folder this client works in"),
            "{reason}"
        );
    }
    assert!(world.fixture.fake.calls.lock().unwrap().is_empty());
}
