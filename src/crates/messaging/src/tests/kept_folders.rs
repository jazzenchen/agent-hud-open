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
