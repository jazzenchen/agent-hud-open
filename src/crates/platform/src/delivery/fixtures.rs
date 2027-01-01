//! Test doubles for session starts: a Claude Code that runs no process, and a
//! home folder under the system temp directory with one trusted project.
use super::process::{CommandPlan, Launched, ProcessOutput, ProcessRunner};
use super::*;
use serde_json::{json, Value};
use std::fs;

pub const JOB: &str = "abcdef12";
pub const SESSION: &str = "11111111-2222-4333-8444-555555555555";
pub const REQUEST: &str = "22222222-3333-4444-8555-666666666666";
const PID: u32 = 4242;

/// What a launched client does in a test, in place of running: given the
/// plan and its input, how it ended, or `None` while it still runs.
pub type FakeLaunch = Box<dyn Fn(&CommandPlan, &str) -> Option<ProcessOutput> + Send + Sync>;

/// What a command that is run to its end answers in a test.
pub type FakeRun = Box<dyn Fn(&CommandPlan) -> ProcessOutput + Send + Sync>;

/// Answers `claude --bg` and `claude stop` the way Claude Code 2.1.300 does on
/// disk: a job state file, and a registry entry while its process lives. A
/// launched client (Pi, OpenCode, Antigravity) does what `on_launch` says,
/// and any other command answers what `on_run` does.
pub struct FakeClaude {
    claude_config: PathBuf,
    pub calls: Mutex<Vec<Vec<String>>>,
    pub opened: Mutex<Vec<String>>,
    pub on_open: Mutex<Option<Box<dyn Fn() + Send>>>,
    /// Each launch: its plan and its input.
    pub launches: Mutex<Vec<(CommandPlan, String)>>,
    pub on_launch: Mutex<Option<FakeLaunch>>,
    /// What a client launched with `launch_printing` has printed.
    pub prints: Mutex<String>,
    pub on_run: Mutex<Option<FakeRun>>,
}
impl FakeClaude {
    pub fn new(claude_config: PathBuf) -> Self {
        Self {
            claude_config,
            calls: Mutex::new(Vec::new()),
            opened: Mutex::new(Vec::new()),
            on_open: Mutex::new(None),
            launches: Mutex::new(Vec::new()),
            on_launch: Mutex::new(None),
            prints: Mutex::new(String::new()),
            on_run: Mutex::new(None),
        }
    }
    pub fn launches(&self) -> Vec<(CommandPlan, String)> {
        self.launches.lock().unwrap().clone()
    }
    fn state_file(&self) -> PathBuf {
        self.claude_config.join("jobs").join(JOB).join("state.json")
    }
    fn registry_file(&self) -> PathBuf {
        self.claude_config
            .join("sessions")
            .join(format!("{PID}.json"))
    }
    /// Where the job's turn is: the job state and, while its process runs,
    /// the registry status (`None` once the process is gone).
    pub fn set_turn(&self, state: &str, status: Option<&str>) {
        atomic_json(
            &self.state_file(),
            &json!({"state":state,"sessionId":SESSION,"daemonShort":JOB,"template":"bg"}),
        )
        .unwrap();
        match status {
            Some(status) => self.set_registry("bg", status),
            None => {
                let _ = fs::remove_file(self.registry_file());
            }
        }
    }
    pub fn set_registry(&self, kind: &str, status: &str) {
        atomic_json(
            &self.registry_file(),
            &json!({"pid":PID,"sessionId":SESSION,"kind":kind,"status":status}),
        )
        .unwrap();
    }
    pub fn ran(&self, first: &str) -> usize {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|call| {
                let skip = if call.first().map(String::as_str) == Some("--permission-mode") {
                    2
                } else {
                    0
                };
                call.get(skip).map(String::as_str) == Some(first)
            })
            .count()
    }
    pub fn opened(&self) -> Vec<String> {
        self.opened.lock().unwrap().clone()
    }
}
impl ProcessRunner for FakeClaude {
    fn run(&self, plan: &CommandPlan) -> Result<ProcessOutput> {
        self.calls.lock().unwrap().push(plan.arguments.clone());
        let output = |code: i32, stdout: String| ProcessOutput {
            code: Some(code),
            stdout: stdout.into_bytes(),
            stderr: Vec::new(),
            timed_out: false,
        };
        // A start names its permission level first, as Claude Code takes it.
        let mut arguments = plan.arguments.as_slice();
        while let [option, _, rest @ ..] = arguments {
            if !matches!(
                option.as_str(),
                "--permission-mode" | "--append-system-prompt"
            ) {
                break;
            }
            arguments = rest;
        }
        // As Claude Code 2.1.341 refuses a background job in Bypass
        // permissions before the person accepted its warning once.
        let consented = fs::read(self.claude_config.join("settings.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|settings| settings["skipDangerousModePermissionPrompt"] == true);
        if !consented
            && plan.arguments.iter().any(|argument| argument == "--bg")
            && plan
                .arguments
                .iter()
                .any(|argument| argument == "bypassPermissions")
        {
            return Ok(ProcessOutput {
                code: Some(1),
                stdout: Vec::new(),
                stderr: b"--bg with bypassPermissions requires accepting the disclaimer first. Run `claude --dangerously-skip-permissions` once interactively.\n".to_vec(),
                timed_out: false,
            });
        }
        match arguments.first().map(String::as_str) {
            Some("--bg") => {
                self.set_turn("working", Some("busy"));
                Ok(output(0, format!("backgrounded · {JOB} · phone-task\n")))
            }
            Some("stop") if arguments.get(1).map(String::as_str) == Some(JOB) => {
                let _ = fs::remove_file(self.registry_file());
                let mut state = fs::read(self.state_file())
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                    .unwrap_or_else(|| json!({}));
                state["state"] = json!("stopped");
                atomic_json(&self.state_file(), &state).unwrap();
                Ok(output(0, String::new()))
            }
            _ => Ok(match &*self.on_run.lock().unwrap() {
                Some(answer) => answer(plan),
                None => output(1, String::new()),
            }),
        }
    }
    fn open(&self, uri: &str) -> Result<()> {
        self.opened.lock().unwrap().push(uri.into());
        if let Some(open) = self.on_open.lock().unwrap().as_ref() {
            open();
        }
        Ok(())
    }
    fn launch(&self, plan: &CommandPlan, input: &str) -> Result<Launched> {
        self.launches
            .lock()
            .unwrap()
            .push((plan.clone(), input.into()));
        let launched = Launched::default();
        if let Some(ended) = self
            .on_launch
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|act| act(plan, input))
        {
            launched.end(ended);
        }
        Ok(launched)
    }
    fn launch_printing(
        &self,
        plan: &CommandPlan,
        input: &str,
        _folder: &std::path::Path,
    ) -> Result<Launched> {
        let launched = self.launch(plan, input)?;
        launched.print(self.prints.lock().unwrap().as_bytes());
        Ok(launched)
    }
}

/// A home folder with Claude Code's settings trusting `~/project`, and an
/// applications folder that holds whichever desktop apps a test installs.
pub struct StartFixture {
    pub root: PathBuf,
    pub fake: Arc<FakeClaude>,
}
impl StartFixture {
    pub fn new() -> Self {
        let root = host::fixture_root().join(format!(
            "starts-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..12]
        ));
        let home = root.join("home");
        // The fake home holds a private trust file. On elevated Windows a
        // plain directory can belong to Administrators instead of the user.
        crate::os::private_directory(&home).unwrap();
        fs::create_dir_all(home.join("project")).unwrap();
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::create_dir_all(root.join("Applications")).unwrap();
        fs::write(
            home.join(".claude.json"),
            serde_json::to_vec(
                &json!({"projects":{super::starts::claude_key(&home):{"hasTrustDialogAccepted":true}}}),
            )
            .unwrap(),
        )
        .unwrap();
        // Codex is looked for again when its path is gone, which would find
        // whatever this computer has; a stand-in keeps the fixture's own.
        let codex = Self::codex_at(&root);
        crate::os::private_directory(codex.parent().unwrap()).unwrap();
        crate::os::stand_in_executable(&codex).unwrap();
        let fake = Arc::new(FakeClaude::new(home.join(".claude")));
        Self { root, fake }
    }
    fn codex_at(root: &std::path::Path) -> PathBuf {
        root.join(format!("bin/codex{}", std::env::consts::EXE_SUFFIX))
    }
    pub fn home(&self) -> PathBuf {
        self.root.join("home")
    }
    pub fn receipts(&self) -> PathBuf {
        self.root.join("receipts")
    }
    pub fn config(&self) -> StartConfig {
        StartConfig {
            home: self.home(),
            claude_config: self.home().join(".claude"),
            codex_data: self.home().join(".codex"),
            // Never executed: the fake runner answers instead.
            claude_executable: Some(self.root.join("bin/claude")),
            codex_executable: Some(Self::codex_at(&self.root)),
            antigravity_executable: None,
            claude_desktop: false,
            codex_desktop: false,
            task_root: self.root.join("tasks"),
            environment: Default::default(),
        }
    }
    /// Installs or removes an app in the fixture's two application folders:
    /// `name` in the system one, or with `user` in `~/Applications`.
    pub fn install(&self, name: &str, user: bool, installed: bool) {
        let folder = if user {
            self.home().join("Applications")
        } else {
            self.root.join("Applications")
        };
        if installed {
            fs::create_dir_all(folder.join(name)).unwrap();
        } else {
            let _ = fs::remove_dir_all(folder.join(name));
        }
    }
    /// A previous managed start, recorded through the same driver as a live start.
    pub fn managed_acp(&self, clients: &LocalClients, provider: Provider, raw: &str) {
        clients
            .acp()
            .unwrap()
            .started(provider, raw, &self.home().join("project"))
            .unwrap();
    }
    pub fn starts(&self) -> SessionStarts {
        let mut starts =
            SessionStarts::with_runner(self.config(), self.receipts(), self.fake.clone()).unwrap();
        starts.set_application_folders(vec![
            self.root.join("Applications"),
            self.home().join("Applications"),
        ]);
        // Neither Pi nor OpenCode, whatever this computer has.
        starts.set_commands(Default::default());
        starts
    }
    /// The session list a collector reports: one Claude session in the project.
    pub fn sessions(&self) -> Vec<Value> {
        vec![
            json!({"id":"33333333-4444-4555-8666-777777777777","source":"claude","cwd":self.home().join("project"),"updatedAt":"2026-10-21T10:00:00Z","parentId":null}),
        ]
    }
    pub fn request(&self) -> StartRequest {
        StartRequest {
            images: Vec::new(),
            provider: Provider::Claude,
            request_id: REQUEST.into(),
            text: "Look at the failing test".into(),
            folder: "~/project".into(),
            title: None,
            model: None,
            reasoning_effort: None,
            app: None,
            permission: None,
        }
    }
    pub fn saved_receipt(&self) -> StartReceipt {
        let bytes = fs::read(self.receipts().join(format!("start-Claude-{REQUEST}.json"))).unwrap();
        serde_json::from_value(serde_json::from_slice::<Value>(&bytes).unwrap()["receipt"].clone())
            .unwrap()
    }
}
impl Default for StartFixture {
    fn default() -> Self {
        Self::new()
    }
}
impl Drop for StartFixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[cfg(test)]
impl LocalClients {
    /// Wake tests start with a message already in the stop-hook mailbox.
    /// Kimi has no Windows stop hook. Seed that prior state there without
    /// claiming that a new Windows send can enqueue a message.
    pub(crate) fn queue_for_wake(&self, request: SendRequest) -> Result<Receipt> {
        use super::journal::{digest, write_attempt, Attempt};
        assert_eq!(request.provider, Provider::Kimi);
        if takes_messages_on(request.provider.as_str(), crate::os::OS) {
            return self.send(request);
        }
        let now = SystemTime::now();
        let key = hook_session_key(request.provider, &request.session_id).unwrap();
        let file = self.attempt_path(request.provider, &request.session_id, &request.request_id);
        let state = self
            .hook_channel()
            .leave_asked(&key, &request, By::Agent, now)?;
        let attempt = Attempt {
            trace: Some(lifecycle::Trace::new(&request.text, None, millis(now))),
            fingerprint: digest(&serde_json::to_vec(&request).unwrap()),
            receipt: Receipt {
                provider: request.provider,
                session_id: request.session_id,
                client_request_id: format!("agent-hud:{}", request.request_id),
                request_id: request.request_id,
                thread_id: None,
                turn_id: None,
                channel: None,
                owner_client_id: None,
                state,
                at_ms: millis(now),
                reason: None,
            },
            settled: false,
        };
        write_attempt(&file, &attempt, true)?;
        Ok(attempt.receipt)
    }
}
