//! Session ownership for list badges and agent discovery. Prompt origin,
//! delivery route and the engine chosen for new sessions are independent.
use super::*;
use std::time::Instant;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct SessionHosts {
    codex: Arc<HashMap<String, &'static str>>,
    grok: Arc<std::collections::BTreeSet<String>>,
}
pub(super) type HostCache = Mutex<Option<(Instant, SessionHosts)>>;

impl LocalClients {
    /// Share one read of the writer locks across rows and worker ticks.
    pub fn session_hosts(&self) -> SessionHosts {
        let mut cache = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, hosts)) = &*cache {
            if at.elapsed() < Duration::from_secs(5) {
                return hosts.clone();
            }
        }
        let hosts = SessionHosts {
            codex: Arc::new(SessionHosts::codex(&self.paths.codex_data)),
            grok: Arc::new(self.grok_terminals()),
        };
        *cache = Some((Instant::now(), hosts.clone()));
        hosts
    }
}

impl SessionHosts {
    fn codex(data: &std::path::Path) -> HashMap<String, &'static str> {
        let open = codex::open_threads_excluding(data, |_| false);
        if open.is_empty() {
            return HashMap::new();
        }
        let processes = crate::os::codex_processes().unwrap_or_default();
        let locks = data.join("thread-writer-locks");
        let writer = crate::os::codex_writer_lookup(&locks);
        let mut hosts = HashMap::new();
        for id in open {
            let owner = writer(&id);
            if let Some(surface) =
                writer_surface(owner.as_deref(), codex::cli_resumes(&processes, &id))
            {
                hosts.insert(id, surface);
            }
        }
        hosts
    }

    pub fn surface(&self, provider: &str, id: &str) -> Option<&'static str> {
        match Provider::parse(provider)? {
            Provider::Codex => self.codex.get(id).copied(),
            Provider::Grok if self.grok.contains(id) => Some("cli:others"),
            _ => None,
        }
    }
}

// The shared desktop server may also serve a terminal resuming this exact id.
fn writer_surface(name: Option<&str>, resumed: bool) -> Option<&'static str> {
    match name {
        Some(crate::os::OURS) => Some("desktop:agenthud"),
        _ if resumed => Some("cli:others"),
        Some(name) if codex::desktop_holder(name) => Some("desktop:codex"),
        Some("cli" | "WindowsTerminal") => Some("cli:others"),
        Some(_) => Some("others:external"),
        None => None,
    }
}

/// The wire value used by both the session directory and list_sessions.
/// Leave an unidentified client unmarked, even if its provider has a CLI.
pub fn session_channel(
    provider: &str,
    surface: Option<&str>,
    taken_over: bool,
) -> Option<&'static str> {
    use agent_hud_core::naming::surfaces::{AGENT_HUD, OTHERS};
    if taken_over {
        return Some("agentHud");
    }
    let (category, source) = surface?.split_once(':')?;
    Some(match category {
        _ if source == AGENT_HUD => "agentHud",
        "desktop" => "desktop",
        "cli" => "cli",
        OTHERS if source == OTHERS || source == provider => return None,
        _ => "other",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_session_channels_follow_writers_not_creators() {
        for (writer, resumed, expected) in [
            ("ChatGPT", false, "desktop"),
            ("Codex", false, "desktop"),
            ("Codex", true, "cli"),
            ("cli", false, "cli"),
            ("Code", false, "other"),
            (crate::os::OURS, false, "agentHud"),
        ] {
            let surface = writer_surface(Some(writer), resumed);
            assert_eq!(session_channel("codex", surface, false), Some(expected));
            assert_eq!(session_channel("codex", surface, true), Some("agentHud"));
        }
        assert_eq!(session_channel("codex", Some("others:codex"), false), None);
    }
}
