//! Archiving in the Claude app, with the plugin's side played here: what it
//! writes back are the app's own words (19.9903.1).
use super::*;
use crate::delivery::driver::{Cannot, SessionDriver as _};
use crate::delivery::fixtures::StartFixture;
use crate::delivery::Provider;
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::Mutex};

const OPEN: &str = "11111111-0000-4000-8000-000000000001";
const SIDE: &str = "11111111-0000-4000-8000-000000000002";
const OLD: &str = "11111111-0000-4000-8000-000000000003";
const LOCAL: &str = "local_22222222-0000-4000-8000-000000000001";

struct App {
    channel: PathBuf,
    driver: SessionDriver,
    _fixture: StartFixture,
}

/// The driver over a channel folder, with the plugin installed.
fn app() -> App {
    let fixture = StartFixture::new();
    let channel = fixture.root.join("claude-channel");
    for folder in ["sessions", "prompts", "archives"] {
        // Its files are written only into a folder of the user's own, which
        // one made plainly is not where an administrator runs the tests.
        crate::os::private_directory(&channel.join(folder)).unwrap();
    }
    let plugins = fixture.home().join(".claude/plugins");
    fs::create_dir_all(&plugins).unwrap(); // plain directory
    let installed = json!({"plugins":{"agent-hud@agent-hud":[{"scope":"user"}]}});
    fs::write(
        plugins.join("installed_plugins.json"),
        installed.to_string(),
    )
    .unwrap();
    let driver = SessionDriver::new(
        fixture.config(),
        fixture.receipts(),
        fixture.fake.clone(),
        plugin::ClaudeChannel::new(channel.clone()),
        Default::default(),
        Default::default(),
    );
    App {
        channel,
        driver,
        _fixture: fixture,
    }
}

impl App {
    /// A session checks in, with what its plugin can.
    fn checks_in(&self, session: &str, archives: bool) {
        let check_in = json!({"at":1,"channelVersion":2,"archives":archives});
        let file = self
            .channel
            .join("sessions")
            .join(format!("{session}.json"));
        plugin::write_json(&file, &check_in).unwrap();
    }

    /// The plugin in `session` answers each request once as `answer` says;
    /// the requests it got come back at the end.
    fn plugin(
        &self,
        session: &str,
        answer: impl Fn(&Value) -> Value + Send + 'static,
    ) -> std::sync::Arc<Mutex<Vec<Value>>> {
        self.checks_in(session, true);
        let channel = self.channel.clone();
        let folder = channel.join("archives").join(session);
        let got = std::sync::Arc::new(Mutex::new(Vec::new()));
        let heard = got.clone();
        std::thread::spawn(move || {
            // As long as the test runs: a slow disk may keep it for long.
            while channel.exists() {
                for file in fs::read_dir(&folder).into_iter().flatten().flatten() {
                    let path = file.path();
                    if path.extension().is_none_or(|kind| kind != "json") {
                        continue;
                    }
                    let request = fs::read(&path)
                        .ok()
                        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                    let Some(request) = request.filter(|one| one["session"].is_string()) else {
                        continue;
                    };
                    let _ = plugin::write_json(&path, &answer(&request));
                    heard.lock().unwrap().push(request);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        got
    }
}

fn listed(id: &str) -> SessionRef {
    SessionRef {
        listed_as: Some(LOCAL.into()),
        below: vec![SIDE.into()],
        ..SessionRef::new(id)
    }
}

fn said(refused: bool, text: &str) -> Value {
    json!({"takenAt":1,"isError":refused,"said":text})
}

#[test]
fn the_app_is_asked_through_another_session_open_there() {
    let app = app();
    let asked = [listed(OLD)];
    assert_eq!(app.driver.along_session(&asked[0]), Along::WhenSession);
    assert_eq!(app.driver.archive(&asked), [no_session()]);
    // Not through itself, nor one that may go along with it, nor one whose
    // plugin or whose place cannot ask.
    app.checks_in(OLD, true);
    app.checks_in(SIDE, true);
    app.checks_in("11111111-0000-4000-8000-000000000009", false);
    assert_eq!(app.driver.along_session(&asked[0]), Along::WhenSession);
    assert_eq!(app.driver.archive(&asked), [no_session()]);

    let got = app.plugin(OPEN, |_| said(false, "Archived session local_2 (\"T\")."));
    assert_eq!(app.driver.along_session(&asked[0]), Along::Yes);
    assert_eq!(app.driver.archive(&asked), [Came::Done]);
    assert_eq!(app.driver.restore(&asked), [Came::Done]);
    let got = got.lock().unwrap();
    let words = |at: usize| (got[at]["session"].clone(), got[at]["archived"].clone());
    assert_eq!(words(0), (json!(LOCAL), json!(true)));
    assert_eq!(words(1), (json!(LOCAL), json!(false)));
    // Nothing but the app's own id and what to do: no word on who approved.
    let keys = got[0]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(keys, ["archived", "at", "expiresAt", "session"]);
    assert!(
        !app.channel.join("archives").join(OPEN).exists(),
        "no request is left"
    );
}

#[test]
fn a_session_the_app_does_not_list_is_not_asked_about() {
    let app = app();
    let got = app.plugin(OPEN, |_| said(false, "Archived session x."));
    let terminal = SessionRef::new(OLD);
    assert_eq!(app.driver.archive(&[terminal]), [Came::Unsupported]);
    assert!(got.lock().unwrap().is_empty());
    let archives = Provider::Claude.sessions().unwrap().archive;
    let not = Some(Cannot::NoArchive);
    assert_eq!(archives.cannot(true, "claude-desktop"), None);
    assert_eq!(archives.cannot(false, "claude"), not);
    assert_eq!(archives.cannot_of("claude-desktop"), None);
    assert_eq!(archives.cannot_of("claude"), not);
}

#[test]
fn one_that_closed_meanwhile_is_passed_over() {
    let app = app();
    // It checked in last, and takes nothing any more.
    app.plugin(OPEN, |_| said(false, "Archived session x."));
    std::thread::sleep(Duration::from_millis(30));
    app.checks_in("11111111-0000-4000-8000-000000000008", true);
    assert_eq!(app.driver.archive(&[listed(OLD)]), [Came::Done]);
}

/// A session that cannot be asked is passed over, not the end of it.
#[test]
fn one_that_cannot_be_reached_is_passed_over() {
    let app = app();
    app.plugin(OPEN, |_| said(false, "Archived session x."));
    std::thread::sleep(Duration::from_millis(30));
    let closed = "11111111-0000-4000-8000-000000000007";
    app.checks_in(closed, true);
    // Its folder cannot be made: a file has the name.
    fs::write(app.channel.join("archives").join(closed), "").unwrap();
    assert_eq!(app.driver.archive(&[listed(OLD)]), [Came::Done]);
}

/// A card may list many: they are asked about several at once, each answer
/// is its own session's, and one the app does not list waits for nobody.
#[test]
fn many_are_asked_about_together_and_each_gets_its_own_answer() {
    let app = app();
    let got = app.plugin(OPEN, |request| {
        let session = request["session"].as_str().unwrap();
        match session.ends_with('3') {
            true => said(true, "Session x was not archived: it is still working."),
            false => said(false, "Archived session x."),
        }
    });
    let sessions = (0..20)
        .map(|n| SessionRef {
            listed_as: (n != 5).then(|| format!("local_{n}")),
            ..SessionRef::new(format!("s{n}"))
        })
        .collect::<Vec<_>>();
    let began = Instant::now();
    let came = app.driver.archive(&sessions);
    assert!(began.elapsed() < Duration::from_secs(15), "not one by one");
    assert_eq!(came.len(), 20);
    for (n, came) in came.iter().enumerate() {
        match n {
            5 => assert_eq!(*came, Came::Unsupported),
            3 | 13 => assert!(matches!(came, Came::Later { .. }), "{n}"),
            _ => assert_eq!(*came, Came::Done, "{n}"),
        }
    }
    assert_eq!(got.lock().unwrap().len(), 19, "each once");
}

#[test]
fn what_the_app_says_reads_as_what_to_do_next() {
    let later = |said: &str| Came::Later {
        why: Why::InUse,
        said: Some(said.into()),
    };
    let refused = |said: &str| Came::Refused {
        said: Some(said.into()),
    };
    let not = |why: &str| format!("Session local_2 (\"T\") was not archived: {why}");
    for (text, read) in [
        (
            not("it is still working (a turn in progress, or one left running on its SSH host). Wait or ask the user; they can also archive it from the sidebar."),
            later("working"),
        ),
        (
            not("its side session local_3 (\"S\"), which would be archived with it, still has live work (an agent run, a Remote Control client, a queued message or a background task). Wait or ask the user."),
            later("working"),
        ),
        (
            not("the app is keeping it for the user (pinned or in use). Wait or ask the user."),
            later("open"),
        ),
        (
            not("a command is still running in its Terminal, and archiving would stop it. If you started it…"),
            later("terminal"),
        ),
        (
            not("a command is still running in the Terminal of its side session local_3, and archiving would stop it."),
            later("terminal"),
        ),
        (
            not("a message is waiting for it, and an archive would drop it."),
            later("messageWaiting"),
        ),
        (
            not("it has \"Keep awake for this session\" turned on. Ask the user"),
            refused("keepAwake"),
        ),
        (
            not("it may hold the user's unsaved changes (such as a file they are editing). Tell the user"),
            refused("unsaved"),
        ),
        ("Session local_2 not found.".into(), refused("Session local_2 not found.")),
        ("Session local_2 is already archived.".into(), Came::Done),
        (
            "Session local_2 (\"T\") was archived in the meantime, not by this call.".into(),
            Came::Done,
        ),
    ] {
        assert_eq!(came(true, true, &text), read, "{text}");
    }
    assert_eq!(
        came(true, false, "Archived session local_2 (\"T\")."),
        Came::Done
    );
    // Done once the turn it was asked in ends: its own list says when.
    let deferred = "Archiving session local_2 (\"T\"), whose worktree this session shares";
    assert_eq!(came(true, false, deferred), Came::NO_ANSWER);
    assert_eq!(
        came(false, true, "Session local_2 is not archived."),
        Came::Done
    );
    assert_eq!(
        came(false, false, "Unarchived session local_2."),
        Came::Done
    );
}
