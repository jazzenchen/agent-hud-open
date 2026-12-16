//! How Agent HUD's MCP tools (the HUD tools) stand in a Harness host, as
//! the plugin finds them (`agent-hud-tools.mjs`). Harness turns off a plugin
//! entry whose dsh peers do not match its own version, in memory and with one
//! line on stderr only: a profile's own `@deepseek-ai/dsh-mcp-client`, which
//! loads before the copy Harness ships and pins its peers to its own version,
//! takes Agent HUD's tools with it after a Harness update. Its sessions then
//! take messages but have no tool to reply with.
use serde_json::Value;

/// The plugin's report on Agent HUD's MCP tools in one host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudTools {
    pub state: ToolsState,
    /// The Harness profile the host runs.
    pub profile: Option<String>,
    /// The running Harness's version.
    pub harness: Option<String>,
    /// The dsh-mcp-client the entry loads, when the plugin found it.
    pub client: Option<ToolsClient>,
    /// Why the entry failed, as Harness says.
    pub error: Option<String>,
}

/// Where Agent HUD's MCP entry stands in a host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolsState {
    /// A tool named `mcp__agent-hud__…` is there.
    Ready,
    /// The entry is turned off: by Harness when its dsh-mcp-client does not
    /// match Harness's version, or by the person.
    Off,
    /// The entry failed to load.
    Failed,
    /// The entry is still loading.
    Loading,
    /// It loaded but no tool came: its server never connected.
    NoTools,
    /// The host has no entry for Agent HUD's server.
    Missing,
}

/// The dsh-mcp-client package an entry loads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolsClient {
    pub version: Option<String>,
    /// It is the profile's own copy, in its folder, not the one Harness ships.
    pub own: bool,
    /// The dsh versions it asks for: its dsh peers, or its `engines.dsh`.
    pub peers: Vec<String>,
}

/// A profile's own dsh-mcp-client whose version does not match Harness's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaleClient<'a> {
    pub profile: &'a str,
    pub client: &'a str,
    pub harness: &'a str,
}

impl HudTools {
    /// The record in a host's check-in; None when there is none or its state
    /// is one this app does not know.
    pub(super) fn read(value: &Value) -> Option<Self> {
        let state = match value["state"].as_str()? {
            "ready" => ToolsState::Ready,
            "off" => ToolsState::Off,
            "failed" => ToolsState::Failed,
            "loading" => ToolsState::Loading,
            "no-tools" => ToolsState::NoTools,
            "missing" => ToolsState::Missing,
            _ => return None,
        };
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let client = &value["client"];
        Some(Self {
            state,
            profile: text(&value["profile"]),
            harness: text(&value["harness"]),
            client: client.is_object().then(|| ToolsClient {
                version: text(&client["version"]),
                own: client["own"] == true,
                peers: client["peers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|peer| peer.as_str().map(str::to_owned))
                    .collect(),
            }),
            error: text(&value["error"]).filter(|error| !error.is_empty()),
        })
    }

    /// Whether the host's sessions have no Agent HUD tools though its entry
    /// is there: Harness turned it off, it failed, or its server never
    /// connected.
    pub fn cut(&self) -> bool {
        matches!(
            self.state,
            ToolsState::Off | ToolsState::Failed | ToolsState::NoTools
        )
    }

    /// A turned-off entry whose dsh-mcp-client is the profile's own and asks
    /// for an exact dsh version other than the running Harness's: the
    /// version check Harness makes before it loads a plugin.
    pub fn stale_client(&self) -> Option<StaleClient<'_>> {
        let client = self.client.as_ref().filter(|client| client.own)?;
        let harness = self.harness.as_deref()?;
        let differs = client
            .peers
            .iter()
            .any(|peer| exact_version(peer) && peer != harness);
        (self.state == ToolsState::Off && differs).then_some(StaleClient {
            profile: self.profile.as_deref()?,
            client: client.version.as_deref()?,
            harness,
        })
    }
}

/// Whether `range` names one version, as `0.3.0` or `0.3.0-rc.2`, rather
/// than a range that may hold Harness's.
fn exact_version(range: &str) -> bool {
    let core = range.split(['-', '+']).next().unwrap_or_default();
    let parts = core.split('.').collect::<Vec<_>>();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
        && range
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_profiles_own_client_pinned_to_another_version_is_stale() {
        let record = json!({"state":"off","profile":"desktop","harness":"0.3.0-rc.2",
            "client":{"version":"0.2.2-rc.5","own":true,"peers":["0.2.2-rc.5"]}});
        let tools = HudTools::read(&record).unwrap();
        assert!(tools.cut());
        assert_eq!(
            tools.stale_client(),
            Some(StaleClient {
                profile: "desktop",
                client: "0.2.2-rc.5",
                harness: "0.3.0-rc.2"
            })
        );
        // Harness's own copy, a range, the same version or an entry not
        // turned off: nothing says the version is why.
        for (state, own, peers) in [
            ("off", false, json!(["0.2.2-rc.5"])),
            ("off", true, json!(["^0.2.0"])),
            ("off", true, json!(["workspace:*"])),
            ("off", true, json!(["0.3.0-rc.2"])),
            ("failed", true, json!(["0.2.2-rc.5"])),
        ] {
            let mut record = record.clone();
            record["state"] = json!(state);
            record["client"]["own"] = json!(own);
            record["client"]["peers"] = peers;
            let tools = HudTools::read(&record).unwrap();
            assert_eq!(tools.stale_client(), None, "{record}");
        }
    }

    #[test]
    fn each_state_is_read_and_only_off_failed_and_no_tools_cut() {
        for (state, cut) in [
            ("ready", false),
            ("off", true),
            ("failed", true),
            ("loading", false),
            ("no-tools", true),
            ("missing", false),
        ] {
            let tools = HudTools::read(&json!({"state": state})).unwrap();
            assert_eq!(tools.cut(), cut, "{state}");
            assert_eq!(tools.client, None);
        }
        assert_eq!(HudTools::read(&json!({"state":"sleeping"})), None);
        assert_eq!(HudTools::read(&Value::Null), None);
        let failed = HudTools::read(&json!({"state":"failed","error":"spawn ENOENT"})).unwrap();
        assert_eq!(failed.error.as_deref(), Some("spawn ENOENT"));
    }

    #[test]
    fn only_a_whole_version_counts_as_exact() {
        for exact in ["0.3.0", "0.3.0-rc.2", "1.10.0+build.1"] {
            assert!(exact_version(exact), "{exact}");
        }
        for range in [
            "^0.3.0",
            "~0.3.0",
            "0.3",
            "0.3.x",
            "*",
            "",
            ">=0.2.0",
            "0.2.0 || 0.3.0",
        ] {
            assert!(!exact_version(range), "{range}");
        }
    }
}
