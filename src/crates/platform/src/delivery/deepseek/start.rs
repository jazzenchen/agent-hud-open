//! A new DeepSeek Harness session, asked of a running Harness host: the
//! plugin creates it in the folder, in the folder's Workspace when Harness
//! has one, chooses its model when one is named, and queues the first
//! message. With no host running, the Desktop app is opened first.
use super::*;
use crate::deepseek_plugin::{Started, START_LIFETIME};

/// The link that opens the Desktop app, whose host then loads the plugin.
const OPEN_APP: &str = "dsh://open";
/// How long the Desktop app may take to open and its host to check in.
const HOST_WAIT: Duration = Duration::from_secs(30);
/// How long a host may take to create the session and queue its message.
const START_WAIT: Duration = crate::delivery::DELIVERY_TIMEOUT;

impl DeepSeekChannel {
    /// Starts a session in `folder` with `request`'s text as its first
    /// message, in the Desktop app's host when it runs, else another running
    /// host. With no host and `open` given, opens the Desktop app first and
    /// waits for its host. The receipt carries the session as the snapshot
    /// will name it (`deepseek:session-<uuid>`), which is the id its pages
    /// are read under.
    pub(in crate::delivery) fn start(
        &self,
        folder: &Path,
        request: &StartRequest,
        register_project: bool,
        open: Option<&dyn Fn(&str) -> Result<()>>,
    ) -> Result<StartReceipt> {
        let mut host = self.0.hosts(SystemTime::now()).into_iter().next();
        if host.is_none() {
            let open = open.ok_or_else(|| {
                Failure::Unavailable(
                    "No DeepSeek Harness is running with Agent HUD's plugin; open DeepSeek Harness first".into(),
                )
            })?;
            open(OPEN_APP)?;
            let deadline = Instant::now() + HOST_WAIT;
            while host.is_none() && Instant::now() < deadline {
                std::thread::sleep(POLL);
                host = self.0.hosts(SystemTime::now()).into_iter().next();
            }
        }
        let host = host.ok_or_else(|| {
            Failure::Unavailable(
                "DeepSeek Harness opened, but Agent HUD's plugin did not check in".into(),
            )
        })?;
        if request.model.is_some() && host.version < MODEL_VERSION {
            return Err(Failure::Unsupported(OLD_PLUGIN.into()));
        }
        if request.reasoning_effort.is_some() && host.version < START_REASONING_VERSION {
            return Err(Failure::Unsupported("DeepSeek Harness must load the updated Agent HUD plugin to choose a reasoning effort at start".into()));
        }
        self.0
            .ask_start_in(
                host.process,
                &request.request_id,
                folder,
                &request.text,
                register_project,
                selection(
                    request.model.as_deref(),
                    request.reasoning_effort.as_deref(),
                )?
                .as_ref(),
                SystemTime::now(),
            )
            .map_err(failure)?;
        let deadline = Instant::now() + START_WAIT.min(START_LIFETIME);
        let mut last = None;
        while Instant::now() < deadline {
            std::thread::sleep(POLL);
            last = self
                .0
                .started(host.process, &request.request_id, SystemTime::now())
                .map_err(failure)?;
            if last
                .as_ref()
                .is_some_and(|state| state.queued || state.refused.is_some() || state.expired)
            {
                break;
            }
        }
        let receipt = |session: Option<String>, state: &str, reason: Option<String>| StartReceipt {
            channel: Some(agent_hud_agents::brand::Means::Plugin),
            code: None,
            words: None,
            provider: Provider::DeepSeek,
            request_id: request.request_id.clone(),
            session_id: session.map(|session| format!("deepseek:{session}")),
            thread_id: None,
            turn_id: None,
            state: state.into(),
            reason,
            job_id: None,
            handoff_pending: false,
            permission: None,
        };
        let refused = last.as_ref().and_then(|last| last.refused.as_deref());
        if refused.is_some_and(|reason| reason.contains(NO_SELECTOR)) {
            NO_SELECTOR_SEEN.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        match last {
            Some(Started {
                session: Some(session),
                queued: true,
                ..
            }) => Ok(receipt(Some(session), "started", None)),
            // The session exists but its first message was refused: say so,
            // and name the session so the caller can send to it.
            Some(Started {
                session: Some(session),
                refused: Some(reason),
                ..
            }) => Ok(receipt(
                Some(session),
                "uncertain",
                Some(format!(
                    "DeepSeek Harness created the session but refused its first message: {reason}"
                )),
            )),
            Some(Started {
                refused: Some(reason),
                ..
            }) => Err(Failure::Rejected(format!(
                "DeepSeek Harness refused to start a session: {reason}"
            ))),
            Some(Started { expired: true, .. }) => Err(Failure::Unavailable(
                "The DeepSeek Harness host did not take the request in time".into(),
            )),
            // Created, with the message still on its way; or nothing written
            // yet, and the request may still be taken until it expires.
            Some(Started {
                session: Some(session),
                ..
            }) => Ok(receipt(
                Some(session),
                "uncertain",
                Some("The first message was not confirmed in time".into()),
            )),
            _ => Err(Failure::AcceptanceUncertain),
        }
    }
}
