//! Codex takes a message one way: into its queue (`thread/queue/add`),
//! through a short-lived `codex app-server` (`queue.rs`). The queue is a
//! store every Codex on the computer shares, and whichever Codex holds the
//! thread runs what waits there as a new turn once the thread is idle: the
//! desktop app, a terminal's Codex, another app's. A thread nobody holds is
//! woken in the desktop app. On a computer without the desktop app nothing
//! would ever run it, so a thread nobody holds runs the message in
//! `codex exec resume` instead (`exec.rs`). A turn is never steered or
//! stopped, and a message names no model or settings.
use super::*;
use agent_hud_agents::brand::Kind;
use std::path::Path;

mod exec;
mod model_list;
mod project;
#[cfg(windows)]
mod projects;
mod queue;
mod route;
pub(super) use model_list::{models, persist_started_thread, thread_start};
pub(super) use project::Project;
#[cfg(windows)]
pub(super) use projects::{project_for_folder, projects};
#[cfg(all(test, unix))]
pub(super) use queue::enqueue_through;
#[cfg(all(test, unix))]
pub(super) use route::queue_order;
pub use route::QueueRoute;

/// Agent HUD sends to Codex on every system.
pub(crate) const SUPPORTED: bool = true;
/// A new thread's first message runs in the model of whichever Codex takes
/// it from the queue: none can be named for it.
pub(crate) const MODEL_AT_START: bool = false;
/// What a send may ask for: a message, a new thread, and the queue itself.
pub(crate) const OPERATIONS: &[Operation] =
    &[Operation::Automatic, Operation::Start, Operation::Enqueue];
/// Why a steer or a stop does not go to Codex.
pub(crate) const QUEUE_ONLY: &str = "Codex takes messages only through its queue: they run after the current turn, and a turn can't be stopped from Agent HUD";
/// Why a message naming a model, thinking or permission level does not go.
pub(crate) const NO_CHOICES: &str = "A message to a Codex session runs in the session's own model, thinking and permission level, and can't name others";

/// Host injection point for isolated fixtures or a shared native state adapter.
pub trait CodexTransport: Send + Sync {
    fn deliver(
        &self,
        data: &Path,
        target: &SessionTarget,
        request: &SendRequest,
        timeout: Duration,
    ) -> Result<Receipt>;
    /// `deliver`, for a thread Agent HUD took over (`SessionStarts::
    /// take_over`): it runs in Agent HUD's own `codex exec resume`, never
    /// in the queue, which would wake the desktop app to take it back.
    fn deliver_own(
        &self,
        data: &Path,
        target: &SessionTarget,
        request: &SendRequest,
        timeout: Duration,
    ) -> Result<Receipt> {
        self.deliver(data, target, request, timeout)
    }
}
/// The installed clients, reached through the Codex `queue` names; none
/// where no Codex is installed.
#[derive(Clone, Debug, Default)]
pub struct NativeCodexTransport {
    pub queue: Option<QueueRoute>,
}
impl CodexTransport for NativeCodexTransport {
    fn deliver(
        &self,
        data: &Path,
        target: &SessionTarget,
        request: &SendRequest,
        timeout: Duration,
    ) -> Result<Receipt> {
        deliver(
            &process::NativeProcessRunner,
            data,
            target,
            request,
            timeout,
            self.queue.as_ref(),
        )
    }
    fn deliver_own(
        &self,
        data: &Path,
        target: &SessionTarget,
        request: &SendRequest,
        _timeout: Duration,
    ) -> Result<Receipt> {
        deliver_own(
            &process::NativeProcessRunner,
            data,
            target,
            request,
            self.queue.as_ref(),
        )
    }
}

/// Why Codex does not take `request` at all, before anything is tried.
pub(super) fn refusal(request: &SendRequest) -> Option<Failure> {
    if matches!(request.operation, Operation::Steer | Operation::Interrupt) {
        return Some(Failure::Unsupported(QUEUE_ONLY.into()));
    }
    (request.model.is_some() || request.sets_session())
        .then(|| Failure::Unsupported(NO_CHOICES.into()))
}

/// Hands `request` to its thread ([`hand`]), with `runner` opening the
/// desktop app or starting `codex exec`.
pub(super) fn deliver(
    runner: &dyn process::ProcessRunner,
    data: &Path,
    target: &SessionTarget,
    request: &SendRequest,
    timeout: Duration,
    queue: Option<&QueueRoute>,
) -> Result<Receipt> {
    if let Some(why) = refusal(request) {
        return Err(why);
    }
    let thread = target
        .thread_id
        .as_deref()
        .filter(|thread| valid_uuid(thread))
        .ok_or_else(|| Failure::InvalidInput("Codex thread identity".into()))?;
    let route = queue.ok_or_else(|| {
        Failure::Unavailable("No Codex command line to queue the message through".into())
    })?;
    let message_id = format!("agent-hud:{}", request.request_id);
    let handed = hand(
        runner,
        route,
        data,
        thread,
        &request.text,
        &message_id,
        timeout,
    )?;
    let (state, reason) = match handed {
        Handed::Queued(reason) => (DeliveryState::Queued, reason),
        Handed::Running => (DeliveryState::Started, Some(exec::RUNNING.into())),
    };
    Ok(Receipt {
        provider: Provider::Codex,
        session_id: target.session_id.clone(),
        thread_id: target.thread_id.clone(),
        request_id: request.request_id.clone(),
        client_request_id: message_id,
        turn_id: None,
        owner_client_id: None,
        state,
        at_ms: millis(SystemTime::now()),
        reason,
    })
}

/// Where a message to a Codex thread went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Handed {
    /// Into Codex's queue, with why it has not run yet where that is known.
    Queued(Option<String>),
    /// Into a `codex exec resume` started for it.
    Running,
}

/// The way a message takes to a thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Queue,
    Exec,
}

/// The way a message takes: Codex's queue, unless no desktop app is here to
/// run it (`app`) and nothing holds the thread (`held`), when nobody would
/// ever take it from the queue.
pub(super) fn way(app: bool, held: bool) -> Way {
    if app || held {
        Way::Queue
    } else {
        Way::Exec
    }
}

/// Whether the desktop app is here to run what is queued: installed, and
/// not passed over by the command line chosen alone for Codex.
fn app_here(route: &QueueRoute) -> bool {
    desktop_installed(&route.applications) && super::codex_chosen::pinned() != Some(Kind::Cli)
}

/// Runs `request` in a `codex exec resume` of Agent HUD's own, for a thread
/// it took over; refused while another program holds the thread again.
pub(super) fn deliver_own(
    runner: &dyn process::ProcessRunner,
    data: &Path,
    target: &SessionTarget,
    request: &SendRequest,
    queue: Option<&QueueRoute>,
) -> Result<Receipt> {
    if let Some(why) = refusal(request) {
        return Err(why);
    }
    let thread = target
        .thread_id
        .as_deref()
        .filter(|thread| valid_uuid(thread))
        .ok_or_else(|| Failure::InvalidInput("Codex thread identity".into()))?;
    let route = queue
        .ok_or_else(|| Failure::Unavailable("No Codex command line to run the message".into()))?;
    if thread_open(data, thread) {
        return Err(Failure::Unavailable(
            "Another program opened the thread again".into(),
        ));
    }
    exec::run_resumed(runner, route, data, thread, &request.text)?;
    Ok(Receipt {
        provider: Provider::Codex,
        session_id: target.session_id.clone(),
        thread_id: target.thread_id.clone(),
        request_id: request.request_id.clone(),
        client_request_id: format!("agent-hud:{}", request.request_id),
        turn_id: None,
        owner_client_id: None,
        state: DeliveryState::Started,
        at_ms: millis(SystemTime::now()),
        reason: Some(exec::RUNNING.into()),
    })
}

/// Hands `text` to `thread` by [`way`]: queued, and the thread woken in
/// the desktop app where nothing holds it; or run in `codex exec resume`.
pub(super) fn hand(
    runner: &dyn process::ProcessRunner,
    route: &QueueRoute,
    data: &Path,
    thread: &str,
    text: &str,
    message_id: &str,
    timeout: Duration,
) -> Result<Handed> {
    let app = app_here(route);
    match way(app, thread_open(data, thread)) {
        Way::Exec => {
            exec::run_resumed(runner, route, data, thread, text)?;
            Ok(Handed::Running)
        }
        Way::Queue => {
            queue::enqueue_stdio(route, data, thread, text, message_id, timeout)?;
            Ok(Handed::Queued(queue::queued_reason(
                runner, data, thread, app,
            )))
        }
    }
}

/// Whether an app has the thread open now: Codex holds the thread's writer
/// lock for as long as it has the thread loaded (the desktop app for hours
/// after its last turn). Asked without waiting, and let go at once.
pub fn thread_open(data: &Path, thread: &str) -> bool {
    let Ok(file) = std::fs::File::open(
        data.join("thread-writer-locks")
            .join(format!("{thread}.lock")),
    ) else {
        return false;
    };
    match file.try_lock_shared() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(std::fs::TryLockError::WouldBlock) => true,
        Err(std::fs::TryLockError::Error(_)) => false,
    }
}

/// Thread ids whose writer lock an app currently holds in `data`, skipping any
/// id for which `exclude` returns true (for example, threads already present
/// in the 24-hour snapshot) so their lock files are not probed unnecessarily.
pub fn open_threads_excluding(data: &Path, exclude: impl Fn(&str) -> bool) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(data.join("thread-writer-locks")) else {
        return Vec::new();
    };
    let mut ids = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let text = name.to_str()?;
            if text.starts_with('.') {
                return None;
            }
            let id = text.strip_suffix(".lock")?;
            (!id.is_empty() && !exclude(id) && thread_open(data, id)).then(|| id.to_owned())
        })
        .collect::<Vec<_>>();
    ids.sort();
    ids
}

fn safe_thread_id(thread: &str) -> bool {
    !thread.is_empty() && !thread.contains('/') && !thread.contains('\\') && !thread.contains("..")
}

/// Whether `thread` has an archived rollout in `data/archived_sessions`.
fn archived_in_folder(data: &Path, thread: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(data.join("archived_sessions")) else {
        return false;
    };
    let suffix = format!("-{thread}.jsonl");
    let exact = format!("{thread}.jsonl");
    entries.flatten().any(|entry| {
        entry
            .file_name()
            .to_str()
            .is_some_and(|name| name == exact || name.ends_with(&suffix))
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SqliteThread {
    Active,
    Excluded,
    Missing,
}

fn sqlite_thread_state(data: &Path, thread: &str) -> SqliteThread {
    use rusqlite::{Connection, OpenFlags, OptionalExtension};
    let db_path = data.join("state_5.sqlite");
    if !db_path.is_file() {
        return SqliteThread::Missing;
    }
    let Ok(conn) = Connection::open_with_flags(
        &db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return SqliteThread::Missing;
    };
    let _ = conn.busy_timeout(Duration::from_millis(50));
    let row: rusqlite::Result<Option<(i64, String, String)>> = conn
        .query_row(
            "SELECT archived, rollout_path, source FROM threads WHERE id = ?1",
            [thread],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional();
    match row {
        Ok(Some((archived, rollout_path, source))) => {
            if archived != 0 || source.trim_start().starts_with("{\"subagent\"") {
                return SqliteThread::Excluded;
            }
            if (!rollout_path.is_empty() && Path::new(&rollout_path).is_file())
                || thread_open(data, thread)
            {
                SqliteThread::Active
            } else {
                SqliteThread::Excluded
            }
        }
        Ok(None) | Err(_) => SqliteThread::Missing,
    }
}

/// Whether `thread` is known to be archived (or a sub-agent in `state_5.sqlite`).
pub fn thread_archived(data: &Path, thread: &str) -> bool {
    !safe_thread_id(thread)
        || archived_in_folder(data, thread)
        || sqlite_thread_state(data, thread) == SqliteThread::Excluded
}

/// Whether `thread` still exists as a non-archived, non-subagent Codex thread
/// (either live-locked via `thread-writer-locks` or active with an existing
/// rollout in `state_5.sqlite`). Archived and deleted threads return `false`.
pub fn thread_active(data: &Path, thread: &str) -> bool {
    if !safe_thread_id(thread) || archived_in_folder(data, thread) {
        return false;
    }
    match sqlite_thread_state(data, thread) {
        SqliteThread::Active => true,
        SqliteThread::Excluded => false,
        SqliteThread::Missing => thread_open(data, thread),
    }
}
/// Whether Codex's desktop app is installed in one of `applications`:
/// Codex.app, or ChatGPT.app that carries it, in an app folder (macOS), or
/// one of the app's own programs (Windows lists those).
pub fn desktop_installed(applications: &[std::path::PathBuf]) -> bool {
    applications.iter().any(|folder| {
        folder.is_file()
            || ["Codex.app", "ChatGPT.app"]
                .iter()
                .any(|app| folder.join(app).is_dir())
    })
}
