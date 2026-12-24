//! Who has a session, taking it over, handing it back, and handing it back
//! before it is archived.
use super::super::fixtures::StartFixture;
use super::super::process::{CommandPlan, Launched, ProcessOutput, ProcessRunner};
use super::super::starts::read_json;
use super::*;
use serde_json::{json, Value};
use std::fs;

pub(super) const SESSION: &str = "29eb4d0a-9e2a-46c5-b72f-d40a5a3a7df9";
pub(super) const JOB: &str = "29eb4d0a";

/// Claude Code as the takeover runs it: `--bg --resume` prints `prints` and
/// its process is in the registry `registers_after` later, `stop` ends it.
/// Where `prints` says the folder is not trusted, nothing starts.
pub(super) struct Claude {
    calls: Mutex<Vec<Vec<String>>>,
    /// The folder each call was run in.
    folders: Mutex<Vec<Option<PathBuf>>>,
    prints: String,
    registry: PathBuf,
    channel: PathBuf,
    registers_after: Duration,
}
impl Claude {
    pub(super) fn commands(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }
}
impl ProcessRunner for Claude {
    fn run(&self, plan: &CommandPlan) -> Result<ProcessOutput> {
        self.calls.lock().unwrap().push(plan.arguments.clone());
        self.folders.lock().unwrap().push(plan.directory.clone());
        let refused = self.prints.contains("Workspace not trusted");
        let stdout = match plan.arguments.first().map(String::as_str) {
            Some("--bg") if refused => self.prints.clone(),
            Some("--bg") => {
                atomic_json(
                    &self.channel,
                    &json!({"at": millis(SystemTime::now()), "channelVersion": 3}),
                )
                .unwrap();
                let (path, after) = (self.registry.clone(), self.registers_after);
                std::thread::spawn(move || {
                    std::thread::sleep(after);
                    registry(&path, "bg", "cli");
                });
                self.prints.clone()
            }
            Some("stop")
                if self.prints == "timeout-once" && self.calls.lock().unwrap().len() == 1 =>
            {
                return Err(Failure::TimedOut);
            }
            Some("stop") => {
                let _ = fs::remove_file(&self.registry);
                String::new()
            }
            _ => String::new(),
        };
        Ok(ProcessOutput {
            code: Some(if refused { 1 } else { 0 }),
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
pub(super) fn registry(path: &Path, kind: &str, entrypoint: &str) {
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

pub(super) fn drivers(
    fixture: &StartFixture,
    prints: &str,
) -> (SessionDrivers, Arc<Claude>, PathBuf) {
    let path = fixture.home().join(".claude/sessions/1.json");
    let claude = Arc::new(Claude {
        calls: Mutex::new(Vec::new()),
        folders: Mutex::new(Vec::new()),
        prints: prints.into(),
        registry: path.clone(),
        channel: fixture
            .root
            .join(format!("claude-channel/sessions/{SESSION}.json")),
        registers_after: Duration::from_millis(300),
    });
    let starts =
        SessionStarts::with_runner(fixture.config(), fixture.receipts(), claude.clone()).unwrap();
    let clients = LocalClients::new(
        LocalClientPaths {
            claude_channel: fixture.root.join("claude-channel"),
            codex_data: fixture.config().codex_data,
            receipts: fixture.receipts(),
        },
        Vec::new(),
    );
    let drivers = SessionDrivers::new(&clients.unwrap(), &starts);
    (drivers, claude, path)
}

fn hold(drivers: &SessionDrivers, provider: Provider) -> Hold {
    drivers.takeover(provider, SESSION).unwrap().hold
}

/// The session, working in `folder`.
fn session(folder: &Path) -> SessionRef {
    SessionRef {
        folder: Some(folder.to_path_buf()),
        ..SessionRef::new(SESSION)
    }
}

#[test]
fn a_claude_session_is_held_by_whichever_live_process_has_it() {
    let fixture = StartFixture::new();
    let (drivers, _, path) = drivers(&fixture, "");
    assert_eq!(hold(&drivers, Provider::Claude), Hold::Free);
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
        (
            "interactive",
            "claude-desktop-3p",
            Hold::held(Holder::ClaudeDesktop, None),
        ),
        ("bg", "claude-desktop-3p", in_background()),
        ("bg", "cli", in_background()),
        // A job the desktop app's own session started keeps its entrypoint.
        ("bg", "claude-desktop", in_background()),
    ] {
        registry(&path, kind, entrypoint);
        assert_eq!(hold(&drivers, Provider::Claude), held);
        assert!(!drivers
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
    assert_eq!(hold(&drivers, Provider::Claude), Hold::Free);
}

#[test]
fn a_free_claude_session_goes_on_as_claude_codes_own_job_until_it_is_stopped() {
    let fixture = StartFixture::new();
    let (drivers, claude, path) = drivers(
        &fixture,
        &format!("backgrounded · {JOB} (idle — send a prompt to start)\n"),
    );
    let folder = fixture.home().join("project");
    let (came, taken) = drivers.take(Provider::Claude, &session(&folder));
    assert_eq!(came, Came::Done);
    // Its process is in the registry only after the command ended, and
    // whoever asks next finds it there.
    assert_eq!(taken.unwrap().hold, in_background());
    assert!(path.exists());
    assert_eq!(hold(&drivers, Provider::Claude), in_background());
    // It is Claude Code's, not Agent HUD's.
    assert!(!drivers.taken_over(Provider::Claude, SESSION));
    // Nothing but the one command: a job it had before is woken, and no
    // worktree of its is removed.
    let calls = claude.commands();
    assert_eq!(calls, vec![vec!["--bg", "--resume", SESSION]]);
    // In the session's own folder, which is there.
    assert_eq!(claude.folders.lock().unwrap()[0], Some(folder.clone()));
    // Taking it again changes nothing.
    let (_, again) = drivers.take(Provider::Claude, &session(&folder));
    assert_eq!(again.unwrap().hold, in_background());
    assert_eq!(claude.calls.lock().unwrap().len(), 1);

    drivers.release(Provider::Claude, SESSION).unwrap();
    assert!(!path.exists());
    assert_eq!(claude.calls.lock().unwrap()[1..], [vec!["stop", JOB]]);
    assert_eq!(hold(&drivers, Provider::Claude), Hold::Free);
    // Nothing has it: nothing to stop.
    drivers.release(Provider::Claude, SESSION).unwrap();
    assert_eq!(claude.calls.lock().unwrap().len(), 2);
}

#[test]
fn a_job_in_a_turn_or_another_programs_session_is_not_stopped() {
    let fixture = StartFixture::new();
    let (drivers, claude, path) = drivers(&fixture, "");
    for status in ["busy", "waiting"] {
        atomic_json(
            &path,
            &json!({"pid": std::process::id(), "sessionId": SESSION, "kind": "bg", "jobId": JOB, "status": status}),
        )
        .unwrap();
        assert!(drivers.release(Provider::Claude, SESSION).is_err());
    }
    registry(&path, "interactive", "cli");
    drivers.release(Provider::Claude, SESSION).unwrap();
    assert!(claude.calls.lock().unwrap().is_empty());
    assert!(path.exists());
    // A job just started has no status yet: no turn of its runs.
    atomic_json(
        &path,
        &json!({"pid": std::process::id(), "sessionId": SESSION, "kind": "bg", "jobId": JOB}),
    )
    .unwrap();
    drivers.release(Provider::Claude, SESSION).unwrap();
    assert!(!path.exists());
}

#[test]
fn claude_manager_folder_must_be_trusted_and_never_falls_back_to_background() {
    let fixture = StartFixture::new();
    let (drivers, claude, _) = drivers(&fixture, "");
    let folder = fixture.home().join(".agenthud/workspaces/manager");
    private_dir(&folder).unwrap();
    let clients = LocalClients::new(
        LocalClientPaths {
            claude_channel: fixture.root.join("claude-channel"),
            codex_data: fixture.config().codex_data,
            receipts: fixture.receipts(),
        },
        vec![],
    )
    .unwrap();
    clients.set_manager_folders(vec![(Provider::Claude, SESSION.into(), folder.clone())]);
    let old = session(&fixture.home().join("project"));
    let (came, _) = drivers.take(Provider::Claude, &old);
    let Came::Refused { said: Some(why) } = came else {
        panic!("{came:?}")
    };
    assert!(
        why.contains("trust prompt") && why.contains(&*folder.to_string_lossy()),
        "{why}"
    );
    assert!(claude.commands().is_empty());
    atomic_json(
        &fixture.home().join(".claude.json"),
        &json!({"projects":{(folder.to_str().unwrap()):{"hasTrustDialogAccepted":true}}}),
    )
    .unwrap();
    // This fixture has no managed stream. It must not start a background job.
    let (came, _) = drivers.take(Provider::Claude, &old);
    assert!(
        matches!(came, Came::Refused { said: Some(why) } if why.contains("Update Claude Code"))
    );
    assert!(claude.commands().is_empty());
}

#[test]
fn a_claude_session_whose_folder_is_gone_is_taken_where_its_conversation_began() {
    let fixture = StartFixture::new();
    let (drivers, claude, _) = drivers(
        &fixture,
        &format!("backgrounded · {JOB} (idle — send a prompt to start)\n"),
    );
    let gone = fixture.home().join("project/worktrees/removed");
    // Nothing says where its conversation began: nothing is run.
    let (refused, _) = drivers.take(Provider::Claude, &session(&gone));
    assert!(matches!(refused, Came::Refused { said: Some(_) }));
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
    let (came, _) = drivers.take(Provider::Claude, &session(&gone));
    assert_eq!(came, Came::Done);
    let calls = claude.commands();
    assert_eq!(calls, vec![vec!["--bg", "--resume", SESSION]]);
    assert_eq!(claude.folders.lock().unwrap().clone(), vec![Some(began)]);
}

#[test]
fn a_claude_job_starts_where_the_session_belongs_not_where_its_agent_went() {
    let fixture = StartFixture::new();
    let (drivers, claude, _) = drivers(
        &fixture,
        &format!("backgrounded · {JOB} (idle — send a prompt to start)\n"),
    );
    let began = fixture.home().join("project");
    let went = began.join("sub");
    let moved = began.join(".claude/worktrees/task");
    for folder in [&went, &moved] {
        fs::create_dir_all(folder).unwrap(); // plain directory
    }
    let file = fixture
        .home()
        .join(".claude/projects/-home-project")
        .join(format!("{SESSION}.jsonl"));
    fs::create_dir_all(file.parent().unwrap()).unwrap(); // plain directory
    let cwd = |folder: &Path| json!({"type": "user", "sessionId": SESSION, "cwd": folder});
    let relocated = |folder: &Path| json!({"type": "relocated", "relocatedCwd": folder});
    // Its agent ran `cd` into a folder of the project: the session stays
    // where it began, also where Agent HUD saw it last.
    let mut lines = vec![cwd(&began), cwd(&went), relocated(&began)];
    let write = |lines: &[Value]| {
        let lines = lines.iter().map(Value::to_string).collect::<Vec<_>>();
        fs::write(&file, lines.join("\n")).unwrap();
    };
    write(&lines);
    let (came, _) = drivers.take(Provider::Claude, &session(&went));
    assert_eq!(came, Came::Done);
    assert_eq!(claude.folders.lock().unwrap()[0], Some(began.clone()));
    drivers.release(Provider::Claude, SESSION).unwrap();
    // It moved into a worktree: there.
    lines.extend([relocated(&moved), cwd(&moved), cwd(&went)]);
    write(&lines);
    let (came, _) = drivers.take(Provider::Claude, &session(&went));
    assert_eq!(came, Came::Done);
    assert_eq!(claude.folders.lock().unwrap().last(), Some(&Some(moved)));
}

#[test]
fn a_claude_session_another_process_holds_is_not_taken() {
    let fixture = StartFixture::new();
    let (drivers, claude, path) = drivers(&fixture, "");
    registry(&path, "interactive", "cli");
    let (refused, _) = drivers.take(Provider::Claude, &session(&fixture.home()));
    assert_eq!(refused, Came::IN_USE);
    assert!(claude.calls.lock().unwrap().is_empty());
}

#[test]
fn a_copy_claude_code_ran_instead_is_stopped_and_removed() {
    let fixture = StartFixture::new();
    let (drivers, claude, _) = drivers(
        &fixture,
        "note: session 29eb4d0a is open in another Claude Code process, so this started a copy as e530f973.\nbackgrounded · e530f973\n",
    );
    let (refused, _) = drivers.take(Provider::Claude, &session(&fixture.home()));
    assert_eq!(refused, Came::IN_USE);
    let calls = claude.commands();
    assert_eq!(calls[1], vec!["stop", "e530f973"]);
    assert_eq!(calls[2], vec!["rm", "e530f973"]);
    assert!(!drivers.taken_over(Provider::Claude, SESSION));
}

#[test]
fn a_free_codex_thread_is_noted_as_agent_huds_until_handed_back() {
    let fixture = StartFixture::new();
    let (drivers, _, _) = drivers(&fixture, "");
    assert_eq!(hold(&drivers, Provider::Codex), Hold::Free);
    let (came, taken) = drivers.take(Provider::Codex, &session(&fixture.home()));
    assert_eq!((came, taken.unwrap().hold), (Came::Done, Hold::Ours));
    assert_eq!(hold(&drivers, Provider::Codex), Hold::Ours);
    assert!(drivers.taken_over(Provider::Codex, SESSION));
    drivers.release(Provider::Codex, SESSION).unwrap();
    assert_eq!(hold(&drivers, Provider::Codex), Hold::Free);
}

#[test]
fn antigravity_is_shown_but_not_taken_yet() {
    let fixture = StartFixture::new();
    let (drivers, _, _) = drivers(&fixture, "");
    let shown = drivers.takeover(Provider::Antigravity, SESSION).unwrap();
    assert!(!shown.takes);
    assert!(!shown.may_take());
    let (came, _) = drivers.take(Provider::Antigravity, &session(&fixture.home()));
    assert!(matches!(came, Came::Unsupported | Came::IN_USE));
    assert!(drivers.takeover(Provider::DeepSeek, SESSION).is_none());
}

#[test]
fn a_takeover_reads_as_its_state_and_whether_it_takes() {
    for (hold, read) in [
        (
            Hold::held(Holder::CodexApp, Some("ChatGPT".into())),
            json!({"state": "held", "holder": "codexApp", "name": "ChatGPT", "takes": true, "runsThere": false}),
        ),
        (
            in_background(),
            json!({"state": "held", "holder": "claudeBackground", "job": JOB, "takes": true, "runsThere": false}),
        ),
        (
            Hold::Ours,
            json!({"state": "ours", "takes": true, "runsThere": false}),
        ),
    ] {
        let shown = Takeover {
            hold,
            takes: true,
            runs_there: false,
        };
        assert_eq!(serde_json::to_value(&shown).unwrap(), read);
    }
}

/// A background job of Claude Code's has the session; its status is `status`.
fn job_runs(path: &Path, status: &str) {
    let process = json!({"pid": std::process::id(), "sessionId": SESSION, "kind": "bg", "entrypoint": "cli", "jobId": JOB, "status": status});
    atomic_json(path, &process).unwrap();
}

#[test]
fn a_session_agent_hud_runs_is_handed_back_before_it_is_archived() {
    let fixture = StartFixture::new();
    let (drivers, claude, path) = drivers(
        &fixture,
        &format!("backgrounded · {JOB} (idle — send a prompt to start)\n"),
    );
    let asked = [session(&fixture.home())];
    drivers.take(Provider::Claude, &asked[0]);
    claude.calls.lock().unwrap().clear();
    // Not while its turn runs, which letting it go would end.
    job_runs(&path, "busy");
    assert_eq!(drivers.archive("claude", &asked), [Came::IN_USE]);
    assert!(claude.calls.lock().unwrap().is_empty());
    // Claude Code's command line archives nothing; its job ends all the same.
    job_runs(&path, "idle");
    let came = drivers.archive("claude", &asked);
    assert_eq!(came, [Came::Unsupported]);
    assert_eq!(claude.commands(), [["stop", JOB]]);
    assert!(!path.exists());

    drivers.take(Provider::Codex, &asked[0]);
    drivers.archive("codex", &asked);
    assert_eq!(hold(&drivers, Provider::Codex), Hold::Free, "no note stays");
}

#[test]
fn a_job_agent_hud_did_not_start_is_left_running() {
    let fixture = StartFixture::new();
    let (drivers, claude, path) = drivers(&fixture, "");
    let asked = [session(&fixture.home())];
    job_runs(&path, "idle");
    drivers.archive("claude", &asked);
    assert!(claude.calls.lock().unwrap().is_empty());
    assert!(path.exists());
    // One it started for a phone or an agent is its own.
    let receipt = StartReceipt {
        session_id: Some(SESSION.into()),
        job_id: Some(JOB.into()),
        ..StartReceipt::blank(Provider::Claude, "r".into())
    };
    let kept = json!({"fingerprint": "f", "receipt": receipt});
    atomic_json(&fixture.receipts().join("start-Claude-r.json"), &kept).unwrap();
    drivers.archive("claude", &asked);
    assert_eq!(claude.commands(), [["stop", JOB]]);
}

#[test]
fn a_timed_out_stop_is_retried_only_while_the_same_job_is_idle() {
    let fixture = StartFixture::new();
    let (drivers, claude, path) = drivers(&fixture, "timeout-once");
    job_runs(&path, "idle");
    drivers.release(Provider::Claude, SESSION).unwrap();
    assert_eq!(claude.commands(), [["stop", JOB], ["stop", JOB]]);
    assert!(!path.exists());
}

#[test]
fn takeover_preserves_the_first_origin_and_checks_the_folder_before_release() {
    let fixture = StartFixture::new();
    let (drivers, _, _) = drivers(&fixture, "");
    let mut s = session(&fixture.home().join("gone"));
    s.client = Some("codex".into());
    assert_eq!(drivers.take(Provider::Codex, &s).0, Came::Done);
    s.client = Some("codex-desktop".into());
    assert_eq!(drivers.take(Provider::Codex, &s).0, Came::Done);
    let note = record::read(&drivers.receipts, Provider::Codex, SESSION).unwrap();
    assert_eq!(note.origin.as_deref(), Some("codex"));
    assert!(matches!(
        drivers.hand_back(Provider::Codex, &s).0,
        Came::Refused { .. }
    ));
    assert!(drivers.taken_over(Provider::Codex, SESSION));
}

#[cfg(unix)]
mod unix {
    use super::*;
    #[test]
    fn trusted_claude_manager_resumes_in_its_folder() {
        let fixture = StartFixture::new();
        let folder = fixture.home().join(".agenthud/workspaces/manager");
        private_dir(&folder).unwrap();
        let clients = LocalClients::new(
            LocalClientPaths {
                claude_channel: fixture.root.join("claude-channel"),
                codex_data: fixture.config().codex_data,
                receipts: fixture.receipts(),
            },
            vec![],
        )
        .unwrap();
        clients.set_manager_folders(vec![(Provider::Claude, SESSION.into(), folder.clone())]);
        let old = session(&fixture.home().join("project"));
        atomic_json(
            &fixture.home().join(".claude.json"),
            &json!({"projects":{(folder.to_str().unwrap()):{"hasTrustDialogAccepted":true}}}),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        let config = fixture.config();
        let script = config.claude_executable.as_ref().unwrap();
        fs::write(
            script,
            r#"#!/bin/sh
if [ "$1" = "--version" ]; then echo "99.0.0"; exit 0; fi
printf '%s\n' "$@" > resume-arguments
read -r init
echo '{"type":"control_response","response":{"request_id":"init","subtype":"success"}}'
while read -r line; do :; done
"#,
        )
        .unwrap();
        fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
        let starts = SessionStarts::new(config, fixture.receipts()).unwrap();
        let native = SessionDrivers::new(&clients, &starts);
        let (came, taken) = native.take(Provider::Claude, &old);
        assert_eq!(came, Came::Done);
        assert_eq!(taken.unwrap().hold, Hold::Ours);
        let args = fs::read_to_string(folder.join("resume-arguments")).unwrap();
        assert!(
            args.starts_with(&format!("-p\n--resume\n{SESSION}\n")),
            "{args}"
        );
        native.release(Provider::Claude, SESSION).unwrap();
    }
}
