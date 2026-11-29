use super::*;
use std::fs;

const NOW: i64 = 1_792_600_000_000;

#[test]
fn a_corrupt_journal_is_backed_up_before_a_new_journal_is_written() {
    let world = World::on();
    let directory = world.fixture.root.join("data/messaging");
    let path = directory.join("messages.json");
    fs::create_dir_all(&directory).unwrap();
    let original = b"{truncated journal";
    fs::write(&path, original).unwrap();

    let mut journal = Journal::load(path.clone());
    assert!(journal.messages().next().is_none());
    assert!(!path.exists());
    let backup = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|entry| {
            entry
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("messages.json.corrupt-")
        })
        .expect("a backup of the original bytes");
    journal.save().unwrap();
    assert_eq!(fs::read(&backup).unwrap(), original);
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(path).unwrap()).unwrap(),
        json!({"messages":[]})
    );
}

#[test]
fn an_unreadable_journal_path_is_left_intact_when_backup_is_impossible() {
    let world = World::on();
    let path = world.fixture.root.join("data/messaging/messages.json");
    fs::create_dir_all(&path).unwrap();
    let marker = path.join("unrelated");
    fs::write(&marker, b"keep this").unwrap();

    let mut journal = Journal::load(path.clone());
    assert!(journal.save().is_err());
    assert!(journal.persistence_failed());
    assert!(!journal.needs_save());
    assert_eq!(fs::read(&marker).unwrap(), b"keep this");

    // Even after the obstruction goes away this process never writes there.
    fs::remove_file(marker).unwrap();
    fs::remove_dir(&path).unwrap();
    assert!(journal.save().is_err());
    assert!(!path.exists());
}

#[test]
fn a_send_reports_its_delivery_and_a_journal_failure_then_maintenance_retries() {
    let mut world = World::on();
    let parent = world.fixture.root.join("data/messaging");
    fs::create_dir_all(parent.parent().unwrap()).unwrap();
    fs::write(&parent, b"temporary obstruction").unwrap();

    let first = world.send(("claude", CLAUDE), CODEX, "Read the closed thread");
    assert_eq!(first["delivered"], true);
    let reason = first["reason"].as_str().unwrap();
    assert!(
        reason.contains("Queued until Codex opens the thread"),
        "{reason}"
    );
    assert!(
        reason.contains("journal changes could not be saved"),
        "{reason}"
    );
    assert!(reason.contains("Do not resend"), "{reason}");
    let id = first["id"].as_str().unwrap();

    // Force a pass with no delivery or message changes to write.
    world
        .messaging
        .journal
        .messages_mut()
        .next()
        .unwrap()
        .answered = true;
    assert!(world.messaging.waiting(NOW + 1_000));
    world.maintain(NOW + 1_000);
    assert!(world.messaging.waiting(NOW + 2_000));
    fs::remove_file(&parent).unwrap();
    world.maintain(NOW + 2_000);
    assert!(Journal::load(parent.join("messages.json"))
        .find(id)
        .is_some());
    assert!(!world.messaging.waiting(NOW + 2_000));
    assert_eq!(world.codex.0.lock().unwrap().len(), 1);
}
