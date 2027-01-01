//! Whether a session is proven to be the command line's, so that Agent HUD
//! may open it over ACP while it sits idle. A session's records do not say
//! which of an agent's clients uses it: the hooks of its turns do, each by
//! its agent's origin rule, and what is not proven is not the command
//! line's. This is kept for each session as its hooks run
//! (`platform::hooks::note_turn`) and read by whoever asks, so the hooks'
//! processes and the app cannot disagree.
use crate::naming::surfaces::{Category, AGENT_HUD};
use crate::process::Origin;
use serde::{Deserialize, Serialize};

/// How long after a turn's begin, or a prompt of Agent HUD's was taken, or a
/// stop hook handed a message over, the prompt may still be logged: the hook
/// can run before it is.
const LOGGED_WITHIN: i64 = 5_000;

/// Who ran a hook, where its agent's origin rule proves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Runner {
    /// The command line's own interface.
    Cli,
    /// Agent HUD's own turn over ACP.
    AgentHud,
    /// Another client, such as the desktop app.
    Other,
}

impl Runner {
    /// None when the rule could not tell.
    pub fn of(origin: &Origin) -> Option<Self> {
        Some(match (origin.category?, origin.app) {
            (_, Some(AGENT_HUD)) => Self::AgentHud,
            (Category::Cli, _) => Self::Cli,
            _ => Self::Other,
        })
    }
}

/// One hook of a turn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hook {
    /// This run of a turn's last hook, told from every other. None for a
    /// first one, which hands nothing over.
    pub id: Option<String>,
    /// None when nothing proved it.
    pub runner: Option<Runner>,
    /// The client's process, told from a later one of the same id; None
    /// where that cannot be read, and it is then no hook's same process.
    pub process: Option<String>,
}

/// What happened in a session.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A turn's first hook.
    Began(Hook),
    /// Its last.
    Ended(Hook),
    /// The last hook of this id, which ran when this is noted for, handed a
    /// message over: the agent begins a turn for it, with no hook of its own.
    HandedOver(String),
    /// The agent took a prompt of Agent HUD's over ACP.
    Sent,
    /// Agent HUD started the session over ACP.
    Started,
}

/// What a session's log says of its prompts: when its latest came, and the
/// latest the agent's desktop app marked. None is not known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Prompted {
    pub at: Option<i64>,
    pub desktop_at: Option<i64>,
}

/// What is known of who uses a session.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Standing {
    /// Whether its last turn that was not Agent HUD's own is proven to be
    /// the command line's; None when there was none.
    cli: Option<bool>,
    /// When that was known.
    since: i64,
    /// When Agent HUD started it over ACP.
    started: Option<i64>,
    /// The first hook of a turn whose last has not come.
    began: Option<Hook>,
    /// When the latest hook ran.
    hook_at: i64,
    /// Its id, where it is a turn's last.
    ended: Option<String>,
    /// A prompt logged after this came in a way nothing here saw.
    seen: i64,
}

impl Standing {
    /// An open CLI turn, attributed to this exact process by its begin hook.
    pub fn active_cli_process(&self) -> Option<&str> {
        let hook = self.began.as_ref()?;
        if self.cli != Some(true) || hook.runner != Some(Runner::Cli) {
            return None;
        }
        hook.process.as_deref()
    }

    pub fn note(&mut self, event: Event, at: i64) {
        match event {
            Event::Sent => self.seen = self.seen.max(at + LOGGED_WITHIN),
            Event::Started => {
                self.started = Some(at);
                self.seen = self.seen.max(at + LOGGED_WITHIN);
            }
            // This explains the message's prompt alone, and that only after
            // a hook that was noted, with none since. Another client's turn
            // can end in a hook that was not, after a prompt nothing saw,
            // which its hand-over would hide. When it ran is not enough to
            // tell a hook by: another can run at the same time.
            Event::HandedOver(stop) => {
                if at == self.hook_at && self.ended == Some(stop) {
                    self.seen = self.seen.max(at + LOGGED_WITHIN);
                }
            }
            // Hooks can be noted out of order. A late one cannot say who
            // runs the session now, but may say that its turn was not the
            // command line's.
            Event::Began(hook) | Event::Ended(hook) if at < self.hook_at => {
                if !matches!(hook.runner, Some(Runner::Cli | Runner::AgentHud)) {
                    self.cli = Some(false);
                }
            }
            Event::Began(hook) => {
                self.ran(hook.runner, at);
                self.seen = at + LOGGED_WITHIN;
                self.ended = None;
                self.began = Some(hook);
            }
            Event::Ended(hook) => {
                let began = self.began.take();
                self.ran(turn(began.as_ref(), &hook), at);
                self.seen = at;
                self.ended = hook.id;
            }
        }
    }

    /// A turn of Agent HUD's own leaves whose the session is as it was.
    fn ran(&mut self, runner: Option<Runner>, at: i64) {
        self.hook_at = at;
        if runner != Some(Runner::AgentHud) {
            self.cli = Some(runner == Some(Runner::Cli));
            self.since = at;
        }
    }

    /// Whether the session is proven to be the command line's: its last turn
    /// that was not Agent HUD's own was the command line's, or there was
    /// none since Agent HUD started it; no prompt came that nothing saw; and
    /// the desktop app marked none since, nor the latest.
    pub fn proven(&self, prompted: &Prompted) -> bool {
        let since = match (self.cli, self.started) {
            (Some(true), _) => self.since,
            (None, Some(started)) => started,
            _ => return false,
        };
        let marked = |at| at >= since || Some(at) == prompted.at;
        prompted.at.is_some_and(|at| at <= self.seen) && !prompted.desktop_at.is_some_and(marked)
    }
}

/// Who ran a turn, by its first hook, where there was one, and its last. One
/// hook's proof is the whole turn's, though a last hook that proves nothing
/// is of the first's turn only from the same process. Two that disagree
/// prove nothing.
fn turn(began: Option<&Hook>, ended: &Hook) -> Option<Runner> {
    let first = began.and_then(|hook| hook.runner);
    match (first, ended.runner) {
        (Some(first), Some(last)) => (first == last).then_some(last),
        (None, last) => last,
        (first, None) => {
            let process = began.and_then(|hook| hook.process.as_ref());
            first.filter(|_| process.is_some() && process == ended.process.as_ref())
        }
    }
}

#[cfg(test)]
#[path = "standing_tests.rs"]
mod tests;
