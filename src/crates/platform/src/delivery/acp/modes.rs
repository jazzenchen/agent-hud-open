//! Each ACP session's permission mode: the one it was started or last sent
//! in, and one the person changed it to, which the next words set first.
use super::*;

/// By client and the server's session: (current, wanted).
pub(super) type Modes =
    std::collections::HashMap<(Provider, String), (Option<String>, Option<String>)>;

impl AcpDriver {
    fn modes_held(&self) -> std::sync::MutexGuard<'_, Modes> {
        self.modes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The person changed the HUD's session `session` to `mode`: the next
    /// words into it set it first.
    pub(crate) fn want_mode(&self, provider: Provider, session: &str, mode: &str) {
        let Some((_, acp)) = defined(provider.as_str()) else {
            return;
        };
        let key = (provider, (acp.server_session)(session).to_owned());
        self.modes_held().entry(key).or_default().1 = Some(mode.to_owned());
    }

    /// The HUD's session `session`'s mode as Agent HUD knows it: one the
    /// person changed it to, else the one it started or was last sent in.
    pub(crate) fn mode(&self, provider: Provider, session: &str) -> Option<String> {
        let (_, acp) = defined(provider.as_str())?;
        let key = (provider, (acp.server_session)(session).to_owned());
        let held = self.modes_held();
        let (current, wanted) = held.get(&key)?;
        wanted.clone().or_else(|| current.clone())
    }

    /// The mode the person changed the server's `session` to, if they did,
    /// and the options that set it, as the client names them.
    pub(super) fn wanted_options(
        &self,
        provider: Provider,
        acp: &agent_hud_agents::acp::Acp,
        session: &str,
        asked: &agent_hud_agents::acp::Asked,
    ) -> (Option<String>, Vec<crate::acp::SessionOption>) {
        let key = (provider, session.to_owned());
        let wanted = self
            .modes_held()
            .get(&key)
            .and_then(|(_, wanted)| wanted.clone());
        let asked = agent_hud_agents::acp::Asked {
            permission: asked.permission.or(wanted.as_deref()),
            ..*asked
        };
        let option = |(id, value): (&str, String)| crate::acp::SessionOption {
            id: id.into(),
            value,
        };
        let options = (acp.options)(&asked).into_iter().map(option).collect();
        (asked.permission.map(str::to_owned), options)
    }

    /// The server's `session` runs in `mode` now, where one was set.
    pub(super) fn mode_set(&self, provider: Provider, session: &str, mode: Option<String>) {
        if let Some(mode) = mode {
            let key = (provider, session.to_owned());
            self.modes_held().insert(key, (Some(mode), None));
        }
    }
}
