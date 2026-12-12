//! Claude Code: who holds a session, by its process registry, and opening it
//! as a background job of Claude Code's own, which `claude attach` opens in a
//! terminal. The job is Claude Code's, not Agent HUD's: nothing is noted, and
//! who has the session is only ever read from the registry.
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
//! a session whose own folder is gone (a worktree removed since) is opened in
//! the folder its conversation was started in (`job_folder`).
use super::super::commands::plan;
use super::*;
use agent_hud_agents::claude::processes::background;
use std::time::Instant;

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
}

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
        })
        .collect()
}

pub(super) fn hold(starts: &SessionStarts, session: &str) -> Option<Hold> {
    if !valid_uuid(session) {
        return None;
    }
    let processes = live(&starts.config.claude_config, session);
    // A program the person has it open in comes before a job.
    let Some(process) = processes
        .iter()
        .min_by_key(|process| (process.background, &process.entrypoint))
    else {
        return Some(Hold::Free);
    };
    Some(if process.background {
        in_background(process.job.clone())
    } else if process.entrypoint == "claude-desktop" {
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

/// The folder session `session`'s conversation was started in: the first one
/// its conversation file names. Claude Code keeps that file under `projects`
/// in a folder named after it with the separators lost, so the name alone
/// does not give the folder back.
fn started_in(claude_config: &Path, session: &str) -> Option<PathBuf> {
    use std::io::BufRead;
    let file = fs::read_dir(claude_config.join("projects"))
        .ok()?
        .flatten()
        .map(|entry| entry.path().join(format!("{session}.jsonl")))
        .find(|file| file.is_file())?;
    // Its first lines say how it was opened; a folder follows within a few.
    std::io::BufReader::new(fs::File::open(file).ok()?)
        .lines()
        .take(64)
        .map_while(|line| line.ok())
        .find_map(|line| {
            let line = serde_json::from_str::<Value>(&line).ok()?;
            line["cwd"].as_str().map(PathBuf::from)
        })
}

/// The folder a takeover's job starts in: the session's own (`folder`) while
/// it is there, else the one its conversation was started in. No process
/// starts in a folder that is gone, and a session outlives the worktree it
/// worked in.
fn job_folder(claude_config: &Path, session: &str, folder: &Path) -> Result<PathBuf> {
    if folder.is_dir() {
        return Ok(folder.to_path_buf());
    }
    started_in(claude_config, session)
        .filter(|began| began.is_dir())
        .ok_or_else(|| {
            Failure::Unavailable(format!(
                "The session's folder is gone: {}",
                folder.display()
            ))
        })
}

/// Opens `session` as a background job; answers where it stands then.
pub(super) fn take(starts: &SessionStarts, session: &str, folder: &Path) -> Result<Hold> {
    let executable = starts
        .config
        .claude()
        .ok_or_else(|| Failure::Unavailable(super::super::clients::CLAUDE_CLI_NEEDED.into()))?;
    let folder = job_folder(&starts.config.claude_config, session, folder)?;
    let run = |arguments: Vec<String>, directory: Option<&Path>| {
        starts
            .runner
            .run(&plan(&starts.config, &executable, arguments, directory, 30))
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
        !live(&starts.config.claude_config, session).is_empty()
    });
    Ok(in_background(Some(job)))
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

/// Stops the background job that has `session`, so that the desktop app or a
/// terminal can open it. The conversation and the job stay with Claude Code.
/// Nothing to do while no job has it; refused while its turn runs or waits
/// for the person, which stopping would end.
pub(super) fn hand_back(starts: &SessionStarts, session: &str) -> Result<()> {
    let config = &starts.config.claude_config;
    let jobs: Vec<Process> = live(config, session)
        .into_iter()
        .filter(|process| process.background)
        .collect();
    if jobs.is_empty() {
        return Ok(());
    }
    if jobs.iter().any(|process| process.busy) {
        return Err(Failure::Rejected("The session's turn has not ended".into()));
    }
    let executable = starts
        .config
        .claude()
        .ok_or_else(|| Failure::Unavailable(super::super::clients::CLAUDE_CLI_NEEDED.into()))?;
    for job in jobs.into_iter().filter_map(|process| process.job) {
        // A job that stopped already answers with an error; the wait decides.
        let stopped = starts.runner.run(&plan(
            &starts.config,
            &executable,
            vec!["stop".into(), job],
            None,
            30,
        ))?;
        if stopped.timed_out {
            return Err(Failure::TimedOut);
        }
    }
    if !wait(Duration::from_secs(10), || live(config, session).is_empty()) {
        return Err(Failure::TimedOut);
    }
    Ok(())
}
