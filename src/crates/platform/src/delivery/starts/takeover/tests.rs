use super::super::super::fixtures::StartFixture;
use super::super::super::process::{CommandPlan, Launched, ProcessOutput};
use super::*;
use serde_json::json;

const SESSION: &str = "29eb4d0a-9e2a-46c5-b72f-d40a5a3a7df9";
const JOB: &str = "29eb4d0a";

/// Claude Code as the takeover runs it: `--bg --resume` prints `prints` and
/// its process is in the registry `registers_after` later, `stop` ends it.
struct Claude {
    calls: Mutex<Vec<Vec<String>>>,
    /// The folder each call was run in.
    folders: Mutex<Vec<Option<PathBuf>>>,
    prints: String,
    registry: PathBuf,
    registers_after: Duration,
}
impl ProcessRunner for Claude {
    fn run(&self, plan: &CommandPlan) -> Result<ProcessOutput> {
        self.calls.lock().unwrap().push(plan.arguments.clone());
        self.folders.lock().unwrap().push(plan.directory.clone());
        let stdout = match plan.arguments.first().map(String::as_str) {
            Some("--bg") => {
                let (path, after) = (self.registry.clone(), self.registers_after);
                std::thread::spawn(move || {
                    std::thread::sleep(after);
                    registry(&path, "bg", "cli");
                });
                self.prints.clone()
            }
            Some("stop") => {
                let _ = fs::remove_file(&self.registry);
                String::new()
            }
            _ => String::new(),
        };
        Ok(ProcessOutput {
            code: Some(0),
            stdout: stdout.into_bytes(),
            stderr: Vec::new(),
            timed_out: false,
        })
    }
    fn open(&self, _uri: &str) -> Result<()> {
        Ok(())
    }
    fn launch(&self, _plan: &CommandPlan, _input: &str) -> Result<Launched> {
        Err(Failure::Unsupported("launch".into()))
    }
    fn launch_printing(
        &self,
        _plan: &CommandPlan,
        _input: &str,
        _folder: &Path,
    ) -> Result<Launched> {
        Err(Failure::Unsupported("launch".into()))
    }
}

/// A registry entry for this test's own process, which runs.
fn registry(path: &Path, kind: &str, entrypoint: &str) {
    atomic_json(
        path,
        &json!({"pid": std::process::id(), "sessionId": SESSION, "kind": kind, "entrypoint": entrypoint, "status": "idle", "jobId": (kind == "bg").then_some(JOB)}),
    )
    .unwrap();
}

/// Where a session Claude Code's background job has stands.
fn in_background() -> Hold {
    Hold::Held {
        holder: Holder::ClaudeBackground,
        name: None,
        job: Some(JOB.into()),
    }
}

fn starts(fixture: &StartFixture, prints: &str) -> (SessionStarts, Arc<Claude>, PathBuf) {
    let path = fixture.home().join(".claude/sessions/1.json");
    let claude = Arc::new(Claude {
        calls: Mutex::new(Vec::new()),
        folders: Mutex::new(Vec::new()),
        prints: prints.into(),
        registry: path.clone(),
        registers_after: Duration::from_millis(300),
    });
    let starts =
        SessionStarts::with_runner(fixture.config(), fixture.receipts(), claude.clone()).unwrap();
    (starts, claude, path)
}

fn hold(starts: &SessionStarts, provider: Provider) -> Hold {
    starts.takeover(provider, SESSION).unwrap().hold
}

#[test]
fn a_claude_session_is_held_by_whichever_live_process_has_it() {
    let fixture = StartFixture::new();
    let (starts, _, path) = starts(&fixture, "");
    assert_eq!(hold(&starts, Provider::Claude), Hold::Free);
    for (kind, entrypoint, held) in [
        (
            "interactive",
            "cli",
            Hold::held(Holder::ClaudeTerminal, None),
        ),
        (
            "interactive",
            "claude-desktop",
            Hold::held(Holder::ClaudeDesktop, None),
        ),
        ("bg", "cli", in_background()),
        // A job the desktop app's own session started keeps its entrypoint.
        ("bg", "claude-desktop", in_background()),
    ] {
        registry(&path, kind, entrypoint);
        assert_eq!(hold(&starts, Provider::Claude), held);
        assert!(!starts
            .takeover(Provider::Claude, SESSION)
            .unwrap()
            .may_take());
    }
    // A file a killed process left says nothing.
    atomic_json(
        &path,
        &json!({"pid": 999_999, "sessionId": SESSION, "kind": "interactive"}),
    )
    .unwrap();
    assert_eq!(hold(&starts, Provider::Claude), Hold::Free);
}

#[test]
fn a_free_claude_session_goes_on_as_claude_codes_own_job_until_it_is_stopped() {
    let fixture = StartFixture::new();
    let (starts, claude, path) = starts(
        &fixture,
        &format!("backgrounded · {JOB} (idle — send a prompt to start)\n"),
    );
    let folder = fixture.home().join("project");
    let taken = starts
        .take_over(Provider::Claude, SESSION, &folder)
        .unwrap();
    // Its process is in the registry only after the command ended, and
    // whoever asks next finds it there.
    assert_eq!(taken.hold, in_background());
    assert!(path.exists());
    assert_eq!(hold(&starts, Provider::Claude), in_background());
    // It is Claude Code's, not Agent HUD's.
    assert!(!starts.taken_over(Provider::Claude, SESSION));
    // Nothing but the one command: a job it had before is woken, and no
    // worktree of its is removed.
    let calls = claude.calls.lock().unwrap().clone();
    assert_eq!(calls, vec![vec!["--bg", "--resume", SESSION]]);
    // In the session's own folder, which is there.
    assert_eq!(claude.folders.lock().unwrap()[0], Some(folder.clone()));
    // Taking it again changes nothing.
    let again = starts
        .take_over(Provider::Claude, SESSION, &folder)
        .unwrap();
    assert_eq!(again.hold, in_background());
    assert_eq!(claude.calls.lock().unwrap().len(), 1);

    starts.hand_back(Provider::Claude, SESSION).unwrap();
    assert!(!path.exists());
    assert_eq!(claude.calls.lock().unwrap()[1..], [vec!["stop", JOB]]);
    assert_eq!(hold(&starts, Provider::Claude), Hold::Free);
    // Nothing has it: nothing to stop.
    starts.hand_back(Provider::Claude, SESSION).unwrap();
    assert_eq!(claude.calls.lock().unwrap().len(), 2);
}

#[test]
fn a_job_in_a_turn_or_another_programs_session_is_not_stopped() {
    let fixture = StartFixture::new();
    let (starts, claude, path) = starts(&fixture, "");
    for status in ["busy", "waiting"] {
        atomic_json(
            &path,
            &json!({"pid": std::process::id(), "sessionId": SESSION, "kind": "bg", "jobId": JOB, "status": status}),
        )
        .unwrap();
        assert!(starts.hand_back(Provider::Claude, SESSION).is_err());
    }
    registry(&path, "interactive", "cli");
    starts.hand_back(Provider::Claude, SESSION).unwrap();
    assert!(claude.calls.lock().unwrap().is_empty());
    assert!(path.exists());
    // A job just started has no status yet: no turn of its runs.
    atomic_json(
        &path,
        &json!({"pid": std::process::id(), "sessionId": SESSION, "kind": "bg", "jobId": JOB}),
    )
    .unwrap();
    starts.hand_back(Provider::Claude, SESSION).unwrap();
    assert!(!path.exists());
}

#[test]
fn a_claude_session_whose_folder_is_gone_is_taken_where_its_conversation_began() {
    let fixture = StartFixture::new();
    let (starts, claude, _) = starts(
        &fixture,
        &format!("backgrounded · {JOB} (idle — send a prompt to start)\n"),
    );
    let gone = fixture.home().join("project/worktrees/removed");
    // Nothing says where its conversation began: nothing is run.
    let refused = starts
        .take_over(Provider::Claude, SESSION, &gone)
        .unwrap_err();
    assert!(matches!(refused, Failure::Unavailable(_)));
    assert!(claude.calls.lock().unwrap().is_empty());
    // Why is kept, since nobody else says.
    let kept = read_json(&fixture.receipts().join("takeover-failures.json"));
    assert_eq!(kept[0]["session"], SESSION);
    assert!(kept[0]["why"].as_str().unwrap().contains("folder is gone"));

    // Its conversation file names the folder it began in, after the lines
    // that say how it was opened, and then the worktree it moved to.
    let began = fixture.home().join("project");
    let file = fixture
        .home()
        .join(".claude/projects/-home-project")
        .join(format!("{SESSION}.jsonl"));
    fs::create_dir_all(file.parent().unwrap()).unwrap(); // plain directory
    let lines = [
        json!({"type": "mode", "sessionId": SESSION}),
        json!({"type": "user", "sessionId": SESSION, "cwd": began}),
        json!({"type": "user", "sessionId": SESSION, "cwd": gone}),
    ]
    .map(|line| line.to_string());
    fs::write(&file, lines.join("\n")).unwrap();
    starts.take_over(Provider::Claude, SESSION, &gone).unwrap();
    let calls = claude.calls.lock().unwrap().clone();
    assert_eq!(calls, vec![vec!["--bg", "--resume", SESSION]]);
    assert_eq!(claude.folders.lock().unwrap().clone(), vec![Some(began)]);
}

#[test]
fn a_claude_session_another_process_holds_is_not_taken() {
    let fixture = StartFixture::new();
    let (starts, claude, path) = starts(&fixture, "");
    registry(&path, "interactive", "cli");
    let refused = starts
        .take_over(Provider::Claude, SESSION, &fixture.home())
        .unwrap_err();
    assert!(matches!(refused, Failure::Rejected(why) if why.starts_with(HELD)));
    assert!(claude.calls.lock().unwrap().is_empty());
}

#[test]
fn a_copy_claude_code_ran_instead_is_stopped_and_removed() {
    let fixture = StartFixture::new();
    let (starts, claude, _) = starts(
        &fixture,
        "note: session 29eb4d0a is open in another Claude Code process, so this started a copy as e530f973.\nbackgrounded · e530f973\n",
    );
    let refused = starts
        .take_over(Provider::Claude, SESSION, &fixture.home())
        .unwrap_err();
    assert!(matches!(refused, Failure::Rejected(_)));
    let calls = claude.calls.lock().unwrap().clone();
    assert_eq!(calls[1], vec!["stop", "e530f973"]);
    assert_eq!(calls[2], vec!["rm", "e530f973"]);
    assert!(!starts.taken_over(Provider::Claude, SESSION));
}

#[test]
fn a_free_codex_thread_is_noted_as_agent_huds_until_handed_back() {
    let fixture = StartFixture::new();
    let (starts, _, _) = starts(&fixture, "");
    assert_eq!(hold(&starts, Provider::Codex), Hold::Free);
    starts
        .take_over(Provider::Codex, SESSION, &fixture.home())
        .unwrap();
    assert_eq!(hold(&starts, Provider::Codex), Hold::Ours);
    assert!(starts.taken_over(Provider::Codex, SESSION));
    starts.hand_back(Provider::Codex, SESSION).unwrap();
    assert_eq!(hold(&starts, Provider::Codex), Hold::Free);
}

#[test]
fn antigravity_is_shown_but_not_taken_yet() {
    let fixture = StartFixture::new();
    let (starts, _, _) = starts(&fixture, "");
    let shown = starts.takeover(Provider::Antigravity, SESSION).unwrap();
    assert!(!shown.takes);
    assert!(!shown.may_take());
    assert!(starts
        .take_over(Provider::Antigravity, SESSION, &fixture.home())
        .is_err());
    assert!(starts.takeover(Provider::DeepSeek, SESSION).is_none());
}

#[test]
fn a_takeover_reads_as_its_state_and_whether_it_takes() {
    for (hold, read) in [
        (
            Hold::held(Holder::CodexApp, Some("ChatGPT".into())),
            json!({"state": "held", "holder": "codexApp", "name": "ChatGPT", "takes": true}),
        ),
        (
            in_background(),
            json!({"state": "held", "holder": "claudeBackground", "job": JOB, "takes": true}),
        ),
        (Hold::Ours, json!({"state": "ours", "takes": true})),
    ] {
        let shown = Takeover { hold, takes: true };
        assert_eq!(serde_json::to_value(&shown).unwrap(), read);
    }
}
