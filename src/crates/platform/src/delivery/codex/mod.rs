//! Codex threads take a message from the desktop app that has them open, from
//! the shared CLI daemon on macOS and Linux, or through Codex's own queue.
use super::*;
use std::path::Path;

mod desktop;
pub use desktop::current_desktop_turn;
// How a send reaches Codex: the desktop app's socket and the shared CLI
// daemon on macOS and Linux; the desktop app's pipe and the queue on Windows.
#[cfg(unix)]
#[path = "unix/mod.rs"]
mod transport;
#[cfg(windows)]
#[path = "windows.rs"]
mod transport;
pub(super) use transport::{
    daemon_answers, queue_created, start_daemon, start_in_daemon, MODEL_AT_START, OPERATIONS,
    SHARED_DAEMON, SUPPORTED,
};
mod model_list;
#[cfg(windows)]
mod projects;
pub(super) use model_list::{models, persist_started_thread, thread_start};
mod route;
#[cfg(windows)]
pub(super) use projects::{project_for_folder, projects, Project};
#[cfg(all(test, unix))]
pub(super) use route::queue_order;
pub use route::QueueRoute;

/// Host injection point for isolated fixtures or a shared native state adapter.
pub trait CodexTransport: Send + Sync {
    fn deliver(
        &self,
        data: &Path,
        target: &SessionTarget,
        request: &SendRequest,
        timeout: Duration,
    ) -> Result<Receipt>;
    /// Whether something that takes a steer answers in `data` now.
    fn steer_owner(&self, _data: &Path) -> bool {
        true
    }
    /// Whether a message to `thread` may name a model, thinking and permission
    /// level now: a terminal's Codex has it loaded. A fixture never does.
    fn takes_choices(&self, _data: &Path, _thread: &str) -> bool {
        false
    }
    /// Runs what Codex keeps queued after a stopped turn (`release.rs`).
    fn release_queue(&self, _data: &Path, _thread: &str) -> bool {
        false
    }
    /// Whether the shared daemon has `thread` loaded now, with or without a
    /// terminal on it: its turn in progress then takes a stop.
    fn daemon_holds(&self, _data: &Path, _thread: &str) -> bool {
        false
    }
}
/// The installed clients. With `queue` set, an `enqueue` that finds no
/// shared daemon goes into Codex's queue through a short-lived app-server.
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
        transport::deliver(data, target, request, timeout, self.queue.as_ref())
    }
    fn steer_owner(&self, data: &Path) -> bool {
        transport::steer_owner(data)
    }
    fn takes_choices(&self, data: &Path, thread: &str) -> bool {
        transport::takes_choices(data, thread)
    }
    fn release_queue(&self, data: &Path, thread: &str) -> bool {
        transport::release_queue(data, thread)
    }
    fn daemon_holds(&self, data: &Path, thread: &str) -> bool {
        transport::daemon_holds(data, thread)
    }
}

/// Adds a message to Codex's queue through a short-lived app-server.
fn enqueue_stdio(
    route: &QueueRoute,
    data: &Path,
    thread: &str,
    text: &str,
    message_id: &str,
    timeout: Duration,
) -> Result<()> {
    let params = serde_json::json!({"threadId":thread,"clientUserMessageId":message_id,
        "input":[{"type":"text","text":text,"text_elements":[]}]});
    enqueue_through(&route.programs(), &route.environment, data, params, timeout)
}
/// [`enqueue_stdio`] with `programs` tried in turn ([`route::queue_order`]):
/// one whose Codex has no queue gives way to the next.
pub(super) fn enqueue_through(
    programs: &[std::path::PathBuf],
    environment: &std::collections::BTreeMap<String, String>,
    data: &Path,
    params: serde_json::Value,
    timeout: Duration,
) -> Result<()> {
    let mut without_queue = Vec::new();
    for program in programs {
        let mut server = process::StdioServer::open(program, data, environment, timeout)?;
        let answer = server.mutation("thread/queue/add", params.clone());
        server.finish();
        match answer {
            Err(failure) if route::lacks_queue(&failure) => {
                without_queue.push(program.display().to_string());
            }
            Err(failure) => return Err(failure),
            Ok(value) if value["queuedSubmission"].is_object() => return Ok(()),
            Ok(_) => return Err(Failure::AcceptanceUncertain),
        }
    }
    Err(if without_queue.is_empty() {
        Failure::Unavailable("Codex executable".into())
    } else {
        Failure::Unsupported(format!(
            "This Codex is too old to take a queued message ({}); update Codex or set a newer copy in Settings",
            without_queue.join(", ")
        ))
    })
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

/// Why a message Codex queued has not gone in yet: none while an app has the
/// thread open, which runs it once idle. Otherwise the desktop app, when
/// installed, is asked to open the thread so it runs the queue.
pub(super) fn queued_reason(
    data: &Path,
    thread: &str,
    applications: &[std::path::PathBuf],
) -> Option<String> {
    use process::ProcessRunner;
    if thread_open(data, thread) {
        return None;
    }
    Some(
        if desktop_installed(applications) {
            match process::NativeProcessRunner.open(&format!("codex://threads/wake/{thread}")) {
                Ok(()) => "Woke the thread in the Codex app",
                Err(_) => "Queued; the Codex app did not open the thread",
            }
        } else {
            "Queued until Codex opens the thread"
        }
        .into(),
    )
}
