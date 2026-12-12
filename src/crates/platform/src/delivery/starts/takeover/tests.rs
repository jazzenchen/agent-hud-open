use super::super::super::fixtures::StartFixture;
use super::super::super::process::{CommandPlan, Launched, ProcessOutput};
use super::*;
use serde_json::json;

const SESSION: &str = "29eb4d0a-9e2a-46c5-b72f-d40a5a3a7df9";
const JOB: &str = "29eb4d0a";

/// Claude Code as the takeover runs it: `--bg --resume` prints `prints`,
/// `stop` ends the registry entry it was given.
struct Claude {
    calls: Mutex<Vec<Vec<String>>>,
    /// The folder each call was run in.
    folders: Mutex<Vec<Option<PathBuf>>>,
    prints: String,
    registry: PathBuf,
}
impl ProcessRunner for Claude {
    fn run(&self, plan: &CommandPlan) -> Result<ProcessOutput> {
        self.calls.lock().unwrap().push(plan.arguments.clone());
        self.folders.lock().unwrap().push(plan.directory.clone());
        let stdout = match plan.arguments.first().map(String::as_str) {
            Some("--bg") => {
                registry(&self.registry, "bg", "cli");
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
        &json!({"pid": std::process::id(), "sessionId": SESSION, "kind": kind, "entrypoint": entrypoint, "status": "idle"}),
    )
    .unwrap();
}

fn starts(fixture: &StartFixture, prints: &str) -> (SessionStarts, Arc<Claude>, PathBuf) {
    let path = fixture.home().join(".claude/sessions/1.json");
    let claude = Arc::new(Claude {
        calls: Mutex::new(Vec::new()),
        folders: Mutex::new(Vec::new()),
        prints: prints.into(),
        registry: path.clone(),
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
    for (kind, entrypoint, holder) in [
        ("interactive", "cli", Holder::ClaudeTerminal),
        ("interactive", "claude-desktop", Holder::ClaudeDesktop),
        ("bg", "cli", Holder::ClaudeBackground),
    ] {
        registry(&path, kind, entrypoint);
        assert_eq!(
            hold(&starts, Provider::Claude),
            Hold::Held { holder, name: None }
        );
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
fn a_free_claude_session_is_taken_as_a_job_and_handed_back() {
    let fixture = StartFixture::new();
    let (starts, claude, path) = starts(
        &fixture,
        &format!("backgrounded · {JOB} (idle — send a prompt to start)\n"),
    );
    // An old job of the session is removed first: it would run a copy.
    atomic_json(
        &fixture.home().join(".claude/jobs/0ld0j0b0/state.json"),
        &json!({"sessionId": SESSION, "state": "stopped"}),
    )
    .unwrap();
    let folder = fixture.home().join("project");
    let taken = starts
        .take_over(Provider::Claude, SESSION, &folder)
        .unwrap();
    assert_eq!(
        taken.hold,
        Hold::Ours {
            job: Some(JOB.into())
        }
    );
    assert!(starts.taken_over(Provider::Claude, SESSION));
    let calls = claude.calls.lock().unwrap().clone();
    assert_eq!(calls[0], vec!["rm", "0ld0j0b0"]);
    assert_eq!(calls[1], vec!["--bg", "--resume", SESSION]);
    // In the session's own folder, which is there.
    assert_eq!(claude.folders.lock().unwrap()[1], Some(folder.clone()));
    // Taking it again changes nothing.
    starts
        .take_over(Provider::Claude, SESSION, &folder)
        .unwrap();
    assert_eq!(claude.calls.lock().unwrap().len(), 2);

    starts.hand_back(Provider::Claude, SESSION).unwrap();
    assert!(!path.exists());
    let calls = claude.calls.lock().unwrap().clone();
    assert_eq!(calls[2], vec!["stop", JOB]);
    assert_eq!(calls[3], vec!["rm", JOB]);
    assert_eq!(hold(&starts, Provider::Claude), Hold::Free);
    assert!(!starts.taken_over(Provider::Claude, SESSION));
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
    assert_eq!(hold(&starts, Provider::Codex), Hold::Ours { job: None });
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
    let shown = Takeover {
        hold: Hold::Held {
            holder: Holder::CodexApp,
            name: Some("ChatGPT".into()),
        },
        takes: true,
    };
    assert_eq!(
        serde_json::to_value(&shown).unwrap(),
        json!({"state": "held", "holder": "codexApp", "name": "ChatGPT", "takes": true})
    );
    let ours = Takeover {
        hold: Hold::Ours {
            job: Some(JOB.into()),
        },
        takes: true,
    };
    assert_eq!(
        serde_json::to_value(&ours).unwrap(),
        json!({"state": "ours", "job": JOB, "takes": true})
    );
}
