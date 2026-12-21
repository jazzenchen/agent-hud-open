//! A message to a thread nothing holds, on a computer without the Codex
//! desktop app: nobody would take it from the queue, so it runs in a
//! `codex exec resume` of its own, which takes the thread's writer lock for
//! the turn and lets it go after. It is started and left to run.
use super::*;
use std::path::PathBuf;

// Shared by transports and session drivers. The watcher covers the gap
// between spawning exec and Codex acquiring its writer lock.
static RUNS: Mutex<Vec<(PathBuf, String, process::Running)>> = Mutex::new(Vec::new());

fn active_runs() -> std::sync::MutexGuard<'static, Vec<(PathBuf, String, process::Running)>> {
    let mut runs = RUNS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    runs.retain(|(_, _, run)| run.active());
    runs
}

pub(in crate::delivery) fn running(data: &Path, thread: &str) -> bool {
    super::managed::current(data, thread).is_some()
        || active_runs()
            .iter()
            .any(|(home, id, _)| home == data && id == thread)
}

/// What a receipt says of a message handed to `codex exec`.
pub(super) const RUNNING: &str = "Codex runs it in the background (codex exec)";

/// Starts `codex exec resume <thread> -` with `text` on its standard input,
/// in the thread's own folder, and returns once it runs.
pub(super) fn run_resumed(
    runner: &dyn process::ProcessRunner,
    route: &QueueRoute,
    data: &Path,
    thread: &str,
    text: &str,
    settings: &[String],
) -> Result<()> {
    let mut environment = route.environment.clone();
    environment.insert("CODEX_HOME".into(), data.to_string_lossy().into_owned());
    let plan = process::CommandPlan {
        executable: route.program()?,
        arguments: arguments_with(thread, settings),
        directory: thread_folder(data, thread),
        environment,
        timeout: Duration::from_secs(1),
    };
    // It prints into files with no name left, so it works on past the app.
    let launched = runner.launch_printing(&plan, text, &std::env::temp_dir())?;
    active_runs().push((data.to_owned(), thread.to_owned(), launched.running()));
    Ok(())
}

/// `codex exec resume`'s arguments: the thread, and its prompt read from
/// standard input (`-`). A folder outside Git is no reason to refuse here:
/// the thread already runs in it.
pub(super) fn arguments(thread: &str) -> Vec<String> {
    ["exec", "resume", "--skip-git-repo-check", thread, "-"]
        .map(String::from)
        .to_vec()
}

/// [`arguments`] with `settings` (`settings`) before the thread.
pub(super) fn arguments_with(thread: &str, settings: &[String]) -> Vec<String> {
    let mut arguments = arguments(thread);
    let at = arguments.len() - 2;
    arguments.splice(at..at, settings.iter().cloned());
    arguments
}

/// What `request` names for its turn, as `codex exec resume` takes it: the
/// model (`-m`), the thinking level and the sandbox of its permission level
/// (`-c`), for that run alone; `config.toml` is untouched. `codex exec`
/// asks for no approval whatever it is told (tried 2026-12-12: it ran with
/// `approval_policy` never), so a level's sandbox is what holds it.
pub(super) fn settings(request: &SendRequest) -> Vec<String> {
    let mut settings = Vec::new();
    if let Some(model) = &request.model {
        settings.extend(["-m".into(), model.clone()]);
    }
    if let Some(effort) = &request.reasoning_effort {
        settings.extend([
            "-c".into(),
            format!("model_reasoning_effort={}", toml_text(effort)),
        ]);
    }
    if let Some((_, sandbox)) = super::model_list::preset(request.permission.as_deref()) {
        settings.extend(["-c".into(), format!("sandbox_mode={}", toml_text(sandbox))]);
    }
    settings
}

/// `value` as a TOML string, as `-c` reads it.
fn toml_text(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// The folder `thread` works in, as Codex's state database keeps it, where
/// it is still there.
fn thread_folder(data: &Path, thread: &str) -> Option<PathBuf> {
    use rusqlite::{Connection, OpenFlags};
    let connection = Connection::open_with_flags(
        data.join("state_5.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    let _ = connection.busy_timeout(Duration::from_millis(50));
    let folder: String = connection
        .query_row("SELECT cwd FROM threads WHERE id = ?1", [thread], |row| {
            row.get(0)
        })
        .ok()?;
    Some(PathBuf::from(folder)).filter(|folder| folder.is_dir())
}
