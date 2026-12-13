//! Antigravity's driver: whether the app has let go of a conversation. No
//! way to archive one was found.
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
use super::super::driver::{Hold, Holder};
use super::*;
use std::fs;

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
}

impl SessionDriver {
    pub fn new(home: PathBuf) -> Self {
        Self { home }
    }
}

impl crate::delivery::driver::SessionDriver for SessionDriver {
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
