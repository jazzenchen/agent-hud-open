//! The person's own message takes a session over from the program that has
//! it, between that program's turns (`delivery::seize`).
use super::super::seize::WAITS;
use super::super::undelivered::TAKE_OVER_FAILED;
use super::take_tests::{drivers, registry, JOB, SESSION};
use super::*;
use crate::delivery::fixtures::StartFixture;
use serde_json::json;
use std::{fs, process::Child};

/// The Claude app's process of the session: a real one, which may be ended.
struct App {
    pid: u32,
    ended: std::thread::JoinHandle<()>,
}

impl App {
    fn start() -> Self {
        let mut child: Child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let pid = child.id();
        // Reaped as its parent would, so its pid is gone once it ended.
        let ended = std::thread::spawn(move || drop(child.wait()));
        Self { pid, ended }
    }
    fn runs(&self) -> bool {
        !self.ended.is_finished()
    }
    fn is(&self, registry: &Path, status: &str) {
        let process = json!({"pid": self.pid, "sessionId": SESSION, "kind": "interactive",
            "entrypoint": "claude-desktop", "status": status, "statusUpdatedAt": 1});
        atomic_json(registry, &process).unwrap();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = crate::os::end_process(self.pid as i32);
    }
}

struct Held {
    fixture: StartFixture,
    clients: Arc<LocalClients>,
    _drivers: Arc<SessionDrivers>,
    registry: PathBuf,
    commands: Box<dyn Fn() -> Vec<Vec<String>>>,
}

impl Held {
    fn new() -> Self {
        Self::printing(&format!(
            "backgrounded · {JOB} (idle — send a prompt to start)\n"
        ))
    }
    /// Where Claude Code prints `printed` for the takeover's command.
    fn printing(printed: &str) -> Self {
        let fixture = StartFixture::new();
        let (drivers, claude, registry) = drivers(&fixture, printed);
        let drivers = Arc::new(drivers);
        let config = fixture.home().join(".claude");
        let plugin = json!({"plugins": {crate::claude_plugin::PLUGIN_ID: [{"scope": "user"}]}});
        atomic_json(&config.join("plugins/installed_plugins.json"), &plugin).unwrap();
        // A repository of its own, which Claude Code trusts.
        let project = fixture.home().join("project");
        fs::create_dir_all(project.join(".git")).unwrap(); // plain directory
        let began = json!({"type": "user", "sessionId": SESSION, "cwd": project});
        let log = config.join(format!("projects/home/{SESSION}.jsonl"));
        fs::create_dir_all(log.parent().unwrap()).unwrap(); // plain directory
        fs::write(log, began.to_string()).unwrap();
        let channel = fixture.root.join("claude-channel");
        let here = json!({"at": millis(SystemTime::now()), "channelVersion": 3});
        atomic_json(&channel.join(format!("sessions/{SESSION}.json")), &here).unwrap();
        let data = fixture.root.join("data");
        private_dir(&data).unwrap();
        let target = SessionTarget {
            provider: Provider::Claude,
            session_id: SESSION.into(),
            thread_id: None,
            parent_id: None,
        };
        let paths = LocalClientPaths {
            claude_channel: channel,
            codex_data: fixture.config().codex_data,
            receipts: fixture.receipts(),
        };
        let clients = LocalClients::new(paths, vec![target]).unwrap();
        let clients = Arc::new(clients.recording_deliveries(Some(data)));
        clients.take_over_with(&drivers);
        let held = Self {
            fixture,
            clients,
            _drivers: drivers,
            registry,
            commands: Box::new(move || claude.commands()),
        };
        held.trusts(true);
        held
    }
    /// What Claude Code's global configuration says of the session's folder.
    fn trusts(&self, trusted: bool) {
        let project = self.fixture.home().join("project");
        let mut projects = serde_json::Map::new();
        let said = json!({"hasTrustDialogAccepted": trusted});
        projects.insert(project.to_string_lossy().into(), said);
        let global = json!({"projects": projects});
        atomic_json(&self.fixture.home().join(".claude.json"), &global).unwrap();
    }
    fn disconnect(&self) {
        fs::remove_file(
            self.fixture
                .root
                .join(format!("claude-channel/sessions/{SESSION}.json")),
        )
        .unwrap();
    }
    fn send(&self, id: &str, by: By) -> Result<Receipt> {
        let request = json!({"provider": "claude", "sessionId": SESSION, "requestId": id, "text": "go on", "form": "own"});
        let request = serde_json::from_value(request).unwrap();
        let asked = Asked { by, agent: None };
        self.clients.send_as(request, asked, SystemTime::now())
    }
    fn receipt(&self, id: &str) -> Receipt {
        let receipt = self.clients.receipt(Provider::Claude, SESSION, id);
        receipt.unwrap().unwrap()
    }
    /// Whether the plugin has the message `id` to take.
    fn left(&self, id: &str) -> bool {
        let prompts = self.fixture.root.join("claude-channel/prompts");
        prompts.join(SESSION).join(format!("{id}.json")).is_file()
    }
}

fn resumed() -> Vec<Vec<String>> {
    vec![vec!["--bg".into(), "--resume".into(), SESSION.into()]]
}

#[test]
fn the_persons_message_takes_an_idle_session_from_its_program() {
    let held = Held::new();
    let app = App::start();
    app.is(&held.registry, "idle");
    held.send("direct", By::Remote).unwrap();
    assert!(app.runs() && held.left("direct") && (held.commands)().is_empty());
    held.disconnect();
    let receipt = held.send("one", By::Remote).unwrap();
    assert!(!app.runs(), "the app's process of the session has ended");
    let note = record::read(&held._drivers.receipts, Provider::Claude, SESSION).unwrap();
    assert_eq!(
        note.origin.as_deref(),
        Some(agent_hud_agents::split::CLAUDE_DESKTOP)
    );
    assert_eq!((held.commands)(), resumed());
    assert_eq!(receipt.state, DeliveryState::Waiting);
    assert_eq!(receipt.reason, None);
    assert!(held.left("one"));
    // The job has it now: the next message only goes in.
    held.send("two", By::Here).unwrap();
    assert_eq!((held.commands)(), resumed());
}

#[test]
fn a_turn_is_waited_for_and_never_cut_off() {
    let held = Held::new();
    let app = App::start();
    held.disconnect();
    for status in ["busy", "waiting", "shell"] {
        app.is(&held.registry, status);
        let receipt = held.send(status, By::Here).unwrap();
        assert_eq!(receipt.state, DeliveryState::Waiting);
        assert_eq!(receipt.reason.as_deref(), Some(WAITS));
        held.clients.send_waiting(SystemTime::now());
        assert!(app.runs() && !held.left(status));
        assert_eq!(held.receipt(status).reason.as_deref(), Some(WAITS));
    }
    // One taken back is sent to nobody, and may be sent in another way.
    let back = held
        .clients
        .take_back(Provider::Claude, SESSION, "waiting", SystemTime::now());
    assert_eq!(back.unwrap(), TakenBack::Yes);
    let cancelled = held.clients.cancel(Provider::Claude, SESSION, "shell");
    assert_eq!(cancelled.unwrap().state, DeliveryState::Cancelled);
    assert!((held.commands)().is_empty());

    app.is(&held.registry, "idle");
    // The look of its own may come first: either sends it, once.
    let began = std::time::Instant::now();
    while !held.left("busy") && began.elapsed() < Duration::from_secs(20) {
        held.clients.send_waiting(SystemTime::now());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!app.runs());
    assert_eq!((held.commands)(), resumed());
    assert!(!held.left("waiting") && !held.left("shell"));
    assert_eq!(held.receipt("shell").state, DeliveryState::Cancelled);
}

#[test]
fn an_agents_message_and_a_switch_that_is_off_take_nothing() {
    let held = Held::new();
    let app = App::start();
    app.is(&held.registry, "idle");
    held.send("agent", By::Agent).unwrap();
    assert!(app.runs());
    assert!((held.commands)().is_empty());

    let settings = held.fixture.root.join("data/settings.json");
    atomic_json(&settings, &json!({"settings": {"takeOver": false}})).unwrap();
    held.send("off", By::Here).unwrap();
    assert!(app.runs() && held.left("off"));
    assert!((held.commands)().is_empty());

    atomic_json(&settings, &json!({"settings": {"takeOver": true}})).unwrap();
    held.disconnect();
    held.send("on", By::Here).unwrap();
    assert!(!app.runs());
    assert_eq!((held.commands)(), resumed());
}

#[test]
fn idle_taken_over_session_is_released_after_configured_minutes() {
    let held = Held::new();
    let app = App::start();
    app.is(&held.registry, "idle");
    held.disconnect();
    held.send("seize-for-release", By::Here).unwrap();
    assert!(!app.runs());
    assert!(!held._drivers.taken_notes().is_empty());

    // Before 2 minutes (default), stays taken over.
    let soon = SystemTime::now() + Duration::from_secs(60);
    held.clients.release_idle(soon);
    assert!(!held._drivers.taken_notes().is_empty());

    // When autoReleaseMinutes is 0 (disabled), stays taken over even after 10 minutes.
    let settings = held.fixture.root.join("data/settings.json");
    atomic_json(&settings, &json!({"settings": {"autoReleaseMinutes": 0}})).unwrap();
    let later = SystemTime::now() + Duration::from_secs(600);
    held.clients.release_idle(later);
    assert!(!held._drivers.taken_notes().is_empty());

    // With default (2 minutes), released once idle >= 2 minutes.
    atomic_json(&settings, &json!({"settings": {"autoReleaseMinutes": 2}})).unwrap();
    held.clients.release_idle(later);
    assert!(held._drivers.taken_notes().is_empty());
}

#[test]
fn a_program_is_left_alone_where_claude_code_would_not_start_the_job() {
    let held = Held::new();
    let app = App::start();
    app.is(&held.registry, "idle");
    held.trusts(false);
    // It goes into the program that has the session, as with no takeover.
    held.send("untrusted", By::Here).unwrap();
    assert!(app.runs() && held.left("untrusted"));
    assert!((held.commands)().is_empty());
}

#[test]
fn a_session_that_could_not_be_taken_over_says_why() {
    let refused =
        "Workspace not trusted. Run `claude` in /p once and accept the trust prompt, then retry.\n";
    let held = Held::printing(refused);
    // Nothing has it open, so nothing else takes the message.
    let channel = held.fixture.root.join("claude-channel/sessions");
    fs::remove_file(channel.join(format!("{SESSION}.json"))).unwrap();
    let failed = held.send("refused", By::Here).unwrap_err();
    assert_eq!(failed.code(), TAKE_OVER_FAILED, "{failed}");
    // Claude Code's own words stay in it, for the log.
    assert!(
        failed.to_string().contains("Workspace not trusted"),
        "{failed}"
    );
    assert_eq!((held.commands)(), resumed());
}

#[test]
fn a_program_that_is_no_window_of_the_persons_is_left_alone() {
    let held = Held::new();
    // This test's own process: ending it would end the test.
    for entrypoint in ["sdk-cli", "claude-vscode"] {
        registry(&held.registry, "interactive", entrypoint);
        held.send(entrypoint, By::Here).unwrap();
        assert!(held.left(entrypoint));
    }
    assert!((held.commands)().is_empty());
}

#[test]
fn a_thread_is_between_turns_only_where_its_log_says_so() {
    let temp = tempfile::tempdir().unwrap();
    let log = temp.path().join("rollout.jsonl");
    let state = rusqlite::Connection::open(temp.path().join("state_5.sqlite")).unwrap();
    state
        .execute_batch("CREATE TABLE threads (id TEXT PRIMARY KEY, rollout_path TEXT NOT NULL)")
        .unwrap();
    let row = [SESSION, log.to_str().unwrap()];
    state
        .execute("INSERT INTO threads VALUES (?1, ?2)", row)
        .unwrap();
    let between = || codex::between_turns(temp.path(), SESSION); // plain directory
    assert!(!between(), "no log");
    let event = |kind: &str, at: &str| {
        json!({"timestamp": at, "type": "event_msg", "payload": {"type": kind}}).to_string()
    };
    let past = "2026-12-14T08:00:00.000Z";
    let now = chrono::Utc::now().to_rfc3339();
    for (lines, ended) in [
        (vec![event("token_count", past)], false),
        (vec![event("task_started", past)], false),
        (
            vec![
                event("task_started", past),
                event("task_complete", past),
                event("token_count", past),
            ],
            true,
        ),
        (
            vec![event("task_complete", past), event("task_started", past)],
            false,
        ),
        (vec![event("turn_aborted", past)], true),
        // What it had queued may begin its next turn right now.
        (vec![event("task_complete", &now)], false),
    ] {
        fs::write(&log, lines.join("\n")).unwrap();
        assert_eq!(between(), ended, "{lines:?}");
    }
}

#[test]
fn a_sleeping_desktop_registry_entry_alone_never_authorizes_ending_a_worker() {
    let held = Held::new();
    let app = App::start();
    atomic_json(
        &held.registry,
        &json!({"pid":app.pid, "sessionId":SESSION,
        "kind":"interactive","entrypoint":"claude-desktop-3p","status":"idle","statusUpdatedAt":1}),
    )
    .unwrap();
    atomic_json(
        &held
            .fixture
            .root
            .join(format!("claude-channel/sessions/{SESSION}.json")),
        &json!({"at":millis(SystemTime::now()), "asleep":true, "channelVersion":3}),
    )
    .unwrap();
    assert!(!held.clients.would_take_over(Provider::Claude, SESSION));
    assert!(app.runs());
}
