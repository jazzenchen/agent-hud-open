//! Takeover uses a managed stream in trusted projects on supported Claude
//! Code versions. Other clients retain Claude's own background jobs. Only
//! the owner of the stream may use it or release it.
//! Archiving is the Claude app's (`archive`).
//!
//! Tried on 2026-12-13 (2.1.337, 2.1.341, 2.1.346): `claude --bg --resume
//! <id>` with no words wakes the session under its own id ("idle — send a
//! prompt to start"), with the options it had as a job before. Its process is
//! in the registry 0.1-0.2 s after the command ends. `claude stop` lets go of
//! it and keeps the job, which the same command wakes again; `claude rm`,
//! which also deletes a worktree of the session's, is never needed. While
//! another process has the session, the command starts a copy instead, which
//! Agent HUD stops and removes. `claude --resume <id>` in a terminal attaches
//! to the job, and the desktop app refuses a session a job holds
//! (`session_held_by_background`), so neither writes beside it.
//!
//! Tried on 2026-12-12 (2.1.346): Claude Code finds a conversation by its id
//! from any folder it trusts, and goes on in the same conversation file; so
//! the job starts in the folder the session belongs to, while that is there
//! (`folder::job_folder`). Where Claude Code would not start it, the process
//! the person has the session in is never ended for it (`may_seize`).
use super::super::driver::{
    record, Along, Came, Hold, Holder, Ours, Seize, SessionRef, WayIn, HELD,
};
use super::super::process::ProcessRunner;
use super::super::starts::{plan, read_json, started_jobs, StartConfig, CLAUDE_CLI_NEEDED};
use super::folder::{job_folder, trusted};
use super::*;
use agent_hud_agents::claude::processes::background;
use std::{fs, path::Path, time::Instant};

/// How long a job just started may take to be in the registry.
const REGISTERED_WITHIN: Duration = Duration::from_secs(5);

/// A live process that has a session, by Claude Code's registry.
struct Process {
    /// `interactive`, `bg`…
    background: bool,
    /// `cli`, `claude-desktop`…
    entrypoint: String,
    /// The background job it runs, where it is one's.
    job: Option<String>,
    /// Whether it says a turn runs or waits for the person (`busy`, `shell`,
    /// `waiting`). One just started says nothing at first.
    busy: bool,
    pid: i32,
    /// Whether it says itself that nothing runs, and has for `SETTLED`: a
    /// message it had queued would have begun the next turn by then.
    idle: bool,
}

impl Process {
    /// Whether the person has the session in a process that runs it alone: a
    /// terminal's, or the one the Claude app keeps for that session. An
    /// editor's, a script's or an SDK's is left to it.
    fn alone(&self) -> bool {
        match self.entrypoint.as_str() {
            "cli" => crate::os::terminal_io(self.pid),
            "claude-desktop" => true,
            _ => false,
        }
    }
}

/// How long a session has to be idle before its process may be ended.
const SETTLED: Duration = Duration::from_secs(2);

fn live(claude_config: &Path, session: &str) -> Vec<Process> {
    let Ok(entries) = fs::read_dir(claude_config.join("sessions")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .map(|path| read_json(&path))
        .filter(|value| value["sessionId"] == session)
        .filter(|value| {
            // A file a killed process left: its pid no longer runs.
            value["pid"]
                .as_i64()
                .and_then(|pid| i32::try_from(pid).ok())
                .is_some_and(|pid| crate::os::process_runs(pid, None))
        })
        .map(|value| Process {
            background: background(value["kind"].as_str()),
            entrypoint: value["entrypoint"].as_str().unwrap_or_default().into(),
            job: value["jobId"]
                .as_str()
                .filter(|job| valid_name(job))
                .map(str::to_owned),
            busy: value["status"]
                .as_str()
                .is_some_and(|status| status != "idle"),
            pid: value["pid"]
                .as_i64()
                .and_then(|pid| i32::try_from(pid).ok())
                .unwrap_or_default(),
            idle: value["status"] == "idle"
                && value["statusUpdatedAt"].as_u64().is_none_or(|at| {
                    millis(SystemTime::now()).saturating_sub(at) >= SETTLED.as_millis() as u64
                }),
        })
        .collect()
}

/// Claude Code's sessions and the Claude app's, which are the same ones.
pub(in crate::delivery) struct SessionDriver {
    config: StartConfig,
    /// Where the takeovers are noted, beside the start receipts.
    receipts: PathBuf,
    runner: Arc<dyn ProcessRunner>,
    /// The folder the plugin in the app's sessions shares with Agent HUD.
    pub(super) channel: crate::claude_plugin::ClaudeChannel,
    managed: Arc<managed::Pool>,
    manager_folders: Arc<crate::delivery::manager_folders::ManagerFolders>,
}

impl SessionDriver {
    fn eligibility(&self, session: &str, processes: &[Process]) -> Seize {
        use crate::claude_plugin::{enabled, installed};
        let config = &self.config.claude_config;
        let ready = || {
            self.config.claude().is_some() && installed(config) && enabled(config).unwrap_or(true)
        };
        // Binding a manager is never permission to end another writer.
        if !valid_uuid(session)
            || !matches!(
                self.manager_folders.get(Provider::Claude, session),
                Ok(None)
            )
        {
            return Seize::No;
        }
        let sleeping_worker = matches!(processes, [p] if !p.background && p.idle
            && p.entrypoint == "claude-desktop-3p"
            && self.channel.asleep(session, SystemTime::now())
            && crate::os::desktop_resumes(p.pid, session));
        let ends = crate::os::ENDS_PROCESSES
            && (sleeping_worker
                || processes
                    .iter()
                    .all(|process| !process.background && process.alone()));
        let starts =
            || job_folder(config, session, None).is_ok_and(|folder| trusted(&self.config, &folder));
        let free = processes.is_empty();
        if !(free || ends) || !ready() || !(free || starts()) {
            Seize::No
        } else if processes.iter().all(|process| process.idle) {
            Seize::Now
        } else {
            Seize::AfterTurn
        }
    }

    pub fn new(
        config: StartConfig,
        receipts: PathBuf,
        runner: Arc<dyn ProcessRunner>,
        channel: crate::claude_plugin::ClaudeChannel,
        managed: Arc<managed::Pool>,
        manager_folders: Arc<crate::delivery::manager_folders::ManagerFolders>,
    ) -> Self {
        Self {
            config,
            receipts,
            runner,
            channel,
            managed,
            manager_folders,
        }
    }
    pub(super) fn claude_config(&self) -> &Path {
        &self.config.claude_config
    }
    /// Claude Code's command line, which a background job needs.
    fn executable(&self) -> Result<PathBuf> {
        let found = self.config.claude();
        found.ok_or_else(|| Failure::Unavailable(CLAUDE_CLI_NEEDED.into()))
    }
}

impl crate::delivery::driver::SessionDriver for SessionDriver {
    fn holder(&self, session: &str) -> Option<Hold> {
        if self.managed.owns(session) {
            return Some(Hold::Ours);
        }
        hold(&self.config.claude_config, session)
    }
    fn ours(&self, session: &str) -> Ours {
        if self.managed.owns(session) {
            return if self.managed.turn(session).is_some() {
                Ours::Busy
            } else {
                Ours::Idle
            };
        }
        let job = live(&self.config.claude_config, session)
            .into_iter()
            .find(|process| process.background);
        let started = || {
            record::noted(&self.receipts, Provider::Claude, session)
                || started_jobs(&self.receipts)
                    .iter()
                    .any(|started| started == session)
        };
        match job {
            Some(job) if started() => match job.busy {
                true => Ours::Busy,
                false => Ours::Idle,
            },
            _ => Ours::No,
        }
    }
    /// The Claude app does it, for the person who uses it.
    fn asks_for_a_person(&self) -> bool {
        true
    }
    fn way_in(&self) -> Option<WayIn> {
        Some(WayIn::ClaudeSession)
    }
    fn along(&self) -> Along {
        self.app_archives(&[])
    }
    fn along_session(&self, session: &SessionRef) -> Along {
        self.app_archives(std::slice::from_ref(session))
    }
    fn archive(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.ask_app(sessions, true)
    }
    fn restore(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.ask_app(sessions, false)
    }
    /// Not without what a background job needs to take the message: Claude
    /// Code's command line, and Agent HUD's plugin on in it. A process is
    /// ended only where Claude Code starts the job in the session's folder:
    /// else the message goes into that process, as it does with no takeover.
    fn may_seize(&self, session: &str) -> Seize {
        if self.managed.owns(session) {
            return Seize::No;
        }
        self.eligibility(session, &live(&self.config.claude_config, session))
    }
    /// Tried on 2026-12-14 (2.1.346): Claude Code ends on a SIGTERM within a
    /// second, gives the terminal back and prints the command that resumes
    /// the session; the Claude app goes on without the process, and notes its
    /// exit. The same session then opens as a background job.
    fn end_holder(&self, session: &str) -> Result<()> {
        let config = &self.config.claude_config;
        let processes = live(config, session);
        if self.eligibility(session, &processes) != Seize::Now {
            return Err(Failure::Rejected(format!("{HELD}: a turn runs")));
        }
        for process in processes {
            crate::os::end_process(process.pid)?;
        }
        match wait(Duration::from_secs(10), || live(config, session).is_empty()) {
            true => Ok(()),
            false => Err(Failure::TimedOut),
        }
    }
    fn runs_there(&self) -> bool {
        true
    }
    /// A job of Claude Code's starts in the folder the session belongs to
    /// while it is still there (`job_folder`).
    fn take(&self, session: &SessionRef) -> Result<Hold> {
        let hold = self.take_in(&session.id, session.folder.as_deref())?;
        // Without it the job would only outlive an archive.
        if let Err(error) = record::taken(&self.receipts, Provider::Claude, session) {
            self.release(&session.id)?;
            return Err(error);
        }
        Ok(hold)
    }
    fn release(&self, session: &str) -> Result<bool> {
        let stopped = self.managed.release(session)? || self.stop_job(session)?;
        record::remove(&self.receipts, Provider::Claude, session);
        Ok(stopped)
    }
}

fn hold(claude_config: &Path, session: &str) -> Option<Hold> {
    if !valid_uuid(session) {
        return None;
    }
    let processes = live(claude_config, session);
    // A program the person has it open in comes before a job.
    let Some(process) = processes
        .iter()
        .min_by_key(|process| (process.background, &process.entrypoint))
    else {
        return Some(Hold::Free);
    };
    Some(if process.background {
        in_background(process.job.clone())
    } else if agent_hud_agents::split::of_log("claude", Some(&process.entrypoint))
        == agent_hud_agents::split::CLAUDE_DESKTOP
    {
        Hold::held(Holder::ClaudeDesktop, None)
    } else {
        Hold::held(Holder::ClaudeTerminal, None)
    })
}

/// A session a background job of Claude Code's has.
fn in_background(job: Option<String>) -> Hold {
    Hold::Held {
        holder: Holder::ClaudeBackground,
        name: None,
        job,
    }
}

/// The job id `claude --bg` printed ("backgrounded · 29eb4d0a").
fn printed_job(printed: &str) -> Option<String> {
    printed
        .lines()
        .filter(|line| line.contains("backgrounded"))
        .flat_map(|line| line.split(|c: char| c.is_whitespace() || c == '·'))
        .find(|word| word.len() >= 6 && word.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_owned)
}

impl SessionDriver {
    /// Resume a workspace manager only in its assigned folder, through
    /// Agent HUD's managed writer. Ordinary jobs keep their project folder.
    fn take_in(&self, session: &str, named: Option<&Path>) -> Result<Hold> {
        let executable = self.executable()?;
        let assigned = self.manager_folders.get(Provider::Claude, session)?;
        let manager = assigned.is_some();
        let folder = match assigned {
            Some(folder) => folder,
            None => job_folder(&self.config.claude_config, session, named)?,
        };
        // Print mode does not ask for directory trust. Never start it in a
        // directory Claude has not already trusted. Older installations keep
        // using Claude's background job, with its own trust check.
        let is_trusted = trusted(&self.config, &folder);
        if manager && !is_trusted {
            return Err(Failure::Unavailable(format!(
                "Run `claude` in {} and accept the trust prompt before resuming this manager.",
                folder.display()
            )));
        }
        if is_trusted
            && managed::supported(
                &*self.runner,
                &plan(
                    &self.config,
                    &executable,
                    vec!["--version".into()],
                    Some(&folder),
                    5,
                ),
            )?
        {
            if !live(&self.config.claude_config, session).is_empty() {
                return Err(Failure::Rejected(format!("{HELD}: another process")));
            }
            let command = plan(
                &self.config,
                &executable,
                managed::arguments(session, true),
                Some(&folder),
                30,
            );
            self.managed.start(session, &command)?;
            return Ok(Hold::Ours);
        }
        if manager {
            return Err(Failure::Unavailable(
                "Update Claude Code to resume this manager through Agent HUD.".into(),
            ));
        }
        let run = |arguments: Vec<String>, directory: Option<&Path>| {
            self.runner
                .run(&plan(&self.config, &executable, arguments, directory, 30))
        };
        let output = run(
            vec!["--bg".into(), "--resume".into(), session.to_owned()],
            Some(&folder),
        )?;
        if output.timed_out {
            return Err(Failure::AcceptanceUncertain);
        }
        let printed = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let job = printed_job(&printed);
        if output.code != Some(0) {
            let why = printed
                .lines()
                .map(str::trim)
                .rfind(|line| !line.is_empty())
                .map(|line| line.chars().take(400).collect::<String>())
                .unwrap_or_default();
            return Err(Failure::Rejected(format!(
                "Claude Code refused to resume the session in the background: {why}"
            )));
        }
        let job = job.ok_or(Failure::AcceptanceUncertain)?;
        // Another process took the session meanwhile: Claude Code ran a copy,
        // which is not this session (a job's id begins its session's). Stop it
        // and take it off the list.
        if !session.starts_with(job.as_str()) {
            let _ = run(vec!["stop".into(), job.clone()], None);
            let _ = run(vec!["rm".into(), job], None);
            return Err(Failure::Rejected(format!("{HELD}: another process")));
        }
        // The job runs; its process is in the registry a moment later, and
        // whoever asks next reads it there.
        wait(REGISTERED_WITHIN, || {
            !live(&self.config.claude_config, session).is_empty()
        });
        Ok(in_background(Some(job)))
    }

    /// Stops the background job that has `session`, so that the desktop app or a
    /// terminal can open it. The conversation and the job stay with Claude Code.
    /// Nothing to do while no job has it; refused while its turn runs or waits
    /// for the person, which stopping would end.
    fn stop_job(&self, session: &str) -> Result<bool> {
        let config = &self.config.claude_config;
        let jobs: Vec<Process> = live(config, session)
            .into_iter()
            .filter(|process| process.background)
            .collect();
        if jobs.is_empty() {
            return Ok(false);
        }
        if jobs.iter().any(|process| process.busy) {
            return Err(Failure::Rejected("The session's turn has not ended".into()));
        }
        let executable = self.executable()?;
        for original in jobs {
            let job = original.job.ok_or_else(|| Failure::Unavailable(
                "Claude Code has not reported its background job ID. The session was not released.".into()
            ))?;
            // The CLI may time out even after the daemon accepted stop.
            // Retry only the same idle job, never a replacement writer.
            for attempt in 0..2 {
                let active = || {
                    live(config, session)
                        .into_iter()
                        .find(|p| p.pid == original.pid)
                };
                let Some(current) = active() else { break };
                if current.busy || !current.background || current.job.as_ref() != Some(&job) {
                    return Err(Failure::Rejected("Claude Code changed owner or started a turn. The session was not released.".into()));
                }
                let result = self.runner.run(&plan(
                    &self.config,
                    &executable,
                    vec!["stop".into(), job.clone()],
                    None,
                    15,
                ));
                match result {
                    Ok(_) | Err(Failure::TimedOut) => (),
                    Err(error) => return Err(error),
                }
                if wait(Duration::from_secs(5), || active().is_none()) {
                    break;
                }
                if attempt == 1 {
                    return Err(Failure::Unavailable(format!("Claude Code background job {job} is still running. The session was not released.")));
                }
            }
        }
        if !live(config, session).is_empty() {
            return Err(Failure::Rejected(
                "Another Claude Code process has the session open.".into(),
            ));
        }
        Ok(true)
    }
}

/// Looks until `done` or `within` has passed; whether it was done.
fn wait(within: Duration, done: impl Fn() -> bool) -> bool {
    let began = Instant::now();
    loop {
        if done() {
            return true;
        }
        if began.elapsed() >= within {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
