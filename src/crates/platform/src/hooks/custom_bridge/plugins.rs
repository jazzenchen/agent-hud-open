//! Managed local Agent plugins discovered from `~/.agent-hud/agents/<name>/agent.json`.
//!
//! Mirrors Hook plugins (`~/.agent-hud/plugins/<name>/plugin.json`):
//! - Discovers manifests automatically without running unenabled plugins.
//! - Validates `id` (`custom-*`), `name`, confined relative `icon` (PNG/WebP <= 64 KiB),
//!   and confined relative or bare-binary `command` (executed directly with no shell).
//! - Spawns enabled plugins with `AGENTHUD_DATA_DIR=<data_dir>`, `current_dir(folder)`,
//!   and null stdio; stops disabled/removed plugins on reconcile and on shutdown.
use super::BridgeHub;
use crate::hooks::custom;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, PoisonError},
};

const MAX_RAW_ICON_BYTES: usize = 48 * 1024;

#[derive(Clone, Debug, Deserialize)]
struct AgentManifest {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    icon: Option<String>,
    command: String,
    #[serde(default)]
    args: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct UserLocalAgentEntry {
    agent_id: String,
    directory: PathBuf,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InspectedDirectory {
    pub directory: String,
    pub name: String,
    pub icon: Option<String>,
    pub command: Option<String>,
    pub manifest_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DiscoveredLocalAgent {
    pub agent_id: String,
    pub name: String,
    pub version: Option<String>,
    pub icon: Option<String>,
    pub folder_name: String,
    pub folder_path: PathBuf,
    pub command_display: String,
    pub executable: PathBuf,
    pub bare_command: bool,
    pub args: Vec<String>,
    pub user_added: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalAgentStatus {
    pub agent_id: String,
    pub name: String,
    pub version: Option<String>,
    pub icon: Option<String>,
    pub folder: String,
    pub directory: String,
    pub command: String,
    pub enabled: bool,
    pub running: bool,
    pub connected: bool,
    pub user_added: bool,
    pub last_error: Option<String>,
}

struct RunningProcess {
    folder_path: PathBuf,
    command_display: String,
    child: Child,
}

#[derive(Default)]
struct ManagerState {
    running: BTreeMap<String, RunningProcess>,
    last_errors: BTreeMap<String, String>,
}

/// Manages discovery and lifecycle of local Agent plugins under `agents_dir`
/// (`~/.agent-hud/agents/`).
pub struct LocalAgentManager {
    agents_dir: PathBuf,
    data_dir: PathBuf,
    state: Mutex<ManagerState>,
}

impl LocalAgentManager {
    pub fn new(agents_dir: PathBuf, data_dir: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            agents_dir,
            data_dir,
            state: Mutex::new(ManagerState::default()),
        })
    }

    /// Default `~/.agent-hud/agents` directory for a given home directory.
    pub fn default_agents_dir(home: &Path) -> PathBuf {
        home.join(".agent-hud").join("agents")
    }

    /// Scans `agents_dir/*/agent.json` AND user-added external directories from
    /// `<data_dir>/local-agents.json`, validating manifests and confining all
    /// relative icon/command paths inside each plugin's canonical folder.
    pub fn discover(&self) -> Vec<DiscoveredLocalAgent> {
        let mut found = discover_in(&self.agents_dir);
        let mut seen_ids: BTreeSet<String> = found.iter().map(|a| a.agent_id.clone()).collect();
        for entry in load_user_entries(&self.data_dir) {
            if !seen_ids.insert(entry.agent_id.clone()) {
                continue;
            }
            let folder_name = entry
                .directory
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("agent")
                .to_owned();
            if let Some(mut agent) = load_manifest_with_overrides(
                &folder_name,
                &entry.directory,
                Some(&entry.agent_id),
                Some(&entry.name),
                entry.icon.as_deref(),
                true,
            ) {
                agent.user_added = true;
                found.push(agent);
            }
        }
        found
    }

    /// Adds an external local Agent directory (persisted in `<data_dir>/local-agents.json`),
    /// auto-generating a unique `custom-<8hex>` ID if needed, registers it in
    /// `custom-agents.json`, and immediately starts the managed process.
    pub fn add_local_agent(
        &self,
        directory: &Path,
        name: Option<&str>,
        icon: Option<&str>,
    ) -> Result<String, String> {
        if !directory.is_dir() {
            return Err("Choose an existing local Agent folder".into());
        }
        let canonical = directory
            .canonicalize()
            .map_err(|e| format!("Agent folder is unavailable: {e}"))?;
        let manifest_path = canonical.join("agent.json");
        if !manifest_path.is_file() {
            return Err("Selected folder does not contain an agent.json manifest".into());
        }
        let bytes = fs::read(&manifest_path)
            .map_err(|e| format!("Failed to read agent.json: {e}"))?;
        let manifest: AgentManifest = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Invalid agent.json: {e}"))?;
        let (_, _) = resolve_command(&canonical, manifest.command.trim())
            .ok_or("Invalid or unsafe command in agent.json")?;
        let manifest_icon = match manifest.icon.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            None => None,
            Some(raw) => Some(
                resolve_icon(&canonical, raw)
                    .ok_or("Invalid or unsafe icon path in agent.json")?,
            ),
        };
        let resolved_icon = match icon.map(str::trim).filter(|s| !s.is_empty()) {
            Some(s) if custom::valid_icon(s) => Some(s.to_owned()),
            Some(_) => {
                return Err(
                    "Invalid agent icon (expected PNG or WebP data URL up to 64 KiB)".into(),
                )
            }
            None => manifest_icon,
        };
        let fallback_name = Path::new(manifest.command.trim())
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .or_else(|| canonical.file_name().and_then(|s| s.to_str()))
            .unwrap_or("Local Agent");
        let resolved_name = name
            .map(str::trim)
            .filter(|s| custom::valid_name(s))
            .or_else(|| {
                manifest
                    .name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| custom::valid_name(s))
            })
            .unwrap_or(fallback_name)
            .to_owned();
        if !custom::valid_name(&resolved_name) {
            return Err("Invalid agent name".into());
        }

        let mut entries = load_user_entries(&self.data_dir);
        let used_ids: BTreeSet<String> = entries
            .iter()
            .map(|e| e.agent_id.clone())
            .chain(discover_in(&self.agents_dir).into_iter().map(|a| a.agent_id))
            .collect();
        let manifest_id = manifest
            .id
            .as_deref()
            .map(str::trim)
            .filter(|id| {
                custom::valid_id(id)
                    && !used_ids.contains(*id)
                    && custom::registered(&self.data_dir, id).is_none()
            })
            .map(str::to_owned);
        let agent_id = manifest_id.unwrap_or_else(|| loop {
            let candidate = format!("custom-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
            if !used_ids.contains(&candidate)
                && custom::registered(&self.data_dir, &candidate).is_none()
            {
                break candidate;
            }
        });

        entries.push(UserLocalAgentEntry {
            agent_id: agent_id.clone(),
            directory: canonical,
            name: resolved_name.clone(),
            icon: resolved_icon.clone(),
        });
        save_user_entries(&self.data_dir, &entries)?;
        custom::register_manual(
            &self.data_dir,
            &agent_id,
            &resolved_name,
            resolved_icon.as_deref(),
        )?;
        self.reconcile();
        Ok(agent_id)
    }

    /// Stops and removes a user-added local Agent from `local-agents.json` and
    /// `custom-agents.json`.
    pub fn remove_local_agent(&self, agent_id: &str) -> Result<(), String> {
        let mut entries = load_user_entries(&self.data_dir);
        entries.retain(|e| e.agent_id != agent_id);
        save_user_entries(&self.data_dir, &entries)?;
        custom::unregister_manual(&self.data_dir, agent_id)?;
        self.reconcile();
        Ok(())
    }

    /// Reconciles managed child processes against `custom-agents.json`:
    /// - Stops processes for plugins that were disabled, removed, or changed.
    /// - Starts processes for plugins that are enabled and not currently running.
    /// - Never spawns unenabled plugins.
    pub fn reconcile(&self) {
        let discovered = self.discover();
        let enabled_map: BTreeMap<String, DiscoveredLocalAgent> = discovered
            .into_iter()
            .filter(|agent| custom::registered(&self.data_dir, &agent.agent_id).is_some())
            .map(|agent| (agent.agent_id.clone(), agent))
            .collect();

        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        reap_exited(&mut state);

        // Stop any process whose plugin is no longer enabled or changed path/command.
        let to_stop: Vec<String> = state
            .running
            .iter()
            .filter(|(id, proc)| {
                enabled_map.get(*id).is_none_or(|agent| {
                    agent.folder_path != proc.folder_path
                        || agent.command_display != proc.command_display
                })
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in to_stop {
            if let Some(mut proc) = state.running.remove(&id) {
                stop_child(&mut proc.child);
            }
            state.last_errors.remove(&id);
        }

        // Start any enabled plugin that is not yet running.
        for (id, agent) in enabled_map {
            if state.running.contains_key(&id) {
                continue;
            }
            match spawn_agent(&agent, &self.data_dir) {
                Ok(child) => {
                    state.last_errors.remove(&id);
                    state.running.insert(
                        id,
                        RunningProcess {
                            folder_path: agent.folder_path,
                            command_display: agent.command_display,
                            child,
                        },
                    );
                }
                Err(error) => {
                    state.last_errors.insert(id, error);
                }
            }
        }
    }

    /// Returns UI-facing status rows for all discovered local Agent plugins.
    pub fn statuses(&self, hub: &BridgeHub) -> Vec<LocalAgentStatus> {
        let discovered = self.discover();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        reap_exited(&mut state);

        discovered
            .into_iter()
            .map(|agent| {
                let enabled = custom::registered(&self.data_dir, &agent.agent_id).is_some();
                let registered_icon = custom::registered_icon(&self.data_dir, &agent.agent_id);
                let running = state.running.contains_key(&agent.agent_id);
                let connected = hub.is_socket_connected(&agent.agent_id);
                let last_error = state.last_errors.get(&agent.agent_id).cloned();
                LocalAgentStatus {
                    agent_id: agent.agent_id,
                    name: agent.name,
                    version: agent.version,
                    icon: registered_icon.or(agent.icon),
                    folder: agent.folder_name,
                    directory: agent.folder_path.to_string_lossy().into_owned(),
                    command: agent.command_display,
                    enabled,
                    running,
                    connected,
                    user_added: agent.user_added,
                    last_error,
                }
            })
            .collect()
    }

    /// Stops and reaps all managed child processes cleanly.
    pub fn stop_all(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        for (_, mut proc) in std::mem::take(&mut state.running) {
            stop_child(&mut proc.child);
        }
    }
}

impl Drop for LocalAgentManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn reap_exited(state: &mut ManagerState) {
    let mut exited = Vec::new();
    for (id, proc) in &mut state.running {
        match proc.child.try_wait() {
            Ok(Some(status)) => {
                exited.push((id.clone(), status.code()));
            }
            Ok(None) => {}
            Err(_) => {
                exited.push((id.clone(), None));
            }
        }
    }
    for (id, code) in exited {
        state.running.remove(&id);
        if let Some(code) = code.filter(|c| *c != 0) {
            state
                .last_errors
                .insert(id, format!("Process exited with code {code}"));
        }
    }
}

fn stop_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn spawn_agent(agent: &DiscoveredLocalAgent, data_dir: &Path) -> Result<Child, String> {
    let program = if agent.bare_command {
        resolve_bare_executable(agent.executable.to_str().unwrap_or_default())
            .unwrap_or_else(|| agent.executable.clone())
    } else {
        agent.executable.clone()
    };
    let mut cmd = Command::new(&program);
    cmd.args(&agent.args)
        .current_dir(&agent.folder_path)
        .env(agent_hud_agents::DATA_DIR_VARIABLE, data_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn()
        .map_err(|e| format!("Failed to start '{}': {e}", program.display()))
}

/// Resolves a bare binary name (e.g. `node`, `bun`, `python3`) so macOS GUI
/// launches with minimal `PATH` still find Homebrew / user-installed runtimes.
fn resolve_bare_executable(name: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    if let Some(found) = crate::client_executable(name) {
        return Some(found);
    }
    #[cfg(unix)]
    {
        for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"] {
            let candidate = Path::new(dir).join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn valid_folder_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn discover_in(root: &Path) -> Vec<DiscoveredLocalAgent> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut seen_ids = BTreeSet::new();
    let mut found = Vec::new();
    let mut names: Vec<(String, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_owned();
            valid_folder_name(&name).then_some((name, e.path()))
        })
        .collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));

    for (folder_name, entry_path) in names {
        let Some(agent) = load_manifest(&folder_name, &entry_path) else {
            continue;
        };
        if seen_ids.insert(agent.agent_id.clone()) {
            found.push(agent);
        }
    }
    found
}

/// Inspects a user-selected directory for an optional `agent.json` manifest
/// to prefill the Settings "Add local Agent" confirmation card.
pub fn inspect_directory(dir: &Path) -> Result<InspectedDirectory, String> {
    if !dir.is_dir() {
        return Err("Choose an existing folder".into());
    }
    let canonical = dir
        .canonicalize()
        .map_err(|e| format!("Folder is unavailable: {e}"))?;
    let basename = canonical
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Local Agent")
        .to_owned();
    let directory = canonical.to_string_lossy().into_owned();
    let manifest_path = canonical.join("agent.json");
    if !manifest_path.is_file() {
        return Ok(InspectedDirectory {
            directory,
            name: basename,
            icon: None,
            command: None,
            manifest_id: None,
        });
    }
    let Ok(bytes) = fs::read(&manifest_path) else {
        return Ok(InspectedDirectory {
            directory,
            name: basename,
            icon: None,
            command: None,
            manifest_id: None,
        });
    };
    let Ok(manifest) = serde_json::from_slice::<AgentManifest>(&bytes) else {
        return Ok(InspectedDirectory {
            directory,
            name: basename,
            icon: None,
            command: None,
            manifest_id: None,
        });
    };
    let name = manifest
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| custom::valid_name(s))
        .map(str::to_owned)
        .unwrap_or(basename);
    let icon = manifest
        .icon
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|raw| resolve_icon(&canonical, raw));
    let command = resolve_command(&canonical, manifest.command.trim()).map(|_| {
        if manifest.args.is_empty() {
            manifest.command.trim().to_owned()
        } else {
            format!("{} {}", manifest.command.trim(), manifest.args.join(" "))
        }
    });
    let manifest_id = manifest
        .id
        .as_deref()
        .map(str::trim)
        .filter(|id| custom::valid_id(id))
        .map(str::to_owned);
    Ok(InspectedDirectory {
        directory,
        name,
        icon,
        command,
        manifest_id,
    })
}

fn user_entries_path(data_dir: &Path) -> PathBuf {
    data_dir.join("local-agents.json")
}

fn load_user_entries(data_dir: &Path) -> Vec<UserLocalAgentEntry> {
    let Ok(bytes) = fs::read(user_entries_path(data_dir)) else {
        return Vec::new();
    };
    serde_json::from_slice::<Vec<UserLocalAgentEntry>>(&bytes)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| custom::valid_id(&e.agent_id) && custom::valid_name(&e.name))
        .collect()
}

fn save_user_entries(data_dir: &Path, entries: &[UserLocalAgentEntry]) -> Result<(), String> {
    crate::delivery::atomic_json(&user_entries_path(data_dir), &entries).map_err(|e| e.to_string())
}

fn load_manifest(folder_name: &str, entry_path: &Path) -> Option<DiscoveredLocalAgent> {
    load_manifest_with_overrides(folder_name, entry_path, None, None, None, false)
}

fn load_manifest_with_overrides(
    folder_name: &str,
    entry_path: &Path,
    override_id: Option<&str>,
    override_name: Option<&str>,
    override_icon: Option<&str>,
    user_added: bool,
) -> Option<DiscoveredLocalAgent> {
    if !entry_path.is_dir() {
        return None;
    }
    let folder = entry_path.canonicalize().ok()?;
    let manifest_path = folder.join("agent.json");
    if !manifest_path.is_file() {
        return None;
    }
    let bytes = fs::read(&manifest_path).ok()?;
    let manifest: AgentManifest = serde_json::from_slice(&bytes).ok()?;
    let agent_id = override_id
        .or(manifest.id.as_deref())
        .map(str::trim)
        .filter(|id| custom::valid_id(id))?
        .to_owned();
    let name = override_name
        .or(manifest.name.as_deref())
        .map(str::trim)
        .filter(|s| custom::valid_name(s))?
        .to_owned();
    let icon = match override_icon.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => custom::valid_icon(s).then(|| s.to_owned()),
        None => match manifest.icon.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            None => None,
            Some(raw) => Some(resolve_icon(&folder, raw)?),
        },
    };
    let (executable, bare_command) = resolve_command(&folder, manifest.command.trim())?;
    let command_display = if manifest.args.is_empty() {
        manifest.command.trim().to_owned()
    } else {
        format!("{} {}", manifest.command.trim(), manifest.args.join(" "))
    };
    let version = manifest
        .version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 40 && !s.chars().any(char::is_control))
        .map(str::to_owned);

    Some(DiscoveredLocalAgent {
        agent_id,
        name,
        version,
        icon,
        folder_name: folder_name.to_owned(),
        folder_path: folder,
        command_display,
        executable,
        bare_command,
        args: manifest.args,
        user_added,
    })
}

fn resolve_icon(folder: &Path, raw: &str) -> Option<String> {
    if custom::valid_icon(raw) {
        return Some(raw.to_owned());
    }
    let rel = Path::new(raw);
    if rel.is_absolute() || raw.contains('\0') {
        return None;
    }
    let canonical = folder.join(rel).canonicalize().ok()?;
    if !canonical.starts_with(folder) || !canonical.is_file() {
        return None;
    }
    let mime = match canonical
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => return None,
    };
    let meta = fs::metadata(&canonical).ok()?;
    if meta.len() == 0 || meta.len() as usize > MAX_RAW_ICON_BYTES {
        return None;
    }
    let bytes = fs::read(&canonical).ok()?;
    if bytes.is_empty() || bytes.len() > MAX_RAW_ICON_BYTES {
        return None;
    }
    let data_url = format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    );
    custom::valid_icon(&data_url).then_some(data_url)
}

fn resolve_command(folder: &Path, raw: &str) -> Option<(PathBuf, bool)> {
    if raw.is_empty() || raw.contains('\0') || raw.chars().any(char::is_control) {
        return None;
    }
    // Bare binary name (e.g. `node`, `bun`, `python3`) with no path separators.
    if !raw.contains('/') && !raw.contains('\\') && raw != "." && raw != ".." {
        return Some((PathBuf::from(raw), true));
    }
    // Otherwise must be a relative path confined inside the plugin folder.
    let rel = Path::new(raw);
    if rel.is_absolute() {
        return None;
    }
    let canonical = folder.join(rel).canonicalize().ok()?;
    if !canonical.starts_with(folder) || !canonical.is_file() {
        return None;
    }
    Some((canonical, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_manifests_and_rejects_traversal_and_invalid_ids() {
        let dir = tempfile::tempdir().unwrap();
        let agents_root = dir.path().join("agents");
        let outside_png = dir.path().join("outside.png");
        fs::write(&outside_png, b"\x89PNG\r\n\x1a\noutside").unwrap();
        let outside_cmd = dir.path().join("outside.sh");
        fs::write(&outside_cmd, b"#!/bin/sh\n").unwrap();

        // 1. Valid manifest with relative icon and bare command
        let good = agents_root.join("pi-agent");
        fs::create_dir_all(good.join("assets")).unwrap();
        fs::write(good.join("assets/icon.png"), b"\x89PNG\r\n\x1a\nok").unwrap();
        fs::write(
            good.join("agent.json"),
            json!({
                "id": "custom-pi-example",
                "name": "Pi Example Agent",
                "version": "0.0.1",
                "icon": "./assets/icon.png",
                "command": "node",
                "args": ["./src/index.mjs"]
            })
            .to_string(),
        )
        .unwrap();

        // 2. Reject icon path traversal (../outside.png)
        let bad_icon = agents_root.join("bad-icon");
        fs::create_dir_all(&bad_icon).unwrap();
        fs::write(
            bad_icon.join("agent.json"),
            json!({
                "id": "custom-bad-icon",
                "name": "Bad Icon",
                "icon": "../../outside.png",
                "command": "node"
            })
            .to_string(),
        )
        .unwrap();

        // 3. Reject command path traversal (../../outside.sh)
        let bad_cmd = agents_root.join("bad-cmd");
        fs::create_dir_all(&bad_cmd).unwrap();
        fs::write(
            bad_cmd.join("agent.json"),
            json!({
                "id": "custom-bad-cmd",
                "name": "Bad Cmd",
                "command": "../../outside.sh"
            })
            .to_string(),
        )
        .unwrap();

        // 4. Reject invalid agent_id (not custom-*)
        let bad_id = agents_root.join("bad-id");
        fs::create_dir_all(&bad_id).unwrap();
        fs::write(
            bad_id.join("agent.json"),
            json!({
                "id": "codex",
                "name": "Spoof",
                "command": "node"
            })
            .to_string(),
        )
        .unwrap();

        let found = discover_in(&agents_root);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].agent_id, "custom-pi-example");
        assert_eq!(found[0].name, "Pi Example Agent");
        assert_eq!(found[0].version.as_deref(), Some("0.0.1"));
        assert!(found[0]
            .icon
            .as_deref()
            .is_some_and(|s| s.starts_with("data:image/png;base64,")));
        assert!(found[0].bare_command);
    }

    #[cfg(unix)]
    #[test]
    fn never_spawns_disabled_plugin_and_spawns_then_stops_enabled_plugin() {
        let dir = tempfile::tempdir().unwrap();
        let agents_root = dir.path().join("agents");
        let data_dir = dir.path().join("data");
        fs::create_dir_all(&data_dir).unwrap();

        let plugin_dir = agents_root.join("sleeper");
        fs::create_dir_all(&plugin_dir).unwrap();
        let marker = plugin_dir.join("started.txt");
        let script = plugin_dir.join("run.sh");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"$AGENTHUD_DATA_DIR\" > \"{}\"\nexec sleep 30\n",
                marker.display()
            ),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::write(
            plugin_dir.join("agent.json"),
            json!({
                "id": "custom-sleeper",
                "name": "Sleeper",
                "version": "1.0.0",
                "command": "./run.sh"
            })
            .to_string(),
        )
        .unwrap();

        let hub = BridgeHub::with_data(data_dir.clone());
        let manager = LocalAgentManager::new(agents_root, data_dir.clone());

        // 1. Disabled by default -> reconcile must NOT spawn it.
        manager.reconcile();
        std::thread::sleep(std::time::Duration::from_millis(80));
        assert!(!marker.exists());
        let rows = manager.statuses(&hub);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].enabled);
        assert!(!rows[0].running);

        // 2. Enable in custom-agents.json -> reconcile spawns it with AGENTHUD_DATA_DIR.
        fs::write(
            data_dir.join("custom-agents.json"),
            json!({"custom-sleeper": "Sleeper"}).to_string(),
        )
        .unwrap();
        manager.reconcile();
        let started = (0..100).any(|_| {
            if marker.is_file() {
                true
            } else {
                std::thread::sleep(std::time::Duration::from_millis(20));
                false
            }
        });
        assert!(started, "expected enabled plugin to spawn");
        assert_eq!(
            fs::read_to_string(&marker).unwrap().trim(),
            data_dir.to_string_lossy()
        );
        let rows = manager.statuses(&hub);
        assert!(rows[0].enabled);
        assert!(rows[0].running);

        // 3. Disable in custom-agents.json -> reconcile stops it cleanly.
        fs::write(data_dir.join("custom-agents.json"), "{}").unwrap();
        manager.reconcile();
        let rows = manager.statuses(&hub);
        assert!(!rows[0].enabled);
        assert!(!rows[0].running);
    }

    #[cfg(unix)]
    #[test]
    fn add_and_remove_external_local_agent_auto_generates_unique_id_and_manages_process() {
        let dir = tempfile::tempdir().unwrap();
        let agents_root = dir.path().join("agents");
        let data_dir = dir.path().join("data");
        fs::create_dir_all(&data_dir).unwrap();

        let ext_dir = dir.path().join("my-custom-agent");
        fs::create_dir_all(&ext_dir).unwrap();
        let script = ext_dir.join("run.sh");
        fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::write(
            ext_dir.join("agent.json"),
            json!({
                "name": "External Pi",
                "command": "./run.sh"
            })
            .to_string(),
        )
        .unwrap();

        let inspected = inspect_directory(&ext_dir).unwrap();
        assert_eq!(inspected.name, "External Pi");
        assert_eq!(inspected.command.as_deref(), Some("./run.sh"));
        assert!(inspected.manifest_id.is_none());

        let hub = BridgeHub::with_data(data_dir.clone());
        let manager = LocalAgentManager::new(agents_root, data_dir.clone());
        let icon = "data:image/png;base64,iVBORw0KGgo=";
        let id = manager
            .add_local_agent(&ext_dir, Some("My Pi"), Some(icon))
            .unwrap();
        assert!(custom::valid_id(&id));
        assert_eq!(custom::registered(&data_dir, &id).as_deref(), Some("My Pi"));
        assert_eq!(custom::registered_icon(&data_dir, &id).as_deref(), Some(icon));

        let rows = manager.statuses(&hub);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].agent_id, id);
        assert!(rows[0].user_added);
        assert!(rows[0].enabled);
        assert!(rows[0].running);
        assert_eq!(rows[0].icon.as_deref(), Some(icon));

        manager.remove_local_agent(&id).unwrap();
        assert!(custom::registered(&data_dir, &id).is_none());
        assert!(manager.statuses(&hub).is_empty());
    }
}
