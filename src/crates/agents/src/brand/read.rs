//! What the agents Agent HUD only reads, or only answers, have alike. None
//! of them takes a message or starts a session, so none has a switch.
use super::{Can::*, Fit, Fitting, Means, Way, POSIX};

/// The sessions the client keeps on disk.
pub static FILES: Way = Way::new(Means::Files, &[Status]);
/// Agent HUD's observer in the client, which records each turn.
pub static OBSERVER: Way = Way::new(Means::Observer, &[Status]);
/// A permission hook, where hooks run.
pub static ASK: Way = Way::new(Means::Hooks, &[Answer, Status]).on(POSIX);
/// A permission hook on every system (GitHub Copilot).
pub static ASK_EVERYWHERE: Way = Way::new(Means::Hooks, &[Answer, Status]);
/// Hooks that only report: a turn ended, a session waits.
pub static REPORT: Way = Way::new(Means::Hooks, &[Status]).on(POSIX);

/// Agent HUD's hooks in the client's settings, where hooks run.
pub const HOOKS: &[Fit] = &[Fit {
    what: Fitting::Hooks,
    os: POSIX,
}];
pub const HOOKS_EVERYWHERE: &[Fit] = &[Fit::everywhere(Fitting::Hooks)];
/// Agent HUD's observer extension.
pub const OBSERVER_FIT: &[Fit] = &[Fit::everywhere(Fitting::Observer)];
