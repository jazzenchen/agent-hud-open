//! DeepSeek Harness sessions take a message through Agent HUD's DeepSeek
//! Harness plugin (`crate::deepseek_plugin`: its files, its install, its
//! check-ins and the HUD's answers). The plugin queues the words as the
//! session's next message (Harness's own queue: it never interrupts a turn;
//! until a turn takes them, the plugin can take them out again),
//! or, for a steer, puts them into the turn in progress (Harness's steer:
//! the turn's next step reads them), which it refuses when no turn runs. A
//! stop ends the turn in progress through Harness's own `cancel` (`stop`).
//! Here a message goes into an existing session: a send is checked before it
//! is journaled, left in the folder the plugin shares with the app, and read
//! back for how it went. A new session is asked of a running Harness host the
//! same way (`start`): the plugin creates it in the folder, in the folder's
//! Workspace when Harness has one, and queues the first message.
//!
//! The snapshot names a Harness session `deepseek:<id>`; the plugin and the
//! session's own tools use the bare `<id>` (`session-<uuid>`). Both are taken.
use super::claude::delivery;
use super::*;
use crate::claude_plugin::Refusal;
use crate::deepseek_plugin::DeepSeekChannel as Plugin;
use catalog::{listed, selection};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};

mod catalog;
mod session;
mod start;
mod steer;
mod stop;
pub(in crate::delivery) use session::SessionDriver;

pub(super) const UNAVAILABLE_REASON: &str =
    "DeepSeek Harness plugin check-in is missing or expired";
const POLL: Duration = Duration::from_millis(250);

/// The session's id as the plugin names it: without the snapshot's prefix.
pub(crate) fn bare(session: &str) -> &str {
    session.strip_prefix("deepseek:").unwrap_or(session)
}
/// A Harness session id, with or without the snapshot's prefix.
pub(crate) fn valid_session(session: &str) -> bool {
    crate::claude_plugin::valid_name(bare(session))
}

/// The folder Agent HUD's DeepSeek Harness plugin shares with the app.
#[derive(Clone, Debug)]
pub struct DeepSeekChannel(Plugin);

impl DeepSeekChannel {
    pub(super) fn live_turn(&self, session: &str) -> Option<serde_json::Value> {
        self.0.turn(bare(session), SystemTime::now())
    }

    pub(super) fn live_turns(&self) -> impl Iterator<Item = (String, String)> {
        self.0.turns(SystemTime::now())
    }

    pub fn new(directory: PathBuf) -> Self {
        Self(Plugin::new(directory))
    }
    /// The sessions running the plugin now, as the plugin names them.
    pub fn loaded(&self, now: SystemTime) -> HashSet<String> {
        self.0.loaded(now)
    }
    /// When `session` (either form) last checked in; None when it never did or has ended.
    pub fn last_check_in(&self, session: &str) -> Option<SystemTime> {
        self.0.last_check_in(bare(session))
    }
    /// Whether `session` (either form) runs the plugin now.
    pub fn runs(&self, session: &str, now: SystemTime) -> bool {
        self.0.takes_words(bare(session), now)
    }
    /// Whether `session` (either form) has no Agent HUD tools because its
    /// host's entry for them is turned off, failed or never connected: it
    /// takes messages but cannot reply. False when nothing says.
    pub fn without_tools(&self, session: &str, now: SystemTime) -> bool {
        self.0.without_tools(bare(session), now).is_some()
    }
    pub(super) fn takes_model(&self, session: &str) -> bool {
        self.0.channel_version(bare(session)) >= MODEL_VERSION
    }
    /// Reject input that cannot be handed over before the caller journals a send.
    pub(super) fn check_request(&self, request: &SendRequest, now: SystemTime) -> Result<()> {
        let steer = request.operation == Operation::Steer;
        if request.operation == Operation::Interrupt {
            if !self.runs(&request.session_id, now) {
                return Err(Failure::Unavailable(UNAVAILABLE_REASON.into()));
            }
            return self.check_stop(request);
        }
        if !steer
            && request.operation != Operation::Automatic
            && request.operation != Operation::Enqueue
        {
            return Err(Failure::Unsupported(
                "DeepSeek Harness's plugin queues a message as the session's next one, steers it into the turn in progress, or stops that turn".into(),
            ));
        }
        if request.text.starts_with('/') {
            return Err(Failure::Rejected(
                "DeepSeek Harness's plugin cannot submit slash commands".into(),
            ));
        }
        if !self.runs(&request.session_id, now) {
            return Err(Failure::Unavailable(UNAVAILABLE_REASON.into()));
        }
        if request.model.is_some() && !self.takes_model(&request.session_id) {
            return Err(Failure::Unsupported(OLD_PLUGIN.into()));
        }
        if steer {
            self.check_steer(request)?;
        }
        selection(request.model.as_deref(), None).map(|_| ())
    }
    /// Leaves the words for the plugin. A queued message is left and read
    /// back later; a steer is waited for, since only the plugin can tell
    /// whether a turn was in progress: it returns the turn it went into.
    pub(super) fn leave(
        &self,
        request: &SendRequest,
        now: SystemTime,
    ) -> Result<(DeliveryState, Option<String>)> {
        let session = bare(&request.session_id);
        if request.operation == Operation::Interrupt {
            let turn = request.expected_turn_id.as_deref();
            return self.stop(session, &request.request_id, turn, now);
        }
        if request.operation == Operation::Steer {
            self.0
                .leave_pinned(
                    session,
                    &request.request_id,
                    &request.text,
                    request.expected_turn_id.as_deref(),
                    now,
                )
                .map_err(publish_failure)?;
            return self.steered(session, &request.request_id);
        }
        self.0
            .leave(
                session,
                &request.request_id,
                &request.text,
                selection(request.model.as_deref(), None)?.as_ref(),
                now,
            )
            .map_err(publish_failure)?;
        Ok((DeliveryState::Waiting, None))
    }
    /// The models Harness offers, as its plugin last listed them at a
    /// check-in; its own choice is the model new sessions start in.
    pub(super) fn models(&self, now: SystemTime) -> Result<models::Models> {
        let catalog = self.0.catalog(now).ok_or_else(|| {
            let hosts = self.0.hosts(now);
            Failure::Unavailable(
                if hosts.is_empty() {
                    "No DeepSeek Harness is running with Agent HUD's plugin"
                } else if hosts.iter().all(|host| host.version < MODEL_VERSION) {
                    OLD_PLUGIN
                } else {
                    "DeepSeek Harness has not listed its models yet; ask again in a few seconds"
                }
                .into(),
            )
        })?;
        Ok(listed(&catalog))
    }
    pub(super) fn state(
        &self,
        session: &str,
        request: &str,
        now: SystemTime,
    ) -> Result<Option<(DeliveryState, Option<String>)>> {
        Ok(self
            .0
            .state(bare(session), request, now)
            .map_err(failure)?
            .map(|(state, reason)| (delivery(state), reason)))
    }
    pub(super) fn cancel(&self, session: &str, request: &str) -> Result<DeliveryState> {
        match self.0.cancel(bare(session), request) {
            Ok(state) => Ok(delivery(state)),
            // No file: acceptance cannot be inferred, so never claim a withdrawal.
            Err(Refusal::Unsupported(reason)) if reason.starts_with("Prompt file") => {
                Err(Failure::Unavailable(reason))
            }
            Err(refusal) => Err(failure(refusal)),
        }
    }
    /// `claude_plugin::ClaudeChannel::take_back`: Harness's plugin claims
    /// nothing, so a withdrawal has to stand first.
    pub(super) fn take_back(
        &self,
        session: &str,
        request: &str,
        now: SystemTime,
    ) -> Result<TakenBack> {
        let back = self.0.take_back(bare(session), request, now);
        back.map_err(failure)
    }
    pub fn sweep(&self, now: SystemTime) {
        self.0.sweep(now);
    }
    /// Whether Agent HUD's plugin is installed: its folders are here.
    pub fn installed(&self) -> bool {
        self.0.prepared()
    }
    /// Whether a Harness host runs the plugin now, so a session can start
    /// without opening the Desktop app first.
    pub fn hosted(&self, now: SystemTime) -> bool {
        !self.0.hosts(now).is_empty()
    }
}

/// The plugin's channel version that chooses a model.
const MODEL_VERSION: u64 = 2;
const START_REASONING_VERSION: u64 = 4;
const OLD_PLUGIN: &str = "DeepSeek Harness runs an older Agent HUD plugin that cannot choose a model; restart DeepSeek Harness to load the new one";

// Only on the atomic prompt publication path: no file was committed.
// An I/O error reading a receipt later says nothing about acceptance.
fn publish_failure(refusal: Refusal) -> Failure {
    match refusal {
        Refusal::Io(why) => {
            Failure::Unavailable(format!("DeepSeek inbox could not be written: {why}"))
        }
        other => failure(other),
    }
}

fn failure(refusal: Refusal) -> Failure {
    match refusal {
        Refusal::NotLoaded => Failure::Unavailable(UNAVAILABLE_REASON.into()),
        other => other.into(),
    }
}

#[test]
fn only_a_failed_inbox_write_is_definitely_unsent() {
    let io = || Refusal::Io("inbox owner".into());
    assert!(matches!(publish_failure(io()), Failure::Unavailable(_)));
    assert!(matches!(failure(io()), Failure::Io(_)));
}

/// What the plugin says where its Harness has no model selector for one
/// session (`deepseek_plugin/agent-hud-inbox.mjs`).
const NO_SELECTOR: &str = "no session-only model selector";
static NO_SELECTOR_SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a start that named a model or a thinking level was refused for
/// want of that selector since the app started: such a start is then not
/// offered. Only a start tells, as the plugin learns it from a session.
pub fn no_session_selector() -> bool {
    NO_SELECTOR_SEEN.load(std::sync::atomic::Ordering::Relaxed)
}
