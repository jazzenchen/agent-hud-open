//! Recreates HUD windows after a graphics reset (#296) or the loss of the
//! WebView2 browser process (#327). After a reset a HUD window can stay
//! an opaque black box over its screen, through Hide HUD and Show HUD, until
//! the app quits. The planner ends every HUD window at its next measure and
//! builds them again after a pause: new windows, and, once WebView2's last
//! page is gone, a new browser process with a fresh GPU state. A reset seen
//! while Settings is open keeps that process, so only the windows are new.
//! At most once in a few minutes, so a driver that keeps failing does not
//! keep the HUD blinking.
use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

const SPACING: Duration = Duration::from_secs(120);
const PAUSE: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Schedule {
    last_resume: Option<Instant>,
    pending: bool,
}

impl Schedule {
    fn request(&mut self, now: Instant, browser_lost: bool) -> bool {
        // Graphics resets can be ignored during cooldown. A closed WebView2
        // cannot be reloaded, so always retire it on the next planner pass.
        if self.pending
            || (!browser_lost && self.last_resume.is_some_and(|last| now < last + SPACING))
        {
            return false;
        }
        self.pending = true;
        true
    }

    fn take(&mut self, now: Instant) -> Option<Instant> {
        if !std::mem::take(&mut self.pending) {
            return None;
        }
        let resume = self
            .last_resume
            .map_or(now + PAUSE, |last| (now + PAUSE).max(last + SPACING));
        self.last_resume = Some(resume);
        Some(resume)
    }
}

static SCHEDULE: Mutex<Schedule> = Mutex::new(Schedule {
    last_resume: None,
    pending: false,
});

// Only Windows reports a graphics reset or browser loss.
#[allow(dead_code)]
pub(crate) fn ask(browser_lost: bool) -> bool {
    SCHEDULE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .request(Instant::now(), browser_lost)
}

/// Tear down now and resume at the returned deadline.
pub(super) fn take() -> Option<Instant> {
    SCHEDULE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take(Instant::now())
}

#[cfg(test)]
#[path = "rebuild_tests.rs"]
mod tests;
