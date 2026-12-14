//! Antigravity's driver: whether the app has let go of a conversation, and
//! archiving one in the app, through the service its own skill documents
//! (`clients::antigravity::service::Conversations`). Only the app's own
//! conversations: its command line's and its IDE's were not tried.
//!
//! Tried on 2026-12-12 (Antigravity 2.39, agy 1.5.29): while the app has a
//! conversation open, its language server holds an `flock` on
//! `<gemini>/antigravity/presence/<conversation>.lock`. agy reads none of
//! it: an `agy acp` in the app's folder loads and writes the conversation
//! while the app has it open, and resumes any turn that runs there. So a
//! conversation is free only while no language server of the app's folder
//! runs and nothing holds its presence lock. Taken over with the app
//! closed, agy went on with the whole history, and the app, opened again,
//! showed agy's turn and went on from it.
use super::super::driver::{Along, Came, Cannot, Hold, Holder, SessionRef, WayIn, Why};
use super::*;
use crate::clients::antigravity::service::{Conversations, Outcome};
use std::{
    fs,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

/// How long it is believed whether the app runs: the windows ask for each
/// session they list.
const BELIEVED: Duration = Duration::from_secs(5);

/// The app's own data folder under the Gemini folder.
const APP_FOLDER: &str = "antigravity";

/// Whether a command line is a language server of the app's own folder.
fn serves_app(command: &str) -> bool {
    let mut words = command.split_whitespace();
    if !words.clone().any(|word| word.ends_with("language_server")) {
        return false;
    }
    while let Some(word) = words.next() {
        if word == "--app_data_dir" {
            return words.next() == Some(APP_FOLDER);
        }
        if let Some(value) = word.strip_prefix("--app_data_dir=") {
            return value == APP_FOLDER;
        }
    }
    false
}

/// Whether something holds `lock` now: asked without waiting, let go at once.
fn locked(lock: &Path) -> bool {
    let Ok(file) = fs::File::open(lock) else {
        return false;
    };
    match file.try_lock_shared() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(fs::TryLockError::WouldBlock) => true,
        Err(fs::TryLockError::Error(_)) => false,
    }
}

/// The conversations of Antigravity's app.
pub(in crate::delivery) struct SessionDriver {
    home: PathBuf,
    /// Whether the app ran at the last look, and when that was.
    runs: Mutex<Option<(Instant, bool)>>,
}

impl SessionDriver {
    pub fn new(home: PathBuf) -> Self {
        Self {
            home,
            runs: Mutex::default(),
        }
    }

    fn app_runs(&self) -> bool {
        let mut known = self.runs.lock().unwrap_or_else(PoisonError::into_inner);
        match *known {
            Some((at, runs)) if at.elapsed() < BELIEVED => runs,
            _ => {
                let runs = Conversations::app_runs();
                *known = Some((Instant::now(), runs));
                runs
            }
        }
    }

    fn pass(&self, sessions: &[SessionRef], archived: bool) -> Vec<Came> {
        let app = Conversations::find();
        let one =
            |session: &SessionRef| came(app.archive(antigravity_cascade_id(&session.id), archived));
        sessions.iter().map(one).collect()
    }
}

/// What the app's answer comes to.
fn came(outcome: Outcome) -> Came {
    match outcome {
        Outcome::Done => Came::Done,
        Outcome::Running => Came::Later {
            why: Why::InUse,
            said: Some("working".into()),
        },
        Outcome::NotRunning => Came::NOT_RUNNING,
        Outcome::NoAnswer => Came::NO_ANSWER,
        Outcome::Unknown => Came::REFUSED,
        Outcome::TooOld => Came::cannot(Cannot::NeedsUpdate),
        Outcome::Refused(words) => Came::Refused {
            said: (!words.is_empty()).then_some(words),
        },
    }
}

impl crate::delivery::driver::SessionDriver for SessionDriver {
    fn way_in(&self) -> Option<WayIn> {
        Some(WayIn::LanguageServer)
    }
    /// The person chose this way in as they clicked, and nobody else has it
    /// (`Conversations`).
    fn asks_for_a_person(&self) -> bool {
        true
    }
    fn along(&self) -> Along {
        match self.app_runs() {
            true => Along::Yes,
            false => Along::WhenRunning,
        }
    }
    fn archive(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.pass(sessions, true)
    }
    fn restore(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.pass(sessions, false)
    }
    fn holder(&self, session: &str) -> Option<Hold> {
        let conversation = antigravity_cascade_id(session);
        if !valid_uuid(conversation) {
            return None;
        }
        let presence = self
            .home
            .join(".gemini")
            .join(APP_FOLDER)
            .join("presence")
            .join(format!("{conversation}.lock"));
        let app_runs = crate::os::processes()
            .map(|processes| processes.iter().any(|process| serves_app(&process.command)))
            // Not knowing is not leave to take it.
            .unwrap_or(true);
        Some(if app_runs || locked(&presence) {
            Hold::held(Holder::AntigravityApp, None)
        } else {
            Hold::Free
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_app_answers_is_told_in_the_words_of_every_driver() {
        let working = Came::Later {
            why: Why::InUse,
            said: Some("working".into()),
        };
        let said = |words: &str| Came::Refused {
            said: Some(words.into()),
        };
        for (outcome, expected) in [
            (Outcome::Done, Came::Done),
            (Outcome::Running, working),
            (Outcome::NotRunning, Came::NOT_RUNNING),
            (Outcome::NoAnswer, Came::NO_ANSWER),
            (Outcome::Unknown, Came::REFUSED),
            (Outcome::TooOld, said("needsUpdate")),
            (Outcome::Refused("not now".into()), said("not now")),
            (Outcome::Refused(String::new()), Came::REFUSED),
        ] {
            assert_eq!(came(outcome), expected);
        }
    }

    #[test]
    fn only_a_server_of_the_apps_own_folder_holds_its_conversations() {
        let app = "/Applications/Antigravity.app/Contents/Resources/bin/language_server --standalone --app_data_dir antigravity --parent_pipe_path x";
        assert!(serves_app(app));
        assert!(serves_app("language_server --app_data_dir=antigravity"));
        assert!(!serves_app(
            "language_server --app_data_dir antigravity-agent-hud"
        ));
        assert!(!serves_app("agy acp --app-data-dir antigravity"));
        assert!(!serves_app("language_server --standalone"));
    }
}
