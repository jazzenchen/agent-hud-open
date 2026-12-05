//! The one answer to "is this client installed, and where": an install
//! record for each end of each client (its desktop app, its IDE, its command
//! line), with the path found, where that path came from, and, when nothing
//! was found, every place that was looked at.
//!
//! Everything that asks reads it here: Settings' "Detected" (`discovery`),
//! the program a start, a quota read or a route runs (`os::find_engines`),
//! and the host's Claude Code plugin and HUD tools setup
//! (`client_program`). Each host's own list of places stays in `os`
//! (`engine_places`, `executable_dirs`, `application_installed`); this
//! module adds the path the person wrote in Settings, the copies editors'
//! extensions carry, and the `PATH` the person's shell has now.
//!
//! A path the person set in Settings is theirs to decide: it is the one used,
//! whatever a check of it says, and nothing found elsewhere takes its place
//! until they clear it. What a check finds is a reminder on the record
//! (`problem`), beside what the lookup would have found without the path
//! (`elsewhere`).
//!
//! A lookup only reads the disk, so it is made at each use and never goes
//! stale. Two things are kept: the shell's `PATH`, read again by
//! [`refresh`] (at launch, on "Check again", when the setting changes), and
//! a program's version, kept while the file stays the same.
use crate::os::{self, Environment};
use agent_hud_agents::{split, Discovery};
use serde::Serialize;
use std::path::{Path, PathBuf};

mod applications;
mod extensions;
mod programs;
mod reminders;
mod versions;

pub use applications::{
    application, application_given, client_application, set_application_paths, Application,
};
pub use programs::shell_path_reads;
pub use programs::{programs, programs_given, set_program_paths};
pub use reminders::{need_version, set_signed_out};
pub use versions::{older, version, version_numbers};

use applications::{application_version, IDES};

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
    /// What to remind the person of about this end ([`Problem`]), in
    /// English, and which reminder it is, for a window to say in its own
    /// language. A path set in Settings stays the one used.
    pub problem: Option<String>,
    pub problem_kind: Option<Problem>,
    /// With `OldVersion`: the oldest version that works.
    pub needs: Option<String>,
    /// The path set in Settings for this end.
    pub written: Option<PathBuf>,
    /// With a path set: what the lookup finds without it, and where that
    /// came from. Never used in the set path's place; the person decides.
    pub elsewhere: Option<PathBuf>,
    pub elsewhere_source: Option<Source>,
}

/// What a check found, as a reminder. The first six are about a path set in
/// Settings: `NotFullPath`, `Missing` and `Folder` leave nothing to run, and
/// with the rest the path is still run. `OldVersion` and `SignedOut` are
/// about the program found, however it was found.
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
    /// It did not answer `--version` with a version, so it may not be the
    /// program.
    NoVersion,
    /// Its version is older than what uses it needs ([`need_version`]).
    OldVersion,
    /// The client's own account reading says it is not signed in
    /// ([`set_signed_out`]).
    SignedOut,
}

impl Problem {
    /// Whether nothing at the path can be run at all.
    fn nothing_to_run(self) -> bool {
        matches!(self, Self::NotFullPath | Self::Missing | Self::Folder)
    }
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
    /// The path set in Settings.
    pub written: Option<PathBuf>,
    /// With a path set: the copies the lookup finds without it.
    pub elsewhere: Vec<Program>,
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
/// Reads the shell's `PATH` again and forgets the versions read. It starts
/// the person's shell once (Windows reads the registry), so it is for
/// launch, "Check again" and a changed setting, never a timer.
pub fn refresh() {
    programs::read_shell_path();
    versions::forget();
}

/// The command lines a client's descriptor names.
pub(super) fn commands_of(client: &str) -> &'static [&'static str] {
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
            let app = client_application(home, env, client, discovery.apps, discovery.bundles);
            let ide = discovery
                .apps
                .first()
                .is_some_and(|name| IDES.contains(name));
            record.push(Install {
                client: client.into(),
                surface: if ide { Surface::Ide } else { Surface::Desktop },
                found: app.found,
                version: app.path.as_deref().and_then(application_version),
                source: app.found.then_some(match app.written {
                    Some(_) => Source::Manual,
                    None => Source::App,
                }),
                path: app.path,
                looked: app.looked,
                problem_kind: app.problem.as_ref().map(|(kind, _)| *kind),
                problem: app.problem.map(|(_, text)| text),
                needs: None,
                written: app.written,
                elsewhere_source: app.elsewhere.as_ref().map(|_| Source::App),
                elsewhere: app.elsewhere,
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
        needs: None,
        written: None,
        elsewhere: None,
        elsewhere_source: None,
    };
    for name in commands {
        let look = programs(home, env, name);
        install.looked.extend(look.looked);
        install.written = install.written.or(look.written);
        if let (None, Some((kind, text))) = (&install.problem, look.problem) {
            install.problem = Some(text);
            install.problem_kind = Some(kind);
        }
        if let (None, Some(other)) = (&install.elsewhere, look.elsewhere.into_iter().next()) {
            install.elsewhere = Some(other.path);
            install.elsewhere_source = Some(other.source);
        }
        if let Some(found) = look.found.into_iter().next() {
            install.found = true;
            install.version = with_version.then(|| version(&found.path)).flatten();
            install.path = Some(found.path);
            install.source = Some(found.source);
            reminders::remind(&mut install, name, with_version);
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

#[cfg(test)]
#[path = "installs_tests.rs"]
mod tests;
