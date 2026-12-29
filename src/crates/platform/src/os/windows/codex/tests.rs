use super::*;

fn file(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"synthetic executable fixture").unwrap();
}
fn environment(root: &Path) -> Environment {
    Environment::from([
        (
            "LOCALAPPDATA".into(),
            root.join("local").to_string_lossy().into_owned(),
        ),
        (
            "ProgramFiles".into(),
            root.join("programs").to_string_lossy().into_owned(),
        ),
    ])
}
fn runtime(root: &Path, hash: &str, modified: u64) -> PathBuf {
    let folder = root.join("local/OpenAI/Codex/bin").join(hash);
    for name in CACHE_FILES {
        file(&folder.join(name));
    }
    let engine = folder.join("codex.exe");
    fs::File::options()
        .write(true)
        .open(&engine)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(modified))
        .unwrap();
    engine
}

#[test]
fn registered_desktop_engine_precedes_normal_install_and_complete_cached_runtimes() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let application = root.join("WindowsApps/OpenAI.Codex_fixture/app/ChatGPT.exe");
    file(&application);
    let bundled = application.parent().unwrap().join("resources/codex.exe");
    file(&bundled);
    let normal = root.join("local/Programs/Codex/resources/codex.exe");
    file(&normal);
    let old = runtime(root, "0123456789abcdef", 1_700_000_000);
    let new = runtime(root, "fedcba9876543210", 1_700_000_100);
    runtime(root, ".staging-1111111111111111-temp", 1_700_000_300);
    file(&root.join("local/OpenAI/Codex/bin/2222222222222222/codex.exe"));
    let found = locate(root, &environment(root), std::slice::from_ref(&application));
    assert!(found.installed);
    assert_eq!(found.engines, [bundled, normal, new, old]);
    assert_eq!(found.applications, [application]);
}

#[test]
fn the_store_app_is_started_before_a_copy_in_the_usual_folders() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let store = root.join("WindowsApps/OpenAI.Codex_fixture/app/Codex.exe");
    file(&store);
    let usual = root.join("local/Programs/Codex/Codex.exe");
    file(&usual);
    file(&root.join("programs/ChatGPT/resources/codex.exe"));
    let found = locate(root, &environment(root), std::slice::from_ref(&store));
    assert_eq!(found.applications, [store, usual]);
}

#[test]
fn a_registered_app_is_detected_even_when_its_cli_is_unavailable() {
    let root = tempfile::tempdir().unwrap();
    let application = root.path().join("package/app/ChatGPT.exe");
    file(&application);
    let found = locate(root.path(), &environment(root.path()), &[application]);
    assert!(found.installed);
    assert!(found.engines.is_empty());
}

#[test]
fn the_registered_runtime_hash_selects_its_copy_before_newer_unrelated_caches() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let application = root.join("package/app/ChatGPT.exe");
    file(&application);
    let resources = application.parent().unwrap().join("resources");
    for name in CACHE_FILES {
        file(&resources.join(name));
    }
    // Independently computed from the fixture bytes with the official at/ct algorithm.
    assert_eq!(
        runtime_hash(&resources).as_deref(),
        Some("6128ded9feafc5e2")
    );
    let matching = runtime(root, "6128ded9feafc5e2", 1_700_000_000);
    let unrelated = runtime(root, "ffffffffffffffff", 1_700_000_100);
    let found = locate(root, &environment(root), &[application]);
    assert_eq!(
        found.engines,
        [matching, resources.join("codex.exe"), unrelated]
    );
}

#[test]
fn expired_or_removed_registered_apps_are_queried_again() {
    let root = tempfile::tempdir().unwrap();
    let application = root.path().join("package/app/ChatGPT.exe");
    file(&application);
    let now = Instant::now();
    let found = Registered {
        checked: now,
        applications: vec![application.clone()],
    };
    assert!(found.reusable(now + Duration::from_secs(299)));
    assert!(!found.reusable(now + Duration::from_secs(300)));
    fs::remove_file(application).unwrap();
    assert!(!found.reusable(now));
    let absent = Registered {
        checked: now,
        applications: vec![],
    };
    assert!(absent.reusable(now + Duration::from_secs(59)));
    assert!(!absent.reusable(now + Duration::from_secs(60)));
}

#[test]
fn package_version_parsing_matches_only_codex_packages_numerically() {
    assert_eq!(
        parse_codex_package_version("OpenAI.Codex_26.1209.4107.0_x64__2p2nqsd0c76g0"),
        Some([26, 1209, 4107, 0])
    );
    assert_eq!(
        parse_codex_package_version("openai.codex_26.900.1.0_x64__2p2nqsd0c76g0"),
        Some([26, 900, 1, 0])
    );
    assert_eq!(
        parse_codex_package_version("OpenAI.ChatGPT_26.1209.4107.0_x64__2p2nqsd0c76g0"),
        None
    );
    assert_eq!(parse_codex_package_version("OpenAI.Codex_bad_x64"), None);
}

#[test]
fn manifest_packages_resolve_executables_in_descending_version_order() {
    let root = tempfile::tempdir().unwrap();
    let older = root.path().join("OpenAI.Codex_26.900.1.0_x64__abc");
    let newer = root.path().join("OpenAI.Codex_26.1209.4107.0_x64__abc");
    let other = root.path().join("Other.App_99.0.0.0_x64__xyz");

    let old_exe = older.join(r"app\ChatGPT.exe");
    let new_exe = newer.join(r"app\ChatGPT.exe");
    let new_runner = newer.join(r"app\resources\codex-command-runner.exe");
    let other_exe = other.join(r"app\Other.exe");
    for path in [&old_exe, &new_exe, &new_runner, &other_exe] {
        file(path);
    }

    fs::write(
        older.join("AppxManifest.xml"),
        r#"<Package><Applications><Application Id="App" Executable="app/ChatGPT.exe"/></Applications></Package>"#,
    )
    .unwrap();
    fs::write(
        newer.join("AppxManifest.xml"),
        r#"<Package><Applications>
            <Application Id="RunnerFirst" Executable="app/resources/codex-command-runner.exe" />
            <Application Id="App" Executable="app/ChatGPT.exe" />
            <Application Id="Skydive" Executable="app\ChatGPT.exe" />
            <Application Id='Runner' Executable='app\resources\codex-command-runner.exe' />
            <Application Id="Missing" Executable="app/Missing.exe" />
        </Applications></Package>"#,
    )
    .unwrap();
    fs::write(
        other.join("AppxManifest.xml"),
        r#"<Package><Applications><Application Id="App" Executable="app/Other.exe"/></Applications></Package>"#,
    )
    .unwrap();

    let found = applications_from_packages(&[
        ("OpenAI.Codex_26.900.1.0_x64__abc".into(), older),
        ("Other.App_99.0.0.0_x64__xyz".into(), other),
        ("OpenAI.Codex_26.1209.4107.0_x64__abc".into(), newer),
    ]);
    assert_eq!(found, vec![new_exe, old_exe]);
}

#[test]
#[ignore = "Live probe: times HKCU AppModel registry lookup on this Windows machine"]
fn live_registry_codex_lookup_timing() {
    let start = Instant::now();
    let apps = registered_desktops().expect("a readable current-user Store catalog");
    let elapsed = start.elapsed();
    println!(
        "actual Store package lookup: {} desktop executable(s) in {:.3} ms",
        apps.len(),
        elapsed.as_secs_f64() * 1000.0
    );
    let start = Instant::now();
    let official = query_appx();
    println!(
        "actual Store Get-AppxPackage lookup: {:.3} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    assert_eq!(apps.first(), official.first());
    assert!(apps.iter().all(|app| official.contains(app)));
}

#[test]
fn manifest_ignores_comments_extensions_and_non_package_paths() {
    let dir = tempfile::tempdir().unwrap();
    let package = dir.path().join("package");
    let live = package.join("new & live/ChatGPT.exe");
    file(&live);
    file(&package.join("old/Codex.exe"));
    file(&dir.path().join("Codex.exe"));
    fs::write(
        package.join("AppxManifest.xml"),
        r#"<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10">
            <Applications>
                <!-- <Application Id="App" Executable="old/Codex.exe" /> -->
                <Application Id="App" Executable="../Codex.exe" />
                <Application Id="App" Executable='new &amp; live/ChatGPT.exe'>
                    <Extensions><Application Id="App" Executable="old/Codex.exe"/></Extensions>
                </Application>
            </Applications>
        </Package>"#,
    )
    .unwrap();
    assert_eq!(
        applications_from_packages(&[("OpenAI.Codex_26.1218.6710.0_x64__abc".into(), package)]),
        [live],
    );
}

#[test]
fn registry_enumeration_terminates_on_the_first_failure() {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_MORE_DATA};
    for error in [ERROR_ACCESS_DENIED, ERROR_MORE_DATA] {
        let mut calls = 0;
        let names = package_names(|index, name, len| {
            calls += 1;
            assert!(calls <= 2);
            assert_eq!(*len as usize, name.len());
            if index == 0 {
                let sample = wide_nul("OpenAI.Codex_26.1218.6710.0_x64__abc");
                name[..sample.len()].copy_from_slice(&sample);
                *len = sample.len() as u32 - 1;
                return ERROR_SUCCESS;
            }
            error
        });
        assert!(names.is_none());
        assert_eq!(calls, 2);
    }
    assert_eq!(package_names(|_, _, _| ERROR_NO_MORE_ITEMS), Some(vec![]));
}
