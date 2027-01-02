//! Read-only client discovery from the original AgentClient/AdditionalSource layouts.
//! Never run a client, key resolver, login helper, hook, or authenticated API request.
use crate::installs::Inventory;
use agent_hud_agents::ALL;
use agent_hud_core::ProviderDiscovery;
use serde_json::Value;
use std::{collections::HashMap, fs, path::Path};

pub(super) fn discover(home: &Path) -> Vec<ProviderDiscovery> {
    let environment = std::env::vars().collect::<HashMap<_, _>>();
    discover_at(home, &environment)
}

/// Explicit inputs also allow isolated fixture verification without changing HOME.
/// Each client's descriptor says where to look (`Agent::discovery`).
pub fn discover_at(home: &Path, env: &HashMap<String, String>) -> Vec<ProviderDiscovery> {
    let mut scan = Inventory::new(home, env);
    ALL.iter()
        .map(|agent| look_for(agent.id, agent.discovery, &mut scan))
        .collect()
}

/// What was found of each client an agent is split into (`agents::split`),
/// each by its own evidence alone, so a desktop app is found apart from the
/// agent's command line.
pub(super) fn discover_clients(home: &Path) -> Vec<ProviderDiscovery> {
    let env = std::env::vars().collect::<HashMap<_, _>>();
    discover_clients_at(home, &env)
}

pub fn discover_clients_at(home: &Path, env: &HashMap<String, String>) -> Vec<ProviderDiscovery> {
    let mut scan = Inventory::new(home, env);
    agent_hud_agents::split::all()
        .flat_map(|clients| clients.iter())
        .map(|client| look_for(client.id, client.discovery, &mut scan))
        .collect()
}

/// Is one client's local profile in use? Use the same evidence as the
/// hook installer, including a command installed outside the profile.
pub(super) fn present(
    home: &Path,
    env: &HashMap<String, String>,
    id: &str,
    discovery: &agent_hud_agents::Discovery,
) -> bool {
    let found = look_for(id, discovery, &mut Inventory::new(home, env));
    found.installed || found.configured || found.usage
}

/// What tells one client is here, by the descriptor's places. Its programs
/// and apps are the install record's (`installs`), the same answer a start
/// or a route gets.
fn look_for(
    id: &str,
    discovery: &agent_hud_agents::Discovery,
    scan: &mut Inventory<'_>,
) -> ProviderDiscovery {
    let (home, env) = (scan.home, scan.env);
    let look = Looking { home, env };
    let found = &mut ProviderDiscovery {
        id: id.into(),
        ..Default::default()
    };
    found.navigation_target = crate::navigation::app_target(discovery);
    if let Some(page) = agent_hud_agents::account_provider(id).and_then(|p| p.usage_page) {
        let data = crate::os::environment_value(env, agent_hud_agents::DATA_DIR_VARIABLE)
            .filter(|path| !path.is_empty())
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| crate::NativePlatform { home: home.into() }.default_data_dir());
        if crate::accounts::page::granted(&data, page) {
            mark(found, "configured", "usage-page-consent");
        }
    }
    let paths = |locations: &[agent_hud_agents::Location]| {
        locations
            .iter()
            .map(|location| crate::os::resolve(home, env, location))
            .collect::<Vec<_>>()
    };
    if paths(discovery.storage)
        .iter()
        .flatten()
        .any(|path| path.exists())
    {
        mark(found, "installed", "client-storage");
    }
    if paths(discovery.settings)
        .iter()
        .flatten()
        .any(|path| path.exists())
    {
        mark(found, "configured", ProviderDiscovery::CLIENT_SETTINGS);
    }
    // One budget for a client's session folders; a location with
    // profile folders gives each its own, as each is an installation.
    let mut budget = 512;
    let used = paths(discovery.sessions).into_iter().any(|group| {
        if group.len() > 1 {
            group.iter().any(|path| has_session_file(path, 6, &mut 512))
        } else {
            group
                .iter()
                .any(|path| has_session_file(path, 6, &mut budget))
        }
    });
    if used {
        mark(found, "usage", "local-session-files");
    }
    if paths(discovery.usage_files)
        .iter()
        .flatten()
        .any(|path| path.is_file() && fs::metadata(path).is_ok_and(|meta| meta.len() > 0))
    {
        mark(found, "usage", "local-session-files");
    }
    // A command line of the client's own: on PATH, in an install folder or
    // written in Settings. The copy an app or an editor's extension carries
    // belongs to that app here, and another program's launcher under the
    // name (the Antigravity IDE's `agy`) is not the client.
    use crate::installs::Source;
    if discovery.commands.iter().any(|name| {
        let look = scan.programs(name);
        !look.seen.is_empty()
            || look
                .found
                .iter()
                .any(|found| !matches!(found.source, Source::App | Source::Extension))
    }) {
        mark(found, "installed", "executable");
    }
    if !found.installed
        && crate::installs::client_application(home, env, id, discovery.apps, discovery.bundles)
            .found
    {
        mark(found, "installed", "desktop-application");
    }
    if discovery
        .credentials_env
        .iter()
        .any(|key| env.get(*key).is_some_and(|value| !value.is_empty()))
    {
        mark(found, "configured", "provider-environment");
    }
    if let Some(rule) = discovery.configured {
        for evidence in rule(&look) {
            mark(found, "configured", evidence);
        }
    }
    std::mem::take(found)
}

/// The machine as a client's own configuration rule looks at it.
struct Looking<'a> {
    home: &'a Path,
    env: &'a HashMap<String, String>,
}
impl agent_hud_agents::Look for Looking<'_> {
    fn env(&self, key: &str) -> Option<&str> {
        self.env.get(key).map(String::as_str)
    }
    fn exists(&self, location: &agent_hud_agents::Location) -> bool {
        crate::os::resolve(self.home, self.env, location)
            .iter()
            .any(|path| path.exists())
    }
    fn settings(&self, location: &agent_hud_agents::Location) -> Value {
        crate::os::resolve(self.home, self.env, location)
            .first()
            .map_or(Value::Null, |path| read_config(path))
    }
    fn text(&self, location: &agent_hud_agents::Location) -> Option<String> {
        let path = crate::os::resolve(self.home, self.env, location)
            .into_iter()
            .next()?;
        if !fs::metadata(&path).is_ok_and(|meta| meta.len() <= 1024 * 1024) {
            return None;
        }
        fs::read_to_string(path).ok()
    }
}

fn mark(provider: &mut ProviderDiscovery, kind: &str, evidence: &str) {
    match kind {
        "installed" => provider.installed = true,
        "configured" => provider.configured = true,
        "usage" => provider.usage = true,
        _ => {}
    }
    if !provider.evidence.iter().any(|item| item == evidence) {
        provider.evidence.push(evidence.into());
    }
}

fn has_session_file(path: &Path, depth: usize, budget: &mut usize) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.is_symlink() {
        return false;
    }
    if meta.is_file() {
        // A database's existence proves a client storage installation, not that it
        // contains billable usage. Readers for those formats remain detection-only.
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        return meta.len() > 0
            && (name.ends_with(".jsonl")
                || name.ends_with(".jsonl.zstd")
                || name == "session.json");
    }
    depth > 0
        && fs::read_dir(path).is_ok_and(|entries| {
            entries
                .filter_map(Result::ok)
                .any(|entry| has_session_file(&entry.path(), depth - 1, budget))
        })
}
// Bounded structural configuration inspection: secrets are checked only for presence,
// never copied into discovery results, logs, account records or API requests.
fn read_config(path: &Path) -> Value {
    if !fs::metadata(path).is_ok_and(|meta| meta.len() <= 1024 * 1024) {
        return Value::Null;
    }
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&agent_hud_agents::discovery::jsonc(&bytes)).ok())
        .unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    /// The evidence the files give, leaving out what the machine has
    /// installed (programs, apps), which tests cannot fix.
    fn from_files(home: &Path, env: &[(&str, &str)]) -> HashMap<String, Vec<String>> {
        let env: HashMap<String, String> = env
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        discover_at(home, &env)
            .into_iter()
            .map(|found| {
                let evidence = found
                    .evidence
                    .into_iter()
                    .filter(|e| e != "executable" && e != "desktop-application")
                    .collect();
                (found.id, evidence)
            })
            .collect()
    }

    #[test]
    fn a_grok_build_profile_alone_is_not_cli_storage() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path();
        file(
            &home.join(".grok/agent-host-daemon/sessions/demo/meta.json"),
            "{}",
        );
        assert!(from_files(home, &[])["grok-cli"].is_empty());
        let clients = discover_clients_at(home, &HashMap::new());
        let build = clients.iter().find(|one| one.id == "grok-build").unwrap();
        assert!(build.evidence.iter().any(|item| item == "client-storage"));
        file(&home.join(".grok/config.toml"), "[cli]");
        assert!(from_files(home, &[])["grok-cli"]
            .iter()
            .any(|item| item == ProviderDiscovery::CLIENT_SETTINGS));
    }

    #[test]
    fn files_in_each_clients_places_tell_what_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        file(&home.join(".codex/config.toml"), "x");
        file(&home.join(".kimi/sessions/s.jsonl"), "x");
        file(&home.join(".kimi/sessions/empty.jsonl"), "");
        file(&home.join(".codebuddy/projects/p/s.jsonl"), "x");
        file(&home.join(".workbuddy/settings.json"), "{}");
        file(&home.join(".local/share/devin/cli/sessions.db"), "x");
        file(
            &home.join(".dsh/sessions/--work--/session-1/session.v4.jsonl.zstd"),
            "x",
        );
        let found = from_files(home, &[]);
        assert_eq!(found["codex"], ["client-storage", "configuration-file"]);
        assert_eq!(found["kimi"], ["client-storage", "local-session-files"]);
        assert_eq!(
            found["codebuddy"],
            ["client-storage", "local-session-files"]
        );
        assert_eq!(found["workbuddy"], ["configuration-file"]);
        assert_eq!(found["deepseek"], ["client-storage", "local-session-files"]);
        assert_eq!(
            found["devin"],
            ["client-storage"],
            "a database is no session file"
        );
        assert!(found["qwen"].is_empty());

        // CodeBuddy's variable naming WorkBuddy's folder is not CodeBuddy's.
        let workbuddy = home.join(".workbuddy").to_string_lossy().into_owned();
        file(&home.join(".workbuddy/projects/p/s.jsonl"), "x");
        let found = from_files(home, &[("CODEBUDDY_CONFIG_DIR", &workbuddy)]);
        assert_eq!(
            found["codebuddy"],
            ["client-storage", "local-session-files"]
        );
    }

    #[test]
    fn the_international_workbuddy_folder_holds_workbuddy_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        file(&home.join(".workbuddy-ai/projects/p/s.jsonl"), "x");
        file(&home.join(".workbuddy-ai/workbuddy.db"), "x");
        let found = from_files(home, &[]);
        assert_eq!(
            found["workbuddy"],
            ["client-storage", "local-session-files"]
        );
        assert_eq!(found["workbuddy-intl"], ["client-storage"]);
        assert!(found["codebuddy"].is_empty());
    }

    #[test]
    fn glm_is_configured_by_keys_or_by_another_clients_route() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        assert!(from_files(home, &[])["glm"].is_empty());
        assert_eq!(
            from_files(home, &[("ZHIPU_API_KEY", "k")])["glm"],
            ["provider-environment"]
        );
        file(
            &home.join(".claude/settings.json"),
            r#"{"env":{"ANTHROPIC_BASE_URL":"https://api.z.ai/api/anthropic","ANTHROPIC_AUTH_TOKEN":"t"}}"#,
        );
        file(
            &home.join(".pi/agent/auth.json"),
            r#"{"zai": {"type": "api_key", "key": "k"}}"#,
        );
        assert_eq!(
            from_files(home, &[])["glm"],
            ["claude-provider-route", "pi-provider-route"]
        );
        file(
            &home.join(".pi/agent/auth.json"),
            r#"{"zai": {"type": "api_key", "key": "!op read"}}"#,
        );
        assert_eq!(
            from_files(home, &[])["glm"],
            ["claude-provider-route"],
            "a key looked up by a command is not there"
        );
    }

    #[test]
    fn deepseek_is_configured_by_a_client_sending_a_key_to_its_api() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        assert!(from_files(home, &[])["deepseek"].is_empty());
        file(
            &home.join(".codex/config.toml"),
            "[model_providers.deepseek]\nbase_url = \"https://api.deepseek.com\"\nenv_key = \"DEEPSEEK_KEY\"\n",
        );
        assert!(
            from_files(home, &[])["deepseek"].is_empty(),
            "the key's variable is not set"
        );
        assert_eq!(
            from_files(home, &[("DEEPSEEK_KEY", "k")])["deepseek"],
            ["codex-provider-route"]
        );
        file(
            &home.join(".claude/settings.json"),
            r#"{"env":{"ANTHROPIC_BASE_URL":"https://api.deepseek.com/anthropic","ANTHROPIC_AUTH_TOKEN":"t"}}"#,
        );
        assert_eq!(from_files(home, &[])["deepseek"], ["claude-provider-route"]);
    }

    #[test]
    fn minimax_is_configured_by_a_client_sending_a_plan_key_to_its_api() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        assert!(from_files(home, &[])["minimax"].is_empty());
        assert_eq!(
            from_files(home, &[("MINIMAX_API_KEY", "sk-cp-k")])["minimax"],
            ["provider-environment"]
        );
        file(
            &home.join(".claude/settings.json"),
            r#"{"env":{"ANTHROPIC_BASE_URL":"https://api.minimax.io/anthropic","ANTHROPIC_AUTH_TOKEN":"sk-cp-k"}}"#,
        );
        file(
            &home.join(".pi/agent/auth.json"),
            r#"{"minimax-cn": {"type": "api_key", "key": "sk-cp-p"}}"#,
        );
        assert_eq!(
            from_files(home, &[])["minimax"],
            ["claude-provider-route", "pi-provider-route"]
        );
        file(
            &home.join(".claude/settings.json"),
            r#"{"env":{"ANTHROPIC_BASE_URL":"https://api.minimax.io/anthropic","ANTHROPIC_AUTH_TOKEN":"sk-api-paygo"}}"#,
        );
        assert_eq!(
            from_files(home, &[])["minimax"],
            ["pi-provider-route"],
            "a pay-as-you-go key reads no plan"
        );
    }

    #[test]
    fn claude_codes_local_settings_in_its_config_dir_route_to_glm() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let config = home.join("claude-work");
        file(
            &config.join("settings.local.json"),
            r#"{"env":{"ANTHROPIC_BASE_URL":"https://open.bigmodel.cn/api/anthropic","ANTHROPIC_API_KEY":"k"}}"#,
        );
        assert!(from_files(home, &[])["glm"].is_empty());
        let config = config.to_string_lossy().into_owned();
        assert_eq!(
            from_files(home, &[("CLAUDE_CONFIG_DIR", &config)])["glm"],
            ["claude-provider-route"]
        );
    }
}

#[test]
fn usage_consent_follows_the_active_hud_data_folder() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let normal = home.join(".agenthud/data");
    let custom = home.join("elsewhere");
    fs::create_dir_all(&normal).unwrap();
    fs::create_dir_all(&custom).unwrap();
    let supported = crate::os::OS == agent_hud_agents::Os::Windows;
    let redirected = HashMap::from([(
        "AGENTHUD_DATA_DIR".into(),
        custom.to_string_lossy().into_owned(),
    )]);
    for id in ["muse", "gemini-web"] {
        let file = format!("{id}-usage.opt-in");
        let found = |env: &HashMap<String, String>| {
            look_for(
                id,
                agent_hud_agents::by_id(id).unwrap().discovery,
                &mut Inventory::new(home, env),
            )
            .configured
        };
        assert!(!found(&HashMap::new()));
        fs::write(normal.join(&file), b"1").unwrap();
        assert_eq!(
            found(&HashMap::new()),
            supported,
            "{id} in default data folder"
        );
        assert!(!found(&redirected));
        fs::write(custom.join(&file), b"0").unwrap();
        assert!(!found(&redirected));
        fs::write(custom.join(&file), b"1").unwrap();
        assert_eq!(found(&redirected), supported);
    }
}
