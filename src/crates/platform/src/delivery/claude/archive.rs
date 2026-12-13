//! Archiving a session in the Claude app and restoring it. The app takes it
//! from one of its own sessions alone (`archive_session`, `unarchive_session`
//! of its session tools), so Agent HUD asks through its plugin in one that is
//! open there, never the one to be archived or one that comes from it: the
//! app may archive that one along. Claude Code's command line archives
//! nothing, and a session the app does not list is left alone.
//!
//! The app has the last word. It turns down a session that works, is pinned
//! or open on screen, runs a command in its terminal or may hold unsaved
//! changes, and says which; nothing here tells it that the person approved,
//! which is for its own cards to say. What it does beyond archiving: it stops
//! the session's process, deletes a worktree of its own that holds nothing
//! uncommitted, and archives the side sessions that share that worktree or
//! have finished (read in the app's code, 19.9903.1; the calls tried on
//! 2026-12-13).
use super::super::driver::{Along, Came, SessionRef, Why};
use super::session::SessionDriver;
use crate::claude_plugin::{self as plugin, AppAnswer, ARCHIVE_LIFETIME};
use std::time::{Duration, Instant, SystemTime};

/// How long the app may take once it was asked: it ends a process and may
/// remove a worktree. Past this its own list says what became of it.
const ANSWERED_WITHIN: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(250);
/// How many of its open sessions are tried: one may just have closed.
const TRIED: usize = 3;

impl SessionDriver {
    /// Whether the app archives along now: with a session open there to ask
    /// it through, which is none of `sessions`.
    pub(super) fn app_archives(&self, sessions: &[SessionRef]) -> Along {
        if !plugin::installed(self.claude_config()) {
            Along::NeedsPlugin
        } else if self.askable(sessions).is_empty() {
            Along::WhenRunning
        } else {
            Along::Yes
        }
    }

    /// The sessions the app can be asked through about `sessions`.
    fn askable(&self, sessions: &[SessionRef]) -> Vec<String> {
        let mut askable = self.channel.archivers(SystemTime::now());
        askable.retain(|open| {
            !sessions
                .iter()
                .any(|session| session.id == *open || session.below.contains(open))
        });
        askable
    }

    /// Asks the app to archive `sessions`, or to restore them: what came of
    /// each, in their order. One after the other, so one archived along with
    /// an earlier one is no second request.
    pub(super) fn ask_app(&self, sessions: &[SessionRef], archived: bool) -> Vec<Came> {
        let mut askable = self.askable(sessions);
        askable.truncate(TRIED);
        sessions
            .iter()
            .map(|session| match session.listed_as.as_deref() {
                Some(local) => self.ask_about(&mut askable, local, archived),
                None => Came::Unsupported,
            })
            .collect()
    }

    /// Asks about the app's session `local` through the first of `askable`
    /// that takes it; one that does not is asked no more.
    fn ask_about(&self, askable: &mut Vec<String>, local: &str, archived: bool) -> Came {
        while let Some(asked) = askable.first().cloned() {
            let id = uuid::Uuid::new_v4().simple().to_string();
            let left = self
                .channel
                .ask_archive(&asked, &id, local, archived, SystemTime::now());
            let answer = match left {
                Ok(()) => self.answer(&asked, &id),
                Err(_) => AppAnswer::Waiting,
            };
            self.channel.drop_archive(&asked, &id);
            match answer {
                AppAnswer::Waiting => drop(askable.remove(0)),
                AppAnswer::Taken | AppAnswer::Failed(_) => return Came::NO_ANSWER,
                AppAnswer::Said { refused, text } => return came(archived, refused, &text),
            }
        }
        Came::NOT_RUNNING
    }

    fn answer(&self, asked: &str, id: &str) -> AppAnswer {
        let began = Instant::now();
        loop {
            let answer = self.channel.archive_answer(asked, id);
            let within = match answer {
                AppAnswer::Waiting => ARCHIVE_LIFETIME + Duration::from_secs(1),
                AppAnswer::Taken => ARCHIVE_LIFETIME + ANSWERED_WITHIN,
                _ => return answer,
            };
            if began.elapsed() >= within {
                return answer;
            }
            std::thread::sleep(POLL);
        }
    }
}

/// The app's refusals by their words, with the code the windows word each by,
/// and whether the same session may be archived later with nobody deciding
/// anything.
const REFUSALS: [(&str, &str, bool); 7] = [
    ("is still working", "working", true),
    ("still has live work", "working", true),
    ("pinned or in use", "open", true),
    ("a message is waiting", "messageWaiting", true),
    ("running in its Terminal", "terminal", true),
    ("Keep awake", "keepAwake", false),
    ("unsaved changes", "unsaved", false),
];
/// How much of other words is kept.
const WORDS: usize = 300;

/// What the app's answer `text` means, to archiving or restoring.
fn came(archived: bool, refused: bool, text: &str) -> Came {
    if !refused {
        // "Archiving session …" is done once the turn it was asked in ends.
        return match archived && text.starts_with("Archiving") {
            true => Came::NO_ANSWER,
            false => Came::Done,
        };
    }
    let stands = match archived {
        true => ["is already archived", "was archived in the meantime"],
        false => ["is not archived", "is not archived."],
    };
    if stands.iter().any(|stands| text.contains(stands)) {
        return Came::Done;
    }
    // A side session's terminal: "in the Terminal of its side session".
    let known = REFUSALS.iter().find(|(words, ..)| text.contains(words));
    let known = known.or_else(|| {
        let command = text.contains("a command is still running");
        command.then(|| &REFUSALS[4])
    });
    match known {
        Some((_, code, true)) => Came::Later {
            why: Why::InUse,
            said: Some((*code).into()),
        },
        Some((_, code, false)) => Came::Refused {
            said: Some((*code).into()),
        },
        None => Came::Refused {
            said: Some(text.trim().chars().take(WORDS).collect()),
        },
    }
}

#[cfg(test)]
mod tests;
