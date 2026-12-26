use super::*;
use super::{applications::plist_version, programs::source_of, versions::version_in};
use std::fs;

/// A command-line file's name on this host.
fn file(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// A stand-in program at `dir/name`, never run.
fn program(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let path = dir.join(file(name));
    os::stand_in_executable(&path).unwrap();
    path
}

/// A home and an environment that keep a lookup inside the fixture where
/// the host lets them: `PATH` is one folder, and Windows' per-user folders
/// are under the home.
fn fixture() -> (tempfile::TempDir, PathBuf, Environment) {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let on_path = temp.path().join("on-path");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&on_path).unwrap();
    let text = |path: PathBuf| path.to_string_lossy().into_owned();
    let env = Environment::from([
        ("PATH".into(), text(on_path.clone())),
        ("LOCALAPPDATA".into(), text(home.join("AppData/Local"))),
        ("APPDATA".into(), text(home.join("AppData/Roaming"))),
    ]);
    (temp, home, env)
}

fn on_path(temp: &tempfile::TempDir) -> PathBuf {
    temp.path().join("on-path")
}

fn sources(look: &Programs) -> Vec<(PathBuf, Source)> {
    look.found
        .iter()
        .map(|found| (found.path.clone(), found.source))
        .collect()
}

#[test]
fn a_program_is_found_with_where_it_came_from() {
    let (temp, home, env) = fixture();
    let from_path = program(&on_path(&temp), "zzprobe");
    let from_folder = program(&home.join(".local/bin"), "zzprobe");
    let look = programs_given(&home, &env, "zzprobe", &Given::default());
    let found = sources(&look);
    assert!(
        found.contains(&(from_path.clone(), Source::Path)),
        "{found:?}"
    );
    assert!(found.contains(&(from_folder, Source::Folder)), "{found:?}");
    assert!(look.problem.is_none());
    assert!(look.looked.contains(&from_path));
}

#[test]
fn not_found_says_every_place_that_was_looked_at() {
    let (temp, home, env) = fixture();
    let look = programs_given(&home, &env, "zzprobe-none", &Given::default());
    assert!(look.found.is_empty() && look.seen.is_empty());
    let name = file("zzprobe-none");
    for place in [
        on_path(&temp).join(&name),
        home.join(".local/bin").join(&name),
    ] {
        assert!(
            look.looked.contains(&place),
            "{place:?} in {:?}",
            look.looked
        );
    }
    // Each place once.
    let mut once = look.looked.clone();
    once.dedup();
    assert_eq!(once.len(), look.looked.len());
}

#[test]
fn the_path_written_in_settings_comes_first() {
    let (temp, home, env) = fixture();
    let from_path = program(&on_path(&temp), "zzprobe");
    let written = program(&temp.path().join("elsewhere"), "my-probe");
    let given = Given {
        manual: Some(written.clone()),
        ..Given::default()
    };
    let look = programs_given(&home, &env, "zzprobe", &given);
    // It is the only copy given: the other is said, never taken.
    assert_eq!(sources(&look), [(written, Source::Manual)]);
    assert_eq!(look.elsewhere[0].path, from_path);
    assert_eq!(look.elsewhere[0].source, Source::Path);
    assert!(look.problem.is_none());
}

#[test]
fn a_written_path_that_cannot_be_the_program_says_why() {
    let (temp, home, env) = fixture();
    let from_path = program(&on_path(&temp), "zzprobe");
    let why = |manual: PathBuf| {
        let given = Given {
            manual: Some(manual.clone()),
            ..Given::default()
        };
        let look = programs_given(&home, &env, "zzprobe", &given);
        // Nothing is run in its place: the copy on PATH is only said, and
        // the set path is among the places looked at.
        // Where something is there, it is run all the same.
        let nothing = matches!(
            look.problem.as_ref().unwrap().0,
            Problem::Missing | Problem::Folder | Problem::NotFullPath
        );
        if nothing {
            assert!(look.found.is_empty(), "{:?}", look.found);
        } else {
            assert_eq!(sources(&look), [(manual.clone(), Source::Manual)]);
        }
        assert_eq!(look.elsewhere[0].path, from_path);
        assert_eq!(look.looked[0], manual);
        assert_eq!(look.written, Some(manual));
        look.problem.expect("a reason")
    };
    let gone = why(temp.path().join("gone").join(file("zzprobe")));
    assert!(gone.0 == Problem::Missing && gone.1.ends_with("does not exist."));
    let folder = why(on_path(&temp));
    assert!(folder.0 == Problem::Folder && folder.1.contains("is a folder"));
    let short = why(PathBuf::from("bin/zzprobe"));
    assert!(short.0 == Problem::NotFullPath && short.1.contains("is not a full path"));
    let text = temp.path().join("notes.txt");
    fs::write(&text, "not a program").unwrap();
    let (kind, reason) = why(text);
    assert_eq!(kind, Problem::NotProgram);
    assert!(reason.contains("not a program"), "{reason}");
}

#[test]
fn the_shells_path_is_looked_in_after_the_apps_own() {
    let (temp, home, env) = fixture();
    let installed_since = program(&temp.path().join("installed-since-launch"), "zzprobe");
    assert!(programs_given(&home, &env, "zzprobe", &Given::default())
        .found
        .is_empty());
    let given = Given {
        path: vec![installed_since.parent().unwrap().to_path_buf()],
        ..Given::default()
    };
    let look = programs_given(&home, &env, "zzprobe", &given);
    assert_eq!(sources(&look), [(installed_since, Source::Path)]);
}

#[test]
fn an_editor_extensions_copy_is_a_source_of_its_own_and_comes_last() {
    let (temp, home, env) = fixture();
    let extensions = home.join(".cursor/extensions");
    let older = program(
        &extensions.join("anthropic.claude-code-2.1.9-darwin-arm64/resources/native-binary"),
        "claude",
    );
    let newer = program(
        &extensions.join("anthropic.claude-code-2.1.10-darwin-arm64/resources/native-binary"),
        "claude",
    );
    let from_path = program(&on_path(&temp), "claude");
    let look = programs_given(&home, &env, "claude", &Given::default());
    let found = sources(&look);
    let carried: Vec<_> = found
        .iter()
        .filter(|(_, source)| *source == Source::Extension)
        .map(|(path, _)| path.clone())
        .collect();
    assert_eq!(carried, [newer, older]);
    let first_carried = found
        .iter()
        .position(|(_, source)| *source == Source::Extension)
        .unwrap();
    assert_eq!(first_carried, found.len() - 2);
    assert!(found[..first_carried].contains(&(from_path, Source::Path)));

    let codex = program(
        &home.join(
            ".vscode/extensions/openai.chatgpt-26.1123.101703-darwin-arm64/bin/macos-aarch64",
        ),
        "codex",
    );
    let look = programs_given(&home, &env, "codex", &Given::default());
    assert!(sources(&look).contains(&(codex, Source::Extension)));
}

/// The Antigravity IDE installs a launcher named `agy` that opens the IDE:
/// it is told apart from the command line, wherever it comes in the order.
#[test]
fn the_ides_launcher_named_agy_is_never_the_command_line() {
    let (temp, home, env) = fixture();
    let launcher = os::stand_in_launcher(&on_path(&temp), "agy").unwrap();
    let look = programs_given(&home, &env, "agy", &Given::default());
    assert!(look.others.contains(&launcher), "{:?}", look.others);
    assert!(!look.paths().contains(&launcher));
    assert!(!look.seen.contains(&launcher) && !look.seen.contains(&on_path(&temp).join("agy")));

    // Set in Settings, it is the one used, with a reminder of what it is.
    let given = Given {
        manual: Some(launcher.clone()),
        ..Given::default()
    };
    let look = programs_given(&home, &env, "agy", &given);
    let (kind, reason) = look.problem.as_ref().unwrap();
    assert_eq!(*kind, Problem::OtherProgram);
    assert!(reason.contains("opens the Antigravity IDE"));
    assert_eq!(look.paths(), std::slice::from_ref(&launcher));

    // The command line installed since, in a folder only the shell's PATH
    // names, is taken.
    let cli = program(&temp.path().join("agy-cli"), "agy");
    let given = Given {
        path: vec![cli.parent().unwrap().to_path_buf()],
        ..Given::default()
    };
    let look = programs_given(&home, &env, "agy", &given);
    assert!(sources(&look).contains(&(cli, Source::Path)));
}

/// A source is the step that found the program: a copy the host lists as
/// an app's own, else a folder on PATH, else a known folder. A command line
/// installed under `/opt` or `/usr/lib` is not an app's because of where it
/// is.
#[test]
fn a_source_is_the_step_that_found_the_program() {
    let temp = tempfile::tempdir().unwrap();
    let dirs = [temp.path().join("usr/lib/tool/bin")];
    let carried = [temp.path().join("Probe.app/Contents/Resources/probe")];
    let source = |path: PathBuf| source_of(&path, &dirs, &carried);
    assert_eq!(source(dirs[0].join("probe")), Source::Path);
    assert_eq!(source(temp.path().join("opt/tool/probe")), Source::Folder);
    assert_eq!(source(carried[0].clone()), Source::App);
    // Not an app's by the look of its path.
    let alike = temp.path().join("Other.app/Contents/Resources/probe");
    assert_eq!(source(alike), Source::Folder);
}

/// A program set for agy under another name is not known to be the IDE's
/// launcher, so it is not called that; a script under the name is.
#[test]
fn a_set_agy_is_called_the_launcher_only_when_it_is_one() {
    let (temp, home, env) = fixture();
    let renamed = program(&temp.path().join("tools"), "antigravity-cli-1.5");
    let given = |manual: &Path| Given {
        manual: Some(manual.to_path_buf()),
        ..Given::default()
    };
    let look = programs_given(&home, &env, "agy", &given(&renamed));
    assert!(look.problem.is_none(), "{:?}", look.problem);
    assert_eq!(look.paths(), std::slice::from_ref(&renamed));
    let launcher = os::stand_in_launcher(&on_path(&temp), "agy").unwrap();
    let look = programs_given(&home, &env, "agy", &given(&launcher));
    assert_eq!(look.problem.unwrap().0, Problem::OtherProgram);
}

/// Too old a version and a signed-out client are reminders on a found
/// command line, each from what was handed in: no number and no sign-in
/// state is guessed here.
#[test]
fn an_old_version_and_a_signed_out_client_are_reminded_of() {
    assert!(older("1.5.21", "1.5.22") && older("1.4", "1.5.22"));
    assert!(!older("1.5.22", "1.5.22") && !older("1.5.24", "1.5.22"));
    assert!(!older("1.10.0", "1.9.9") && !older("v1.5.22-beta.1", "1.5.22"));
    assert!(!older("unknown", "1.5.22") && !older("1.5.21", ""));
    let found = |client: &str, version: Option<&str>| Install {
        client: client.into(),
        surface: Surface::Cli,
        found: true,
        path: Some(PathBuf::from("zzold")),
        source: Some(Source::Path),
        version: version.map(str::to_owned),
        looked: Vec::new(),
        problem: None,
        problem_kind: None,
        needs: None,
        written: None,
        elsewhere: None,
        elsewhere_source: None,
        also: Vec::new(),
    };
    let mut install = found("zz-client", Some("1.5.21"));
    reminders::remind(&mut install, "zzold", true);
    assert!(install.problem_kind.is_none());
    need_version("zzold", "1.5.22");
    reminders::remind(&mut install, "zzold", true);
    assert_eq!(install.problem_kind, Some(Problem::OldVersion));
    assert_eq!(install.needs.as_deref(), Some("1.5.22"));
    let mut install = found("zz-client", Some("1.5.24"));
    reminders::remind(&mut install, "zzold", true);
    assert!(install.problem_kind.is_none());
    // No version read is not an old one, and a found program that was not
    // set by hand is not doubted for it.
    let mut install = found("zz-client", None);
    reminders::remind(&mut install, "zzold", true);
    assert!(install.problem_kind.is_none());
    set_signed_out(["zz-client".to_owned()]);
    reminders::remind(&mut install, "zzold", false);
    assert_eq!(install.problem_kind, Some(Problem::SignedOut));
    let mut other = found("zz-other", None);
    reminders::remind(&mut other, "zzold", false);
    assert!(other.problem_kind.is_none());
}

#[test]
fn a_version_is_the_first_word_that_reads_as_one() {
    assert_eq!(
        version_in("2.1.335 (Claude Code)\n").as_deref(),
        Some("2.1.335")
    );
    assert_eq!(
        version_in("\ncodex-cli 0.173.0-alpha.4.1\n").as_deref(),
        Some("0.173.0-alpha.4.1")
    );
    assert_eq!(
        version_in("agy version v1.4.2, build 9").as_deref(),
        Some("1.4.2")
    );
    assert_eq!(version_in("usage: tool [options]"), None);
    assert_eq!(version_in(""), None);
    let plist = "<dict><key>CFBundleShortVersionString</key>\n\t<string>1.2.3</string></dict>";
    assert_eq!(plist_version(plist).as_deref(), Some("1.2.3"));
    assert_eq!(plist_version("bplist00"), None);
}

#[test]
fn the_record_has_a_line_for_each_end_of_each_client() {
    let (_temp, home, env) = fixture();
    let record = record(&home, &env, false);
    let line = |client: &str, surface: Surface| {
        record
            .iter()
            .find(|install| install.client == client && install.surface == surface)
            .unwrap_or_else(|| panic!("no {client} {surface:?}"))
    };
    // A command line and a desktop app are separate clients; an IDE is an
    // end of its own.
    for (client, surface) in [
        ("claude", Surface::Cli),
        ("claude-desktop", Surface::Desktop),
        ("codex", Surface::Cli),
        ("codex-desktop", Surface::Desktop),
        ("antigravity", Surface::Desktop),
        ("antigravity-ide", Surface::Ide),
        ("antigravity-cli", Surface::Cli),
        ("cursor", Surface::Ide),
    ] {
        let install = line(client, surface);
        // Found or not is this computer's own answer; a miss always says
        // where it looked, and a hit where it came from.
        if install.found {
            assert!(install.source.is_some(), "{client}");
        } else {
            assert!(
                install.path.is_none() && !install.looked.is_empty(),
                "{client}"
            );
        }
    }
    let json = serde_json::to_value(line("antigravity-cli", Surface::Cli)).unwrap();
    assert_eq!(json["surface"], "cli");
    assert!(json["looked"].is_array() && json.get("problemKind").is_some());
}

#[test]
fn workbuddys_desktop_launcher_is_not_a_cli_to_probe() {
    let (temp, home, env) = fixture();
    program(&on_path(&temp), "workbuddy");
    let record = record(&home, &env, false);
    let surfaces: Vec<_> = record
        .iter()
        .filter(|install| install.client == "workbuddy")
        .map(|install| install.surface)
        .collect();
    assert_eq!(surfaces, [Surface::Desktop]);
}

/// A probe, not a check: this computer's own record and its shell's `PATH`,
/// printed. It starts the person's shell once and runs no client.
/// `cargo test -p agent-hud-platform --lib this_computers_record -- --ignored --nocapture`
#[test]
#[ignore = "prints this computer's record"]
fn this_computers_record() {
    let home = os::home_dir().unwrap();
    let env: Environment = std::env::vars().collect();
    refresh();
    println!("shell PATH: {:?}", programs::given("").path);
    for install in record(&home, &env, false) {
        println!("{}", serde_json::to_string(&install).unwrap());
    }
}

/// A probe, not a check: whether this computer's agy is found by an app
/// started before agy was installed, whose `PATH` has no folder of agy's
/// and which has not read the shell's `PATH` again. Nothing is run.
/// `cargo test -p agent-hud-platform --lib agy_without_its_path -- --ignored --nocapture`
#[test]
#[ignore = "prints this computer's answer"]
fn agy_without_its_path() {
    let home = os::home_dir().unwrap();
    let mut env: Environment = std::env::vars().collect();
    let key = env
        .keys()
        .find(|key| key.eq_ignore_ascii_case("PATH"))
        .cloned();
    if let Some(key) = key {
        let kept: Vec<PathBuf> = os::path_entries(&env)
            .into_iter()
            .filter(|folder| !folder.to_string_lossy().to_lowercase().contains("agy"))
            .collect();
        println!("PATH without agy: {} folders", kept.len());
        env.insert(key, os::joined_path(kept));
    }
    let look = programs_given(&home, &env, "agy", &Given::default());
    println!("found: {:?}", look.found);
    println!("others: {:?}", look.others);
}

/// An application's place set in Settings is the only one taken: found
/// when something is there, and what the lookup finds itself is only said.
#[test]
fn an_applications_set_place_is_the_only_one_taken() {
    let (temp, home, env) = fixture();
    let here = temp.path().join("Tools").join("Probe.app");
    fs::create_dir_all(&here).unwrap();
    let look = application_given(&home, &env, &["No Such Probe"], &[], Some(&here));
    assert!(look.found && look.problem.is_none());
    assert_eq!(look.path.as_deref(), Some(here.as_path()));
    assert_eq!(look.looked[0], here);

    let gone = temp.path().join("Gone.app");
    let look = application_given(&home, &env, &["No Such Probe"], &[], Some(&gone));
    assert!(!look.found);
    assert_eq!(look.problem.unwrap().0, Problem::Missing);
    assert_eq!(look.written.as_deref(), Some(gone.as_path()));
    assert!(look.elsewhere.is_none());
}

/// Codex's queue declares the version it needs on Codex's command line
/// (`agents::codex::brand::QUEUE_FROM`): the person's own Codex older than
/// that is told so, naming the version; one as new is not.
#[test]
fn a_codex_older_than_its_queue_needs_is_reminded_of_the_version() {
    let oldest = agent_hud_agents::codex::brand::QUEUE_FROM;
    assert_eq!(oldest, "0.149.0");
    crate::brand::declare_versions();
    let found = |version: &str| Install {
        client: "codex".into(),
        surface: Surface::Cli,
        found: true,
        path: Some(PathBuf::from("codex")),
        source: Some(Source::Path),
        version: Some(version.into()),
        looked: Vec::new(),
        problem: None,
        problem_kind: None,
        needs: None,
        written: None,
        elsewhere: None,
        elsewhere_source: None,
        also: Vec::new(),
    };
    let mut old = found("0.148.0");
    reminders::remind(&mut old, "codex", true);
    assert_eq!(old.problem_kind, Some(Problem::OldVersion));
    assert_eq!(old.needs.as_deref(), Some(oldest));
    assert!(old.problem.unwrap().contains(oldest));
    let mut new = found(oldest);
    reminders::remind(&mut new, "codex", true);
    assert!(new.problem_kind.is_none());
}

fn cache_test_guard() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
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
    let look1 = programs(&home, &env, "zzcache-move");
    assert_eq!(look1.paths(), [first.clone()]);

    let before = program_cache::lookup_count();
    let look2 = programs(&home, &env, "zzcache-move");
    assert_eq!(look2.paths(), [first.clone()]);
    assert_eq!(program_cache::lookup_count(), before);

    // Simulate an update moving the binary to another searched folder.
    fs::remove_file(&first).unwrap();
    let moved = program(&home.join(".local/bin"), "zzcache-move");
    let look3 = programs(&home, &env, "zzcache-move");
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
    let initial = programs(&home, &env, "opencode");
    assert_eq!(initial.found[0].path, auto);

    set_program_paths(&serde_json::json!({
        "opencode": manual.to_string_lossy()
    }));
    let overridden = programs(&home, &env, "opencode");
    assert_eq!(sources(&overridden), [(manual, Source::Manual)]);

    set_program_paths(&serde_json::json!({}));
    let restored = programs(&home, &env, "opencode");
    assert_eq!(restored.found[0].path, auto);
}

/// Calling `refresh()` immediately clears cached program lookups so "Check
/// again" re-reads disk state.
#[test]
fn refresh_invalidates_cached_program_lookups() {
    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    let bin = program(&on_path(&temp), "zzcache-refresh");
    assert_eq!(programs(&home, &env, "zzcache-refresh").paths(), [bin]);

    let before = program_cache::lookup_count();
    let _ = programs(&home, &env, "zzcache-refresh");
    assert_eq!(program_cache::lookup_count(), before);

    refresh();
    let _ = programs(&home, &env, "zzcache-refresh");
    assert_eq!(program_cache::lookup_count(), before + 1);
}

/// When a program is missing on the first lookup and installed afterward,
/// the next lookup finds it immediately without waiting for TTL expiry.
#[test]
fn program_installed_after_initial_miss_is_found_immediately() {
    let _guard = cache_test_guard();
    let (temp, home, env) = fixture();
    assert!(programs(&home, &env, "zzcache-install-path").found.is_empty());
    let installed_on_path = program(&on_path(&temp), "zzcache-install-path");
    assert_eq!(
        programs(&home, &env, "zzcache-install-path").paths(),
        [installed_on_path]
    );

    assert!(programs(&home, &env, "zzcache-install-newdir").found.is_empty());
    let installed_in_new_dir = program(&home.join(".local/bin"), "zzcache-install-newdir");
    assert_eq!(
        programs(&home, &env, "zzcache-install-newdir").paths(),
        [installed_in_new_dir]
    );
}
