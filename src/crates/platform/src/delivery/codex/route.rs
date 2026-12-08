//! The route a message takes into Codex's queue when no shared daemon runs:
//! a short-lived app-server of a Codex installed now.
use super::*;
use crate::installs::{Programs, Source};
use std::path::PathBuf;

/// How a message reaches Codex's queue without a shared daemon, and the
/// folders its desktop app is looked for in to wake a thread nobody has open.
#[derive(Clone, Debug)]
pub struct QueueRoute {
    /// The Codex to run when it is fixed, as tests give; None, as
    /// [`StartConfig::codex_queue`] leaves it, has it looked for at each use,
    /// so a path set in Settings or an update that moved it needs no restart
    /// (agent-hud-open#231, #248).
    pub executable: Option<PathBuf>,
    pub environment: std::collections::BTreeMap<String, String>,
    pub applications: Vec<PathBuf>,
}
impl QueueRoute {
    /// The copies of Codex to run an app-server with now, in the order tried
    /// ([`queue_order`]).
    pub(crate) fn programs(&self) -> Vec<PathBuf> {
        if let Some(fixed) = &self.executable {
            return vec![fixed.clone()];
        }
        let Ok(home) = crate::os::home_dir() else {
            return Vec::new();
        };
        let environment = std::env::vars()
            .filter(|(key, _)| !host::is_path_key(key))
            .chain(self.environment.clone())
            .collect();
        queue_order(crate::installs::programs(&home, &environment, "codex"))
    }
    /// The first copy [`QueueRoute::programs`] gives.
    pub(crate) fn program(&self) -> Result<PathBuf> {
        self.programs()
            .into_iter()
            .next()
            .ok_or_else(|| Failure::Unavailable("Codex executable".into()))
    }
}

/// The order Codex's copies are tried in for its app-server. A path set in
/// Settings is the person's choice and the only copy. Otherwise the copies
/// the Codex and ChatGPT apps carry go first: the app runs what is queued,
/// and its own copy knows the queue (`thread/queue/add`), where an older
/// command line the person installed may not (agent-hud-open#248). The
/// person's own copies follow, as the install record orders them.
pub(crate) fn queue_order(programs: Programs) -> Vec<PathBuf> {
    let (mut carried, own): (Vec<_>, Vec<_>) = programs
        .found
        .into_iter()
        .partition(|program| program.source == Source::App);
    carried.extend(own);
    carried.into_iter().map(|program| program.path).collect()
}

/// Whether an app-server turned a request down because its Codex has no
/// queue: an older build answers `unknown variant `thread/queue/add``.
pub(crate) fn lacks_queue(failure: &Failure) -> bool {
    matches!(failure, Failure::Rejected(reason) if lacks_queue_reason(reason))
}
pub(crate) fn lacks_queue_reason(reason: &str) -> bool {
    reason.contains("thread/queue/add")
        && (reason.contains("unknown variant") || reason.contains("not support"))
}
