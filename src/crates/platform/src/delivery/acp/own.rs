//! What Agent HUD keeps of the sessions it started with a client's ACP
//! server, and what it makes of how their turns went: where each was
//! started, so that a later message opens it there without asking the
//! server; why a turn failed; and how the person signs a server in.
use super::{defined, name, AcpDriver};
use crate::acp::AcpError;
use crate::delivery::Provider;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

impl AcpDriver {
    /// Keeps the folder of each session started from now on in `folder`,
    /// which lasts beyond this run of the app.
    pub(crate) fn keeping(self, folder: PathBuf) -> Self {
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(folder);
        self
    }

    /// The file that says where `provider`'s server session `session` was
    /// started; none for an id that is no file name.
    fn kept_at(&self, provider: Provider, session: &str) -> Option<PathBuf> {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        let named = !session.is_empty() && session.len() <= 128 && session.chars().all(plain);
        let name = format!("{}-{session}.json", provider.as_str());
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.as_ref().filter(|_| named).map(|kept| kept.join(name))
    }

    /// Notes that Agent HUD started the server session `session` in
    /// `folder`. Where that cannot be written, no later message goes to it.
    pub(crate) fn started(&self, provider: Provider, session: &str, folder: &Path) {
        if let Some(file) = self.kept_at(provider, session) {
            let _ = crate::delivery::atomic_json(&file, &serde_json::json!({ "folder": folder }));
        }
    }

    /// The folder Agent HUD started the server session `session` in.
    fn started_in(&self, provider: Provider, session: &str) -> Option<PathBuf> {
        let bytes = std::fs::read(self.kept_at(provider, session)?).ok()?;
        let kept: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        kept["folder"].as_str().map(PathBuf::from)
    }

    /// Why the first turn Agent HUD sent into the HUD's session `session`
    /// that ended at `since` (milliseconds) or later failed, in the
    /// client's words; none while it runs, went well, or was not this run
    /// of the app's. A turn failed when it ended with an error after its
    /// prompt was taken, when the model refused, or when its last words are
    /// those its client's definition tells a failed turn by
    /// (`agents::acp::Acp::failure`).
    pub(crate) fn failed_since(
        &self,
        provider: Provider,
        session: &str,
        since: u64,
    ) -> Option<String> {
        let (agent, acp) = self.driven(provider)?;
        let ends = self.acp.ends(agent.id, (acp.server_session)(session));
        let (_, end) = ends.into_iter().find(|(at, _)| *at >= since)?;
        let said = end.words.as_deref().and_then(acp.failure);
        let refused = (end.stop.as_deref() == Some("refusal")).then_some("the model refused");
        let why = end.error.as_deref().or(said).or(refused)?;
        Some(format!("{}: {why}", acp.name))
    }

    /// Asks the client to stop the turn Agent HUD sent that runs in the
    /// HUD's session `session` (`session/cancel`), and drops what waits for
    /// that turn's end: the person who stops a turn does not mean the next
    /// to begin. False where no such turn runs.
    pub(crate) fn cancel(&self, provider: Provider, session: &str) -> bool {
        let Some((agent, acp)) = self.driven(provider) else {
            return false;
        };
        self.forget_waiting(provider, session);
        self.acp.cancel(agent.id, (acp.server_session)(session))
    }

    /// `text` into the HUD's session `session`, where Agent HUD started it
    /// with this server (`started`), and opened in the folder it was
    /// started in; nothing goes to a session it did not start. The server
    /// is not asked for its list of sessions, which has Antigravity's open
    /// every conversation its other programs keep in the same Gemini
    /// folder (`acp-beside-desktop`).
    pub(crate) fn send_to_own(
        &self,
        provider: Provider,
        session: &str,
        text: &str,
    ) -> Result<(), AcpError> {
        let server = defined(provider.as_str()).map(|(_, acp)| (acp.server_session)(session));
        let folder = server.and_then(|server| self.started_in(provider, server));
        let Some(folder) = folder else {
            let words = format!(
                "Agent HUD did not start this session through {}",
                name(provider)
            );
            return Err(AcpError::Failed(words));
        };
        self.send(provider, session, &folder, text)
    }
}

/// What the protocol's own error for a server with no sign-in says
/// (`auth_required`), in lower case.
const SIGN_IN_ASKED: &str = "authentication required";

/// `error`, or, where it is the server asking for a sign-in it keeps apart
/// from its command line's (`agents::acp::Acp::sign_in`), how the person
/// gives it one. Nothing was taken either way.
pub(super) fn signed_out(provider: Provider, error: AcpError) -> AcpError {
    let AcpError::Failed(words) = &error else {
        return error;
    };
    let told = defined(provider.as_str()).and_then(|(agent, acp)| {
        let program = agent.program?;
        let arguments = acp.sign_in?.join(" ");
        Some(format!(
            "{} is not signed in for the sessions Agent HUD starts. Run `{program} {arguments}` in a terminal, sign in, then try again.",
            acp.name
        ))
    });
    match told {
        Some(told) if words.to_lowercase().contains(SIGN_IN_ASKED) => AcpError::Failed(told),
        _ => error,
    }
}
