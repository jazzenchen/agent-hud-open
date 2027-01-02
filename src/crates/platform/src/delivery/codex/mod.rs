//! Codex takes a message one way: into its queue (`thread/queue/add`),
//! through a short-lived `codex app-server` (`queue.rs`). The queue is a
//! store every Codex on the computer shares, and whichever Codex holds the
//! thread runs what waits there as a new turn once the thread is idle: the
//! desktop app, a terminal's Codex, another app's. A thread nobody holds is
//! woken in the desktop app. On a computer without the desktop app nothing
//! would ever run it, so a thread nobody holds runs the message in
//! `codex exec resume` instead (`exec.rs`). A managed connection or the
//! opt-in local daemon can control the exact turn it is running.
use super::*;
use agent_hud_agents::brand::Kind;
use std::path::Path;

pub(super) mod approvals;
mod archive;
mod exec;
pub(super) mod managed;
pub(crate) mod shared;
pub(super) use exec::running;
mod session;
pub(super) use session::{cli_resumes, desktop_holder};

// An update prompt blocks resume before Codex opens the thread.
pub(super) const RESUME_CONFIG: &str = "check_for_update_on_startup=false";
pub(in crate::delivery) use session::SessionDriver;
mod threads;
#[cfg(all(test, unix))]
pub(super) use threads::between_turns;
pub(super) use threads::completed;
pub use threads::{open_threads_excluding, thread_active, thread_archived, thread_open};
mod model_list;
mod projects;
mod queue;
mod route;
pub(super) use model_list::{confirm_speed, models, persist_started_thread, thread_start};
pub(super) use projects::remote_project;
#[cfg(any(windows, test))]
pub(super) use projects::{project_for_folder, read_catalog};
#[cfg(all(test, unix))]
pub(super) use queue::enqueue_through;
pub(super) use route::queue_order;
pub use route::QueueRoute;

/// Agent HUD sends to Codex on every system.
pub(crate) const SUPPORTED: bool = true;
/// Why a steer or a stop does not go to Codex.
pub(crate) const QUEUE_ONLY: &str =
    "Codex's queue runs messages after the current turn. It cannot steer or stop that turn.";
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
    /// `deliver`, for a thread Agent HUD took over (`SessionDrivers::
    /// take`): it runs in Agent HUD's own `codex exec resume`, never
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
    /// Resume an owned thread under an explicit working directory. Never
    /// silently ignore a manager binding on transports that cannot do this.
    fn deliver_own_in(
        &self,
        _data: &Path,
        _target: &SessionTarget,
        _request: &SendRequest,
        _folder: &Path,
        _timeout: Duration,
    ) -> Result<Receipt> {
        Err(Failure::Unsupported(
            "Codex manager working directory".into(),
        ))
    }
    /// Whether threads can be archived in Codex through this transport.
    fn archives(&self) -> bool {
        false
    }
    /// Archives `threads` in Codex, or restores them: what came of each.
    fn archive(
        &self,
        _data: &Path,
        threads: &[String],
        _archived: bool,
        _timeout: Duration,
    ) -> Vec<Came> {
        vec![Came::Unsupported; threads.len()]
    }
}
/// The installed clients, reached through the Codex `queue` names; none
/// where no Codex is installed.
#[derive(Clone, Default)]
pub struct NativeCodexTransport {
    pub requests: Option<agent_hud_core::requests::Requests>,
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
            data,
            target,
            request,
            self.queue.as_ref(),
            self.requests.clone(),
        )
    }
    fn deliver_own_in(
        &self,
        data: &Path,
        target: &SessionTarget,
        request: &SendRequest,
        folder: &Path,
        _timeout: Duration,
    ) -> Result<Receipt> {
        deliver_own_in(
            data,
            target,
            request,
            self.queue.as_ref(),
            self.requests.clone(),
            Some(folder),
        )
    }
    fn archives(&self) -> bool {
        self.queue
            .as_ref()
            .is_some_and(|route| !route.programs().is_empty())
    }
    fn archive(
        &self,
        data: &Path,
        threads: &[String],
        archived: bool,
        timeout: Duration,
    ) -> Vec<Came> {
        self.queue.as_ref().map_or_else(
            || vec![Came::Unsupported; threads.len()],
            |route| archive::pass(route, data, threads, archived, timeout),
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
        Submission {
            text: &request.text,
            message_id: &message_id,
            server: None,
        },
        timeout,
    )?;
    let channel = Some(handed.channel());
    let (state, reason) = match handed {
        Handed::Queued(reason) => (DeliveryState::Queued, reason),
        Handed::Running => (DeliveryState::Started, Some(exec::RUNNING.into())),
    };
    Ok(Receipt {
        channel,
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

impl Handed {
    pub(super) fn channel(&self) -> agent_hud_agents::brand::Means {
        use agent_hud_agents::brand::Means;
        match self {
            Self::Queued(_) => Means::Queue,
            Self::Running => Means::Run,
        }
    }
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
    desktop_installed(&route.applications) && super::codex_pinned() != Some(Kind::Cli)
}

/// A local server and the exact executable chosen for it.
pub(super) type WarmServer = (std::path::PathBuf, process::StdioServer);

pub(super) struct Submission<'a> {
    pub text: &'a str,
    pub message_id: &'a str,
    pub server: Option<WarmServer>,
}

/// Hands `text` to `thread` by [`way`]: queued, and the thread woken in
/// the desktop app where nothing holds it; or run in `codex exec resume`.
pub(super) fn hand(
    runner: &dyn process::ProcessRunner,
    route: &QueueRoute,
    data: &Path,
    thread: &str,
    submission: Submission<'_>,
    timeout: Duration,
) -> Result<Handed> {
    let app = app_here(route);
    let Submission {
        text,
        message_id,
        mut server,
    } = submission;
    // Release the creator's writer lock before checking whether another
    // client owns the thread. Desktop always queues, even without a holder.
    if !app {
        if let Some((_, mut creator)) = server.take() {
            creator.finish();
        }
    }
    match way(app, thread_open(data, thread)) {
        Way::Exec => {
            exec::run_resumed(runner, route, data, thread, text, &[])?;
            Ok(Handed::Running)
        }
        Way::Queue => {
            queue::enqueue_stdio(route, data, thread, text, message_id, timeout, server)?;
            Ok(Handed::Queued(queue::queued_reason(
                runner, data, thread, app,
            )))
        }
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

/// Runs `request` in an app-server connection of Agent HUD's own, for a thread
/// it took over; refused while another program holds the thread again.
pub(super) fn deliver_own(
    data: &Path,
    target: &SessionTarget,
    request: &SendRequest,
    queue: Option<&QueueRoute>,
    requests: Option<agent_hud_core::requests::Requests>,
) -> Result<Receipt> {
    deliver_own_in(data, target, request, queue, requests, None)
}

fn deliver_own_in(
    data: &Path,
    target: &SessionTarget,
    request: &SendRequest,
    queue: Option<&QueueRoute>,
    requests: Option<agent_hud_core::requests::Requests>,
    folder: Option<&Path>,
) -> Result<Receipt> {
    // A thread Agent HUD has takes a model, thinking level and permission
    // level with each message; live controls go directly to the owner.
    if matches!(request.operation, Operation::Steer | Operation::Interrupt) {
        return Err(Failure::Unsupported(QUEUE_ONLY.into()));
    }
    let thread = target
        .thread_id
        .as_deref()
        .filter(|thread| valid_uuid(thread))
        .ok_or_else(|| Failure::InvalidInput("Codex thread identity".into()))?;
    let route = queue
        .ok_or_else(|| Failure::Unavailable("No Codex command line to run the message".into()))?;
    if thread_open(data, thread) && !shared::loaded(data, thread) {
        return Err(Failure::Unavailable(undelivered::REOPENED.into()));
    }
    let mut server = process::StdioServer::for_turn(
        &route.program()?,
        data,
        &route.environment,
        crate::delivery::DELIVERY_TIMEOUT,
    )?;
    // Resume needs the live session, not its transcript. A long history can
    // exceed both the WebSocket frame limit and the stdio line limit.
    let mut params = serde_json::json!({"threadId":thread,"excludeTurns":true});
    if let Some(cwd) = folder {
        params["cwd"] = serde_json::json!(cwd);
    }
    if let Some(models::RequestedModel::Configured { id, parameters }) = &request.model {
        model_list::catalog(&mut server, None)?.check_parameters(id, parameters)?;
    }
    model_list::thread_options(
        &mut params,
        request.model.as_ref(),
        request.reasoning_effort.as_deref(),
        request.permission.as_deref(),
    );
    let resumed = server.resume_thread(params, |timeout| shared::for_turn(data, timeout))?;
    if resumed["thread"]["id"] != thread {
        return Err(Failure::Rejected("staleThread".into()));
    }
    confirm_speed(request.model.as_ref(), &resumed)?;
    let turn = managed::start_in(server, data, thread, &request.text, requests, folder)?;
    Ok(Receipt {
        channel: Some(agent_hud_agents::brand::Means::Run),
        provider: Provider::Codex,
        session_id: target.session_id.clone(),
        thread_id: target.thread_id.clone(),
        request_id: request.request_id.clone(),
        client_request_id: format!("agent-hud:{}", request.request_id),
        turn_id: Some(turn),
        owner_client_id: None,
        state: DeliveryState::Started,
        at_ms: millis(SystemTime::now()),
        reason: None,
    })
}

impl LocalClients {
    pub(super) fn send_to_owned_codex(
        &self,
        target: &SessionTarget,
        request: &SendRequest,
    ) -> Result<Receipt> {
        let data = &self.paths.codex_data;
        match self
            .manager_folders
            .get(Provider::Codex, &target.session_id)?
        {
            Some(folder) => self
                .codex
                .deliver_own_in(data, target, request, &folder, self.timeout),
            None => self.codex.deliver_own(data, target, request, self.timeout),
        }
    }

    /// Hands `request` to its Codex thread: through a live app-server
    /// connection for a taken-over thread, else the usual way.
    pub(super) fn send_to_codex(
        &self,
        target: &SessionTarget,
        request: &SendRequest,
    ) -> Result<Receipt> {
        let data = &self.paths.codex_data;
        if self.taken_over(Provider::Codex, &request.session_id) {
            return self.send_to_owned_codex(target, request);
        }
        self.codex.deliver(data, target, request, self.timeout)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Project {
    id: String,
    /// Each root as Codex lists it, and as the file system resolves it.
    roots: Vec<(PathBuf, PathBuf)>,
}

impl Project {
    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn roots(&self) -> impl Iterator<Item = &Path> {
        self.roots.iter().map(|(path, _)| path.as_path())
    }
}
