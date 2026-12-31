//! What was found of each client on this machine: installed, configured, used.
use serde::Serialize;

/// Only non-sensitive evidence categories cross the native boundary. No credential,
/// config content, account identity, session text or personal path is retained here.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDiscovery {
    #[serde(skip)]
    pub id: String,
    pub installed: bool,
    pub configured: bool,
    pub usage: bool,
    pub evidence: Vec<String>,
    /// An app-level fallback the host can open, independent of CLI or storage evidence.
    #[serde(skip)]
    pub navigation_target: Option<serde_json::Value>,
}

impl ProviderDiscovery {
    /// The client's own settings, as distinct from an API key in another client.
    pub const CLIENT_SETTINGS: &'static str = "configuration-file";

    pub(crate) fn local_client(&self) -> bool {
        self.installed
            || self.usage
            || self
                .evidence
                .iter()
                .any(|item| item == Self::CLIENT_SETTINGS)
    }
}
