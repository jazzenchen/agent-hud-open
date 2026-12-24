//! The Chromium browsers' folders in ~/.config.
use std::path::{Path, PathBuf};

pub(super) fn folders(home: &Path) -> Vec<PathBuf> {
    super::existing(
        &home.join(".config"),
        &[
            "google-chrome",
            "google-chrome-beta",
            "chromium",
            "microsoft-edge",
            "BraveSoftware/Brave-Browser",
            "vivaldi",
        ],
    )
}

/// None named here: the store's page opens in the system's browser.
pub(super) fn browsers() -> Vec<&'static str> {
    Vec::new()
}

#[test]
fn browser_host_uses_the_appimage_outside_its_mount() {
    use std::{env, fs, process::Command};
    let exe = env::current_exe().unwrap();
    if let Some(home) = env::var_os("AGENT_HUD_BROWSER_TEST_HOME") {
        let home = PathBuf::from(home);
        assert_eq!(agent_hud_runtime::home_directory().unwrap(), home);
        let browser = home.join(".config/chromium");
        fs::create_dir_all(&browser).unwrap();
        let file = browser.join("NativeMessagingHosts/app.agenthud.inspect.json");
        super::apply(false);
        assert!(!file.exists());
        super::apply(true);
        let value: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(value["path"], serde_json::json!(home.join("App.AppImage")));
        super::apply(false);
        assert!(!file.exists());
        println!("checked browser host");
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let image = home.path().join("App.AppImage");
    fs::write(&image, b"").unwrap();
    let child = Command::new(&exe)
        .args([
            "browser_host_uses_the_appimage_outside_its_mount",
            "--nocapture",
        ])
        .env("AGENT_HUD_BROWSER_TEST_HOME", home.path())
        .env("HOME", home.path())
        .env("APPIMAGE", image)
        .env("APPDIR", exe.parent().unwrap())
        .output()
        .unwrap();
    assert!(
        child.status.success()
            && String::from_utf8_lossy(&child.stdout).contains("checked browser host"),
        "{child:?}"
    );
}
