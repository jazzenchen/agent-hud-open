//! What becomes of a journal's file that holds no journal, or cannot be read.
use super::*;

/// A folder with a journal of one message, the file's path and the message.
fn one_message() -> (World, PathBuf, Message) {
    let mut world = World::on();
    world.send(("codex", CODEX), CLAUDE, "Look at the login");
    let message = world.newest().unwrap();
    let path = world.fixture.root.join("data/messaging/messages.json");
    (world, path, message)
}
fn another(message: &Message) -> Message {
    Message {
        id: "m-another".into(),
        ..message.clone()
    }
}
fn ids(journal: &Journal) -> Vec<&str> {
    journal.messages().map(|message| &*message.id).collect()
}
/// What the files set aside beside `path` hold, oldest first.
fn set_aside(path: &Path) -> Vec<String> {
    let mut files = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|file| file.unwrap().path())
        .filter(|file| file.to_string_lossy().contains("messages.json.corrupt-"))
        .collect::<Vec<_>>();
    files.sort();
    let read = |file| std::fs::read_to_string(file).unwrap();
    files.into_iter().map(read).collect()
}

#[test]
fn a_damaged_journal_is_set_aside_and_a_new_one_begins() {
    let (_world, path, message) = one_message();
    let whole = std::fs::read_to_string(&path).unwrap();
    let damaged = &whole[..whole.len() / 2];
    std::fs::write(&path, damaged).unwrap();

    let mut journal = Journal::load(path.clone());
    assert!(ids(&journal).is_empty());
    assert!(!path.exists());
    journal.add(another(&message), "Again");
    assert_eq!(set_aside(&path), [damaged]);
    assert_eq!(ids(&Journal::load(path.clone())), ["m-another"]);
    assert_eq!(set_aside(&path).len(), 1, "a whole journal stays");
}

#[test]
fn only_the_newest_damaged_journals_are_kept() {
    let (_world, path, _) = one_message();
    for damaged in ["1", "2", "3", "4", "5"] {
        std::fs::write(&path, damaged).unwrap();
        Journal::load(path.clone());
    }
    assert_eq!(set_aside(&path), ["3", "4", "5"]);
}

/// As when the clock was set back, or several come within one millisecond.
#[test]
fn a_damaged_journal_is_the_newest_whatever_the_clock_says() {
    let (_world, path, _) = one_message();
    for (later, damaged) in [(1, "1"), (2, "2"), (3, "3")] {
        let at = 99_999_999_999_990_u64 + later;
        let earlier = path.with_file_name(format!("messages.json.corrupt-{at}"));
        std::fs::write(earlier, damaged).unwrap();
    }
    std::fs::write(&path, "4").unwrap();
    Journal::load(path.clone());
    assert_eq!(set_aside(&path), ["2", "3", "4"]);
}

#[test]
fn a_journal_that_cannot_be_read_now_is_left_alone_and_joined_later() {
    let (_world, path, message) = one_message();
    // A folder in its place fails to read as a file another program holds
    // does, on every system.
    let elsewhere = path.with_file_name("elsewhere.json");
    std::fs::rename(&path, &elsewhere).unwrap();
    std::fs::create_dir(&path).unwrap();

    let mut journal = Journal::load(path.clone());
    journal.add(another(&message), "Again");
    assert_eq!(ids(&journal), ["m-another"], "kept in memory");
    assert!(path.is_dir() && set_aside(&path).is_empty());

    std::fs::remove_dir(&path).unwrap();
    std::fs::rename(&elsewhere, &path).unwrap();
    journal.save();
    let both = [&*message.id, "m-another"];
    assert_eq!(ids(&journal), both);
    assert_eq!(ids(&Journal::load(path)), both);
}

#[test]
fn a_product_is_told_of_a_message_whose_journal_cannot_be_saved() {
    struct Told(Mutex<Vec<String>>);
    impl crate::exchanges::Exchanges for Told {
        fn changed(&self, exchange: &crate::exchanges::Exchange, _: Option<&str>) {
            self.0.lock().unwrap().push(exchange.id.clone());
        }
    }
    let (_world, path, message) = one_message();
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let told = Arc::new(Told(Mutex::default()));
    let mut journal = Journal::load(path);
    journal.keep(crate::exchanges::Teller::new(told.clone()));
    journal.add(another(&message), "Again");
    assert_eq!(*told.0.lock().unwrap(), ["m-another"]);
}
