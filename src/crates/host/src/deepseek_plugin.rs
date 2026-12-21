//! Settings → Agents → DeepSeek: Agent HUD's DeepSeek Harness plugin,
//! which shows the questions and approvals Harness sessions wait on in the
//! HUD, lets the app leave words for a running session, and tells the app
//! which session called one of its MCP tools. It is installed and removed
//! only when the user asks there: one row in the patch of every home Harness
//! runs in and the module it loads. At launch, an installed plugin whose module changed with
//! this version of the app is written again under its new version. The
//! module, its row and the folder it shares with the app live in
//! `agent_hud_runtime::deepseek_plugin`. Its host check-ins also say whether
//! Harness loaded the HUD tools, which the check at launch reads (`tools_cut`).
use agent_hud_runtime::deepseek_plugin::{self as plugin, DeepSeekChannel, HudTools, ToolsState};
use agent_hud_runtime::hud_tools::{Client, Places};
use agent_hud_runtime::l10n::tr;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant, SystemTime},
};

/// How long a running Harness host is given to load the HUD tools once they
/// went into its settings, or while it says they are loading. A host checks
/// in every 5 seconds.
const TOOLS_WAIT: Duration = Duration::from_secs(15);
use tauri::Manager;

pub struct DeepSeekPlugin {
    channel: DeepSeekChannel,
    folder: PathBuf,
    owner: Mutex<()>,
}

impl DeepSeekPlugin {
    /// The plugin's channel and module folder, in the app's data folder.
    pub(crate) fn new() -> Result<Self, String> {
        let data = agent_hud_runtime::local_tools_directory()?;
        Ok(Self {
            channel: DeepSeekChannel::new(plugin::channel_directory(&data)),
            folder: plugin::plugin_directory(&data),
            owner: Mutex::new(()),
        })
    }

    pub(crate) fn channel(&self) -> &DeepSeekChannel {
        &self.channel
    }
}

/// Whether Harness is on this machine, whether every home it runs in loads
/// the plugin, and how many sessions run it now.
fn status(channel: &DeepSeekChannel, places: &Places) -> Value {
    json!({
        "found": Client::DeepSeek.present(places),
        "installed": plugin::installed(places),
        "sessions": channel.loaded(SystemTime::now()).len(),
    })
}

/// Writes the module and the row that loads it.
fn install(channel: &DeepSeekChannel, folder: &Path, places: &Places) -> Result<(), String> {
    if !Client::DeepSeek.present(places) {
        return Err(format!("{} is not installed", Client::DeepSeek.name()));
    }
    let file = channel.prepare_plugin(folder)?;
    let set = plugin::set_row(places, Some((&file, channel.directory())));
    plugin::update_other_versions(folder, &file);
    set.map(drop)
}

/// Takes the row out, then forgets every check-in, word and ask, and
/// removes the module.
fn remove(channel: &DeepSeekChannel, folder: &Path, places: &Places) -> Result<(), String> {
    plugin::set_row(places, None)?;
    channel.clear()?;
    plugin::remove_plugin(folder);
    Ok(())
}

/// For the check at launch: the plugin in the Harness host, written where
/// it is missing or of another version. Returns whether it went in now.
pub(crate) fn ensure(app: &tauri::AppHandle) -> Result<bool, String> {
    crate::demo::leaves_clients_alone(app)?;
    let state = app.state::<DeepSeekPlugin>();
    let _owner = state.owner.lock().unwrap_or_else(PoisonError::into_inner);
    let places = Places::current(&agent_hud_runtime::home_directory()?);
    let file = state.folder.join(plugin::file_name());
    if plugin::installed_as(&places, &file, state.channel.directory()) && file.is_file() {
        return Ok(false);
    }
    install(&state.channel, &state.folder, &places).map(|()| true)
}

/// Whether a Harness runs here and none has loaded the plugin: one that
/// keeps its data where Agent HUD does not look, say. A host that loads it
/// checks in within seconds, whether or not a session is open; one that is
/// only starting gets that long.
pub(crate) fn unloaded(app: &tauri::AppHandle) -> bool {
    let channel = &app.state::<DeepSeekPlugin>().channel;
    let silent = || channel.hosts(SystemTime::now()).is_empty();
    if !silent() || !plugin::harness_runs() {
        return false;
    }
    for _ in 0..15 {
        std::thread::sleep(Duration::from_secs(1));
        if !silent() {
            return false;
        }
    }
    plugin::harness_runs()
}

/// Why DeepSeek Harness's sessions have no HUD tools though Harness's
/// settings list them: a running host's plugin says Harness turned its entry
/// off, the entry failed, or its server never connected. With `added`, the
/// tools went into Harness's settings just now, and a running host is given
/// `TOOLS_WAIT` to load them first. None when every host has them, nothing
/// says, or no host runs the plugin.
pub(crate) fn tools_cut(app: &tauri::AppHandle, added: bool) -> Option<String> {
    let channel = &app.state::<DeepSeekPlugin>().channel;
    let reports = || {
        let hosts = channel.hosts(SystemTime::now()).into_iter();
        hosts.filter_map(|host| host.hud_tools).collect::<Vec<_>>()
    };
    let deadline = Instant::now() + TOOLS_WAIT;
    let mut found = reports();
    while !settled(&found, added) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_secs(1));
        found = reports();
    }
    found.iter().find(|tools| tools.cut()).map(cut_note)
}

/// Whether every host's report is final: none still loading the tools, nor,
/// once they were `added`, still without them while Harness reloads.
fn settled(reports: &[HudTools], added: bool) -> bool {
    reports.iter().all(|tools| match tools.state {
        ToolsState::Loading => false,
        ToolsState::Missing => !added,
        _ => true,
    })
}

/// What the check at launch says of a host whose sessions have no HUD tools.
fn cut_note(tools: &HudTools) -> String {
    if let Some(stale) = tools.stale_client() {
        return tr!(
            "DeepSeek Harness turned off Agent HUD's tools: the {{profile}} profile keeps its own dsh-mcp-client {{client}}, which doesn't match DeepSeek Harness {{harness}}. Its sessions take messages but can't reply. Update that profile's dsh-mcp-client to {{harness}}, then restart DeepSeek Harness.",
            profile = stale.profile,
            client = stale.client,
            harness = stale.harness
        );
    }
    match (tools.state, tools.error.as_deref()) {
        (ToolsState::Off, _) => tr!("Agent HUD's tools are turned off in DeepSeek Harness, so its sessions take messages but can't reply. Turn them on again in DeepSeek Harness."),
        (ToolsState::Failed, Some(error)) => tr!(
            "DeepSeek Harness couldn't load Agent HUD's tools: {{error}}. Its sessions take messages but can't reply.",
            error = error.trim_end_matches('.')
        ),
        (ToolsState::Failed, None) => tr!("DeepSeek Harness couldn't load Agent HUD's tools, so its sessions take messages but can't reply. Restart DeepSeek Harness."),
        _ => tr!("DeepSeek Harness loaded Agent HUD's tools, but they never connected, so its sessions take messages but can't reply. Restart DeepSeek Harness."),
    }
}

/// At launch: when the user installed the plugin and this version of the
/// app carries another module, or keeps it elsewhere, writes it again. Never
/// installs a plugin the user has not, and only logs a failure.
pub(crate) fn repair_on_launch(app: &tauri::AppHandle) {
    // The demo leaves the user's Harness alone.
    if super::launch_check::paused("deepseek") || crate::demo::leaves_clients_alone(app).is_err() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<DeepSeekPlugin>();
        let _owner = state.owner.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(home) = agent_hud_runtime::home_directory() else {
            return;
        };
        let places = Places::current(&home);
        if let Err(error) = repair(&state.channel, &state.folder, &places) {
            eprintln!("The DeepSeek Harness plugin could not be brought up to date: {error}");
        }
    });
}

/// Writes the module and its row again when the row loads another version
/// or another folder, or a home Harness runs in lacks it. Returns whether it
/// did.
fn repair(channel: &DeepSeekChannel, folder: &Path, places: &Places) -> Result<bool, String> {
    if !plugin::installed_somewhere(places) {
        return Ok(false);
    }
    let file = folder.join(plugin::file_name());
    if plugin::installed_as(places, &file, channel.directory()) && file.is_file() {
        return Ok(false);
    }
    let file = channel.prepare_plugin(folder)?;
    let changed = plugin::set_row(places, Some((&file, channel.directory())));
    plugin::update_other_versions(folder, &file);
    changed
}

pub(crate) fn act(app: &tauri::AppHandle, action: &str) -> Result<Value, String> {
    if action != "status" {
        crate::demo::leaves_clients_alone(app)?;
    }
    let state = app.state::<DeepSeekPlugin>();
    let _owner = state.owner.lock().unwrap_or_else(PoisonError::into_inner);
    let places = Places::current(&agent_hud_runtime::home_directory()?);
    match action {
        "status" => {}
        "install" => install(&state.channel, &state.folder, &places)?,
        "remove" => remove(&state.channel, &state.folder, &places)?,
        _ => return Err("Unknown plugin action".into()),
    }
    let mut answer = status(&state.channel, &places);
    answer["path"] = json!(state.folder.join(plugin::file_name()));
    answer["present"] = json!(plugin::installed_somewhere(&places));
    Ok(answer)
}
#[tauri::command]
pub async fn native_deepseek_plugin(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    action: String,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("The DeepSeek Harness plugin is set up in Settings".into());
    }
    tauri::async_runtime::spawn_blocking(move || act(&app, &action))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, fs};

    fn report(value: Value) -> HudTools {
        let channel = tempfile::tempdir().unwrap();
        let hosts = channel.path().join("hosts");
        fs::create_dir_all(&hosts).unwrap();
        let record = json!({"at": 1, "channelVersion": 8, "hudTools": value});
        fs::write(hosts.join("7.json"), record.to_string()).unwrap();
        let channel = DeepSeekChannel::new(channel.path().to_owned());
        let host = channel.hosts(SystemTime::now()).pop().unwrap();
        host.hud_tools.unwrap()
    }

    #[test]
    fn the_launch_check_names_the_profiles_stale_client_and_both_versions() {
        let stale = report(
            json!({"state":"off","profile":"desktop","harness":"0.3.0-rc.2",
            "client":{"version":"0.2.2-rc.5","own":true,"peers":["0.2.2-rc.5"]}}),
        );
        assert_eq!(
            cut_note(&stale),
            "DeepSeek Harness turned off Agent HUD's tools: the desktop profile keeps its own dsh-mcp-client 0.2.2-rc.5, which doesn't match DeepSeek Harness 0.3.0-rc.2. Its sessions take messages but can't reply. Update that profile's dsh-mcp-client to 0.3.0-rc.2, then restart DeepSeek Harness."
        );
        let off = report(json!({"state":"off","harness":"0.3.0-rc.2",
            "client":{"version":"0.3.0-rc.2","own":false,"peers":["0.3.0-rc.2"]}}));
        assert!(cut_note(&off).starts_with("Agent HUD's tools are turned off in DeepSeek Harness"));
        let failed = report(json!({"state":"failed","error":"spawn agent-hud ENOENT."}));
        assert_eq!(
            cut_note(&failed),
            "DeepSeek Harness couldn't load Agent HUD's tools: spawn agent-hud ENOENT. Its sessions take messages but can't reply."
        );
        let failed = report(json!({"state":"failed"}));
        assert!(cut_note(&failed).contains("Restart DeepSeek Harness"));
        let never = report(json!({"state":"no-tools"}));
        assert!(cut_note(&never).contains("never connected"));
    }

    #[test]
    fn the_check_waits_for_hosts_still_loading_and_after_an_add_for_hosts_without_them() {
        let state = |state: &str| report(json!({ "state": state }));
        assert!(settled(&[], true));
        assert!(settled(&[state("ready"), state("off")], true));
        assert!(!settled(&[state("ready"), state("loading")], false));
        assert!(settled(&[state("missing")], false));
        assert!(!settled(&[state("missing")], true));
    }

    fn setup() -> (tempfile::TempDir, DeepSeekChannel, PathBuf, Places) {
        let temp = tempfile::tempdir().unwrap();
        let dsh = temp.path().join("dsh");
        let places = Places::new(
            &temp.path().join("home"),
            &HashMap::from([("DSH_HOME".to_owned(), dsh.to_string_lossy().into_owned())]),
        );
        let channel = DeepSeekChannel::new(temp.path().join("data/deepseek-channel"));
        let folder = temp.path().join("data/deepseek-plugin");
        (temp, channel, folder, places)
    }

    #[test]
    fn install_needs_harness_and_status_follows_install_and_remove() {
        let (_temp, channel, folder, places) = setup();
        // Harness's app in /Applications counts too, so only check where it is not.
        if !Client::DeepSeek.present(&places) {
            assert!(install(&channel, &folder, &places)
                .unwrap_err()
                .contains("not installed"));
        }
        fs::create_dir_all(&places.deepseek).unwrap();
        assert_eq!(
            status(&channel, &places),
            json!({"found": true, "installed": false, "sessions": 0})
        );
        install(&channel, &folder, &places).unwrap();
        assert!(folder.join(plugin::file_name()).is_file());
        assert_eq!(status(&channel, &places)["installed"], true);
        assert!(
            !repair(&channel, &folder, &places).unwrap(),
            "already current"
        );
        remove(&channel, &folder, &places).unwrap();
        assert_eq!(status(&channel, &places)["installed"], false);
        assert!(!folder.join(plugin::file_name()).exists());
        assert!(!places.deepseek.join("cordis.patch.yml").exists());
    }

    #[test]
    fn launch_rewrites_only_a_plugin_the_user_installed() {
        let (temp, channel, folder, places) = setup();
        fs::create_dir_all(&places.deepseek).unwrap();
        assert!(!repair(&channel, &folder, &places).unwrap());
        assert!(!folder.exists(), "never installs");
        // Installed by an earlier version of the app, from another folder.
        let old = temp.path().join("old-data/deepseek-plugin");
        let old_channel = DeepSeekChannel::new(temp.path().join("old-data/deepseek-channel"));
        install(&old_channel, &old, &places).unwrap();
        assert!(repair(&channel, &folder, &places).unwrap());
        assert!(plugin::installed_as(
            &places,
            &folder.join(plugin::file_name()),
            channel.directory()
        ));
        // A desktop app with a home of its own, put in since, and a module
        // file an earlier version left, which a row elsewhere may name.
        let beta = places.home.join(".dsh-beta");
        fs::create_dir_all(beta.join("profiles")).unwrap();
        let earlier = folder.join("agent-hud-000000000000.mjs");
        fs::write(&earlier, "old").unwrap();
        assert!(repair(&channel, &folder, &places).unwrap());
        assert!(plugin::installed(&places) && beta.join("cordis.patch.yml").is_file());
        assert_eq!(fs::read_to_string(&earlier).unwrap(), plugin::SCRIPT);
        // A module deleted by hand is written again.
        fs::remove_file(folder.join(plugin::file_name())).unwrap();
        assert!(!repair(&channel, &folder, &places).unwrap());
        assert!(folder.join(plugin::file_name()).is_file());
    }
}
