use super::*;

#[test]
fn cli_connection_preserves_default_output_and_restores_disabled_settings() {
    let temp = tempfile::tempdir().unwrap();
    let mut runtime = isolated(temp.path());
    assert_eq!(status(&mut runtime)["installable"], false);
    let blocked = temp.path().join("home/no-owner.json");
    assert!(set_paths(&mut runtime, json!([blocked])).is_err());
    assert!(!blocked.exists());
    delegate(&runtime, temp.path());
    assert_eq!(status(&mut runtime)["installable"], true);
    let path = temp.path().join("home/profile with spaces/settings.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for original in [
        json!({"theme":"dark"}),
        json!({"theme":"dark","statusLine":{"command":"never run","enabled":false,"padding":3}}),
    ] {
        fs::write(&path, serde_json::to_vec(&original).unwrap()).unwrap();
        set_paths(&mut runtime, json!([path])).unwrap();
        let installed = read(&path);
        assert_eq!(installed["statusLine"]["stack_with_default"], true);
        assert_eq!(installed["statusLine"]["enabled"], true);
        assert_eq!(
            installed["statusLine"]["padding"],
            original["statusLine"]["padding"]
        );
        assert_eq!(installed["theme"], "dark");
        drop(runtime);
        runtime = isolated(temp.path());
        assert_eq!(
            runtime.core.antigravity_cli_settings(),
            [path.canonicalize().unwrap()]
        );
        delegate(&runtime, temp.path());
        set_paths(&mut runtime, json!([])).unwrap();
        assert_eq!(read(&path), original);
    }
}

#[test]
fn cli_rejects_active_renderers_and_expanding_paths_without_partial_writes() {
    let temp = tempfile::tempdir().unwrap();
    let mut runtime = isolated(temp.path());
    delegate(&runtime, temp.path());
    let first = temp.path().join("home/first.json");
    let renderer = temp.path().join("home/user.json");
    let original = br#"{"statusLine":{"command":"echo keep","padding":2}}"#;
    fs::write(&renderer, original).unwrap();
    for blocked in [
        renderer.clone(),
        temp.path().join("home/%TEMP%.json"),
        temp.path().join("home/a!b.json"),
    ] {
        assert!(set_paths(&mut runtime, json!([first, blocked])).is_err());
        assert!(!first.exists());
        assert_eq!(fs::read(&renderer).unwrap(), original);
        assert!(runtime.core.antigravity_cli_settings().is_empty());
    }
    set_paths(&mut runtime, json!([first])).unwrap();
    let saved = fs::read(&first).unwrap();
    let mut edited = read(&first);
    edited["statusLine"]["command"] = json!("echo changed");
    fs::write(&first, serde_json::to_vec(&edited).unwrap()).unwrap();
    assert!(set_paths(&mut runtime, json!([])).is_err());
    assert_eq!(read(&first), edited);
    fs::write(&first, saved).unwrap();
    set_paths(&mut runtime, json!([])).unwrap();
    assert!(!first.exists());
}
