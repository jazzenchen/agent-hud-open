//! Waiting for a plugin's word on a steer: only the plugin in the session can
//! tell whether a turn runs, so a send waits until it says which turn the
//! words went into, or why they did not.
use super::*;
use crate::claude_plugin::STEER_LIFETIME;
use serde_json::Value;
use std::time::Instant;

const POLL: Duration = Duration::from_millis(250);
/// Past a steer's lifetime, how long its plugin's last look may take.
const SLACK: Duration = Duration::from_secs(2);

/// Where a plugin says a steer's words are.
pub(super) enum Steer {
    /// In the turn it names.
    Into(String),
    /// In the session, and in no turn it names: the turn in progress ended
    /// or another began meanwhile.
    Began,
    /// The client has them and takes them in at the turn's next step, after
    /// the tool calls under way, however long those run. Names that turn.
    Handed(Option<String>),
}

/// Waits for what `read` finds written back for a steer: an error where it
/// did not go in, or where nobody can tell. One the plugin never took is
/// dropped once its lifetime ends, so nothing was sent (`not_taken`).
pub(super) fn answered(read: impl Fn() -> Result<Option<Value>>, not_taken: &str) -> Result<Steer> {
    wait(read, not_taken, |outcome| {
        if let Some(turn) = outcome["steeredInto"].as_str() {
            Some(Steer::Into(turn.into()))
        } else if outcome.get("startedAt").is_some() {
            Some(Steer::Began)
        } else if outcome.get("queuedAt").is_some() {
            Some(Steer::Handed(
                outcome["steering"].as_str().map(str::to_owned),
            ))
        } else {
            None
        }
    })
}

/// Claude Code and DeepSeek Harness acknowledge the same short-lived stop.
pub(super) fn stopped(
    read: impl Fn() -> Result<Option<Value>>,
    not_taken: &str,
) -> Result<(DeliveryState, Option<String>)> {
    wait(read, not_taken, |outcome| {
        outcome.get("stoppedAt").map(|_| {
            (
                DeliveryState::Interrupted,
                outcome["stopped"].as_str().map(str::to_owned),
            )
        })
    })
}

fn wait<T>(
    read: impl Fn() -> Result<Option<Value>>,
    not_taken: &str,
    answer: impl Fn(&Value) -> Option<T>,
) -> Result<T> {
    let deadline = Instant::now() + STEER_LIFETIME + SLACK;
    loop {
        let outcome = read()?.unwrap_or_default();
        if let Some(reason) = outcome["refused"].as_str() {
            return Err(Failure::Rejected(reason.into()));
        }
        if let Some(result) = answer(&outcome) {
            return Ok(result);
        }
        if outcome.get("expiredAt").is_some() || outcome.get("cancelledAt").is_some() {
            return Err(Failure::Rejected(not_taken.into()));
        }
        if Instant::now() >= deadline {
            // Taken but not yet answered: it may still go in.
            return Err(if outcome.get("takenAt").is_some() {
                Failure::AcceptanceUncertain
            } else {
                Failure::Rejected(not_taken.into())
            });
        }
        std::thread::sleep(POLL);
    }
}
