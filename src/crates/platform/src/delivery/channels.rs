//! Session ownership for list badges and agent discovery. Prompt origin,
//! delivery route and the engine chosen for new sessions are independent.
use super::*;
use std::time::Instant;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct SessionHosts(Arc<HashMap<String, &'static str>>);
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
        let hosts = SessionHosts::read(&self.paths.codex_data);
        *cache = Some((Instant::now(), hosts.clone()));
        hosts
    }
}

impl SessionHosts {
    fn read(data: &std::path::Path) -> Self {
        let open = codex::open_threads_excluding(data, |_| false);
        if open.is_empty() {
            return Self::default();
        }
        let processes = crate::os::codex_processes().unwrap_or_default();
        let locks = data.join("thread-writer-locks");
        #[cfg(target_os = "macos")]
        let writers = crate::os::codex_writers(&locks);
        let mut hosts = HashMap::new();
        for id in open {
            #[cfg(target_os = "macos")]
            let name = writers.get(&id).map(String::as_str);
            #[cfg(not(target_os = "macos"))]
            let owner = crate::os::file_holder(&locks.join(format!("{id}.lock")));
            #[cfg(not(target_os = "macos"))]
            let name = owner.as_deref();
            if let Some(surface) = writer_surface(name, codex::cli_resumes(&processes, &id)) {
                hosts.insert(id, surface);
            }
        }
        Self(Arc::new(hosts))
    }

    pub fn surface(&self, provider: &str, id: &str) -> Option<&'static str> {
        if provider != "codex" {
            return None;
        }
        self.0.get(id).copied()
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
