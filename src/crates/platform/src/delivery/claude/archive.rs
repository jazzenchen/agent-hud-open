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
/// How many sessions it is asked about at once: each may take it seconds.
const TOGETHER: usize = 8;

impl SessionDriver {
    /// Whether the app archives along now: with a session open there to ask
    /// it through, which is none of `sessions`.
    pub(super) fn app_archives(&self, sessions: &[SessionRef]) -> Along {
        if !plugin::installed(self.claude_config()) {
            Along::NeedsPlugin
        } else if self.askable(sessions).is_empty() {
            Along::WhenSession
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
    /// each, in their order.
    pub(super) fn ask_app(&self, sessions: &[SessionRef], archived: bool) -> Vec<Came> {
        let mut askable = self.askable(sessions);
        askable.truncate(TRIED);
        let together = sessions.chunks(TOGETHER);
        together
            .flat_map(|sessions| self.ask_about(&mut askable, sessions, archived))
            .collect()
    }

    /// Asks about `sessions` through the first of `askable` that takes them;
    /// one that takes none, or cannot be reached, is asked no more.
    fn ask_about(
        &self,
        askable: &mut Vec<String>,
        sessions: &[SessionRef],
        archived: bool,
    ) -> Vec<Came> {
        let unlisted = |session: &SessionRef| session.listed_as.is_none();
        let mut answers = sessions
            .iter()
            .map(|session| unlisted(session).then_some(Came::Unsupported))
            .collect::<Vec<_>>();
        while answers.iter().any(Option::is_none) {
            let Some(asked) = askable.first().cloned() else {
                break;
            };
            let left = sessions
                .iter()
                .enumerate()
                .filter(|(at, _)| answers[*at].is_none())
                .filter_map(|(at, session)| {
                    let id = uuid::Uuid::new_v4().simple().to_string();
                    let local = session.listed_as.as_deref()?;
                    let now = SystemTime::now();
                    let left = self.channel.ask_archive(&asked, &id, local, archived, now);
                    left.ok().map(|()| (at, id))
                })
                .collect::<Vec<_>>();
            let (began, mut taken) = (Instant::now(), false);
            for (at, id) in left {
                let answer = self.answer(&asked, &id, began);
                self.channel.drop_archive(&asked, &id);
                taken |= answer != AppAnswer::Waiting;
                answers[at] = match answer {
                    AppAnswer::Waiting => None,
                    AppAnswer::Taken | AppAnswer::Failed(_) => Some(Came::NO_ANSWER),
                    AppAnswer::Said { refused, text } => Some(came(archived, refused, &text)),
                };
            }
            if !taken {
                askable.remove(0);
            }
        }
        let rest = |answer: Option<Came>| answer.unwrap_or_else(no_session);
        answers.into_iter().map(rest).collect()
    }

    /// What came of the request `id`, left at `began` with others.
    fn answer(&self, asked: &str, id: &str, began: Instant) -> AppAnswer {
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

/// No session the app could be asked through is open there, whether it runs
/// or not: `said` has the windows say so.
fn no_session() -> Came {
    Came::Later {
        why: Why::NotRunning,
        said: Some("noSession".into()),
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
