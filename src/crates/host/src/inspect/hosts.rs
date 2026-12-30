//! Chrome's note of the native messaging host: a small JSON file, in each
//! Chromium browser's folder, that names this app as the host the browser
//! extension may talk to. Registered only while enabled, following the app
//! wherever it runs from. Each host file gives the folders and the browsers:
//!   folders(home)   the browsers' host-manifest folders, where they exist
//!   browsers()      their bundle identifiers, Chrome first, where the host
//!                   can open a page in a named one
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
#[path = "hosts/macos.rs"]
mod host;
#[cfg(target_os = "windows")]
#[path = "hosts/windows.rs"]
mod host;
#[cfg(target_os = "linux")]
#[path = "hosts/linux.rs"]
mod host;

/// The host's name, as the extension asks for it.
pub(crate) const NAME: &str = "app.agenthud.inspect";
/// The extension's id when loaded from its folder, fixed by the public key
/// in its manifest.
const EXTENSION_ID: &str = "iihocfnohlhbepcckimekpoioandkpkl";
/// Its id in the Chrome Web Store, which the store gave it on the first
/// upload (2026-11-18).
const STORE_ID: Option<&str> = Some("eaihfcfnoaafgcggajlbegjnfjinkckk");

/// The extension's page in the Chrome Web Store, once it is there.
pub(crate) fn store_url() -> Option<String> {
    STORE_ID.map(|id| format!("https://chromewebstore.google.com/detail/{id}"))
}

/// Opens the store's page in a browser that can add the extension: the
/// system's browser when it is one of these, else Chrome or another one
/// installed. Safari or Firefox can show the page but not add it.
pub(crate) fn open_store() -> Result<Value, String> {
    let url = store_url().ok_or("The extension is not in the Chrome Web Store yet")?;
    let opened = agent_hud_runtime::open_link_in(&url, &host::browsers())?;
    Ok(json!({ "opened": opened }))
}

pub(super) fn enabled(view: &Value) -> bool {
    view["store"]["global"]["browserIntegration"]
        .as_bool()
        .or_else(|| agent_hud_hud::presentation::global_default("browserIntegration")?.as_bool())
        .unwrap_or(false)
}

fn manifest(executable: &Path) -> Value {
    json!({
        "name": NAME,
        "description": "Agent HUD: sends what the browser extension picks to an agent session",
        "path": executable,
        "type": "stdio",
        "allowed_origins": std::iter::once(EXTENSION_ID)
            .chain(STORE_ID)
            .map(|id| format!("chrome-extension://{id}/"))
            .collect::<Vec<_>>(),
    })
}

/// Installed Chromium browsers' `NativeMessagingHosts` directories.
#[cfg(not(target_os = "windows"))]
pub(crate) fn host_folders(home: &Path) -> Vec<PathBuf> {
    host::folders(home)
}

pub(super) fn apply(allow: bool) {
    let Ok(executable) = allow
        .then(agent_hud_runtime::launched_executable)
        .transpose()
    else {
        return;
    };
    let Ok(home) = agent_hud_runtime::home_directory() else {
        return;
    };
    for folder in host::folders(&home) {
        if let Err(error) = reconcile(&folder, executable.as_deref()) {
            eprintln!("Agent HUD browser integration: {error}");
        }
    }
}

// Older releases registered the host on every launch. Only replace or
// remove files that still match what we generated, including the origins.
fn reconcile(folder: &Path, executable: Option<&Path>) -> std::io::Result<()> {
    use std::{
        fs,
        io::{ErrorKind, Write},
    };
    let file = folder.join(format!("{NAME}.json"));
    match fs::symlink_metadata(&file) {
        Ok(meta) if meta.is_file() => {
            let bytes = fs::read(&file)?;
            let old = serde_json::from_slice::<Value>(&bytes)?;
            let Some(path) = old["path"].as_str().map(Path::new) else {
                return Ok(());
            };
            if serde_json::to_vec_pretty(&manifest(path))? != bytes || Some(path) == executable {
                return Ok(());
            }
            let Some(new_path) = executable else {
                return fs::remove_file(&file);
            };
            let temporary = folder.join(format!(".{NAME}.{}.tmp", uuid::Uuid::new_v4()));
            let bytes = serde_json::to_vec_pretty(&manifest(new_path))?;
            let mut writer = fs::File::create_new(&temporary)?;
            let result = writer
                .write_all(&bytes)
                .and_then(|()| fs::rename(&temporary, &file));
            if result.is_err() {
                let _ = fs::remove_file(temporary);
            }
            return result;
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
        _ => return Ok(()),
    }
    if let Some(path) = executable {
        fs::create_dir_all(folder)?;
        let bytes = serde_json::to_vec_pretty(&manifest(path))?;
        fs::File::create_new(file)?.write_all(&bytes)?;
    }
    Ok(())
}

/// The browser folders under `root` that exist, each with its host-manifest
/// folder inside. Windows names them in the registry instead.
#[allow(dead_code)]
fn existing(root: &Path, browsers: &[&str]) -> Vec<PathBuf> {
    browsers
        .iter()
        .map(|browser| root.join(browser))
        .filter(|folder| folder.is_dir())
        .map(|folder| folder.join("NativeMessagingHosts"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn browser_permission_is_separate_from_clipboard_and_defaults_off() {
        assert!(!enabled(&json!({})));
        assert!(!enabled(
            &json!({"store":{"global":{"clipboardBubble":true}}})
        ));
        assert!(enabled(
            &json!({"store":{"global":{"browserIntegration":true}}})
        ));
    }

    #[test]
    fn browser_registration_follows_the_image_and_only_cleans_our_manifest() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("NativeMessagingHosts");
        let file = folder.join(format!("{NAME}.json"));
        reconcile(&folder, None).unwrap();
        assert!(!folder.exists());
        let old = root.path().join(".mount_tmp/Agent HUD");
        let image = root.path().join("Agent HUD.AppImage");
        reconcile(&folder, Some(&old)).unwrap();
        reconcile(&folder, Some(&image)).unwrap();
        let registered: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(registered["path"], json!(image));
        reconcile(&folder, None).unwrap();
        assert!(!file.exists());
        let mut custom = manifest(&image);
        custom["description"] = json!("Customized");
        let bytes = serde_json::to_vec_pretty(&custom).unwrap();
        fs::write(&file, &bytes).unwrap();
        reconcile(&folder, None).unwrap();
        reconcile(&folder, Some(&old)).unwrap();
        assert_eq!(fs::read(file).unwrap(), bytes);
    }
}
