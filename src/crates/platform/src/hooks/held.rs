//! A permission request a hook holds for its client, kept across a restart of
//! the app: when the app goes away without answering (a test build relaunched,
//! an update), the hook waits for the next app and hands it the request again,
//! so the HUD and the remote pages keep showing it.
use serde_json::{json, Value};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// What a live app sends when it leaves a request to the client's own window
/// (no answer came, the request is not one it answers, its deadline passed).
/// Only an app that went away closes the channel with nothing.
pub(crate) const NO_ANSWER: &str = "agentHudNoAnswer";

pub(crate) fn no_answer() -> Value {
    json!({ NO_ANSWER: true })
}

/// How one exchange with the app ended.
pub(crate) enum Exchange {
    Answer(Value),
    /// Settled in the client's window, the deadline passed, or the app said
    /// it leaves the request to the client.
    Nothing,
    /// The app closed the channel without a word: it quit or crashed.
    Gone,
}

/// Reads a reply line: the app's "no answer" is nothing to print.
pub(crate) fn reply(response: Value) -> Exchange {
    if response.get(NO_ANSWER).is_some() {
        Exchange::Nothing
    } else {
        Exchange::Answer(response)
    }
}

/// How long a hook waits for the next app. A client that shows its own prompt
/// meanwhile (its transcript settles the request) loses nothing by a long
/// wait; any other client is held until the hook returns, so it waits briefly.
fn grace(settles_in_transcript: bool) -> Duration {
    Duration::from_secs(if settles_in_transcript { 600 } else { 20 })
}

/// Resends after the app went away, at most: an older app still running
/// (mid-update) closes with nothing where a newer one says "no answer".
const RESENDS: usize = 8;

/// Hands a permission request to the app and waits for its answer, again to
/// the next app if this one goes away. `exchange` runs one attempt;
/// `settled` tells when the client's own window took the request; `coming`,
/// asked when the first attempt finds no app, until when a restart said the
/// app will be back (`restarting`).
pub(super) fn ask(
    settles_in_transcript: bool,
    mut settled: impl FnMut() -> bool,
    mut connect_and_exchange: impl FnMut(&mut dyn FnMut() -> bool) -> Result<Exchange, String>,
    coming: impl FnOnce() -> Option<Instant>,
    pause: Duration,
) -> Option<Value> {
    let mut outcome = connect_and_exchange(&mut settled);
    // The first attempt finds no app: nothing to wait for, unless one is
    // restarting, whose next app takes the request.
    if outcome.is_err() {
        if let Some(until) = coming() {
            outcome = loop {
                if settled() || Instant::now() >= until {
                    return None;
                }
                std::thread::sleep(pause);
                match connect_and_exchange(&mut settled) {
                    Err(_) => continue,
                    other => break other,
                }
            };
        }
    }
    let mut resends = 0;
    loop {
        match outcome {
            Ok(Exchange::Answer(response)) => return Some(response),
            Ok(Exchange::Nothing) | Err(_) => return None,
            Ok(Exchange::Gone) => {}
        }
        if resends == RESENDS {
            return None;
        }
        resends += 1;
        let until = Instant::now() + grace(settles_in_transcript);
        outcome = loop {
            if settled() || Instant::now() >= until {
                return None;
            }
            std::thread::sleep(pause);
            match connect_and_exchange(&mut settled) {
                // No app yet.
                Err(_) => continue,
                other => break other,
            }
        };
    }
}

/// The permission hook's call to the app over this system's channel.
pub(super) fn ask_app(data: &Path, source: &str, flag: &str, payload: &Value) -> Option<Value> {
    let settles = super::settles_in_transcript(source);
    let mut transcript = if settles {
        super::transcript::Transcript::new(payload)
    } else {
        None
    };
    ask(
        settles,
        || transcript.as_mut().is_some_and(|watch| watch.settled()),
        |settled| super::transport::exchange(data, source, flag, payload, settled),
        || super::restarting::expected(data),
        Duration::from_millis(250),
    )
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
