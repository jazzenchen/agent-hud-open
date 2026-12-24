use super::setup_path;
use crate::HostOptions;
use std::{env, path::PathBuf, process::Command};

/// Run in a child so the AppImage environment is private to this test.
#[test]
fn mcp_setup_uses_the_delegated_image_outside_its_mount() {
    let exe = env::current_exe().unwrap();
    if let Some(image) = env::var_os("AGENT_HUD_TEST_IMAGE") {
        let image = PathBuf::from(image);
        let mut options = HostOptions::default();
        assert!(setup_path(&options).is_err());
        options.canonical_executable = Some(image.clone());
        assert_eq!(setup_path(&options).unwrap(), image);
        options.canonical_executable = Some(exe);
        assert!(setup_path(&options).is_err());
        println!("checked image");
        return;
    }

    let image = tempfile::NamedTempFile::new().unwrap();
    let child = Command::new(&exe)
        .args([
            "mcp_setup_uses_the_delegated_image_outside_its_mount",
            "--nocapture",
        ])
        .env("AGENT_HUD_TEST_IMAGE", image.path())
        .env("APPIMAGE", image.path())
        .env("APPDIR", exe.parent().unwrap())
        .output()
        .unwrap();
    assert!(
        child.status.success() && String::from_utf8_lossy(&child.stdout).contains("checked image"),
        "{child:?}"
    );
}
