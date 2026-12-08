//! Whether a Codex thread takes a message now, for `list_sessions`: by the
//! ways that can reach it, and by the engine the person chose alone.
use super::*;
use agent_hud_platform::brand::model::{Kind, Reason};

impl Messaging {
    pub(crate) fn codex_reachable(&self, id: &str, language: Language) -> (Value, String) {
        let pinned = delivery::codex_pinned();
        let open = || delivery::codex_thread_open(&self.places.codex_data, id);
        let desktop = || delivery::codex_desktop_installed(&self.places.applications);
        // Only the desktop app chosen: its own channel where it has the
        // thread open, else Codex's queue, which wakes the thread in it;
        // never a terminal's Codex.
        if pinned == Some(Kind::Desktop) && !desktop() {
            let why = Reason::NothingReady.words_for(Some(Kind::Desktop));
            return (json!(false), agent_hud_core::l10n::tr_in(language, why));
        }
        // With neither a command line nor the shared daemon, nothing can
        // queue it, even into a thread an app has open.
        let daemon = self
            .places
            .codex_data
            .join("app-server-control/app-server-control.sock");
        if !self.places.codex_command && !daemon.exists() {
            return (json!(false), words::codex_no_command(language));
        }
        if open() {
            return (json!(true), words::codex_open(language));
        }
        // Only the command line chosen: the app is not opened for it.
        if pinned != Some(Kind::Cli) && desktop() {
            return (json!(true), words::codex_wakes(language));
        }
        (Value::Null, words::codex_waits(language))
    }
}
