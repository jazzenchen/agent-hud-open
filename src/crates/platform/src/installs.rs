//! The one answer to "is this client installed, and where": an install
//! record for each end of each client (its desktop app, its IDE, its command
//! line), with the path found, where that path came from, and, when nothing
//! was found, every place that was looked at.
//!
//! Everything that asks reads it here: Settings' "Detected" (`discovery`),
//! the program a start, a quota read or a route runs (`os::find_engines`),
//! and the host's Claude Code plugin and HUD tools setup
//! (`client_program`). Each host's own list of places stays in `os`
//! (`engine_candidates`, `executable_dirs`, `application_installed`); this
//! module adds the path the person wrote in Settings, the copies editors'
//! extensions carry, and the `PATH` the person's shell has now.
//!
//! A lookup only reads the disk, so it is made at each use and never goes
//! stale. Two things are kept: the shell's `PATH`, read again by
//! [`refresh`] (at launch, on "Check again", when the setting changes), and
//! a program's version, kept while the file stays the same.
use crate::os::{self, Environment};
use agent_hud_agents::{split, Discovery};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{PoisonError, RwLock},
    time::{Duration, Instant, SystemTime},
};

/// Which end of a client an install is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    Desktop,
    Ide,
    Cli,
}

/// Where a found path came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// The path the person wrote in Settings.
    Manual,
    /// A folder on `PATH`.
    Path,
    /// A folder installers are known to use.
    Folder,
    /// The copy a desktop app carries, or the app itself.
    App,
    /// The copy an editor's extension carries.
    Extension,
}

/// One end of one client on this computer.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Install {
    pub client: String,
    pub surface: Surface,
    pub found: bool,
    /// The program or the application.
    pub path: Option<PathBuf>,
    pub source: Option<Source>,
    /// Only when it is cheap to read; never a reason to say "not found".
    pub version: Option<String>,
    /// Every place looked at, in order: what "not found" stands on.
    pub looked: Vec<PathBuf>,
    /// Why the path written in Settings was not taken, in English, and
    /// which reason it is, for a window to say in its own language.
    pub problem: Option<String>,
    pub problem_kind: Option<Problem>,
    /// The path written in Settings for this end, taken or not.
    pub written: Option<PathBuf>,
}

/// Why a path written in Settings can't be the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Problem {
    /// Not a path from the disk's root.
    NotFullPath,
    /// Nothing is there.
    Missing,
    /// A folder.
    Folder,
    /// A file this host can't run as a program.
    NotProgram,
    /// Another program under the name: the Antigravity IDE's launcher.
    OtherProgram,
}

/// One copy of a command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    pub source: Source,
}

/// What a lookup of one command line gave.
#[derive(Clone, Debug, Default)]
pub struct Programs {
    /// The copies that can be run, in the order they are taken.
    pub found: Vec<Program>,
    /// Files of that name that are the client's but cannot be run as they
    /// are: a PowerShell script on Windows.
    pub seen: Vec<PathBuf>,
    /// Another program's launcher under the name: the Antigravity IDE's
    /// `agy`, which opens the IDE.
    pub others: Vec<PathBuf>,
    pub looked: Vec<PathBuf>,
    pub problem: Option<(Problem, String)>,
    /// The path written in Settings, taken or not.
    pub written: Option<PathBuf>,
}

impl Programs {
    pub fn paths(&self) -> Vec<PathBuf> {
        self.found.iter().map(|found| found.path.clone()).collect()
    }
}

/// What the person adds to a lookup.
#[derive(Clone, Debug, Default)]
pub struct Given {
    /// The path written in Settings for this command line.
    pub manual: Option<PathBuf>,
    /// The folders on the shell's `PATH` now, after the app's own.
    pub path: Vec<PathBuf>,
}

static MANUAL: RwLock<BTreeMap<String, PathBuf>> = RwLock::new(BTreeMap::new());
static SHELL_PATH: RwLock<Vec<PathBuf>> = RwLock::new(Vec::new());
type Stamp = (u64, Option<SystemTime>);
static VERSIONS: RwLock<BTreeMap<PathBuf, (Stamp, Option<String>)>> = RwLock::new(BTreeMap::new());

/// Takes the program paths saved in Settings (`programPaths`: client id to
/// path). A client's path stands for each command line its descriptor names.
pub fn set_program_paths(saved: &serde_json::Value) {
    let mut manual = BTreeMap::new();
    for (client, path) in saved.as_object().into_iter().flatten() {
        let Some(path) = path.as_str().filter(|path| !path.is_empty()) else {
            continue;
        };
        for command in commands_of(client) {
            manual.insert((*command).to_owned(), PathBuf::from(path));
        }
    }
    *MANUAL.write().unwrap_or_else(PoisonError::into_inner) = manual;
}

/// The command lines a client's descriptor names.
fn commands_of(client: &str) -> &'static [&'static str] {
    split::commands(client)
}

/// Every client with its descriptor: an agent's clients where it is split,
/// else the agent itself.
fn clients() -> Vec<(&'static str, &'static Discovery)> {
    let mut all = Vec::new();
    for agent in agent_hud_agents::ALL {
        let family = split::family(agent.id);
        if family.is_empty() {
            all.push((agent.id, agent.discovery));
        }
        all.extend(family.iter().map(|client| (client.id, client.discovery)));
    }
    all
}

/// Reads the shell's `PATH` again and forgets the versions read. It starts
/// the person's shell once (Windows reads the registry), so it is for
/// launch, "Check again" and a changed setting, never a timer.
pub fn refresh() {
    let path = os::shell_path();
    *SHELL_PATH.write().unwrap_or_else(PoisonError::into_inner) = path;
    VERSIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

fn given(name: &str) -> Given {
    Given {
        manual: MANUAL
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(name)
            .cloned(),
        path: SHELL_PATH
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone(),
    }
}

/// Where a client's command line is, as everything here takes it.
pub fn programs(home: &Path, env: &Environment, name: &str) -> Programs {
    programs_given(home, env, name, &given(name))
}

/// [`programs`] with what the person adds stated, as tests do.
pub fn programs_given(home: &Path, env: &Environment, name: &str, given: &Given) -> Programs {
    let mut out = Programs::default();
    // The shell's folders go after the app's own `PATH`, through the same
    // host rules (on Windows `.exe`, then what a `.cmd` shim starts).
    let mut path_dirs = os::path_entries(env);
    path_dirs.extend(given.path.iter().cloned());
    let mut env = env.clone();
    if !given.path.is_empty() {
        let key = env
            .keys()
            .find(|key| key.eq_ignore_ascii_case("PATH"))
            .cloned()
            .unwrap_or_else(|| "PATH".into());
        env.insert(key, os::joined_path(path_dirs.clone()));
    }
    let env = &env;
    let take = |out: &mut Programs, path: PathBuf, source: Option<Source>, seen: bool| {
        if out.looked.iter().any(|looked| same_path(looked, &path)) {
            return;
        }
        out.looked.push(path.clone());
        if os::engine_executable(&path) {
            if is_client(name, &path) {
                let source = source.unwrap_or_else(|| source_of(&path, &path_dirs));
                out.found.push(Program { path, source });
            } else {
                out.others.push(path);
            }
        } else if seen && os::discovered_executable(&path) {
            // On Windows this also says yes for `name.exe` or `name.cmd`
            // beside it, which were looked at above under their own names.
            let known = out.looked.iter().any(|looked| {
                looked.parent() == path.parent()
                    && looked.file_stem() == path.file_name()
                    && os::engine_executable(looked)
            });
            if !known {
                out.seen.push(path);
            }
        }
    };
    out.written = given.manual.clone();
    if let Some(manual) = &given.manual {
        match manual_problem(name, manual) {
            None => take(&mut out, manual.clone(), Some(Source::Manual), false),
            Some(problem) => {
                out.looked.push(manual.clone());
                out.problem = Some(problem);
            }
        }
    }
    for path in os::engine_candidates(home, env, name) {
        take(&mut out, path, None, false);
    }
    // The folders Settings' discovery has always looked in.
    for dir in os::executable_dirs(home, env) {
        take(&mut out, dir.join(name), None, true);
    }
    // Last: an editor's extension replaces its copy at every update.
    for path in extension_programs(home, name) {
        take(&mut out, path, Some(Source::Extension), false);
    }
    out
}

/// Whether a program found under `name` is the client's own. Antigravity's
/// IDE installs a launcher named `agy` that opens the IDE; it is seen, never
/// taken.
fn is_client(name: &str, path: &Path) -> bool {
    use agent_hud_agents::antigravity::process::{is_command_line, PROGRAM, READ};
    if name != PROGRAM {
        return true;
    }
    // One that can't be read is taken, as before there was a choice.
    let head = read_head(path, READ).unwrap_or_default();
    is_command_line(path, &head, |target| read_head(target, 2))
}

/// A file's first `limit` bytes; None when it can't be read.
pub(crate) fn read_head(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut contents = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(limit).read_to_end(&mut contents))
        .ok()
        .map(|_| contents)
}

/// Why the path written in Settings can't be the program; None when it can.
fn manual_problem(name: &str, path: &Path) -> Option<(Problem, String)> {
    let shown = path.display();
    if !path.is_absolute() {
        return Some((
            Problem::NotFullPath,
            format!("{shown} is not a full path. Write the whole path to the program."),
        ));
    }
    let Ok(metadata) = std::fs::metadata(path) else {
        return Some((Problem::Missing, format!("{shown} does not exist.")));
    };
    if metadata.is_dir() {
        return Some((
            Problem::Folder,
            format!("{shown} is a folder. Write the path to the program inside it."),
        ));
    }
    if !os::engine_executable(path) {
        return Some((
            Problem::NotProgram,
            if cfg!(windows) {
                format!("{shown} is not a program Windows can run (.exe, .cmd or .bat).")
            } else {
                format!("{shown} is not marked as a program that can run.")
            },
        ));
    }
    if !is_client(name, path) {
        return Some((
            Problem::OtherProgram,
            format!("{shown} opens the Antigravity IDE. It is not the {name} command line."),
        ));
    }
    None
}

fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        let text = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
        text(a) == text(b)
    } else {
        a == b
    }
}

/// Where a found program came from, by its path.
fn source_of(path: &Path, path_dirs: &[PathBuf]) -> Source {
    let text = path.to_string_lossy().replace('\\', "/").to_lowercase();
    // What a packaged app's own installer run left in the package's copy of
    // AppData is a plain install, not part of that app.
    let redirected = text.contains("/localcache/local/");
    let in_app = [
        ".app/",
        "/appdata/local/programs/",
        "/packages/",
        "/windowsapps/",
        "/program files",
        "/claude/claude-code/",
        "/claude-data/",
        "/usr/share/",
        "/usr/lib/",
    ]
    .iter()
    .any(|part| text.contains(part))
        || (text.starts_with("/opt/")
            && !text.starts_with("/opt/homebrew/")
            && !text.starts_with("/opt/local/"));
    if in_app && !redirected {
        return Source::App;
    }
    let on_path = path
        .parent()
        .is_some_and(|parent| path_dirs.iter().any(|dir| same_path(dir, parent)));
    if on_path {
        Source::Path
    } else {
        Source::Folder
    }
}

/// The folders editors built on VS Code keep their extensions in.
const EXTENSION_ROOTS: [&str; 11] = [
    ".vscode",
    ".vscode-insiders",
    ".vscode-oss",
    ".cursor",
    ".windsurf",
    ".antigravity",
    ".antigravity-ide",
    ".trae",
    ".trae-cn",
    ".qoder",
    ".kiro",
];

/// The command line an editor extension carries: Claude Code's
/// (`anthropic.claude-code-<version>-<os>/resources/native-binary/claude`)
/// and Codex's (`openai.chatgpt-<version>-<os>/bin/<os>-<cpu>/codex`), the
/// newest version of each editor first. Both run on their own (checked on
/// macOS with Claude Code 2.1.325 in Cursor and Codex 26.1123 in VS Code).
fn extension_programs(home: &Path, name: &str) -> Vec<PathBuf> {
    let prefix = match name {
        "claude" => "anthropic.claude-code-",
        "codex" => "openai.chatgpt-",
        _ => return Vec::new(),
    };
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    let mut programs = Vec::new();
    for root in EXTENSION_ROOTS {
        let folder = home.join(root).join("extensions");
        let mut versions: Vec<(Vec<u64>, PathBuf)> = std::fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name();
                let version = name.to_str()?.strip_prefix(prefix)?;
                Some((numbers(version), entry.path()))
            })
            .collect();
        versions.sort_by(|a, b| b.cmp(a));
        for (_, extension) in versions {
            if name == "claude" {
                programs.push(extension.join("resources/native-binary").join(&file));
                continue;
            }
            let mut builds: Vec<PathBuf> = std::fs::read_dir(extension.join("bin"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path().join(&file))
                .collect();
            builds.sort();
            programs.extend(builds);
        }
    }
    programs
}

/// The numbers in a version, to order versions by.
fn numbers(text: &str) -> Vec<u64> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// What a lookup of a client's desktop app or IDE gave.
#[derive(Clone, Debug, Default)]
pub struct Application {
    pub found: bool,
    /// None where the host only says that it is installed (a Store package).
    pub path: Option<PathBuf>,
    pub looked: Vec<PathBuf>,
}

/// Whether one of a client's apps is installed, by name and then, where the
/// host has them, by bundle identifier.
pub fn application(home: &Path, env: &Environment, apps: &[&str], bundles: &[&str]) -> Application {
    let mut out = Application::default();
    for name in apps {
        let places = os::application_places(home, env, name);
        let here = places.iter().find(|place| place.exists()).cloned();
        out.looked.extend(places);
        if here.is_some() || os::application_installed(home, env, name) {
            out.found = true;
            out.path = here;
            return out;
        }
    }
    for id in bundles {
        if os::registered_bundle(id) {
            out.found = true;
            out.path = os::bundle_path(id);
            return out;
        }
    }
    out
}

/// The apps that are editors: an IDE is an end of its own.
const IDES: [&str; 12] = [
    "Antigravity IDE",
    "Cursor",
    "Qoder",
    "Qoder CN",
    "QoderCN",
    "Trae",
    "TRAE",
    "Trae CN",
    "TRAE CN",
    "Windsurf",
    "CodeBuddy",
    "CodeBuddy CN",
];

/// The install record: every end of every client, found or not. Versions
/// are left out unless `versions`, which runs each found command line once
/// (`--version`, a few seconds at most) where its version is not kept yet.
pub fn record(home: &Path, env: &Environment, versions: bool) -> Vec<Install> {
    let mut record = Vec::new();
    for (client, discovery) in clients() {
        if !discovery.commands.is_empty() {
            record.push(command_line(
                home,
                env,
                client,
                discovery.commands,
                versions,
            ));
        }
        if !discovery.apps.is_empty() || !discovery.bundles.is_empty() {
            let app = application(home, env, discovery.apps, discovery.bundles);
            let ide = discovery
                .apps
                .first()
                .is_some_and(|name| IDES.contains(name));
            record.push(Install {
                client: client.into(),
                surface: if ide { Surface::Ide } else { Surface::Desktop },
                found: app.found,
                version: app.path.as_deref().and_then(application_version),
                path: app.path,
                source: app.found.then_some(Source::App),
                looked: app.looked,
                problem: None,
                problem_kind: None,
                written: None,
            });
        }
    }
    record
}

/// The command-line end of a client: the first of its command lines found.
pub fn command_line(
    home: &Path,
    env: &Environment,
    client: &str,
    commands: &[&str],
    with_version: bool,
) -> Install {
    let mut install = Install {
        client: client.into(),
        surface: Surface::Cli,
        found: false,
        path: None,
        source: None,
        version: None,
        looked: Vec::new(),
        problem: None,
        problem_kind: None,
        written: None,
    };
    for name in commands {
        let look = programs(home, env, name);
        install.looked.extend(look.looked);
        install.written = install.written.or(look.written);
        if let (None, Some((kind, text))) = (&install.problem, look.problem) {
            install.problem = Some(text);
            install.problem_kind = Some(kind);
        }
        if let Some(found) = look.found.into_iter().next() {
            install.found = true;
            install.version = with_version.then(|| version(&found.path)).flatten();
            install.path = Some(found.path);
            install.source = Some(found.source);
            break;
        }
    }
    install
}

/// The record's line for one client's command line, with its version.
pub fn client_command_line(client: &str) -> Option<Install> {
    let home = os::home_dir().ok()?;
    let env = std::env::vars().collect::<Environment>();
    let commands = commands_of(client);
    (!commands.is_empty()).then(|| command_line(&home, &env, client, commands, true))
}

/// A macOS application's version, from its `Info.plist` when that is text.
fn application_version(app: &Path) -> Option<String> {
    let plist = app.join("Contents/Info.plist");
    if !std::fs::metadata(&plist).is_ok_and(|meta| meta.len() <= 1024 * 1024) {
        return None;
    }
    plist_version(&std::fs::read_to_string(plist).ok()?)
}

fn plist_version(plist: &str) -> Option<String> {
    let (_, rest) = plist.split_once("<key>CFBundleShortVersionString</key>")?;
    let (_, rest) = rest.split_once("<string>")?;
    let (version, _) = rest.split_once("</string>")?;
    let version = version.trim();
    (!version.is_empty() && version.len() <= 64).then(|| version.to_owned())
}

/// How long a program has to print its version.
const VERSION_TIME: Duration = Duration::from_secs(4);

/// What `program --version` prints, kept while the file stays the same.
/// None when it does not answer in time or prints no version: that never
/// says the program is not installed.
pub fn version(program: &Path) -> Option<String> {
    let metadata = std::fs::metadata(program).ok()?;
    let stamp = (metadata.len(), metadata.modified().ok());
    if let Some((kept, version)) = VERSIONS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(program)
    {
        if *kept == stamp {
            return version.clone();
        }
    }
    let version = run_version(program).and_then(|printed| version_in(&printed));
    VERSIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(program.to_path_buf(), (stamp, version.clone()));
    version
}

fn run_version(program: &Path) -> Option<String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut command = os::engine_command(program, &["--version"]).ok()?;
    os::configure_command(&mut command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = os::spawn(&mut command).ok()?;
    let deadline = Instant::now() + VERSION_TIME;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    // A version is a line: far less than a pipe holds, so reading after the
    // program ended never waits.
    let mut printed = Vec::new();
    child
        .stdout
        .take()?
        .take(4096)
        .read_to_end(&mut printed)
        .ok()?;
    Some(String::from_utf8_lossy(&printed).into_owned())
}

/// The version in what a program printed: the first word of its first line
/// that reads as one (`2.1.335 (Claude Code)`, `codex-cli 0.173.0`).
fn version_in(printed: &str) -> Option<String> {
    let line = printed.lines().find(|line| !line.trim().is_empty())?;
    line.split_whitespace()
        .map(|word| word.trim_start_matches('v').trim_end_matches([',', ';']))
        .find(|word| {
            word.starts_with(|c: char| c.is_ascii_digit())
                && word.contains('.')
                && word.len() <= 64
                && word
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-+_".contains(c))
        })
        .map(str::to_owned)
}

#[cfg(test)]
#[path = "installs_tests.rs"]
mod tests;
