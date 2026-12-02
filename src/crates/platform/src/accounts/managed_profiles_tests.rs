use super::*;
use std::collections::HashSet;
fn service(dir: &Path) -> AccountService {
    AccountService::with_readers(
        dir.join("user"),
        dir.join("data"),
        HashSet::new(),
        Default::default(),
        &[],
    )
    .unwrap()
}

#[test]
fn new_profiles_are_private_and_imports_are_never_inspected_or_modified() {
    let dir = tempfile::tempdir().unwrap();
    let service = service(&dir.path().join("hud"));
    let home = create_home(&service.context.data_dir, Provider::Claude).unwrap();
    for path in [
        &*home,
        home.parent().unwrap(),
        home.parent().unwrap().parent().unwrap(),
    ] {
        assert!(crate::os::owner_only(path, &fs::metadata(path).unwrap()));
    }
    let imported = dir.path().join("external");
    let params = json!({"provider":"claude", "homes":[home, imported]});
    let status = service.profile_sign_in_status(&params).unwrap();
    assert_eq!(status["profiles"][0]["settingPath"], json!(home));
    assert_eq!(status["profiles"][1]["settingPath"], json!(imported));
    assert!(!imported.exists());
    for method in [
        AccountService::profile_sign_in_start,
        AccountService::profile_sign_in_status,
        AccountService::profile_launch_command,
    ] {
        assert!(method(&service, &json!({"provider":"antigravity"})).is_err());
    }
}

#[test]
fn profiles_only_show_an_unambiguous_reported_label_for_that_canonical_folder() {
    use crate::accounts::{tests::entry, AccountReading};
    let temp = tempfile::tempdir().unwrap();
    let service = service(&temp.path().join("hud"));
    let folder = create_home(&service.context.data_dir, Provider::Codex).unwrap();
    let mut reading = AccountReading::empty("codex");
    let account = json!({"home":folder.canonicalize().unwrap(), "label":"Work", "id":"one"});
    reading.account = Some(account);
    let params = json!({"provider":"codex", "homes":[folder]});
    service
        .shared
        .state
        .lock()
        .unwrap()
        .entries
        .insert("codex", entry(reading, Some("2026-12-01T12:00:00Z"), false));
    assert_eq!(
        service.profile_sign_in_status(&params).unwrap()["profiles"][0]["label"],
        "Work"
    );
    service
        .shared
        .state
        .lock()
        .unwrap()
        .entries
        .get_mut("codex")
        .unwrap()
        .reading
        .additional_accounts
        .push(json!({"home":folder.canonicalize().unwrap(),"id":"two"}));
    assert!(service.profile_sign_in_status(&params).unwrap()["profiles"][0]["label"].is_null());
}

#[test]
fn the_default_profile_command_uses_the_environment_captured_by_the_hud() {
    let temp = tempfile::tempdir().unwrap();
    let mut service = service(&temp.path().join("hud"));
    service
        .context
        .env
        .retain(|key, _| !key.eq_ignore_ascii_case("CLAUDE_CONFIG_DIR"));
    let params = json!({"provider":"claude"});
    let command = service.profile_launch_command(&params).unwrap();
    let clear = if command["shell"] == "powershell" {
        "$env:CLAUDE_CONFIG_DIR = $null"
    } else {
        "unset CLAUDE_CONFIG_DIR"
    };
    assert!(command["command"].as_str().unwrap().contains(clear));
    let home = temp.path().join("HUD-work-profile");
    service.context.env.insert(
        "CLAUDE_CONFIG_DIR".into(),
        home.to_string_lossy().into_owned(),
    );
    let command = service.profile_launch_command(&params).unwrap();
    assert!(command["command"]
        .as_str()
        .unwrap()
        .contains("HUD-work-profile"));
}

fn rejects_redirect(link_directory: fn(&Path, &Path) -> std::io::Result<()>) {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    crate::os::private_directory(&data).unwrap();
    let target = dir.path().join("external");
    crate::os::private_directory(&target).unwrap();
    let link = data.join("account-homes");
    link_directory(&link, &target).unwrap();
    assert!(create_home(&data, Provider::Codex).is_err());
    assert!(fs::read_dir(target).unwrap().next().is_none());
}

#[cfg(unix)]
#[path = "managed_profiles_tests_unix.rs"]
mod unix;
#[cfg(windows)]
#[path = "managed_profiles_tests_windows.rs"]
mod windows;
