//! Whether a Codex thread takes a message now, for `list_sessions`: a Codex
//! to queue it through, and who runs it (`delivery::codex`).
use super::*;
use agent_hud_platform::brand::model::{Kind, Reason};

impl Messaging {
    pub(crate) fn codex_reachable(
        &self,
        id: &str,
        session: &Value,
        language: Language,
    ) -> (Value, String) {
        let pinned = delivery::codex_pinned();
        let desktop = delivery::codex_desktop_installed(&self.places.applications);
        // Only the desktop app chosen, and it is not here.
        if pinned == Some(Kind::Desktop) && !desktop {
            let why = Reason::NothingReady.words_for(Some(Kind::Desktop));
            return (json!(false), agent_hud_core::l10n::tr_in(language, why));
        }
        // Without a Codex to run, nothing can queue it, even into a thread
        // an app has open.
        if !self.places.codex_command {
            return (json!(false), words::codex_no_command(language));
        }
        // Both ways through the queue below say so where it may be held.
        let stopped = || codex_stopped(session).map(|_| words::codex_stopped(language));
        if delivery::codex_thread_open(&self.places.codex_data, id) {
            let how = stopped().unwrap_or_else(|| words::codex_open(language));
            return (json!(true), how);
        }
        // The command line alone chosen: the app is not opened for it.
        if pinned != Some(Kind::Cli) && desktop {
            let how = stopped().unwrap_or_else(|| words::codex_wakes(language));
            return (json!(true), how);
        }
        (json!(true), words::codex_runs(language))
    }
}
