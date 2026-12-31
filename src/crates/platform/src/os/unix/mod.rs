//! Shared POSIX process transport. Host-specific command sources live beside
//! each host module; provider identity/flags remain in the account adapter.
use super::{Environment, ProcessInfo};
pub(crate) mod ending;
mod files;
pub(crate) mod folders;
mod pids;
#[cfg(any(test, feature = "fixtures"))]
pub(crate) use files::stand_in_executable;
#[cfg(test)]
pub(crate) use files::stand_in_launcher;
pub(crate) use files::{
    hook_configuration, hook_text, owned_by_user, owner_only, private_append, private_directory,
    private_file, read_stdin, small_file, user_transcript,
};
pub(crate) use pids::pid_runs;
use std::{
    collections::HashMap,
    ffi::OsStr,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

pub(crate) fn environment_value<'a>(env: &'a Environment, key: &str) -> Option<&'a str> {
    env.get(key).map(String::as_str)
}
pub(crate) fn is_shell(path: &Path) -> bool {
    matches!(path.to_str(), Some("/bin/sh" | "/bin/bash" | "/bin/zsh"))
}
pub(crate) fn incompatible_engine(_name: &str, _path: &Path, _env: &Environment) -> bool {
    false
}
/// How an engine starts: its own program with the arguments as given.
pub(crate) fn engine_command<S: AsRef<OsStr>>(
    executable: &Path,
    arguments: &[S],
) -> Result<Command, String> {
    let mut command = Command::new(executable);
    command.args(arguments);
    Ok(command)
}
/// What the person's shell sets now, as a login and interactive shell sets
/// it (`.zprofile` and `.zshrc` alike): its `PATH`'s folders and every other
/// variable. An app started from the Dock has none of it, and one started
/// before an install has the old one. Empty when the shell does not answer
/// within a few seconds.
pub(crate) fn shell_reading() -> super::ShellReading {
    let (shell, _) = login_shell();
    // `env -0` ends each variable with a zero byte, so a value may hold a
    // line break; fish and the POSIX shells read this line alike.
    let script = format!("printf '\\n{ENV_MARK}\\n'; env -0");
    let mut command = Command::new(shell);
    command
        .args(["-ilc", &script])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let Ok(mut child) = command.spawn() else {
        return super::ShellReading::default();
    };
    // Read on a thread: a start-up file may print more than a pipe holds,
    // and something it started may keep the pipe open after the shell ends.
    let (sender, receiver) = std::sync::mpsc::channel();
    if let Some(mut output) = child.stdout.take() {
        std::thread::spawn(move || {
            use std::io::Read;
            let mut printed = Vec::new();
            let _ = (&mut output)
                .take(4 * 1024 * 1024)
                .read_to_end(&mut printed);
            let _ = sender.send(printed);
        });
    }
    let printed = receiver.recv_timeout(std::time::Duration::from_secs(5));
    let _ = child.kill();
    let _ = child.wait();
    printed
        .ok()
        .map(|printed| shell_reading_in(&printed))
        .unwrap_or_default()
}

const ENV_MARK: &str = "__AGENTHUD_ENV__";

/// The person's shell, `$SHELL` or else `/bin/sh`, and whether it is fish,
/// whose scripts are written its own way.
pub(crate) fn login_shell() -> (PathBuf, bool) {
    let shell = std::env::var_os("SHELL")
        .map(PathBuf::from)
        .filter(|shell| shell.is_absolute() && executable(shell))
        .unwrap_or_else(|| PathBuf::from("/bin/sh"));
    let fish = shell.file_name().is_some_and(|name| name == "fish");
    (shell, fish)
}

/// What [`shell_reading`]'s script printed, after whatever the shell's
/// start-up files printed before it. The shell's own bookkeeping (its folder,
/// its depth, the last command) is left out: it is not the person's.
pub(crate) fn shell_reading_in(printed: &[u8]) -> super::ShellReading {
    let mark = format!("\n{ENV_MARK}\n");
    let Some(at) = printed
        .windows(mark.len())
        .rposition(|window| window == mark.as_bytes())
    else {
        return super::ShellReading::default();
    };
    let mut reading = super::ShellReading::default();
    for entry in printed[at + mark.len()..].split(|byte| *byte == 0) {
        let entry = String::from_utf8_lossy(entry);
        let Some((key, value)) = entry.split_once('=') else {
            continue;
        };
        match key {
            "" | "PWD" | "OLDPWD" | "SHLVL" | "_" => {}
            "PATH" => {
                reading.path = std::env::split_paths(value)
                    .filter(|folder| folder.is_absolute())
                    .collect();
            }
            _ => {
                reading.variables.insert(key.to_owned(), value.to_owned());
            }
        }
    }
    reading
}

pub(super) fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}
fn script_command(script: &str, args: &[&OsStr]) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", script, "agenthud-os"])
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    command
}
pub(super) fn spawn_script(script: &str, args: &[&OsStr]) -> Result<(), String> {
    // Starting sh only proves the wrapper exists. Report success only after the
    // actual fixed operation exits successfully within the existing bound.
    inspect(script, args)
        .map(|_| ())
        .map_err(|_| "Could not reveal transcript".into())
}
/// Output may contain a local token. It stays in memory, bounded to 2 MiB,
/// and is never copied into errors or diagnostics.
fn inspect(script: &str, args: &[&OsStr]) -> Result<String, String> {
    let mut child = script_command(script, args)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "Local service process inspection is unavailable.".to_owned())?;
    let output = child.stdout.take().unwrap();
    let (sender, receiver) = mpsc::sync_channel(1);
    const LIMIT: u64 = 2 * 1024 * 1024;
    if std::thread::Builder::new()
        .name("agenthud-os-inspect".into())
        .spawn(move || {
            let mut bytes = Vec::new();
            let result = output.take(LIMIT + 1).read_to_end(&mut bytes);
            let _ = sender.send((result.is_ok(), bytes));
        })
        .is_err()
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Local service process inspection is unavailable.".into());
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    let success = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let (read, bytes) = receiver
        .recv_timeout(Duration::from_millis(100))
        .map_err(|_| "Local service process inspection did not complete.".to_owned())?;
    if !success || !read || bytes.len() as u64 > LIMIT {
        return Err("Local service process inspection did not complete.".into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
pub(super) fn rows(output: &str) -> HashMap<u32, &str> {
    output
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let at = line.find(char::is_whitespace)?;
            Some((line[..at].parse().ok()?, line[at..].trim()))
        })
        .collect()
}
pub(super) fn user_listing(script: &str) -> Result<String, String> {
    let uid = unsafe { libc::getuid() }.to_string();
    inspect(script, &[OsStr::new(&uid)])
}
pub(super) fn processes(
    names_script: &str,
    arguments_script: &str,
) -> Result<Vec<ProcessInfo>, String> {
    let names = user_listing(names_script)?;
    let commands = user_listing(arguments_script)?;
    Ok(joined(&names, &commands))
}
/// The processes in both listings: `names` with each one's parent and
/// executable, `commands` with its command line. `names` holds this user's
/// processes at one moment, so a parent found there is this user's too, and
/// its id was not taken over by a later process.
fn joined(names: &str, commands: &str) -> Vec<ProcessInfo> {
    let names = rows(names)
        .into_iter()
        .filter_map(|(pid, row)| {
            let (parent, executable) = row.split_once(char::is_whitespace)?;
            Some((pid, (parent.parse::<u32>().ok()?, executable.trim_start())))
        })
        .collect::<HashMap<_, _>>();
    rows(commands)
        .into_iter()
        .filter_map(|(pid, command)| {
            let (parent, executable) = names.get(&pid)?;
            Some(ProcessInfo {
                pid,
                executable: executable.to_string(),
                command: command.into(),
                parent_executable: names.get(parent).map(|(_, image)| image.to_string()),
            })
        })
        .collect()
}
pub(super) fn listening_ports(script: &str, pid: u32) -> Result<Vec<u16>, String> {
    let pid = pid.to_string();
    let output = inspect(script, &[OsStr::new(&pid)])?;
    let mut ports = output
        .lines()
        .filter(|line| line.starts_with('n'))
        .filter_map(|line| line.rsplit(':').next()?.parse::<u16>().ok())
        .filter(|port| *port != 0)
        .collect::<Vec<_>>();
    ports.sort_unstable();
    ports.dedup();
    Ok(ports)
}
/// Entries of `directory`, newest name first.
/// The visible entries of `directory`, highest version number first:
/// numbers within names compare by value, so 2.0.10 comes before 2.0.9
/// (agent-hud-native-open ClaudeEngineLocator.newestFirst).
/// Where Kimi Code's installer puts its command line: `bin/kimi` in its
/// folder (`$KIMI_CODE_HOME`, else `~/.kimi-code`), before any `kimi` on
/// `PATH`, which may be the older Kimi CLI.
pub(super) fn kimi_code(home: &Path, env: &Environment) -> PathBuf {
    environment_value(env, "KIMI_CODE_HOME")
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".kimi-code"))
        .join("bin/kimi")
}
pub(super) fn newest(directory: &Path) -> Vec<PathBuf> {
    let mut entries = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| !name.starts_with('.'))
        })
        .collect::<Vec<_>>();
    let name = |path: &PathBuf| {
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_owned()
    };
    entries.sort_by(|a, b| numeric_order(&name(b), &name(a)));
    entries
}

/// Compares two names with their runs of digits read as numbers, as
/// Foundation's `.numeric` comparison does.
pub(super) fn numeric_order(a: &str, b: &str) -> std::cmp::Ordering {
    fn runs(text: &str) -> Vec<(bool, &str)> {
        let mut runs = Vec::new();
        let mut start = 0;
        let bytes = text.as_bytes();
        for index in 1..=bytes.len() {
            if index == bytes.len()
                || bytes[index].is_ascii_digit() != bytes[start].is_ascii_digit()
            {
                runs.push((bytes[start].is_ascii_digit(), &text[start..index]));
                start = index;
            }
        }
        runs
    }
    let (left, right) = (runs(a), runs(b));
    for ((digits_a, run_a), (digits_b, run_b)) in left.iter().zip(&right) {
        let order = if *digits_a && *digits_b {
            let (a, b) = (run_a.trim_start_matches('0'), run_b.trim_start_matches('0'));
            a.len().cmp(&b.len()).then_with(|| a.cmp(b))
        } else {
            run_a.cmp(run_b)
        };
        if order != std::cmp::Ordering::Equal {
            return order;
        }
    }
    left.len().cmp(&right.len())
}

/// Keep native path equality, including non-UTF-8 file names.
pub(crate) fn path_key(path: &Path) -> std::borrow::Cow<'_, Path> {
    std::borrow::Cow::Borrowed(path)
}

#[cfg(test)]
mod process_tests {
    use super::*;

    #[test]
    fn a_process_names_the_image_of_a_parent_in_the_same_listing() {
        let names = "  10     1 /Applications/An App.app/Contents/MacOS/An App\n  20    10 /opt/tool\n  30    99 /bin/zsh\n";
        let commands = "  10 /Applications/An App.app/Contents/MacOS/An App\n  20 tool --flag value\n  30 -zsh\n  40 gone\n";
        let mut found = joined(names, commands);
        found.sort_by_key(|process| process.pid);
        let app = "/Applications/An App.app/Contents/MacOS/An App";
        assert_eq!(
            found
                .iter()
                .map(|process| (
                    process.pid,
                    process.executable.as_str(),
                    process.command.as_str(),
                    process.parent_executable.as_deref(),
                ))
                .collect::<Vec<_>>(),
            [
                (10, app, app, None),
                (20, "/opt/tool", "tool --flag value", Some(app)),
                // Another user's parent is not in the listing.
                (30, "/bin/zsh", "-zsh", None),
            ]
        );
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn versions_sort_by_their_numbers_newest_first() {
        let directory = tempfile::tempdir().unwrap();
        for name in ["2.0.9", "2.0.10", "1.9.99", ".partial", "2.1.0"] {
            std::fs::create_dir(directory.path().join(name)).unwrap();
        }
        let names = newest(directory.path())
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        assert_eq!(names, ["2.1.0", "2.0.10", "2.0.9", "1.9.99"]);
    }

    /// A script is asked its version at each use: its own file says
    /// nothing of the program it runs, so its answer is not kept
    /// (`installs::version`).
    #[test]
    fn a_scripts_version_is_asked_at_each_use() {
        use crate::installs::version;
        use std::{fs, os::unix::fs::PermissionsExt};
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
        assert_eq!(fs::read_to_string(&count).unwrap().lines().count(), 2);
        assert_eq!(version(&temp.path().join("gone")), None);
    }
}

#[cfg(test)]
mod shell_tests {
    use super::*;

    /// What a start-up file printed before the mark is not read; values
    /// may hold line breaks; the shell's own bookkeeping is left out and
    /// `PATH` becomes folders.
    #[test]
    fn the_shells_variables_are_read_after_the_mark() {
        let printed = b"Welcome!\nFOO=wrong\n__AGENTHUD_ENV__\nANTHROPIC_BASE_URL=https://relay.example\0MULTI=a\nb\0PWD=/somewhere\0SHLVL=2\0_=/usr/bin/env\0PATH=/opt/tool/bin:relative:/usr/bin\0EMPTY=\0";
        let reading = shell_reading_in(printed);
        assert_eq!(
            reading.path,
            [PathBuf::from("/opt/tool/bin"), PathBuf::from("/usr/bin")]
        );
        assert_eq!(
            reading
                .variables
                .get("ANTHROPIC_BASE_URL")
                .map(String::as_str),
            Some("https://relay.example")
        );
        assert_eq!(
            reading.variables.get("MULTI").map(String::as_str),
            Some("a\nb")
        );
        assert_eq!(reading.variables.get("EMPTY").map(String::as_str), Some(""));
        for gone in ["FOO", "PWD", "SHLVL", "_", "PATH"] {
            assert!(!reading.variables.contains_key(gone), "{gone}");
        }
        assert_eq!(shell_reading_in(b"no mark here"), Default::default());
    }
}

/// A script that runs `program` with `arguments` in `folder` and removes
/// itself as it starts, readable and runnable only by this user: what a
/// terminal window is opened on (`run_in_terminal`).
pub(super) fn terminal_script(
    program: &Path,
    arguments: &[&str],
    folder: &Path,
    extension: &str,
) -> Result<PathBuf, String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let quote = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
    let mut line = vec![quote(&program.to_string_lossy())];
    line.extend(arguments.iter().map(|argument| quote(argument)));
    let text = format!(
        "#!/bin/sh\nrm -f \"$0\"\ncd {} || exit 1\nexec {}\n",
        quote(&folder.to_string_lossy()),
        line.join(" ")
    );
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("agenthud-{}-{at}{extension}", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(&path)
        .map_err(|_| "The terminal script could not be written".to_owned())?;
    file.write_all(text.as_bytes())
        .map_err(|_| "The terminal script could not be written".to_owned())?;
    Ok(path)
}
