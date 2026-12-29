use super::*;

fn inventory_programs(home: &Path, env: &Environment, name: &str) -> Programs {
    Inventory::new(home, env).programs(name)
}

/// Put a fixture outside the coarse timestamp window without sleeping.
fn settle(dir: &Path) {
    use std::{os::windows::fs::OpenOptionsExt, time::SystemTime};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_ATTRIBUTES,
    };
    fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(dir)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH)
        .unwrap();
}

fn cache_test_guard() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
fn a_passive_inventory_checks_a_shared_path_once_per_pass() {
    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    let dir = on_path(&temp);
    settle(&dir);
    // Discovery scans many different CLIs that search this same directory.
    let inventory = || {
        let _ = record(&home, &env, false);
    };
    inventory();
    for _ in 0..2 {
        assert_eq!(program_cache::count_directory_checks(&dir, inventory), 1);
    }
    let installed = program(&dir, "opencode");
    assert!(record(&home, &env, false)
        .iter()
        .any(|item| item.path.as_deref() == Some(installed.as_path())));
}

struct ResetManualPaths;

impl Drop for ResetManualPaths {
    fn drop(&mut self) {
        set_program_paths(&serde_json::json!({}));
    }
}

/// #231: a cached program hit skips rescanning while the file stays in place,
/// but removing or moving it triggers immediate rediscovery on that lookup.
#[test]
fn cached_program_removed_or_moved_is_rediscovered_immediately() {
    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    let first = program(&on_path(&temp), "zzcache-move");
    settle(&on_path(&temp));
    let look1 = inventory_programs(&home, &env, "zzcache-move");
    assert_eq!(look1.paths().as_slice(), std::slice::from_ref(&first));

    let before = program_cache::lookup_count();
    let look2 = inventory_programs(&home, &env, "zzcache-move");
    assert_eq!(look2.paths().as_slice(), std::slice::from_ref(&first));
    assert_eq!(program_cache::lookup_count(), before);

    // Simulate an update moving the binary to another searched folder.
    fs::remove_file(&first).unwrap();
    let moved = program(&home.join(".local/bin"), "zzcache-move");
    let look3 = inventory_programs(&home, &env, "zzcache-move");
    assert_eq!(look3.paths(), [moved]);
    assert_eq!(program_cache::lookup_count(), before + 1);
}

/// Updating or clearing manual `programPaths` immediately invalidates cached
/// program lookups.
#[test]
fn manual_program_path_change_invalidates_cached_lookup() {
    let _guard = cache_test_guard();
    let _reset = ResetManualPaths;
    let (temp, home, env) = fixture();
    let auto = program(&on_path(&temp), "opencode");
    let manual = program(&temp.path().join("custom"), "my-opencode");

    set_program_paths(&serde_json::json!({}));
    let initial = inventory_programs(&home, &env, "opencode");
    assert_eq!(initial.found[0].path, auto);

    set_program_paths(&serde_json::json!({
        "opencode": manual.to_string_lossy()
    }));
    let overridden = inventory_programs(&home, &env, "opencode");
    assert_eq!(sources(&overridden), [(manual, Source::Manual)]);

    set_program_paths(&serde_json::json!({}));
    let restored = inventory_programs(&home, &env, "opencode");
    assert_eq!(restored.found[0].path, auto);
}

/// Calling `refresh()` immediately clears cached program lookups so "Check
/// again" re-reads disk state.
#[test]
fn refresh_invalidates_cached_program_lookups() {
    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    let bin = program(&on_path(&temp), "zzcache-refresh");
    settle(&on_path(&temp));
    assert_eq!(
        inventory_programs(&home, &env, "zzcache-refresh").paths(),
        [bin]
    );

    let before = program_cache::lookup_count();
    let _ = inventory_programs(&home, &env, "zzcache-refresh");
    assert_eq!(program_cache::lookup_count(), before);

    refresh();
    let _ = inventory_programs(&home, &env, "zzcache-refresh");
    assert_eq!(program_cache::lookup_count(), before + 1);
}

/// When a program is missing on the first lookup and installed afterward,
/// the next lookup finds it immediately without waiting for TTL expiry.
#[test]
fn program_installed_after_initial_miss_is_found_immediately() {
    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    assert!(inventory_programs(&home, &env, "zzcache-install-path")
        .found
        .is_empty());
    let installed_on_path = program(&on_path(&temp), "zzcache-install-path");
    assert_eq!(
        inventory_programs(&home, &env, "zzcache-install-path").paths(),
        [installed_on_path]
    );

    assert!(inventory_programs(&home, &env, "zzcache-install-newdir")
        .found
        .is_empty());
    let installed_in_new_dir = program(&home.join(".local/bin"), "zzcache-install-newdir");
    assert_eq!(
        inventory_programs(&home, &env, "zzcache-install-newdir").paths(),
        [installed_in_new_dir]
    );
}

#[test]
fn unchanged_miss_is_reused_until_the_directory_changes() {
    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    let dir = on_path(&temp);
    fs::remove_dir(&dir).unwrap();
    assert!(inventory_programs(&home, &env, "zzcache-stable")
        .found
        .is_empty());
    let before = program_cache::lookup_count();
    assert!(inventory_programs(&home, &env, "zzcache-stable")
        .found
        .is_empty());
    assert_eq!(program_cache::lookup_count(), before);
    let installed = program(&dir, "zzcache-stable");
    assert_eq!(
        inventory_programs(&home, &env, "zzcache-stable").paths(),
        [installed]
    );
}

#[test]
fn codex_finds_a_new_desktop_runtime_on_the_first_lookup_after_publish() {
    use std::{
        os::windows::fs::OpenOptionsExt,
        time::{Duration, SystemTime},
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_ATTRIBUTES,
    };

    let _guard = cache_test_guard();
    let (_temp, home, env) = fixture();
    let root = home.join("AppData/Local/OpenAI/Codex/bin");
    let old = root.join("0123456789abcdef");
    let staging = root.join(".staging-fedcba9876543210-fixture");
    let new = root.join("fedcba9876543210");
    for (dir, modified) in [(&old, 1_700_000_000), (&staging, 1_700_000_100)] {
        fs::create_dir_all(dir).unwrap();
        for filename in [
            "codex.exe",
            "codex-code-mode-host.exe",
            "codex-windows-sandbox-setup.exe",
            "codex-command-runner.exe",
        ] {
            os::stand_in_executable(&dir.join(filename)).unwrap();
        }
        fs::File::options()
            .write(true)
            .open(dir.join("codex.exe"))
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(modified))
            .unwrap();
    }
    fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(&root)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_200))
        .unwrap();
    let previous_mtime = fs::metadata(&root).unwrap().modified().unwrap();

    let runtime_paths = || {
        inventory_programs(&home, &env, "codex")
            .paths()
            .into_iter()
            .filter(|path| path.starts_with(&root))
            .collect::<Vec<_>>()
    };
    let old_engine = old.join("codex.exe");
    assert_eq!(runtime_paths(), std::slice::from_ref(&old_engine));
    assert_eq!(runtime_paths(), std::slice::from_ref(&old_engine));

    // Codex publishes the staged runtime by renaming it while the old hash
    // directory can still exist. The warm old engine remains runnable.
    fs::rename(staging, &new).unwrap();
    assert!(old_engine.is_file());
    assert_ne!(
        fs::metadata(&root).unwrap().modified().unwrap(),
        previous_mtime
    );
    assert_eq!(runtime_paths(), [new.join("codex.exe"), old_engine]);
}

#[test]
fn codex_prefers_a_new_desktop_binary_while_the_path_cli_remains() {
    use std::{os::windows::fs::OpenOptionsExt, time::SystemTime};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_ATTRIBUTES,
    };

    let _guard = cache_test_guard();
    let (temp, home, mut env) = fixture();
    env.insert(
        "ProgramFiles".into(),
        temp.path()
            .join("ProgramFiles")
            .to_string_lossy()
            .into_owned(),
    );
    let standalone = program(&on_path(&temp), "codex");
    let local_app = home.join("AppData/Local");
    let runtime = local_app.join("OpenAI/Codex/bin");
    fs::create_dir_all(&runtime).unwrap();
    fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(&runtime)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH)
        .unwrap();
    let runtime_modified = fs::metadata(&runtime).unwrap().modified().unwrap();
    let fixture_sources = || {
        sources(&inventory_programs(&home, &env, "codex"))
            .into_iter()
            .filter(|(path, _)| path.starts_with(temp.path()))
            .collect::<Vec<_>>()
    };
    let old = [(standalone.clone(), Source::Path)];
    assert_eq!(fixture_sources(), old);
    assert_eq!(fixture_sources(), old);

    let desktop = program(&local_app.join("Programs/Codex/resources"), "codex");
    assert!(standalone.is_file());
    assert_eq!(
        fs::metadata(&runtime).unwrap().modified().unwrap(),
        runtime_modified
    );
    let expected = [(desktop, Source::App), (standalone, Source::Path)];
    assert_eq!(fixture_sources(), expected);

    assert_eq!(fixture_sources(), expected);
}

#[test]
fn agy_replaced_at_the_same_path_is_reclassified_in_both_directions() {
    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    let dir = on_path(&temp);
    let shim = dir.join("agy.cmd");
    let target = program(&dir.join("runtime"), "agy");
    let fallback = program(&home.join(".npm-global/bin"), "agy");
    let cli_shim = "@echo off\r\n\"%~dp0runtime\\agy.exe\" %*\r\n";
    fs::write(&shim, cli_shim).unwrap();

    // A previous refresh can populate the shell PATH from this computer.
    let fixture_paths = |look: &Programs| {
        look.paths()
            .into_iter()
            .filter(|path| path.starts_with(temp.path()))
            .collect::<Vec<_>>()
    };
    let cli_paths = [target.clone(), fallback.clone()];
    assert_eq!(
        fixture_paths(&inventory_programs(&home, &env, "agy")),
        cli_paths
    );
    assert_eq!(
        fixture_paths(&inventory_programs(&home, &env, "agy")),
        cli_paths
    );

    let ide = program(temp.path(), "Antigravity");
    assert_eq!(os::stand_in_launcher(&dir, "agy").unwrap(), shim);
    assert!(target.is_file());
    let look = inventory_programs(&home, &env, "agy");
    assert_eq!(fixture_paths(&look), std::slice::from_ref(&fallback));
    assert!(look.others.contains(&shim));
    assert!(look.others.contains(&ide));

    assert!(inventory_programs(&home, &env, "agy")
        .others
        .contains(&shim));

    fs::write(&shim, cli_shim).unwrap();
    let look = inventory_programs(&home, &env, "agy");
    assert_eq!(fixture_paths(&look), cli_paths);
    assert!(!look.others.contains(&ide));
}

#[test]
fn an_in_flight_program_lookup_cannot_overwrite_a_refreshed_result() {
    use std::{sync::mpsc, thread};

    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    let name = "zzcache-concurrent-refresh";
    let old = program(&on_path(&temp), name);
    let new = program(&home.join(".local/bin"), name);
    let found = |path: &Path| Programs {
        found: vec![Program {
            path: path.to_path_buf(),
            source: Source::Folder,
        }],
        ..Programs::default()
    };

    thread::scope(|scope| {
        let (scanned, after_scan) = mpsc::channel();
        let (resume, after_refresh) = mpsc::channel();
        let old_lookup = scope.spawn({
            let (home, env, old) = (&home, &env, &old);
            move || {
                program_cache::before_publish(move || {
                    scanned.send(()).unwrap();
                    after_refresh.recv().unwrap();
                });
                program_cache::get_or_lookup(&mut Default::default(), home, env, name, || {
                    found(old)
                })
            }
        });
        after_scan.recv().unwrap();
        refresh();
        let current =
            program_cache::get_or_lookup(&mut Default::default(), &home, &env, name, || {
                found(&new)
            });
        resume.send(()).unwrap();

        assert_eq!(
            old_lookup.join().unwrap().paths(),
            std::slice::from_ref(&old)
        );
        assert_eq!(current.paths(), std::slice::from_ref(&new));
        let reused =
            program_cache::get_or_lookup(&mut Default::default(), &home, &env, name, || {
                panic!("the pre-refresh lookup displaced the cached result")
            });
        assert_eq!(reused.paths(), [new]);
    });
}

/// A still runnable lower priority copy is not evidence that it is still first.
#[test]
fn a_higher_priority_copy_wins_on_the_first_lookup_while_the_old_one_stays() {
    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    let name = "zzcache-prepend";
    let last = program(&on_path(&temp), name);
    settle(&on_path(&temp));
    assert_eq!(
        inventory_programs(&home, &env, name).paths().as_slice(),
        std::slice::from_ref(&last)
    );
    let scans = program_cache::lookup_count();
    assert_eq!(inventory_programs(&home, &env, name).found.len(), 1);
    assert_eq!(scans, program_cache::lookup_count());
    let first = program(&home.join(".local/bin"), name);
    assert_eq!(inventory_programs(&home, &env, name).paths(), [first, last]);
}

#[test]
fn a_new_workbuddy_install_wins_while_the_machine_copy_still_exists() {
    let _guard = cache_test_guard();
    let (temp, home, mut env) = fixture();
    let machine = temp.path().join("programs");
    env.insert(
        "ProgramFiles".into(),
        machine.to_string_lossy().into_owned(),
    );
    let last = program(&machine.join("WorkBuddy"), "WorkBuddy");
    settle(&machine.join("WorkBuddy"));
    settle(&on_path(&temp));
    let paths = || {
        inventory_programs(&home, &env, "workbuddy-app")
            .paths()
            .into_iter()
            .filter(|file| file.starts_with(temp.path()))
            .collect::<Vec<_>>()
    };
    assert_eq!(paths().as_slice(), std::slice::from_ref(&last));
    let scans = program_cache::lookup_count();
    assert_eq!(paths().len(), 1);
    assert_eq!(scans, program_cache::lookup_count());
    let first = program(&home.join("AppData/Local/Programs/WorkBuddy"), "WorkBuddy");
    assert_eq!(paths(), [first, last]);
}

#[test]
fn a_launch_does_not_take_the_previous_inventory_as_authority() {
    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    let name = "zzcache-launch";
    let old = program(&on_path(&temp), name);
    let dir = home.join(".local/bin");
    fs::create_dir_all(&dir).unwrap();
    settle(&on_path(&temp));
    settle(&dir);
    assert_eq!(inventory_programs(&home, &env, name).found[0].path, old);
    let new = program(&dir, name);
    // A filesystem may report the same directory time after an update.
    settle(&dir);
    assert_eq!(programs(&home, &env, name).paths(), [new, old]);
}
