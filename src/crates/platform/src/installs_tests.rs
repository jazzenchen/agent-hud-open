use super::*;
use std::fs;

/// A command-line file's name on this host.
fn file(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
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
    assert_eq!(
        sources(&look)[..2],
        [(written, Source::Manual), (from_path, Source::Path)]
    );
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
        // The other copies are still found, and the written path is among
        // the places looked at.
        assert_eq!(sources(&look), [(from_path.clone(), Source::Path)]);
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
    if cfg!(windows) {
        assert!(reason.contains(".exe, .cmd or .bat"), "{reason}");
    } else {
        assert!(reason.contains("not marked as a program"), "{reason}");
    }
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
    let launcher = if cfg!(windows) {
        let launcher = on_path(&temp).join("agy.cmd");
        fs::write(
            &launcher,
            "@echo off\r\n\"%~dp0..\\Antigravity.exe\" %*\r\n",
        )
        .unwrap();
        launcher
    } else {
        let launcher = program(&on_path(&temp), "agy");
        fs::write(&launcher, "#!/usr/bin/env bash\nexec electron \"$@\"\n").unwrap();
        launcher
    };
    let look = programs_given(&home, &env, "agy", &Given::default());
    assert!(look.others.contains(&launcher), "{:?}", look.others);
    assert!(!look.paths().contains(&launcher));
    assert!(!look.seen.contains(&launcher) && !look.seen.contains(&on_path(&temp).join("agy")));

    // Written in Settings, it is refused with the reason.
    let given = Given {
        manual: Some(launcher.clone()),
        ..Given::default()
    };
    let look = programs_given(&home, &env, "agy", &given);
    let (kind, reason) = look.problem.as_ref().unwrap();
    assert_eq!(*kind, Problem::OtherProgram);
    assert!(reason.contains("opens the Antigravity IDE"));
    assert!(!look.paths().contains(&launcher));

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

/// agent-hud feedback, 2026-12-04: agy "installed at
/// `AppData\Local\agy\bin\agy.exe`" by an assistant running in a Store app
/// was never found. Windows gives such an app its own copy of AppData.
#[cfg(windows)]
#[test]
fn agy_installed_from_inside_a_packaged_app_is_found() {
    let (_temp, home, env) = fixture();
    let cli = program(
        &home.join("AppData/Local/Packages/OpenAI.Codex_2p2nqsd0c76g0/LocalCache/Local/agy/bin"),
        "agy",
    );
    let look = programs_given(&home, &env, "agy", &Given::default());
    assert!(
        sources(&look).contains(&(cli, Source::Folder)),
        "{:?}",
        look.found
    );
    // And the usual folder is among the places a miss names.
    assert!(look
        .looked
        .contains(&home.join("AppData/Local/agy/bin/agy.exe")));
}

#[test]
fn a_source_is_read_from_the_path() {
    let dirs = [PathBuf::from("/Users/a/.local/bin")];
    let source = |path: &str| source_of(Path::new(path), &dirs);
    assert_eq!(source("/Users/a/.local/bin/claude"), Source::Path);
    assert_eq!(source("/Users/a/.bun/bin/codex"), Source::Folder);
    assert_eq!(source("/opt/homebrew/bin/agy"), Source::Folder);
    assert_eq!(
        source("/Users/a/Library/Application Support/Claude/claude-code/2.1.335/b86f/claude.app/Contents/MacOS/claude"),
        Source::App
    );
    assert_eq!(
        source("/Applications/Codex.app/Contents/Resources/codex"),
        Source::App
    );
    assert_eq!(
        source(r"C:\Users\a\AppData\Local\Programs\OpenCode\resources\opencode-cli.exe"),
        Source::App
    );
    assert_eq!(
        source(
            r"C:\Users\a\AppData\Local\Packages\OpenAI.Codex_x\LocalCache\Local\agy\bin\agy.exe"
        ),
        Source::Folder
    );
    assert_eq!(source("/opt/workbuddy/workbuddy"), Source::App);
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

/// A program is asked its version once, and again only when the file changed.
#[cfg(unix)]
#[test]
fn a_version_is_asked_of_the_program_and_kept() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let tool = temp.path().join("tool");
    let count = temp.path().join("count");
    let script = format!(
        "#!/bin/sh\necho x >> '{}'\necho 'tool 1.2.3'\n",
        count.display()
    );
    fs::write(&tool, script).unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(version(&tool).as_deref(), Some("1.2.3"));
    assert_eq!(version(&tool).as_deref(), Some("1.2.3"));
    assert_eq!(fs::read_to_string(&count).unwrap().lines().count(), 1);
    assert_eq!(version(&temp.path().join("gone")), None);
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

/// A probe, not a check: this computer's own record and its shell's `PATH`,
/// printed. It starts the person's shell once and runs no client.
/// `cargo test -p agent-hud-platform --lib this_computers_record -- --ignored --nocapture`
#[test]
#[ignore = "prints this computer's record"]
fn this_computers_record() {
    let home = os::home_dir().unwrap();
    let env: Environment = std::env::vars().collect();
    refresh();
    println!("shell PATH: {:?}", given("").path);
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
