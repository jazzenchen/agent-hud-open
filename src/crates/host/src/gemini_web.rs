//! Settings → Agents → Gemini Web: one-click installation and removal of
//! Agent HUD's bundled Gemini Web Chrome bridge and unpacked extension.
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::Duration,
};
use tauri::Manager;

const INSTALL_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct GeminiWeb {
    owner: Mutex<()>,
}

fn gemini_web_dir(home: &Path) -> PathBuf {
    std::env::var_os("AGENT_HUD_GEMINI_WEB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".agenthud").join("gemini-web"))
}

fn nvm_node_bins(home: &Path) -> Vec<PathBuf> {
    let root = home.join(".nvm").join("versions").join("node");
    let Ok(entries) = fs::read_dir(&root) else {
        return vec![];
    };
    let mut versions: Vec<(Vec<u64>, String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let bin = entry.path().join("bin");
            if !bin.is_dir() {
                return None;
            }
            let parsed = name
                .trim_start_matches('v')
                .split('.')
                .map(|part| part.parse::<u64>().unwrap_or(0))
                .collect::<Vec<_>>();
            Some((parsed, name, bin))
        })
        .collect();
    versions.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    versions.into_iter().map(|(_, _, bin)| bin).collect()
}

fn node_search_dirs(home: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![
        home.join(".volta/bin"),
        home.join(".asdf/shims"),
        home.join(".mise/shims"),
        home.join(".local/share/mise/shims"),
        home.join(".fnm/current/bin"),
    ];
    dirs.extend(nvm_node_bins(home));
    dirs.extend([
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/bin"),
    ]);
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    dirs
}

fn find_node(home: &Path) -> Option<PathBuf> {
    super::system::cli_candidates(home, "node", node_search_dirs(home))
        .into_iter()
        .find(|path| path.is_file())
}

fn find_installer(app: &tauri::AppHandle) -> Option<PathBuf> {
    if let Ok(resources) = app.path().resource_dir() {
        let bundled = resources.join("gemini-web").join("install.mjs");
        if bundled.is_file() {
            return Some(bundled);
        }
    }
    for base in [std::env::current_exe().ok(), std::env::current_dir().ok()]
        .into_iter()
        .flatten()
    {
        for ancestor in base.ancestors() {
            let candidate = ancestor
                .join("src")
                .join("apps")
                .join("gemini-web")
                .join("install.mjs");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn current_app_executable(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.state::<super::HostOptions>()
        .canonical_executable
        .clone()
        .or_else(|| std::env::current_exe().ok())
}

fn status(app: &tauri::AppHandle, home: &Path) -> Value {
    let dir = gemini_web_dir(home);
    let extension = dir.join("extension");
    let installed =
        dir.join("bridge").join("run").is_file() && extension.join("manifest.json").is_file();
    let installer = find_installer(app);
    json!({
        "installed": installed,
        "bundled": installer.is_some(),
        "nodeFound": find_node(home).is_some(),
        "extensionDir": extension.to_string_lossy(),
        "installerPath": installer.map(|p| p.to_string_lossy().into_owned()),
    })
}

fn run_installer(app: &tauri::AppHandle, home: &Path, extra_args: &[String]) -> Result<(), String> {
    let installer = find_installer(app)
        .ok_or("The bundled Gemini Web installer was not found in this Agent HUD build.")?;
    let node = find_node(home)
        .ok_or("Node.js was not found. Install Node.js first, then click Install again.")?;
    let mut args = vec![installer.to_string_lossy().into_owned()];
    args.extend(extra_args.iter().cloned());
    super::client_cli::run_client(&node, &args, home, INSTALL_TIMEOUT)
}

#[tauri::command]
pub async fn native_gemini_web(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    action: String,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("Gemini Web is set up in Settings".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<GeminiWeb>();
        let _owner = state.owner.lock().unwrap_or_else(PoisonError::into_inner);
        let home = agent_hud_runtime::home_directory()?;
        match action.as_str() {
            "status" => {}
            "install" => {
                let mut args = vec![];
                if let Some(exe) = current_app_executable(&app) {
                    args.push("--app".to_owned());
                    args.push(exe.to_string_lossy().into_owned());
                }
                run_installer(&app, &home, &args)?;
            }
            "uninstall" => {
                run_installer(&app, &home, &["--uninstall".to_owned()])?;
            }
            "open_extension" => {
                let extension = gemini_web_dir(&home).join("extension");
                if !extension.is_dir() {
                    return Err(
                        "Install the bridge first so the extension folder is created.".into(),
                    );
                }
                super::system::open_folder(&extension)?;
            }
            _ => return Err("Unknown Gemini Web action".into()),
        }
        Ok(status(&app, &home))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvm_bins_prefer_highest_semver_version() {
        let temp = tempfile::tempdir().unwrap();
        for version in ["v18.20.1", "v24.14.0", "v20.9.0"] {
            fs::create_dir_all(
                temp.path()
                    .join(".nvm/versions/node")
                    .join(version)
                    .join("bin"),
            )
            .unwrap();
        }
        let bins = nvm_node_bins(temp.path());
        let names: Vec<String> = bins
            .iter()
            .filter_map(|bin| bin.parent()?.file_name()?.to_str().map(str::to_owned))
            .collect();
        assert_eq!(names, vec!["v24.14.0", "v20.9.0", "v18.20.1"]);
    }
}
