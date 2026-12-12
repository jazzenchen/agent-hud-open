//! Claude Code: who holds a session, by its process registry, and taking it
//! over as a background job that `claude attach` opens in a terminal.
//!
//! Tried on 2026-12-12 (2.1.341): `claude --bg --resume <id>` with no words
//! resumes an idle session under the same id ("idle — send a prompt to
//! start"); while another process has it, it starts a copy instead, which
//! Agent HUD stops and removes. A session that was a background job before
//! keeps that job's options, so its old job is removed first (`claude rm`).
//! `claude --resume <id>` in a terminal attaches to the job, and the desktop
//! app refuses a session a job holds (`session_held_by_background`), so
//! neither writes beside it.
//!
//! Tried on 2026-12-12 (2.1.346): Claude Code finds a conversation by its id
//! from any folder it trusts, and goes on in the same conversation file; so
//! a session whose own folder is gone (a worktree removed since) is taken in
//! the folder its conversation was started in (`job_folder`).
use super::super::commands::plan;
use super::super::handoff::job_state;
use super::*;

/// The live processes of `session`, by Claude Code's registry: each one's
/// `kind` (`interactive`, `bg`…) and `entrypoint` (`cli`, `claude-desktop`).
fn live(claude_config: &Path, session: &str) -> Vec<(String, String)> {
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
        .map(|value| {
            let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
            (text("kind"), text("entrypoint"))
        })
        .collect()
}

/// The background jobs Claude Code keeps for `session`, live or stopped,
/// by their folders under `jobs`.
fn jobs(claude_config: &Path, session: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(claude_config.join("jobs")) else {
        return Vec::new();
    };
    let mut jobs: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|job| valid_name(job))
        .filter(|job| read_json(&job_state(claude_config, job))["sessionId"] == session)
        .collect();
    jobs.sort();
    jobs
}

pub(super) fn hold(starts: &SessionStarts, session: &str) -> Option<Hold> {
    if !valid_uuid(session) {
        return None;
    }
    let config = &starts.config.claude_config;
    let processes = live(config, session);
    let note = record::read(&starts.receipts, Provider::Claude, session);
    let background = |kind: &str| matches!(kind, "bg" | "daemon" | "daemon-worker");
    if let Some(note) = note {
        if !processes.is_empty() && processes.iter().all(|(kind, _)| background(kind)) {
            return Some(Hold::Ours { job: note.job });
        }
        // Its job ended, or another program took the session since: the
        // note no longer says anything.
        record::remove(&starts.receipts, Provider::Claude, session);
    }
    let Some((kind, entrypoint)) = processes.first() else {
        return Some(Hold::Free);
    };
    let holder = if entrypoint == "claude-desktop" {
        Holder::ClaudeDesktop
    } else if background(kind) {
        Holder::ClaudeBackground
    } else {
        Holder::ClaudeTerminal
    };
    Some(Hold::Held { holder, name: None })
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

pub(super) fn take(starts: &SessionStarts, session: &str, folder: &Path) -> Result<()> {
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
    // An old job of this session would keep its own options and run a copy.
    for job in jobs(&starts.config.claude_config, session) {
        run(vec!["rm".into(), job], None)?;
    }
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
    record::write(&starts.receipts, Provider::Claude, session, Some(&job))
}

pub(super) fn hand_back(starts: &SessionStarts, session: &str) -> Result<()> {
    let Some(note) = record::read(&starts.receipts, Provider::Claude, session) else {
        return Ok(());
    };
    let executable = starts
        .config
        .claude()
        .ok_or_else(|| Failure::Unavailable(super::super::clients::CLAUDE_CLI_NEEDED.into()))?;
    if let Some(job) = note.job.filter(|job| valid_name(job)) {
        let run = |verb: &str| {
            starts.runner.run(&plan(
                &starts.config,
                &executable,
                vec![verb.into(), job.clone()],
                None,
                30,
            ))
        };
        // A job that stopped already answers with an error; the wait decides.
        let stopped = run("stop")?;
        if stopped.timed_out {
            return Err(Failure::TimedOut);
        }
        let mut gone = false;
        for attempt in 0..40 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(250));
            }
            if live(&starts.config.claude_config, session).is_empty() {
                gone = true;
                break;
            }
        }
        if !gone {
            return Err(Failure::TimedOut);
        }
        // Off Claude Code's list of background sessions; the conversation
        // stays, and `claude --resume` or the desktop app opens it.
        let _ = run("rm");
    }
    record::remove(&starts.receipts, Provider::Claude, session);
    Ok(())
}
