//! Builds every HUD window again, for a host that hears the graphics system
//! was reset: on Windows, WebView2's GPU process ended, or DWM's composition
//! changed (Open #296). After a graphics driver reset a HUD window can stay
//! an opaque black box over its screen, through Hide HUD and Show HUD, until
//! the app quits. The planner ends every HUD window at its next measure and
//! builds them again after a pause: new windows, and, once WebView2's last
//! page is gone, a new browser process with a fresh GPU state. A reset seen
//! while Settings is open keeps that process, so only the windows are new.
//! At most once in a few minutes, so a driver that keeps failing does not
//! keep the HUD blinking.
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, PoisonError,
    },
    time::{Duration, Instant},
};

/// The least time between two rebuilds.
const SPACING: Duration = Duration::from_secs(120);
/// How long the screens stay without HUD windows: WebView2's browser process
/// ends a moment after its last page, and the driver settles meanwhile.
pub(super) const PAUSE: Duration = Duration::from_secs(5);

static ASKED: AtomicBool = AtomicBool::new(false);
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// Asks for every HUD window to be built again; false when a rebuild was
/// asked for less than `SPACING` ago, and this asking is dropped.
// Only hosts that hear of a graphics reset ask.
#[allow(dead_code)]
pub(crate) fn ask() -> bool {
    let now = Instant::now();
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if !due(*last, now) {
        return false;
    }
    *last = Some(now);
    ASKED.store(true, Ordering::Release);
    true
}

/// Whether a rebuild was asked for since the last call.
pub(super) fn take() -> bool {
    ASKED.swap(false, Ordering::AcqRel)
}

fn due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|at| now.saturating_duration_since(at) >= SPACING)
}

#[cfg(test)]
#[path = "rebuild_tests.rs"]
mod tests;
